//! The curve editor of an NZXT preset's pump or fan: a curve on axes of
//! temperature across and duty up, its points handles. [`Editor`] lays it
//! out once for both drawing it and finding what a press is on, so that
//! the two never part by more than the half physical pixel below.
//!
//! The line and the area under it are drawn as one bitmap, since the
//! renderer has no shape for a sloped line; it is drawn again only when the
//! curve, its colour or its size in physical pixels changes. The editor is
//! drawn with its frame on whole physical pixels, so that the scroll, which
//! eases through fractions of a pixel, moves the same bitmap rather than
//! one drawn anew at each frame: drawing the two lines took 3.5 ms a frame,
//! with a 4K window at scale 2 on an i9-13900K. A press is found on the
//! frame as it is laid out, at most half a physical pixel from where it is
//! drawn.

use std::cell::RefCell;
use std::sync::Arc;

use renderer::{Bitmap, Circle, Pixmap, Point, Rgba, RoundedRect, Shape};
use resvg::tiny_skia;

use crate::config::{CPU, FEWEST_POINTS, LIQUID, MOST_POINTS, NzxtSource};
use crate::settings::draw::Card;
use crate::widgets::Align;
use crate::widgets::nzxt::{interpolate, normalize, on_line};

/// How near a handle or the line a press takes it, a handle's radius, lit
/// and not, and the line's width: a control's, which keeps its size as the
/// font grows.
const REACH: f32 = 9.0;
const HANDLE: f32 = 4.5;
const HANDLE_LIT: f32 = 6.0;
const LINE: f32 = 2.0;
/// The dot of the duty now, and the ring it is on a curve that doesn't run.
const NOW: f32 = 3.5;
const NOW_RING: f32 = 1.5;
/// How far left of the frame the duties' labels end, and under it the
/// temperatures' middles are.
const LABELS_LEFT: f32 = 6.0;
const LABELS_UNDER: f32 = 12.0;

/// What a press on the editor is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::settings) enum Hit {
    /// Point `i`'s handle.
    Handle(usize),
    /// The line, where a point would go: its temperature and duty.
    Line(f32, f32),
}

/// The source's temperature now, which the editor marks on every preset's
/// curve with a line, and the duty the curve gives at it with a dot on the
/// curve's own line. Never the duty the device reports, which comes from
/// the Kraken's table of whole degrees, a whole per cent each, as it ramps
/// to it, and so sits off the line: that is said in words beside the
/// temperature.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::settings) struct Now {
    /// In °C.
    pub temperature: f32,
    /// The duty the device reports, in per cent, where it runs this curve:
    /// its dot is filled, and hollow on a curve that doesn't run, so that
    /// it doesn't read as what runs.
    pub reported: Option<f32>,
}

/// The bitmap of the line last drawn, by what it was drawn from.
pub(crate) type Drawn = RefCell<Option<(Key, Arc<Pixmap>)>>;

/// What the line's bitmap is drawn from: its size in physical pixels, the
/// line in them from its top-left corner, and its colour.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key {
    size: (usize, usize),
    line: Vec<(f32, f32)>,
    color: Rgba,
}

/// The editor in its frame on the window, from the window's top-left
/// corner.
pub(in crate::settings) struct Editor {
    /// The frame's top-left corner and its size, rather than its two
    /// corners, whose difference would change in its last bits with the
    /// scroll, and with it the bitmap's size, where it is a half pixel.
    at: Point,
    size: (f32, f32),
    source: NzxtSource,
    /// The duty the channel never goes under.
    least: f32,
}

impl Editor {
    pub fn new(at: Point, size: (f32, f32), source: NzxtSource, least: f32) -> Self {
        Self {
            at,
            size,
            source,
            least,
        }
    }

    /// As it is on the scene, whose window has its top-left corner at `p0`,
    /// `scale` physical pixels to the logical, with its frame's corner and
    /// size on whole physical pixels.
    fn on(&self, p0: Point, scale: f32) -> Self {
        let snap = |v: f32| (v * scale).round() / scale;
        Self {
            at: Point::new(snap(p0.x + self.at.x), snap(p0.y + self.at.y)),
            size: (snap(self.size.0), snap(self.size.1)),
            ..*self
        }
    }

    fn frame(&self) -> [Point; 2] {
        let (a, (w, h)) = (self.at, self.size);
        [a, Point::new(a.x + w, a.y + h)]
    }

