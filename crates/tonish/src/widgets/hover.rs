//! What a widget shows while the pointer rests on it: its most important
//! figures, each by a picture or a dot in a colour rather than by name, on a
//! small card of its own floating under the widget, rather than hanging
//! from the bar as its panel does, with a line round it and a shadow under
//! it, as the `hover` settings shape them.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};

use super::glyphs::Glyph;
use super::{Align, Pen};
use crate::config::HoverLook;
use crate::fonts::{Family, Fonts};
use crate::theme::Theme;

/// A hover: a title, where it has one, over its figures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hover {
    pub title: Option<String>,
    pub items: Vec<Item>,
}

/// A figure: what tells it apart, in a colour, a meter of its share where
/// it has one, and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub(crate) mark: Mark,
    pub(crate) tone: Tone,
    pub share: Option<f32>,
    pub text: String,
}

/// What tells a figure apart, in its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    Glyph(Glyph),
    /// A sign, such as the traffic's arrows.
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

impl Hover {
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            items: Vec::new(),
        }
    }

    /// With a figure, `text` after `mark` in `tone`.
    pub(crate) fn item(self, mark: Mark, tone: Tone, text: impl Into<String>) -> Self {
        self.figure(mark, tone, None, text)
    }

    /// With a figure and a meter of its `share`, from 0 to 1.
    pub(crate) fn meter(self, mark: Mark, tone: Tone, share: f32, text: impl Into<String>) -> Self {
        self.figure(mark, tone, Some(share.clamp(0.0, 1.0)), text)
    }

    fn figure(
        mut self,
        mark: Mark,
        tone: Tone,
        share: Option<f32>,
        text: impl Into<String>,
    ) -> Self {
        self.items.push(Item {
            mark,
            tone,
            share,
            text: text.into(),
        });
        self
    }
}

/// In shares of the hover's text size: the room round it, a line's height,
/// a mark's size and the room after it, a meter's length and thickness and
/// the room after it, and in a row, the room between two figures.
const PAD: (f32, f32) = (0.95, 0.65);
const LINE: f32 = 1.5;
const MARK: (f32, f32) = (1.1, 0.7);
const METER: (f32, f32, f32) = (7.0, 0.3, 0.9);
const APART: f32 = 1.0;

/// The hover's size with its text `em` to the em, as `look` lays it out:
/// in a column, a line a figure, each its mark, its meter and its value;
/// in a row, its figures side by side without meters.
pub(crate) fn size(h: &Hover, fonts: &mut Fonts, em: f32, look: &HoverLook) -> (f32, f32) {
    let mark = (MARK.0 + MARK.1) * em;
    let meter = (METER.0 + METER.2) * em;
    let (items_w, lines) = if look.column {
        let w = (h.items.iter())
            .map(|i| {
                let text = fonts.measure(Family::Sans, &i.text, em);
                // A figure without a meter writes its value in the meter's
                // room, which it may run past.
                mark + if i.share.is_some() {
                    meter + text
                } else {
                    text.max(meter)
                }
            })
            .fold(0.0, f32::max);
        (w, h.items.len())
    } else {
        let w: f32 = (h.items.iter())
            .map(|i| mark + fonts.measure(Family::Sans, &i.text, em))
            .sum();
        let gaps = APART * em * h.items.len().saturating_sub(1) as f32;
        (w + gaps, usize::from(!h.items.is_empty()))
    };
    let title_w = (h.title.as_deref()).map_or(0.0, |t| fonts.measure(Family::Sans, t, em));
    let lines = lines + usize::from(h.title.is_some());
    let width = title_w.max(items_w) + 2.0 * PAD.0 * em;
    let height = lines.max(1) as f32 * LINE * em + 2.0 * PAD.1 * em;
    (width.ceil(), height.ceil())
}

