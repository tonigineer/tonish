//! The video's side of the shell: its messages, which work whether a bar
//! holds the widget or not, as the brightness's do.

use super::{Content, Shell};
use crate::config::{Config, VideoSettings};
use crate::ipc::{Action, VideoAction};
use crate::units::{percent, play_speed};
use crate::widgets::video::{self, SPEEDS, Status};

/// What a seek, a volume or a speed answers while nothing plays.
const NOTHING: &str = "error: nothing plays";

/// `what` as a number, if it is a finite one; a plus before it is taken,
/// as in `seek +30`.
fn number(what: &str) -> Option<f64> {
    what.parse::<f64>().ok().filter(|n| n.is_finite())
}

impl Shell {
    /// The answer to a message to the video: its title and its time, its
    /// card opened or closed, a link played, paused, resumed or stopped, a
    /// seek, its volume or its speed set, or the recommendations loaded
    /// again. `what` is what `play` plays, or the seconds, the volume or
    /// the speed.
    pub(super) fn video_message(&mut self, action: VideoAction, what: &str) -> String {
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
        let link = what;
        match action {
            VideoAction::Play if link.is_empty() => return "error: play needs a link".into(),
            VideoAction::Refresh => {
                return match video::refresh(&self.video_settings().login) {
                    true => "loading".into(),
                    false => "error: no login: set video.login".into(),
                };
            }
            VideoAction::Play => {
                video::play(link, &self.video_settings());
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
            VideoAction::Seek => {
                let Some(by) = number(what) else {
                    return "error: seek takes seconds, as -10 or +30".into();
                };
                return (video::seek(by).and_then(video::time_at))
                    .unwrap_or_else(|| NOTHING.into());
            }
            VideoAction::Volume => {
                let Some(volume) = number(what).filter(|v| (0.0..=100.0).contains(v)) else {
                    return "error: volume takes 0 to 100".into();
                };
                return (video::volume(volume))
                    .map_or_else(|| NOTHING.into(), |v| percent(v as f32 / 100.0));
            }
            VideoAction::Speed => {
                let (least, most) = (SPEEDS[0], SPEEDS[SPEEDS.len() - 1]);
                let set = match what {
                    "faster" => video::faster(),
                    "slower" => video::slower(),
                    _ => match number(what).filter(|s| (least..=most).contains(s)) {
                        Some(speed) => video::speed(speed),
                        None => {
                            return format!(
                                "error: speed takes {least} to {most}, faster or slower"
                            );
                        }
                    },
                };
                return set.map_or_else(|| NOTHING.into(), play_speed);
            }
            VideoAction::Show | VideoAction::Open | VideoAction::Close | VideoAction::Toggle => {
                return video::shows();
            }
        }
        "ok".into()
    }

    /// `video` of the monitor whose settings the video follows, as
    /// [`Shell::wanting`] has it, or else of the first, its login trimmed;
    /// the shipped settings with no monitor at all.
    fn video_settings(&self) -> VideoSettings {
        let first = || (self.monitors.keys().min_by_key(|id| id.0)).map(|id| &self.monitors[id]);
        let settings = (self.wanting(video::NAME).or_else(first))
            .map_or_else(|| Config::default().video, |m| m.config.video.clone());
        VideoSettings {
            login: settings.login.trim().to_owned(),
            ..settings
        }
    }
}
