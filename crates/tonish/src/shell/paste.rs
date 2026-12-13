//! The clipboard's side of the shell: what wl-paste gave, handed to the
//! field it was for, which takes it as though it were typed. A field no
//! longer typed into by the time it came lets it go.

use super::{Content, Shell};
use crate::clipboard::To;
use crate::widgets::{launcher, network};

impl Shell {
    /// `text` pasted into field `to`. The launcher and the network panel
    /// take it only while their card is the one the keys go to.
    pub(super) fn paste(&mut self, to: To, text: &str) {
        let open = |name| {
            self.content == Content::Widget(name)
                && self.popup.as_ref().is_some_and(|p| !p.closing())
        };
        match to {
            To::Settings(path, field) => {
                let response = self.settings.paste(path, field, text);
                self.respond(response);
            }
            To::Launcher => {
                if open(launcher::NAME) && launcher::paste(text) {
                    self.launcher_changed(true);
                }
            }
            // Drawn again at the network's change, which the page tells.
            To::Vpn | To::Password => {
                if open(network::NAME) {
                    network::paste(to, text);
                }
            }
        }
    }
}