/// The hover on its card `[p0, p1]`, faded in by `fade`.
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
    let (x0, x1) = (p0.x + PAD.0 * em, p1.x - PAD.0 * em);
    let mut y = p0.y + PAD.1 * em + LINE * em / 2.0;
    if let Some(title) = &h.title {
        pen.write(scene, title, Point::new(x0, y), Align::Start, em, ink(0.95));
        y += LINE * em;
    }
    let mut x = x0;
    for item in &h.items {
        let color = if look.colors {
            item.tone.color(&t)
        } else {
            t.on_surface.alpha(0.6)
        };
        let color = color.faded(fade);
        let side = MARK.0 * em;
        let middle = Point::new(x + side / 2.0, y);
        match item.mark {
            Mark::Glyph(g) => g.draw(scene, middle, side * 0.95, color),
            Mark::Sign(s) => pen.write(scene, s, middle, Align::Middle, em * 1.05, color),
            Mark::Dot => scene.push(Circle {
                center: middle,
                r: side * 0.22,
                color,
            }),
        }
        let after = x + side + MARK.1 * em;
        if !look.column {
            let at = Point::new(after, y);
            pen.write(scene, &item.text, at, Align::Start, em, ink(0.92));
            x = after + pen.width(&item.text, em) + APART * em;
            continue;
        }
        match item.share {
            Some(share) => {
                let (len, thick) = (METER.0 * em, (METER.1 * em).max(3.0));
                let track = [
                    Point::new(after, y - thick / 2.0),
                    Point::new(after + len, y + thick / 2.0),
                ];
                super::sheet::draw_meter(scene, track, Some(share), ink(0.08), color);
                let at = Point::new(x1, y);
                pen.write(scene, &item.text, at, Align::End, em, ink(0.92));
            }
            None => {
                let at = Point::new(after, y);
                pen.write(scene, &item.text, at, Align::Start, em, ink(0.92));
            }
        }
        y += LINE * em;
    }
}

/// Under the hover's card `[p0, p1]`, rounded `r`, a soft shadow as dark
/// as `strength`: rounds growing out of it, fainter the further out,
/// dropped a little, as nothing blurs here. Drawn before the card, which
/// covers its middle.
pub(crate) fn shadow(scene: &mut Scene, [p0, p1]: [Point; 2], r: f32, strength: f32) {
    for (grow, a) in [(1.0, 0.26), (3.0, 0.16), (6.0, 0.09), (10.0, 0.05)] {
        scene.push(RoundedRect {
            p0: Point::new(p0.x - grow, p0.y - grow + 3.0),
            p1: Point::new(p1.x + grow, p1.y + grow + 3.0),
            radii: [r + grow; 4],
            color: Rgba::from_rgb(0, 0, 0, a * strength),
        });
    }
}

/// Round the hover's card `[p0, p1]`, rounded `r`, a line `width` wide,
/// which a panel has none of.
pub(crate) fn border(scene: &mut Scene, [p0, p1]: [Point; 2], r: f32, width: f32, ink: Rgba) {
    if width <= 0.0 {
        return;
    }
    let card = RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color: Rgba::from_rgb(0, 0, 0, 0.0),
    };
    scene.push(card.outline(width, ink));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::testing::with_pen;

    fn hover() -> Hover {
        Hover::titled("Saturday, 7 November 2026")
            .meter(
                Mark::Glyph(Glyph::Clock),
                Tone::Accent,
                0.85,
                "Europe/Berlin",
            )
            .item(Mark::Sign("!"), Tone::Second, "run a command")
    }

    fn look(column: bool, colors: bool) -> HoverLook {
        HoverLook {
            column,
            colors,
            ..Config::default().hover
        }
    }

    /// In a column, a line a figure under its title; in a row, the
    /// figures on one line under it, without meters, so shorter and wider.
    #[test]
    fn a_column_has_a_line_a_figure_and_a_row_one_line() {
        let (column, row) = with_pen(|pen| {
            let em = 12.0;
            let column = size(&hover(), pen.fonts, em, &look(true, true));
            let row = size(&hover(), pen.fonts, em, &look(false, true));
            (column, row)
        });
        let line = LINE * 12.0;
        assert!((column.1 - row.1 - line).abs() <= 1.0, "{column:?} {row:?}");
        let alone = with_pen(|pen| {
            size(
                &Hover::titled("Saturday"),
                pen.fonts,
                12.0,
                &look(true, true),
            )
        });
        assert!(alone.1 < row.1, "a title alone is one line");
    }

    /// A meter only for a figure with a share, and only in a column; with
    /// colours off, every mark and meter in the text's colour.
    #[test]
    fn meters_and_colours_follow_the_settings() {
        let t = Theme::builtin();
        let drawn = |look: &HoverLook| {
            let mut scene = Scene::new();
            let rect = [Point::new(0.0, 0.0), Point::new(400.0, 120.0)];
            with_pen(|pen| draw(&hover(), &mut scene, pen, rect, 12.0, 1.0, look));
            scene.shapes
        };
        let accent =
            |shapes: &[Box<dyn Shape>]| shapes.iter().filter(|s| s.color() == t.primary).count();
        let colored = drawn(&look(true, true));
        let plain = drawn(&look(true, false));
        let row = drawn(&look(false, true));
        assert!(
            accent(&colored) > accent(&plain),
            "the clock's mark and meter in the accent"
        );
        assert_eq!(accent(&plain), 0);
        assert!(colored.len() > row.len(), "the meter's track and fill");
    }
}
