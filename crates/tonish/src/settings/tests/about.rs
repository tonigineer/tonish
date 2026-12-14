//! The About area's Now block: each figure on a tile over a graph of its
//! past, drawn, lit and zoomed as a graph on a widget's panel is.

use std::ops::Range;

use renderer::{Rgba, Shape};

use super::search::search;
use super::*;
use crate::about::{self, Figures};
use crate::fonts::{Family, SHIPPED};
use crate::settings::board::plot_frames;
use crate::theme::Theme;
use crate::widgets::graph::{self, End, Graph, Series, Under};
use crate::widgets::sheet::Sheet;

/// The samples a graph opens on: the last minute's, two a second.
const MINUTE: usize = 120;

/// A window too narrow for two graphs side by side, a little wider than
/// the least the settings lay out for.
const SLIM: (f32, f32) = (460.0, 700.0);

/// The window from the surface's corner, so that a place in it is one in
/// the scene.
fn win() -> [Point; 2] {
    window(size())
}

/// A sample for each of `fps`, oldest first, as the shell takes them, its
/// frame time a 64th of its frames, in milliseconds: another figure for the
/// second graph, and one an `f32` holds exactly.
fn sampled(fps: impl IntoIterator<Item = usize>) {
    for fps in fps {
        about::set_figures(Figures {
            fps,
            frame_ms: fps as f64 / 64.0,
            ..Figures::default()
        });
    }
}

/// When the newest sample was taken.
fn newest() -> Instant {
    about::readings().at.expect("a sample")
}

/// The window drawn at `now`.
fn drawn_at(s: &mut Settings, now: Instant) -> Scene {
    let (mut scene, config) = (Scene::new(), Config::default());
    with_pen(|pen| s.draw(&mut scene, win(), 1.0, &config, SCREEN, &none(), pen, now));
    scene
}

/// The About area with its Now block in sight, drawn once, which tells
/// each graph's zoom where its columns are, and the block's row.
fn about_shown() -> (Settings, Placed) {
    let mut s = Settings::default();
    show(&mut s, "about.now");
    drawn_at(&mut s, Instant::now());
    let p = show(&mut s, "about.now");
    (s, p)
}

/// The settings' accent, which the graphs are drawn in.
fn accent() -> Rgba {
    Theme::builtin().primary
}

/// A figure's graph as a widget's panel would draw it.
struct Panel<'a> {
    frame: [Point; 2],
    /// The figure's samples, oldest first, the first the one sliding out,
    /// and none where none was taken yet.
    values: &'a [Option<f32>],
    /// The scale's top, and its marks' labels at the half and the top.
    top: f32,
    marks: [&'a str; 2],
    /// How far into the newest sample's while it is drawn.
    shift: f32,
}

impl Panel<'_> {
    /// Drawn with the pointer at `pointer`: its shapes, and the samples the
    /// lit column stands for.
    fn draw(&self, pointer: Option<Point>) -> (Scene, Option<Range<usize>>) {
        let shares: Vec<_> = (self.values.iter())
            .map(|v| v.map(|v| v / self.top))
            .collect();
        let graph = Graph {
            frame: self.frame,
            series: Series::Single(&shares),
            marks: &[(0.0, "0"), (0.5, self.marks[0]), (1.0, self.marks[1])],
            under: Under::Times {
                span: (self.values.len() - 1) as f32 * about::EVERY.as_secs_f32(),
                ago: 0.0,
            },
            colors: [accent(); 2],
            shift: Some(self.shift),
            wash: true,
            taken: about::readings().taken,
            view: None,
        };
        let mut scene = Scene::new();
        let lit = with_pen(|pen| {
            let mut sheet = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), SHIPPED, 1.0);
            graph.draw(&mut sheet, pointer)
        });
        (scene, lit)
    }

    /// The line under it: `said`, and `value`, after "peak" while `peak`.
    fn line(&self, scene: &mut Scene, said: &str, value: &str, peak: bool) {
        let values = [(value.to_owned(), accent())];
        with_pen(|pen| {
            let mut sheet = Sheet::new(scene, pen, Point::new(0.0, 0.0), SHIPPED, 1.0);
            graph::readout(
                &mut sheet,
                self.frame,
                said,
                &[],
                &values,
                Family::Sans.into(),
                peak,
            );
        });
    }
}