    fn range(&self) -> (f32, f32) {
        match self.source {
            NzxtSource::Liquid => LIQUID,
            NzxtSource::Cpu => CPU,
        }
    }

    fn x(&self, t: f32) -> f32 {
        let ([a, b], (from, to)) = (self.frame(), self.range());
        a.x + (t - from) / (to - from) * (b.x - a.x)
    }

    fn y(&self, duty: f32) -> f32 {
        let [a, b] = self.frame();
        b.y - duty / 100.0 * (b.y - a.y)
    }

    pub fn point(&self, (t, duty): (f32, f32)) -> Point {
        Point::new(self.x(t), self.y(duty))
    }

    /// The temperature and duty at `p`, unrounded and unbounded.
    fn raw(&self, p: Point) -> (f32, f32) {
        let ([a, b], (from, to)) = (self.frame(), self.range());
        let t = from + (p.x - a.x) / (b.x - a.x) * (to - from);
        (t, (b.y - p.y) / (b.y - a.y) * 100.0)
    }

    /// The temperature and duty at `p` as a point takes them: in whole
    /// degrees and per cent, within the axes and over the least duty.
    pub fn value(&self, p: Point) -> (f32, f32) {
        let ((t, duty), (from, to)) = (self.raw(p), self.range());
        (
            t.round().clamp(from, to),
            duty.round().clamp(self.least, 100.0),
        )
    }

    /// The line as the device runs it: a liquid curve with full at 59 °C,
    /// as the Kraken has it, and flat past the points at either end.
    pub fn line(&self, points: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let (from, to) = self.range();
        let mut line = match self.source {
            NzxtSource::Liquid => normalize(points),
            NzxtSource::Cpu => points.to_vec(),
        };
        if let Some(&(t, duty)) = line.first()
            && t > from
        {
            line.insert(0, (from, duty));
        }
        if let Some(&(t, duty)) = line.last()
            && t < to
        {
            line.push((to, duty));
        }
        line
    }

