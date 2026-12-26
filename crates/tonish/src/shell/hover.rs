use std::time::{Duration, Instant};

use engine::{On, OutputId, SurfaceId};
use jiff::Zoned;

use super::{Content, Shell, Spot};
use crate::config::HoverLook;
use crate::liquid::{self, Pose};
use crate::panel::bar_edges;
use crate::widgets::look::Own;
use crate::widgets::{Hover, hover};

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

/// A widget's hover brought out without the pointer, to say that what the
/// widget shows changed: where, its card, and until when it shows, unless
/// the pointer has come to rest on the widget since, which holds it as it
/// holds any hover, with `None`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Announced {
    pub(super) name: &'static str,
    pub(super) at: Spot,
    pub(super) card: u64,
    pub(super) until: Option<Instant>,
}

/// How long the pointer rests on a widget before its hover shows, where
/// its monitor's settings, `hover.delay`, are not to be had: the shipped
/// delay, long enough that passing over the bar shows none.
pub(super) const HOVER: Duration = Duration::from_millis(500);

/// How long a hover brought out to say a change shows: as long as the
/// sound's indicator shows a change of the volume at the shipped
/// `sound.indicator_duration`, which is the indicator's alone to change.
pub(super) const ANNOUNCE: Duration = Duration::from_millis(1500);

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
    /// or with `None` left it: onto a widget with a hover in the form its
    /// settings give it, it rests there from now, and off it, the hover
    /// folds.
    pub(super) fn rest(&mut self, output: OutputId, surface: SurfaceId, at: Option<(f32, f32)>) {
        let now = Zoned::now();
        let pointer = at.unwrap_or_default();
        let on = at
            .and_then(|at| self.widget_at(output, surface, at))
            .filter(|(name, ..)| {
                (self.monitor(output)).is_some_and(|m| {
                    let form = m.config.hover_form(name);
                    (m.widget(surface, name)).is_some_and(|w| w.hover(&now, form).is_some())
                })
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
            // An announcement stays its time, though the pointer passed
            // over its widget on the way.
            None => {
                self.resting = None;
                if matches!(self.content, Content::Hover(_)) && !self.announcing() {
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
            On::Window => None,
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
        (self.monitors.get(&output))
            .map_or(HOVER, |m| Duration::from_secs_f32(m.config.hover.delay))
    }

    /// The hover, once it is due, of the widget the pointer rests on, on a
    /// badge as large as its text: only where no card shows, since one the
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
        // The notifications' column hangs from the bell where its hover
        // would, and shows more than it would.
        let bell = r.name == crate::widgets::notifications::NAME;
        if bell && (self.column.as_ref()).is_some_and(|c| c.output == r.at.output) {
            return;
        }
        let now = Zoned::now();
        let Some(hover) = (self.monitor(r.at.output)).and_then(|m| {
            let form = m.config.hover_form(r.name);
            (m.widget(r.at.surface, r.name)).and_then(|w| w.hover(&now, form))
        }) else {
            return;
        };
        let under = Spot {
            middle: r.pointer,
            ..r.at
        };
        self.hang_widget_hover(r.name, &hover, under);
    }

    /// `hover`, widget `name`'s, on a badge as large as its text under `at`
    /// on the bar, as the active card. Returns the card's id, where it can
    /// hang.
    fn hang_widget_hover(&mut self, name: &'static str, hover: &Hover, at: Spot) -> Option<u64> {
        let (size, look) = self.hover_size(at.output, name, hover)?;
        let card = self.hang_hover(at, size, &look)?;
        let id = card.id();
        self.show(card, Content::Hover(name));
        self.draw_popup_again();
        Some(id)
    }

    /// The badge's size for `hover`, widget `name`'s, on monitor `output`,
    /// and the look it is drawn in.
    fn hover_size(
        &mut self,
        output: OutputId,
        name: &str,
        hover: &Hover,
    ) -> Option<((f32, f32), HoverLook)> {
        let c = &self.monitors.get(&output)?.config;
        let (look, font) = (c.hover, c.font.clone());
        let em = font.size * look.size;
        self.fonts.choose(&font);
        // In the widget's font, which it is drawn in.
        let size = (Own::of(name, c)).measure(&mut self.fonts, |fonts| {
            hover::size(hover, fonts, em, c.bar.orientation)
        });
        Some((size, look))
    }

    /// What widget `name` shows changed while its hover is the active card:
    /// it draws again, grown or shrunk to what it says now, still hanging
    /// from the bar, since its words are laid out at the badge's size and
    /// cut to it. In a corner, it keeps its side on the edge across. The
    /// bar's island stays the island, however short it gets: a badge in
    /// its place would fold the island away and grow out again at every
    /// reading.
    pub(super) fn hover_changed(&mut self, name: &'static str) {
        let Some(p) = self.popup.as_ref().filter(|p| !p.closing()) else {
            return;
        };
        let (output, surface) = p.spec.parent;
        let grows = p.grows_bar();
        let announced = self.announced.is_some_and(|a| a.card == p.id());
        let now = Zoned::now();
        let hover = (self.monitor(output)).and_then(|m| {
            let form = m.config.hover_form(name);
            (m.widget(surface, name)).and_then(|w| {
                if announced {
                    w.announcement(&now, form)
                } else {
                    w.hover(&now, form)
                }
            })
        });
        let size = hover.and_then(|h| self.hover_size(output, name, &h));
        let bar = self.monitors.get(&output).map(|m| bar_edges(&m.config));
        if grows && let Some((size, look)) = size {
            let island = self.hover_island(output, surface, size, &look, true);
            if let (Some((place, island)), Some(p)) = (island, &mut self.popup)
                && p.size != island
            {
                p.resize(island, place.docks, None);
            }
        } else if let (Some((size, look)), Some(bar), Some(p)) = (size, bar, &mut self.popup)
            && p.size != size
        {
            let line = hover::line(&look, bar);
            let flush = super::place::hover_flush(p, line);
            p.regrow(size);
            let pose = p.pose();
            let half = liquid::along_across(p.edge.side, size).0 / 2.0 + line;
            let along = flush
                .and_then(|(end, _)| liquid::flush_at(&pose.corners, half)[end])
                .unwrap_or(pose.along);
            // Free, a card grows about its middle, which would take a
            // deeper badge into the bar.
            let hang = Pose::hanging(along, size, p.edge.side);
            let middle = p.edge.at(hang.along, hang.across);
            p.float((middle.x, middle.y), false);
        }
        self.draw_popup_again();
    }

    /// Brings the hover of widget `name` on monitor `output`'s bar out
    /// under it without the pointer, as
    /// [`Widget::announcement`](crate::widgets::Widget::announcement) has it,
    /// to say that what the widget shows changed. It takes the place of
    /// another hover, but never comes over a card the user opened, which
    /// matters more, as [`Shell::show_hover`] waits for one, nor over a
    /// window in fullscreen, whose bar is under it: switching to such a
    /// window's workspace changes the layout too, which said so over a game
    /// or a video. Nor on a hidden bar, which doesn't show the widget to
    /// say it from, and which a card would hold out.
    pub(super) fn announce(&mut self, output: OutputId, name: &'static str) {
        if self.loose() && !matches!(self.content, Content::Hover(_)) {
            return;
        }
        if self.fullscreen.contains(&output) || !self.bar_out(output) {
            return;
        }
        let Some(at) = self.widget_on(output, name) else {
            return;
        };
        let now = Zoned::now();
        let Some(hover) = (self.monitor(output)).and_then(|m| {
            let form = m.config.hover_form(name);
            (m.widget(at.surface, name)).and_then(|w| w.announcement(&now, form))
        }) else {
            return;
        };
        if let Some(card) = self.hang_widget_hover(name, &hover, at) {
            let until = Some(Instant::now() + ANNOUNCE);
            self.announced = Some(Announced {
                name,
                at,
                card,
                until,
            });
        }
    }

    /// Whether the active card is an announced hover, still out for its
    /// time.
    pub(super) fn announcing(&self) -> bool {
        let active = (self.popup.as_ref())
            .filter(|p| !p.closing())
            .map(crate::liquid::Card::id);
        (self.announced).is_some_and(|a| a.until.is_some() && Some(a.card) == active)
    }

    /// When the announced hover's time is up, while it is out for it.
    pub(super) fn announce_due(&self) -> Option<Instant> {
        (self.announced)
            .filter(|_| self.announcing())
            .and_then(|a| a.until)
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): an
    /// announced hover goes back into the bar once its time is up, unless
    /// the pointer rests on its widget then, and is forgotten once its card
    /// has gone.
    pub(super) fn step_announcement(&mut self) {
        let Some(a) = self.announced else {
            return;
        };
        let mut cards = (self.others.iter().map(|o| &o.card)).chain(&self.popup);
        if !cards.any(|p| p.id() == a.card) {
            self.announced = None;
            return;
        }
        if self.announce_due().is_none_or(|due| due > Instant::now()) {
            return;
        }
        if (self.resting).is_some_and(|r| r.name == a.name && r.at == a.at) {
            self.announced = Some(Announced { until: None, ..a });
            if let Some(r) = &mut self.resting {
                r.shown = true;
            }
        } else {
            self.close();
        }
    }
}
