use std::time::{Duration, Instant};

use engine::{On, OutputId, SurfaceId};
use jiff::Zoned;

use super::{Content, Shell, Spot};

/// A widget the pointer rests on, since when, and whether its hover has
/// shown, which it does once for each time the pointer comes onto it, and
/// never while the pointer stays where it pressed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Resting {
    pub(super) name: &'static str,
    pub(super) at: Spot,
    /// Where the pointer is on the widget's surface, which the hover
    /// centres under.
    pub(super) pointer: (f32, f32),
    pub(super) since: Instant,
    pub(super) shown: bool,
}

/// How long the pointer rests on a widget before its hover shows, where
/// its monitor's settings, `hover.delay`, are not to be had: the shipped
/// delay, long enough that passing over the bar shows none.
pub(super) const HOVER: Duration = Duration::from_millis(500);

/// How far the pointer may be from a press on a bar, in tonish's pixels,
/// and still be where it pressed: a press passed on from the popup is
/// placed from the bar's place on it, and the entry onto the bar that
/// follows by the compositor, which round apart.
const STILL: f32 = 0.5;

impl Shell {
    /// Whether a card shows `content`, active or waiting, and stays open.
    pub(super) fn shows(&self, content: Content) -> bool {
        (self.content == content && self.popup.as_ref().is_some_and(|p| !p.closing()))
            || (self.others.iter()).any(|o| o.content == content && !o.card.closing())
    }

    /// The pointer moved to `at` on surface `surface` of monitor `output`,
    /// or with `None` left it: onto a widget with a hover, it rests there
    /// from now, and off it, the hover folds.
    pub(super) fn rest(&mut self, output: OutputId, surface: SurfaceId, at: Option<(f32, f32)>) {
        let now = Zoned::now();
        let pointer = at.unwrap_or_default();
        let on = at
            .and_then(|at| self.widget_at(output, surface, at))
            .filter(|(name, ..)| {
                (self.monitor(output))
                    .and_then(|m| m.widget(surface, name))
                    .is_some_and(|w| w.hover(&now).is_some())
            });
        match on {
            Some((name, _, at)) => match &mut self.resting {
                Some(r) if r.name == name && r.at == at => r.pointer = pointer,
                _ => {
                    self.resting = Some(Resting {
                        name,
                        at,
                        pointer,
                        since: Instant::now(),
                        shown: self.at_press(output, surface, pointer),
                    })
                }
            },
            None => {
                self.resting = None;
                if matches!(self.content, Content::Hover(_)) {
                    self.close();
                }
            }
        }
    }

    /// Whether `at` on surface `surface` of monitor `output` is where the
    /// last press on a bar was.
    fn at_press(&self, output: OutputId, surface: SurfaceId, at: (f32, f32)) -> bool {
        self.pressed_at.is_some_and(|(o, s, (x, y))| {
            (o, s) == (output, surface) && (at.0 - x).abs() <= STILL && (at.1 - y).abs() <= STILL
        })
    }

    /// The pointer moved to `at` on `on`: elsewhere on a bar, on its own
    /// surface or on the popup over it, it has moved from the last press.
    pub(super) fn moved_from_press(&mut self, on: On, at: (f32, f32)) {
        if self.pressed_at.is_none() {
            return;
        }
        let on_bar = match on {
            On::Surface(output, surface) => Some((output, surface, at)),
            On::Popup(output) => {
                (self.bar_under(output, at)).map(|(surface, local)| (output, surface, local))
            }
        };
        if on_bar.is_some_and(|(output, surface, at)| !self.at_press(output, surface, at)) {
            self.pressed_at = None;
        }
    }

    /// When the hover of the widget the pointer rests on is due, if it is
    /// still to show.
    pub(super) fn hover_due(&self) -> Option<Instant> {
        let r = self.resting.filter(|r| !r.shown)?;
        Some(r.since + self.hover_delay(r.at.output))
    }

    /// How long the pointer rests on a widget on monitor `output` before
    /// its hover shows, as the monitor's settings say.
    fn hover_delay(&self, output: OutputId) -> Duration {
        (self.monitors.get(&output)).map_or(HOVER, |m| {
            Duration::from_secs_f32(m.config.hover.delay / 1000.0)
        })
    }

    /// The hover, once it is due, of the widget the pointer rests on, on a
    /// card as large as its text: only where no card shows, since one the
    /// user opened matters more.
    pub(super) fn show_hover(&mut self) {
        let Some(r) = self.resting.filter(|r| !r.shown) else {
            return;
        };
        let busy = self.loose()
            || self
                .popup
                .as_ref()
                .is_some_and(|p| p.closing() && !p.gone());
        if r.since + self.hover_delay(r.at.output) > Instant::now() || busy {
            return;
        }
        self.resting = Some(Resting { shown: true, ..r });
        let now = Zoned::now();
        let Some(hover) = (self.monitor(r.at.output))
            .and_then(|m| m.widget(r.at.surface, r.name))
            .and_then(|w| w.hover(&now))
        else {
            return;
        };
        let Some(c) = self.monitors.get(&r.at.output).map(|m| &m.config) else {
            return;
        };
        let (look, font) = (c.hover, c.font.clone());
        let em = font.size * look.size;
        self.fonts.choose(&font);
        let size = crate::widgets::hover::size(&hover, &mut self.fonts, em, &look);
        let under = Spot {
            middle: r.pointer,
            ..r.at
        };
        if let Some(card) = self.float_hover(under, size, look.gap) {
            self.show(card, Content::Hover(r.name));
            self.draw_popup_again();
        }
    }
}
