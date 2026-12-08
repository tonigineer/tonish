//! What a widget shows while the pointer rests on it, or as the shell
//! brings it out to say a change: the figure it leads with, what that was
//! before a change, and a few facts, each by a picture or a dot in a
//! colour, on a small badge hanging from the bar under the widget, joined
//! to it by concave corners so that it reads as part of the bar, in the
//! style `hover.style` picks.
//!
//! A widget only builds its [`Hover`]. This module alone lays it out,
//! draws it and caps how many facts show, so that every widget's hover is
//! the same design, and none can grow past the few lines `hover.detail`
//! promises however much its widget knows.

use engine::Side;
use renderer::{Circle, Point, Rgba, Scene, Window};

use super::{Align, Pen, graph};
use crate::config::{HoverDetail, HoverLook, HoverStyle};
use crate::fonts::{Family, Fonts};
use crate::hang::Edges;
use crate::icons::symbols::Symbol;
use crate::liquid::Edge;
use crate::liquid::badge::{self, Badge, into_edge, underline};
use crate::motion::smoothstep;
use crate::theme::Theme;

/// A hover: the figure it leads with, its last minute where the widget
/// keeps one, and the facts under it, most important first.
#[derive(Clone, Debug)]
pub struct Hover {
    /// What the detailed form's heading says, in place of the lead's label.
    title: Option<String>,
    lead: Figure,
    /// What the lead was before it changed, which the hover says it came
    /// from.
    before: Option<Figure>,
    trend: Option<Trend>,
    facts: Vec<Figure>,
}

#[derive(Clone, Debug, PartialEq)]
struct Figure {
    mark: Mark,
    tone: Tone,
    label: String,
    value: String,
}

/// The lead figure's readings over the last minute, oldest first and `None`
/// before the first, the newest the `taken`th counted, which places them
/// in their columns; and how a value of it is written, which its low, mean
/// and high are written in too, so that the hover knows no units.
#[derive(Clone, Debug)]
struct Trend {
    values: Vec<Option<f32>>,
    taken: u64,
    format: fn(f32) -> String,
}

/// What tells a figure apart, in its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    Symbol(Symbol),
    /// A sign, such as the launcher's prefixes.
    Sign(&'static str),
    Dot,
}

/// A figure's colour, by its role in the scheme, or its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tone {
    Accent,
    Second,
    Alert,
    Good,
    Bad,
    Faint,
    Own(Rgba),
}

impl Tone {
    fn color(self, t: &Theme) -> Rgba {
        match self {
            Tone::Accent => t.primary,
            Tone::Second => t.secondary,
            Tone::Alert => t.alert,
            Tone::Good => t.good,
            Tone::Bad => t.bad,
            Tone::Faint => t.on_surface.alpha(0.5),
            Tone::Own(c) => c,
        }
    }
}

/// The most facts a detailed hover shows, without the columns of its last
/// minute and under them.
const MOST_FACTS: usize = 3;
const MOST_FACTS_WITH_TREND: usize = 2;

impl Hover {
    /// Leading with `value`, which the detailed form's heading names by
    /// `label` unless [`Hover::titled`] gives it a title. A value without a
    /// label stands alone after its mark, as the clock's date does.
    pub(crate) fn lead(
        mark: Mark,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            title: None,
            lead: Figure::new(mark, tone, label, value),
            before: None,
            trend: None,
            facts: Vec::new(),
        }
    }

    pub(crate) fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Changed to the lead from `value`, by its `mark`, which shows before
    /// the lead, faint, with an arrow to it. The simple form says only the
    /// change, as its one line has no room left for a fact after it.
    pub(crate) fn from(mut self, mark: Mark, value: impl Into<String>) -> Self {
        self.before = Some(Figure::new(mark, Tone::Faint, "", value));
        self
    }

    /// With the lead's last minute, `values`, oldest first and `None` before
    /// the first reading, the newest the `taken`th counted, each written by
    /// `format`, as its value is. Fewer than two readings make no columns,
    /// and leave the room to the facts.
    pub(crate) fn trend(
        mut self,
        values: Vec<Option<f32>>,
        taken: u64,
        format: fn(f32) -> String,
    ) -> Self {
        let readings = values.iter().flatten().count();
        self.trend = (readings >= 2).then_some(Trend {
            values,
            taken,
            format,
        });
        self
    }

    /// With a fact after those before it, which shows only while the caps
    /// leave room for it, so that a widget lists its facts most important
    /// first. A fact without a value is its label alone, as the launcher's
    /// are.
    pub(crate) fn fact(
        mut self,
        mark: Mark,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.facts.push(Figure::new(mark, tone, label, value));
        self
    }

    /// The facts the detailed form shows.
    fn shown(&self) -> &[Figure] {
        let most = if self.trend.is_some() {
            MOST_FACTS_WITH_TREND
        } else {
            MOST_FACTS
        };
        &self.facts[..self.facts.len().min(most)]
    }

    fn heading(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.lead.label)
    }

    /// What the detailed form's heading sets before the lead's value,
    /// faint, where it changed: what it was, and an arrow.
    fn change(&self) -> Option<String> {
        let b = self.before.as_ref()?;
        Some(format!("{} {ARROW} ", b.value))
    }
}

/// What the widgets' tests read of a hover they built, since nothing else
/// outside this module reads one.
#[cfg(test)]
impl Hover {
    /// Every figure, shown or not, as its label and its value, the lead's
    /// first.
    pub(crate) fn figures(&self) -> Vec<(&str, &str)> {
        (std::iter::once(&self.lead).chain(&self.facts))
            .map(|f| (f.label.as_str(), f.value.as_str()))
            .collect()
    }

    /// The lead's last minute and the readings counted, as
    /// [`graph::columns`] takes them.
    pub(crate) fn minute(&self) -> Option<(&[Option<f32>], u64)> {
        self.trend.as_ref().map(|t| (t.values.as_slice(), t.taken))
    }

    /// The value the lead changed from, where [`Hover::from`] gave one.
    pub(crate) fn before(&self) -> Option<&str> {
        self.before.as_ref().map(|b| b.value.as_str())
    }
}

impl Figure {
    fn new(mark: Mark, tone: Tone, label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            mark,
            tone,
            label: label.into(),
            value: value.into(),
        }
    }

    /// What the simple form shows of it after the lead, its label and its
    /// value, either of which may be empty.
    fn glance(&self) -> String {
        format!("{} {}", self.label, self.value).trim().to_owned()
    }
}

impl Trend {
    /// Its low, mean and high, written as its values are, from the readings
    /// themselves: what the minute spans, whatever the figure's unit.
    fn spread(&self) -> [String; 3] {
        let v: Vec<f32> = self.values.iter().flatten().copied().collect();
        let low = v.iter().copied().fold(f32::INFINITY, f32::min);
        let high = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
        let f = self.format;
        [
            format!("low {}", f(low)),
            format!("mean {}", f(mean)),
            format!("high {}", f(high)),
        ]
    }
}

