//! The Sound area's previews of the indicator and of its line: drawn by
//! the indicator's own drawing from made-up levels, played as their area
//! opens, at a change of what they draw from and at a press, and still,
//! asking for no frames, once they rest.

use std::time::Duration;

use renderer::Rgba;
use renderer::snapshot::Picture;

use super::*;
use crate::config::{IndicatorPlace, LineEdge, SoundFullscreen};
use crate::icons::symbols::Symbol;
use crate::settings::preview;
use crate::widgets::sound::{self, indicator};

const INDICATOR: &str = "sound.~indicator_preview";
const LINE: &str = "sound.~line_preview";

/// The window `size` large drawn over `config` at `now`, from its corner,
/// and the icons it drew.
fn drawn_at(
    s: &mut Settings,
    size: (f32, f32),
    config: &Config,
    now: Instant,
) -> (Scene, Vec<Drawn>) {
    let mut scene = Scene::new();
    let ((), icons) = with_pen(|pen| {
        drawn(|| {
            s.draw(
                &mut scene,
                window(size),
                1.0,
                config,
                SCREEN,
                &none(),
                pen,
                now,
            )
        })
    });
    (scene, icons)
}

/// The window's frames at 60 Hz from `start` for as long as a preview
/// moves, at most three seconds' worth: the last frame, with its icons,
/// and when the next is due.
fn rested(
    s: &mut Settings,
    size: (f32, f32),
    config: &Config,
    start: Instant,
) -> (Scene, Vec<Drawn>, Instant) {
    let mut now = start;
    loop {
        let (scene, icons) = drawn_at(s, size, config, now);
        now += Duration::from_micros(16_667);
        if !s.animating() {
            return (scene, icons, now);
        }
        assert!(
            now < start + Duration::from_secs(3),
            "the preview never rests"
        );
    }
}

/// Preview `path` in sight in a window `size` large over `config`, and its
/// row.
fn preview_shown(size: (f32, f32), path: &str, config: &Config) -> (Settings, Placed) {
    let mut s = Settings::default();
    let p = show_with(&mut s, size, path, config);
    (s, p)
}

/// The middles of the icons drawn inside preview `p`.
fn icons_in(p: &Placed, icons: &[Drawn]) -> Vec<(Symbol, Point)> {
    let [a, b] = preview::area(p);
    (icons.iter())
        .filter(|i| (a.x..b.x).contains(&i.center.x) && (a.y..b.y).contains(&i.center.y))
        .map(|i| (i.symbol, i.center))
        .collect()
}

/// Whether `px` is the opaque `color`, to within 2 per channel.
fn shows(px: [u8; 4], color: Rgba) -> bool {
    let want = [color.r, color.g, color.b, 255];
    px.iter().zip(want).all(|(&a, b)| a.abs_diff(b) <= 2)
}

/// The rows of column `x` of `p`, between `y0` and `y1`, that are the
/// opaque `color`.
fn rows_in(p: &Picture, x: f32, (y0, y1): (f32, f32), color: Rgba) -> Vec<usize> {
    (y0 as usize..y1 as usize)
        .filter(|&y| {
            let i = (y * p.w as usize + x as usize) * 4;
            shows(p.px[i..i + 4].try_into().unwrap(), color)
        })
        .collect()
}

fn accent() -> Rgba {
    with_pen(|pen| pen.theme.primary)
}

// ── The indicator's ─────────────────────────────────────────────────────────

/// At rest, the speakers and the microphone, each by its icon, hang from
/// the preview's edge, at the made-up levels rather than the sound as it
/// is, here the output muted.
#[test]
fn the_indicator_s_preview_draws_the_box_from_the_example_levels() {
    sound::stand_in((0.1, true), (0.3, true));
    let config = Config::default();
    let (mut s, p) = preview_shown(FLOATING, INDICATOR, &config);
    let (_, icons, _) = rested(&mut s, FLOATING, &config, Instant::now());
    let symbols: Vec<_> = icons_in(&p, &icons).iter().map(|(s, _)| *s).collect();
    assert!(
        matches!(symbols[..], [Symbol::Speaker(_), Symbol::Mic]),
        "{symbols:?}"
    );
    let [_, b] = preview::area(&p);
    let (_, at) = icons_in(&p, &icons)[0];
    assert!(
        at.x > b.x - 80.0,
        "by the preview's right side: {at:?} in {b:?}"
    );
}

