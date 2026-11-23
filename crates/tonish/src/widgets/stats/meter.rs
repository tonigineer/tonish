//! The meters the system and GPU widgets draw on the bar, in the look
//! `widgets.meter_style` gives every one, sized from the icons beside them:
//! as tall as an icon's ink rather than its box, and as thick as a few of
//! its lines, so that a meter reads as one of the icons. The panels keep
//! `sheet::draw_meter`, since their meters stand beside text rather than
//! an icon.
//!
//! Here rather than in `widgets/` while this is the only widget with a
//! meter on the bar.

use std::f32::consts::{FRAC_PI_2, TAU};

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};

use crate::config::{MeterStyle, Widgets};
use crate::icons::symbols::{FAINT, ink};
use crate::theme::Theme;

/// How the room round a ring's picture grows on each side, in logical
/// pixels before the widget is scaled, and how large the picture is drawn
/// inside it, of the icons' box: enough for the ring to clear its ink.
pub(super) const RING_ROOM: f32 = 1.0;
pub(super) const RING_PICTURE: f32 = 0.8;

/// The settings every meter on the bar takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Meters {
    pub style: MeterStyle,
    /// In `icons.color`'s words, as `widgets.meter_color` has it.
    pub color: String,
}

impl Meters {
    pub fn from_config(widgets: &Widgets) -> Self {
        Self {
            style: widgets.meter_style,
            color: widgets.meter_color.clone(),
        }
    }
}

/// What a figure's meter is drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Paints {
    /// The icon's colour, as the picture beside the meter is drawn: the
    /// alert colour while the figure is hot, as the picture turns.
    pub icon: Rgba,
    pub fill: Rgba,
}

/// Figure `i`'s paints, its icon `rest` at rest, `hot` from its widget's
/// `alert` share on.
pub(super) fn paints(meters: &Meters, theme: &Theme, rest: Rgba, i: usize, hot: bool) -> Paints {
    Paints {
        icon: if hot { theme.alert } else { rest },
        fill: fill(&meters.color, theme, i, hot),
    }
}

/// Figure `i`'s reading in `color`, in `icons.color`'s words, where
/// "accent" pairs the accent for the first figure with the second colour
/// for the memory, as the panels pair them too.
pub(super) fn fill(color: &str, theme: &Theme, i: usize, hot: bool) -> Rgba {
    match color {
        _ if hot => theme.alert,
        "accent" if i == 0 => theme.primary,
        "accent" => theme.secondary,
        word => ink(word, theme),
    }
}

/// How thick a meter in `style` is across, with the icons' lines `line`
/// wide. A ring takes no room of its own, since it goes round the picture.
pub(super) fn across(style: MeterStyle, line: f32) -> f32 {
    line * match style {
        MeterStyle::Slim => 3.0,
        MeterStyle::Rail => 2.2,
        MeterStyle::Duotone | MeterStyle::Broken => 6.0,
        MeterStyle::Ring => 0.0,
    }
}