/// Where a shape is and its colour, which tell it from the shapes about it.
fn drawn_as(scene: &Scene) -> Vec<([Point; 2], Rgba)> {
    (scene.shapes.iter())
        .map(|s| (s.bounds(), s.color()))
        .collect()
}

/// Whether `scene` holds the shapes of `run`, one after another as `run`
/// has them: each in its place to a hundredth of a pixel, in its colour,
/// and a text with the same pixels, which tell what it says where two
/// texts are as wide.
fn holds(scene: &Scene, run: &Scene) -> bool {
    let near = |a: Point, b: Point| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    let same = |a: &dyn Shape, b: &dyn Shape| {
        let ([a0, a1], [b0, b1]) = (a.bounds(), b.bounds());
        let (said, meant) = (a.coverage().map(|c| c.data), b.coverage().map(|c| c.data));
        a.color() == b.color() && near(a0, b0) && near(a1, b1) && said == meant
    };
    (scene.shapes.windows(run.shapes.len()))
        .any(|drawn| (drawn.iter().zip(&run.shapes)).all(|(a, b)| same(&**a, &**b)))
}

/// The shapes in the accent on `frame`, at any strength: a graph's columns
/// with their wash, its strip and its Live button.
fn in_accent(scene: &Scene, [f0, f1]: [Point; 2]) -> Vec<([Point; 2], Rgba)> {
    let hue = |c: Rgba| (c.r, c.g, c.b);
    (drawn_as(scene).into_iter())
        .filter(|([a, b], c)| {
            hue(*c) == hue(accent()) && a.x >= f0.x && b.x <= f1.x && a.y >= f0.y && b.y <= f1.y
        })
        .collect()
}

/// Three minutes at 60 frames a second, with one sample of 144 in the last
/// of them: the graphs show the last minute, on scales to the round number
/// over its peak.
#[test]
fn each_figure_s_plot_is_a_graph_as_a_panel_draws_it() {
    let mut fps = vec![60; 360];
    fps[300] = 144;
    sampled(fps.iter().copied());
    let (mut s, p) = about_shown();
    let scene = drawn_at(&mut s, newest() + about::EVERY / 4);
    let last = &fps[fps.len() - MINUTE - 1..];
    let rates: Vec<_> = last.iter().map(|&f| Some(f as f32)).collect();
    let times: Vec<_> = last.iter().map(|&f| Some(f as f32 / 64.0)).collect();
    let [of_rates, of_times] = plot_frames(&p);
    for (panel, peak) in [
        (
            Panel {
                frame: of_rates,
                values: &rates,
                top: 200.0,
                marks: ["100", "200"],
                shift: 0.25,
            },
            "144 fps",
        ),
        (
            Panel {
                frame: of_times,
                values: &times,
                top: 5.0,
                marks: ["2.5", "5"],
                shift: 0.25,
            },
            "2.25 ms",
        ),
    ] {
        let (mut graph, lit) = panel.draw(None);
        assert_eq!(lit, None);
        panel.line(&mut graph, "last 60 s", peak, true);
        assert!(graph.shapes.len() > MINUTE / 2, "{}", graph.shapes.len());
        assert!(holds(&scene, &graph), "{peak}");
    }
}

