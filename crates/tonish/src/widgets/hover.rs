//! What a widget shows while the pointer rests on it: the figure it leads
//! with and a few facts, each by a picture or a dot in a colour, on a small
//! card of its own floating under the widget, rather than hanging from the
//! bar as its panel does, with a line round it and a shadow under it, as
//! the `hover` settings shape them.
//!
//! A widget only builds its [`Hover`]. This module alone lays it out,
//! draws it and caps how many facts show, so that every widget's hover is
//! the same design, and none can grow past the few lines `hover.detail`
//! promises however much its widget knows.

use renderer::{Circle, Point, Rgba, Scene};

use super::{Align, Pen, sparkline};
use crate::config::{HoverDetail, HoverLook};
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::Symbol;
use crate::theme::Theme;

/// A hover: the figure it leads with, its last minute where the widget
/// keeps one, and the facts under it, most important first.
#[derive(Clone, Debug)]
pub struct Hover {
    /// What the detailed form's heading says, in place of the lead's label.
    title: Option<String>,
    lead: Figure,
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

/// The lead figure's readings over the last minute, oldest first, and how
/// a value of it is written, which its low, mean and high are written in
/// too, so that the hover knows no units.
#[derive(Clone, Debug)]
struct Trend {
    values: Vec<f32>,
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

/// The most facts a detailed hover shows, without a line of its last
/// minute and under one.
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
            trend: None,
            facts: Vec::new(),
        }
    }

    pub(crate) fn titled(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// With the lead's last `values`, oldest first, each written by
    /// `format`, as its value is. Fewer than two make no line, and leave
    /// the room to the facts.
    pub(crate) fn trend(mut self, values: Vec<f32>, format: fn(f32) -> String) -> Self {
        self.trend = (values.len() >= 2).then_some(Trend { values, format });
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

    pub(crate) fn trend_values(&self) -> Option<&[f32]> {
        self.trend.as_ref().map(|t| t.values.as_slice())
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
    /// Its low, mean and high, written as its values are, from the values
    /// themselves: what the line spans, whatever the figure's unit.
    fn spread(&self) -> [String; 3] {
        let v = &self.values;
        let low = v.iter().copied().fold(f32::INFINITY, f32::min);
        let high = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mean = v.iter().sum::<f32>() / v.len() as f32;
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
/// The line of the last minute, in shares of the text size: its box on the
/// simple form's line; on the detailed form its box, which grows to the
/// hover's width, and the room under it before its low, mean and high.
const SIMPLE_TREND: (f32, f32) = (4.5, 1.1);
const DETAILED_TREND: (f32, f32) = (13.0, 2.6);
const UNDER_TREND: f32 = 0.3;
/// The fill under the line, as a share of the line's alpha.
const FILL: f32 = 0.18;
/// The faint text's share of the text's colour.
const FAINT: f32 = 0.55;

/// The hover's size in logical pixels, with its text `em` to the em, in
/// the form `look.detail` picks.
pub(crate) fn size(h: &Hover, fonts: &mut Fonts, em: f32, look: &HoverLook) -> (f32, f32) {
    let mark = (MARK.0 + MARK.1) * em;
    let (width, height) = match look.detail {
        HoverDetail::Simple => {
            let value = fonts.measure(Family::Sans, &h.lead.value, em);
            let after = match (&h.trend, h.facts.first()) {
                (Some(_), _) => (MARK.1 + SIMPLE_TREND.0) * em,
                (None, Some(f)) => {
                    2.0 * MARK.1 * em
                        + fonts.measure(Family::Sans, "·", em)
                        + fonts.measure(Family::Sans, &f.glance(), em)
                }
                (None, None) => 0.0,
            };
            (mark + value + after, LINE.0 * em)
        }
        HoverDetail::Detailed => {
            let mut width = mark + pair(fonts, h.heading(), &h.lead.value, em);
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
    let paint = |tone: Tone| {
        let color = if look.colors {
            tone.color(&t)
        } else {
            t.on_surface.alpha(0.6)
        };
        color.faded(fade)
    };
    let (x0, x1) = (p0.x + PAD.0 * em, p1.x - PAD.0 * em);
    let top = p0.y + PAD.1 * em;
    let y = top + LINE.0 * em / 2.0;
    let lead = &h.lead;
    draw_mark(
        scene,
        pen,
        lead.mark,
        Point::new(x0, y),
        em,
        paint(lead.tone),
    );
    let after = x0 + (MARK.0 + MARK.1) * em;
    match look.detail {
        HoverDetail::Simple => {
            let at = Point::new(after, y);
            pen.write(scene, &lead.value, at, Align::Start, em, ink(0.92));
            let x = after + pen.width(&lead.value, em) + MARK.1 * em;
            match (&h.trend, h.facts.first()) {
                (Some(trend), _) => {
                    let (w, tall) = (SIMPLE_TREND.0 * em, SIMPLE_TREND.1 * em);
                    let rect = [
                        Point::new(x, y - tall / 2.0),
                        Point::new(x + w, y + tall / 2.0),
                    ];
                    let color = paint(lead.tone);
                    sparkline::draw(scene, pen, &trend.values, rect, color, FILL);
                }
                (None, Some(f)) => {
                    pen.write(scene, "·", Point::new(x, y), Align::Start, em, ink(FAINT));
                    let x = x + pen.width("·", em) + MARK.1 * em;
                    let at = Point::new(x, y);
                    pen.write(scene, &f.glance(), at, Align::Start, em, ink(FAINT));
                }
                (None, None) => {}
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
            let mut top = top + LINE.0 * em;
            let small = SMALL * em;
            if let Some(trend) = &h.trend {
                top += LINE.1 * em;
                let bottom = top + DETAILED_TREND.1 * em;
                let rect = [Point::new(x0, top), Point::new(x1, bottom)];
                sparkline::draw(scene, pen, &trend.values, rect, paint(lead.tone), FILL);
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
    use renderer::Shape;

    use super::*;
    use crate::config::Config;
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::drawn;
    use crate::testing::with_pen;
    use crate::units::{human, percent};

    const EM: f32 = 12.0;

    /// Leading with the CPU over its last minute, as the system's does.
    fn with_trend(facts: usize) -> Hover {
        let h = Hover::lead(Mark::Symbol(Symbol::Cpu), Tone::Accent, "CPU", "42%")
            .trend(vec![0.1, 0.3, 0.2, 0.6, 0.42], percent);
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

    /// The pictures wider than a mark is: the line's fill and the line.
    fn sparkline(scene: &Scene) -> Vec<&dyn Shape> {
        (scene.shapes.iter())
            .filter(|s| {
                s.pixels()
                    .is_some_and(|p| p.size.0 as f32 > 2.0 * MARK.0 * EM)
            })
            .map(|s| &**s)
            .collect()
    }

    /// Whether a line of its last minute or a fact follows the lead, where
    /// the detailed form takes more.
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

    #[test]
    fn a_simple_hover_with_a_trend_draws_its_sparkline_after_the_value() {
        let scene = drawn_on(&with_trend(2), &look(HoverDetail::Simple, true));
        let value = with_pen(|pen| pen.width("42%", EM));
        let after = (PAD.0 + MARK.0 + 2.0 * MARK.1) * EM + value;
        let middle = (PAD.1 + LINE.0 / 2.0) * EM;
        let line = sparkline(&scene);
        assert_eq!(line.len(), 2, "its fill and its line");
        for s in line {
            let [a, b] = s.bounds();
            assert!((a.x - after).abs() <= 1.0, "{a:?} after {after}");
            assert!((b.x - a.x - SIMPLE_TREND.0 * EM).abs() <= 1.0);
            assert!(((a.y + b.y) / 2.0 - middle).abs() <= 1.0, "{a:?} {b:?}");
        }
        assert_eq!(texts(&scene).len(), 1, "the value, and no fact");
    }

    /// The first fact in faint text after a dot, and the others nowhere.
    #[test]
    fn a_simple_hover_without_one_shows_the_first_fact_faint() {
        let t = Theme::builtin();
        let faint = t.on_surface.alpha(FAINT);
        let scene = drawn_on(&without_trend(3), &look(HoverDetail::Simple, true));
        assert_eq!(texts(&scene), [t.on_surface.alpha(0.92), faint, faint]);
        assert!(sparkline(&scene).is_empty());
        let width = |facts| sized(&without_trend(facts), HoverDetail::Simple).0;
        assert_eq!(width(3), width(1));
        assert!(width(0) < width(1));
    }

    /// However many facts a widget gives, and with a trend of one value too
    /// few for a line as without one.
    #[test]
    fn a_detailed_hover_shows_at_most_two_facts_under_a_trend_and_three_without() {
        let height = |h: Hover| sized(&h, HoverDetail::Detailed).1;
        assert!(height(with_trend(1)) < height(with_trend(2)));
        assert_eq!(height(with_trend(2)), height(with_trend(6)));
        assert!(height(without_trend(2)) < height(without_trend(3)));
        assert_eq!(height(without_trend(3)), height(without_trend(6)));
        let lone = Hover::lead(Mark::Dot, Tone::Accent, "CPU", "42%").trend(vec![0.4], percent);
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

    #[test]
    fn low_mean_and_high_are_the_values_own_written_by_the_widget() {
        let shares = Trend {
            values: vec![0.2, 0.3, 0.4, 0.9],
            format: percent,
        };
        assert_eq!(shares.spread(), ["low 20%", "mean 45%", "high 90%"]);
        let rates = Trend {
            values: vec![1024.0, 1024.0, 4096.0],
            format: |bytes| human(bytes, "B/s"),
        };
        let spread = ["low 1.0 KB/s", "mean 2.0 KB/s", "high 4.0 KB/s"];
        assert_eq!(rates.spread(), spread);
    }

    /// In the text's colour, as faint as the marks, rather than the lead's.
    #[test]
    fn without_colours_the_sparkline_takes_the_text_s() {
        let t = Theme::builtin();
        let line = |colors: bool| {
            let scene = drawn_on(&with_trend(2), &look(HoverDetail::Detailed, colors));
            let line = sparkline(&scene)[1].pixels().unwrap();
            let [r, g, b, _] = *(line.rgba.as_chunks::<4>().0.iter())
                .find(|p| p[3] > 0)
                .unwrap();
            (Rgba::from_rgb(r, g, b, 1.0), line.opacity)
        };
        let accent = t.primary;
        let (r, g, b) = (t.on_surface.r, t.on_surface.g, t.on_surface.b);
        assert_eq!(
            line(true).0,
            Rgba::from_rgb(accent.r, accent.g, accent.b, 1.0)
        );
        let (color, opacity) = line(false);
        assert_eq!(color, Rgba::from_rgb(r, g, b, 1.0));
        assert!((opacity - 0.6).abs() < 0.01, "{opacity}");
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
}
