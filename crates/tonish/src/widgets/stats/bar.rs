//! The widget on the bar: each figure its label, a picture or its name,
//! then a meter beside it, then its number, as the settings choose, side
//! by side along the top or the bottom and one under the other down a
//! side. A meter can be a thin line under the number instead, or stand
//! upright after it.

use std::sync::{Arc, Mutex};

use renderer::{Bitmap, Pixmap, Point, Rgba, RoundedRect, Scene};

use super::{Kind, Stats, power};
use crate::config::{Label, Meter};
use crate::fonts::{Face, Family, Fonts};
use crate::panel::Orientation;
use crate::units::percent;
use crate::widgets::sheet::draw_meter;
use crate::widgets::{Align, Fit, Pen, grown};

/// The room at either end, between two figures, and between a figure's
/// parts, which grow with the bar's zoom but not its text.
const PAD: f32 = 4.0;
const GAP: f32 = 10.0;
const INNER: f32 = 5.0;
/// A meter's thickness beside its label, at the shipped text size, which
/// grows with the text; and a meter's under its number with the gap above
/// it, which grow only with the bar's zoom.
const BESIDE: f32 = 4.0;
const UNDER: f32 = 2.0;
const UNDER_GAP: f32 = 2.0;
/// The side of the picture it shows with nothing else to show, so that it
/// can be found.
const MARK: f32 = 13.0;
/// A label's size, of the bar's text.
const LABEL: f32 = 0.68;
/// The number the widest is measured from.
const WIDEST: &str = "100%";

/// A part of a figure, in the order they follow along the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Icon,
    Text,
    Meter,
    Value,
    /// An upright meter after the number, filling from the bottom.
    Upright,
}

impl Stats {
    /// Measures the labels and the numbers, and scales the widget to fit
    /// across the bar.
    pub(super) fn measure(&mut self, fit: Fit, fonts: &mut Fonts) {
        let labels = self.labels();
        let small = self.size * LABEL;
        self.label_w = labels.map(|l| fonts.measure(Face::Of(Family::Sans), l, small).ceil());
        self.value_w = fonts
            .measure(Face::Of(Family::Sans), WIDEST, self.size)
            .ceil();
        let (shown, under) = (self.shown().count() as f32, self.under());
        let empty = shown == 0.0 || self.parts().next().is_none();
        let under = if under { UNDER_GAP + UNDER } else { 0.0 };
        match self.orientation {
            Orientation::Horizontal => {
                let line = (self.size * 1.3).max(self.icon());
                self.k = fit.scale(if empty { MARK } else { line + under });
                let figures: f32 = self.shown().map(|i| self.figure_w(i)).sum();
                let along = if empty {
                    MARK
                } else {
                    figures + GAP * (shown - 1.0)
                };
                self.length = (along + 2.0 * PAD) * self.k;
            }
            Orientation::Vertical => {
                let widest = if empty {
                    MARK
                } else {
                    self.shown()
                        .map(|i| self.figure_across(i))
                        .fold(0.0, f32::max)
                };
                self.k = fit.scale(widest);
                let along = if empty {
                    MARK
                } else {
                    shown * (self.figure_h() + under) + GAP * (shown - 1.0)
                };
                self.length = (along + 2.0 * PAD) * self.k;
            }
        }
    }

    /// How far across the bar it reaches: a line of its figures, and the
    /// meter under them where there is one, or its widest figure down a
    /// side.
    pub(crate) fn across(&self) -> f32 {
        let under = if self.under() { UNDER_GAP + UNDER } else { 0.0 };
        match self.orientation {
            Orientation::Horizontal => ((self.size * 1.3).max(self.icon()) + under) * self.k,
            Orientation::Vertical => {
                let widest = (self.shown())
                    .map(|i| self.figure_across(i))
                    .fold(MARK, f32::max);
                widest * self.k
            }
        }
    }