    pub fn hit(&self, points: &[(f32, f32)], at: Point) -> Option<Hit> {
        let ([a, b], slack) = (self.frame(), REACH);
        if at.x < a.x - slack || at.x > b.x + slack || at.y < a.y - slack || at.y > b.y + slack {
            return None;
        }
        let distance = |p: Point| ((p.x - at.x).powi(2) + (p.y - at.y).powi(2)).sqrt();
        let nearest = (points.iter().enumerate())
            .map(|(i, &p)| (i, distance(self.point(p))))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, d)) = nearest
            && d <= slack
        {
            return Some(Hit::Handle(i));
        }
        let (t, _) = self.raw(at);
        let on = interpolate(&self.line(points), t);
        if (self.y(on) - at.y).abs() > slack {
            return None;
        }
        let (t, _) = self.value(at);
        Some(Hit::Line(t, on.round().max(self.least)))
    }

    /// The editor with `points` on `card`, the source's temperature `now`
    /// marked, `lit` under the pointer and handle `held` held, in `color`,
    /// its line's bitmap kept in `drawn`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        card: &mut Card,
        points: &[(f32, f32)],
        now: Option<Now>,
        lit: Option<Hit>,
        held: Option<usize>,
        color: Rgba,
        drawn: &Drawn,
    ) {
        let scale = card.pen.scale;
        let e = self.on(card.p0, scale);
        let [a, b] = e.frame();
        let (size, faint) = (card.m.small() - 1.0, card.ink(0.4));
        for duty in [0.0, 25.0, 50.0, 75.0, 100.0] {
            let y = e.y(duty).round();
            let ink = card.ink(if duty == 0.0 { 0.14 } else { 0.06 });
            card.scene.push(rect([a.x, y - 0.5], [b.x - a.x, 1.0], ink));
            if duty % 50.0 == 0.0 {
                let lift = card.pen.capitals(0.0, size);
                let at = Point::new(a.x - LABELS_LEFT, y - lift);
                let text = format!("{duty:.0} %");
                card.pen
                    .write(card.scene, &text, at, Align::End, size, faint);
            }
        }
        if e.least > 0.0 {
            let y = e.y(e.least);
            let ink = card.ink(0.035);
            card.scene.push(rect([a.x, y], [b.x - a.x, b.y - y], ink));
        }
        let (from, to) = e.range();
        let step = if to - from > 50.0 { 20.0 } else { 10.0 };
        let ticks = (0..)
            .map(|k| from + step * k as f32)
            .take_while(|&t| t < to - step / 2.0);
        for t in ticks.chain([to]) {
            let lift = card.pen.capitals(0.0, size);
            let at = Point::new(e.x(t), b.y + LABELS_UNDER - lift);
            let text = format!("{t:.0}°");
            card.pen
                .write(card.scene, &text, at, Align::Middle, size, faint);
        }

        let pixmap = e.bitmap(scale, points, color, drawn);
        card.scene.push(Bitmap::new(pixmap, a, scale, card.fade));

        if let Some(now) = now {
            // On the line through the same points, in the same frame, as
            // the bitmap's, and unrounded, so that the dot's middle is on
            // the line's: a whole pixel either way would take it off a
            // steep line.
            let t = now.temperature.clamp(from, to);
            let dot = e.point((t, on_line(&e.line(points), t)));
            let ink = card.ink(0.3);
            card.scene
                .push(rect([dot.x - 0.5, a.y], [1.0, b.y - a.y], ink));
            let label = match now.reported {
                Some(duty) => format!("{:.0}° · runs at {duty:.0} %", now.temperature),
                None => format!("{:.0}°", now.temperature),
            };
            let w = card.pen.width(&label, size);
            let right = dot.x + 4.0 + w <= b.x;
            let (lx, align) = if right {
                (dot.x + 4.0, Align::Start)
            } else {
                (dot.x - 4.0, Align::End)
            };
            let ink = card.ink(0.6);
            let at = Point::new(lx, a.y + 6.0 - card.pen.capitals(0.0, size));
            card.pen.write(card.scene, &label, at, align, size, ink);
            let secondary = card.pen.theme.secondary.faded(card.fade);
            let round = Circle {
                center: dot,
                r: NOW,
                color: secondary,
            };
            if now.reported.is_some() {
                card.scene.push(round);
            } else {
                card.scene.push(round.outline(NOW_RING, secondary));
            }
        }

        let surface = card.pen.theme.surface.faded(card.fade);
        let color = color.faded(card.fade);
        for (i, &p) in points.iter().enumerate() {
            let lit = held == Some(i) || lit == Some(Hit::Handle(i));
            let r = if lit { HANDLE_LIT } else { HANDLE };
            let center = e.point(p);
            card.scene.push(Circle { center, r, color });
            card.scene.push(Circle {
                center,
                r: r - 2.0,
                color: surface,
            });
        }
        if let Some(Hit::Line(t, duty)) = lit {
            card.scene.push(Circle {
                center: e.point((t, duty)),
                r: HANDLE - 1.0,
                color: color.faded(0.45),
            });
        }
    }

    /// The line and the area under it at `scale`, from `drawn` where
    /// nothing it is drawn from changed.
    fn bitmap(&self, scale: f32, points: &[(f32, f32)], color: Rgba, drawn: &Drawn) -> Arc<Pixmap> {
        let (w, h) = self.size;
        let size = (
            (w * scale).round().max(1.0) as usize,
            (h * scale).round().max(1.0) as usize,
        );
        // The editor in the bitmap's own pixels, where the line is the same
        // wherever the frame is.
        let pixels = Self {
            at: Point::new(0.0, 0.0),
            size: (size.0 as f32, size.1 as f32),
            ..*self
        };
        let line = (self.line(points).iter())
            .map(|&p| {
                let p = pixels.point(p);
                (p.x, p.y)
            })
            .collect();
        let key = Key { size, line, color };
        if let Some((k, pixmap)) = drawn.borrow().as_ref()
            && *k == key
        {
            return pixmap.clone();
        }
        let pixmap = Pixmap::new(size, stroked(&key, LINE * scale));
        *drawn.borrow_mut() = Some((key, pixmap.clone()));
        pixmap
    }
}