/// A meter in `style` in `room`, read from its start, its left or, upright,
/// its bottom, to `share`, or without one its track alone. `line` is the
/// icons' line, and `unit` one of the 24 units of their drawing, in logical
/// pixels. A ring is drawn round the picture whose room `room` is.
pub(super) fn draw(
    scene: &mut Scene,
    style: MeterStyle,
    room: [Point; 2],
    upright: bool,
    share: Option<f32>,
    (line, unit): (f32, f32),
    paints: Paints,
) {
    let [p0, p1] = room;
    let (long, thick) = if upright {
        (p1.y - p0.y, p1.x - p0.x)
    } else {
        (p1.x - p0.x, p1.y - p0.y)
    };
    let share = share.map(|s| s.clamp(0.0, 1.0)).filter(|s| *s > 0.0);
    let icon = paints.icon;
    // The reading, `inset` in from the room's edges, never shorter than its
    // own round ends, so that a little shows as a dot rather than a sliver.
    let reading = |scene: &mut Scene, inset: f32| {
        if let Some(s) = share {
            let end = inset + ((long - 2.0 * inset) * s).max(thick - 2.0 * inset);
            let part = span(room, upright, [inset, end.min(long - inset)], inset);
            scene.push(pill(part, paints.fill));
        }
    };
    match style {
        MeterStyle::Slim => {
            scene.push(pill(room, icon.faded(0.3)));
            reading(scene, 0.0);
        }
        MeterStyle::Rail => {
            let track = span(room, upright, [0.0, long], (thick - line) / 2.0);
            scene.push(pill(track, icon.faded(0.55)));
            reading(scene, 0.0);
        }
        MeterStyle::Duotone => {
            // The outline is centred on the edge of a pill half a line in,
            // so that its outer edge is the room's.
            let frame = span(room, upright, [line / 2.0, long - line / 2.0], line / 2.0);
            scene.push(pill(frame, icon.faded(FAINT)));
            scene.push(pill(frame, Rgba::from_hex(0, 0.0)).outline(line, icon));
            reading(scene, 1.6 * line);
        }
        MeterStyle::Broken => {
            let frame = span(room, upright, [line / 2.0, long - line / 2.0], line / 2.0);
            let [f0, f1] = frame;
            let r = (thick - line) / 2.0;
            // The gap ends where the far end meets the side after it,
            // clockwise, which is as near the corner as an exact distance
            // can put it: on the straight side, the ends would no longer
            // lie on the round end the sweep turns about. A pill turned
            // the other way, shorter than it is thick, keeps its outline
            // whole.
            let (pivot, from) = if upright {
                (Point::new((f0.x + f1.x) / 2.0, f0.y + r), 0.0)
            } else {
                (Point::new(f1.x - r, (f0.y + f1.y) / 2.0), FRAC_PI_2)
            };
            let turn = if long > thick {
                TAU - 4.0 * unit / r
            } else {
                TAU
            };
            scene.push(Arc::new(frame, line, Sweep { pivot, from, turn }, icon));
            reading(scene, 1.6 * line);
        }
        MeterStyle::Ring => {
            let center = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
            // The reading's outer edge on the room's.
            let r = thick.min(long) / 2.0 - 0.9 * line;
            let track = Circle {
                center,
                r,
                color: Rgba::from_hex(0, 0.0),
            };
            scene.push(track.outline(line, icon.faded(0.32)));
            if let Some(s) = share {
                let circle = [
                    Point::new(center.x - r, center.y - r),
                    Point::new(center.x + r, center.y + r),
                ];
                let sweep = Sweep {
                    pivot: center,
                    from: FRAC_PI_2,
                    turn: s * TAU,
                };
                scene.push(Arc::new(circle, 1.8 * line, sweep, paints.fill));
            }
        }
    }
}

/// The part of `room` from `a` to `b` along it, from its start, and
/// `inset` in from either side across it.
fn span([p0, p1]: [Point; 2], upright: bool, [a, b]: [f32; 2], inset: f32) -> [Point; 2] {
    if upright {
        [
            Point::new(p0.x + inset, p1.y - b),
            Point::new(p1.x - inset, p1.y - a),
        ]
    } else {
        [
            Point::new(p0.x + a, p0.y + inset),
            Point::new(p0.x + b, p1.y - inset),
        ]
    }
}

