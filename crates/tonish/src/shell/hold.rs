//! A press a widget holds on to until the button goes up, as the tray's
//! icons are dragged along the bar, onto the chevron and between the bar
//! and the panel of the apps under it: the shell tells the widget where the
//! pointer is, whichever of tonish's surfaces it is on.
//!
//! The motion and the release come on the bar's surface, the button held
//! there keeping the pointer, or on the popup's, wherever a card with the
//! grab shows on the monitor: sway holds on to no surface for a held button
//! during a grab, and Hyprland keeps the pointer on the grab's surface over
//! the bar too (see `Shell::home`). The active card takes the whole
//! monitor's input meanwhile, as a held grip has it, so that neither reaches
//! a window under the grab instead, as it does while its widget's panel
//! fills the monitor.

use engine::{On, OutputId, SurfaceId};
use renderer::Point;

use super::{Content, Shell};
use crate::panel::Orientation;
use crate::widgets::{Held, Pressed};

/// The widget whose press is held, by its name, and the bar it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Holding {
    output: OutputId,
    surface: SurfaceId,
    name: &'static str,
}

impl Holding {
    /// Whether the bar is on monitor `output`.
    pub(super) fn on(&self, output: OutputId) -> bool {
        self.output == output
    }
}

impl Shell {
    /// Holds on to the press widget `name` asked for, on the bar that is
    /// surface `surface` of monitor `output`, until the button goes up.
    pub(super) fn hold(&mut self, output: OutputId, surface: SurfaceId, name: &'static str) {
        self.holding = Some(Holding {
            output,
            surface,
            name,
        });
        self.follow_cover();
    }

    /// The active card takes its monitor's whole input while a press is
    /// held there or its widget's panel fills the monitor, and lets it go
    /// again once neither is.
    pub(super) fn follow_cover(&mut self) {
        let Some(output) = self.popup.as_ref().map(|p| p.spec.parent.0) else {
            return;
        };
        let cover = self.holding.is_some_and(|h| h.output == output) || self.filled(output);
        if let Some(p) = &mut self.popup
            && !p.closing()
            && p.covers() != cover
        {
            p.cover(cover);
            self.draw_popup_again();
        }
    }

    /// Where the pointer at `at` on `on` is, for the widget `h` holds.
    fn held_at(&self, h: Holding, on: On, at: (f32, f32)) -> Held {
        let Some(m) = self.monitors.get(&h.output) else {
            return Held::Away;
        };
        let size = m.size();
        // Along the bar from the widget's middle, from `local` on it.
        let along = |surface: SurfaceId, local: (f32, f32)| {
            let p = m.panel(surface).filter(|_| surface == h.surface)?;
            let k = (p.components.iter())
                .position(|c| c.widget().is_some_and(|w| w.name() == h.name))?;
            let middle = p.middle(k, p.size(size));
            Some(match p.orientation {
                Orientation::Horizontal => local.0 - middle.0,
                Orientation::Vertical => local.1 - middle.1,
            })
        };
        // On the card showing the widget's panel, `at` on the monitor.
        let on_panel = |at: (f32, f32)| {
            let p = self.popup.as_ref()?;
            let shows = self.content == Content::Widget(h.name) && p.spec.parent.0 == h.output;
            (shows && p.on_card(at) && !p.closing())
                .then(|| Held::Panel(Point::new(at.0, at.1), p.rect()))
        };
        match on {
            On::Surface(output, surface) if (output, surface) == (h.output, h.surface) => {
                let Some(p) = m.panel(surface) else {
                    return Held::Away;
                };
                let (w, height) = p.size(size);
                if (0.0..w).contains(&at.0) && (0.0..height).contains(&at.1) {
                    return along(surface, at).map_or(Held::Away, Held::Bar);
                }
                // Off the bar, the held button keeps the pointer on it: the
                // card is found on the monitor, where it is laid out.
                let [p0, _] = p.rect(size);
                on_panel((p0.x + at.0, p0.y + at.1)).unwrap_or(Held::Away)
            }
            On::Popup(output) if output == h.output => {
                if let Some(held) = on_panel(at) {
                    return held;
                }
                (self.bar_under(output, at))
                    .and_then(|(surface, local)| along(surface, local))
                    .map_or(Held::Away, Held::Bar)
            }
            _ => Held::Away,
        }
    }

    /// The pointer moved to `at` on `on`. Returns whether a press is held,
    /// which then takes the motion.
    pub(super) fn held_moved(&mut self, on: On, at: (f32, f32)) -> bool {
        let Some(h) = self.holding else {
            return false;
        };
        let held = self.held_at(h, on, at);
        let changed = (self.monitors.get(&h.output))
            .and_then(|m| m.widget(h.surface, h.name))
            .is_some_and(|w| w.held(held));
        if changed {
            self.redrawn(h);
        }
        true
    }

    /// The left button went up at `at` on `on`. Returns whether it ended a
    /// held press, which then takes the release.
    pub(super) fn released_held(&mut self, on: On, at: (f32, f32)) -> bool {
        let Some(h) = self.holding else {
            return false;
        };
        let held = self.held_at(h, on, at);
        self.let_go(h, held);
        true
    }

    /// A press came while one is held, as where the compositor lost the
    /// release of a drag, which would leave the widget holding on for good.
    pub(super) fn end_hold(&mut self) {
        if let Some(h) = self.holding {
            self.let_go(h, Held::Away);
        }
    }

    fn let_go(&mut self, h: Holding, held: Held) {
        self.holding = None;
        self.follow_cover();
        let pressed = (self.monitors.get(&h.output))
            .and_then(|m| m.widget(h.surface, h.name))
            .map_or(Pressed::Nothing, |w| w.let_go(held));
        self.redrawn(h);
        match pressed {
            // A click, as on any widget on the bar, folds a loose card, but
            // leaves one that stays.
            Pressed::Close if !self.loose() => {}
            pressed => self.answer(pressed),
        }
    }

    /// What the widget `h` holds shows changed: on the bar, and on its
    /// panel, where that shows, whose size may have changed with it.
    fn redrawn(&mut self, h: Holding) {
        self.redraw_bar(h.output, h.surface);
        if self.shows(Content::Widget(h.name)) {
            self.draw_popup_again();
            self.panel_resized();
        }
    }
}
