//! What a widget shows while the pointer rests on it, or as the shell
//! brings it out to say a change, on a small badge hanging from the bar
//! under the widget, joined to it by concave corners so that it reads as
//! part of the bar, in the style `hover.style` picks.
//!
//! It takes one of three forms, which `hover.form` picks for every widget
//! and a widget's own `look.hover` for that widget: a [`Line`], every
//! figure by its name; a [`Card`], a heading that names the thing and rows
//! of a label and a value; or the card with pictures, where they say more
//! than a number.
//!
//! A widget only says what its hover holds in each form. This module alone
//! lays it out, draws it and caps it, leaving out what is past the caps, so
//! that every widget's hover is the same design, and none can grow past
//! them however much its widget knows.

use std::ops::Range;

use engine::Side;
use jiff::civil::Date;
use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Window};

use super::clock::{WEEKDAYS, weeks_of};
use super::sheet::draw_meter;
use super::{Align, Pen, graph, span_width};
use crate::config::{HoverLook, HoverStyle};
use crate::fonts::{Family, Fonts};
use crate::hang::Edges;
use crate::icons::symbols::Symbol;
use crate::liquid::Edge;
use crate::liquid::badge::{self, Badge, into_edge, underline};
use crate::motion::smoothstep;
use crate::panel::Orientation;
use crate::theme::Theme;
use crate::units::Span;

/// A hover, in the form it takes.
#[derive(Clone, Debug)]
pub enum Hover {
    Line(Line),
    Card(Card),
    /// A card in the pictures form, which holds more than a card.
    Pictures(Card),
}

/// What the line form shows: a few figures on one line, most important
/// first, each an optional mark, a faint label and a value, either of
/// which may be empty. Beside a bar down a side, where one line would
/// stick out far past a bar that is narrow that way, each figure takes a
/// row of its own.
#[derive(Clone, Debug, Default)]
pub struct Line {
    figures: Vec<Figure>,
    /// What the first figure was before it changed, which the line says it
    /// came from.
    before: Option<Figure>,
}

/// What the card and the pictures forms show: a heading that names the
/// thing, with an aside at its end, and its parts under it, most important
/// first.
#[derive(Clone, Debug)]
pub struct Card {
    title: String,
    aside: String,
    /// What the aside was before it changed.
    before: Option<String>,
    parts: Vec<Part>,
}

/// A part of a card, under its heading.
#[derive(Clone, Debug)]
enum Part {
    Row(Figure),
    /// A row with a meter under it, filled to its share, from 0 to 1.
    Meter(Figure, f32),
    Minute(Trend, Tone),
    Traffic(Traffic),
    Month(Month),
    Strip(Strip),
}

/// What a part is, for the caps, the traffic's minute counted with the
/// minutes.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Row,
    Meter,
    Minute,
    Month,
    Strip,
}

/// The traffic's last minute both ways, as [`Card::traffic`] takes it.
#[derive(Clone, Debug)]
struct Traffic {
    pairs: Vec<Option<(f32, f32)>>,
    taken: u64,
    tones: [Tone; 2],
    peaks: [String; 2],
}

/// A month, as [`Card::month`] takes it.
#[derive(Clone, Debug)]
struct Month {
    first: Date,
    today: Option<i8>,
    marked: Vec<i8>,
    tone: Tone,
}

/// Columns in a row, as [`Card::strip`] takes them.
#[derive(Clone, Debug)]
struct Strip {
    count: usize,
    shown: Range<usize>,
    tone: Tone,
}

#[derive(Clone, Debug, PartialEq)]
struct Figure {
    mark: Option<Mark>,
    tone: Tone,
    label: String,
    value: String,
    /// The value where it is a duration, which is then drawn from its
    /// pieces, its units faint, and `value` holds as text.
    span: Option<Span>,
}

/// A figure's readings over the last minute, oldest first and `None`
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

/// The most figures a line shows.
const MOST_ON_A_LINE: usize = 3;
/// The most rows a card shows, and nothing else.
const MOST_ROWS: usize = 4;
/// The most rows and meters together a pictures card shows, beside one
/// picture of each other kind.
const MOST_PICTURED: usize = 8;

/// What a form shows at most: rows, and meters where it shows them,
/// together; and how many of each other kind of picture.
struct Caps {
    rows: usize,
    meters: bool,
    each: usize,
}

impl Caps {
    const CARD: Caps = Caps {
        rows: MOST_ROWS,
        meters: false,
        each: 0,
    };
    const PICTURES: Caps = Caps {
        rows: MOST_PICTURED,
        meters: true,
        each: 1,
    };
}

impl Hover {
    /// The colour the underlined badge's line takes: its first figure's,
    /// or its card's first row's or picture's.
    fn tone(&self) -> Tone {
        let first = match self {
            Hover::Line(l) => l.figures.first().map(|f| f.tone),
            Hover::Card(c) | Hover::Pictures(c) => c.parts.iter().map(Part::tone).next(),
        };
        first.unwrap_or(Tone::Accent)
    }
}

impl Line {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// With a figure after those before it, which shows only while the
    /// line has room for it. A figure without a mark starts at its label.
    pub(crate) fn figure(
        mut self,
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.figures.push(Figure::new(mark, tone, label, value));
        self
    }

    /// With a figure as [`Line::figure`] has it, whose value is a
    /// duration.
    pub(crate) fn lasting(
        mut self,
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        span: Span,
    ) -> Self {
        self.figures.push(Figure::lasting(mark, tone, label, span));
        self
    }

    /// Changed to its first figure from `value`, by its `mark`, which shows
    /// before the first figure, faint, with an arrow to it. The line then
    /// says only the change, as it has no room left for a figure after it.
    pub(crate) fn from(mut self, mark: Mark, value: impl Into<String>) -> Self {
        self.before = Some(Figure::new(mark, Tone::Faint, "", value));
        self
    }

    fn shown(&self) -> &[Figure] {
        let most = if self.before.is_some() {
            1
        } else {
            MOST_ON_A_LINE
        };
        &self.figures[..self.figures.len().min(most)]
    }
}

impl Card {
    pub(crate) fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            aside: String::new(),
            before: None,
            parts: Vec::new(),
        }
    }

    /// With `aside` at its heading's end, faint.
    pub(crate) fn aside(mut self, aside: impl Into<String>) -> Self {
        self.aside = aside.into();
        self
    }

    /// Changed to its aside from `value`, which its heading writes before
    /// the aside, faint, with an arrow to it.
    pub(crate) fn from(mut self, value: impl Into<String>) -> Self {
        self.before = Some(value.into());
        self
    }

    /// With a row of `label` and `value` after its parts before, which
    /// shows only while the caps leave room for it. A row without a value
    /// is its label alone, as the launcher's are; one without a label its
    /// value after the mark. Without a mark, its mark's room stays, so that
    /// its label starts where the others' do.
    pub(crate) fn row(
        mut self,
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.parts
            .push(Part::Row(Figure::new(mark, tone, label, value)));
        self
    }

    /// With a row as [`Card::row`] has it, whose value is a duration.
    pub(crate) fn lasting(
        mut self,
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        span: Span,
    ) -> Self {
        self.parts
            .push(Part::Row(Figure::lasting(mark, tone, label, span)));
        self
    }

    /// With a row as [`Card::row`] has it, and under it from its label's
    /// start to the card's end a meter filled to `share`, from 0 to 1, in
    /// its tone.
    pub(crate) fn meter(
        mut self,
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
        share: f32,
    ) -> Self {
        let f = Figure::new(mark, tone, label, value);
        self.parts.push(Part::Meter(f, share.clamp(0.0, 1.0)));
        self
    }

    /// With the last minute of a figure in `tone`, `values`, oldest first
    /// and `None` before the first reading, the newest the `taken`th
    /// counted, each written by `format`, as its value is, as columns across
    /// the card with their low, mean and high under them. Fewer than two
    /// readings make no columns, and leave the room to the other parts.
    pub(crate) fn minute(
        mut self,
        values: Vec<Option<f32>>,
        taken: u64,
        format: fn(f32) -> String,
        tone: Tone,
    ) -> Self {
        let trend = Trend {
            values,
            taken,
            format,
        };
        if trend.enough() {
            self.parts.push(Part::Minute(trend, tone));
        }
        self
    }

    /// With the traffic's last minute, `pairs` of a second's download and
    /// upload, oldest first and `None` before the first reading, the newest
    /// the `taken`th counted, both ways on one scale, as its panel draws
    /// them: the upload rising from a middle line in `tones[1]`, the
    /// download hanging from it in `tones[0]`, and under them, one at each
    /// end, `peaks`, what each way's peak says. Fewer than two readings make
    /// no columns, and leave the room to the other parts.
    pub(crate) fn traffic(
        mut self,
        pairs: Vec<Option<(f32, f32)>>,
        taken: u64,
        tones: [Tone; 2],
        peaks: [String; 2],
    ) -> Self {
        if pairs.iter().flatten().count() >= 2 {
            self.parts.push(Part::Traffic(Traffic {
                pairs,
                taken,
                tones,
                peaks,
            }));
        }
        self
    }

    /// With the month that starts on `first`, Monday first, with a column
    /// of its weeks' numbers before it: the day `today`, where it is in
    /// that month, in a circle in `tone`, and the days `marked` in `tone`
    /// with a dot under them, as the clock's panel marks its holidays.
    pub(crate) fn month(
        mut self,
        first: Date,
        today: Option<i8>,
        marked: Vec<i8>,
        tone: Tone,
    ) -> Self {
        self.parts.push(Part::Month(Month {
            first,
            today,
            marked,
            tone,
        }));
        self
    }

    /// With `count` equal columns in a row, as many as fit and at most
    /// [`MOST_IN_A_STRIP`], those `shown` lit in `tone`: where they don't all
    /// fit, those round the ones shown.
    pub(crate) fn strip(mut self, count: usize, shown: Range<usize>, tone: Tone) -> Self {
        self.parts.push(Part::Strip(Strip { count, shown, tone }));
        self
    }

    /// The parts it shows in a form with `caps`, in the order given.
    fn shown(&self, caps: &Caps) -> Vec<&Part> {
        let (mut rows, mut pictures) = (0, Vec::new());
        let mut row = || {
            rows += 1;
            rows <= caps.rows
        };
        (self.parts.iter())
            .filter(|p| match p.kind() {
                Kind::Row => row(),
                Kind::Meter => caps.meters && row(),
                k => {
                    let before = pictures.iter().filter(|&&s| s == k).count();
                    pictures.push(k);
                    before < caps.each
                }
            })
            .collect()
    }

    /// What its heading sets before its aside, faint, where it changed:
    /// what it was, and an arrow.
    fn change(&self) -> Option<String> {
        let b = self.before.as_ref()?;
        Some(format!("{b} {ARROW} "))
    }
}

impl Part {
    fn kind(&self) -> Kind {
        match self {
            Part::Row(_) => Kind::Row,
            Part::Meter(..) => Kind::Meter,
            Part::Minute(..) | Part::Traffic(_) => Kind::Minute,
            Part::Month(_) => Kind::Month,
            Part::Strip(_) => Kind::Strip,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Part::Row(f) | Part::Meter(f, _) => f.tone,
            Part::Minute(_, tone) => *tone,
            Part::Traffic(t) => t.tones[0],
            Part::Month(m) => m.tone,
            Part::Strip(s) => s.tone,
        }
    }
}

impl Figure {
    fn new(
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            mark: mark.into(),
            tone,
            label: label.into(),
            value: value.into(),
            span: None,
        }
    }

    fn lasting(
        mark: impl Into<Option<Mark>>,
        tone: Tone,
        label: impl Into<String>,
        span: Span,
    ) -> Self {
        Self {
            span: Some(span),
            ..Self::new(mark, tone, label, span.to_string())
        }
    }
}

