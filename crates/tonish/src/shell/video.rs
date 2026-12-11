//! The video's side of the shell: its messages, which work whether a bar
//! holds the widget or not, as the brightness's do.

use super::{Content, Shell};
use crate::ipc::{Action, VideoAction};
use crate::widgets::video::{self, Status};

impl Shell {
    /// The answer to a message to the video: its title and its time, its
    /// card opened or closed, a link played, paused, resumed or stopped, or
    /// the recommendations loaded again. `link` is what `play` plays.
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
            VideoAction::Refresh => {
                return match video::refresh(&self.video_login()) {
                    true => "loading".into(),
                    false => "error: no login: set video.login".into(),
                };
            }
            VideoAction::Play => {
                video::play(link, &self.video_login());
                if video::status() == Status::NoMpv {
                    return "error: playing needs mpv's library, libmpv".into();
                }
                self.from_key = true;
                self.widget_message(video::NAME, Action::Open);
                // No card to show the video, as on no monitor: its sound
                // plays alone, as from a card closed at once.
                if !self.shows(Content::Widget(video::NAME)) {
                    video::card_closed();
                }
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

    /// `video.login` of the monitor whose settings the video follows, as
    /// [`Shell::wanting`] has it, or else of the first.
    fn video_login(&self) -> String {
        let first = || (self.monitors.keys().min_by_key(|id| id.0)).map(|id| &self.monitors[id]);
        (self.wanting(video::NAME).or_else(first))
            .map_or_else(String::new, |m| m.config.video.login.trim().to_owned())
    }
}