/// In shares of the hover's text size: the room round it; a line's height
/// and the room between two; a mark's side and the room after it, which
/// is the room between any two things on a line; the least room between
/// a label and its value set to the right; and the small text's size, of
/// the facts and of the low, mean and high.
const PAD: (f32, f32) = (0.95, 0.65);
const LINE: (f32, f32) = (1.1, 0.5);
const MARK: (f32, f32) = (1.1, 0.7);
const APART: f32 = 1.4;
const SMALL: f32 = 0.82;
/// The columns of the last minute, in shares of the text size: their box on
/// the simple form's line; on the detailed form their box, which grows to
/// the hover's width, and the room under it before its low, mean and high.
const SIMPLE_TREND: (f32, f32) = (4.5, 1.1);
const DETAILED_TREND: (f32, f32) = (13.0, 2.6);
const UNDER_TREND: f32 = 0.3;
/// The columns' base line's share of the text's colour.
const BASE: f32 = 0.08;
/// The faint text's share of the text's colour.
const FAINT: f32 = 0.55;
/// Between what a figure was and what it is now.
const ARROW: &str = "→";

/// In logical pixels, the width of the line along an underlined badge's
/// far side, at its middle.
const UNDERLINE: f32 = 2.0;
/// What a drop says shows from the first share of its way out to the
/// second: earlier, it would show past the badge while the badge is still
/// a sliver.
pub(crate) const DROP_TEXT: (f32, f32) = (0.55, 0.95);

/// The hover's size in logical pixels, with its text `em` to the em, in
/// the form `look.detail` picks.
pub(crate) fn size(h: &Hover, fonts: &mut Fonts, em: f32, look: &HoverLook) -> (f32, f32) {
    let mark = (MARK.0 + MARK.1) * em;
    let (width, height) = match look.detail {
        HoverDetail::Simple => {
            let value = fonts.measure(Family::Sans, &h.lead.value, em);
            let after = match (&h.before, &h.trend, h.facts.first()) {
                (Some(_), ..) => 0.0,
                (None, Some(_), _) => (MARK.1 + SIMPLE_TREND.0) * em,
                (None, None, Some(f)) => {
                    2.0 * MARK.1 * em
                        + fonts.measure(Family::Sans, "·", em)
                        + fonts.measure(Family::Sans, &f.glance(), em)
                }
                (None, None, None) => 0.0,
            };
            let before = (h.before.as_ref()).map_or(0.0, |b| {
                let mut measure = |text: &str| fonts.measure(Family::Sans, text, em);
                mark + measure(&b.value) + measure(ARROW) + 2.0 * MARK.1 * em
            });
            (before + mark + value + after, LINE.0 * em)
        }
        HoverDetail::Detailed => {
            let value = h.change().unwrap_or_default() + &h.lead.value;
            let mut width = mark + pair(fonts, h.heading(), &value, em);
            let mut height = LINE.0 * em;
            if let Some(trend) = &h.trend {
                let spread: f32 = (trend.spread().iter())
                    .map(|t| fonts.measure(Family::Sans, t, SMALL * em))
                    .sum();
                width = width
                    .max(DETAILED_TREND.0 * em)
                    .max(spread + 2.0 * APART * em);
                height += (LINE.1 + DETAILED_TREND.1 + UNDER_TREND + SMALL) * em;
            }
            for f in h.shown() {
                width = width.max(mark + pair(fonts, &f.label, &f.value, SMALL * em));
                height += (LINE.1 + LINE.0) * em;
            }
            (width, height)
        }
    };
    (
        (width + 2.0 * PAD.0 * em).ceil(),
        (height + 2.0 * PAD.1 * em).ceil(),
    )
}

/// How long `label` and `value` are at `size` to the em, on a line that
/// sets the value to the right, with room between the two where both are.
fn pair(fonts: &mut Fonts, label: &str, value: &str, size: f32) -> f32 {
    let apart = if label.is_empty() || value.is_empty() {
        0.0
    } else {
        APART * size
    };
    fonts.measure(Family::Sans, label, size) + apart + fonts.measure(Family::Sans, value, size)
}

/// The badge's corners and line, as `look` has them, before they are cut
/// to its depth. Its line is the bar's, in `bar`, as round a panel's card,
/// since its fill covers the bar's line where they join, and without a line
/// of its own the bar's would stop at it; an outlined badge's is its own
/// width, but never thinner than the bar's, in the bar's colour.
fn edges(look: &HoverLook, bar: Edges) -> Edges {
    Edges {
        radii: [look.radius; 4],
        inverse_radius: look.inverse_radius,
        border: match look.style {
            HoverStyle::Outlined => look.border.max(bar.border),
            HoverStyle::Drop | HoverStyle::Underlined => bar.border,
        },
        border_color: bar.border_color,
    }
}

/// How far past its sides along the edge a badge holding `depth` across,
/// hanging from an edge on `side` of it, under a bar with the edges `bar`,
/// takes room, as [`badge::beside`] has it. The shell hangs it no nearer
/// the bar's ends.
pub(crate) fn beside(look: &HoverLook, bar: Edges, depth: f32, side: Side) -> f32 {
    badge::beside(&edges(look, bar).fit(depth, side).outside())
}