/// The frames a second rise by one a sample, so that a column's value
/// tells which samples it stands for.
#[test]
fn the_column_under_the_pointer_is_lit_and_the_line_tells_it() {
    sampled(0..360);
    let (mut s, p) = about_shown();
    let [frame, _] = plot_frames(&p);
    let at = amid(frame);
    assert!(s.hover(Some(at), win(), &none()));
    assert!(!s.pressable(at, win(), &none()), "nothing to press");
    // The pointer moved along the graph lights another column.
    assert!(s.hover(Some((at.0 + 1.0, at.1)), win(), &none()));
    assert!(s.hover(Some(at), win(), &none()));
    let scene = drawn_at(&mut s, newest() + about::EVERY / 4);
    let values: Vec<f32> = (360 - MINUTE - 1..360).map(|f| f as f32).collect();
    let samples: Vec<_> = values.iter().copied().map(Some).collect();
    let panel = Panel {
        frame,
        values: &samples,
        top: 500.0,
        marks: ["250", "500"],
        shift: 0.25,
    };
    let (mut graph, lit) = panel.draw(Some(Point::new(at.0, at.1)));
    let lit = lit.expect("a column under the pointer");
    // About half a minute back, in the middle of the frame.
    let newest_in_it = values[lit.end - 1];
    assert!((290.0..310.0).contains(&newest_in_it), "{lit:?}");
    // Its newest sample's age: half a second for each sample after it, and
    // the quarter of one since the newest.
    let age = ((values.len() - lit.end) as f32 + 0.25) * about::EVERY.as_secs_f32();
    let value = format!("{newest_in_it} fps");
    panel.line(&mut graph, &graph::ago(age), &value, false);
    assert!(holds(&scene, &graph), "{lit:?} {value}");
    // Off the graph, none is lit, and the line tells the minute's peak.
    assert!(s.hover(Some((at.0, frame[0].y - 20.0)), win(), &none()));
    let scene = drawn_at(&mut s, newest() + about::EVERY / 4);
    let (mut graph, _) = panel.draw(None);
    panel.line(&mut graph, "last 60 s", "359 fps", true);
    assert!(holds(&scene, &graph));
}

/// Before the first sample: the frame, its scale to the least top and its
/// times, and not a column.
#[test]
fn a_figure_without_samples_shows_its_frame_alone() {
    assert_eq!(about::readings().taken, 0, "samples from another test");
    let (mut s, p) = about_shown();
    let scene = drawn_at(&mut s, Instant::now());
    let all = drawn_as(&scene);
    let scales = [(["25", "50"], "0 fps"), (["0.5", "1"], "0.00 ms")];
    for (frame, (marks, peak)) in plot_frames(&p).into_iter().zip(scales) {
        let ground = Theme::builtin().on_surface.alpha(0.035);
        assert!(all.contains(&(frame, ground)), "{marks:?}: no frame");
        assert_eq!(in_accent(&scene, frame), [], "{marks:?}");
        let panel = Panel {
            frame,
            values: &[None; MINUTE + 1],
            top: 1.0,
            marks,
            shift: 1.0,
        };
        let (mut expected, _) = panel.draw(None);
        panel.line(&mut expected, "last 60 s", peak, true);
        assert!(holds(&scene, &expected), "{marks:?}");
    }
}

/// Side by side where each has room for its scale and a minute's columns,
/// and one under the other in a window too narrow for that, the row as
/// much taller.
#[test]
fn narrow_the_tiles_lie_one_under_the_other() {
    let mut s = Settings::default();
    let wide = show(&mut s, "about.now");
    let [[a0, a1], [b0, b1]] = plot_frames(&wide);
    assert!(b0.x > a1.x && (b0.y, b1.y) == (a0.y, a1.y), "side by side");
    let mut s = Settings::default();
    let narrow = show_on(&mut s, SLIM, "about.now");
    let [[c0, c1], [d0, d1]] = plot_frames(&narrow);
    assert!(d0.y > c1.y && (d0.x, d1.x) == (c0.x, c1.x), "stacked");
    let tile = a1.y - a0.y;
    assert_eq!(c1.y - c0.y, tile, "as high as beside one another");
    assert!(narrow.height > wide.height + tile);
    // Both in the group still, each across the block.
    let [g0, g1] = narrow.group;
    assert!(c0.x > g0.x && d1.x < g1.x && d1.y < narrow.top() + narrow.height);
    assert!(
        c1.x - c0.x > (g1.x - g0.x) * 0.8,
        "{c0:?} {c1:?} in {g0:?} {g1:?}"
    );
}

