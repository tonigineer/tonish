//! The power mode's side of the shell: its messages, which switch the mode
//! whether a bar holds the widget or not, as from a key.

use std::time::Duration;

use super::Shell;
use crate::ipc::{Action, PowermodeAction};
use crate::widgets::powermode;

/// The longest a message waits for power-profiles-daemon to answer: a
/// switch, or a hold's, it writes out to the CPU and the platform before
/// it does.
pub(super) const ANSWERING: Duration = Duration::from_secs(2);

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
