//! The power menu on the shell's popup: the frames its motion and its
//! countdown keep coming, its grab, its closing when idle, and the command
//! line's rows of the entries logind leaves out, crossed out. Its springs
//! follow the clock rather than the frames' times, so these tests draw as
//! the time passes.

use std::time::Duration;

use engine::Key;

use super::*;
use crate::testing::until;
use crate::widgets::power;

/// The menu on the bar, with Lock through a command that does nothing, so
/// that no test locks the screen it runs on.
const POWER: &str = r#"return { widgets = { right = { "power", "clock" } },
    power = { lock = "true", logout = "true" } }"#;

/// As [`POWER`], with the menu closing once idle for `seconds`, and the
/// settings' other `fields`.
fn idle_after(seconds: f32, fields: &str) -> String {
    format!(
        r#"return {{ widgets = {{ right = {{ "power", "clock" }} }},
            power = {{ lock = "true", logout = "true", idle = {seconds} }}, {fields} }}"#
    )
}

/// Draws the popup at the time now until it asks for no more frames, and
/// says whether it came to rest.
fn rests(shell: &mut Shell) -> bool {
    until(|| {
        play(shell, 0.0);
        !shell.animating(POPUP)
    })
}

#[test]
fn the_power_menu_is_drawn_at_every_frame_while_it_moves_or_counts_down() {
    let mut shell = shell_on_dp1(POWER);
    assert_eq!(shell.message("power open").text, "ok");
    play(&mut shell, 0.0);
    assert!(shell.animating(POPUP), "its rows rise");
    assert!(rests(&mut shell), "in their places");
    shell.key(POPUP, Key::Char('L'));
    assert!(shell.animating(POPUP), "counting");
    shell.key(POPUP, Key::Escape);
    assert!(rests(&mut shell), "stopped");
}

/// As the power menu's switch turns it, which the engine asks after every
/// batch of events; the power symbol draws again, with its cup or without.
#[test]
fn awake_toggles_and_prints_its_state() {
    let mut shell = shell_on_dp1(POWER);
    let _ = shell.to_redraw();
    assert_eq!(shell.message("awake").text, "off");
    assert!(!shell.awake());
    assert_eq!(shell.message("awake toggle").text, "on");
    assert!(shell.awake());
    assert!(redraws(&mut shell, bar()), "with its cup");
    assert_eq!(shell.message("awake show").text, "on");
    assert_eq!(shell.message("awake off").text, "ok");
    assert!(!shell.awake());
    assert!(redraws(&mut shell, bar()), "without");
    assert_eq!(shell.message("awake on").text, "ok");
    assert_eq!(shell.message("awake on").text, "ok");
    assert_eq!(shell.message("awake toggle").text, "off");
}

// ── The grab ─────────────────────────────────────────────────────────────────

/// Opened from a key, as by a binding to `tonish msg power toggle`, so
/// that a click outside closes it, as it closes one a click opened.
#[test]
fn the_power_menu_a_message_opened_takes_the_grab() {
    let mut shell = shell_on_dp1(POWER);
    assert_eq!(shell.message("power open").text, "ok");
    assert!(shell.popup().is_some_and(|p| p.grab));
    assert!(shell.popup_grab());
    shell.popup_dismissed();
    assert!(!shell.shows(Content::Widget(power::NAME)));
}

// ── Closing when idle ────────────────────────────────────────────────────────

/// The menu opened by message, closing once idle for 100 ms.
fn opened_by_message() -> Shell {
    let mut shell = shell_on_dp1(&idle_after(0.1, ""));
    assert_eq!(shell.message("power open").text, "ok");
    shell
}

/// With settings `source`, the power menu opened by a click on its widget,
/// with the bar's surface and the widget's middle on it.
fn opened_by_click(source: &str) -> (Shell, On, (f32, f32)) {
    let mut shell = shell_on_dp1(source);
    let on = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, power::NAME);
    shell.pressed(on, at, Button::Left);
    shell.released(on, at, Button::Left);
    assert!(shell.shows(Content::Widget(power::NAME)));
    (shell, on, at)
}

/// The middle of the menu's card, on the popup.
fn on_menu(shell: &Shell) -> (f32, f32) {
    let (x0, y0, x1, y1) = card_rect(shell);
    ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
}

fn open(shell: &Shell) -> bool {
    shell.shows(Content::Widget(power::NAME))
}

#[test]
fn the_menu_closes_once_idle_without_a_key_or_the_pointer() {
    let mut shell = opened_by_message();
    shell.to_redraw();
    assert!(open(&shell));
    past_100_ms(&mut shell);
    assert!(!open(&shell));
}

#[test]
fn a_key_starts_the_idle_time_again() {
    let mut shell = opened_by_message();
    let opened = shell.power_due().unwrap();
    std::thread::sleep(Duration::from_millis(50));
    shell.key(POPUP, Key::Down);
    let keyed = shell.power_due().unwrap();
    assert!(keyed >= opened + Duration::from_millis(50));
    past_100_ms(&mut shell);
    assert!(!open(&shell));
}

