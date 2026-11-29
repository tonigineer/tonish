//! The brightness's side of the shell: its messages, which work whether a
//! bar holds the widget or not.

use std::time::Duration;

use super::Shell;
use crate::ipc::{Action, BrightnessAction};
use crate::widgets::brightness;

/// The longest a message waits for the monitors to be found, as the first
/// one does when no bar holds the widget, which starts the thread. Finding
/// them took 0.43 s on a machine with two monitors and eleven buses.
const FINDING: Duration = Duration::from_secs(1);

impl Shell {
    /// The answer to a message to the brightness: every monitor's level,
    /// the panel opened or closed on the focused monitor, with the widget
    /// on its bar or without, or the focused monitor turned a step, by that
    /// monitor's settings.
    pub(super) fn brightness_message(&mut self, action: BrightnessAction) -> String {
        let Some(output) = self.focused_monitor() else {
            return "error: there is no monitor".into();
        };
        let panel = match action {
            BrightnessAction::Open => Some(Action::Open),
            BrightnessAction::Close => Some(Action::Close),
            BrightnessAction::Toggle => Some(Action::Toggle),
            BrightnessAction::Show | BrightnessAction::Up | BrightnessAction::Down => None,
        };
        // The panel opens at once, and shows what is found as it comes.
        if let Some(action) = panel {
            let Some((at, size)) = self.message_spot(output, brightness::NAME) else {
                return "error: there is no monitor".into();
            };
            // No press opens it: a message does, from a key or a script.
            self.from_key = true;
            return self.panel_message(brightness::NAME, action, size, at);
        }
        brightness::want();
        brightness::wait_found(FINDING);
        let Some(m) = self.monitors.get(&output) else {
            return "error: there is no monitor".into();
        };
        let by = match action {
            BrightnessAction::Up => m.config.brightness.step / 100.0,
            BrightnessAction::Down => -m.config.brightness.step / 100.0,
            _ => return brightness::show(&brightness::monitors()),
        };
        let name = crate::hud::name(&m.output);
        if !brightness::step(name, by) {
            return format!("error: {name} has no brightness tonish can set");
        }
        "ok".into()
    }
}
