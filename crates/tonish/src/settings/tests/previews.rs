//! The Level Indicator area's previews of the indicator and of its line,
//! drawn by the indicator's own drawing from made-up levels, over the
//! wallpaper, and the Notifications area's of the test notification, drawn
//! by the column's: played as their area opens, at a change of what they
//! draw from and at a press, and still, asking for no frames, once they
//! rest.

use std::time::Duration;

use renderer::Rgba;
use renderer::snapshot::Picture;

use super::*;
use crate::config::{IndicatorPlace, LineEdge, SoundFullscreen};
use crate::icons::symbols::Symbol;
use crate::settings::demo;
use crate::wallpaper;
use crate::widgets::sound::{self, indicator};

const INDICATOR: &str = "sound.~indicator_preview";
const LINE: &str = "sound.~line_preview";
const NOTIFICATION: &str = "notifications.~preview";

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

/// Preview `p`'s box, as wide as `s` measured it when last drawn.
fn area_of(s: &Settings, p: &Placed) -> [Point; 2] {
    let Control::Preview(which) = p.row.control else {
        panic!("{} is no preview", p.row.path);
    };
    s.preview_area(p, which)
}

/// The middles of the icons drawn inside preview `p`, as `s` was last
/// drawn.
fn icons_in(s: &Settings, p: &Placed, icons: &[Drawn]) -> Vec<(Symbol, Point)> {
    let [a, b] = area_of(s, p);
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

// ── The indicator's ──────────────────────────────────────────────────────────

/// At rest, the speakers, the microphone and the sun, each by its icon,
/// hang from the preview's edge, at the made-up levels rather than the
/// sound as it is, here the output muted.
#[test]
fn the_indicator_s_preview_draws_the_box_from_the_example_levels() {
    sound::stand_in((0.1, true), (0.3, true));
    let config = Config::default();
    let (mut s, p) = preview_shown(FLOATING, INDICATOR, &config);
    let (_, icons, _) = rested(&mut s, FLOATING, &config, Instant::now());
    let symbols: Vec<_> = icons_in(&s, &p, &icons).iter().map(|(s, _)| *s).collect();
    assert!(
        matches!(symbols[..], [Symbol::Speaker(_), Symbol::Mic, Symbol::Sun]),
        "{symbols:?}"
    );
    let [_, b] = area_of(&s, &p);
    let (_, at) = icons_in(&s, &p, &icons)[0];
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
    let at = amid(area_of(&s, &p));
    let hit = s.hit(at, FLOATING, &none());
    assert_eq!(hit, Some(Hit::Preview(Preview::Indicator)), "a press on it");
    let card = window(FLOATING);
    assert_eq!(
        s.press(at, card, &config, SCREEN, &none()),
        Response::Redraw
    );
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(s.animating(), "at a press");
    (.., now) = rested(&mut s, FLOATING, &config, now);
    let area_at = |s: &Settings, i: usize| amid(s.area_rect(i, FLOATING));
    s.press(area_at(&s, area("Bar")), card, &config, SCREEN, &none());
    s.press(
        area_at(&s, area("Level Indicator")),
        card,
        &config,
        SCREEN,
        &none(),
    );
    assert!(s.placed(FLOATING, INDICATOR).is_some());
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(s.animating(), "as its area opens again");
}

/// The Indicator preview at a change of the box's colours and not of the
/// line's, which it doesn't draw, and the line's the other way round.
#[test]
fn each_preview_replays_at_its_own_colours_and_not_at_the_other_s() {
    for (path, own, other) in [
        (INDICATOR, "sound.output_color", "sound.line_output_color"),
        (LINE, "sound.line_track_color", "sound.amplified_color"),
    ] {
        let mut config = Config::default();
        let (mut s, _) = preview_shown(FLOATING, path, &config);
        let (.., now) = rested(&mut s, FLOATING, &config, Instant::now());
        (row(other).set)(&mut config, &Value::Text("good".into()));
        drawn_at(&mut s, FLOATING, &config, now);
        assert!(!s.animating(), "{path} at {other}");
        (row(own).set)(&mut config, &Value::Text("good".into()));
        drawn_at(&mut s, FLOATING, &config, now);
        assert!(s.animating(), "{path} at {own}");
    }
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

/// As wide as the frame and the box across, as measured in the bar's font,
/// with 160 px beside them, from the group's inset, at every size and
/// frame; and as tall as the box with 24 px over and under it.
#[test]
fn the_indicator_s_preview_is_as_wide_as_the_box_and_its_room() {
    for (scale, frame) in [(1.0, 0.0), (2.0, 0.0), (1.0, 6.0)] {
        let mut config = Config::default();
        (config.sound.indicator_scale, config.frame.width) = (scale, frame);
        let (mut s, p) = preview_shown(FLOATING, INDICATOR, &config);
        drawn_at(&mut s, FLOATING, &config, Instant::now());
        let look = indicator::Look::new(&config);
        let (across, _) = with_pen(|pen| look.measure(pen.fonts, look.kinds(true, true).len()));
        let [a, b] = area_of(&s, &p);
        assert_eq!(a.x, p.group[0].x + p.m.inset(), "{scale} {frame}");
        let wide = frame + across + 160.0;
        assert!((b.x - a.x - wide).abs() < 0.01, "{} for {wide}", b.x - a.x);
        assert_eq!(b.y - a.y, look.most_hung() + 48.0, "{scale} {frame}");
    }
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
        let [a, b] = area_of(&s, &p);
        let (_, speakers) = icons_in(&s, &p, &icons)[0];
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

// ── The line's ───────────────────────────────────────────────────────────────

/// The line's preview as `config` has it, at rest, and its box.
fn line_preview(config: &Config) -> (Picture, [Point; 2]) {
    let (mut s, p) = preview_shown(FLOATING, LINE, config);
    let (scene, ..) = rested(&mut s, FLOATING, config, Instant::now());
    (
        Picture::paint(FLOATING, 1.0, &scene.shapes),
        area_of(&s, &p),
    )
}

/// 320 px wide from the group's inset, a monitor sixteen by nine, in a
/// window with room for more and in one as large as the monitor.
#[test]
fn the_line_s_preview_is_no_wider_than_320() {
    let config = Config::default();
    for size in [FLOATING, SCREEN] {
        let (s, p) = preview_shown(size, LINE, &config);
        let [a, b] = area_of(&s, &p);
        assert!(p.group[1].x - p.group[0].x > 400.0, "{size:?}");
        assert_eq!(a.x, p.group[0].x + p.m.inset(), "{size:?}");
        assert_eq!((b.x - a.x, b.y - a.y), (320.0, 180.0), "{size:?}");
    }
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

// ── The notification's ───────────────────────────────────────────────────────

/// The boxes of the texts drawn inside `[a, b]`, top to bottom and left to
/// right, from the corner of the first.
fn texts_in(scene: &Scene, [a, b]: [Point; 2]) -> Vec<[f32; 4]> {
    let mut boxes: Vec<[Point; 2]> = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .map(|s| s.bounds())
        .filter(|&r| inside(r, [a, b]))
        .collect();
    boxes.sort_by(|[p, _], [q, _]| (p.y, p.x).partial_cmp(&(q.y, q.x)).unwrap());
    let Some(&[o, _]) = boxes.first() else {
        return Vec::new();
    };
    (boxes.iter())
        .map(|[p, q]| [p.x - o.x, p.y - o.y, q.x - o.x, q.y - o.y])
        .collect()
}

/// The test notification as the column draws it on a surface of its own
/// under `config`, come out at `start` and at rest: the boxes of its
/// texts, as [`texts_in`] has them.
fn as_the_column_draws_it(config: &Config, start: Instant) -> Vec<[f32; 4]> {
    use crate::widgets::notifications::column::{self, Column, Hang};
    use crate::widgets::notifications::server;
    with_pen(|pen| {
        let n = server::test_notification();
        let mut c = Column::example(n, config, pen.fonts, start);
        for i in 1..=180 {
            c.step(start + Duration::from_secs_f32(i as f32 / 60.0));
        }
        assert!(!c.moving());
        let bar = crate::liquid::Edge {
            side: engine::Side::Below,
            edge: config.bar.thickness,
            overlap: 0.0,
            screen: SCREEN,
            straight: (0.0, SCREEN.0),
            bar: None,
        };
        let hang = Hang::round(bar, SCREEN.0 / 2.0, c.look(), c.rest());
        let spec = column::surface(&c, &hang);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        let mut scene = Scene::new();
        column::draw(&mut scene, pen, &c, &hang, size, pen.theme.surface, start);
        texts_in(&scene, window(size))
    })
}

/// Its texts where the column has them, wherever it hangs, under the
/// shipped look and under one with every size changed: none drawn in a
/// look of its own.
#[test]
fn the_notification_preview_draws_what_the_column_draws() {
    let mut drawn = Vec::new();
    for (width, lines) in [(380.0, 2.0), (300.0, 4.0)] {
        let mut config = Config::default();
        (config.notifications.width, config.notifications.lines) = (width, lines);
        let (mut s, p) = preview_shown(FLOATING, NOTIFICATION, &config);
        let start = Instant::now();
        let (scene, ..) = rested(&mut s, FLOATING, &config, start);
        let p = s.placed(FLOATING, p.row.path).unwrap();
        let texts = texts_in(&scene, area_of(&s, &p));
        assert!(texts.len() >= 5, "{width}: {texts:?}");
        // Text stands on whole pixels, which the column's corner on its own
        // surface and in the preview round to apart.
        let column = as_the_column_draws_it(&config, start);
        let same = (texts.iter().zip(&column))
            .all(|(a, b)| a.iter().zip(b).all(|(a, b)| about(*a, *b, 1.0)));
        assert!(
            same && texts.len() == column.len(),
            "{width}: {texts:?} {column:?}"
        );
        drawn.push(texts);
    }
    assert_ne!(drawn[0], drawn[1]);
}

/// Under the bell, right of the middle, as shipped; from the stretch's
/// start, its middle or its end, as `from` says.
#[test]
fn the_notification_preview_hangs_where_from_says() {
    let mut lefts = Vec::new();
    for from in ["start", "middle", "bell", "end"] {
        let mut config = Config::default();
        (row("notifications.from").set)(&mut config, &Value::Text(from.into()));
        let (mut s, _) = preview_shown(FLOATING, NOTIFICATION, &config);
        let (scene, icons, _) = rested(&mut s, FLOATING, &config, Instant::now());
        let p = s.placed(FLOATING, NOTIFICATION).unwrap();
        let r @ [a, b] = area_of(&s, &p);
        let left = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some() && inside(s.bounds(), r))
            .map(|s| s.bounds()[0].x)
            .fold(f32::INFINITY, f32::min);
        lefts.push((left - a.x) / (b.x - a.x));
        let bells: Vec<_> = (icons_in(&s, &p, &icons).into_iter())
            .filter(|(symbol, _)| *symbol == Symbol::Bell)
            .collect();
        let [(_, bell)] = bells[..] else {
            panic!("{from}: one bell on the bar: {bells:?}");
        };
        assert!(about((bell.x - a.x) / (b.x - a.x), 0.7, 0.01), "{from}");
    }
    assert!(lefts.is_sorted() && lefts[0] < 0.1, "{lefts:?}");
    assert!(lefts[1] < lefts[2], "the bell is right of the middle");
}

/// Off the bar, the stretch is of the side `edge` names, with no bar and
/// no bell on it: the notification's text lies nearer that side of the
/// picture than the one across, and across the middle of the other way.
#[test]
fn the_preview_draws_the_column_on_its_edge() {
    for edge in ["top", "right", "bottom", "left"] {
        let mut config = Config::default();
        (row("notifications.edge").set)(&mut config, &Value::Text(edge.into()));
        let (mut s, _) = preview_shown(FLOATING, NOTIFICATION, &config);
        let (scene, icons, _) = rested(&mut s, FLOATING, &config, Instant::now());
        let p = s.placed(FLOATING, NOTIFICATION).unwrap();
        let r @ [a, b] = area_of(&s, &p);
        let bells = (icons_in(&s, &p, &icons).into_iter())
            .filter(|(symbol, _)| *symbol == Symbol::Bell)
            .count();
        assert_eq!(bells, 0, "{edge}: no bar");
        let texts: Vec<_> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some() && inside(s.bounds(), r))
            .map(|s| s.bounds())
            .collect();
        assert!(texts.len() >= 3, "{edge}: {texts:?}");
        let lo = |f: fn(&Point) -> f32| {
            texts
                .iter()
                .map(|[p, _]| f(p))
                .fold(f32::INFINITY, f32::min)
        };
        let hi = |f: fn(&Point) -> f32| texts.iter().map(|[_, q]| f(q)).fold(0.0, f32::max);
        // The room on each side of the text: left, right, above, below.
        let (left, right) = (lo(|p| p.x) - a.x, b.x - hi(|p| p.x));
        let (above, below) = (lo(|p| p.y) - a.y, b.y - hi(|p| p.y));
        let (near, far, beside) = match edge {
            "top" => (above, below, (left, right)),
            "bottom" => (below, above, (left, right)),
            "left" => (left, right, (above, below)),
            _ => (right, left, (above, below)),
        };
        assert!(near < far, "{edge}: {near} {far}");
        if matches!(edge, "top" | "bottom") {
            assert!(beside.0 > 40.0 && beside.1 > 40.0, "{edge}: {beside:?}");
        }
    }
}

/// As it first shows, then not at a change of nothing it draws from, but
/// at a change of the notification's look or of where it comes out, and
/// at a press on it; out and still in between, frame after frame.
#[test]
fn the_preview_plays_at_a_change_then_rests() {
    let mut config = Config::default();
    let (mut s, _) = preview_shown(FLOATING, NOTIFICATION, &config);
    let start = Instant::now();
    drawn_at(&mut s, FLOATING, &config, start);
    assert!(s.animating(), "as it first shows");
    let (.., mut now) = rested(&mut s, FLOATING, &config, start);
    for i in 0..30 {
        drawn_at(
            &mut s,
            FLOATING,
            &config,
            now + Duration::from_millis(17 * i),
        );
        assert!(!s.animating(), "{i}");
    }
    (row("clock.format").set)(&mut config, &Value::Text("%H".into()));
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(!s.animating(), "clock.format");
    let changes: [(&str, Value); 4] = [
        ("notifications.width", Value::Number(300.0)),
        ("notifications.lines", Value::Number(4.0)),
        ("notifications.from", Value::Text("start".into())),
        ("notifications.edge", Value::Text("bottom".into())),
    ];
    for (path, value) in changes {
        (row(path).set)(&mut config, &value);
        drawn_at(&mut s, FLOATING, &config, now);
        assert!(s.animating(), "{path}");
        (.., now) = rested(&mut s, FLOATING, &config, now);
    }
    let p = s.placed(FLOATING, NOTIFICATION).unwrap();
    let at = amid(area_of(&s, &p));
    let hit = s.hit(at, FLOATING, &none());
    assert_eq!(hit, Some(Hit::Preview(Preview::Notification)));
    let card = window(FLOATING);
    assert_eq!(
        s.press(at, card, &config, SCREEN, &none()),
        Response::Redraw
    );
    drawn_at(&mut s, FLOATING, &config, now);
    assert!(s.animating(), "at a press");
    rested(&mut s, FLOATING, &config, now);
}

/// With no line along it to drain, it rests once it has swelled in,
/// rather than asking for frames while its time drains unseen.
#[test]
fn without_time_left_the_preview_rests_once_it_is_out() {
    let mut rests = Vec::new();
    for show in [true, false] {
        let mut config = Config::default();
        config.notifications.time_left.show = show;
        let (mut s, _) = preview_shown(FLOATING, NOTIFICATION, &config);
        let start = Instant::now();
        let (.., at) = rested(&mut s, FLOATING, &config, start);
        rests.push(at - start);
    }
    let [draining, out] = rests[..] else {
        unreachable!("two settings");
    };
    // The shipped five seconds, drained until 0.6 of them is left.
    assert!(draining >= Duration::from_secs(2), "{draining:?}");
    assert!(out < Duration::from_millis(1500), "{out:?}");
}

/// Across the column, from the group's inset, and as high as the bar and
/// the notification under it.
#[test]
fn the_notification_preview_runs_across_the_part() {
    let config = Config::default();
    let (mut s, _) = preview_shown(SCREEN, NOTIFICATION, &config);
    rested(&mut s, SCREEN, &config, Instant::now());
    let p = s.placed(SCREEN, NOTIFICATION).unwrap();
    let [a, b] = area_of(&s, &p);
    assert_eq!((p.group[0].x, p.group[1].x), s.column(SCREEN));
    let inset = p.m.inset();
    assert_eq!((a.x, b.x), (p.group[0].x + inset, p.group[1].x - inset));
    assert!(b.y - a.y > config.bar.thickness + 100.0, "{}", b.y - a.y);
}

// ── The wallpaper ────────────────────────────────────────────────────────────

/// Has the pictures show a wallpaper whose colour says where on the
/// monitor each of its pixels is: red across, from 0 at the left side to
/// 255 at the right, and green down.
fn pretend_wallpaper() {
    wallpaper::pretend_picture((480, 270), SCREEN, |x, y| {
        [(x * 255 / 479) as u8, (y * 255 / 269) as u8, 0, 255]
    });
}

/// A picture drawn as it is: its corner, its size in pixels, and its
/// pixels in straight RGBA.
struct Shown {
    at: Point,
    size: (usize, usize),
    rgba: Vec<u8>,
}

impl Shown {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.size.0 + x) * 4;
        self.rgba[i..i + 4].try_into().unwrap()
    }

    /// Where on the monitor of [`pretend_wallpaper`] its pixel at `(x, y)`
    /// is, in tonish's pixels.
    fn on_monitor(&self, x: usize, y: usize) -> (f32, f32) {
        let [r, g, ..] = self.at(x, y);
        (r as f32 / 255.0 * SCREEN.0, g as f32 / 255.0 * SCREEN.1)
    }
}

