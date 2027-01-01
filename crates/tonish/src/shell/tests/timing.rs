//! How long the lights round the border's line take, on the shapes the
//! shell walks and draws: one walk of a monitor's outline, and one of the
//! frame's tiles drawn again on the CPU with a light over it.
//!
//! They are here rather than in a `benches` folder, as the renderer's are,
//! because the outline is walked round shapes only the shell lays out, the
//! frame with the bar joined into it and a card's liquid, which nothing
//! outside this crate can reach. Each is a test that is left out unless
//! asked for:
//!
//! ```sh
//! cargo test --release -p tonish --lib -- --ignored --nocapture timing::
//! ```
//!
//! Criterion keeps every run under `target/criterion/light`.

use std::hint::black_box;
use std::time::Duration;

use criterion::Criterion;
use renderer::{Shape, cpu};

use super::*;
use crate::hang::Place;
use crate::shell::light;
use crate::track::Track;

/// A line 2 wide round a frame 8 wide on a monitor 1920 by 1080, the clock
/// alone on the bar, and one light in magenta, which nothing else is drawn
/// in.
const LIT: &str = r##"return { border = 2, frame = { width = 8 },
    widgets = { left = {}, center = { "clock" }, right = {} },
    border_light = { color = "#ff00ff", count = 1 } }"##;

/// Shorter than Criterion's own times, which the six cases would take a
/// minute with: their spread is the machine's, which more runs don't narrow.
fn criterion() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(3))
}

/// The whole shape of the card on DP-1's popup with the bar it hangs from,
/// as `draw_cards` lays them for one card.
fn card_lines(shell: &Shell) -> liquid::Layers {
    let m = &shell.monitors[&DP1];
    let card = shell.popup.as_ref().expect("a card");
    let look = liquid::Look::new(&m.config, &m.animation());
    let bar = card.bar().map(|e| liquid::Edge {
        bar: (e.bar).map(|s| liquid::Bar {
            reach: shell.bar_reach(DP1, &e, &look),
            ..s
        }),
        ..e
    });
    let edge = match bar {
        Some(b) if card.bar() == Some(card.edge) => b,
        _ => card.edge,
    };
    let mut layers = liquid::Layers::default();
    let place = Some(Place::whole(m.size()));
    let pose = card.pose();
    liquid::add(
        &mut layers,
        &edge,
        bar.as_ref(),
        &look,
        &pose,
        &shell.theme,
        place,
    );
    layers
}

/// One walk of DP-1's outline in `shell`, round `cards` too, as `name`.
fn walk(c: &mut Criterion, name: &str, shell: &Shell, cards: &liquid::Layers) {
    let m = &shell.monitors[&DP1];
    let (own, from) = light::laid(m).expect("a frame");
    let shapes: Vec<&dyn Shape> = (own.iter().chain(cards.lines()))
        .map(|s| s.as_ref())
        .collect();
    let (border, size) = (m.config.border, m.size());
    assert!(Track::walk(&shapes, from, border, size).is_some_and(|t| t.closed()));
    c.bench_function(name, |b| {
        b.iter(|| Track::walk(black_box(&shapes), from, border, size))
    });
}

#[test]
#[ignore = "a benchmark"]
fn one_walk_of_the_outline() {
    let mut c = criterion();
    let shell = shell_on_dp1(LIT);
    walk(
        &mut c,
        "light/walk/frame",
        &shell,
        &liquid::Layers::default(),
    );
    let mut shell = panel_opening_on(LIT);
    play(&mut shell, 1.5);
    let cards = card_lines(&shell);
    assert!(!cards.lines().is_empty());
    walk(&mut c, "light/walk/frame-and-card", &shell, &cards);
    c.final_summary();
}

/// The tile of the frame a light starts over, the largest of them, drawn at
/// a scale of 1: building its scene, the streak with it; drawing that on
/// the CPU; the two together, which is one redraw; and the draw without the
/// light, for the light's share.
#[test]
#[ignore = "a benchmark"]
fn one_tile_drawn_again_under_a_light() {
    let mut c = criterion();
    let mut shell = shell_on_dp1(LIT);
    // A frame before the lights were started draws them where they start.
    let time = Instant::now();
    shell.to_redraw();
    let specs = shell.surfaces(&output(1, "DP-1"));
    let pixels = |spec: &SurfaceSpec| {
        let (w, h) = match spec.size {
            (0, h) => (1920, h),
            (w, 0) => (w, 1080),
            size => size,
        };
        let (top, right, bottom, left) = spec.shade;
        ((w, h), (w + left + right, h + top + bottom), (left, top))
    };
    let m = &shell.monitors[&DP1];
    let (surface, spec) = (m.screen.pieces(m.size()).iter().enumerate())
        .filter(|(i, piece)| {
            matches!(piece, Piece::Tile(_)) && shell.light_moves(On::Surface(DP1, SurfaceId(*i)))
        })
        .map(|(i, _)| (SurfaceId(i), &specs[i]))
        .max_by_key(|(_, spec)| {
            let (_, (w, h), _) = pixels(spec);
            w * h
        })
        .expect("a tile under the light");
    let ((bw, bh), (w, h), (left, top)) = pixels(spec);
    let (size, origin) = ((bw as f32, bh as f32), (left as i32, top as i32));
    let (w, h) = (w as usize, h as usize);
    println!("the tile: {bw} by {bh}, its buffer {w} by {h}");
    let mut scene = Scene::new();
    let build = |shell: &mut Shell, scene: &mut Scene| {
        scene.clear();
        let mut paint = Paint {
            scene,
            size,
            scale: 1.0,
            time,
        };
        shell.draw(DP1, surface, &mut paint);
    };
    let mut px = vec![0u8; w * h * 4];
    let draw = |px: &mut [u8], shapes: &[Box<dyn Shape>]| {
        cpu::draw_at(black_box(px), w, h, 1.0, origin, shapes);
    };
    build(&mut shell, &mut scene);
    let magenta = |s: &dyn Shape| {
        let c = s.color();
        (c.r, c.g, c.b) == (255, 0, 255)
    };
    assert_eq!(
        scene.shapes.iter().filter(|s| magenta(s.as_ref())).count(),
        1
    );
    c.bench_function("light/tile/scene", |b| {
        b.iter(|| build(&mut shell, &mut scene))
    });
    c.bench_function("light/tile/draw", |b| {
        b.iter(|| draw(&mut px, &scene.shapes))
    });
    c.bench_function("light/tile/redraw", |b| {
        b.iter(|| {
            build(&mut shell, &mut scene);
            draw(&mut px, &scene.shapes);
        })
    });
    scene.shapes.retain(|s| !magenta(s.as_ref()));
    c.bench_function("light/tile/draw-unlit", |b| {
        b.iter(|| draw(&mut px, &scene.shapes))
    });
    c.final_summary();
}
