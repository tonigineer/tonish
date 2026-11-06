//! The widget on the bar: each figure its label, its number and a thin
//! meter under the number, side by side along the top or the bottom, one
//! under the other down a side.

use renderer::{Point, Rgba, RoundedRect, Scene, Shape};

use super::Stats;
use crate::fonts::{Face, Family, Fonts};
use crate::panel::Orientation;
use crate::units::percent;
use crate::widgets::{Align, Fit, Pen};

/// At the bar's text size of the shipped 13: the room at either end and
/// between two figures, between a label and its number, and the meter's
/// gap under the number and its thickness. All grow with the text.
const PAD: f32 = 4.0;
const GAP: f32 = 10.0;
const LABEL_GAP: f32 = 4.0;
const METER_GAP: f32 = 2.0;
const METER: f32 = 2.0;
/// The mark it shows with neither figure on, so that it can be found.
const MARK: f32 = 12.0;
/// A label's size, of the bar's text.
const LABEL: f32 = 0.68;
/// The number the widest is measured from.
const WIDEST: &str = "100%";

impl Stats {
    /// Measures the labels and the numbers, and scales the widget to fit
    /// across the bar.
    pub(super) fn measure(&mut self, fit: Fit, fonts: &mut Fonts) {
        let labels = self.labels();
        let small = self.size * LABEL;
        self.label_w = labels.map(|l| fonts.measure(Face::Of(Family::Mono), l, small).ceil());
        self.value_w = fonts
            .measure(Face::Of(Family::Sans), WIDEST, self.size)
            .ceil();
        let shown = self.shown().count() as f32;
        match self.orientation {
            Orientation::Horizontal => {
                self.k = fit.scale(self.size * 1.3 + METER_GAP + METER);
                let figures: f32 = self.shown().map(|i| self.figure_w(i)).sum();
                let along = if shown == 0.0 {
                    MARK
                } else {
                    figures + GAP * (shown - 1.0)
                };
                self.length = (along + 2.0 * PAD) * self.k;
            }
            Orientation::Vertical => {
                let widest = (self.shown())
                    .map(|i| self.label_w[i].max(self.value_w))
                    .fold(MARK, f32::max);
                self.k = fit.scale(widest);
                let along = if shown == 0.0 {
                    MARK
                } else {
                    shown * self.figure_h() + GAP * (shown - 1.0)
                };
                self.length = (along + 2.0 * PAD) * self.k;
            }
        }
    }

    /// The figures the bar shows, by their place.
    fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        (0..2).filter(|&i| self.shows[i])
    }

    /// A figure's length along a bar along the top, before scaling.
    fn figure_w(&self, i: usize) -> f32 {
        self.label_w[i] + LABEL_GAP + self.value_w
    }

    /// A figure's height down a bar along a side, before scaling: its
    /// label's line, its number's and its meter.
    fn figure_h(&self) -> f32 {
        self.size * LABEL * 1.3 + self.size * 1.2 + METER_GAP + METER
    }

    /// The meter's colour for figure `i` at `share`: the scheme's accent
    /// for the use, its second for the memory, and its alert near full.
    fn meter_color(pen: &Pen, i: usize, share: f32) -> Rgba {
        let t = pen.theme;
        if share >= 0.9 {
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
        let labels = self.labels();
        let (small, size) = (self.size * LABEL * k, self.size * k);
        let faint = pen.theme.on_surface.alpha(0.5);
        let ink = pen.theme.on_surface;
        if self.shown().count() == 0 {
            mark(scene, center, MARK * k, faint);
            return;
        }
        let value = |i: usize| shares.map_or_else(|| "–".to_owned(), |s| percent(s[i]));
        let meter = |scene: &mut Scene, pen: &Pen, x: f32, y: f32, w: f32, i: usize| {
            let h = METER * k;
            scene.push(RoundedRect {
                p0: Point::new(x, y),
                p1: Point::new(x + w, y + h),
                radii: [h / 2.0; 4],
                color: pen.theme.on_surface.alpha(0.15),
            });
            if let Some(s) = shares.map(|s| s[i].clamp(0.0, 1.0)).filter(|s| *s > 0.0) {
                scene.push(RoundedRect {
                    p0: Point::new(x, y),
                    p1: Point::new(x + (w * s).max(h), y + h),
                    radii: [h / 2.0; 4],
                    color: Self::meter_color(pen, i, s),
                });
            }
        };
        match self.orientation {
            Orientation::Horizontal => {
                let mut x = center.x - self.length / 2.0 + PAD * k;
                // The number a little above the middle, the meter under it.
                let text_y = center.y - (METER_GAP + METER) * k / 2.0;
                let meter_y = text_y + size * 0.55;
                for i in self.shown() {
                    let at = Point::new(x, text_y);
                    pen.write_in(
                        Family::Mono,
                        scene,
                        labels[i],
                        at,
                        Align::Start,
                        small,
                        faint,
                    );
                    x += (self.label_w[i] + LABEL_GAP) * k;
                    let at = Point::new(x + self.value_w * k, text_y);
                    pen.write(scene, &value(i), at, Align::End, size, ink);
                    meter(scene, pen, x, meter_y, self.value_w * k, i);
                    x += (self.value_w + GAP) * k;
                }
            }
            Orientation::Vertical => {
                let mut y = center.y - self.length / 2.0 + PAD * k;
                let w = self.value_w * k;
                for i in self.shown() {
                    let label_y = y + small * 0.65;
                    let at = Point::new(center.x, label_y);
                    pen.write_in(
                        Family::Mono,
                        scene,
                        labels[i],
                        at,
                        Align::Middle,
                        small,
                        faint,
                    );
                    let value_y = y + small * 1.3 + size * 0.6;
                    pen.write(
                        scene,
                        &value(i),
                        Point::new(center.x, value_y),
                        Align::Middle,
                        size,
                        ink,
                    );
                    let meter_y = y + small * 1.3 + size * 1.2 + METER_GAP * k;
                    meter(scene, pen, center.x - w / 2.0, meter_y, w, i);
                    y += (self.figure_h() + GAP) * k;
                }
            }
        }
    }
}

/// A chip, `side` square, its middle at `c`.
fn mark(scene: &mut Scene, c: Point, side: f32, color: Rgba) {
    let h = side / 2.0;
    let body = RoundedRect {
        p0: Point::new(c.x - h, c.y - h),
        p1: Point::new(c.x + h, c.y + h),
        radii: [side * 0.2; 4],
        color,
    };
    scene.push(body.outline(side * 0.12, color));
    let core = side * 0.18;
    scene.push(RoundedRect {
        p0: Point::new(c.x - core, c.y - core),
        p1: Point::new(c.x + core, c.y + core),
        radii: [core * 0.4; 4],
        color,
    });
}
