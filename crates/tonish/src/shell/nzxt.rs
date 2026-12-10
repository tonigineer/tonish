//! The NZXT cooler's side of the shell: its messages, which switch the
//! power mode whose preset the devices run, as the panel's chips do,
//! whether a bar holds either widget or not, or the devices' preset alone
//! where the CPU's governor keeps the power mode from the mode.

use clap::ValueEnum;

use super::Shell;
use crate::ipc::{Message, NzxtAction, PowermodeAction};
use crate::widgets::nzxt;
use crate::widgets::powermode::{self, Mode, Pinned};

/// What a message to the NZXT devices that switches comes to now.
enum Switching {
    /// The devices run the mode's preset alone, the CPU staying at
    /// performance while the holder named holds it.
    Alone(Mode, &'static str),
    /// The power mode switches, as by this message to it, and the devices
    /// follow.
    Power(PowermodeAction),
}

/// What `switch`, the power mode's action for a message to the devices,
/// comes to now: the devices found run the mode's preset alone where the
/// CPU's governor keeps the power mode from it, as GameMode's does during
/// a game, with `next` stepping from the preset they run; else the power
/// mode switches.
fn switching(switch: PowermodeAction) -> Switching {
    // Without devices that follow the presets, a preset alone would do
    // nothing, and the power mode's refusal says more.
    let pinned = nzxt::runs_presets().then(|| {
        let from = nzxt::running().map_or(Mode::Balanced, |r| r.mode);
        powermode::pinned(switch.mode(), from)
    });
    match pinned.flatten() {
        None => Switching::Power(switch),
        Some(Pinned::Switch(mode)) => Switching::Power(mode.into()),
        Some(Pinned::Alone(mode, holder)) => Switching::Alone(mode, holder),
    }
}

/// The command line's rows of the switches that can't do what they say
/// now, by their lines, each with why: every one while the devices run
/// the game mode's preset, which wins until it is off, and otherwise those
/// whose power mode would set none, where the devices can't run the preset
/// alone.
pub(super) fn barred() -> Vec<(String, String)> {
    let game = (nzxt::running())
        .filter(|r| r.by == nzxt::By::GameMode && nzxt::runs_presets())
        .map(|r| r.mode);
    (NzxtAction::value_variants().iter())
        .filter_map(|&action| {
            let switch = action.switch().ok()?;
            let why = match game {
                Some(mode) => format!(
                    "The game mode runs {}'s preset until it is off",
                    mode.title().to_lowercase()
                ),
                None => match switching(switch) {
                    Switching::Alone(..) => return None,
                    Switching::Power(switch) => powermode::unswitched(switch.mode())?,
                },
            };
            Some((Message::Nzxt { action }.line(), why))
        })
        .collect()
}

impl Shell {
    /// The answer to a message to the NZXT cooler: what the widget shows,
    /// its panel opened or closed as any widget's is, or the power mode
    /// switched, with the power mode's own answer and refusals, which the
    /// devices then follow as they follow any switch. Where the CPU's
    /// governor keeps the power mode from the mode, as GameMode's does
    /// during a game, the devices found run its preset alone instead, and
    /// `next` steps from the preset they run.
    pub(super) fn nzxt_message(&mut self, action: NzxtAction) -> String {
        let switch = match action.switch() {
            Ok(switch) => switch,
            Err(panel) => return self.widget_message(nzxt::NAME, panel),
        };
        let (mode, holder) = match switching(switch) {
            Switching::Power(switch) => return self.powermode_message(switch),
            Switching::Alone(mode, holder) => (mode, holder),
        };
        nzxt::run_alone(mode);
        self.follow_gamemoded();
        let waits = nzxt::running().is_some_and(|r| r.by == nzxt::By::GameMode);
        let after = if waits {
            " once the game mode is off"
        } else {
            ""
        };
        format!(
            "{} for the cooler{after}; the CPU stays at performance while {holder} holds it",
            mode.name()
        )
    }
}
