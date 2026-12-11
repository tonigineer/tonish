//! The video's side of the shell: its messages, which work whether a bar
//! holds the widget or not, as the brightness's do.

use super::Shell;
use crate::ipc::{Action, VideoAction};
use crate::widgets::video::{self, Status};

impl Shell {
    /// The answer to a message to the video: its title and its time, its
    /// card opened or closed, or a link played, paused, resumed or stopped.
    /// `link` is what `play` plays.
    pub(super) fn video_message(&mut self, action: VideoAction, link: &str) -> String {
        let card = |action| match action {
            VideoAction::Open => Some(Action::Open),
            VideoAction::Close => Some(Action::Close),
            VideoAction::Toggle => Some(Action::Toggle),
            _ => None,
        };
        if let Some(action) = card(action) {
            // No press opens it: a message does, from a key or a script.
            self.from_key = true;
            return self.widget_message(video::NAME, action);
        }
        match action {
            VideoAction::Play if link.is_empty() => return "error: play needs a link".into(),
            VideoAction::Play => {
                video::play(link);
                if video::status() == Status::NoMpv {
                    return "error: playing needs mpv's library, libmpv".into();
                }
                self.from_key = true;
                self.widget_message(video::NAME, Action::Open);
            }
            VideoAction::Pause => video::pause(true),
            VideoAction::Resume => video::pause(false),
            VideoAction::Stop => video::stop(),
            VideoAction::Show | VideoAction::Open | VideoAction::Close | VideoAction::Toggle => {
                return video::shows();
            }
        }
        "ok".into()
    }
}