/// The hover `h` on its badge, which hangs from `edge` and holds `rest` at
/// rest, its near side on the edge, with its line outside that. `grow` is
/// how far it has come out of the bar, from 0 to 1 and past 1 while it
/// overshoots: a drop swells to it, and the other styles slide out from
/// behind the edge by it. `bar` has the bar's line, which runs on round
/// it, its colour resolved in the colours the bar draws it in, since `pen`
/// has the widget's own.
///
/// Its fill covers the bar's line where they join, by the edge's overlap,
/// and nothing it draws reaches further into the bar, where the bar's own
/// surface shows the widgets. Its concave corners shrink to the room the
/// bar's straight edge leaves beside its line.
pub(crate) fn draw_badge(
    h: &Hover,
    scene: &mut Scene,
    pen: &mut Pen,
    edge: &Edge,
    rest: [Point; 2],
    grow: f32,
    em: f32,
    look: &HoverLook,
    bar: Edges,
) {
    let t = pen.theme.clone();
    let [a, b] = rest.map(|p| edge.local((p.x, p.y)));
    let holds = (a.0.min(b.0), a.0.max(b.0));
    let (near, depth) = (a.1.min(b.1), (a.1 - b.1).abs());
    // The whole shape, its line round what it holds, as a panel's card's.
    let e = edges(look, bar).fit(depth, edge.side).outside();
    let (radius, line) = (e.radii[0], e.border);
    let outline = e.line_color(&t);
    let (start, end) = (holds.0 - line, holds.1 + line);
    let room = (start - edge.straight.0).min(edge.straight.1 - end);
    let curves = e.inverse_radius.min(room).max(0.0);
    let into = into_edge(radius, line);
    let (cover, fill) = (-edge.overlap, t.surface);
    let out = grow.clamp(0.0, 1.0);
    // Faded in as it comes out, so that a drop's first sliver casts no
    // line of shadow at full strength.
    let shadow = pen.shadow.faded(look.shadow * out);
    // What it says, laid out at its full size, so that it never reflows,
    // and cut to where the badge shows.
    let (shows, card, fade) = match look.style {
        HoverStyle::Drop => {
            let deep = depth * grow.max(0.0);
            let e = Edges {
                inverse_radius: curves,
                ..e
            };
            let badge = Badge::lined(&e, holds, near, deep);
            badge.shadow(scene, edge, &shadow);
            badge.draw(scene, edge, line, cover, fill, outline);
            let shows = edge.rect((start + line, near), (end - line, near + deep));
            (shows, rest, smoothstep(DROP_TEXT.0, DROP_TEXT.1, grow))
        }
        HoverStyle::Underlined | HoverStyle::Outlined => {
            // In from as deep in the bar as the concave corners reach, the
            // fill's inside a line included: any nearer, and the round
            // union would bridge its far side to the edge before it comes
            // out.
            let hidden = into.max(curves + line);
            let back = (1.0 - out) * (depth + line + hidden);
            let (near, far) = (near - back, near + depth - back);
            let badge = Badge {
                along: (start, end),
                across: (near - into, far + line),
                radius,
                blend: curves,
            };
            badge.shadow(scene, edge, &shadow);
            if look.style == HoverStyle::Underlined {
                // Inside the line, where there is one: the stripe along the
                // far side, then the fill short of it.
                if line > 0.0 {
                    scene.push(badge.liquid(edge, 0.0, -line, outline));
                }
                let ink = opaque(figure_color(h.lead.tone, &t, look), fill);
                let inside = Badge {
                    along: (start + line, end - line),
                    across: (near - into, far),
                    radius: (radius - line).max(0.0),
                    ..badge
                };
                underline(scene, edge, &inside, ink);
                let filled = Badge {
                    across: (near - into, far + line - UNDERLINE),
                    ..badge
                };
                scene.push(filled.liquid(edge, line, cover, fill));
            } else {
                // Its own line may be thicker than the bar's, but reaches
                // into the bar no deeper than the fill does, or it would
                // cover the bar's widgets where the bar has a thinner line
                // or none, as the shipped bar has.
                let reach = edge.overlap.min(line);
                scene.push(badge.liquid(edge, 0.0, -reach, outline));
                scene.push(badge.liquid(edge, line, cover, fill));
            }
            // Cut at the edge, so that it comes out from behind the bar.
            (
                rest,
                edge.rect((start + line, near), (end - line, far)),
                1.0,
            )
        }
    };
    let before = scene.set_window(Some(Window::new(shows)));
    draw(h, scene, pen, card, em, fade, look);
    scene.set_window(before);
}

/// `color` laid over `under`, as one colour as opaque as `under`, for a
/// line drawn over nothing that has to look as it would on the badge.
fn opaque(color: Rgba, under: Rgba) -> Rgba {
    under.mix(color.alpha(1.0), color.a as f32 / 255.0)
}

/// The colour of a figure in `tone`, or with `look.colors` off, of every
/// figure.
fn figure_color(tone: Tone, t: &Theme, look: &HoverLook) -> Rgba {
    if look.colors {
        tone.color(t)
    } else {
        t.on_surface.alpha(0.6)
    }
}

/// The hover on its card `[p0, p1]`, faded in by `fade`, in the form
/// `look.detail` picks.
pub(crate) fn draw(
    h: &Hover,
    scene: &mut Scene,
    pen: &mut Pen,
    [p0, p1]: [Point; 2],
    em: f32,
    fade: f32,
    look: &HoverLook,
) {
    let t = pen.theme.clone();
    let ink = |a: f32| t.on_surface.alpha(a * fade);
    let paint = |tone: Tone| figure_color(tone, &t, look).faded(fade);
    let (x0, x1) = (p0.x + PAD.0 * em, p1.x - PAD.0 * em);
    let top = p0.y + PAD.1 * em;
    let y = top + LINE.0 * em / 2.0;
    let lead = &h.lead;
    let mut start = x0;
    if let Some(b) = h
        .before
        .as_ref()
        .filter(|_| look.detail == HoverDetail::Simple)
    {
        draw_mark(scene, pen, b.mark, Point::new(start, y), em, paint(b.tone));
        let x = start + (MARK.0 + MARK.1) * em;
        pen.write(
            scene,
            &b.value,
            Point::new(x, y),
            Align::Start,
            em,
            ink(FAINT),
        );
        let x = x + pen.width(&b.value, em) + MARK.1 * em;
        pen.write(scene, ARROW, Point::new(x, y), Align::Start, em, ink(FAINT));
        start = x + pen.width(ARROW, em) + MARK.1 * em;
    }
    draw_mark(
        scene,
        pen,
        lead.mark,
        Point::new(start, y),
        em,
        paint(lead.tone),
    );
    let after = start + (MARK.0 + MARK.1) * em;
    match look.detail {
        HoverDetail::Simple => {
            let at = Point::new(after, y);
            pen.write(scene, &lead.value, at, Align::Start, em, ink(0.92));
            let x = after + pen.width(&lead.value, em) + MARK.1 * em;
            match (&h.before, &h.trend, h.facts.first()) {
                (Some(_), ..) => {}
                (None, Some(trend), _) => {
                    let (w, tall) = (SIMPLE_TREND.0 * em, SIMPLE_TREND.1 * em);
                    let rect = [
                        Point::new(x, y - tall / 2.0),
                        Point::new(x + w, y + tall / 2.0),
                    ];
                    let (color, minute) = (paint(lead.tone), (&trend.values[..], trend.taken));
                    graph::columns(scene, minute, rect, color, ink(BASE), em);
                }
                (None, None, Some(f)) => {
                    pen.write(scene, "·", Point::new(x, y), Align::Start, em, ink(FAINT));
                    let x = x + pen.width("·", em) + MARK.1 * em;
                    let at = Point::new(x, y);
                    pen.write(scene, &f.glance(), at, Align::Start, em, ink(FAINT));
                }
                (None, None, None) => {}
            }
        }
        HoverDetail::Detailed => {
            let ends = [after, x1];
            let (heading, value) = (h.heading(), lead.value.as_str());
            write_pair(
                scene,
                pen,
                ends,
                y,
                (heading, ink(0.95)),
                (value, ink(0.92)),
                em,
            );
            if let Some(change) = h.change() {
                let at = Point::new(x1 - pen.width(value, em), y);
                pen.write(scene, &change, at, Align::End, em, ink(FAINT));
            }
            let mut top = top + LINE.0 * em;
            let small = SMALL * em;
            if let Some(trend) = &h.trend {
                top += LINE.1 * em;
                let bottom = top + DETAILED_TREND.1 * em;
                let rect = [Point::new(x0, top), Point::new(x1, bottom)];
                let (color, minute) = (paint(lead.tone), (&trend.values[..], trend.taken));
                graph::columns(scene, minute, rect, color, ink(BASE), em);
                let y = bottom + UNDER_TREND * em + small / 2.0;
                let [low, mean, high] = trend.spread();
                let middle = (x0 + x1) / 2.0;
                for (text, x, align) in [
                    (low, x0, Align::Start),
                    (mean, middle, Align::Middle),
                    (high, x1, Align::End),
                ] {
                    pen.write(scene, &text, Point::new(x, y), align, small, ink(FAINT));
                }
                top = bottom + (UNDER_TREND + SMALL) * em;
            }
            for f in h.shown() {
                top += LINE.1 * em;
                let y = top + LINE.0 * em / 2.0;
                draw_mark(scene, pen, f.mark, Point::new(x0, y), em, paint(f.tone));
                let (label, value) = (
                    (f.label.as_str(), ink(FAINT)),
                    (f.value.as_str(), ink(0.92)),
                );
                write_pair(scene, pen, ends, y, label, value, small);
                top += LINE.0 * em;
            }
        }
    }
}