/// As it first shows, then not at a change of nothing it draws from, nor
/// of the line's look, which only the other preview draws, but at a change
/// of its size, at a press on it, and once its area opens again.
#[test]
fn the_preview_replays_at_a_change_of_what_it_draws_from_and_at_a_press() {
    let mut config = Config::default();
    let (mut s, p) = preview_shown(FLOATING, INDICATOR, &config);
    let start = Instant::now();
    drawn_at(&mut s, FLOATING, &config, start);
    assert!(s.animating(), "as it first shows");
    let (.., mut now) = rested(&mut s, FLOATING, &config, start);
    for (path, value) in [
        ("clock.format", Value::Text("%H".into())),
        ("sound.line", Value::Text("sink".into())),
    ] {
        (row(path).set)(&mut config, &value);
        drawn_at(&mut s, FLOATING, &config, now);
        assert!(!s.animating(), "{path}");
    }
    (row("sound.indicator_scale").set)(&mut config, &Value::Number(1.5));
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(s.animating(), "a new size");
    (.., now) = rested(&mut s, FLOATING, &config, now);
    let p = s.placed(FLOATING, p.row.path).unwrap();
    let hit = targets(&p)
        .into_iter()
        .find(|(h, _)| *h == Hit::Preview(Preview::Indicator));
    let (_, r) = hit.expect("the preview takes a press");
    assert_eq!(press(&mut s, middle(r), &config), Response::Redraw);
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(s.animating(), "at a press");
    (.., now) = rested(&mut s, FLOATING, &config, now);
    let area_at = |s: &Settings, i: usize| amid(s.area_rect(i, FLOATING));
    let card = window(FLOATING);
    s.press(area_at(&s, area("Clock")), card, &config, SCREEN, &none());
    s.press(area_at(&s, area("Sound")), card, &config, SCREEN, &none());
    assert!(s.placed(FLOATING, INDICATOR).is_some());
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(s.animating(), "as its area opens again");
}

/// Out and still, frame after frame.
#[test]
fn a_preview_out_and_still_asks_for_no_frames() {
    let config = Config::default();
    let (mut s, _) = preview_shown(FLOATING, LINE, &config);
    let (.., now) = rested(&mut s, FLOATING, &config, Instant::now());
    for i in 0..30 {
        drawn_at(
            &mut s,
            FLOATING,
            &config,
            now + Duration::from_millis(17 * i),
        );
        assert!(!s.animating(), "{i}");
    }
}

/// Played as it showed, then scrolled out of the room before it rests.
#[test]
fn a_preview_out_of_sight_asks_for_no_frames() {
    let config = Config::default();
    let (mut s, _) = preview_shown(FLOATING, INDICATOR, &config);
    let start = Instant::now();
    drawn_at(&mut s, FLOATING, &config, start);
    assert!(s.animating());
    // The Indicator group's last row at the foot of a low window's room.
    let low = (FLOATING.0, 360.0);
    show_on(&mut s, low, "sound.amplified_color");
    assert!(
        s.placed(low, INDICATOR)
            .is_some_and(|p| p.top() + p.height < s.view(low)[0].y)
    );
    drawn_at(&mut s, low, &config, start + Duration::from_millis(17));
    assert!(!s.animating());
}

/// As tall as the box at its longest with the same room round it, at
/// every size and padding.
#[test]
fn the_indicator_s_preview_grows_with_the_box_s_size_and_padding() {
    let mut heights = Vec::new();
    for (scale, padding) in [(1.0, 6.0), (2.0, 6.0), (2.0, 24.0)] {
        let mut config = Config::default();
        (config.sound.indicator_scale, config.sound.indicator_padding) = (scale, padding);
        let (_, p) = preview_shown(FLOATING, INDICATOR, &config);
        let length = indicator::Look::new(&config).most_hung();
        heights.push((p.height, p.height - length));
    }
    assert!(heights.windows(2).all(|w| w[0].0 < w[1].0), "{heights:?}");
    assert!(heights.windows(2).all(|w| w[0].1 == w[1].1), "{heights:?}");
}

/// Its speakers' icon nearer the preview's top at the top than in the
/// middle, and the middle half way between the top and the bottom.
#[test]
fn the_box_in_the_preview_sits_at_its_place() {
    let mut at = Vec::new();
    for place in [
        IndicatorPlace::Top,
        IndicatorPlace::Middle,
        IndicatorPlace::Bottom,
    ] {
        let mut config = Config::default();
        config.sound.indicator_place = place;
        let (mut s, p) = preview_shown(FLOATING, INDICATOR, &config);
        let (_, icons, _) = rested(&mut s, FLOATING, &config, Instant::now());
        let [a, b] = preview::area(&p);
        let (_, speakers) = icons_in(&p, &icons)[0];
        at.push((speakers.y - a.y, b.y - speakers.y));
    }
    let [(top, _), (middle, _), (bottom, _)] = at[..] else {
        unreachable!("three places");
    };
    assert!(top < middle && middle < bottom, "{at:?}");
    assert!((middle - (top + bottom) / 2.0).abs() < 0.5, "{at:?}");
}

