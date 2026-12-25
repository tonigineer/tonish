//! The game mode's side of the shell: its message, and what the game mode
//! does that is the shell's, which follows its settings: Do not disturb
//! and staying awake, as their own messages set them, the NZXT devices'
//! mode, and tonish's own motion.

use std::sync::mpsc;

use super::Shell;
use super::powermode::ANSWERING;
use crate::config::GamemodeSettings;
use crate::gamemode::{self, By};
use crate::ipc::{GamemodeAction, NotificationAction, Switch};
use crate::widgets::gamemode as widget;
use crate::widgets::{nzxt, powermode};
use crate::{gamemoded, hyprland};

impl Shell {
    /// The answer to a message to the game mode: whether it is on, that it
    /// turned on or off, and why the power mode isn't held.
    pub(super) fn gamemode_message(&mut self, action: GamemodeAction) -> String {
        let said = |on: bool| if on { "on" } else { "off" };
        let on = match action {
            GamemodeAction::Show => return said(gamemode::on()).into(),
            GamemodeAction::Reapply => {
                gamemode::reapply();
                return "ok".into();
            }
            GamemodeAction::On => true,
            GamemodeAction::Off => false,
            GamemodeAction::Toggle => !gamemode::on(),
        };
        let held = match self.turn_gamemode(on, By::User) {
            Some(answer) => (answer.recv_timeout(ANSWERING))
                .unwrap_or_else(|_| Err("power-profiles-daemon didn't answer".into())),
            None => Ok(()),
        };
        match held {
            Err(e) if on => format!("on, but the power mode couldn't be held: {e}"),
            _ if action == GamemodeAction::Toggle => said(on).into(),
            _ => "ok".into(),
        }
    }

    /// Turns over the switch of the shell's that widget `name` shows, at a
    /// click on it.
    pub(super) fn toggle_switch(&mut self, name: &str) {
        if name == widget::NAME {
            self.turn_gamemode(!gamemode::on(), By::User);
        }
    }

    /// Turns the game mode on or off, `by` whom, with what it does that is
    /// the shell's. Do not disturb and staying awake are set whether or not
    /// the game mode already was, so that off after a restart, which keeps
    /// staying awake but not the game mode, turns staying awake off too.
    /// GameMode is followed after it, even with `gamemode.games` off, while
    /// a hold an off parted with waits for GameMode's signal that the
    /// governor is back. Returns what [`gamemode::set`] gives to wait for.
    pub(super) fn turn_gamemode(
        &mut self,
        on: bool,
        by: By,
    ) -> Option<mpsc::Receiver<Result<(), String>>> {
        let answer = gamemode::set(on, by);
        let (dnd, awake) = self
            .gamemode_settings()
            .map_or((true, true), |c| (c.dnd, c.awake));
        if dnd {
            self.gamemode_dnd(on);
        }
        if awake {
            super::power::awake_message(if on { Switch::On } else { Switch::Off });
        }
        self.retune_motion();
        self.gamemode_changed();
        self.follow_gamemoded();
        answer
    }

    /// The game mode follows the first monitor's settings, as the
    /// notifications do, whether a bar holds the widget or not. While it is
    /// on, what changed of what it does changes at once.
    pub(super) fn follow_gamemode(&mut self) {
        let Some(settings) = self.gamemode_settings().cloned() else {
            return;
        };
        let Some(before) = gamemode::configure(&settings) else {
            return;
        };
        if before.dnd != settings.dnd {
            self.gamemode_dnd(settings.dnd);
        }
        if before.awake != settings.awake {
            let on = if settings.awake {
                Switch::On
            } else {
                Switch::Off
            };
            super::power::awake_message(on);
        }
        if (before.animations, before.speed) != (settings.animations, settings.speed) {
            self.retune_motion();
        }
        self.gamemode_changed();
    }

    /// Asked after every batch of events: what GameMode and Hyprland said,
    /// as [`gamemoded`] and [`hyprland::reloaded`] keep it for the shell,
    /// goes to the power mode's governor, the game mode and the NZXT
    /// devices, whose parted hold and mode picked by hand end once GameMode
    /// signals with the governor back, and GameMode's games turn the game
    /// mode on or off, as they asked, without waiting for
    /// power-profiles-daemon, which a frame shouldn't.
    pub(super) fn step_gamemode(&mut self) {
        let signalled = gamemoded::signalled();
        if signalled {
            powermode::reread_governor();
        }
        for (count, names) in gamemoded::games() {
            gamemode::games(count, names);
        }
        if hyprland::reloaded() {
            gamemode::hyprland_reloaded();
            crate::windows::hyprland_reloaded();
        }
        if let Some(on) = gamemode::wanted() {
            self.turn_gamemode(on, By::Games);
        }
        if signalled {
            gamemode::signalled();
            nzxt::signalled();
            self.follow_gamemoded();
        }
        if gamemode::changed() {
            self.gamemode_changed();
        }
    }

    /// The first monitor's game mode settings, the ones it follows.
    pub(super) fn gamemode_settings(&self) -> Option<&GamemodeSettings> {
        let first = self.monitors.keys().min_by_key(|id| id.0)?;
        Some(&self.monitors[first].config.gamemode)
    }

    /// Everything that moves takes the motion the game mode plays now, as
    /// [`Monitor::animation`](super::Monitor::animation) has it: the open
    /// cards at once, since a card aims its growth again at every step, and
    /// the notifications' column, the layout's tabs and the sound's
    /// indicator from their next motion.
    fn retune_motion(&mut self) {
        let monitors = &self.monitors;
        for card in (self.popup.iter_mut()).chain(self.others.iter_mut().map(|o| &mut o.card)) {
            if let Some(m) = monitors.get(&card.spec.parent.0) {
                card.anim = m.animation();
            }
        }
        for (id, tab) in &mut self.tabs {
            if let Some(m) = monitors.get(id) {
                tab.retune(&m.animation());
            }
        }
        if let Some(s) = &mut self.indicator
            && let Some(m) = monitors.get(&s.output)
        {
            s.retune(&self.levels, &m.config, &m.animation());
        }
        self.relook_column();
    }

    fn gamemode_dnd(&mut self, on: bool) {
        self.notifications_message(if on {
            NotificationAction::DndOn
        } else {
            NotificationAction::DndOff
        });
    }

    /// What shows the game mode shows a change at once: the NZXT devices
    /// run its NZXT mode, and the settings' NZXT switch reads it as it
    /// draws, rather than once the NZXT thread has had the devices follow
    /// it, which a picture being sent to the Kraken's screen holds up for
    /// seconds.
    fn gamemode_changed(&mut self) {
        nzxt::mode_changed();
        self.redraw_widget(widget::NAME);
        if self.settings.shows(nzxt::NAME) || self.settings.shows(widget::NAME) {
            self.redraw_window();
        }
    }
}
