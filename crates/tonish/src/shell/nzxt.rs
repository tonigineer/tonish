//! The NZXT cooler's side of the shell: its messages, which run an NZXT
//! mode until the power mode switches, as the panel's chips do, whether a
//! bar holds the widget or not. The power modes' words, which the messages
//! took before the cooler had modes of its own, still switch the power
//! mode, whose choice the devices then run, or have the devices run that
//! choice alone where the CPU's governor keeps the power mode from it.

use clap::ValueEnum;

use super::Shell;
use crate::config::NzxtMode;
use crate::ipc::{Message, NzxtAction, PowermodeAction};
use crate::widgets::nzxt;
use crate::widgets::powermode::{self, Pinned};

/// What one of the power modes' words comes to now.
enum Switching {
    /// The devices run the NZXT mode alone, the CPU staying at performance
    /// while the holder named holds it.
    Alone(NzxtMode, &'static str),
    /// The power mode switches, as by this message to it, and the devices
    /// follow.
    Power(PowermodeAction),
}

/// What `switch`, the power mode's action for one of the power modes'
/// words, comes to now: the devices found run the NZXT mode that its power
/// mode names alone where the CPU's governor keeps the power mode from it,
/// as GameMode's does during a game; else the power mode switches.
fn switching(switch: PowermodeAction) -> Switching {
    // Without devices that follow the presets, a mode alone would do
    // nothing, and the power mode's refusal says more.
    let pinned = (switch.mode())
        .filter(|_| nzxt::runs_presets())
        .and_then(powermode::pinned);
    match pinned {
        None => Switching::Power(switch),
        Some(Pinned::Switch(mode)) => Switching::Power(mode.into()),
        Some(Pinned::Alone(mode, holder)) => Switching::Alone(nzxt::modes().of(mode), holder),
    }
}

/// The NZXT mode the game mode runs, while it runs one, which wins until
/// it is off.
fn game_runs() -> Option<NzxtMode> {
    (nzxt::running())
        .filter(|r| r.by == nzxt::By::GameMode && nzxt::runs_presets())
        .map(|r| r.mode)
}

/// Why no other NZXT mode runs while the game mode runs `mode`.
fn game_wins(mode: NzxtMode) -> String {
    format!("The game mode runs {} until it is off", mode.name())
}

/// The command line's rows of the NZXT modes that can't run now, by their
/// lines, each with why: every one while the game mode runs its own.
pub(super) fn barred() -> Vec<(String, String)> {
    let Some(game) = game_runs() else {
        return Vec::new();
    };
    (NzxtAction::value_variants().iter())
        .filter(|a| **a == NzxtAction::Next || a.mode().is_some())
        .map(|&action| (Message::Nzxt { action }.line(), game_wins(game)))
        .collect()
}

impl Shell {
    /// The answer to a message to the NZXT cooler: what the widget shows,
    /// its panel opened or closed as any widget's is, or an NZXT mode run
    /// until the power mode switches, or why not. The power modes' words
    /// switch the power mode, with the power mode's own answer and
    /// refusals, which the devices then follow as they follow any switch.
    pub(super) fn nzxt_message(&mut self, action: NzxtAction) -> String {
        if let Some(panel) = action.panel() {
            return self.widget_message(nzxt::NAME, panel);
        }
        if let Some(switch) = action.switch() {
            return self.power_word(switch);
        }
        if let Some(game) = game_runs() {
            return format!("error: {}", game_wins(game));
        }
        if !nzxt::found() {
            return "error: No NZXT cooler found".into();
        }
        if !nzxt::runs_presets() {
            return "error: The presets are off, as nzxt.control has them".into();
        }
        let running = nzxt::running().map(|r| r.mode);
        let mode = (action.mode()).unwrap_or_else(|| running.unwrap_or(NzxtMode::Normal).next());
        if running != Some(mode) {
            nzxt::run_alone(mode);
            self.follow_gamemoded();
        }
        format!(
            "{} for the cooler until the power mode switches",
            mode.name()
        )
    }

    /// The answer to one of the power modes' words, which switches the
    /// power mode, or, where the CPU's governor keeps the power mode from
    /// the mode, runs the NZXT mode it names alone, which GameMode putting
    /// the governor back ends too.
    fn power_word(&mut self, switch: PowermodeAction) -> String {
        let (mode, holder) = match switching(switch) {
            Switching::Power(switch) => return self.powermode_message(switch),
            Switching::Alone(mode, holder) => (mode, holder),
        };
        if let Some(game) = game_runs() {
            return format!("error: {}", game_wins(game));
        }
        nzxt::run_alone(mode);
        self.follow_gamemoded();
        format!(
            "{} for the cooler; the CPU stays at performance while {holder} holds it",
            mode.name()
        )
    }
}