/// A box round to half its shorter side.
fn pill([p0, p1]: [Point; 2], color: Rgba) -> RoundedRect {
    let r = (p1.x - p0.x).min(p1.y - p0.y) / 2.0;
    RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color,
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    /// The icons' line, and one of their units, in logical pixels: about
    /// a Solar icon's in a box of 15.
    const LINE: f32 = 0.8;
    const UNIT: f32 = 0.5;

    fn icon() -> Rgba {
        Rgba::from_hex(0x204060, 0.9)
    }

    fn reading() -> Rgba {
        Rgba::from_hex(0xe08020, 1.0)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn room(x0: f32, y0: f32, x1: f32, y1: f32) -> [Point; 2] {
        [Point::new(x0, y0), Point::new(x1, y1)]
    }

    fn same(a: [Point; 2], b: [Point; 2]) -> bool {
        close(a[0].x, b[0].x)
            && close(a[0].y, b[0].y)
            && close(a[1].x, b[1].x)
            && close(a[1].y, b[1].y)
    }

    /// A meter in `style` in `room`, its picture in [`icon`] and its
    /// reading in [`reading`].
    fn drawn(style: MeterStyle, room: [Point; 2], upright: bool, share: Option<f32>) -> Scene {
        let mut scene = Scene::new();
        let paints = Paints {
            icon: icon(),
            fill: reading(),
        };
        draw(
            &mut scene,
            style,
            room,
            upright,
            share,
            (LINE, UNIT),
            paints,
        );
        scene
    }

    /// The box round every shape drawn.
    fn extent(scene: &Scene) -> [Point; 2] {
        let mut all = room(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for [a, b] in scene.shapes.iter().map(|s| s.bounds()) {
            all = room(
                all[0].x.min(a.x),
                all[0].y.min(a.y),
                all[1].x.max(b.x),
                all[1].y.max(b.y),
            );
        }
        all
    }

    /// The point on the circle `r` round `c` at `angle`, clockwise from
    /// three o'clock.
    fn on(c: Point, r: f32, angle: f32) -> Point {
        Point::new(c.x + r * angle.cos(), c.y + r * angle.sin())
    }

    /// Slim and Rail are a few of the icons' lines thick, Duotone and
    /// Broken twice Slim's, to hold a reading inside their outline, and a
    /// ring none, since it goes round the picture. In that room, each fills
    /// it, its track or its outline one line of the icons.
    #[test]
    fn every_meter_s_thickness_is_lines_of_its_icon() {
        use MeterStyle::*;
        for (style, lines) in [
            (Slim, 3.0),
            (Rail, 2.2),
            (Duotone, 6.0),
            (Broken, 6.0),
            (Ring, 0.0),
        ] {
            assert!(close(across(style, LINE), lines * LINE), "{style:?}");
        }
        for style in [Slim, Rail, Duotone, Broken] {
            let r = room(0.0, 0.0, 40.0, across(style, LINE));
            let scene = drawn(style, r, false, Some(1.0));
            assert!(same(extent(&scene), r), "{style:?}: {:?}", extent(&scene));
        }
        let rail = drawn(Rail, room(0.0, 0.0, 40.0, 2.2 * LINE), false, None);
        let [t0, t1] = rail.shapes[0].bounds();
        assert!(close(t1.y - t0.y, LINE) && close(t0.y, 0.6 * LINE));
        for style in [Duotone, Broken] {
            let thick = across(style, LINE);
            let scene = drawn(style, room(0.0, 0.0, 40.0, thick), false, None);
            let outline = scene.shapes.iter().find(|s| s.color() == icon()).unwrap();
            for (y, d) in [(0.0, 0.0), (LINE / 2.0, -LINE / 2.0), (LINE, 0.0)] {
                let at = outline.distance(Point::new(20.0, y));
                assert!(close(at, d), "{style:?} at {y}: {at}");
            }
        }
    }

    /// Drawn from the left, or upright from the bottom, as long as its
    /// share of the room, but at a small share as long as it is thick, so
    /// that a little shows as a dot rather than a sliver; and inside
    /// Duotone's outline, 1.6 lines in from the room's edge.
    #[test]
    fn a_reading_fills_from_the_start_and_never_shorter_than_its_round_end() {
        use MeterStyle::*;
        let filled = |style, r, upright, share| {
            let scene = drawn(style, r, upright, Some(share));
            let last = scene.shapes.last().unwrap();
            assert_eq!(last.color(), reading(), "{style:?} at {share}");
            last.bounds()
        };
        let along = room(10.0, 4.0, 50.0, 6.4);
        assert!(same(
            filled(Slim, along, false, 0.5),
            room(10.0, 4.0, 30.0, 6.4)
        ));
        assert!(same(
            filled(Slim, along, false, 0.01),
            room(10.0, 4.0, 12.4, 6.4)
        ));
        assert!(same(filled(Slim, along, false, 1.5), along));
        let upright = room(10.0, 4.0, 12.4, 44.0);
        assert!(same(
            filled(Slim, upright, true, 0.25),
            room(10.0, 34.0, 12.4, 44.0)
        ));
        assert!(same(
            filled(Rail, upright, true, 0.01),
            room(10.0, 41.6, 12.4, 44.0)
        ));
        let inset = 1.6 * LINE;
        let frame = room(10.0, 4.0, 50.0, 4.0 + 6.0 * LINE);
        let half = 10.0 + inset + (40.0 - 2.0 * inset) / 2.0;
        let inside = room(10.0 + inset, 4.0 + inset, half, 4.0 + 6.0 * LINE - inset);
        assert!(same(filled(Duotone, frame, false, 0.5), inside));
        assert!(same(filled(Broken, frame, false, 0.5), inside));
        // With nothing read, or none, the track alone.
        for share in [Some(0.0), None] {
            let scene = drawn(Slim, along, false, share);
            assert_eq!(scene.shapes.len(), 1, "{share:?}");
            assert_ne!(scene.shapes[0].color(), reading());
        }
    }

    #[test]
    fn slim_s_and_rail_s_tracks_are_the_icon_s_colour_faded() {
        let along = room(0.0, 0.0, 40.0, 3.0 * LINE);
        let slim = drawn(MeterStyle::Slim, along, false, Some(0.5));
        let rail = drawn(MeterStyle::Rail, along, false, Some(0.5));
        assert_eq!(slim.shapes[0].color(), icon().faded(0.3));
        assert_eq!(rail.shapes[0].color(), icon().faded(0.55));
        for scene in [slim, rail] {
            assert_eq!(scene.shapes.len(), 2);
            assert_eq!(scene.shapes[1].color(), reading());
        }
    }

    /// The fill is the icon's colour at [`FAINT`], which the Duotone
    /// icons' fill is drawn at too; Broken has none.
    #[test]
    fn duotone_fills_its_outline_as_faintly_as_duotone_icons() {
        let frame = room(0.0, 0.0, 40.0, 6.0 * LINE);
        let duotone = drawn(MeterStyle::Duotone, frame, false, None);
        let colors: Vec<_> = duotone.shapes.iter().map(|s| s.color()).collect();
        assert_eq!(colors, [icon().faded(FAINT), icon()]);
        let inside = duotone.shapes[0].distance(Point::new(20.0, 3.0 * LINE));
        assert!(inside < -LINE, "{inside}");
        let broken = drawn(MeterStyle::Broken, frame, false, None);
        let colors: Vec<_> = broken.shapes.iter().map(|s| s.color()).collect();
        assert_eq!(colors, [icon()]);
    }

    /// As the picture beside it turns, whatever colour the reading has.
    #[test]
    fn a_hot_figure_draws_its_outline_in_the_alert_colour() {
        let t = Theme::builtin();
        for color in ["accent", "text", "#3080c0"] {
            let meters = Meters {
                style: MeterStyle::Duotone,
                color: color.into(),
            };
            let rest = paints(&meters, &t, icon(), 0, false);
            assert_eq!(rest.icon, icon(), "{color}");
            let hot = paints(&meters, &t, icon(), 0, true);
            assert_eq!((hot.icon, hot.fill), (t.alert, t.alert), "{color}");
            let frame = room(0.0, 0.0, 40.0, 6.0 * LINE);
            for style in [MeterStyle::Duotone, MeterStyle::Broken] {
                let mut scene = Scene::new();
                draw(&mut scene, style, frame, false, None, (LINE, UNIT), hot);
                let outline = scene.shapes.last().unwrap();
                assert!(outline.distance(Point::new(20.0, LINE / 2.0)) < 0.0);
                assert_eq!(outline.color(), t.alert, "{style:?}");
            }
        }
    }

    /// Four of the icons' units, along the line, end where the far end
    /// meets the side after it, clockwise: along the bar, round from about
    /// five o'clock to six, and upright from one to three.
    #[test]
    fn broken_s_outline_stops_four_units_short_at_its_far_end() {
        let thick = 6.0 * LINE;
        // The middle of the line round its far end.
        let r = (thick - LINE) / 2.0;
        let gap = 4.0 * UNIT / r;
        for (upright, r0, pivot, end) in [
            (
                false,
                room(0.0, 0.0, 40.0, thick),
                Point::new(40.0 - LINE / 2.0 - r, thick / 2.0),
                FRAC_PI_2,
            ),
            (
                true,
                room(0.0, 0.0, thick, 40.0),
                Point::new(thick / 2.0, LINE / 2.0 + r),
                0.0,
            ),
        ] {
            let scene = drawn(MeterStyle::Broken, r0, upright, None);
            let line = &scene.shapes[0];
            for a in [end - gap, end] {
                let d = line.distance(on(pivot, r, a));
                assert!(close(d, -LINE / 2.0), "{upright}: the end at {a}: {d}");
            }
            let middle = line.distance(on(pivot, r, end - gap / 2.0));
            let chord = 2.0 * r * (gap / 4.0).sin();
            assert!(close(middle, chord - LINE / 2.0), "{upright}: {middle}");
            assert!(middle > 0.0);
            // Just past the gap, round the far end before it and along the
            // side after it, the line is whole.
            let side = on(pivot, r, end);
            let after = if upright {
                Point::new(side.x, side.y + 0.3)
            } else {
                Point::new(side.x - 0.3, side.y)
            };
            for at in [on(pivot, r, end - gap - 0.3), after] {
                assert!(close(line.distance(at), -LINE / 2.0), "{upright}: {at:?}");
            }
        }
    }

    /// From six o'clock, clockwise past seven, up to nine at a quarter,
    /// on a track round the picture.
    #[test]
    fn a_ring_fills_clockwise_from_the_bottom() {
        let r0 = room(0.0, 0.0, 20.0, 20.0);
        let scene = drawn(MeterStyle::Ring, r0, false, Some(0.25));
        assert_eq!(scene.shapes.len(), 2);
        assert_eq!(scene.shapes[0].color(), icon().faded(0.32));
        let ring = &scene.shapes[1];
        assert_eq!(ring.color(), reading());
        assert!(same(ring.bounds(), r0), "its outer edge on the room's");
        let (c, r) = (Point::new(10.0, 10.0), 10.0 - 0.9 * LINE);
        for (a, read) in [
            (FRAC_PI_2 + 0.1, true),
            (FRAC_PI_2 + 0.8, true),
            (PI - 0.1, true),
            (PI + 0.2, false),
            (FRAC_PI_2 - 0.2, false),
            (-FRAC_PI_2, false),
        ] {
            assert_eq!(ring.distance(on(c, r, a)) < 0.0, read, "at {a}");
        }
        let track = drawn(MeterStyle::Ring, r0, false, None);
        assert_eq!(track.shapes.len(), 1);
        assert!(track.shapes[0].distance(on(c, r, 0.0)) < 0.0);
    }

    #[test]
    fn a_full_ring_is_the_whole_circle() {
        let scene = drawn(
            MeterStyle::Ring,
            room(0.0, 0.0, 20.0, 20.0),
            false,
            Some(1.0),
        );
        let (c, r) = (Point::new(10.0, 10.0), 10.0 - 0.9 * LINE);
        for k in 0..64 {
            let at = on(c, r, k as f32 / 64.0 * TAU);
            assert!(close(scene.shapes[1].distance(at), -0.9 * LINE), "{k}");
        }
    }

    #[test]
    fn accent_pairs_the_accent_with_the_second_colour_by_figure() {
        let t = Theme::builtin();
        assert_eq!(fill("accent", &t, 0, false), t.primary);
        assert_eq!(fill("accent", &t, 1, false), t.secondary);
    }

    /// In the words `icons.color` takes, as an icon in that colour is.
    #[test]
    fn a_colour_word_fills_both_figures_alike() {
        let t = Theme::builtin();
        for word in ["text", "dimmed", "second", "alert", "#3080c0"] {
            assert_eq!(fill(word, &t, 0, false), ink(word, &t), "{word}");
            assert_eq!(fill(word, &t, 1, false), ink(word, &t), "{word}");
        }
        assert_eq!(fill("#3080c0", &t, 1, false), Rgba::from_hex(0x3080c0, 1.0));
    }
}
