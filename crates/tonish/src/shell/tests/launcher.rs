use std::sync::{Mutex, MutexGuard};

use engine::Key;

use super::*;
use crate::widgets::launcher;

/// The launcher's state is the process's, so these tests, which open it,
/// would type into each other's field if they ran side by side.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The shipped settings with the launcher at the bar's start.
const LAUNCHER: &str = "return { widgets = { left = { \"launcher\", \"logo\" } } }";

fn typing(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

#[test]
fn the_launcher_answers_to_a_widget_s_actions_and_opens_ready_to_type() {
    let _alone = alone();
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

#[test]
fn vim_opens_the_command_line_whose_command_the_shell_carries_out() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    let shown = figures(&mut shell);
    assert_eq!(shell.message("vim").text, "ok");
    assert_eq!(shell.message("launcher").text, ":");
    typing(&mut shell, "hud");
    shell.key(Key::Enter);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert!(shell.to_reshape());
    assert_eq!(figures(&mut shell), !shown);
}

#[test]
fn a_command_sets_a_setting_as_the_settings_panel_does() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    shell.message("vim");
    typing(&mut shell, "bar left");
    shell.key(Key::Enter);
    let bar = shell.monitors[&OutputId(1)].config.bar.orientation;
    assert_eq!(bar, crate::panel::Orientation::Vertical);
}

#[test]
fn vim_says_what_keeps_it_from_opening() {
    let _alone = alone();
    let mut shell = shell_on_dp1(SHIPPED);
    let reply = shell.message("vim").text;
    assert_eq!(reply, "error: there is no launcher on the bar");
    let off = "return { widgets = { left = { \"launcher\" } }, launcher = { command = { enabled = false } } }";
    let mut shell = shell_on_dp1(off);
    let reply = shell.message("vim").text;
    assert_eq!(
        reply,
        "error: the command line is off in the launcher's settings"
    );
}