/// Straight RGBA, `key.size` large, with `key.line` stroked `width` wide
/// and the area under it filled faintly.
fn stroked(key: &Key, width: f32) -> Vec<u8> {
    let (w, h) = key.size;
    let Some(mut pixmap) = tiny_skia::Pixmap::new(w as u32, h as u32) else {
        return vec![0; w * h * 4];
    };
    let path = |close: bool| {
        let mut b = tiny_skia::PathBuilder::new();
        let mut points = key.line.iter();
        let &(x, y) = points.next()?;
        b.move_to(x, y);
        for &(x, y) in points {
            b.line_to(x, y);
        }
        if close {
            let (last, first) = (key.line.last()?.0, key.line.first()?.0);
            b.line_to(last, h as f32);
            b.line_to(first, h as f32);
            b.close();
        }
        b.finish()
    };
    let c = key.color;
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..Default::default()
    };
    if let Some(area) = path(true) {
        paint.set_color_rgba8(c.r, c.g, c.b, 36);
        let (rule, t) = (
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
        );
        pixmap.fill_path(&area, &paint, rule, t, None);
    }
    if let Some(line) = path(false) {
        paint.set_color_rgba8(c.r, c.g, c.b, c.a);
        let stroke = tiny_skia::Stroke {
            width,
            line_join: tiny_skia::LineJoin::Round,
            line_cap: tiny_skia::LineCap::Round,
            ..tiny_skia::Stroke::default()
        };
        pixmap.stroke_path(
            &line,
            &paint,
            &stroke,
            tiny_skia::Transform::identity(),
            None,
        );
    }
    (pixmap.pixels().iter())
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

fn rect([x, y]: [f32; 2], [w, h]: [f32; 2], color: Rgba) -> RoundedRect {
    RoundedRect {
        p0: Point::new(x, y),
        p1: Point::new(x + w, y + h),
        radii: [0.0; 4],
        color,
    }
}

/// `points` with point `i` moved to `to`, kept a degree from its
/// neighbours' temperatures, so that the temperatures still rise.
pub(in crate::settings) fn dragged(
    points: &[(f32, f32)],
    i: usize,
    (t, duty): (f32, f32),
) -> Vec<(f32, f32)> {
    let low = i.checked_sub(1).map_or(f32::MIN, |k| points[k].0 + 1.0);
    let high = points.get(i + 1).map_or(f32::MAX, |p| p.0 - 1.0);
    let mut moved = points.to_vec();
    moved[i] = (t.clamp(low, high.max(low)), duty);
    moved
}

/// `points` with `point` among them in order, and its place, while there
/// are fewer than [`MOST_POINTS`] and none at its temperature.
pub(in crate::settings) fn added(
    points: &[(f32, f32)],
    point: (f32, f32),
) -> Option<(Vec<(f32, f32)>, usize)> {
    if points.len() >= MOST_POINTS || points.iter().any(|p| p.0 == point.0) {
        return None;
    }
    let i = (points.iter())
        .position(|p| p.0 > point.0)
        .unwrap_or(points.len());
    let mut more = points.to_vec();
    more.insert(i, point);
    Some((more, i))
}

/// `points` without point `i`, while there are more than
/// [`FEWEST_POINTS`].
pub(in crate::settings) fn removed(points: &[(f32, f32)], i: usize) -> Option<Vec<(f32, f32)>> {
    if points.len() <= FEWEST_POINTS || i >= points.len() {
        return None;
    }
    let mut fewer = points.to_vec();
    fewer.remove(i);
    Some(fewer)
}

#[cfg(test)]
mod tests {
    use renderer::Scene;

    use super::*;
    use crate::settings::metrics::Metrics;
    use crate::testing::{with_pen, written_in};

    /// The shipped balanced fan's, steep from 35 to 45 °C.
    const FAN: [(f32, f32); 4] = [(20.0, 25.0), (35.0, 40.0), (45.0, 70.0), (55.0, 100.0)];

    /// Five pixels a degree across the liquid's 20 to 59 °C, and a pixel a
    /// per cent up.
    fn liquid() -> Editor {
        Editor::new(
            Point::new(40.0, 30.0),
            (195.0, 100.0),
            NzxtSource::Liquid,
            20.0,
        )
    }

    /// The editor drawn with `points` on a window whose corner is at `p0`,
    /// at `scale`, with `now` marked, its bitmap kept in `drawn`.
    fn draw(
        e: &Editor,
        points: &[(f32, f32)],
        p0: Point,
        scale: f32,
        now: Option<Now>,
        drawn: &Drawn,
    ) -> Scene {
        let mut scene = Scene::new();
        with_pen(|pen| {
            pen.scale = scale;
            let color = pen.theme.primary;
            let mut card = Card {
                scene: &mut scene,
                pen,
                p0,
                fade: 1.0,
                m: Metrics::default(),
            };
            e.draw(&mut card, points, now, None, None, color, drawn);
        });
        scene
    }

