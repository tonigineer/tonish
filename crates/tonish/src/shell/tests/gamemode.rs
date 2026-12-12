//! The game mode's widget, its message, its part of the settings, and what
//! it does: Do not disturb, staying awake, the user's commands, tonish's
//! own motion, and the looks of the tests' stand-in for Hyprland. The tests
//! reach no power-profiles-daemon, whose stand-in holds a mode only where a
//! test has it hold.

use engine::Key;

use super::*;
use crate::hyprland::{Answering, Value};
use crate::testing::until;
use crate::widgets::gamemode::NAME;
use crate::widgets::powermode;
use crate::{gamemode, gamemoded};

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

/// As GameMode's thread hears of the games: the shell hands them to the
/// game mode and turns it at its next step after the nudge, with Do not
/// disturb and staying awake, and turns all three off as the last game
/// ends.
#[test]
fn a_game_turns_it_on_at_the_next_step_and_its_end_off() {
    let mut shell = shell_on_dp1(SHIPPED);
    gamemoded::pretend_games(1, vec!["Cyberpunk2077".into()]);
    assert!(!gamemode::on(), "until the step");
    shell.to_redraw();
    assert_eq!(gamemode::by(), Some(gamemode::By::Games));
    assert!(quiet() && shell.awake());
    gamemoded::pretend_games(0, Vec::new());
    shell.to_redraw();
    assert!(!gamemode::on());
    assert!(!quiet() && !shell.awake());
}

/// While its games turn the game mode on, by the first monitor's
/// settings, and otherwise while a panel that switches the power mode
/// shows, whose governor GameMode sets.
#[test]
fn gamemoded_is_followed_while_its_games_or_the_power_mode_s_panel_want_it() {
    powermode::stand_in();
    let mut shell = shell_on_dp1(SHIPPED);
    shell.to_redraw();
    assert!(gamemoded::followed(), "for its games");
    let mut shell = shell_on_dp1("return { gamemode = { games = false } }");
    shell.to_redraw();
    assert!(!gamemoded::followed());
    assert_eq!(shell.message("powermode open").text, "ok");
    shell.to_redraw();
    assert!(gamemoded::followed(), "for the panel");
    play(&mut shell, 1.0);
    shell.message("powermode close");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(!gamemoded::followed());
}