impl Trend {
    /// Whether it has the two readings that columns take.
    fn enough(&self) -> bool {
        self.values.iter().flatten().count() >= 2
    }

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

/// The figures of a widget that draws none of the three forms its own way,
/// as [`Widget::facts`](super::Widget::facts) gives them: the figure it
/// leads with, a title, and a few facts, from which `Facts::line` and
/// `Facts::card` make its forms, the card standing for its pictures too.
#[derive(Clone, Debug)]
pub struct Facts {
    title: Option<String>,
    lead: Figure,
    facts: Vec<Figure>,
}

impl Facts {
    /// Leading with `value`, which the card's heading names by `label`
    /// unless [`Facts::titled`] gives it a title. A value without a label
    /// stands alone after its mark.
    pub(crate) fn lead(
        mark: Mark,
        tone: Tone,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            title: None,
            lead: Figure::new(mark, tone, label, value),
            facts: Vec::new(),
        }
    }

    pub(crate) fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// With a fact after those before it, most important first.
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

    /// With a fact as [`Facts::fact`] has it, whose value is a duration.
    pub(crate) fn lasting(
        mut self,
        mark: Mark,
        tone: Tone,
        label: impl Into<String>,
        span: Span,
    ) -> Self {
        self.facts.push(Figure::lasting(mark, tone, label, span));
        self
    }

    /// The lead and the first fact on a line, the lead named by its label,
    /// or by the title where it has none.
    pub(crate) fn line(&self) -> Line {
        let lead = &self.lead;
        let label = match (&self.title, lead.label.is_empty()) {
            (Some(title), true) => title.clone(),
            _ => lead.label.clone(),
        };
        let lead = Figure {
            label,
            ..lead.clone()
        };
        Line {
            figures: (std::iter::once(lead).chain(self.facts.first().cloned())).collect(),
            before: None,
        }
    }

    /// Under the title, or the lead's label, the lead and the facts as its
    /// rows.
    pub(crate) fn card(&self) -> Card {
        let lead = &self.lead;
        let mut card = Card::new(self.title.as_deref().unwrap_or(&lead.label));
        let rows = std::iter::once(lead).chain(&self.facts);
        card.parts.extend(rows.cloned().map(Part::Row));
        card
    }
}

/// What the widgets' tests read of the facts and the forms they gave,
/// since nothing else outside this module reads them.
#[cfg(test)]
impl Facts {
    /// Every figure, as its label and its value, the lead's first.
    pub(crate) fn figures(&self) -> Vec<(&str, &str)> {
        (std::iter::once(&self.lead).chain(&self.facts))
            .map(|f| (f.label.as_str(), f.value.as_str()))
            .collect()
    }

    /// Every figure's mark, the lead's first.
    pub(crate) fn marks(&self) -> Vec<Option<Mark>> {
        (std::iter::once(&self.lead).chain(&self.facts))
            .map(|f| f.mark)
            .collect()
    }

    /// Every figure's duration, where its value is one, the lead's first.
    pub(crate) fn spans(&self) -> Vec<Option<Span>> {
        (std::iter::once(&self.lead).chain(&self.facts))
            .map(|f| f.span)
            .collect()
    }
}

#[cfg(test)]
impl Line {
    /// Every figure it was given, shown or not, as its label and its value.
    pub(crate) fn figures(&self) -> Vec<(&str, &str)> {
        (self.figures.iter())
            .map(|f| (f.label.as_str(), f.value.as_str()))
            .collect()
    }

    /// Every figure's duration, where its value is one.
    pub(crate) fn spans(&self) -> Vec<Option<Span>> {
        self.figures.iter().map(|f| f.span).collect()
    }

    /// What its first figure was, where it changed.
    pub(crate) fn before(&self) -> Option<&str> {
        self.before.as_ref().map(|b| b.value.as_str())
    }
}

#[cfg(test)]
impl Card {
    /// Its title and its aside.
    pub(crate) fn heading(&self) -> (&str, &str) {
        (&self.title, &self.aside)
    }

    /// What its aside was, where it changed.
    pub(crate) fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// Every row and meter it was given, shown or not, as its label and
    /// its value.
    pub(crate) fn rows(&self) -> Vec<(&str, &str)> {
        (self.parts.iter())
            .filter_map(|p| match p {
                Part::Row(f) | Part::Meter(f, _) => Some((f.label.as_str(), f.value.as_str())),
                _ => None,
            })
            .collect()
    }

    /// Every row's and meter's duration, where its value is one.
    pub(crate) fn spans(&self) -> Vec<Option<Span>> {
        (self.parts.iter())
            .filter_map(|p| match p {
                Part::Row(f) | Part::Meter(f, _) => Some(f.span),
                _ => None,
            })
            .collect()
    }

    /// Each meter's share, in order.
    pub(crate) fn shares(&self) -> Vec<f32> {
        (self.parts.iter())
            .filter_map(|p| match p {
                Part::Meter(_, share) => Some(*share),
                _ => None,
            })
            .collect()
    }

    /// What each of its parts is, in order.
    pub(crate) fn kinds(&self) -> Vec<&'static str> {
        (self.parts.iter())
            .map(|p| match p {
                Part::Row(_) => "row",
                Part::Meter(..) => "meter",
                Part::Minute(..) => "minute",
                Part::Traffic(_) => "traffic",
                Part::Month(_) => "month",
                Part::Strip(_) => "strip",
            })
            .collect()
    }

    /// Its minute's readings and the count of the newest, if it has one.
    pub(crate) fn minute_shown(&self) -> Option<(&[Option<f32>], u64)> {
        self.parts.iter().find_map(|p| match p {
            Part::Minute(t, _) => Some((&t.values[..], t.taken)),
            _ => None,
        })
    }

    /// Its month's first day, today in it and the days marked, if it has
    /// one.
    pub(crate) fn month_shown(&self) -> Option<(Date, Option<i8>, &[i8])> {
        self.parts.iter().find_map(|p| match p {
            Part::Month(m) => Some((m.first, m.today, &m.marked[..])),
            _ => None,
        })
    }

    /// Its strip's columns and those lit, if it has one.
    pub(crate) fn strip_shown(&self) -> Option<(usize, Range<usize>)> {
        self.parts.iter().find_map(|p| match p {
            Part::Strip(s) => Some((s.count, s.shown.clone())),
            _ => None,
        })
    }
}

/// In shares of the hover's text size: the room round it; a line's height
/// and the room between two; a mark's side and the room after it, which
/// is the room between any two things on a line; the least room between
/// a label and its value set to the right; the small text's size, of the
/// low, mean and high; and the heading's.
const PAD: (f32, f32) = (0.95, 0.65);
const LINE: (f32, f32) = (1.1, 0.5);
const MARK: (f32, f32) = (1.1, 0.7);
const APART: f32 = 1.4;
const SMALL: f32 = 0.82;
const TITLE: f32 = 1.08;
/// A meter, in shares of the text size: its thickness, and the room above
/// it, under its row.
const METER: (f32, f32) = (0.32, 0.3);
/// The columns of the last minute, in shares of the text size: their least
/// width, as they grow to the card's, and their height; and the room under
/// them before their low, mean and high.
const MINUTE: (f32, f32) = (13.0, 1.8);
const UNDER_MINUTE: f32 = 0.3;
/// The traffic's minute's height, in shares of the text size, as tall as
/// two minutes, since it holds two ways.
const TRAFFIC: f32 = 2.6;
/// A day of the month, in shares of the text size: its column's least
/// width, its row's height, the circle round today, and how far under the
/// day's middle a marked day's dot lies, and how large it is. Its text is
/// small.
const DAY: (f32, f32) = (1.75, 1.4);
const TODAY: f32 = 0.62;
const MARKED: (f32, f32) = (0.55, 0.11);
/// A strip, in shares of the text size: its height, a column's least width,
/// the room between two, and how round they are; and the most columns it
/// shows.
const STRIP: (f32, f32, f32, f32) = (3.2, 0.6, 0.25, 0.3);
const MOST_IN_A_STRIP: usize = 12;
/// The strip's columns' shares of their colours: of the tone, lit, and of
/// the text's, the others.
const LIT: (f32, f32) = (0.55, 0.1);
/// The columns' base line's share of the text's colour.
const BASE: f32 = 0.08;
/// The faint text's share of the text's colour.
const FAINT: f32 = 0.55;
/// Between what a figure was and what it is now.
const ARROW: &str = "→";
/// Between two figures on a line.
const DOT: &str = "·";

/// In logical pixels, the width of the line along an underlined badge's
/// far side, at its middle.
const UNDERLINE: f32 = 2.0;
/// What a drop says shows from the first share of its way out to the
/// second: earlier, it would show past the badge while the badge is still
/// a sliver.
pub(crate) const DROP_TEXT: (f32, f32) = (0.55, 0.95);

/// The hover's size in logical pixels, with its text `em` to the em, on a
/// bar that runs by `orientation`.
pub(crate) fn size(h: &Hover, fonts: &mut Fonts, em: f32, orientation: Orientation) -> (f32, f32) {
    let (width, height) = match h {
        Hover::Line(l) => match orientation {
            Orientation::Horizontal => (line_width(l, fonts, em), LINE.0 * em),
            Orientation::Vertical => stack_size(l, fonts, em),
        },
        Hover::Card(c) => card_size(c, &Caps::CARD, fonts, em),
        Hover::Pictures(c) => card_size(c, &Caps::PICTURES, fonts, em),
    };
    (
        (width + 2.0 * PAD.0 * em).ceil(),
        (height + 2.0 * PAD.1 * em).ceil(),
    )
}

/// How long `l` is on its line, `em` to the em.
fn line_width(l: &Line, fonts: &mut Fonts, em: f32) -> f32 {
    let before = before_width(l, fonts, em);
    let between = 2.0 * MARK.1 * em + fonts.measure_mixed(DOT, em);
    let figures: f32 = (l.shown().iter()).map(|f| figure_width(f, fonts, em)).sum();
    let gaps = l.shown().len().saturating_sub(1) as f32 * between;
    before + figures + gaps
}

/// How far a row of `l` without a mark is set in, `em` to the em: by a
/// mark's room where another row has one, so that the labels start one
/// under another, as a card's rows do.
fn stack_indent(l: &Line, f: &Figure, em: f32) -> f32 {
    if f.mark.is_none() && l.shown().iter().any(|f| f.mark.is_some()) {
        (MARK.0 + MARK.1) * em
    } else {
        0.0
    }
}

/// How large `l` is with each figure on a row of its own, `em` to the em:
/// as wide as its widest row, the first of which says what it was before.
fn stack_size(l: &Line, fonts: &mut Fonts, em: f32) -> (f32, f32) {
    let before = before_width(l, fonts, em);
    let width = (l.shown().iter().enumerate())
        .map(|(k, f)| {
            let lead = if k == 0 { before } else { 0.0 };
            lead + stack_indent(l, f, em) + figure_width(f, fonts, em)
        })
        .fold(before, f32::max);
    // A line without a figure is as tall as one row, as it is on one line.
    let rows = l.shown().len().max(1) as f32;
    (width, (rows * LINE.0 + (rows - 1.0) * LINE.1) * em)
}

/// How long what `l` was before is, with its arrow and the room after it,
/// `em` to the em.
fn before_width(l: &Line, fonts: &mut Fonts, em: f32) -> f32 {
    let mut measure = |text: &str| fonts.measure_mixed(text, em);
    (l.before.as_ref()).map_or(0.0, |b| {
        (MARK.0 + MARK.1) * em + measure(&b.value) + measure(ARROW) + 2.0 * MARK.1 * em
    })
}