    /// The middle of the dot of the temperature now, and whether it is
    /// filled.
    fn dot(scene: &Scene) -> (Point, bool) {
        let secondary = with_pen(|pen| pen.theme.secondary);
        let round = (scene.shapes.iter())
            .find(|s| s.color() == secondary)
            .expect("a dot");
        let [a, b] = round.bounds();
        let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        (middle, round.distance(middle) < 0.0)
    }

    #[test]
    fn a_dragged_handle_stays_between_its_neighbours() {
        let moved = dragged(&FAN, 1, (50.0, 55.0));
        assert_eq!(moved[1], (44.0, 55.0), "a degree under the next");
        let moved = dragged(&FAN, 2, (10.0, 90.0));
        assert_eq!(moved[2], (36.0, 90.0), "a degree over the last");
        assert_eq!(
            dragged(&FAN, 0, (5.0, 30.0))[0],
            (5.0, 30.0),
            "the first goes as far as the axis lets it"
        );
        assert_eq!(dragged(&FAN, 3, (59.0, 100.0))[3], (59.0, 100.0));
        let e = liquid();
        assert_eq!(
            e.value(e.point((70.0, 5.0))),
            (59.0, 20.0),
            "within the axes, over the pump's least"
        );
        assert_eq!(
            e.value(e.point((31.4, 64.6))),
            (31.0, 65.0),
            "in whole degrees and per cent"
        );
    }

    /// Where the line runs as the device runs it, which a press near a
    /// handle takes the handle rather than adds to.
    #[test]
    fn a_press_on_the_line_adds_a_point_up_to_eight() {
        let e = liquid();
        let on = e.point((40.0, 55.0));
        assert_eq!(e.hit(&FAN, on), Some(Hit::Line(40.0, 55.0)));
        assert_eq!(
            e.hit(&FAN, Point::new(on.x, on.y - 20.0)),
            None,
            "off the line"
        );
        assert_eq!(e.hit(&FAN, e.point((35.5, 40.5))), Some(Hit::Handle(1)));
        let past = e.point((58.0, 100.0));
        assert_eq!(
            e.hit(&FAN, past),
            Some(Hit::Line(58.0, 100.0)),
            "flat past the last"
        );
        let (more, i) = added(&FAN, (40.0, 55.0)).unwrap();
        assert_eq!((more.len(), i, more[2]), (5, 2, (40.0, 55.0)));
        assert_eq!(added(&FAN, (35.0, 50.0)), None, "a point there already");
        let eight: Vec<_> = (0..8).map(|k| (20.0 + 4.0 * k as f32, 50.0)).collect();
        assert_eq!(added(&eight, (57.0, 60.0)), None);
        assert!(added(&eight[..7], (57.0, 60.0)).is_some());
    }

    #[test]
    fn a_right_click_takes_a_point_away_down_to_two() {
        let fewer = removed(&FAN, 1).unwrap();
        assert_eq!(fewer, [FAN[0], FAN[2], FAN[3]]);
        let two = removed(&fewer, 0).unwrap();
        assert_eq!(two, [FAN[2], FAN[3]]);
        assert_eq!(removed(&two, 1), None);
        assert_eq!(removed(&FAN, 4), None);
    }

    /// Where the CPU's curve runs, past the liquid's 59 °C, and without the
    /// Kraken's full duty from there.
    #[test]
    fn a_cpu_curve_spans_20_to_100_degrees() {
        let e = Editor::new(Point::new(40.0, 30.0), (400.0, 100.0), NzxtSource::Cpu, 0.0);
        let [a, b] = e.frame();
        assert_eq!(e.value(Point::new(a.x, b.y)), (20.0, 0.0));
        assert_eq!(e.value(Point::new(b.x, a.y)), (100.0, 100.0));
        assert_eq!(e.value(Point::new(a.x + 200.0, b.y)), (60.0, 0.0));
        let cpu = [(30.0, 40.0), (90.0, 100.0)];
        assert_eq!(
            e.line(&cpu),
            [(20.0, 40.0), (30.0, 40.0), (90.0, 100.0), (100.0, 100.0)]
        );
        let ends = liquid().line(&[(20.0, 40.0), (50.0, 70.0)]);
        assert_eq!(
            ends.last(),
            Some(&(59.0, 100.0)),
            "the liquid's full at 59 °C"
        );
    }