/// The wheel's notch zooms in round the moment under the pointer, here
/// the middle of the minute, which leaves now behind.
#[test]
fn the_wheel_over_a_plot_zooms_that_plot_alone() {
    sampled(0..360);
    let (mut s, p) = about_shown();
    let [fps, time] = plot_frames(&p);
    assert!(!s.animating());
    // On the tile's figure above the graph, and on the line under it.
    for at in [
        (amid(time).0, time[0].y - 20.0),
        (amid(time).0, time[1].y + 20.0),
    ] {
        assert!(!s.zoom(at, win(), -1.0, &none()), "{at:?}");
    }
    assert!(!s.animating());
    assert!(s.zoom(amid(time), win(), -1.0, &none()));
    assert!(s.animating(), "until its springs rest");
    let [of_fps, of_time] = &mut s.plots.0;
    assert!(of_fps.following() && !of_fps.moving());
    assert!(!of_time.following(), "into the past");
    let zoomed = of_time.rest();
    assert_eq!(zoomed.places, 89, "a notch of 1.35 in");
    assert!(matches!(zoomed.end, End::At(_)) && zoomed.view.moved);
    let other = of_fps.rest();
    assert_eq!((other.places, other.end), (MINUTE, End::Behind(0)));
    assert!(!s.animating());
    // The other zooms as far out as the five minutes kept.
    assert!(s.zoom(amid(fps), win(), 20.0, &none()));
    assert_eq!(s.plots.0[0].rest().places, about::KEPT);
}

/// Between two samples, a graph that follows now slides its columns
/// along, and one in the past keeps them where they are, under its Live
/// button.
#[test]
fn a_plot_in_the_past_stands_and_shows_live() {
    sampled(0..360);
    let (mut s, p) = about_shown();
    let frames = plot_frames(&p);
    let buttons = frames.map(|frame| graph::live_button(frame, SHIPPED));
    assert!(s.zoom(amid(frames[1]), win(), -1.0, &none()));
    s.plots.0[1].rest();
    assert!(s.sliding(), "the other follows now still");
    let early = drawn_at(&mut s, newest() + about::EVERY / 4);
    let late = drawn_at(&mut s, newest() + about::EVERY * 3 / 4);
    let [sliding, standing] = frames.map(|f| (in_accent(&early, f), in_accent(&late, f)));
    assert!(sliding.0.len() > MINUTE / 2 && standing.0.len() > MINUTE / 2);
    assert_ne!(sliding.0, sliding.1, "the columns slide");
    assert_eq!(standing.0, standing.1, "the columns stand");
    let live = |scene: &Scene, i: usize| drawn_as(scene).contains(&(buttons[i], accent()));
    assert!(live(&late, 1) && !live(&late, 0));
    assert!(s.pressable(amid(buttons[1]), win(), &none()));
    assert!(!s.pressable(amid(buttons[0]), win(), &none()));
    // Both in the past, nothing slides.
    assert!(s.zoom(amid(frames[0]), win(), -1.0, &none()));
    assert!(!s.sliding());
}

#[test]
fn a_press_on_live_follows_now_again() {
    sampled(0..360);
    let (mut s, p) = about_shown();
    let config = Config::default();
    let [_, frame] = plot_frames(&p);
    let live = amid(graph::live_button(frame, SHIPPED));
    let press = |s: &mut Settings| s.press(live, win(), &config, SCREEN, &none());
    assert_eq!(press(&mut s), Response::Nothing, "none while it follows");
    assert!(s.zoom(amid(frame), win(), -1.0, &none()));
    assert!(!s.plots.0[1].following());
    assert_eq!(press(&mut s), Response::Redraw);
    assert!(s.plots.0[1].following());
    assert!(s.animating(), "on its way back");
    let back = s.plots.0[1].rest();
    assert_eq!(
        (back.places, back.end),
        (89, End::Behind(0)),
        "the span kept"
    );
}

