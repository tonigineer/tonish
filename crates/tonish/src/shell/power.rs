//! The power menu's side of the shell: its messages, the menu's and
//! staying awake's, and its countdown, which runs its entry when it ends
//! whatever the pointer and the frames do.

use std::time::Instant;

use super::{Content, Shell, Spot};
use crate::config::PowerSettings;
use crate::ipc::{Action, PowerAction, Switch};
use crate::widgets::power::{self, awake};

/// The answer to a message to stay awake. It draws nothing itself: the
/// symbol and the menu show a change once the shell asks
/// [`awake::changed`].
pub(super) fn awake_message(action: Switch) -> String {
    let said = |on: bool| if on { "on" } else { "off" }.into();
    match action {
        Switch::Show => return said(awake::on()),
        Switch::On => awake::set(true),
        Switch::Off => awake::set(false),
        Switch::Toggle => {
            let on = !awake::on();
            awake::set(on);
            return said(on);
        }
    }
    "ok".into()
}

impl Shell {
    /// The answer to a message to the power menu: the entries the machine
    /// can do, the menu opened or closed on the focused monitor, with the
    /// power widget on its bar or without, or an entry run at once, with
    /// the settings of the monitor a change would show on.
    pub(super) fn power_message(&mut self, action: PowerAction) -> String {
        let action = match (action, action.entry()) {
            (PowerAction::Show, _) => return power::allowed(),
            (_, Some(entry)) => {
                let Some(m) = self.focused_monitor().and_then(|id| self.monitors.get(&id)) else {
                    return "error: there is no monitor".into();
                };
                power::run(entry, &m.config.power);
                return "ok".into();
            }
            (PowerAction::Open, None) => Action::Open,
            (PowerAction::Close, None) => Action::Close,
            (_, None) => Action::Toggle,
        };
        let Some((at, size)) = self.power_spot() else {
            return "error: there is no monitor".into();
        };
        // No press opens it, for a grab to name, and its keys need the
        // keyboard.
        self.from_key = true;
        self.panel_message(power::NAME, action, size, at)
    }

    /// Where a message opens the power menu, and how large: from the power
    /// widget on the focused monitor's bar, or from the middle of that bar
    /// where it holds none. It grows out of the right edge either way, and
    /// out of the bar only where that edge is too short for it.
    fn power_spot(&self) -> Option<(Spot, (f32, f32))> {
        let output = self.focused_monitor()?;
        let m = self.monitors.get(&output)?;
        let at = self.widget_on(output, power::NAME).or_else(|| {
            let surface = m.screen.panel_surface(m.size(), 0)?;
            let (w, h) = m.panel(surface)?.size(m.size());
            Some(Spot {
                output,
                surface,
                middle: (w / 2.0, h / 2.0),
            })
        })?;
        let size = m.panel_widget(at.surface, power::NAME)?.panel_size();
        Some((at, size))
    }

    /// The settings of the monitor the open power menu is on, while it is
    /// open and not folding.
    pub(super) fn power_settings(&self) -> Option<&PowerSettings> {
        let p = (self.popup.as_ref()).filter(|p| !p.closing())?;
        if self.content != Content::Widget(power::NAME) {
            return None;
        }
        Some(&self.monitors.get(&p.spec.parent.0)?.config.power)
    }

    /// Whether the open power menu counts down, which keeps it open.
    pub(super) fn power_counting(&self) -> bool {
        self.power_settings().is_some() && power::counting()
    }

    /// Whether the open power menu moves or counts down, which draws it at
    /// every frame.
    pub(super) fn power_moving(&self) -> bool {
        self.power_settings().is_some() && power::moving()
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): the
    /// countdown's end runs its entry, and the menu closes. The indicator
    /// goes over to the menu's side as the menu comes out, and back to its
    /// own surface as the menu folds, with the surfaces that change.
    pub(super) fn step_power(&mut self) {
        if let Some(settings) = self.power_settings()
            && power::step(settings)
        {
            self.close();
        }
        let out = (self.power_settings().is_some())
            .then(|| self.popup.as_ref().map(|p| p.spec.parent.0))
            .flatten();
        if out != self.power_out {
            let before = self.power_out.is_some_and(|o| self.indicator_beside(o));
            self.power_out = out;
            if before || out.is_some_and(|o| self.indicator_beside(o)) {
                self.reshape = true;
            }
        }
    }

    /// When the countdown ends, if one runs.
    pub(super) fn power_due(&self) -> Option<Instant> {
        power::due(self.power_settings()?)
    }
}
