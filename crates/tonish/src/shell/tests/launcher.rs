use std::sync::{Mutex, MutexGuard};

use engine::Key;

use super::*;
use crate::widgets::{brightness, launcher};

/// The launcher's state is the process's, so these tests, which open it,
/// would type into each other's field if they ran side by side.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The shipped settings with the launcher at the bar's start.
const LAUNCHER: &str = "return { widgets = { left = { \"launcher\", \"os\" } } }";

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
    assert!(!shell.popup_grab(), "opened from a key");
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
    assert!(!shell.popup_grab(), "opened from a key");
    typing(&mut shell, "hud");
    shell.key(Key::Enter);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert!(shell.to_reshape());
    assert_eq!(figures(&mut shell), !shown);
}

#[test]
fn a_command_sets_a_setting_as_the_settings_do() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    shell.message("vim");
    typing(&mut shell, "bar left");
    shell.key(Key::Enter);
    let bar = shell.monitors[&OutputId(1)].config.bar.orientation;
    assert_eq!(bar, crate::panel::Orientation::Vertical);
}

/// The command line offers a switch to each profile but the one active as
/// it opens, which Tab completes alone, and Enter switches.
#[test]
fn there_is_a_command_for_each_profile_but_the_active_one() {
    let _alone = alone();
    let saved = Saved::new("profile-command", LAUNCHER);
    saved.put("profiles/Work.luau", "return { bar = { thickness = 30 } }");
    let mut shell = saved.shell_with_profiles();
    let complete = |shell: &mut Shell| {
        shell.message("vim");
        typing(shell, "profile ");
        shell.key(Key::Tab);
        shell.message("launcher").text
    };
    assert_eq!(complete(&mut shell), ":profile Work");
    shell.key(Key::Enter);
    assert_eq!(shell.message("profile").text, "Work (active)\nDefault");
    let bar = shell.monitors[&OutputId(1)].config.bar.thickness;
    assert_eq!(bar, 30.0);
    assert_eq!(complete(&mut shell), ":profile Default");
}

/// Used from the keyboard, it stays wherever the pointer goes, until it is
/// closed.
#[test]
fn a_panel_opened_from_a_key_never_closes_by_itself() {
    let _alone = alone();
    let text = "return { widgets = { left = { \"launcher\" } }, panel = { close_after = 100 } }";
    let mut shell = shell_on_dp1(text);
    assert_eq!(shell.message("launcher open").text, "ok");
    play(&mut shell, 1.0);
    shell.moved(POPUP, (960.0, 900.0));
    shell.left(POPUP);
    std::thread::sleep(std::time::Duration::from_millis(150));
    shell.to_redraw();
    assert!(!shell.popup.as_ref().unwrap().closing());
    shell.key(Key::Escape);
}

/// In the middle of the monitor, as a right-click opens them, `about` on
/// their About page.
#[test]
fn the_launcher_s_settings_open_in_the_middle() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    let mut right_click = shell_on_dp1(LAUNCHER);
    right_click.pressed(bar(), (800.0, 20.0), Button::Right);
    play(&mut right_click, 1.0);
    for (command, about) in [("settings", false), ("about", true)] {
        shell.message("vim");
        typing(&mut shell, command);
        shell.key(Key::Enter);
        assert_eq!(shell.content, Content::Settings, "{command}");
        play(&mut shell, 1.0);
        assert!(shell.popup.as_ref().unwrap().is_modal(), "{command}");
        assert_eq!(card_rect(&shell), card_rect(&right_click), "{command}");
        assert_eq!(shell.settings.live(), about, "{command}");
        shell.key(Key::Escape);
        play(&mut shell, 2.0);
    }
}

/// On the monitor the command line was on, though the focus has moved
/// since, from the middle of its bar, which holds no brightness widget.
#[test]
fn the_command_line_s_brightness_opens_its_panel_on_the_launcher_s_monitor() {
    let _alone = alone();
    let mut shell = Shell::new(LAUNCHER.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    hyprland("DP-3", &[]);
    assert_eq!(shell.message("vim").text, "ok");
    typing(&mut shell, "brightness");
    hyprland("DP-1", &[]);
    shell.key(Key::Enter);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert!(shell.shows(Content::Widget(brightness::NAME)));
    assert!(shell.popups().iter().all(|p| p.parent.0 == DP3));
    assert!(!shell.popup_grab(), "opened from a key");
}

/// On a bar along the top, the field takes its room on the bar as it
/// opens, on its own monitor's bar alone: the widget after it moves along
/// by as far as the field is longer than the glass, twice as far as the
/// launcher's middle, and back once it has closed.
#[test]
fn the_open_field_moves_the_widgets_after_it_out_of_its_way() {
    let _alone = alone();
    let mut shell = Shell::new(LAUNCHER.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    let along =
        |shell: &Shell, id: OutputId, name: &str| shell.widget_on(id, name).unwrap().middle.0;
    let shut = |shell: &Shell, id| [along(shell, id, "launcher"), along(shell, id, "os")];
    let [launcher, os] = shut(&shell, DP1);
    let other = shut(&shell, DP3);
    assert_eq!(shell.message("launcher open").text, "ok");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let pushed = along(&shell, DP1, "os") - os;
    let width = shell.monitors[&DP1].config.launcher.width;
    assert!(
        pushed > width / 2.0 && pushed < width,
        "{pushed} of {width}"
    );
    let grown = along(&shell, DP1, "launcher") - launcher;
    assert!((pushed - 2.0 * grown).abs() < 0.01, "{pushed}, {grown}");
    assert_eq!(shut(&shell, DP3), other, "the other monitor's bar");
    shell.key(Key::Escape);
    std::thread::sleep(std::time::Duration::from_millis(250));
    assert_eq!(shut(&shell, DP1), [launcher, os]);
}

/// Its field opens on the bar, and its list folds into the bar, in ways
/// of their own, so that neither the clock's panel goes to it nor it to
/// the clock's: one card folds while the other grows.
#[test]
fn the_launcher_never_moves() {
    let _alone = alone();
    let mut shell = shell_on_dp1("return { widgets = { left = { \"launcher\", \"clock\" } } }");
    let folding = |shell: &Shell, id| {
        let o = shell.others.iter().find(|o| o.card.id() == id);
        o.is_some_and(|o| o.card.closing())
    };
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    let clock = shell.popup.as_ref().unwrap().id();
    click_on_bar(&mut shell, launcher::NAME);
    assert_eq!(shell.content, Content::Widget(launcher::NAME));
    assert!(folding(&shell, clock));
    play(&mut shell, 1.5);
    let field = shell.popup.as_ref().unwrap().id();
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert!(folding(&shell, field));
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