/// Turned off under GameMode's performance governor, the hold parts until
/// GameMode signals with the governor back, which it does with the count
/// unchanged where it read 0 before: GameMode is followed for it, even with
/// `gamemode.games` off, and a signal while the governor still pins the
/// mode changes nothing.
#[test]
fn a_hold_parted_with_goes_at_gamemode_s_signal_with_the_governor_back() {
    powermode::stand_in();
    powermode::stand_in_holds();
    let mut shell = shell_on_dp1("return { gamemode = { games = false } }");
    shell.to_redraw();
    powermode::stand_in_game();
    assert_eq!(shell.message("gamemode on").text, "ok");
    assert!(!gamemoded::followed());
    assert_eq!(shell.message("gamemode off").text, "ok");
    assert!(gamemoded::followed(), "for the governor's return");
    gamemoded::pretend_signal();
    shell.to_redraw();
    assert!(powermode::released().is_empty(), "the governor pins");
    powermode::stand_in_governor_back();
    gamemoded::pretend_signal();
    shell.to_redraw();
    assert_eq!(powermode::released(), vec![7]);
    assert!(!gamemoded::followed());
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

/// Hyprland read its settings again, which set its looks back to its
/// config's: the shell's next step after the event sets the game mode's
/// over them again, and the reload's are the ones put back.
#[test]
fn a_reload_of_hyprland_while_on_sets_the_looks_again() {
    hyprland::stand_in(Desktop::sample());
    let hyprland = Answering::new(false, &[("decoration:rounding", Value::Int(10))]);
    let mut shell = shell_on_dp1(SHIPPED);
    shell.message("gamemode on");
    let rounding = || hyprland.option("decoration:rounding");
    assert!(until(|| rounding() == Some(Value::Int(0))));
    hyprland.set("decoration:rounding", Value::Int(20));
    crate::hyprland::post("configreloaded>>");
    shell.to_redraw();
    assert!(until(|| rounding() == Some(Value::Int(0))));
    shell.message("gamemode off");
    assert!(until(|| rounding() == Some(Value::Int(20))));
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

// ── tonish's animations ──────────────────────────────────────────────────────

/// The card on DP-1 stepped by `dt` seconds, as a frame that long after the
/// last steps it.
fn stepped(shell: &mut Shell, dt: f32) -> &liquid::Card {
    let card = shell.popup.as_mut().expect("a card is open");
    card.step(dt);
    card
}

/// With the clock alone in the middle of the bar, its panel opening from a
/// click on it while the game mode is `on`, whose settings are `fields`.
fn opening_with(fields: &str, on: bool) -> Shell {
    let mut shell = shell_on_dp1(&clock_and(fields));
    if on {
        shell.message("gamemode on");
    }
    let (bar, at) = (panel_on(&mut shell), clock(&mut shell));
    shell.pressed(bar, at, Button::Left);
    shell
}

/// As the game mode ships, and what the card holds with it.
#[test]
fn a_card_opens_at_once_while_the_game_mode_has_animations_off() {
    let mut shell = opening_with("", true);
    let card = stepped(&mut shell, 0.001);
    assert_eq!((card.pose().grow, card.pose().shown), (1.0, 1.0));
    assert!(!card.moving(), "{:?}", card.pose());
}

/// Opened before the turn, it folds as the game mode plays it from then
/// on.
#[test]
fn a_card_folds_with_the_game_mode_s_motion_once_it_turns_on() {
    let mut shell = panel_opened();
    shell.message("gamemode on");
    shell.key(POPUP, Key::Escape);
    assert!(stepped(&mut shell, 0.001).gone());
}

/// Out at once while it was on, a card folds as set once it ends, and one
/// opened after it opens as set.
#[test]
fn the_motion_goes_back_as_the_game_mode_ends() {
    let mut shell = opening_with("", true);
    stepped(&mut shell, 0.001);
    shell.message("gamemode off");
    shell.key(POPUP, Key::Escape);
    let card = stepped(&mut shell, 0.001);
    assert!(card.moving() && card.pose().grow > 0.9, "{:?}", card.pose());
    let mut shell = opening_with("", false);
    let card = stepped(&mut shell, 0.001);
    assert!(card.moving() && card.pose().grow < 0.1, "{:?}", card.pose());
}

/// Each card takes steps as many times shorter as it plays faster, as in
/// `faster_plays_the_same_motion_in_less_time`, so that the motions differ
/// and the steps' error doesn't: the faster one grows as far in a quarter
/// of the time.
#[test]
fn faster_plays_at_the_game_mode_s_speed() {
    let fields = "gamemode = { animations = Animations.Faster, speed = 4 }";
    let mut shell = opening_with(fields, false);
    let set: Vec<f32> = (0..400)
        .map(|_| stepped(&mut shell, 0.001).pose().grow)
        .collect();
    let mut shell = opening_with(fields, true);
    for (i, set) in set.into_iter().enumerate() {
        let faster = stepped(&mut shell, 0.00025).pose().grow;
        assert!((faster - set).abs() < 1e-3, "step {i}: {faster} for {set}");
    }
}

/// As a saved file changes it while the game mode is on, the card open
/// already plays at the new speed.
#[test]
fn a_change_of_speed_while_on_applies_to_open_cards() {
    let faster = |speed: f32| {
        clock_and(&format!(
            "gamemode = {{ animations = Animations.Faster, speed = {speed} }}"
        ))
    };
    let saved = Saved::new("gamemode-speed", &faster(2.0));
    let mut shell = saved.shell();
    shell.message("gamemode on");
    let (bar, at) = (panel_on(&mut shell), clock(&mut shell));
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let shipped = Config::default().animation;
    assert_eq!(shell.popup.as_ref().unwrap().anim, shipped.faster(2.0));
    saved.save(&mut shell, &faster(4.0));
    assert_eq!(shell.popup.as_ref().unwrap().anim, shipped.faster(4.0));
}