/// How long `f` is as a line's figure, `em` to the em.
fn figure_width(f: &Figure, fonts: &mut Fonts, em: f32) -> f32 {
    let mut measure = |text: &str| fonts.measure_mixed(text, em);
    let marked = if f.mark.is_some() {
        (MARK.0 + MARK.1) * em
    } else {
        0.0
    };
    let space = if f.label.is_empty() || f.value.is_empty() {
        0.0
    } else {
        measure(" ")
    };
    marked + measure(&f.label) + space + value_width(f, fonts, em)
}

/// How long the value of `f` is at `size` to the em, as [`write_value`]
/// sets it.
fn value_width(f: &Figure, fonts: &mut Fonts, size: f32) -> f32 {
    match &f.span {
        Some(span) => span_width(fonts, Family::Sans, span, size),
        None => fonts.measure_mixed(&f.value, size),
    }
}

/// How large `c` is, without the room round it, in a form with `caps`.
fn card_size(c: &Card, caps: &Caps, fonts: &mut Fonts, em: f32) -> (f32, f32) {
    let mark = (MARK.0 + MARK.1) * em;
    let aside = c.change().unwrap_or_default() + &c.aside;
    let title = fonts.measure_mixed(&c.title, TITLE * em);
    let mut width = title + fonts.measure_mixed(&aside, em);
    if !c.title.is_empty() && !aside.is_empty() {
        width += APART * em;
    }
    let mut height = LINE.0 * TITLE * em;
    for part in c.shown(caps) {
        height += LINE.1 * em;
        let (w, h) = match part {
            Part::Row(f) => (mark + pair(fonts, f, em), LINE.0 * em),
            Part::Meter(f, _) => (mark + pair(fonts, f, em), (LINE.0 + METER.1 + METER.0) * em),
            Part::Minute(trend, _) => {
                let spread: f32 = (trend.spread().iter())
                    .map(|t| fonts.measure_mixed(t, SMALL * em))
                    .sum();
                let w = (MINUTE.0 * em).max(spread + 2.0 * APART * em);
                (w, (MINUTE.1 + UNDER_MINUTE + SMALL) * em)
            }
            Part::Traffic(t) => {
                let peaks: f32 = (t.peaks.iter())
                    .map(|p| fonts.measure_mixed(p, SMALL * em))
                    .sum();
                let w = (MINUTE.0 * em).max(peaks + APART * em);
                (w, (TRAFFIC + UNDER_MINUTE + SMALL) * em)
            }
            Part::Month(m) => {
                let rows = 1.0 + f32::from(weeks_of(m.first));
                (8.0 * DAY.0 * em, rows * DAY.1 * em)
            }
            Part::Strip(s) => {
                let n = s.count.min(MOST_IN_A_STRIP) as f32;
                (n * (STRIP.1 + STRIP.2) * em, STRIP.0 * em)
            }
        };
        width = width.max(w);
        height += h;
    }
    (width, height)
}

/// How long the label and the value of `f` are at `size` to the em, on a
/// line that sets the value to the right, with room between the two where
/// both are.
fn pair(fonts: &mut Fonts, f: &Figure, size: f32) -> f32 {
    let apart = if f.label.is_empty() || f.value.is_empty() {
        0.0
    } else {
        APART * size
    };
    fonts.measure_mixed(&f.label, size) + apart + value_width(f, fonts, size)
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
        glow: bar.glow,
        gradient: bar.gradient,
        pulse: bar.pulse,
        reach: bar.reach,
    }
}

/// How far past its sides along the edge a badge holding `depth` across,
/// hanging from an edge on `side` of it, under a bar with the edges `bar`,
/// takes room, as [`badge::beside`] has it. The shell hangs it no nearer
/// the bar's ends.
pub(crate) fn beside(look: &HoverLook, bar: Edges, depth: f32, side: Side) -> f32 {
    badge::beside(&edges(look, bar).fit(depth, side).outside())
}

/// How wide the line round a badge is, outside what it holds, under a bar
/// with the edges `bar`. In a corner, the shell hangs the badge this far
/// from the edge across, which its line then lies on.
pub(crate) fn line(look: &HoverLook, bar: Edges) -> f32 {
    edges(look, bar).border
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
/// bar's straight edge leaves beside its line. The bar runs by
/// `orientation`.
///
/// `flush` is the end of `edge`, 0 for its start, at which it lies in a
/// corner, with the edge across there, which its side lies on: it is
/// joined to that edge as to the bar's, as a panel's card in a corner is,
/// with no corner of its own on that side but the concave one its far side
/// curves out into that edge with.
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
    orientation: Orientation,
    flush: Option<(usize, Edge)>,
) {
    let t = pen.theme.clone();
    let [a, b] = rest.map(|p| edge.local((p.x, p.y)));
    let holds = (a.0.min(b.0), a.0.max(b.0));
    let (near, depth) = (a.1.min(b.1), (a.1 - b.1).abs());
    // The whole shape, its line round what it holds, as a panel's card's.
    let e = (edges(look, bar).fit(depth, edge.side).outside()).lit(pen.pulse);
    let (radius, line) = (e.radii[0], e.border);
    let outline = e.line(&t, pen.place);
    // Faded in as it comes out, as its shadow is.
    let glow = (e.glow(&t, pen.place)).map(|g| g.faded(grow));
    let (start, end) = (holds.0 - line, holds.1 + line);
    // Toward the edge across, the box runs on into it, with no concave
    // corner there to need room.
    let room = [start - edge.straight.0, edge.straight.1 - end];
    let room = (0..2)
        .filter(|&at| flush.is_none_or(|(end, _)| end != at))
        .fold(f32::INFINITY, |least, at| least.min(room[at]));
    let curves = e.inverse_radius.min(room).max(0.0);
    let into = into_edge(radius, line);
    let (cover, fill) = (-edge.overlap, t.surface);
    let out = grow.clamp(0.0, 1.0);
    // Faded in as it comes out, so that a drop's first sliver casts no
    // line of shadow at full strength.
    let shadow = pen.shadow.faded(look.shadow * out);
    // On its edge alone, or in a corner on both.
    let joined = |b: &Badge| flush.map(|(end, c)| badge::joined(b, edge, end, &c, line));
    let cast = |scene: &mut Scene, b: &Badge| {
        match joined(b) {
            Some(j) => badge::joined_shadow(scene, &j, &shadow),
            None => b.shadow(scene, edge, &shadow),
        }
        match (glow, joined(b)) {
            (Some(glow), Some(j)) => badge::joined_glow(scene, &j, &glow),
            (Some(glow), None) => b.glow(scene, edge, &glow),
            (None, _) => {}
        }
    };
    let lined = |scene: &mut Scene, b: &Badge, reach: f32| match joined(b) {
        Some(j) => badge::joined_line(scene, &j, reach, outline),
        None => outline.push(scene, b.liquid(edge, 0.0, -reach, outline.color)),
    };
    let filled = |scene: &mut Scene, b: &Badge| match joined(b) {
        Some(j) => badge::joined_fill(scene, &j, line, fill),
        None => scene.push(b.liquid(edge, line, cover, fill)),
    };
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
            cast(scene, &badge);
            if line > 0.0 {
                lined(scene, &badge, line);
            }
            filled(scene, &badge);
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
            cast(scene, &badge);
            if look.style == HoverStyle::Underlined {
                // Inside the line, where there is one: the stripe along the
                // far side, then the fill short of it.
                if line > 0.0 {
                    lined(scene, &badge, line);
                }
                let ink = opaque(figure_color(h.tone(), &t, look), fill);
                let inside = Badge {
                    along: (start + line, end - line),
                    across: (near - into, far),
                    radius: (radius - line).max(0.0),
                    ..badge
                };
                let against = flush.map(|(end, c)| (end, c.edge));
                underline(scene, edge, &inside, ink, against);
                let short = Badge {
                    across: (near - into, far + line - UNDERLINE),
                    ..badge
                };
                filled(scene, &short);
            } else {
                // Its own line may be thicker than the bar's, but reaches
                // into the bar no deeper than the fill does, or it would
                // cover the bar's widgets where the bar has a thinner line
                // or none, as the shipped bar has.
                let reach = edge.overlap.min(line);
                lined(scene, &badge, reach);
                filled(scene, &badge);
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
    draw(h, scene, pen, card, em, fade, look, orientation);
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

/// The colours a hover is drawn in, faded in by `fade`.
struct Inks<'a> {
    theme: &'a Theme,
    look: &'a HoverLook,
    fade: f32,
}

impl Inks<'_> {
    /// The text's colour, at `share` of its strength.
    fn text(&self, share: f32) -> Rgba {
        self.theme.on_surface.alpha(share * self.fade)
    }

    /// A mark's or a picture's colour, in `tone`.
    fn paint(&self, tone: Tone) -> Rgba {
        figure_color(tone, self.theme, self.look).faded(self.fade)
    }
}

/// The hover on its card `[p0, p1]`, faded in by `fade`, on a bar that
/// runs by `orientation`.
pub(crate) fn draw(
    h: &Hover,
    scene: &mut Scene,
    pen: &mut Pen,
    [p0, p1]: [Point; 2],
    em: f32,
    fade: f32,
    look: &HoverLook,
    orientation: Orientation,
) {
    let theme = pen.theme.clone();
    let inks = Inks {
        theme: &theme,
        look,
        fade,
    };
    let ends = [p0.x + PAD.0 * em, p1.x - PAD.0 * em];
    let top = p0.y + PAD.1 * em;
    match h {
        Hover::Line(l) => match orientation {
            Orientation::Horizontal => {
                draw_line(l, scene, pen, ends[0], top + LINE.0 * em / 2.0, em, &inks);
            }
            Orientation::Vertical => draw_stack(l, scene, pen, ends[0], top, em, &inks),
        },
        Hover::Card(c) => draw_card(c, &Caps::CARD, scene, pen, ends, top, em, &inks),
        Hover::Pictures(c) => draw_card(c, &Caps::PICTURES, scene, pen, ends, top, em, &inks),
    }
}

/// `l` from `x`, its middle at `y`.
fn draw_line(l: &Line, scene: &mut Scene, pen: &mut Pen, x: f32, y: f32, em: f32, inks: &Inks) {
    let mut x = draw_before(l, scene, pen, x, y, em, inks);
    let faint = inks.text(FAINT);
    for (k, f) in l.shown().iter().enumerate() {
        if k > 0 {
            x += MARK.1 * em;
            pen.write_mixed(scene, DOT, Point::new(x, y), Align::Start, em, faint);
            x += pen.fonts.measure_mixed(DOT, em) + MARK.1 * em;
        }
        x = draw_figure(f, scene, pen, x, y, em, inks);
    }
}

/// `l` from `x` and from `top` down, each figure on a row of its own, as
/// far apart as a card's rows. The rows are the line's figures as
/// [`draw_line`] draws them, with no dot between, as each row's start
/// already parts them.
fn draw_stack(l: &Line, scene: &mut Scene, pen: &mut Pen, x: f32, top: f32, em: f32, inks: &Inks) {
    let mut y = top + LINE.0 * em / 2.0;
    let first = draw_before(l, scene, pen, x, y, em, inks);
    for (k, f) in l.shown().iter().enumerate() {
        let from = if k == 0 { first } else { x } + stack_indent(l, f, em);
        draw_figure(f, scene, pen, from, y, em, inks);
        y += (LINE.0 + LINE.1) * em;
    }
}

/// What `l` was before, if it says so, from `x`, its middle at `y`: its
/// mark and its value faint, and an arrow. Returns where the figure it
/// changed to starts.
fn draw_before(
    l: &Line,
    scene: &mut Scene,
    pen: &mut Pen,
    x: f32,
    y: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let Some(b) = &l.before else {
        return x;
    };
    let mut x = x;
    let faint = inks.text(FAINT);
    if let Some(mark) = b.mark {
        draw_mark(scene, pen, mark, Point::new(x, y), em, inks.paint(b.tone));
        x += (MARK.0 + MARK.1) * em;
    }
    pen.write_mixed(scene, &b.value, Point::new(x, y), Align::Start, em, faint);
    x += pen.fonts.measure_mixed(&b.value, em) + MARK.1 * em;
    pen.write_mixed(scene, ARROW, Point::new(x, y), Align::Start, em, faint);
    x + pen.fonts.measure_mixed(ARROW, em) + MARK.1 * em
}