/// The pictures drawn inside `[a, b]` larger than an icon, which the
/// indicator's are drawn as too.
fn pictures_in(scene: &Scene, [a, b]: [Point; 2]) -> Vec<Shown> {
    (scene.shapes.iter())
        .filter(|s| inside(s.bounds(), [a, b]))
        .filter_map(|s| {
            let px = s.pixels().filter(|px| px.size.0.min(px.size.1) > 32)?;
            Some(Shown {
                at: s.bounds()[0],
                size: px.size,
                rgba: px.rgba.to_vec(),
            })
        })
        .collect()
}

/// Whether `a` is within `by` of `b`.
fn about(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by
}

/// The stretch of the monitor's right side behind the box, a pixel of the
/// monitor's to each of the preview's: its first column as far in from the
/// right side as the preview is wide, its last at the right side, and its
/// rows as far down the monitor as the box is at its place; round as the
/// preview is.
#[test]
fn the_indicator_s_preview_draws_the_wallpaper_behind_the_box_at_1_1() {
    pretend_wallpaper();
    for place in [
        IndicatorPlace::Top,
        IndicatorPlace::Middle,
        IndicatorPlace::Bottom,
    ] {
        let mut config = Config::default();
        config.sound.indicator_place = place;
        let (mut s, p) = preview_shown(FLOATING, INDICATOR, &config);
        let (scene, ..) = rested(&mut s, FLOATING, &config, Instant::now());
        let r @ [a, b] = area_of(&s, &p);
        let [shown] = &pictures_in(&scene, r)[..] else {
            panic!("{place:?}: one picture");
        };
        let (w, h) = (b.x - a.x, b.y - a.y);
        assert_eq!(shown.size, (w.round() as usize, h.round() as usize));
        assert!(about(shown.at.x, a.x, 0.5) && about(shown.at.y, a.y, 0.5));
        let (last_x, last_y) = (shown.size.0 - 1, shown.size.1 - 1);
        let top = match place {
            IndicatorPlace::Top => 0.0,
            IndicatorPlace::Middle => (SCREEN.1 - h) / 2.0,
            IndicatorPlace::Bottom => SCREEN.1 - h,
        };
        let (first, last) = (
            shown.on_monitor(1, 20),
            shown.on_monitor(last_x, last_y - 20),
        );
        assert!(about(first.0, SCREEN.0 - w, 8.0), "{place:?}: {first:?}");
        assert!(about(last.0, SCREEN.0, 8.0), "{place:?}: {last:?}");
        assert!(about(first.1, top + 20.0, 8.0), "{place:?}: {first:?}");
        assert!(about(last.1, top + h - 20.0, 8.0), "{place:?}: {last:?}");
        assert_eq!(shown.at(0, 0)[3], 0, "{place:?}: round");
    }
}