/// As a panel's graph does once its panel has closed: at another area, at
/// what the search found, and as the window closes.
#[test]
fn the_plots_open_at_a_minute_again_after_the_area_was_left() {
    sampled(0..360);
    let (mut s, p) = about_shown();
    let config = Config::default();
    let frames = plot_frames(&p);
    // On the About area, wherever the settings were.
    let zoom = |s: &mut Settings| {
        show(s, "about.now");
        for frame in frames {
            assert!(s.zoom(amid(frame), win(), -2.0, &none()));
        }
    };
    let as_opened = |s: &mut Settings| {
        (s.plots.0.iter_mut()).all(|z| {
            let w = z.rest();
            z.following() && w.places == MINUTE && !w.view.moved
        })
    };
    assert!(as_opened(&mut s));
    zoom(&mut s);
    assert!(!as_opened(&mut s));
    // A press on the area that shows leaves them.
    let area_at = |s: &Settings, i: usize| amid(s.area_rect(i, size()));
    s.press(area_at(&s, ABOUT), win(), &config, SCREEN, &none());
    assert!(!as_opened(&mut s));
    s.press(area_at(&s, area("Clock")), win(), &config, SCREEN, &none());
    assert!(as_opened(&mut s), "another area");
    zoom(&mut s);
    s.cancel();
    assert!(as_opened(&mut s), "the window closed");
    zoom(&mut s);
    search(&mut s, "clock");
    assert!(as_opened(&mut s), "what the search found in its place");
}

/// Scrolled out of the rows' room, the graphs neither slide nor run a
/// zoom's frames, which nobody would see.
#[test]
fn the_plots_have_the_window_drawn_only_while_they_are_in_sight() {
    sampled(0..360);
    let (mut s, p) = about_shown();
    assert!(s.sliding());
    assert!(s.zoom(amid(plot_frames(&p)[0]), win(), 1.0, &none()));
    assert!(s.animating());
    // The last group's row at the foot of a low window's room, the groups
    // in one column.
    let low = (SLIM.0, 360.0);
    let (mut scene, config) = (Scene::new(), Config::default());
    show_on(&mut s, low, "session.cpu_only");
    with_pen(|pen| {
        let now = Instant::now();
        s.draw(
            &mut scene,
            window(low),
            1.0,
            &config,
            SCREEN,
            &none(),
            pen,
            now,
        );
    });
    assert!(!s.sliding() && !s.animating());
    // Another area's part has none to slide.
    let mut s = showing(area("Clock"), 0, &config);
    drawn_at(&mut s, Instant::now());
    assert!(!s.sliding());
}

/// The commit's pill on the Build block starts with tonish's own mark, 13
/// pixels square at a scale of 1, in the text's ink: two commits on a line,
/// each a ring, and a third off it, and nothing in its far corner, which
/// GitHub's mark, a disc, would fill.
#[test]
fn the_board_draws_tonish_s_branch_mark_where_github_s_was() {
    let config = Config::default();
    let mut s = Settings::default();
    let p = show(&mut s, "about.build");
    let (scene, _) = drawn_in(&mut s, size(), &config, &none(), IconSet::Solar);
    let [g0, g1] = p.group;
    let marks: Vec<_> = (scene.shapes.iter())
        .filter_map(|shape| shape.pixels())
        .filter(|px| px.size == (13, 13))
        .filter(|px| {
            let (x, y) = (px.origin.0 as f32, px.origin.1 as f32);
            (g0.x..g1.x).contains(&x) && (p.top()..p.top() + p.height).contains(&y)
        })
        .collect();
    assert_eq!(marks.len(), 1, "one mark in the block");
    let alpha = |x: usize, y: usize| marks[0].rgba[(y * 13 + x) * 4 + 3];
    let rgb = |x: usize, y: usize| &marks[0].rgba[(y * 13 + x) * 4..][..3];
    // The view's 16 units are 13 pixels: the line runs down x = 4, the
    // second commit's ring is around (4, 13), and the corner at (13, 13)
    // is empty.
    let line = alpha(3, 6);
    assert!(line > 150, "the line at {line}");
    let ink = Theme::builtin().on_surface;
    let drawn = rgb(3, 6);
    for (got, want) in drawn.iter().zip([ink.r, ink.g, ink.b]) {
        assert!(got.abs_diff(want) <= 2, "{drawn:?} for {ink:?}");
    }
    let ring = alpha(3, 10);
    assert!(ring < line / 2, "the commit's middle at {ring}");
    assert_eq!(alpha(10, 11), 0, "the corner");
}
