use std::time::{Duration, Instant};

use engine::{OutputId, SurfaceId};
use jiff::Zoned;

use super::{Content, Shell, Spot};
use crate::fonts::Family;

/// A widget the pointer rests on, since when, and whether its hover has
/// shown, which it does once for each time the pointer comes onto it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Resting {
    pub(super) name: &'static str,
    pub(super) at: Spot,
    pub(super) since: Instant,
    pub(super) shown: bool,
}

/// How long the pointer rests on a widget before its hover shows, long
/// enough that passing over the bar shows none.
pub(super) const HOVER: Duration = Duration::from_millis(500);

/// The room round the hover's text, which is as large as the bar's, in its
/// card.
const HOVER_PAD: (f32, f32) = (16.0, 11.0);

impl Shell {
    /// Whether the card shows `content`, and stays.
    pub(super) fn shows(&self, content: Content) -> bool {
        self.content == content && self.popup.as_ref().is_some_and(|p| !p.closing())
    }

    /// The pointer moved to `at` on surface `surface` of monitor `output`,
    /// or with `None` left it: onto a widget with a hover, it rests there
    /// from now, and off it, the hover folds.
    pub(super) fn rest(&mut self, output: OutputId, surface: SurfaceId, at: Option<(f32, f32)>) {
        let now = Zoned::now();
        let on = at
            .and_then(|at| self.widget_at(output, surface, at))
            .filter(|(name, ..)| {
                (self.monitor(output))
                    .and_then(|m| m.widget(surface, name))
                    .is_some_and(|w| w.hover(&now).is_some())
            });
        match on {
            Some((name, _, at)) => {
                if self.resting.is_none_or(|r| r.name != name || r.at != at) {
                    self.resting = Some(Resting {
                        name,
                        at,
                        since: Instant::now(),
                        shown: false,
                    });
                }
            }
            None => {
                self.resting = None;
                if matches!(self.content, Content::Hover(_)) {
                    self.close();
                }
            }
        }
    }

    /// When the hover of the widget the pointer rests on is due, if it is
    /// still to show.
    pub(super) fn hover_due(&self) -> Option<Instant> {
        self.resting.filter(|r| !r.shown).map(|r| r.since + HOVER)
    }

    /// The hover, once it is due, of the widget the pointer rests on, on a
    /// card as large as its text: only where no card shows, since one the
    /// user opened matters more.
    pub(super) fn show_hover(&mut self) {
        let Some(r) = self.resting.filter(|r| !r.shown) else {
            return;
        };
        if r.since + HOVER > Instant::now() || self.popup.as_ref().is_some_and(|p| !p.gone()) {
            return;
        }
        self.resting = Some(Resting { shown: true, ..r });
        let now = Zoned::now();
        let Some(text) = (self.monitor(r.at.output))
            .and_then(|m| m.widget(r.at.surface, r.name))
            .and_then(|w| w.hover(&now))
        else {
            return;
        };
        let Some(font) = self.monitors.get(&r.at.output).map(|m| &m.config.font) else {
            return;
        };
        let em = font.size;
        self.fonts.choose(font);
        let width = self.fonts.measure(Family::Sans, &text, em);
        let size = ((width + 2.0 * HOVER_PAD.0).ceil(), em + 2.0 * HOVER_PAD.1);
        if let Some(card) = self.hang(r.at.output, r.at.surface, r.at.middle, size) {
            self.show(card, Content::Hover(r.name)).passive(true);
            self.unfilled = None;
            self.draw_popup_again();
        }
    }
}