/// `f` as a line's figure from `x`, its middle at `y`: its mark, its
/// label faint and its value. Returns where it ends.
fn draw_figure(
    f: &Figure,
    scene: &mut Scene,
    pen: &mut Pen,
    x: f32,
    y: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let mut x = x;
    if let Some(mark) = f.mark {
        draw_mark(scene, pen, mark, Point::new(x, y), em, inks.paint(f.tone));
        x += (MARK.0 + MARK.1) * em;
    }
    if !f.label.is_empty() {
        let faint = inks.text(FAINT);
        pen.write_mixed(scene, &f.label, Point::new(x, y), Align::Start, em, faint);
        x += pen.fonts.measure_mixed(&f.label, em);
        if !f.value.is_empty() {
            x += pen.fonts.measure_mixed(" ", em);
        }
    }
    let value = inks.text(0.92);
    write_value(f, scene, pen, Point::new(x, y), Align::Start, em, value);
    x + value_width(f, pen.fonts, em)
}

/// The value of `f` in `ink`, set from `at` as [`Pen::write`] sets text: a
/// duration from its pieces, its units faint.
fn write_value(
    f: &Figure,
    scene: &mut Scene,
    pen: &mut Pen,
    at: Point,
    align: Align,
    size: f32,
    ink: Rgba,
) {
    match &f.span {
        Some(span) => pen.write_span(Family::Sans, scene, span, at, align, size, ink),
        None => pen.write_mixed(scene, &f.value, at, align, size, ink),
    }
}

/// `c` across `[x0, x1]` from `top` down, in a form with `caps`.
fn draw_card(
    c: &Card,
    caps: &Caps,
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    top: f32,
    em: f32,
    inks: &Inks,
) {
    let faint = inks.text(FAINT);
    let tall = LINE.0 * TITLE * em;
    let y = top + tall / 2.0;
    let at = Point::new(x0, y);
    pen.write_mixed(
        scene,
        &c.title,
        at,
        Align::Start,
        TITLE * em,
        inks.text(0.95),
    );
    pen.write_mixed(scene, &c.aside, Point::new(x1, y), Align::End, em, faint);
    if let Some(change) = c.change() {
        let at = Point::new(x1 - pen.fonts.measure_mixed(&c.aside, em), y);
        pen.write_mixed(scene, &change, at, Align::End, em, faint);
    }
    let mut top = top + tall;
    for part in c.shown(caps) {
        top += LINE.1 * em;
        top = match part {
            Part::Row(f) => draw_row(f, scene, pen, [x0, x1], top, em, inks),
            Part::Meter(f, share) => {
                let under = draw_row(f, scene, pen, [x0, x1], top, em, inks) + METER.1 * em;
                let from = x0 + (MARK.0 + MARK.1) * em;
                let room = [
                    Point::new(from, under),
                    Point::new(x1, under + METER.0 * em),
                ];
                let (track, fill) = (inks.text(BASE), inks.paint(f.tone));
                draw_meter(scene, room, Some(*share), track, fill);
                under + METER.0 * em
            }
            Part::Minute(trend, tone) => {
                draw_minute(trend, *tone, scene, pen, [x0, x1], top, em, inks)
            }
            Part::Traffic(t) => draw_traffic(t, scene, pen, [x0, x1], top, em, inks),
            Part::Month(m) => draw_month(m, scene, pen, [x0, x1], top, em, inks),
            Part::Strip(s) => draw_strip(s, scene, [x0, x1], top, em, inks),
        };
    }
}

/// `f` as a row across `[x0, x1]` from `top`: its mark, its label faint
/// and its value set to the end. Returns where the row ends.
fn draw_row(
    f: &Figure,
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    top: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let y = top + LINE.0 * em / 2.0;
    if let Some(mark) = f.mark {
        draw_mark(scene, pen, mark, Point::new(x0, y), em, inks.paint(f.tone));
    }
    let after = x0 + (MARK.0 + MARK.1) * em;
    let inks = (inks.text(FAINT), inks.text(0.92));
    write_pair(scene, pen, [after, x1], y, f, inks, em);
    top + LINE.0 * em
}

/// The columns of `trend` in `tone` across `[x0, x1]` from `top`, with its
/// low, mean and high under them. Returns where they end.
fn draw_minute(
    trend: &Trend,
    tone: Tone,
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    top: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let bottom = top + MINUTE.1 * em;
    let rect = [Point::new(x0, top), Point::new(x1, bottom)];
    let minute = (&trend.values[..], trend.taken);
    graph::columns(scene, minute, rect, inks.paint(tone), inks.text(BASE), em);
    let small = SMALL * em;
    let y = bottom + UNDER_MINUTE * em + small / 2.0;
    let [low, mean, high] = trend.spread();
    let middle = (x0 + x1) / 2.0;
    for (text, x, align) in [
        (low, x0, Align::Start),
        (mean, middle, Align::Middle),
        (high, x1, Align::End),
    ] {
        pen.write_mixed(
            scene,
            &text,
            Point::new(x, y),
            align,
            small,
            inks.text(FAINT),
        );
    }
    bottom + (UNDER_MINUTE + SMALL) * em
}

/// The columns of `t` across `[x0, x1]` from `top`, with each way's peak
/// under them. Returns where they end.
fn draw_traffic(
    t: &Traffic,
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    top: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let bottom = top + TRAFFIC * em;
    let rect = [Point::new(x0, top), Point::new(x1, bottom)];
    // The upload rises and the download hangs, as on the panel.
    let pairs: Vec<_> = (t.pairs.iter())
        .map(|p| p.map(|(down, up)| (up, down)))
        .collect();
    let [down, up] = t.tones.map(|tone| inks.paint(tone));
    let base = inks.text(BASE);
    graph::mirrored_columns(scene, (&pairs, t.taken), rect, [up, down], base, em);
    let small = SMALL * em;
    let y = bottom + UNDER_MINUTE * em + small / 2.0;
    let faint = inks.text(FAINT);
    let [first, second] = &t.peaks;
    pen.write_mixed(scene, first, Point::new(x0, y), Align::Start, small, faint);
    pen.write_mixed(scene, second, Point::new(x1, y), Align::End, small, faint);
    bottom + (UNDER_MINUTE + SMALL) * em
}

/// The month `m` across `[x0, x1]` from `top`: the weekdays, then a row a
/// week, each after the week's number. Returns where it ends.
fn draw_month(
    m: &Month,
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    top: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let (small, row) = (SMALL * em, DAY.1 * em);
    let column = (x1 - x0) / 8.0;
    let x = |k: i8| x0 + (f32::from(k) + 0.5) * column;
    let y = |r: i8| top + (f32::from(r) + 0.5) * row;
    let (faint, ink) = (inks.text(FAINT), inks.text(0.85));
    for (k, day) in (1..).zip(WEEKDAYS) {
        pen.write_mixed(
            scene,
            day,
            Point::new(x(k), y(0)),
            Align::Middle,
            small,
            faint,
        );
    }
    let lead = m.first.weekday().to_monday_zero_offset();
    let weeks = weeks_of(m.first);
    for week in 0..weeks {
        // The week's number, as the ISO week of its first day in the month.
        let day = (week * 7 - lead + 1).max(1);
        let number = (m.first.with().day(day).build()).map_or(0, |d| d.iso_week_date().week());
        let at = Point::new(x(0), y(week + 1));
        pen.write_mixed(scene, &number.to_string(), at, Align::Middle, small, faint);
    }
    let paint = inks.paint(m.tone);
    for day in 1..=m.first.days_in_month() {
        let cell = lead + day - 1;
        let at = Point::new(x(cell % 7 + 1), y(cell / 7 + 1));
        let marked = m.marked.contains(&day);
        let color = if m.today == Some(day) {
            let r = TODAY * em;
            scene.push(Circle {
                center: at,
                r,
                color: paint,
            });
            inks.theme.surface.alpha(inks.fade)
        } else if marked {
            paint
        } else {
            ink
        };
        pen.write_mixed(scene, &day.to_string(), at, Align::Middle, small, color);
        if marked {
            let (under, r) = (MARKED.0 * em, MARKED.1 * em);
            let center = Point::new(at.x, at.y + under);
            scene.push(Circle { center, r, color });
        }
    }
    top + (1.0 + f32::from(weeks)) * row
}

/// The strip `s` across `[x0, x1]` from `top`. Returns where it ends.
fn draw_strip(
    s: &Strip,
    scene: &mut Scene,
    [x0, x1]: [f32; 2],
    top: f32,
    em: f32,
    inks: &Inks,
) -> f32 {
    let (gap, least) = (STRIP.2 * em, STRIP.1 * em);
    let fit = ((x1 - x0 + gap) / (least + gap)) as usize;
    let n = s.count.min(MOST_IN_A_STRIP).min(fit.max(1));
    // Where they don't all fit, those round the ones shown.
    let spare = n.saturating_sub(s.shown.len()) / 2;
    let from = (s.shown.start.saturating_sub(spare)).min(s.count.saturating_sub(n));
    let w = (x1 - x0 - gap * (n as f32 - 1.0)) / n as f32;
    let bottom = top + STRIP.0 * em;
    let round = (STRIP.3 * em).min(w / 2.0);
    for k in 0..n {
        let x = x0 + k as f32 * (w + gap);
        let color = if s.shown.contains(&(from + k)) {
            inks.paint(s.tone).faded(LIT.0)
        } else {
            inks.text(LIT.1)
        };
        scene.push(RoundedRect {
            p0: Point::new(x, top),
            p1: Point::new(x + w, bottom),
            radii: [round; 4],
            color,
        });
    }
    bottom
}

/// The label of `f` from the start of `[x0, x1]` and its value set to its
/// end, each in its colour, `size` to the em, their middles at `y`; a
/// value without a label from the start.
fn write_pair(
    scene: &mut Scene,
    pen: &mut Pen,
    [x0, x1]: [f32; 2],
    y: f32,
    f: &Figure,
    (label_ink, value_ink): (Rgba, Rgba),
    size: f32,
) {
    if f.label.is_empty() {
        let at = Point::new(x0, y);
        write_value(f, scene, pen, at, Align::Start, size, value_ink);
        return;
    }
    pen.write_mixed(
        scene,
        &f.label,
        Point::new(x0, y),
        Align::Start,
        size,
        label_ink,
    );
    let at = Point::new(x1, y);
    write_value(f, scene, pen, at, Align::End, size, value_ink);
}