    /// The figures the bar shows, by their place.
    fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        (0..2).filter(|&i| self.shows[i])
    }

    /// Each figure's parts, in order. A meter meant for under a figure that
    /// shows neither its number nor its label goes beside instead, as there
    /// is nothing for it to be under.
    fn parts(&self) -> impl Iterator<Item = Part> {
        let l = self.look;
        let label = match l.label {
            Label::Icon => Some(Part::Icon),
            Label::Text => Some(Part::Text),
            Label::None => None,
        };
        // Down a side, where it would stand across the bar, an upright
        // meter lies beside the label instead.
        let along = self.orientation == Orientation::Horizontal;
        let upright = l.meter == Meter::Upright && along;
        let beside = l.meter == Meter::Beside
            || (l.meter == Meter::Under && !self.under())
            || (l.meter == Meter::Upright && !along);
        [
            label,
            beside.then_some(Part::Meter),
            l.values.then_some(Part::Value),
            upright.then_some(Part::Upright),
        ]
        .into_iter()
        .flatten()
    }

    /// Whether a meter is under each figure's last part: its number, or
    /// its label where it has none.
    fn under(&self) -> bool {
        let l = self.look;
        l.meter == Meter::Under && (l.values || l.label != Label::None)
    }

    fn icon(&self) -> f32 {
        self.size * super::super::PICTURE
    }

    /// A part's length along a bar along the top, before scaling.
    fn part_w(&self, part: Part, i: usize) -> f32 {
        match part {
            Part::Icon => self.icon(),
            Part::Text => self.label_w[i],
            Part::Meter => grown(self.size, self.look.meter_length),
            Part::Value => self.value_w,
            Part::Upright => grown(self.size, BESIDE) + 1.0,
        }
    }

    /// A part's height down a bar along a side, before scaling.
    fn part_h(&self, part: Part) -> f32 {
        match part {
            Part::Icon => self.icon(),
            Part::Text => self.size * LABEL * 1.3,
            Part::Meter => grown(self.size, BESIDE),
            Part::Value => self.size * 1.2,
            Part::Upright => self.icon(),
        }
    }

    /// A figure's length along a bar along the top, before scaling.
    fn figure_w(&self, i: usize) -> f32 {
        let (sum, n) = self
            .parts()
            .fold((0.0, 0.0), |(w, n), p| (w + self.part_w(p, i), n + 1.0));
        sum + INNER * (n - 1.0)
    }

    /// A figure's height down a bar along a side, before scaling and
    /// without the meter under it.
    fn figure_h(&self) -> f32 {
        let (sum, n) = self
            .parts()
            .fold((0.0, 0.0), |(h, n), p| (h + self.part_h(p), n + 1.0));
        sum + INNER * (n - 1.0)
    }

    /// How wide a figure is across a bar along a side, before scaling: its
    /// widest part, a meter as long as the rest, or its own length alone.
    fn figure_across(&self, i: usize) -> f32 {
        let widest = (self.parts())
            .filter(|&p| p != Part::Meter)
            .map(|p| self.part_w(p, i))
            .fold(0.0, f32::max);
        if widest > 0.0 {
            widest
        } else {
            self.part_w(Part::Meter, i)
        }
    }

    /// Figure `i`'s colour at `share`: the scheme's accent for the use,
    /// its second for the memory, and its alert from the settings' share.
    pub(super) fn figure_color(&self, pen: &Pen, i: usize, share: f32) -> Rgba {
        let t = pen.theme;
        if share >= self.look.alert {
            t.alert
        } else if i == 0 {
            t.primary
        } else {
            t.secondary
        }
    }

    pub(super) fn draw_bar(
        &self,
        scene: &mut Scene,
        center: Point,
        pen: &mut Pen,
        shares: Option<[f32; 2]>,
    ) {
        let k = self.k;
        let ink = pen.theme.on_surface;
        if self.shown().count() == 0 || self.parts().next().is_none() {
            let glyph = self.glyphs()[0];
            glyph.draw(scene, center, MARK * k, ink.alpha(0.5));
            return;
        }
        let labels = self.labels();
        let glyphs = self.glyphs();
        let (small, size) = (self.size * LABEL * k, self.size * k);
        // Text is centred on the middle of its capitals rather than of its
        // line, so that it lines up with the pictures and meters beside it.
        let (lift_small, lift) = (pen.capitals(0.0, small), pen.capitals(0.0, size));
        let under = self.under();
        let thick = grown(self.size, BESIDE) * k;
        let boosted = self.kind == Kind::Gpu && power::changed(self.device);
        let draw =
            |scene: &mut Scene, pen: &mut Pen, part: Part, i: usize, [p0, p1]: [Point; 2]| {
                let share = shares.map(|s| s[i].clamp(0.0, 1.0));
                let hot = share.is_some_and(|s| s >= self.look.alert);
                let mid = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
                match part {
                    Part::Icon => {
                        let color = if hot { pen.theme.alert } else { ink.alpha(0.8) };
                        glyphs[i].draw(scene, mid, p1.y - p0.y, color);
                        if boosted && i == 0 {
                            let s = (p1.y - p0.y) * 0.75;
                            let c = Point::new(p1.x - s * 0.05, p0.y + s * 0.3);
                            let at = Point::new(c.x - s / 2.0, c.y - s / 2.0);
                            scene.push(Bitmap::new(bolt(s, pen.scale), at, pen.scale, 1.0));
                        }
                    }
                    Part::Text => {
                        let at = Point::new(mid.x, mid.y - lift_small);
                        let faint = ink.alpha(0.5);
                        pen.write(scene, labels[i], at, Align::Middle, small, faint);
                    }
                    Part::Meter => {
                        let color = self.figure_color(pen, i, share.unwrap_or(0.0));
                        draw_meter(scene, [p0, p1], share, ink.alpha(0.15), color);
                    }
                    Part::Upright => {
                        // A track as tall as the room, filled from its
                        // bottom, never lower than its round ends.
                        let r = (p1.x - p0.x) / 2.0;
                        scene.push(RoundedRect {
                            p0,
                            p1,
                            radii: [r; 4],
                            color: ink.alpha(0.15),
                        });
                        if let Some(s) = share.filter(|s| *s > 0.0) {
                            let top = (p1.y - (p1.y - p0.y) * s).min(p1.y - 2.0 * r);
                            let color = self.figure_color(pen, i, s);
                            scene.push(RoundedRect {
                                p0: Point::new(p0.x, top),
                                p1,
                                radii: [r; 4],
                                color,
                            });
                        }
                    }
                    Part::Value => {
                        let text = share.map_or_else(|| "–".to_owned(), percent);
                        let color = if hot { pen.theme.alert } else { ink };
                        // After a meter beside, a number starts where it
                        // ends, and the room for a wider one is left after
                        // it, where it parts this figure from the next.
                        // Over a meter, it keeps to the meter's right end.
                        let horizontal = self.orientation == Orientation::Horizontal;
                        let beside = self.look.meter == Meter::Beside;
                        let (x, align) = if horizontal && !under && beside {
                            (p0.x, Align::Start)
                        } else {
                            (p1.x, Align::End)
                        };
                        let at = Point::new(x, mid.y - lift);
                        pen.write(scene, &text, at, align, size, color);
                    }
                }
            };
        // The meter under a figure's last part, from `x0` to `x1`, under the
        // line whose capitals have their middle at `y`.
        let under_meter = |scene: &mut Scene, pen: &Pen, i: usize, x0: f32, x1: f32, y: f32| {
            let share = shares.map(|s| s[i].clamp(0.0, 1.0));
            let color = self.figure_color(pen, i, share.unwrap_or(0.0));
            let top = y + size * 0.45 + UNDER_GAP * k;
            let room = [Point::new(x0, top), Point::new(x1, top + UNDER * k)];
            draw_meter(scene, room, share, ink.alpha(0.15), color);
        };
        match self.orientation {
            Orientation::Horizontal => {
                let lifted = if under { (UNDER_GAP + UNDER) * k } else { 0.0 };
                let y = center.y - lifted / 2.0;
                let mut x = center.x - self.length / 2.0 + PAD * k;
                for i in self.shown() {
                    let mut last = (x, x);
                    for part in self.parts() {
                        let w = self.part_w(part, i) * k;
                        let h = match part {
                            Part::Icon | Part::Upright => self.icon() * k,
                            Part::Meter => thick,
                            _ => size,
                        };
                        let room = [Point::new(x, y - h / 2.0), Point::new(x + w, y + h / 2.0)];
                        draw(scene, pen, part, i, room);
                        last = (x, x + w);
                        x += w + INNER * k;
                    }
                    if under {
                        under_meter(scene, pen, i, last.0, last.1, y);
                    }
                    x += (GAP - INNER) * k;
                }
            }
            Orientation::Vertical => {
                let across = self.figure_across(0).max(self.figure_across(1)) * k;
                let mut y = center.y - self.length / 2.0 + PAD * k;
                for i in self.shown() {
                    let mut last = (center.x, center.x, y);
                    for part in self.parts() {
                        let h = self.part_h(part) * k;
                        let w = match part {
                            Part::Meter => across,
                            Part::Icon => self.icon() * k,
                            _ => self.part_w(part, i) * k,
                        };
                        let room = [
                            Point::new(center.x - w / 2.0, y),
                            Point::new(center.x + w / 2.0, y + h),
                        ];
                        draw(scene, pen, part, i, room);
                        last = (room[0].x, room[1].x, y + h / 2.0);
                        y += h + INNER * k;
                    }
                    if under {
                        under_meter(scene, pen, i, last.0, last.1, last.2);
                        y += (UNDER_GAP + UNDER) * k;
                    }
                    y += (GAP - INNER) * k;
                }
            }
        }
    }
}

