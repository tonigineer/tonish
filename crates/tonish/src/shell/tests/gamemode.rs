//! The game mode's widget, its message, its part of the settings, and what
//! the shell does with it: Do not disturb, staying awake, the user's
//! commands, and Hyprland's looks, of the tests' stand-in. The tests reach
//! no power-profiles-daemon, which never holds a mode for them.

use super::*;
use crate::gamemode;
use crate::hyprland::{Answering, Value};
use crate::testing::until;
use crate::widgets::gamemode::NAME;

/// The widget at the bar's end, before the clock.
const GAMEMODE: &str = r#"return { widgets = { right = { "gamemode", "clock" } } }"#;

/// Whether Do not disturb is on.
fn quiet() -> bool {
    crate::widgets::notifications::dnd(&jiff::Zoned::now()).is_some()
}

/// What `gamemode on` answers without the daemon to hold the mode.
const UNHELD: &str = "on, but the power mode couldn't be held: the tests reach no system bus";

/// The settings' window open on the game mode's part, in a window `LARGE`
/// large and drawn there.
fn settings_at_the_game_mode(saved: &Saved) -> Shell {
    let mut shell = saved.shell();
    shell.message("settings open");
    shell.settings.show("gamemode.dnd", LARGE);
    draw_window(&mut shell, LARGE);
    shell
}

const LARGE: (f32, f32) = (1600.0, 900.0);

/// It has no panel: the left button turns it, and draws it again in the
/// accent.
#[test]
fn a_click_turns_it_on_and_off() {
    let mut shell = shell_on_dp1(GAMEMODE);
    let bar = panel_on(&mut shell);
    shell.to_redraw();
    click_on_bar(&mut shell, NAME);
    assert!(gamemode::on());
    assert_eq!(shell.message("gamemode").text, "on");
    assert!(redraws(&mut shell, bar), "in the accent");
    assert!(shell.popup().is_none());
    click_on_bar(&mut shell, NAME);
    assert!(!gamemode::on());
    assert!(redraws(&mut shell, bar), "faint");
}

#[test]
fn a_right_click_opens_the_settings_at_the_game_mode() {
    let mut shell = shell_on_dp1(GAMEMODE);
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, NAME);
    shell.pressed(bar, at, Button::Right);
    shell.released(bar, at, Button::Right);
    assert!(shell.window().is_some());
    assert_eq!(shell.settings.showing(), ("Power", "Game Mode"));
    assert!(!gamemode::on());
}

/// Each as its setting says, and turned off again as it ends.
#[test]
fn dnd_and_awake_follow_their_settings() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("gamemode on").text, UNHELD);
    assert!(quiet() && shell.awake());
    assert_eq!(shell.message("gamemode off").text, "ok");
    assert!(!quiet() && !shell.awake());
    let mut shell = shell_on_dp1("return { gamemode = { dnd = false, awake = false } }");
    assert_eq!(shell.message("gamemode toggle").text, UNHELD);
    assert!(gamemode::on());
    assert!(!quiet() && !shell.awake());
}

/// As GameMode's thread tells of the games: the shell turns the game mode
/// at its next step after the nudge, with Do not disturb and staying
/// awake, and turns all three off as the last game ends.
#[test]
fn a_game_turns_it_on_at_the_next_step_and_its_end_off() {
    let mut shell = shell_on_dp1(SHIPPED);
    gamemode::games(Some(1), vec!["Cyberpunk2077".into()]);
    assert!(!gamemode::on(), "until the step");
    shell.to_redraw();
    assert_eq!(gamemode::by(), Some(gamemode::By::Games));
    assert!(quiet() && shell.awake());
    gamemode::games(Some(0), Vec::new());
    shell.to_redraw();
    assert!(!gamemode::on());
    assert!(!quiet() && !shell.awake());
}