/// So that an entry never goes from under a pointer reading it.
#[test]
fn the_pointer_resting_on_the_menu_holds_it_open() {
    let mut shell = opened_by_message();
    play(&mut shell, 0.5);
    let at = on_menu(&shell);
    shell.moved(POPUP, at);
    past_100_ms(&mut shell);
    assert!(open(&shell));
    // A key with the pointer on it holds it too.
    shell.key(POPUP, Key::Down);
    past_100_ms(&mut shell);
    assert!(open(&shell));
}

#[test]
fn the_pointer_leaving_the_menu_starts_the_idle_time() {
    let mut shell = opened_by_message();
    play(&mut shell, 0.5);
    let at = on_menu(&shell);
    shell.moved(POPUP, at);
    past_100_ms(&mut shell);
    shell.left(POPUP);
    shell.to_redraw();
    assert!(open(&shell), "from its leaving");
    past_100_ms(&mut shell);
    assert!(!open(&shell));
    // Off the card on the popup counts as leaving too.
    let mut shell = opened_by_message();
    play(&mut shell, 0.5);
    shell.moved(POPUP, at);
    past_100_ms(&mut shell);
    shell.moved(POPUP, (100.0, 500.0));
    past_100_ms(&mut shell);
    assert!(!open(&shell));
}

/// Opened from a key, the menu hangs from wherever the message puts it,
/// not from its widget: the pointer on the bar is not at the menu, on the
/// bar's own surface as sway sends it or on the popup as Hyprland does
/// during a grab.
#[test]
fn the_pointer_on_its_bar_is_not_on_the_menu() {
    let (mut shell, on, at) = opened_by_click(&idle_after(0.1, ""));
    shell.moved(on, at);
    past_100_ms(&mut shell);
    assert!(!open(&shell));
    let (mut shell, on, at) = opened_by_click(&idle_after(0.1, ""));
    shell.left(on);
    let at = on_popup(&mut shell, at);
    shell.moved(POPUP, at);
    past_100_ms(&mut shell);
    assert!(!open(&shell));
}

/// For Escape to stop it, whose key then starts the idle time again.
#[test]
fn a_countdown_holds_the_menu_open_past_the_idle_time() {
    let mut shell = opened_by_message();
    shell.key(POPUP, Key::Char('L'));
    past_100_ms(&mut shell);
    assert!(open(&shell));
    shell.key(POPUP, Key::Escape);
    shell.to_redraw();
    assert!(open(&shell), "stopped");
    past_100_ms(&mut shell);
    assert!(!open(&shell));
}

#[test]
fn an_idle_time_of_0_keeps_the_menu_open() {
    let mut shell = shell_on_dp1(&idle_after(0.0, ""));
    shell.message("power open");
    assert_eq!(shell.power_due(), None);
    past_100_ms(&mut shell);
    assert!(open(&shell));
}

/// Two timers on one card would race: the idle time alone closes it, and
/// at 0 nothing does.
#[test]
fn panel_close_after_leaves_the_power_menu_alone() {
    let (mut shell, _, _) = opened_by_click(&idle_after(0.0, "panel = { close_after = 0.05 }"));
    assert_eq!(shell.close_after(), None);
    play(&mut shell, 0.5);
    let at = on_menu(&shell);
    shell.moved(POPUP, at);
    shell.moved(POPUP, (100.0, 500.0));
    past_100_ms(&mut shell);
    assert!(open(&shell));
}

/// With the power widget alone on the bar, nothing else wakes tonish.
/// Pointer motion on the menu sets no timer.
#[test]
fn the_menu_wakes_tonish_at_its_idle_end_and_not_while_the_pointer_is_on_it() {
    let mut shell = shell_on_dp1(
        r#"return { widgets = { left = {}, center = {}, right = { "power" } },
            power = { idle = 0.1 } }"#,
    );
    shell.message("power open");
    shell.to_redraw();
    let due = shell.power_due();
    assert!(due.is_some());
    assert_eq!(shell.wake(), due);
    play(&mut shell, 0.5);
    let at = on_menu(&shell);
    shell.moved(POPUP, at);
    assert_eq!(shell.wake(), None);
    shell.moved(POPUP, (at.0 + 10.0, at.1));
    assert_eq!(shell.wake(), None);
    shell.left(POPUP);
    assert!(shell.wake() > due);
}

/// On the command line, with why; Lock and Log out, which logind isn't
/// asked about, never.
#[test]
fn the_entries_logind_leaves_out_are_crossed() {
    assert!(
        crate::shell::power::barred().is_empty(),
        "before it answers"
    );
    power::stand_in_logind(vec![power::Entry::Hibernate, power::Entry::Firmware]);
    let why = "This machine can't do it, logind says".to_owned();
    assert_eq!(
        crate::shell::power::barred(),
        [
            ("power hibernate".to_owned(), why.clone()),
            ("power firmware".to_owned(), why),
        ]
    );
}
