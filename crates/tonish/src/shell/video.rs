//! The video's side of the shell: its messages, which work whether a bar
//! holds the widget or not, as the brightness's do, and following whether
//! a card shows the video, which the player plays only while one does.

use std::time::Instant;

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
    /// seek, its volume or its speed set, the monitor filled with it or
    /// its card back, or the recommendations loaded again. `what` is what
    /// `play` plays, or the seconds, the volume or the speed.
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
            let reply = self.widget_message(video::NAME, action);
            self.follow_video_card();
            return reply;
        }
        let link = what;
        match action {
            VideoAction::Play if link.is_empty() => return "error: play needs a link".into(),
            VideoAction::Refresh => {
                return match video::refresh(&self.video_settings()) {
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
                // With no card to show it, as on no monitor, the link waits
                // for one to open.
                self.widget_message(video::NAME, Action::Open);
                self.follow_video_card();
            }
            VideoAction::Fullscreen => return self.video_fullscreen(),
            VideoAction::Pause => video::pause(true),
            VideoAction::Resume => {
                // Nothing plays while no card shows it.
                if video::resumable() {
                    let opened = self.open_video_card();
                    if opened.starts_with("error:") {
                        return opened;
                    }
                }
                video::pause(false);
            }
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

    /// Fills the card's monitor with the video, its card opened first where
    /// it isn't, which loads the current video where none is loaded, or
    /// takes it back to the card.
    fn video_fullscreen(&mut self) -> String {
        match video::status() {
            Status::Playing(p) if p.state.error.is_some() => return NOTHING.into(),
            Status::Playing(p) if p.sound_only => {
                return "error: the video does not show, only its sound plays".into();
            }
            Status::Playing(_) => {}
            // The current video, which the card's opening loads.
            Status::Idle if video::resumable() => {}
            Status::Idle | Status::NoMpv => return NOTHING.into(),
        }
        let opened = self.open_video_card();
        if opened.starts_with("error:") {
            return opened;
        }
        self.bring(Content::Widget(video::NAME));
        let full = video::toggle_fullscreen();
        self.draw_popup_again();
        match full {
            Some(true) => "fullscreen".into(),
            Some(false) => "card".into(),
            None => NOTHING.into(),
        }
    }

    /// Opens the video's card where no card shows it, and has the player
    /// follow at once, as the message's next step may play. Returns the
    /// error that kept it from opening, as without a monitor.
    fn open_video_card(&mut self) -> String {
        if self.shows(Content::Widget(video::NAME)) {
            return "ok".into();
        }
        // No press opens it: a message does, from a key or a script.
        self.from_key = true;
        let opened = self.widget_message(video::NAME, Action::Open);
        self.follow_video_card();
        opened
    }

    /// Tells the player when a card first shows the video, on any monitor,
    /// active, pinned or waiting, and when the last one closes, which
    /// pauses it; and lets go of its core once they have stayed closed
    /// until [`video::let_go_at`]. Asked after every batch of events, as a
    /// card opens and closes at a press, a key, a message or a fold of its
    /// own, and after the messages that open or close one.
    pub(super) fn follow_video_card(&mut self) {
        let open = self.shows(Content::Widget(video::NAME));
        if open != video::card_open() {
            match open {
                true => video::card_opened(&self.video_settings()),
                false => video::card_closed(),
            }
        } else if video::let_go_at().is_some_and(|at| at <= Instant::now()) {
            video::let_go();
        }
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