/// As a saved file changes it, while the game mode is on: staying awake
/// ends at once, and the rest stays as it is.
#[test]
fn staying_awake_follows_its_setting_at_once_while_on() {
    let saved = Saved::new("gamemode-awake", SHIPPED);
    let mut shell = saved.shell();
    shell.message("gamemode on");
    assert!(shell.awake());
    saved.save(&mut shell, "return { gamemode = { awake = false } }");
    assert!(!shell.awake(), "at once");
    assert!(gamemode::on() && quiet());
    saved.save(&mut shell, SHIPPED);
    assert!(shell.awake());
}

/// As the window writes it, while the game mode is on: Do not disturb
/// ends at once, and the rest stays as it is.
#[test]
fn a_game_mode_setting_applies_at_once_while_on() {
    let saved = Saved::new("gamemode-setting", config::DEFAULT);
    let mut shell = settings_at_the_game_mode(&saved);
    shell.message("gamemode on");
    assert!(quiet());
    let dnd = (shell.settings).toggle_on("gamemode.dnd", window_box(LARGE));
    shell.pressed(WINDOW, dnd, Button::Left);
    let config = &shell.monitor(OutputId(1)).unwrap().config;
    assert!(!config.gamemode.dnd);
    assert!(!quiet(), "at once");
    assert!(gamemode::on() && shell.awake());
}

/// It holds while tonish runs, as the message turns it, and goes to no
/// file.
#[test]
fn the_settings_switch_turns_it_on_and_off() {
    let saved = Saved::new("gamemode-switch", config::DEFAULT);
    let mut shell = settings_at_the_game_mode(&saved);
    let switch = (shell.settings).toggle_on("session.gamemode", window_box(LARGE));
    shell.pressed(WINDOW, switch, Button::Left);
    assert!(gamemode::on() && quiet());
    assert!(shell.changes.is_empty());
    shell.pressed(WINDOW, switch, Button::Left);
    assert!(!gamemode::on() && !quiet());
}

/// After a profile of the user's Hyprland config set its own rounding,
/// which Hyprland tells nothing of: the game mode's is set again, and the
/// profile's is the one put back.
#[test]
fn reapply_sets_the_game_values_again_over_hyprland_s_new_ones() {
    hyprland::stand_in(Desktop::sample());
    let hyprland = Answering::new(
        false,
        &[
            ("general:border_size", Value::Int(2)),
            ("decoration:rounding", Value::Int(10)),
        ],
    );
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("gamemode reapply").text, "ok");
    shell.message("gamemode on");
    let rounding = || hyprland.option("decoration:rounding");
    assert!(until(|| rounding() == Some(Value::Int(0))));
    hyprland.set("decoration:rounding", Value::Int(20));
    assert_eq!(shell.message("gamemode reapply").text, "ok");
    assert!(until(|| rounding() == Some(Value::Int(0))));
    shell.message("gamemode off");
    assert!(until(|| rounding() == Some(Value::Int(20))));
    assert_eq!(hyprland.option("general:border_size"), Some(Value::Int(2)));
}

/// Each in a process group of its own, which a terminal's hang-up of
/// tonish's job leaves alone, as the launcher starts commands.
#[test]
fn the_commands_run_outside_the_process_group() {
    let folder = Folder::new("gamemode-commands");
    let stat = |name: &str| folder.path().join(name);
    let line = |name: &str| format!("cat /proc/$$/stat > {}", stat(name).display());
    let source = format!(
        r#"return {{ gamemode = {{ on_command = "{}", off_command = "{}" }} }}"#,
        line("on"),
        line("off"),
    );
    let mut shell = shell_on_dp1(&source);
    shell.message("gamemode on");
    shell.message("gamemode off");
    for name in ["on", "off"] {
        let read = || fs::read_to_string(stat(name)).unwrap_or_default();
        assert!(until(|| read().ends_with('\n')), "{name}");
        // pid (comm) state ppid pgrp …
        let text = read();
        let pid = text.split(' ').next().unwrap();
        let (_, after) = text.rsplit_once(") ").unwrap();
        let group = after.split(' ').nth(2).unwrap();
        assert_eq!(group, pid, "{name}");
    }
}