/// `label` from the start of `[x0, x1]` and `value` set to its end, each
/// in its colour, `size` to the em, their middles at `y`; a value without
/// a label after the line's mark, as the clock's date is.
fn write_pair(
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    y: f32,
    (label, label_ink): (&str, Rgba),
    (value, value_ink): (&str, Rgba),
    size: f32,
) {
    if label.is_empty() {
        pen.write(
            scene,
            value,
            Point::new(x0, y),
            Align::Start,
            size,
            value_ink,
        );
        return;
    }
    pen.write(
        scene,
        label,
        Point::new(x0, y),
        Align::Start,
        size,
        label_ink,
    );
    pen.write(scene, value, Point::new(x1, y), Align::End, size, value_ink);
}

/// `mark` at the start of a line, from `x` along it, its middle at `y`
/// across.
fn draw_mark(scene: &mut Scene, pen: &mut Pen, mark: Mark, at: Point, em: f32, color: Rgba) {
    let side = MARK.0 * em;
    let middle = Point::new(at.x + side / 2.0, at.y);
    match mark {
        Mark::Symbol(symbol) => pen.icon(scene, symbol, middle, side, color),
        Mark::Sign(s) => pen.write(scene, s, middle, Align::Middle, em * 1.05, color),
        Mark::Dot => scene.push(Circle {
            center: middle,
            r: side * 0.22,
            color,
        }),
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::*;
    use crate::config::{Config, Shadow};
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::drawn;
    use crate::testing::{self, with_pen};
    use crate::units::{human, percent};

    const EM: f32 = 12.0;

    /// Leading with the CPU over its last minute, as the system's does.
    fn with_trend(facts: usize) -> Hover {
        let minute = [0.1, 0.3, 0.2, 0.6, 0.42].map(Some).to_vec();
        let h = Hover::lead(Mark::Symbol(Symbol::Cpu), Tone::Accent, "CPU", "42%")
            .trend(minute, 5, percent);
        with_facts(h, facts)
    }

    /// Leading with the date and no label, as the clock's does.
    fn without_trend(facts: usize) -> Hover {
        let date = "Saturday, 7 November 2026";
        with_facts(
            Hover::lead(Mark::Symbol(Symbol::Calendar), Tone::Accent, "", date),
            facts,
        )
    }

    fn with_facts(mut h: Hover, n: usize) -> Hover {
        for k in 0..n {
            h = h.fact(
                Mark::Dot,
                Tone::Second,
                format!("Fact {k}"),
                format!("{k} GiB"),
            );
        }
        h
    }

    fn look(detail: HoverDetail, colors: bool) -> HoverLook {
        HoverLook {
            detail,
            colors,
            ..Config::default().hover
        }
    }

    fn sized(h: &Hover, detail: HoverDetail) -> (f32, f32) {
        with_pen(|pen| size(h, pen.fonts, EM, &look(detail, true)))
    }

    /// `h` on a card of its own size, from the corner.
    fn drawn_on(h: &Hover, look: &HoverLook) -> Scene {
        let (w, tall) = with_pen(|pen| size(h, pen.fonts, EM, look));
        let card = [Point::new(0.0, 0.0), Point::new(w, tall)];
        let mut scene = Scene::new();
        with_pen(|pen| draw(h, &mut scene, pen, card, EM, 1.0, look));
        scene
    }

    /// The colours of the lines of text, in the order they were written.
    fn texts(scene: &Scene) -> Vec<Rgba> {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.color())
            .collect()
    }

    /// The boxes of the shapes in `color` that aren't text or pictures:
    /// the columns of the last minute, but for a dot in that colour.
    fn columns_in(scene: &Scene, color: Rgba) -> Vec<[Point; 2]> {
        (scene.shapes.iter())
            .filter(|s| s.sdf().is_some() && s.color() == color)
            .map(|s| s.bounds())
            .collect()
    }

    /// The columns of [`with_trend`]'s minute, in the scheme's accent.
    fn columns(scene: &Scene) -> Vec<[Point; 2]> {
        columns_in(scene, Theme::builtin().primary)
    }

    /// Whether the columns of its last minute or a fact follow the lead,
    /// where the detailed form takes more.
    #[test]
    fn a_simple_hover_is_one_line() {
        let line = ((LINE.0 + 2.0 * PAD.1) * EM).ceil();
        for h in [with_trend(2), without_trend(3), without_trend(0)] {
            assert_eq!(sized(&h, HoverDetail::Simple).1, line);
        }
        for h in [with_trend(2), without_trend(3)] {
            assert!(sized(&h, HoverDetail::Detailed).1 > line);
        }
    }

    /// In their box on the line, on a base line along its foot, and
    /// without a fact.
    #[test]
    fn a_simple_hover_with_a_trend_draws_its_columns_after_the_value() {
        let scene = drawn_on(&with_trend(2), &look(HoverDetail::Simple, true));
        let value = with_pen(|pen| pen.width("42%", EM));
        let after = (PAD.0 + MARK.0 + 2.0 * MARK.1) * EM + value;
        let (middle, half) = ((PAD.1 + LINE.0 / 2.0) * EM, SIMPLE_TREND.1 * EM / 2.0);
        let end = after + SIMPLE_TREND.0 * EM;
        let columns = columns(&scene);
        assert_eq!(columns.len(), 5, "one a reading");
        for [a, b] in columns {
            assert!(a.x >= after && b.x <= end, "{a:?} {b:?} after {after}");
            assert!(a.y >= middle - half - 1e-3 && b.y <= middle + half + 1e-3);
        }
        let base = Theme::builtin().on_surface.alpha(BASE);
        let [[a, b]] = columns_in(&scene, base)[..] else {
            panic!("no base line");
        };
        assert!((a.x - after).abs() < 1e-3 && (b.x - end).abs() < 1e-3);
        assert!((b.y - (middle + half)).abs() < 1e-3, "{b:?}");
        assert_eq!(texts(&scene).len(), 1, "the value, and no fact");
    }

    /// The first fact in faint text after a dot, and the others nowhere.
    #[test]
    fn a_simple_hover_without_one_shows_the_first_fact_faint() {
        let t = Theme::builtin();
        let faint = t.on_surface.alpha(FAINT);
        let scene = drawn_on(&without_trend(3), &look(HoverDetail::Simple, true));
        assert_eq!(texts(&scene), [t.on_surface.alpha(0.92), faint, faint]);
        assert!(columns(&scene).is_empty());
        let width = |facts| sized(&without_trend(facts), HoverDetail::Simple).0;
        assert_eq!(width(3), width(1));
        assert!(width(0) < width(1));
    }

    /// However many facts a widget gives, and with a trend of one reading,
    /// too few for columns, as without one.
    #[test]
    fn a_detailed_hover_shows_at_most_two_facts_under_a_trend_and_three_without() {
        let height = |h: Hover| sized(&h, HoverDetail::Detailed).1;
        assert!(height(with_trend(1)) < height(with_trend(2)));
        assert_eq!(height(with_trend(2)), height(with_trend(6)));
        assert!(height(without_trend(2)) < height(without_trend(3)));
        assert_eq!(height(without_trend(3)), height(without_trend(6)));
        let lone = Hover::lead(Mark::Dot, Tone::Accent, "CPU", "42%").trend(
            vec![None, Some(0.4)],
            1,
            percent,
        );
        assert_eq!(height(with_facts(lone, 6)), height(without_trend(3)));
        // Each line its label and its value: under the heading and the
        // value, the low, mean and high, then the facts.
        let detailed = look(HoverDetail::Detailed, true);
        let written = |h: Hover| texts(&drawn_on(&h, &detailed)).len();
        assert_eq!(written(with_trend(6)), 2 + 3 + 2 * 2);
        assert_eq!(
            written(without_trend(6)),
            1 + 3 * 2,
            "a date without a label"
        );
    }

    /// Of the readings there are, whatever the places before the first.
    #[test]
    fn low_mean_and_high_are_the_values_own_written_by_the_widget() {
        let shares = Trend {
            values: vec![None, None, Some(0.2), Some(0.3), Some(0.4), Some(0.9)],
            taken: 4,
            format: percent,
        };
        assert_eq!(shares.spread(), ["low 20%", "mean 45%", "high 90%"]);
        let rates = Trend {
            values: [1024.0, 1024.0, 4096.0].map(Some).to_vec(),
            taken: 3,
            format: |bytes| human(bytes, "B/s"),
        };
        let spread = ["low 1.0 KB/s", "mean 2.0 KB/s", "high 4.0 KB/s"];
        assert_eq!(rates.spread(), spread);
    }

    /// In the text's colour, as faint as the marks, rather than the lead's.
    #[test]
    fn without_colours_the_columns_take_the_text_s() {
        let t = Theme::builtin();
        let faint = t.on_surface.alpha(0.6);
        let drawn = |colors: bool| drawn_on(&with_trend(0), &look(HoverDetail::Detailed, colors));
        let (with, without) = (drawn(true), drawn(false));
        assert_eq!(columns(&with).len(), 5);
        assert!(columns_in(&with, faint).is_empty());
        assert_eq!(columns_in(&without, faint).len(), 5);
        assert!(columns(&without).is_empty());
    }

    /// The layout's as it changed to master from scrolling, as the layout
    /// widget's announcement has it.
    fn changed() -> Hover {
        let master = Mark::Symbol(Symbol::LayoutMaster);
        Hover::lead(master, Tone::Accent, "Layout", "master")
            .fact(Mark::Dot, Tone::Second, "Workspace", "1")
            .from(Mark::Symbol(Symbol::LayoutScrolling), "scrolling")
    }

    /// The lines of text, in the order they were written.
    fn text_boxes(scene: &Scene) -> Vec<[Point; 2]> {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.bounds())
            .collect()
    }

    /// Along one line: what it was by its mark, the arrow, then the lead by
    /// its own, all on the card, and the fact left out.
    #[test]
    fn a_hover_from_another_draws_it_faint_before_an_arrow() {
        let t = Theme::builtin();
        let simple = look(HoverDetail::Simple, true);
        let (scene, icons) = drawn(|| drawn_on(&changed(), &simple));
        let faint = t.on_surface.alpha(FAINT);
        assert_eq!(texts(&scene), [faint, faint, t.on_surface.alpha(0.92)]);
        let marks: Vec<_> = icons.iter().map(|i| (i.symbol, i.color)).collect();
        let want = [
            (Symbol::LayoutScrolling, Tone::Faint.color(&t)),
            (Symbol::LayoutMaster, t.primary),
        ];
        assert_eq!(marks, want);
        let [was, arrow, now] = text_boxes(&scene)[..] else {
            panic!("three lines of text");
        };
        let (from, to) = (icons[0].center.x, icons[1].center.x);
        assert!(
            from < was[0].x && was[1].x < arrow[0].x,
            "{was:?} {arrow:?}"
        );
        assert!(arrow[1].x < to && to < now[0].x, "{arrow:?} {to} {now:?}");
        let (width, _) = sized(&changed(), HoverDetail::Simple);
        assert!(now[1].x <= width - PAD.0 * EM + 1.0, "{now:?} on {width}");
    }

    /// Before the lead's value, at the heading's end, and faint; the lead's
    /// mark alone, as the heading has room for one.
    #[test]
    fn a_detailed_hover_from_another_says_it_in_its_heading() {
        let t = Theme::builtin();
        let detailed = look(HoverDetail::Detailed, true);
        let (scene, icons) = drawn(|| drawn_on(&changed(), &detailed));
        let (heading, value) = (t.on_surface.alpha(0.95), t.on_surface.alpha(0.92));
        let faint = t.on_surface.alpha(FAINT);
        assert_eq!(texts(&scene), [heading, value, faint, faint, value]);
        let boxes = text_boxes(&scene);
        let (label, now, was) = (boxes[0], boxes[1], boxes[2]);
        // The change ends where the value starts, and each text's coverage
        // is in whole pixels, so the two may share the one they meet in.
        assert!(
            label[1].x < was[0].x && was[1].x <= now[0].x + 1.0,
            "{was:?}"
        );
        assert!((was[0].y + was[1].y - now[0].y - now[1].y).abs() < 4.0);
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::LayoutMaster]);
        let (width, _) = sized(&changed(), HoverDetail::Detailed);
        assert!(now[1].x <= width - PAD.0 * EM + 1.0, "{now:?} on {width}");
    }

    /// Its one line has no room left for them after the change.
    #[test]
    fn a_simple_hover_from_another_leaves_out_its_trend_and_facts() {
        let simple = look(HoverDetail::Simple, true);
        let h = with_trend(2).from(Mark::Symbol(Symbol::Cpu), "40%");
        assert!(columns(&drawn_on(&h, &simple)).is_empty());
        let h = without_trend(3).from(Mark::Symbol(Symbol::Calendar), "Friday");
        let written = texts(&drawn_on(&h, &simple)).len();
        assert_eq!(written, 3, "what it was, the arrow and the date");
    }

    /// The lead's and each fact's that is a symbol, as large as the mark's
    /// room, in its tone, but not a sign or a dot.
    #[test]
    fn a_hover_s_marks_are_symbols_in_the_set() {
        let h = Hover::lead(Mark::Symbol(Symbol::Clock), Tone::Accent, "", "Saturday")
            .fact(Mark::Sign("!"), Tone::Second, "run a command", "")
            .fact(Mark::Dot, Tone::Second, "Week 45", "84% of the year");
        let rect = [Point::new(0.0, 0.0), Point::new(400.0, 120.0)];
        let detailed = look(HoverDetail::Detailed, true);
        let ((), icons) = with_pen(|pen| {
            pen.icons.set = IconSet::Solar;
            drawn(|| draw(&h, &mut Scene::new(), pen, rect, EM, 1.0, &detailed))
        });
        assert_eq!(icons.len(), 1, "the clock's mark alone");
        let mark = icons[0];
        assert_eq!((mark.set, mark.symbol), (IconSet::Solar, Symbol::Clock));
        assert_eq!(mark.side, MARK.0 * EM);
        assert_eq!(mark.color, Tone::Accent.color(&Theme::builtin()));
    }

    /// The surface the badges are drawn on, in logical pixels, and where
    /// the bar's edge runs across its top.
    const SURFACE: (f32, f32) = (400.0, 120.0);
    const EDGE: f32 = 40.0;
    /// Where a badge 160 long and 40 deep starts along the edge, at rest.
    const START: f32 = 120.0;

    const CLEAR: [u8; 4] = [0; 4];

    /// The edge of a bar along the top of the surface, straight all along,
    /// with a line `overlap` wide.
    fn bar_edge(overlap: f32) -> Edge {
        Edge {
            side: Side::Below,
            edge: EDGE,
            overlap,
            screen: SURFACE,
            straight: (0.0, SURFACE.0),
            bar: None,
        }
    }

    /// The shipped hover, on a badge in `style`.
    fn styled(style: HoverStyle) -> HoverLook {
        HoverLook {
            style,
            ..Config::default().hover
        }
    }

    /// [`styled`], casting no shadow, for what the badge itself draws.
    fn unshaded(style: HoverStyle) -> HoverLook {
        HoverLook {
            shadow: 0.0,
            ..styled(style)
        }
    }

    const STYLES: [HoverStyle; 3] = [
        HoverStyle::Drop,
        HoverStyle::Underlined,
        HoverStyle::Outlined,
    ];

    /// A hover that says nothing, with only its dot near its start, so that
    /// its badge shows clear of text.
    fn quiet() -> Hover {
        Hover::lead(Mark::Dot, Tone::Accent, "", "")
    }

    /// `h` on its badge from `start` along `edge`, `grow` of the way out,
    /// its text set for a surface at `scale`, under the shipped shadow or
    /// `shadow`.
    fn badge_at(
        h: &Hover,
        start: f32,
        edge: &Edge,
        grow: f32,
        look: &HoverLook,
        scale: f32,
        shadow: Option<Shadow>,
    ) -> Scene {
        let rest = [
            Point::new(start, EDGE),
            Point::new(start + 160.0, EDGE + 40.0),
        ];
        let mut scene = Scene::new();
        with_pen(|pen| {
            pen.scale = scale;
            pen.shadow = shadow.unwrap_or(pen.shadow);
            let bar = crate::panel::bar_edges(&Config::default());
            draw_badge(h, &mut scene, pen, edge, rest, grow, EM, look, bar);
        });
        scene
    }

    fn badge(h: &Hover, edge: &Edge, grow: f32, look: &HoverLook) -> Scene {
        badge_at(h, START, edge, grow, look, 1.0, None)
    }

    /// What the CPU draws of `scene` on the surface at `scale`.
    fn picture(scene: &Scene, scale: f32) -> Picture {
        Picture::paint(SURFACE, scale, &scene.shapes)
    }

    /// The pixel at `(x, y)` in the picture's own pixels.
    fn pixel(p: &Picture, x: usize, y: usize) -> [u8; 4] {
        let i = (y * p.w as usize + x) * 4;
        p.px[i..i + 4].try_into().unwrap()
    }

    /// Whether `px` is the opaque `color`, to within 2 per channel.
    fn shows(px: [u8; 4], color: Rgba) -> bool {
        let want = [color.r, color.g, color.b, 255];
        px.iter().zip(want).all(|(&a, b)| a.abs_diff(b) <= 2)
    }

    /// How far a badge's concave corner beside its start reaches along the
    /// edge, in the picture's pixels: those of the row just past the edge
    /// before the badge that are more than half covered.
    fn reach(p: &Picture, scale: f32) -> usize {
        let (y, before) = ((EDGE * scale) as usize, (START * scale) as usize);
        (0..before).filter(|&x| pixel(p, x, y)[3] > 127).count()
    }

    /// Across, how far past the edge a badge reaches at its middle, in the
    /// picture's pixels: to the end of the last row more than half covered.
    fn far_side(p: &Picture, scale: f32) -> usize {
        let middle = ((START + 80.0) * scale) as usize;
        let last = (0..p.h as usize)
            .rev()
            .find(|&y| pixel(p, middle, y)[3] > 127);
        last.map_or(0, |y| y + 1 - (EDGE * scale) as usize)
    }

    /// The corners curve from 8 before and after it on the edge, the
    /// shipped `inverse_radius`.
    #[test]
    fn a_drop_badge_at_rest_fills_its_inverse_corners_against_the_edge() {
        let fill = Theme::builtin().surface;
        let scene = badge(&quiet(), &bar_edge(0.0), 1.0, &unshaded(HoverStyle::Drop));
        let p = picture(&scene, 1.0);
        for x in [118, 281] {
            assert!(shows(pixel(&p, x, 40), fill), "{x}: {:?}", pixel(&p, x, 40));
        }
        for x in [113, 286] {
            assert_eq!(pixel(&p, x, 46), CLEAR, "past the curve at {x}");
        }
        for x in [110, 289] {
            assert_eq!(pixel(&p, x, 40), CLEAR, "past the corner's tip at {x}");
        }
    }

    /// Swelling out of the bar as a panel does, and what it says still to
    /// come, which would spill past a sliver of a badge.
    #[test]
    fn a_drop_badge_half_out_is_half_as_deep_and_its_text_not_yet_shown() {
        let fill = Theme::builtin().surface;
        let look = unshaded(HoverStyle::Drop);
        let half = badge(&without_trend(0), &bar_edge(0.0), 0.5, &look);
        let p = picture(&half, 1.0);
        assert!(shows(pixel(&p, 200, 58), fill), "{:?}", pixel(&p, 200, 58));
        assert_eq!(pixel(&p, 200, 61), CLEAR);
        assert!(texts(&half).is_empty());
        let whole = badge(&without_trend(0), &bar_edge(0.0), 1.0, &look);
        assert_eq!(texts(&whole).len(), 1, "the date");
    }

    /// The bar's own surface shows the widgets there, which a badge drawn
    /// over them would cover, what it says included.
    #[test]
    fn a_badge_draws_nothing_across_its_edge_into_the_bar() {
        for style in STYLES {
            for grow in [0.1, 0.3, 0.5, 0.8, 1.0, 1.2] {
                let scene = badge(&without_trend(2), &bar_edge(0.0), grow, &styled(style));
                for scale in [1.0, 1.35] {
                    let p = picture(&scene, scale);
                    let bar = (EDGE * scale) as usize * p.w as usize * 4;
                    let drawn = p.px[..bar].iter().position(|&c| c != 0);
                    assert_eq!(drawn, None, "{style:?} at {grow} and {scale}");
                }
            }
        }
    }

    /// Over the bar's line, 2 wide, so that no line runs between the two.
    #[test]
    fn a_badge_covers_the_bar_s_line_by_the_border_where_they_join() {
        let fill = Theme::builtin().surface;
        for style in STYLES {
            let scene = badge(&quiet(), &bar_edge(2.0), 1.0, &styled(style));
            let p = picture(&scene, 1.0);
            for y in [38, 39] {
                let px = pixel(&p, 200, y);
                assert!(shows(px, fill), "{style:?} at {y}: {px:?}");
            }
            assert_eq!(pixel(&p, 200, 37), CLEAR, "{style:?}");
        }
    }

    /// Slid out from behind the bar's edge rather than grown: past the
    /// edge, the badge as at rest, what it says too, moved toward the bar
    /// and never faded. At a scale where it has moved a whole number of
    /// pixels, so that the two can be held against each other.
    #[test]
    fn a_sliding_badge_moves_whole_toward_the_bar_what_it_says_too() {
        let scale = 8.0;
        for style in [HoverStyle::Underlined, HoverStyle::Outlined] {
            let look = unshaded(style);
            let h = without_trend(0);
            let at = |grow| badge_at(&h, START, &bar_edge(0.0), grow, &look, scale, None);
            let (rest, sliding) = (at(1.0), at(0.875));
            assert_eq!(texts(&sliding), texts(&rest), "{style:?}");
            let (rest, sliding) = (picture(&rest, scale), picture(&sliding, scale));
            let by = far_side(&rest, scale) - far_side(&sliding, scale);
            assert!(by > 0, "{style:?}");
            // Inside the badge's sides, clear of its concave corners, and
            // from a pixel past the edge, where it comes out.
            let (x0, x1) = (
                ((START + 2.0) * scale) as usize,
                ((START + 158.0) * scale) as usize,
            );
            let from = ((EDGE + 1.0) * scale) as usize;
            for y in from..sliding.h as usize - by {
                for x in x0..x1 {
                    let (a, b) = (pixel(&sliding, x, y), pixel(&rest, x, y + by));
                    let near = a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= 2);
                    assert!(near, "{style:?} at ({x}, {y}): {a:?} for {b:?}");
                }
            }
        }
    }

    /// In the colour of the figure it leads with, or with `hover.colors`
    /// off, of its text, and only along its far side: none shows along its
    /// sides, where the fill over it is antialiased.
    #[test]
    fn an_underlined_badge_draws_its_lead_s_colour_along_its_far_side() {
        let t = Theme::builtin();
        for (colors, line) in [(true, t.primary), (false, t.surface.mix(t.on_surface, 0.6))] {
            let look = HoverLook {
                colors,
                ..styled(HoverStyle::Underlined)
            };
            let p = picture(&badge(&quiet(), &bar_edge(0.0), 1.0, &look), 1.0);
            for y in [78, 79] {
                let px = pixel(&p, 200, y);
                assert!(shows(px, line), "{colors} at {y}: {px:?}");
            }
            assert!(shows(pixel(&p, 200, 76), t.surface), "{colors}");
            for x in [120, 121, 278, 279] {
                let px = pixel(&p, x, 60);
                assert!(shows(px, t.surface), "{colors} at {x}: {px:?}");
            }
            // Half a pixel along, its sides half cover their columns, which
            // show the fill alone, faint, and none of the line under it.
            let half = badge_at(&quiet(), START + 0.5, &bar_edge(0.0), 1.0, &look, 1.0, None);
            let p = picture(&half, 1.0);
            let fill = [t.surface.r, t.surface.g, t.surface.b];
            for x in [120, 280] {
                let [r, g, b, a] = pixel(&p, x, 60);
                // Premultiplied, by the share of the pixel covered.
                let faint = fill.map(|c| (c as u16 * a as u16 / 255) as u8);
                let near = [r, g, b]
                    .iter()
                    .zip(faint)
                    .all(|(&c, f)| c.abs_diff(f) <= 2);
                assert!(a > 64 && near, "{colors} at {x}: {:?}", [r, g, b, a]);
            }
        }
    }

    /// Round the badge, in the bar's line's colour and width, and outside
    /// what it holds, from 120 to 280 and from 40 to 80, so that its text
    /// keeps the whole of it.
    #[test]
    fn a_hover_s_line_lies_outside_its_text() {
        let gold = Rgba::from_hex(0xffc40b, 1.0);
        let bar = Edges {
            border: 2.0,
            border_color: crate::config::Paint::Own(gold),
            ..crate::panel::bar_edges(&Config::default())
        };
        let rest = [
            Point::new(START, EDGE),
            Point::new(START + 160.0, EDGE + 40.0),
        ];
        let mut scene = Scene::new();
        let look = styled(HoverStyle::Drop);
        with_pen(|pen| {
            draw_badge(
                &quiet(),
                &mut scene,
                pen,
                &bar_edge(2.0),
                rest,
                1.0,
                EM,
                &look,
                bar,
            );
        });
        let p = picture(&scene, 1.0);
        for (x, y) in [(119, 60), (281, 60), (200, 81)] {
            assert!(shows(pixel(&p, x, y), gold), "at ({x}, {y})");
        }
        for (x, y) in [(121, 60), (279, 60), (200, 79)] {
            assert!(
                shows(pixel(&p, x, y), Theme::builtin().surface),
                "at ({x}, {y})"
            );
        }
    }

    /// Its line, 2 wide, outside what it holds, along the curve of a
    /// concave corner, with the fill inside it and nothing past it, and on
    /// round its side and far side.
    #[test]
    fn an_outlined_badge_s_line_runs_round_its_inverse_corners() {
        let t = Theme::builtin();
        let look = HoverLook {
            border: 2.0,
            ..unshaded(HoverStyle::Outlined)
        };
        let p = picture(&badge(&quiet(), &bar_edge(0.0), 1.0, &look), 1.0);
        // The badge holds 120 to 280 and 40 to 80, its line round it. The
        // corner's fill curves 8 round, about (112, 46), and its line 6.
        for (x, y) in [(117, 41), (118, 60), (119, 60), (200, 80), (200, 81)] {
            let px = pixel(&p, x, y);
            assert!(shows(px, t.outline), "at ({x}, {y}): {px:?}");
        }
        for (x, y) in [(125, 45), (121, 60), (200, 78)] {
            let px = pixel(&p, x, y);
            assert!(shows(px, t.surface), "at ({x}, {y}): {px:?}");
        }
        assert_eq!(pixel(&p, 114, 46), CLEAR);
    }

    /// Under the badge, beside it and past its far side, in every style.
    #[test]
    fn a_hover_casts_its_shadow_in_every_style() {
        for style in STYLES {
            let p = picture(&badge(&quiet(), &bar_edge(2.0), 1.0, &styled(style)), 1.0);
            for (x, y) in [(200, 85), (116, 60), (284, 60)] {
                let px = pixel(&p, x, y);
                assert!(testing::shaded(px), "{style:?} at ({x}, {y}): {px:?}");
            }
        }
    }

    /// Thrown up into the bar, it is cut at the bar's edge, before the
    /// bar's line, as it comes out and at rest: on the bar, only the
    /// badge's own fill and line over its line, which are opaque, where a
    /// shadow would be translucent.
    #[test]
    fn a_hover_casts_no_shadow_on_the_bar() {
        let up = Shadow {
            direction: 180.0,
            distance: 8.0,
            ..Config::default().shadow
        };
        for style in STYLES {
            for grow in [0.3, 0.6, 1.0, 1.2] {
                let edge = bar_edge(2.0);
                let scene = badge_at(&quiet(), START, &edge, grow, &styled(style), 1.0, Some(up));
                let p = picture(&scene, 1.0);
                let bar = EDGE as usize * p.w as usize * 4;
                let mut on_bar = p.px[..bar].as_chunks::<4>().0.iter();
                let only = on_bar.all(|&px| px == CLEAR || px[3] == 255);
                assert!(only, "{style:?} at {grow}");
                if grow == 1.0 {
                    let px = pixel(&p, 116, 60);
                    assert!(testing::shaded(px), "{style:?} beside it: {px:?}");
                }
            }
        }
    }

    /// As strong as `hover.shadow` of the shadow's strength: half as dark
    /// at a half, and at 0 nothing, as under a shadow that casts none.
    #[test]
    fn a_hover_casts_its_share_of_the_shadow_and_none_at_0() {
        let none = Shadow {
            strength: 0.0,
            ..Config::default().shadow
        };
        for style in STYLES {
            let look = |shadow| HoverLook {
                shadow,
                ..styled(style)
            };
            let drawn = |share, shadow| {
                let scene = badge_at(
                    &quiet(),
                    START,
                    &bar_edge(0.0),
                    1.0,
                    &look(share),
                    1.0,
                    shadow,
                );
                picture(&scene, 1.0)
            };
            let alpha = |share| pixel(&drawn(share, None), 200, 85)[3] as i32;
            let (whole, half) = (alpha(1.0), alpha(0.5));
            assert!(
                whole > 20 && (whole - 2 * half).abs() <= 2,
                "{style:?}: {whole} {half}"
            );
            let at_0 = drawn(0.0, None);
            assert!(at_0.px == drawn(1.0, Some(none)).px, "{style:?}");
        }
    }

    /// Before it has come out, no line of shadow along the edge where it
    /// will: its shadow fades in as it comes out.
    #[test]
    fn a_hover_not_yet_out_casts_no_shadow() {
        for style in STYLES {
            let p = picture(&badge(&quiet(), &bar_edge(0.0), 0.0, &styled(style)), 1.0);
            assert!(p.px.iter().all(|&c| c == 0), "{style:?}");
        }
    }

    /// Half out, its far side still past where its concave corners end:
    /// they are as at rest.
    #[test]
    fn a_drop_badge_s_corners_stay_round_while_its_box_reaches_out_past_them() {
        let look = unshaded(HoverStyle::Drop);
        let at = |grow| picture(&badge(&quiet(), &bar_edge(0.0), grow, &look), 1.0);
        let (half, rest) = (at(0.5), at(1.0));
        let fill = Theme::builtin().surface;
        assert!(shows(pixel(&half, 118, 40), fill));
        for (x0, x1) in [(106, 124), (276, 294)] {
            for y in 40..50 {
                for x in x0..x1 {
                    assert_eq!(pixel(&half, x, y), pixel(&rest, x, y), "at ({x}, {y})");
                }
            }
        }
    }

    /// As it goes back into the bar, its corners keep their reach while its
    /// box's straight side runs past them, and only then shrink with it,
    /// never growing again, to nothing once it is in.
    #[test]
    fn a_folding_badge_s_corners_shrink_only_as_its_box_nears_the_edge() {
        let look = styled(HoverStyle::Drop);
        let reach_at = |grow: f32| {
            let p = picture(&badge(&quiet(), &bar_edge(0.0), grow, &look), 1.0);
            reach(&p, 1.0)
        };
        let rest = reach_at(1.0);
        assert!(rest >= 4, "{rest}");
        let mut before = rest;
        for step in (0..=20).rev() {
            let grow = step as f32 / 20.0;
            let reach = reach_at(grow);
            if 40.0 * grow >= look.radius + look.inverse_radius {
                assert_eq!(reach, rest, "at {grow}");
            }
            assert!(reach <= before, "{reach} after {before} at {grow}");
            before = reach;
        }
        assert_eq!(before, 0);
    }

    /// From behind the edge, its corners are whole as soon as its box's
    /// straight side has come out past them.
    #[test]
    fn a_sliding_badge_s_corners_are_there_whenever_its_box_crosses_the_edge() {
        for style in [HoverStyle::Underlined, HoverStyle::Outlined] {
            let look = unshaded(style);
            let at = |grow| picture(&badge(&quiet(), &bar_edge(0.0), grow, &look), 1.0);
            let rest = reach(&at(1.0), 1.0);
            assert!(rest >= 4, "{style:?}: {rest}");
            let mut whole = 0;
            for step in 0..=20 {
                let p = at(step as f32 / 20.0);
                if far_side(&p, 1.0) as f32 >= look.radius + look.inverse_radius + 1.0 {
                    assert_eq!(reach(&p, 1.0), rest, "{style:?} at step {step}");
                    whole += 1;
                }
            }
            assert!(whole >= 5, "{style:?}: {whole}");
        }
    }

    /// At a fractional position and the scale of a zoomed monitor, over a
    /// light ground, the column its side lies in is the fill all through
    /// the corner's rows: a corner drawn as a shape of its own, antialiased
    /// on that column as the box is, would let the ground show between.
    #[test]
    fn a_badge_shows_no_seam_where_its_corners_meet_its_body() {
        let (scale, start) = (2.7, 120.3);
        let fill = Theme::builtin().surface;
        for style in [HoverStyle::Drop, HoverStyle::Underlined] {
            let look = styled(style);
            let scene = badge_at(&quiet(), start, &bar_edge(0.0), 1.0, &look, scale, None);
            let p = picture(&scene, scale).over(Rgba::from_hex(0xffffff, 1.0));
            let side = (start * scale) as usize;
            for y in (EDGE * scale) as usize..((EDGE + 4.0) * scale) as usize {
                let px = pixel(&p, side, y);
                assert!(shows(px, fill), "{style:?} at ({side}, {y}): {px:?}");
            }
        }
    }
}
