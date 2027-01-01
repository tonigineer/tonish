//! The player's side of the shell: its messages, which work whether a bar
//! holds the widget or not.

use super::Shell;
use crate::ipc::{Action, PlayerAction};
use crate::widgets::player::{self, Ask};

impl Shell {
    /// The answer to a message to the player: what plays, its panel opened
    /// or closed, or what plays paused, played on or skipped.
    pub(super) fn player_message(&mut self, action: PlayerAction) -> String {
        match action {
            PlayerAction::Show => player::shows(),
            PlayerAction::Open => self.widget_message(player::NAME, Action::Open),
            PlayerAction::Close => self.widget_message(player::NAME, Action::Close),
            PlayerAction::Toggle => self.widget_message(player::NAME, Action::Toggle),
            PlayerAction::PlayPause => player::ask(Ask::PlayPause),
            PlayerAction::Play => player::ask(Ask::Play),
            PlayerAction::Pause => player::ask(Ask::Pause),
            PlayerAction::Next => player::ask(Ask::Next),
            PlayerAction::Previous => player::ask(Ask::Previous),
        }
    }
}