/// Inside its bezel, the whole of the monitor scaled down, cut to the
/// picture's proportions from the middle: from its left side to its right
/// and the middle of its height; and the line along its edge over it.
#[test]
fn the_line_s_preview_draws_the_whole_wallpaper_inside_its_bezel() {
    pretend_wallpaper();
    let config = Config::default();
    let (mut s, p) = preview_shown(FLOATING, LINE, &config);
    let (scene, ..) = rested(&mut s, FLOATING, &config, Instant::now());
    let r @ [a, b] = area_of(&s, &p);
    let [shown] = &pictures_in(&scene, r)[..] else {
        panic!("one picture");
    };
    let bezel = demo::BEZEL;
    let (w, h) = (b.x - a.x - 2.0 * bezel, b.y - a.y - 2.0 * bezel);
    assert_eq!(shown.size, (w as usize, h as usize));
    assert!(about(shown.at.x, a.x + bezel, 0.5) && about(shown.at.y, a.y + bezel, 0.5));
    let tall = h * (SCREEN.0 / w).min(SCREEN.1 / h);
    let (last_x, last_y) = (shown.size.0 - 1, shown.size.1 - 1);
    let (first, last) = (shown.on_monitor(0, 0), shown.on_monitor(last_x, last_y));
    assert!(
        about(first.0, 0.0, 8.0) && about(last.0, SCREEN.0, 8.0),
        "{first:?} {last:?}"
    );
    let top = (SCREEN.1 - tall) / 2.0;
    assert!(about(first.1, top, 8.0), "{first:?} from {top}");
    assert!(
        about(last.1, SCREEN.1 - top, 8.0),
        "{last:?} to {}",
        SCREEN.1 - top
    );
    let picture = Picture::paint(FLOATING, 1.0, &scene.shapes);
    let x = a.x + (b.x - a.x) * 0.1;
    assert_eq!(rows_in(&picture, x, (b.y - 24.0, b.y), accent()).len(), 3);
}

/// The Indicator preview on the desk's colour, and the line's over a film's
/// still, its night sky in its corner, neither with a picture.
#[test]
fn without_a_wallpaper_the_previews_paint_as_before() {
    let config = Config::default();
    let desk = with_pen(|pen| demo::desk(pen.theme));
    let sky = Rgba::from_hex(0x151b2b, 1.0);
    for (path, color) in [(INDICATOR, desk), (LINE, sky)] {
        let (mut s, p) = preview_shown(FLOATING, path, &config);
        let (scene, ..) = rested(&mut s, FLOATING, &config, Instant::now());
        let r @ [a, _] = area_of(&s, &p);
        assert!(pictures_in(&scene, r).is_empty(), "{path}");
        let picture = Picture::paint(FLOATING, 1.0, &scene.shapes);
        let at = rows_in(&picture, a.x + 16.0, (a.y + 16.0, a.y + 17.0), color);
        assert_eq!(at.len(), 1, "{path}");
    }
}
