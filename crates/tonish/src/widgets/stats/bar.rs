//! The widget on the bar: each figure its label, a picture or its name,
//! then a meter beside it, then its number, as the settings choose, side
//! by side along the top or the bottom and one under the other down a
//! side. A meter can be under the number instead, stand upright after it,
//! or, as a ring, go round the picture.

use renderer::{Point, Rgba, Scene};

use super::meter::{self, RING_PICTURE, RING_ROOM};
use super::{Kind, Stats, power};
use crate::config::{Label, Meter, MeterStyle};
use crate::fonts::{Face, Family, Fonts};
use crate::icons::symbols::{INK, Symbol};
use crate::panel::Orientation;
use crate::units::percent;
use crate::widgets::{Align, Fit, Pen, grown, icon_badge};

/// The room at either end, between two figures, and between a figure's
/// parts, which grow with the bar's zoom but not its text.
const PAD: f32 = 4.0;
const GAP: f32 = 10.0;
const INNER: f32 = 5.0;
/// The gap above a meter under its number, which grows only with the
/// bar's zoom.
const UNDER_GAP: f32 = 2.0;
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
        let under = if under { UNDER_GAP + self.thick() } else { 0.0 };
        match self.orientation {
            Orientation::Horizontal => {
                let line = (self.size * 1.3).max(self.picture());
                self.k = fit.scale(if empty { self.icon() } else { line + under });
                let figures: f32 = self.shown().map(|i| self.figure_w(i)).sum();
                let along = if empty {
                    self.icon()
                } else {
                    figures + GAP * (shown - 1.0)
                };
                self.length = (along + 2.0 * PAD) * self.k;
            }
            Orientation::Vertical => {
                let widest = if empty {
                    self.icon()
                } else {
                    self.shown()
                        .map(|i| self.figure_across(i))
                        .fold(0.0, f32::max)
                };
                self.k = fit.scale(widest);
                let along = if empty {
                    self.icon()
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
        let under = if self.under() {
            UNDER_GAP + self.thick()
        } else {
            0.0
        };
        match self.orientation {
            Orientation::Horizontal => ((self.size * 1.3).max(self.picture()) + under) * self.k,
            Orientation::Vertical => {
                let widest = (self.shown())
                    .map(|i| self.figure_across(i))
                    .fold(self.icon(), f32::max);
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
    /// is nothing for it to be under, and a ring is no part of its own.
    fn parts(&self) -> impl Iterator<Item = Part> {
        let l = self.look;
        let label = match l.label {
            Label::Icon => Some(Part::Icon),
            Label::Text => Some(Part::Text),
            Label::None => None,
        };
        let meter = if self.ring() { Meter::None } else { l.meter };
        // Down a side, where it would stand across the bar, an upright
        // meter lies beside the label instead.
        let along = self.orientation == Orientation::Horizontal;
        let upright = meter == Meter::Upright && along;
        let beside = meter == Meter::Beside
            || (meter == Meter::Under && !self.under())
            || (meter == Meter::Upright && !along);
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
        l.meter == Meter::Under && (l.values || l.label != Label::None) && !self.ring()
    }

    /// The look its meters take: a ring needs a picture to go round, and
    /// without one is Slim.
    fn style(&self) -> MeterStyle {
        match self.meters.style {
            MeterStyle::Ring if self.look.label != Label::Icon => MeterStyle::Slim,
            style => style,
        }
    }

    /// Whether each figure's meter is a ring round its picture.
    fn ring(&self) -> bool {
        self.style() == MeterStyle::Ring && self.look.meter != Meter::None
    }

    /// A meter's thickness, before scaling.
    fn thick(&self) -> f32 {
        meter::across(self.style(), self.line)
    }

    /// The side of the icons' box, which the picture fills, and which it
    /// shows alone with nothing else to show, so that it can be found.
    fn icon(&self) -> f32 {
        self.side
    }

    /// The side of the picture's room: the icons' box, and a ring's room
    /// round it.
    fn picture(&self) -> f32 {
        if self.ring() {
            self.icon() + 2.0 * RING_ROOM
        } else {
            self.icon()
        }
    }

    /// A part's length along a bar along the top, before scaling.
    fn part_w(&self, part: Part, i: usize) -> f32 {
        match part {
            Part::Icon => self.picture(),
            Part::Text => self.label_w[i],
            Part::Meter => grown(self.size, self.look.meter_length),
            Part::Value => self.value_w,
            Part::Upright => self.thick(),
        }
    }

    /// A part's height down a bar along a side, before scaling.
    fn part_h(&self, part: Part) -> f32 {
        match part {
            Part::Icon => self.picture(),
            Part::Text => self.size * LABEL * 1.3,
            Part::Meter => self.thick(),
            Part::Value => self.size * 1.2,
            // The picture's ink spans less than its box, which keeps a
            // margin round it, and a meter as tall as the box would stand
            // taller than the picture beside it.
            Part::Upright => INK * self.icon(),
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
        meter::fill("accent", pen.theme, i, share >= self.look.alert)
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
        let rest = pen.icons.rest(pen.theme);
        if self.shown().count() == 0 || self.parts().next().is_none() {
            let symbol = self.symbols()[0];
            let side = self.icon() * k;
            pen.icon(scene, symbol, center, side, rest.faded(0.5));
            return;
        }
        let labels = self.labels();
        let symbols = self.symbols();
        let (small, size) = (self.size * LABEL * k, self.size * k);
        // Text is centred on the middle of its capitals rather than of its
        // line, so that it lines up with the pictures and meters beside it.
        let (lift_small, lift) = (pen.capitals(0.0, small), pen.capitals(0.0, size));
        let under = self.under();
        let (style, ring, thick) = (self.style(), self.ring(), self.thick() * k);
        let lines = (self.line * k, self.unit * k);
        let shift = (self.kind == Kind::Gpu)
            .then(|| power::shift(self.device))
            .flatten();
        let draw =
            |scene: &mut Scene, pen: &mut Pen, part: Part, i: usize, [p0, p1]: [Point; 2]| {
                let share = shares.map(|s| s[i].clamp(0.0, 1.0));
                let hot = share.is_some_and(|s| s >= self.look.alert);
                let paints = meter::paints(&self.meters, pen.theme, rest, i, hot);
                let mid = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
                match part {
                    Part::Icon => {
                        let side = if ring {
                            meter::draw(scene, style, [p0, p1], false, share, lines, paints);
                            self.icon() * k * RING_PICTURE
                        } else {
                            p1.y - p0.y
                        };
                        pen.icon(scene, symbols[i], mid, side, paints.icon);
                        // A power limit away from its default: a bolt on the
                        // chip's top corner, under it in one colour and over
                        // it in another, so that a raised limit, which heats
                        // the card, never reads as a lowered one.
                        if let (Some(shift), 0) = (shift, i) {
                            let kind = match shift {
                                power::Shift::Under => icon_badge::Kind::PowerUnder,
                                power::Shift::Over => icon_badge::Kind::PowerOver,
                            };
                            let at = icon_badge::corner(mid, side, icon_badge::Corner::TopRight);
                            let color = icon_badge::color(pen, kind);
                            let inside = icon_badge::Inside::Symbol(Symbol::Bolt);
                            icon_badge::draw(scene, pen, at, side, inside, color);
                        }
                    }
                    Part::Text => {
                        let at = Point::new(mid.x, mid.y - lift_small);
                        let faint = ink.alpha(0.5);
                        pen.write(scene, labels[i], at, Align::Middle, small, faint);
                    }
                    Part::Meter => {
                        meter::draw(scene, style, [p0, p1], false, share, lines, paints);
                    }
                    Part::Upright => {
                        meter::draw(scene, style, [p0, p1], true, share, lines, paints);
                    }
                    Part::Value => {
                        let text = share.map_or_else(|| "–".to_owned(), percent);
                        let color = if hot { pen.theme.alert } else { ink };
                        // After a meter beside, a number starts where it
                        // ends, and the room for a wider one is left after
                        // it, where it parts this figure from the next.
                        // Over a meter, it keeps to the meter's right end.
                        let horizontal = self.orientation == Orientation::Horizontal;
                        let beside = self.look.meter == Meter::Beside && !ring;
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
            let hot = share.is_some_and(|s| s >= self.look.alert);
            let paints = meter::paints(&self.meters, pen.theme, rest, i, hot);
            let top = y + size * 0.45 + UNDER_GAP * k;
            let room = [Point::new(x0, top), Point::new(x1, top + thick)];
            meter::draw(scene, style, room, false, share, lines, paints);
        };
        match self.orientation {
            Orientation::Horizontal => {
                let lifted = if under { UNDER_GAP * k + thick } else { 0.0 };
                let y = center.y - lifted / 2.0;
                let mut x = center.x - self.length / 2.0 + PAD * k;
                for i in self.shown() {
                    let mut last = (x, x);
                    for part in self.parts() {
                        let w = self.part_w(part, i) * k;
                        let h = match part {
                            Part::Icon | Part::Upright => self.part_h(part) * k,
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
                        y += UNDER_GAP * k + thick;
                    }
                    y += (GAP - INNER) * k;
                }
            }
        }
    }
}
