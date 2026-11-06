use engine::Key;

use super::*;
use crate::widgets::launcher;

/// The shipped settings with the launcher at the bar's start.
const LAUNCHER: &str = "return { widgets = { left = { \"launcher\", \"logo\" } } }";

fn typing(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

#[test]
fn the_launcher_answers_to_a_widget_s_actions_and_opens_ready_to_type() {
    let mut shell = shell_on_dp1(LAUNCHER);
    assert_eq!(shell.message("launcher").text, "closed");
    assert_eq!(shell.message("launcher toggle").text, "opened");
    assert_eq!(shell.message("launcher").text, "open");
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    assert!(!shell.popup_grab(), "no press for a grab to name");
    typing(&mut shell, "fi");
    assert_eq!(shell.message("launcher").text, "fi");
    assert_eq!(shell.message("launcher toggle").text, "closed");
    // Escape closes it too, as any card.
    shell.message("launcher open");
    shell.key(Key::Escape);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
}
