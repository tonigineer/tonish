//! The power menu's side of the shell: its messages, the menu's and
//! staying awake's, its countdown, which runs its entry when it ends
//! whatever the pointer and the frames do, and its idle time, after which
//! it closes.

use std::time::{Duration, Instant};

use clap::ValueEnum;
use tracing::debug;

use super::{Content, Shell};
use crate::config::PowerSettings;
use crate::ipc::{Action, Message, PowerAction, Switch};
use crate::widgets::power::{self, awake};

/// The command line's rows of the entries logind says the machine can't
/// do at all, by their lines, each with why. A message runs them anyway,
/// and logind refuses.
pub(super) fn barred() -> Vec<(String, String)> {
    (PowerAction::value_variants().iter())
        .filter(|a| a.entry().is_some_and(|e| !power::allows(e)))
        .map(|&action| {
            let why = "This machine can't do it, logind says".to_owned();
            (Message::Power { action }.line(), why)
        })
        .collect()
}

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
        let at = self
            .focused_monitor()
            .and_then(|o| self.message_spot(o, power::NAME));
        let Some((at, size)) = at else {
            return "error: there is no monitor".into();
        };
        // No press opens it: its grab names the keyboard's entry into it.
        self.from_key = true;
        self.panel_message(power::NAME, action, size, at)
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

    /// Whether the open power menu moves or counts down, which draws it at
    /// every frame.
    pub(super) fn power_moving(&self) -> bool {
        self.power_settings().is_some() && power::moving()
    }

    /// Asked with every [`App::to_redraw`](engine::App::to_redraw): the
    /// countdown's end runs its entry, and the menu closes, as it does once
    /// it has been idle for `power.idle`. The indicator goes over to the
    /// menu's side as the menu comes out, and back to its own surface as
    /// the menu folds, with the surfaces that change.
    pub(super) fn step_power(&mut self) {
        if let Some(settings) = self.power_settings()
            && power::step(settings)
        {
            self.close();
        }
        let idle = self.power_idle_due();
        if let Some(settings) = self.power_settings()
            && idle.is_some_and(|due| due <= Instant::now())
        {
            debug!(seconds = settings.idle, "power menu closed when idle");
            self.close();
        }
        // Folding too, until it has gone: the indicator beside it folds back
        // with its side, and goes back to its own surface only where that
        // side has reached the monitor's edge.
        let out = (self.popup.as_ref())
            .filter(|p| self.content == Content::Widget(power::NAME) && !p.gone())
            .map(|p| p.spec.parent.0);
        if out != self.power_out {
            let before = self.power_out.is_some_and(|o| self.indicator_beside(o));
            self.power_out = out;
            if before || out.is_some_and(|o| self.indicator_beside(o)) {
                self.reshape = true;
            }
        }
    }

    /// When the countdown ends, if one runs, or else when the open menu
    /// closes as idle.
    pub(super) fn power_due(&self) -> Option<Instant> {
        let due = [power::due(self.power_settings()?), self.power_idle_due()];
        due.into_iter().flatten().min()
    }

    /// When the open menu has been idle for its `power.idle`. Never while
    /// it counts down, for Escape to stop it, nor while the pointer rests on
    /// it, so that an entry never goes from under a pointer reading it.
    fn power_idle_due(&self) -> Option<Instant> {
        let settings = self.power_settings()?;
        if settings.idle == 0.0 || power::counting() {
            return None;
        }
        Some(self.power_idle? + Duration::from_secs_f32(settings.idle))
    }

    /// A key on the open menu starts its idle time again, unless the
    /// pointer rests on it.
    pub(super) fn power_key(&mut self) {
        if self.power_settings().is_some() && self.power_idle.is_some() {
            self.power_idle = Some(Instant::now());
        }
    }

    /// The pointer has come `on` the open menu's card, or gone off it,
    /// which starts its idle time from then.
    pub(super) fn power_pointer(&mut self, on: bool) {
        if self.power_settings().is_none() {
            return;
        }
        if on {
            self.power_idle = None;
        } else if self.power_idle.is_none() {
            self.power_idle = Some(Instant::now());
        }
    }
}
