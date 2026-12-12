//! The power mode's side of the shell: its messages, which switch the mode
//! whether a bar holds the widget or not, as from a key.

use std::time::Duration;

use super::Shell;
use crate::ipc::{Action, Message, PowermodeAction};
use crate::widgets::powermode::{self, Mode};

/// The longest a message waits for power-profiles-daemon to answer: a
/// switch, or a hold's, it writes out to the CPU and the platform before
/// it does.
pub(super) const ANSWERING: Duration = Duration::from_secs(2);

/// The command line's rows of the switches that would set no mode now,
/// by their lines, each with why, as the panel's header says it.
pub(super) fn barred() -> Vec<(String, String)> {
    let switches =
        std::iter::once(PowermodeAction::Next).chain(Mode::ALL.map(PowermodeAction::from));
    switches
        .filter_map(|action| {
            let why = powermode::unswitched(action.mode())?;
            Some((Message::Powermode { action }.line(), why))
        })
        .collect()
}

impl Shell {
    /// The answer to a message to the power mode: what the widget shows,
    /// its panel opened or closed as any widget's is, or the mode switched
    /// and named, or why it wasn't.
    pub(super) fn powermode_message(&mut self, action: PowermodeAction) -> String {
        let panel = match action {
            // Nothing follows the daemon, whose last reading may be old or
            // never taken.
            PowermodeAction::Show if self.wanting(powermode::NAME).is_none() => {
                return powermode::show_now(ANSWERING);
            }
            PowermodeAction::Show => Action::Show,
            PowermodeAction::Open => Action::Open,
            PowermodeAction::Close => Action::Close,
            PowermodeAction::Toggle => Action::Toggle,
            PowermodeAction::Next
            | PowermodeAction::PowerSaver
            | PowermodeAction::Balanced
            | PowermodeAction::Performance => {
                return match powermode::switch(action.mode(), ANSWERING) {
                    Ok(mode) => mode.name().into(),
                    Err(e) => format!("error: {e}"),
                };
            }
        };
        self.widget_message(powermode::NAME, panel)
    }
}