    /// Its bitmap's key holds nothing of where the editor is: a scroll by
    /// a fraction of a pixel draws the frame on whole physical pixels
    /// still, and moves the same bitmap. Another scale draws it anew.
    #[test]
    fn the_line_s_bitmap_is_kept_across_a_scroll() {
        let e = liquid();
        let drawn = Drawn::default();
        let kept = |drawn: &Drawn| drawn.borrow().as_ref().map(|(_, p)| p.clone()).unwrap();
        for scale in [1.0, 1.25] {
            draw(&e, &FAN, Point::new(0.0, 0.0), scale, None, &drawn);
            let first = kept(&drawn);
            for y in [0.3, 13.37, -41.9] {
                draw(&e, &FAN, Point::new(0.0, y), scale, None, &drawn);
                assert!(Arc::ptr_eq(&first, &kept(&drawn)), "{y} at {scale}");
            }
            let w = (195.0 * scale).round() as usize;
            assert_eq!(first.size(), (w, (100.0 * scale).round() as usize));
        }
        let at_one = {
            draw(&e, &FAN, Point::new(0.0, 0.0), 1.0, None, &drawn);
            kept(&drawn)
        };
        draw(&e, &FAN, Point::new(0.0, 0.0), 2.0, None, &drawn);
        assert!(!Arc::ptr_eq(&at_one, &kept(&drawn)));
        draw(
            &e,
            &[(20.0, 30.0), (50.0, 60.0)],
            Point::new(0.0, 0.0),
            2.0,
            None,
            &drawn,
        );
        assert_eq!(kept(&drawn).size(), (390, 200), "a new curve, drawn anew");
    }

    /// The dot's middle on the bitmap's line, at temperatures on the steep
    /// segment and between, at scale 1.25 and scrolled by a fraction, where
    /// a whole logical pixel either way would take it off.
    #[test]
    fn the_dot_is_on_the_line_at_scale_1_25() {
        let e = liquid();
        let drawn = Drawn::default();
        let scale = 1.25;
        for (temperature, y) in [(36.3, 0.0), (41.7, 7.43), (44.9, 0.6), (28.2, 3.1)] {
            let now = Now {
                temperature,
                reported: None,
            };
            let p0 = Point::new(0.0, y);
            let scene = draw(&e, &FAN, p0, scale, Some(now), &drawn);
            let (middle, _) = dot(&scene);
            let pixmap = drawn.borrow().as_ref().map(|(_, p)| p.clone()).unwrap();
            let corner = e.on(p0, scale).frame()[0];
            let px = ((middle.x - corner.x) * scale) as usize;
            let py = ((middle.y - corner.y) * scale) as usize;
            let alpha = pixmap.rgba()[(py * pixmap.size().0 + px) * 4 + 3];
            assert!(alpha >= 200, "{temperature} °C: {alpha} under the dot");
        }
    }

    /// Filled, with the duty the device reports beside the temperature,
    /// where the curve runs; hollow and with the temperature alone where it
    /// doesn't, so that it doesn't read as what runs.
    #[test]
    fn the_marker_is_filled_on_the_running_curve_and_hollow_on_another() {
        let e = liquid();
        let drawn = Drawn::default();
        let size = Metrics::default().small() - 1.0;
        let says = |scene: &Scene, text: &str| {
            written_in(scene, crate::fonts::Family::Sans, text, size).is_some_and(|a| !a.is_empty())
        };
        let other = Now {
            temperature: 31.4,
            reported: None,
        };
        let scene = draw(&e, &FAN, Point::new(0.0, 0.0), 1.0, Some(other), &drawn);
        assert!(!dot(&scene).1, "hollow");
        assert!(says(&scene, "31°"));
        let running = Now {
            reported: Some(36.0),
            ..other
        };
        let scene = draw(&e, &FAN, Point::new(0.0, 0.0), 1.0, Some(running), &drawn);
        assert!(dot(&scene).1, "filled");
        assert!(says(&scene, "31° · runs at 36 %"));
        let scene = draw(&e, &FAN, Point::new(0.0, 0.0), 1.0, None, &drawn);
        let secondary = with_pen(|pen| pen.theme.secondary);
        assert!(
            !scene.shapes.iter().any(|s| s.color() == secondary),
            "no reading, no dot"
        );
    }
}