/// A yellow lightning bolt `size` logical pixels square, drawn once at the
/// surface's `scale` and kept: a new pixmap every frame would be a new
/// texture every frame. Slanted, it is no shape the glyphs are built of.
fn bolt(size: f32, scale: f32) -> Arc<Pixmap> {
    static KEPT: Mutex<Option<(usize, Arc<Pixmap>)>> = Mutex::new(None);
    let n = ((size * scale).round() as usize).max(4);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((m, p)) = kept.as_ref()
        && *m == n
    {
        return p.clone();
    }
    // Shrunk from the square's edges, to leave the outline room in it.
    const POINTS: [(f32, f32); 7] = [
        (0.565, 0.10),
        (0.22, 0.54),
        (0.465, 0.54),
        (0.385, 0.90),
        (0.78, 0.43),
        (0.535, 0.43),
        (0.70, 0.10),
    ];
    let edges = || (0..POINTS.len()).map(|i| (POINTS[i], POINTS[(i + 1) % POINTS.len()]));
    let inside = |x: f32, y: f32| {
        let mut odd = false;
        for ((ax, ay), (bx, by)) in edges() {
            if (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax) {
                odd = !odd;
            }
        }
        odd
    };
    let near = |x: f32, y: f32| {
        edges()
            .map(|((ax, ay), (bx, by))| {
                let (dx, dy) = (bx - ax, by - ay);
                let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (x - ax - t * dx).hypot(y - ay - t * dy)
            })
            .fold(f32::MAX, f32::min)
    };
    // A dark line round the yellow, a physical pixel and a half at the
    // least, so that it shows on the light card it sits on and on a light
    // bar alike.
    let line = (1.5 / n as f32).max(0.07);
    let fill: [u8; 4] = [0xf5, 0xc5, 0x42, 0xff];
    let ring: [u8; 4] = [0x14, 0x12, 0x10, 0xe6];
    let mut rgba = Vec::with_capacity(n * n * 4);
    for py in 0..n {
        for px in 0..n {
            // Premultiplied, summed over the samples, then made straight.
            let mut sum = [0.0f32; 4];
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (px as f32 + (sx as f32 + 0.5) / 4.0) / n as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / 4.0) / n as f32;
                    let c = if inside(x, y) {
                        fill
                    } else if near(x, y) <= line {
                        ring
                    } else {
                        continue;
                    };
                    let a = f32::from(c[3]) / 255.0;
                    for k in 0..3 {
                        sum[k] += f32::from(c[k]) * a;
                    }
                    sum[3] += a;
                }
            }
            let a = sum[3] / 16.0;
            let straight = |k: usize| {
                if sum[3] > 0.0 {
                    (sum[k] / sum[3]).round() as u8
                } else {
                    0
                }
            };
            rgba.extend_from_slice(&[
                straight(0),
                straight(1),
                straight(2),
                (a * 255.0).round() as u8,
            ]);
        }
    }
    let p = Pixmap::new((n, n), rgba);
    *kept = Some((n, p.clone()));
    p
}