/// `mark` at the start of a line, from `at.x` along it, its middle at
/// `at.y` across.
fn draw_mark(scene: &mut Scene, pen: &mut Pen, mark: Mark, at: Point, em: f32, color: Rgba) {
    let side = MARK.0 * em;
    let middle = Point::new(at.x + side / 2.0, at.y);
    match mark {
        Mark::Symbol(symbol) => pen.icon(scene, symbol, middle, side, color),
        Mark::Sign(s) => pen.write_mixed(scene, s, middle, Align::Middle, em * 1.05, color),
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

    /// The system's line, with the load after it as a third figure,
    /// without a mark.
    fn system_line() -> Line {
        Line::new()
            .figure(Mark::Symbol(Symbol::Cpu), Tone::Accent, "CPU", "53%")
            .figure(
                Mark::Symbol(Symbol::Memory),
                Tone::Second,
                "Memory",
                "39 / 46 GiB",
            )
            .figure(None, Tone::Faint, "Load", "1.20")
    }

    /// The date alone, without a label, as the clock's line leads with it.
    fn date() -> Line {
        let date = "Saturday, 7 November 2026";
        Line::new().figure(Mark::Symbol(Symbol::Calendar), Tone::Accent, "", date)
    }

    /// Headed "System", its aside the threads, with `n` rows.
    fn rows(n: usize) -> Card {
        (0..n).fold(Card::new("System").aside("32 threads"), |card, k| {
            card.row(
                Mark::Dot,
                Tone::Second,
                format!("Row {k}"),
                format!("{k} GiB"),
            )
        })
    }

    /// The CPU's last minute, five readings.
    fn minute() -> Vec<Option<f32>> {
        [0.1, 0.3, 0.2, 0.6, 0.42].map(Some).to_vec()
    }

    fn look(colors: bool) -> HoverLook {
        HoverLook {
            colors,
            ..Config::default().hover
        }
    }

    fn sized(h: &Hover) -> (f32, f32) {
        sized_by(h, Orientation::Horizontal)
    }

    /// [`sized`], beside a bar down a side.
    fn sized_beside(h: &Hover) -> (f32, f32) {
        sized_by(h, Orientation::Vertical)
    }

    fn sized_by(h: &Hover, orientation: Orientation) -> (f32, f32) {
        with_pen(|pen| size(h, pen.fonts, EM, orientation))
    }

    /// `h` on a card of its own size, from the corner.
    fn drawn_on(h: &Hover, look: &HoverLook) -> Scene {
        drawn_by(h, look, Orientation::Horizontal)
    }

    /// [`drawn_on`], beside a bar down a side.
    fn drawn_beside(h: &Hover, look: &HoverLook) -> Scene {
        drawn_by(h, look, Orientation::Vertical)
    }

    fn drawn_by(h: &Hover, look: &HoverLook, orientation: Orientation) -> Scene {
        let (w, tall) = sized_by(h, orientation);
        let card = [Point::new(0.0, 0.0), Point::new(w, tall)];
        let mut scene = Scene::new();
        with_pen(|pen| draw(h, &mut scene, pen, card, EM, 1.0, look, orientation));
        scene
    }

    /// The colours of the lines of text, in the order they were written.
    fn texts(scene: &Scene) -> Vec<Rgba> {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.color())
            .collect()
    }

    /// The lines of text, in the order they were written.
    fn text_boxes(scene: &Scene) -> Vec<[Point; 2]> {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.bounds())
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

    /// The columns of a minute in the scheme's accent.
    fn columns(scene: &Scene) -> Vec<[Point; 2]> {
        columns_in(scene, Theme::builtin().primary)
    }

    /// The faint text's colour, and the values'.
    fn inks() -> (Rgba, Rgba) {
        let t = Theme::builtin();
        (t.on_surface.alpha(FAINT), t.on_surface.alpha(0.92))
    }

    /// Where a card's parts run across, in from its sides by the room round
    /// them, on a card `width` wide.
    fn ends(width: f32) -> (f32, f32) {
        (PAD.0 * EM, width - PAD.0 * EM)
    }

    /// Whether a text's box ends at `x` where its advance ends at `end`:
    /// short of it by its last glyph's side bearing, or past it by as much
    /// as its [`OVERHANG`](crate::testing::OVERHANG).
    fn ends_at(x: f32, end: f32) -> bool {
        (end - 1.0..=end + crate::testing::OVERHANG).contains(&x)
    }

    /// Each label faint and each value in the text's colour, with a faint
    /// dot between two figures, left to right on one line, every mark in
    /// its tone, and a figure without a mark starting at its label.
    #[test]
    fn a_line_names_each_figure_with_a_dot_between() {
        let t = Theme::builtin();
        let (faint, value) = inks();
        let h = Hover::Line(system_line());
        let (scene, icons) = drawn(|| drawn_on(&h, &look(true)));
        let want = [faint, value, faint, faint, value, faint, faint, value];
        assert_eq!(texts(&scene), want);
        let marks: Vec<_> = icons.iter().map(|i| (i.symbol, i.color)).collect();
        assert_eq!(
            marks,
            [(Symbol::Cpu, t.primary), (Symbol::Memory, t.secondary)]
        );
        let boxes = text_boxes(&scene);
        for pair in boxes.windows(2) {
            assert!(pair[0][1].x <= pair[1][0].x + 1.0, "{pair:?}");
        }
        assert!(icons[0].center.x < boxes[0][0].x);
        assert!(boxes[2][1].x < icons[1].center.x && icons[1].center.x < boxes[3][0].x);
        let (width, height) = sized(&h);
        assert_eq!(height, ((LINE.0 + 2.0 * PAD.1) * EM).ceil());
        let last = boxes.last().unwrap();
        assert!(last[1].x <= width - PAD.0 * EM + 1.0, "{last:?} on {width}");
        assert!(last[1].x >= width - PAD.0 * EM - 2.0, "{last:?} on {width}");
    }

    /// However many figures a widget gives: those past the third take no
    /// room and show nowhere.
    #[test]
    fn a_line_holds_three_figures_at_most() {
        let figure =
            |line: Line, k: usize| line.figure(Mark::Dot, Tone::Second, "More", format!("{k}"));
        let five = Hover::Line(figure(figure(system_line(), 4), 5));
        let three = Hover::Line(system_line());
        assert_eq!(sized(&five), sized(&three));
        let written = |h: &Hover| texts(&drawn_on(h, &look(true))).len();
        assert_eq!(written(&five), written(&three));
        let two = Line::new()
            .figure(Mark::Symbol(Symbol::Cpu), Tone::Accent, "CPU", "53%")
            .figure(Mark::Dot, Tone::Second, "Memory", "39 / 46 GiB");
        assert!(sized(&Hover::Line(two)).0 < sized(&three).0);
    }

    /// The layout's as it changed to master from scrolling, as its
    /// announcement has it, with a figure after it that the change leaves
    /// no room for.
    fn changed() -> Line {
        let master = Mark::Symbol(Symbol::LayoutMaster);
        Line::new()
            .figure(master, Tone::Accent, "", "master")
            .figure(None, Tone::Second, "Windows", "4")
            .from(Mark::Symbol(Symbol::LayoutScrolling), "scrolling")
    }

    /// Along one line: what it was by its mark, faint, the arrow, then the
    /// first figure by its own, all on the card, and the figure after it
    /// left out.
    #[test]
    fn a_line_from_another_draws_it_faint_before_an_arrow_and_nothing_after() {
        let t = Theme::builtin();
        let (faint, value) = inks();
        let h = Hover::Line(changed());
        let (scene, icons) = drawn(|| drawn_on(&h, &look(true)));
        assert_eq!(texts(&scene), [faint, faint, value]);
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
        let (width, _) = sized(&h);
        assert!(now[1].x <= width - PAD.0 * EM + 1.0, "{now:?} on {width}");
        let alone = Line::new()
            .figure(
                Mark::Symbol(Symbol::LayoutMaster),
                Tone::Accent,
                "",
                "master",
            )
            .from(Mark::Symbol(Symbol::LayoutScrolling), "scrolling");
        assert_eq!(sized(&Hover::Line(alone)).0, width);
    }

    // ── A line beside a bar down a side ──────────────────────────────────────

    /// Which row of a stacked line something with its middle at `y` is on,
    /// on a card from the corner, counted from 0.
    fn row_at(y: f32) -> usize {
        let first = (PAD.1 + LINE.0 / 2.0) * EM;
        ((y - first) / ((LINE.0 + LINE.1) * EM)).round() as usize
    }

    /// The row each line of text is on, in the order they were written.
    fn text_rows(scene: &Scene) -> Vec<usize> {
        (text_boxes(scene).iter())
            .map(|[a, b]| row_at((a.y + b.y) / 2.0))
            .collect()
    }

    /// A label and a value to each row, a line and a card's row spacing
    /// apart, with no dot between two, on a card as tall as its rows and as
    /// wide as the widest.
    #[test]
    fn beside_a_side_bar_a_line_puts_each_figure_on_a_row_of_its_own() {
        let (faint, value) = inks();
        let h = Hover::Line(system_line());
        let (scene, icons) = drawn(|| drawn_beside(&h, &look(true)));
        assert_eq!(texts(&scene), [faint, value, faint, value, faint, value]);
        assert_eq!(text_rows(&scene), [0, 0, 1, 1, 2, 2]);
        let marks: Vec<_> = icons.iter().map(|i| row_at(i.center.y)).collect();
        assert_eq!(marks, [0, 1]);
        let (width, height) = sized_beside(&h);
        let rows = 3.0 * LINE.0 + 2.0 * LINE.1;
        assert_eq!(height, ((rows + 2.0 * PAD.1) * EM).ceil());
        let end = (text_boxes(&scene).iter()).fold(0.0, |end: f32, b| end.max(b[1].x));
        assert!(end <= width - PAD.0 * EM + 1.0, "{end} on {width}");
        assert!(end >= width - PAD.0 * EM - 2.0, "{end} on {width}");
    }

    /// The marks one under another, the labels after them too, and a row
    /// without a mark set in by a mark's room, its label under theirs. With
    /// no mark on any row, the rows start at the card's padding.
    #[test]
    fn beside_a_side_bar_every_row_starts_at_the_same_place() {
        let h = Hover::Line(system_line());
        let (scene, icons) = drawn(|| drawn_beside(&h, &look(true)));
        assert_eq!(icons[0].center.x, icons[1].center.x);
        let boxes = text_boxes(&scene);
        let (cpu, memory, load) = (boxes[0][0].x, boxes[2][0].x, boxes[4][0].x);
        assert!((cpu - memory).abs() < 2.0, "{cpu} {memory}");
        assert!((load - cpu).abs() < 2.0, "{load} {cpu}");
        assert!(icons[0].center.x < cpu);
        let plain = Line::new().figure(None, Tone::Second, "Week", "52").figure(
            None,
            Tone::Second,
            "Load",
            "0.4",
        );
        let scene = drawn_beside(&Hover::Line(plain), &look(true));
        for b in [0, 2].map(|k| text_boxes(&scene)[k]) {
            assert!((b[0].x - PAD.0 * EM).abs() < 2.0, "{b:?}");
        }
    }

    /// As on one line: each mark in its figure's tone, each label faint and
    /// each value in the text's colour.
    #[test]
    fn beside_a_side_bar_a_figure_keeps_its_mark_and_its_colours() {
        let t = Theme::builtin();
        let h = Hover::Line(system_line());
        let (stacked, icons) = drawn(|| drawn_beside(&h, &look(true)));
        let marks: Vec<_> = icons.iter().map(|i| (i.symbol, i.color)).collect();
        assert_eq!(
            marks,
            [(Symbol::Cpu, t.primary), (Symbol::Memory, t.secondary)]
        );
        let (line, on_line) = drawn(|| drawn_on(&h, &look(true)));
        let on_line: Vec<_> = on_line.iter().map(|i| (i.symbol, i.color)).collect();
        assert_eq!(marks, on_line);
        // The line's, without its two dots.
        let mut written = texts(&line);
        written.remove(5);
        written.remove(2);
        assert_eq!(texts(&stacked), written);
    }

    #[test]
    fn beside_a_side_bar_without_colours_the_marks_take_the_text_s() {
        let t = Theme::builtin();
        let h = Hover::Line(system_line());
        let ((), icons) = drawn(|| drop(drawn_beside(&h, &look(false))));
        let colors: Vec<_> = icons.iter().map(|i| i.color).collect();
        assert_eq!(colors, [t.on_surface.alpha(0.6); 2]);
    }

    /// Three figures take under half the room across that their line does,
    /// and a line of one figure is the same either way.
    #[test]
    fn beside_a_side_bar_a_line_is_narrower_and_taller_than_along_the_top() {
        let h = Hover::Line(system_line());
        let (line, stacked) = (sized(&h), sized_beside(&h));
        assert!(stacked.0 < line.0 / 2.0, "{stacked:?} {line:?}");
        assert!(stacked.1 > 2.0 * line.1, "{stacked:?} {line:?}");
        let one = Hover::Line(date());
        assert_eq!(sized_beside(&one), sized(&one));
    }

    /// On its first row, as on one line, and no row after it.
    #[test]
    fn beside_a_side_bar_a_line_from_another_writes_it_faint_before_an_arrow_on_the_first_row() {
        let (faint, value) = inks();
        let h = Hover::Line(changed());
        let (scene, icons) = drawn(|| drawn_beside(&h, &look(true)));
        assert_eq!(texts(&scene), [faint, faint, value]);
        assert_eq!(text_rows(&scene), [0, 0, 0]);
        let marks: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(marks, [Symbol::LayoutScrolling, Symbol::LayoutMaster]);
        let [was, arrow, now] = text_boxes(&scene)[..] else {
            panic!("three lines of text");
        };
        let (from, to) = (icons[0].center.x, icons[1].center.x);
        assert!(from < was[0].x && was[1].x < arrow[0].x);
        assert!(arrow[1].x < to && to < now[0].x);
        assert_eq!(sized_beside(&h), sized(&h));
    }

    #[test]
    fn beside_a_side_bar_a_line_holds_three_rows_at_most() {
        let figure =
            |line: Line, k: usize| line.figure(Mark::Dot, Tone::Second, "More", format!("{k}"));
        let five = Hover::Line(figure(figure(system_line(), 4), 5));
        let three = Hover::Line(system_line());
        assert_eq!(sized_beside(&five), sized_beside(&three));
        let written = |h: &Hover| texts(&drawn_beside(h, &look(true))).len();
        assert_eq!(written(&five), written(&three));
    }

    #[test]
    fn along_the_top_a_line_is_one_line() {
        let h = Hover::Line(system_line());
        assert_eq!(text_rows(&drawn_on(&h, &look(true))), [0; 8]);
        assert_eq!(sized(&h).1, ((LINE.0 + 2.0 * PAD.1) * EM).ceil());
    }

    /// The card and the pictures are blocks already.
    #[test]
    fn a_card_is_the_same_beside_a_side_bar() {
        let pictures = rows(3).minute(minute(), 5, percent, Tone::Accent);
        for h in [Hover::Card(rows(3)), Hover::Pictures(pictures)] {
            assert_eq!(sized_beside(&h), sized(&h));
            let (beside, along) = (drawn_beside(&h, &look(true)), drawn_on(&h, &look(true)));
            assert_eq!(text_boxes(&beside), text_boxes(&along));
            assert_eq!(beside.shapes.len(), along.shapes.len());
        }
    }

    /// The heading from the card's start, larger than the rows, and the
    /// aside, faint, ending where the rows' values end.
    #[test]
    fn a_card_sets_its_aside_to_the_heading_s_end() {
        let t = Theme::builtin();
        let (faint, value) = inks();
        let h = Hover::Card(rows(1));
        let scene = drawn_on(&h, &look(true));
        assert_eq!(
            texts(&scene),
            [t.on_surface.alpha(0.95), faint, faint, value]
        );
        let [title, aside, label, figure] = text_boxes(&scene)[..] else {
            panic!("four lines of text");
        };
        let (start, end) = ends(sized(&h).0);
        assert!((title[0].x - start).abs() <= 1.0, "{title:?}");
        assert!(ends_at(aside[1].x, end), "{aside:?} to {end}");
        assert!(ends_at(figure[1].x, end), "{figure:?} to {end}");
        assert!(title[1].x < aside[0].x);
        assert!(title[1].y - title[0].y > aside[1].y - aside[0].y);
        assert!(label[0].y > title[1].y, "the rows under the heading");
    }

    /// However many rows a widget gives, and a card leaves out the meters
    /// and pictures, which the pictures form shows.
    #[test]
    fn a_card_holds_four_rows_at_most() {
        let height = |c: Card| sized(&Hover::Card(c)).1;
        assert!(height(rows(3)) < height(rows(4)));
        assert_eq!(height(rows(4)), height(rows(6)));
        let written = texts(&drawn_on(&Hover::Card(rows(6)), &look(true))).len();
        assert_eq!(written, 2 + 4 * 2, "the heading, its aside and four rows");
        let pictured = || {
            rows(2)
                .meter(Mark::Dot, Tone::Accent, "CPU", "53%", 0.53)
                .minute(minute(), 5, percent, Tone::Accent)
                .strip(4, 1..3, Tone::Accent)
        };
        assert_eq!(height(pictured()), height(rows(2)));
        assert!(sized(&Hover::Pictures(pictured())).1 > height(rows(2)));
    }

    /// Up to eight rows and meters together, and one picture of each kind,
    /// the traffic's minute counted with the minutes, as many as a widget
    /// gives.
    #[test]
    fn a_pictures_card_holds_eight_rows_and_meters_and_one_picture_of_each_kind() {
        let height = |c: Card| sized(&Hover::Pictures(c)).1;
        let meters = |n: usize| {
            (0..n).fold(rows(4), |card, k| {
                card.meter(Mark::Dot, Tone::Accent, format!("Meter {k}"), "1%", 0.01)
            })
        };
        assert!(height(meters(3)) < height(meters(4)));
        assert_eq!(height(meters(4)), height(meters(6)));
        let traffic = |c: Card| {
            let pairs = [(1.0, 2.0), (3.0, 1.0), (2.0, 2.0)].map(Some).to_vec();
            let peaks = ["peak down 3 B/s".into(), "peak up 2 B/s".into()];
            c.traffic(pairs, 3, [Tone::Accent, Tone::Second], peaks)
        };
        let first = Date::constant(2026, 12, 1);
        let month = |c: Card| c.month(first, Some(10), Vec::new(), Tone::Accent);
        let strip = |c: Card| c.strip(4, 1..3, Tone::Accent);
        let once = rows(1).minute(minute(), 5, percent, Tone::Accent);
        let once = strip(month(once));
        let twice = traffic(strip(month(once.clone())));
        assert_eq!(height(twice), height(once.clone()));
        assert!(height(rows(1)) < height(once));
    }

    /// What it was, faint, and an arrow, ending where the aside starts.
    #[test]
    fn a_card_from_another_writes_it_before_its_aside() {
        let t = Theme::builtin();
        let (faint, value) = inks();
        let card = || {
            Card::new("Workspace 1").aside("master").row(
                Mark::Dot,
                Tone::Second,
                "Windows",
                "4 tiled",
            )
        };
        let h = Hover::Card(card().from("scrolling"));
        let scene = drawn_on(&h, &look(true));
        let heading = t.on_surface.alpha(0.95);
        assert_eq!(texts(&scene), [heading, faint, faint, faint, value]);
        let [title, aside, was, ..] = text_boxes(&scene)[..] else {
            panic!("the heading, its aside and what it was");
        };
        // Each text's coverage is in whole pixels, so the two may share the
        // one they meet in.
        assert!(
            title[1].x < was[0].x && was[1].x <= aside[0].x + 1.0,
            "{was:?} {aside:?}"
        );
        assert!((was[0].y + was[1].y - aside[0].y - aside[1].y).abs() < 4.0);
        assert!(sized(&h).0 > sized(&Hover::Card(card())).0);
        assert_eq!(card().change(), None);
        assert_eq!(
            card().from("scrolling").change().as_deref(),
            Some("scrolling → ")
        );
    }

    /// Its columns across the card's width, on a base line from end to
    /// end, and under them, faint, the low from the start, the mean in the
    /// middle and the high to the end.
    #[test]
    fn a_card_s_minute_spans_the_card_with_its_low_mean_and_high_under_it() {
        let (faint, _) = inks();
        let h = Hover::Pictures(Card::new("System").minute(minute(), 5, percent, Tone::Accent));
        let scene = drawn_on(&h, &look(true));
        let (width, height) = sized(&h);
        let (start, end) = ends(width);
        let columns = columns(&scene);
        assert_eq!(columns.len(), 5, "one a reading");
        let foot = columns.iter().map(|[_, b]| b.y).fold(0.0, f32::max);
        for [a, b] in &columns {
            assert!(a.x >= start - 1e-3 && b.x <= end + 1e-3, "{a:?} {b:?}");
        }
        let base = Theme::builtin().on_surface.alpha(BASE);
        let [[a, b]] = columns_in(&scene, base)[..] else {
            panic!("no base line");
        };
        assert!(
            (a.x - start).abs() < 1e-3 && (b.x - end).abs() < 1e-3,
            "{a:?} {b:?}"
        );
        assert!((b.y - foot).abs() < 1e-3, "{b:?} at {foot}");
        let spread = &text_boxes(&scene)[2..];
        assert_eq!(&texts(&scene)[2..], [faint; 3]);
        let [low, mean, high] = spread[..] else {
            panic!("the low, the mean and the high");
        };
        for t in [low, mean, high] {
            assert!(t[0].y > foot, "{t:?} under {foot}");
        }
        assert!((low[0].x - start).abs() <= 1.0, "{low:?} from {start}");
        assert!(ends_at(high[1].x, end), "{high:?} to {end}");
        let middle = (mean[0].x + mean[1].x) / 2.0;
        assert!((middle - width / 2.0).abs() <= 1.0, "{mean:?} in {width}");
        let with = MINUTE.1 + UNDER_MINUTE + SMALL + LINE.1;
        let without = sized(&Hover::Pictures(Card::new("System"))).1;
        assert!((height - without - with * EM).abs() <= 1.0);
    }

    /// On a line, the lead by its label, or by the title where it has none,
    /// and the first fact; on a card, the title, or the lead's label, over
    /// the lead and the facts.
    #[test]
    fn the_facts_stand_in_as_a_line_of_two_figures_and_a_card_of_their_rows() {
        let facts = Facts::lead(Mark::Dot, Tone::Accent, "Output", "62%")
            .fact(Mark::Dot, Tone::Second, "Input", "80%")
            .fact(Mark::Dot, Tone::Second, "Muted", "no");
        assert_eq!(
            facts.line().figures(),
            [("Output", "62%"), ("Input", "80%")]
        );
        let card = facts.card();
        assert_eq!(card.heading(), ("Output", ""));
        let rows = [("Output", "62%"), ("Input", "80%"), ("Muted", "no")];
        assert_eq!(card.rows(), rows);
        let titled = Facts::lead(Mark::Dot, Tone::Accent, "", "Arch Linux").titled("OS");
        assert_eq!(titled.line().figures(), [("OS", "Arch Linux")]);
        assert_eq!(titled.card().heading(), ("OS", ""));
        let named = Facts::lead(Mark::Dot, Tone::Accent, "Uptime", "4h").titled("OS");
        assert_eq!(named.line().figures(), [("Uptime", "4h")]);
    }

    /// The label faint, then each number in the values' colour and its
    /// unit after it, fainter: beside a side bar on the row of its figure,
    /// set to the card's end as any value, along the top in the line, and
    /// on a card's row. The card is as wide as the duration is drawn, not
    /// as its text would be.
    #[test]
    fn a_hover_s_duration_keeps_its_units_faint_on_a_row_of_its_own() {
        let (faint, value) = inks();
        let unit = value.faded(super::super::UNIT_INK);
        assert_ne!(unit, faint);
        let up = Span::of(4 * 3600 + 58 * 60);
        let line = Line::new()
            .figure(Mark::Dot, Tone::Accent, "", "Arch Linux")
            .lasting(None, Tone::Second, "Up", up);
        assert_eq!(line.figures()[1], ("Up", "4h 58min"));
        let h = Hover::Line(line);

        let scene = drawn_beside(&h, &look(true));
        assert_eq!(texts(&scene), [value, faint, value, unit, value, unit]);
        assert_eq!(text_rows(&scene), [0, 1, 1, 1, 1, 1]);
        let boxes = text_boxes(&scene);
        for pair in boxes[2..].windows(2) {
            assert!(pair[0][1].x <= pair[1][0].x + 1.0, "{pair:?}");
        }
        let [number, letter] = [boxes[2], boxes[3]];
        assert!(letter[1].y - letter[0].y < number[1].y - number[0].y);
        let end = sized_beside(&h).0 - PAD.0 * EM;
        let last = boxes.last().unwrap();
        assert!(ends_at(last[1].x, end), "{last:?} to {end}");

        let scene = drawn_on(&h, &look(true));
        let want = [value, faint, faint, value, unit, value, unit];
        assert_eq!(texts(&scene), want);
        let end = sized(&h).0 - PAD.0 * EM;
        let last = *text_boxes(&scene).last().unwrap();
        assert!(ends_at(last[1].x, end), "{last:?} to {end}");

        let card = Card::new("Arch Linux").lasting(Mark::Dot, Tone::Accent, "Up", up);
        let h = Hover::Card(card);
        let scene = drawn_on(&h, &look(true));
        // After the heading and its aside.
        assert_eq!(texts(&scene)[2..], [faint, value, unit, value, unit]);
        let (_, end) = ends(sized(&h).0);
        let last = *text_boxes(&scene).last().unwrap();
        assert!(ends_at(last[1].x, end), "{last:?} to {end}");
    }

    /// Wherever a hover writes what a widget gives it: a name by itself is
    /// a run of its own, which shows in the other font.
    #[test]
    fn a_hover_writes_a_sign_the_font_lacks_in_one_that_has_it() {
        let Some(other) = with_pen(|pen| testing::elsewhere(pen.fonts, '五')) else {
            return;
        };
        let written = |scene: &Scene, text: &str, size: f32| {
            let face = crate::fonts::Face::Named(&other);
            testing::written_in(scene, face, text, size).unwrap().len()
        };
        let accent = Tone::Accent;
        let line = Hover::Line(Line::new().figure(Mark::Dot, accent, "Workspace", "五"));
        let whole = Hover::Line(Line::new().figure(Mark::Dot, accent, "", "Workspace 五"));
        let named = Line::new().figure(Mark::Dot, accent, "五", "五");
        let from = Hover::Line(named.from(Mark::Dot, "五"));
        for (h, times) in [(line, 1), (whole, 1), (from, 3)] {
            for scene in [drawn_on(&h, &look(true)), drawn_beside(&h, &look(true))] {
                assert_eq!(written(&scene, "五", EM), times, "{h:?}");
            }
        }
        let card =
            Card::new("Workspace 五")
                .aside("五")
                .from("五")
                .row(Mark::Dot, accent, "五", "五");
        for h in [Hover::Card(card.clone()), Hover::Pictures(card)] {
            let scene = drawn_on(&h, &look(true));
            assert_eq!(written(&scene, "五", TITLE * EM), 1, "{h:?}");
            assert_eq!(written(&scene, "五", EM), 3, "{h:?}");
            // What the aside was, with the space before its arrow.
            assert_eq!(written(&scene, "五 ", EM), 1, "{h:?}");
        }
    }

    /// Five signs, whose boxes in the settings' font would leave it far
    /// from as wide.
    #[test]
    fn a_hover_is_as_wide_as_what_it_writes_in_two_fonts() {
        if with_pen(|pen| testing::elsewhere(pen.fonts, '五')).is_none() {
            return;
        }
        let name = "Workspace 五五五五五";
        let line = Hover::Line(Line::new().figure(Mark::Dot, Tone::Accent, "", name));
        let card = Hover::Card(Card::new(name));
        let row = Hover::Card(Card::new("").row(Mark::Dot, Tone::Accent, name, name));
        for (h, scene, width) in [
            (&line, drawn_on(&line, &look(true)), sized(&line).0),
            (
                &line,
                drawn_beside(&line, &look(true)),
                sized_beside(&line).0,
            ),
            (&card, drawn_on(&card, &look(true)), sized(&card).0),
            (&row, drawn_on(&row, &look(true)), sized(&row).0),
        ] {
            let (_, end) = ends(width);
            let last = (text_boxes(&scene).iter())
                .map(|b| b[1].x)
                .fold(0.0, f32::max);
            assert!(ends_at(last, end), "{h:?}: {last} to {end}");
        }
    }

    /// As the battery's time left, which is a fact after its level.
    #[test]
    fn the_facts_duration_stays_one_on_the_line_and_the_card() {
        let left = Span::minutes(3 * 3600 + 42 * 60);
        let facts = Facts::lead(Mark::Dot, Tone::Accent, "Battery", "79%").lasting(
            Mark::Dot,
            Tone::Second,
            "Left",
            left,
        );
        assert_eq!(facts.figures()[1], ("Left", "3h 42min"));
        assert_eq!(facts.spans(), [None, Some(left)]);
        assert_eq!(facts.line().spans(), [None, Some(left)]);
        assert_eq!(facts.card().spans(), [None, Some(left)]);
        assert_eq!(facts.card().rows()[1], ("Left", "3h 42min"));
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

    /// In the text's colour, as faint as the marks, rather than the
    /// minute's tone; and a minute of one reading, too few for columns,
    /// leaves its room to the other parts.
    #[test]
    fn without_colours_the_columns_take_the_text_s() {
        let t = Theme::builtin();
        let faint = t.on_surface.alpha(0.6);
        let card =
            |values| Hover::Pictures(Card::new("System").minute(values, 5, percent, Tone::Accent));
        let drawn = |colors: bool| drawn_on(&card(minute()), &look(colors));
        let (with, without) = (drawn(true), drawn(false));
        assert_eq!(columns(&with).len(), 5);
        assert!(columns_in(&with, faint).is_empty());
        assert_eq!(columns_in(&without, faint).len(), 5);
        assert!(columns(&without).is_empty());
        let lone = card(vec![None, Some(0.4)]);
        assert_eq!(sized(&lone), sized(&Hover::Pictures(Card::new("System"))));
    }

    /// Under its row, from the label's start to the card's end, on a track
    /// in the text's colour, filled from its start to its share in its
    /// tone.
    #[test]
    fn a_meter_fills_its_share_under_its_row_in_its_tone() {
        let t = Theme::builtin();
        let card =
            Card::new("System").meter(Mark::Symbol(Symbol::Cpu), Tone::Second, "CPU", "50%", 0.5);
        let h = Hover::Pictures(card);
        let scene = drawn_on(&h, &look(true));
        let (width, height) = sized(&h);
        let (start, end) = ends(width);
        let from = start + (MARK.0 + MARK.1) * EM;
        let [[a, b]] = columns_in(&scene, t.on_surface.alpha(BASE))[..] else {
            panic!("one track");
        };
        assert!(
            (a.x - from).abs() < 1e-3 && (b.x - end).abs() < 1e-3,
            "{a:?} {b:?}"
        );
        assert!((b.y - a.y - METER.0 * EM).abs() < 1e-3);
        // Beside the mark, which is drawn in the tone too.
        let fill = |scene: &Scene| -> Vec<[Point; 2]> {
            (columns_in(scene, t.secondary).into_iter())
                .filter(|[c, d]| (c.y, d.y) == (a.y, b.y))
                .collect()
        };
        let [[c, d]] = fill(&scene)[..] else {
            panic!("one fill");
        };
        assert!((c.x - from).abs() < 1e-3 && (d.x - (from + end) / 2.0).abs() < 1e-3);
        let label = text_boxes(&scene)[2];
        assert!(a.y > label[1].y, "{a:?} under {label:?}");
        let row = sized(&Hover::Pictures(Card::new("System").row(
            Mark::Dot,
            Tone::Second,
            "CPU",
            "50%",
        )))
        .1;
        assert!((height - row - (METER.0 + METER.1) * EM).abs() <= 1.0);
        let full =
            Hover::Pictures(Card::new("System").meter(Mark::Dot, Tone::Second, "CPU", "50%", 1.5));
        let [[c, d]] = fill(&drawn_on(&full, &look(true)))[..] else {
            panic!("one fill");
        };
        assert!(
            (c.x - from).abs() < 1e-3 && (d.x - end).abs() < 1e-3,
            "past full is full"
        );
    }

    /// Filled in the text's colour, as faint as the marks, rather than its
    /// tone.
    #[test]
    fn without_colours_a_meter_takes_the_text_s() {
        let t = Theme::builtin();
        let card = Card::new("System").meter(Mark::Dot, Tone::Alert, "CPU", "50%", 0.5);
        let scene = drawn_on(&Hover::Pictures(card), &look(false));
        let faint = t.on_surface.alpha(0.6);
        assert!(columns_in(&scene, t.alert).is_empty());
        let fills: Vec<_> = (scene.shapes.iter())
            .filter(|s| s.color() == faint)
            .collect();
        assert_eq!(fills.len(), 2, "its dot and its fill");
    }

    /// The upload in its tone rising from the middle line, the download in
    /// its own hanging from it, the highest of either reaching the edge,
    /// and each way's peak under them, one at each end.
    #[test]
    fn the_traffic_s_minute_rises_and_hangs_from_its_middle_line() {
        let (down, up) = (Rgba::from_hex(0x3080ff, 1.0), Rgba::from_hex(0x30c060, 1.0));
        let pairs = [(4.0, 1.0), (8.0, 2.0), (2.0, 6.0)].map(Some).to_vec();
        let peaks = ["peak down 8 B/s".to_owned(), "peak up 6 B/s".to_owned()];
        let card = Card::new("Traffic").traffic(pairs, 3, [Tone::Own(down), Tone::Own(up)], peaks);
        let h = Hover::Pictures(card);
        let scene = drawn_on(&h, &look(true));
        let (start, end) = ends(sized(&h).0);
        let [[a, b]] = columns_in(&scene, Theme::builtin().on_surface.alpha(BASE))[..] else {
            panic!("one middle line");
        };
        assert!((a.x - start).abs() < 1e-3 && (b.x - end).abs() < 1e-3);
        let middle = (a.y + b.y) / 2.0;
        let (ups, downs) = (columns_in(&scene, up), columns_in(&scene, down));
        assert_eq!((ups.len(), downs.len()), (3, 3));
        for [p, q] in &ups {
            assert!(q.y <= middle && p.y < q.y, "{p:?} {q:?} over {middle}");
        }
        for [p, q] in &downs {
            assert!(p.y >= middle && p.y < q.y, "{p:?} {q:?} under {middle}");
        }
        let top = TITLE * LINE.0 * EM + (PAD.1 + LINE.1) * EM;
        let highest = downs.iter().map(|[_, q]| q.y).fold(0.0, f32::max);
        let half = TRAFFIC * EM / 2.0;
        assert!((highest - (top + 2.0 * half)).abs() < 1e-3, "{highest}");
        let tallest_up = ups.iter().map(|[p, q]| q.y - p.y).fold(0.0, f32::max);
        assert!(
            (tallest_up - (half - 0.5) * 6.0 / 8.0).abs() < 1e-3,
            "{tallest_up}"
        );
        let [.., first, second] = text_boxes(&scene)[..] else {
            panic!("the peaks");
        };
        assert!(first[0].y > highest && second[0].y > highest);
        assert!((first[0].x - start).abs() <= 1.0, "{first:?} from {start}");
        assert!(ends_at(second[1].x, end), "{second:?} to {end}");
    }

    /// December 2026, which starts on a Tuesday: under the weekdays, its
    /// days in their weeks' rows after the weeks' numbers, the 10th, a
    /// Thursday, in a circle of its tone, and Christmas and the day after
    /// in that tone with a dot under them.
    #[test]
    fn a_month_starts_on_its_first_weekday_with_today_circled_and_its_marked_days_dotted() {
        let t = Theme::builtin();
        let first = Date::constant(2026, 12, 1);
        let card = Card::new("December 2026").month(first, Some(10), vec![25, 26], Tone::Second);
        let h = Hover::Pictures(card);
        let scene = drawn_on(&h, &look(true));
        let (start, end) = ends(sized(&h).0);
        let column = (end - start) / 8.0;
        let top = TITLE * LINE.0 * EM + (PAD.1 + LINE.1) * EM;
        let at = |k: f32, r: f32| (start + (k + 0.5) * column, top + (r + 0.5) * DAY.1 * EM);
        let circles: Vec<_> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_none() && s.color() == t.secondary)
            .map(|s| {
                let [a, b] = s.bounds();
                (((a.x + b.x) / 2.0, (a.y + b.y) / 2.0), (b.x - a.x) / 2.0)
            })
            .collect();
        let near =
            |(x, y): (f32, f32), (u, v): (f32, f32)| (x - u).abs() < 0.5 && (y - v).abs() < 0.5;
        let [(today, r), (christmas, dot), (after, _)] = circles[..] else {
            panic!("today's circle and two dots: {circles:?}");
        };
        assert!(near(today, at(4.0, 2.0)), "{today:?}");
        assert!((r - TODAY * EM).abs() < 0.5);
        let under = MARKED.0 * EM;
        let (x, y) = at(5.0, 4.0);
        assert!(near(christmas, (x, y + under)), "{christmas:?}");
        assert!(near(after, (x + column, y + under)), "{after:?}");
        assert!((dot - MARKED.1 * EM).abs() < 0.5);
        let written = texts(&scene);
        let before = 2 + 7 + 5;
        assert_eq!(
            written.len(),
            before + 31,
            "the heading and its aside, the weekdays, the weeks, the days"
        );
        let days = &written[before..];
        assert_eq!(days[9], t.surface, "today's on its circle");
        assert_eq!((days[24], days[25]), (t.secondary, t.secondary));
        assert_eq!(days[0], t.on_surface.alpha(0.85));
        let boxes = text_boxes(&scene);
        let first_day = boxes[before];
        let middle = (first_day[0].x + first_day[1].x) / 2.0;
        assert!(
            (middle - at(2.0, 1.0).0).abs() < 1.0,
            "the 1st on the Tuesday"
        );
        let rows = 1.0 + f32::from(weeks_of(first));
        assert!(sized(&h).1 >= top + rows * DAY.1 * EM);
    }

    /// Equal columns, those shown lit in the tone and the others faint;
    /// and of more than fit, those round the ones shown.
    #[test]
    fn a_strip_lights_the_columns_shown() {
        let t = Theme::builtin();
        let (lit, unlit) = (t.primary.faded(LIT.0), t.on_surface.alpha(LIT.1));
        let colors = |count: usize, shown: Range<usize>| -> Vec<Rgba> {
            let h = Hover::Pictures(Card::new("Workspace 1").strip(count, shown, Tone::Accent));
            (drawn_on(&h, &look(true)).shapes.iter())
                .filter(|s| s.coverage().is_none())
                .map(|s| s.color())
                .collect()
        };
        assert_eq!(colors(4, 1..3), [unlit, lit, lit, unlit]);
        let many = colors(20, 15..17);
        assert_eq!(many.len(), MOST_IN_A_STRIP);
        assert_eq!(many.iter().filter(|&&c| c == lit).count(), 2);
        assert_eq!(colors(20, 18..20)[MOST_IN_A_STRIP - 2..], [lit, lit]);
        let h = Hover::Pictures(Card::new("Workspace 1").strip(4, 1..3, Tone::Accent));
        let widths: Vec<_> = (drawn_on(&h, &look(true)).shapes.iter())
            .filter(|s| s.coverage().is_none())
            .map(|s| s.bounds()[1].x - s.bounds()[0].x)
            .collect();
        assert!(
            widths.iter().all(|w| (w - widths[0]).abs() < 1e-3),
            "{widths:?}"
        );
    }

    /// Each row's that is a symbol, as large as the mark's room, in its
    /// tone, but not a sign or a dot.
    #[test]
    fn a_hover_s_marks_are_symbols_in_the_set() {
        let card = Card::new("Saturday")
            .row(
                Mark::Symbol(Symbol::Clock),
                Tone::Accent,
                "Time zone",
                "Europe/Berlin",
            )
            .row(
                Mark::Sign("!"),
                Tone::Second,
                "Start with !",
                "run a command",
            )
            .row(Mark::Dot, Tone::Second, "Week", "45");
        let h = Hover::Card(card);
        let rect = [Point::new(0.0, 0.0), Point::new(400.0, 120.0)];
        let ((), icons) = with_pen(|pen| {
            pen.icons.set = IconSet::Lucide;
            drawn(|| {
                let (scene, look) = (&mut Scene::new(), look(true));
                draw(
                    &h,
                    scene,
                    pen,
                    rect,
                    EM,
                    1.0,
                    &look,
                    Orientation::Horizontal,
                );
            })
        });
        assert_eq!(icons.len(), 1, "the clock's mark alone");
        let mark = icons[0];
        assert_eq!((mark.set, mark.symbol), (IconSet::Lucide, Symbol::Clock));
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
        Hover::Line(Line::new().figure(Mark::Dot, Tone::Accent, "", ""))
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
            draw_badge(
                h,
                &mut scene,
                pen,
                edge,
                rest,
                grow,
                EM,
                look,
                bar,
                Orientation::Horizontal,
                None,
            );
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
        let half = badge(&Hover::Line(date()), &bar_edge(0.0), 0.5, &look);
        let p = picture(&half, 1.0);
        assert!(shows(pixel(&p, 200, 58), fill), "{:?}", pixel(&p, 200, 58));
        assert_eq!(pixel(&p, 200, 61), CLEAR);
        assert!(texts(&half).is_empty());
        let whole = badge(&Hover::Line(date()), &bar_edge(0.0), 1.0, &look);
        assert_eq!(texts(&whole).len(), 1, "the date");
    }

    /// The bar's own surface shows the widgets there, which a badge drawn
    /// over them would cover, what it says included.
    #[test]
    fn a_badge_draws_nothing_across_its_edge_into_the_bar() {
        for style in STYLES {
            for grow in [0.1, 0.3, 0.5, 0.8, 1.0, 1.2] {
                let scene = badge(&Hover::Card(rows(2)), &bar_edge(0.0), grow, &styled(style));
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
            let h = Hover::Line(date());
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

    /// Its line's colour: a line's first figure's, a card's first row's,
    /// or its first picture's, as a pictures card may lead with the month;
    /// and the accent for a card with nothing under its heading.
    #[test]
    fn an_underlined_badge_takes_the_first_figure_s_colour() {
        let t = Theme::builtin();
        let look = styled(HoverStyle::Underlined);
        let first = Date::constant(2026, 12, 1);
        let line = Line::new().figure(Mark::Dot, Tone::Second, "", "").figure(
            Mark::Dot,
            Tone::Alert,
            "",
            "",
        );
        let card =
            Card::new("")
                .row(Mark::Dot, Tone::Alert, "", "")
                .row(Mark::Dot, Tone::Second, "", "");
        let month = Card::new("")
            .month(first, None, Vec::new(), Tone::Good)
            .row(Mark::Dot, Tone::Alert, "", "");
        for (h, want) in [
            (Hover::Line(line), t.secondary),
            (Hover::Card(card), t.alert),
            (Hover::Pictures(month), t.good),
            (Hover::Card(Card::new("")), t.primary),
        ] {
            let p = picture(&badge(&h, &bar_edge(0.0), 1.0, &look), 1.0);
            let px = pixel(&p, 200, 79);
            assert!(shows(px, want), "{h:?}: {px:?}");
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
                Orientation::Horizontal,
                None,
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

    // ── A badge in a corner ──────────────────────────────────────────────────

    /// Where the edge across the bar's start lies along the bar's.
    const ACROSS: f32 = 100.0;

    /// The inner edge of a frame's left side at `at`, across the start of
    /// the bar's edge and below it.
    fn side_edge(at: f32) -> Edge {
        Edge {
            side: Side::Right,
            edge: at,
            straight: (EDGE, SURFACE.1),
            ..bar_edge(0.0)
        }
    }

    /// A hover that says nothing on its badge, 160 long and 40 deep, at rest
    /// in the corner of the bar's edge and `across`, its line on that edge,
    /// drawn over `scene` at `scale`. With how wide its line is.
    fn cornered(mut scene: Scene, across: &Edge, look: &HoverLook, scale: f32) -> (Scene, f32) {
        let bar = crate::panel::bar_edges(&Config::default());
        let line = line(look, bar);
        let start = across.edge + line;
        let rest = [
            Point::new(start, EDGE),
            Point::new(start + 160.0, EDGE + 40.0),
        ];
        with_pen(|pen| {
            pen.scale = scale;
            draw_badge(
                &quiet(),
                &mut scene,
                pen,
                &bar_edge(0.0),
                rest,
                1.0,
                EM,
                look,
                bar,
                Orientation::Horizontal,
                Some((0, *across)),
            );
        });
        (scene, line)
    }

    /// Down the edge across to its far side, where a badge clear of the
    /// corner is round and an outlined one has its line, 2 wide, and past
    /// its far side in a concave corner onto that edge, 8 round.
    #[test]
    fn a_flush_badge_fills_to_the_edge_across_and_curves_onto_it() {
        let fill = Theme::builtin().surface;
        for style in STYLES {
            let look = HoverLook {
                radius: 10.0,
                inverse_radius: 8.0,
                border: 2.0,
                ..unshaded(style)
            };
            let (scene, line) = cornered(Scene::new(), &side_edge(ACROSS), &look, 1.0);
            let p = picture(&scene, 1.0);
            let (x, far) = (ACROSS as usize, (EDGE + 40.0 + line) as usize);
            for y in EDGE as usize..far - line as usize - 3 {
                let px = pixel(&p, x, y);
                assert!(shows(px, fill), "{style:?} at ({x}, {y}): {px:?}");
            }
            let onto = pixel(&p, x, far);
            assert!(onto[3] > 127, "{style:?} onto the edge: {onto:?}");
            let past = pixel(&p, x + 6, far + 6);
            assert!(past[3] < 128, "{style:?} past the curve: {past:?}");
            // Its underline square to the edge across, from where the
            // concave corner's fill over it ends, with no round end short
            // of that.
            if style == HoverStyle::Underlined {
                let px = pixel(&p, x + 5, far - 1);
                assert!(shows(px, Theme::builtin().primary), "{px:?}");
            }
        }
    }

    /// At a scale of 1.25, with the edge across between two physical pixels
    /// for the badge and on one for the frame that draws it: down that
    /// edge, from the frame into the badge, no pixel shows what is under
    /// them.
    #[test]
    fn a_flush_badge_shows_no_seam_against_the_edge_across() {
        let scale = 1.25;
        let fill = Theme::builtin().surface;
        for style in STYLES {
            let mut frame = Scene::new();
            frame.push(RoundedRect {
                p0: Point::new(0.0, 0.0),
                p1: Point::new(ACROSS, SURFACE.1),
                radii: [0.0; 4],
                color: fill,
            });
            let across = side_edge(ACROSS + 0.3);
            let (scene, line) = cornered(frame, &across, &styled(style), scale);
            let p = picture(&scene, scale).over(Rgba::from_hex(0xffffff, 1.0));
            let rows = ((EDGE + 4.0) * scale) as usize..((EDGE + 36.0 - line) * scale) as usize;
            let side = (ACROSS * scale) as usize;
            for y in rows {
                for x in side - 2..side + 4 {
                    let px = pixel(&p, x, y);
                    assert!(shows(px, fill), "{style:?} at ({x}, {y}): {px:?}");
                }
            }
        }
    }
}