/// Both previews, with the rows they hang on.
#[test]
fn the_preview_hides_with_the_indicator_off() {
    let mut config = Config::default();
    for path in [INDICATOR, LINE] {
        let (area, part) = place(path);
        let s = showing(area, part, &config);
        assert!(s.placed(FLOATING, path).is_some(), "{path}");
    }
    config.sound.indicator = false;
    for path in [INDICATOR, LINE] {
        let (area, part) = place(path);
        let s = showing(area, part, &config);
        assert!(s.placed(FLOATING, path).is_none(), "{path}");
    }
}

// ── The line's ──────────────────────────────────────────────────────────────

/// The line's preview as `config` has it, at rest, and its box.
fn line_preview(config: &Config) -> (Picture, [Point; 2]) {
    let (mut s, p) = preview_shown(FLOATING, LINE, config);
    let (scene, ..) = rested(&mut s, FLOATING, config, Instant::now());
    (
        Picture::paint(FLOATING, 1.0, &scene.shapes),
        preview::area(&p),
    )
}

/// The accent at the output's level along the picture's bottom or top, as
/// long as set across, in the middle, and as thick as its look and its
/// thickness make it, at 1:1 whatever the picture's width.
#[test]
fn the_line_s_preview_draws_the_line_in_its_look_along_its_edge_and_length() {
    let along = |[a, b]: [Point; 2], share: f32| a.x + (b.x - a.x) * share;
    let (p, r @ [a, b]) = line_preview(&Config::default());
    let below = (b.y - 24.0, b.y);
    assert_eq!(rows_in(&p, along(r, 0.1), below, accent()).len(), 3, "Glow");
    assert!(rows_in(&p, along(r, 0.1), (a.y, b.y - 24.0), accent()).is_empty());
    let mut config = Config::default();
    (row("sound.line").set)(&mut config, &Value::Text("sink".into()));
    config.sound.line_thickness = 2.0;
    let (p, r) = line_preview(&config);
    assert_eq!(
        rows_in(&p, along(r, 0.1), below, accent()).len(),
        12,
        "Sink ×2"
    );
    let mut config = Config::default();
    config.sound.line_edge = LineEdge::Top;
    let (p, r) = line_preview(&config);
    let above = (a.y, a.y + 24.0);
    assert_eq!(
        rows_in(&p, along(r, 0.1), above, accent()).len(),
        3,
        "along the top"
    );
    assert!(rows_in(&p, along(r, 0.1), below, accent()).is_empty());
    config.sound.line_length = 50.0;
    let (p, r) = line_preview(&config);
    assert!(
        rows_in(&p, along(r, 0.15), above, accent()).is_empty(),
        "before the line"
    );
    assert_eq!(
        rows_in(&p, along(r, 0.4), above, accent()).len(),
        3,
        "in its fill"
    );
}

#[test]
fn the_line_s_preview_shows_only_while_fullscreen_shows_the_line() {
    for (shows, shown) in [
        (SoundFullscreen::Line, true),
        (SoundFullscreen::Indicator, false),
        (SoundFullscreen::Nothing, false),
    ] {
        let mut config = Config::default();
        config.sound.fullscreen = shows;
        let (area, part) = place(LINE);
        let s = showing(area, part, &config);
        assert_eq!(s.placed(FLOATING, LINE).is_some(), shown, "{shows:?}");
    }
}

/// At a new look, thickness, edge and length, each once it has rested.
#[test]
fn the_line_s_preview_replays_at_a_change_of_its_look() {
    let mut config = Config::default();
    let (mut s, _) = preview_shown(FLOATING, LINE, &config);
    let (.., mut now) = rested(&mut s, FLOATING, &config, Instant::now());
    let changes: [(&str, Value); 4] = [
        ("sound.line", Value::Text("segments".into())),
        ("sound.line_thickness", Value::Number(2.0)),
        ("sound.line_edge", Value::Text("top".into())),
        ("sound.line_length", Value::Number(60.0)),
    ];
    for (path, value) in changes {
        (row(path).set)(&mut config, &value);
        drawn_at(&mut s, FLOATING, &config, now);
        assert!(s.animating(), "{path}");
        (.., now) = rested(&mut s, FLOATING, &config, now);
    }
}
