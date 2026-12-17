//! The NZXT widget's panel and hover in the shell: the panel's button to
//! the settings, the hover following the devices as they are read, and
//! what the shell has the thread follow; and its messages, which run an
//! NZXT mode by hand, and whose power modes' words switch the power mode
//! or, during a game, run its NZXT mode on the cooler alone, with the
//! command line's rows of them crossed out. The devices are what a test
//! stands in for the thread, which never starts.

use super::*;
use crate::config::NzxtMode;
use crate::panel::Component;
use crate::shell::hover::HOVER;
use crate::widgets::nzxt::{self, Follow, KrakenState, NAME, Running, State, Want};
use crate::widgets::powermode::{self, Mode};

/// The widget at the bar's end, before the clock.
const NZXT: &str = r#"return { widgets = { right = { "nzxt", "clock" } } }"#;

/// A Kraken read at `liquid` °C, running the NZXT mode balanced names.
fn read_at(liquid: f32) -> State {
    State {
        looked: true,
        kraken: Some(KrakenState {
            name: "Kraken 2023 Elite",
            side: 640,
            status: Some(nzxt::status_at(liquid)),
        }),
        running: Some(Running {
            mode: NzxtMode::Normal,
            by: nzxt::By::PowerMode,
            power: Some(Mode::Balanced),
        }),
        ..State::default()
    }
}

/// On the monitor the panel opened on, at the NZXT part, where each mode's
/// preset is set.
#[test]
fn the_panel_s_button_opens_the_settings_at_the_nzxt_part() {
    powermode::stand_in();
    nzxt::stand_in(Some(read_at(30.0)));
    let mut shell = shell_on_dp1(NZXT);
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    assert!(shell.shows(Content::Widget(NAME)));
    let [p0, _] = shell.popup.as_ref().unwrap().rect();
    let m = &shell.monitors[&OutputId(1)];
    let widget = (m.panel(panel_surface_id()).unwrap().components.iter())
        .find_map(|c| match c {
            Component::Nzxt(n) => Some(n),
            _ => None,
        })
        .unwrap();
    let at = widget.settings_button(p0);
    shell.pressed(POPUP, (at.x, at.y), Button::Left);
    shell.released(POPUP, (at.x, at.y), Button::Left);
    assert!(shell.window().is_some());
    assert_eq!(shell.settings.showing(), ("System", "NZXT"));
    assert!(!shell.shows(Content::Widget(NAME)), "the panel folds");
}

/// The bar's panel, which the shipped settings and these hold first.
fn panel_surface_id() -> SurfaceId {
    SurfaceId(0)
}

/// As the thread reads the devices: drawn again and grown to what it says
/// now, still hanging from the bar's edge, rather than showing the readings
/// it opened with until it closes.
#[test]
fn the_hover_follows_the_readings_and_grows_to_them() {
    powermode::stand_in();
    nzxt::stand_in(None);
    let mut shell = shell_on_dp1(NZXT);
    let at = widget_on_bar(&mut shell, NAME);
    shell.moved(bar(), at);
    shell.resting.as_mut().unwrap().since = Instant::now() - HOVER;
    shell.to_redraw();
    assert_eq!(shell.content, Content::Hover(NAME));
    play(&mut shell, 1.0);
    let (_, top, _, bottom) = card_rect(&shell);
    nzxt::stand_in(Some(read_at(31.5)));
    shell.to_redraw();
    play(&mut shell, 1.0);
    let (_, top_now, _, bottom_now) = card_rect(&shell);
    assert_eq!(top_now, top, "hanging from the bar");
    assert!(bottom_now > bottom + 20.0, "{bottom} to {bottom_now}");
    let hover = (shell.monitors[&OutputId(1)].widget(panel_surface_id(), NAME))
        .and_then(|w| w.facts(&jiff::Zoned::now()))
        .unwrap();
    assert_eq!(hover.figures()[0], ("Liquid", "31.5 °C"));
}

// ── What the thread follows ──────────────────────────────────────────────────

/// What the thread follows by `monitor`'s settings.
fn follow(shell: &Shell, monitor: OutputId) -> Box<Follow> {
    let config = &shell.monitors[&monitor].config;
    Box::new(Follow {
        nzxt: config.nzxt.clone(),
        modes: config.powermode.nzxt,
    })
}

/// On DP-1 and DP-3, each with its own `nzxt.sample`, 3 and 4 seconds, and
/// the widget on DP-3's bar where `widget` says.
fn on_both(widget: bool) -> Shell {
    let right = if widget {
        r#"{ "nzxt", "clock" }"#
    } else {
        r#"{ "clock" }"#
    };
    let source = format!(
        r#"local three = monitor.name ~= "DP-3"
        return {{ nzxt = {{ sample = if three then 3 else 4 }},
            widgets = {{ right = if three then {{ "clock" }} else {right} }} }}"#
    );
    let mut shell = Shell::new(source);
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell
}

/// The devices are one per machine, which follow their presets from
/// tonish's start: by the first monitor's settings, as the game mode
/// follows them.
#[test]
fn without_the_widget_the_nzxt_thread_follows_the_first_monitor_s_presets() {
    let shell = on_both(false);
    let first = follow(&shell, DP1);
    assert_eq!(first.nzxt.sample, 3.0);
    assert_eq!(nzxt::wanted(), Want::Presets(first));
}

/// By the settings of the bar that holds it, whichever monitor that is.
#[test]
fn the_widget_on_a_bar_has_the_nzxt_thread_read() {
    let shell = on_both(true);
    let holding = follow(&shell, DP3);
    assert_eq!(holding.nzxt.sample, 4.0);
    assert_eq!(nzxt::wanted(), Want::Readings(holding));
}

/// Whose active mode picks the preset, with neither the power mode's
/// widget nor the NZXT one; a machine without a device doesn't follow the
/// daemon for it.
#[test]
fn a_device_found_has_the_power_mode_followed() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert!(!powermode::followed());
    nzxt::stand_in(Some(read_at(30.0)));
    shell.to_redraw();
    assert!(powermode::followed());
    nzxt::stand_in(None);
    shell.to_redraw();
    assert!(!powermode::followed(), "once it is gone");
}

/// For another program that drives the devices, the thread rests, which
/// hands the Kraken its liquid curves back.
#[test]
fn with_control_off_and_no_widget_nothing_wants_the_nzxt_devices() {
    shell_on_dp1("return { nzxt = { control = false } }");
    assert_eq!(nzxt::wanted(), Want::Nothing);
}

/// For the bar's readings, which the thread takes without writing.
#[test]
fn with_control_off_the_widget_still_has_the_thread_read() {
    let source = r#"return { nzxt = { control = false }, widgets = { right = { "nzxt" } } }"#;
    let shell = shell_on_dp1(source);
    let settings = follow(&shell, DP1);
    assert!(!settings.nzxt.control);
    assert_eq!(nzxt::wanted(), Want::Readings(settings));
}

/// After those listed, in the order chosen, those it holds already left
/// out, and kept in `changes.luau`; past the most it holds, refused, with
/// why.
#[test]
fn the_files_chosen_join_the_list_once() {
    let saved = Saved::new(
        "nzxt-chosen",
        r#"return { nzxt = { pictures = { "~/a.png" } } }"#,
    );
    let mut shell = saved.shell();
    let pictures = |shell: &Shell| {
        shell
            .monitor(OutputId(1))
            .unwrap()
            .config
            .nzxt
            .pictures
            .clone()
    };
    let files = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect();
    shell.write_chosen("nzxt.pictures", files(&["~/c.gif", "~/a.png", "~/b.png"]));
    assert_eq!(pictures(&shell), ["~/a.png", "~/c.gif", "~/b.png"]);
    let kept = fs::read_to_string(saved.path().with_file_name(changes::FILE)).unwrap();
    assert!(
        kept.contains(r#""~/a.png", "~/c.gif", "~/b.png""#),
        "{kept}"
    );
    shell.write_chosen("nzxt.pictures", files(&["~/c.gif"]));
    assert_eq!(pictures(&shell).len(), 3, "none new");
    let many = (0..62).map(|i| format!("~/{i}.png")).collect();
    shell.write_chosen("nzxt.pictures", many);
    assert_eq!(pictures(&shell).len(), 3, "none of them");
    let why = crate::chooser::failed("nzxt.pictures").unwrap();
    assert!(why.contains("65 pictures, more than the 64"), "{why}");
}

// ── The power modes ──────────────────────────────────────────────────────────

/// A power mode's name switches the power mode and prints the one set, as
/// the power mode's own messages do, and the panel's actions answer as any
/// widget's.
#[test]
fn nzxt_switches_the_power_mode_and_prints_it_with_the_widget_on_the_bar_or_not() {
    powermode::stand_in();
    nzxt::stand_in(Some(read_at(30.0)));
    for source in [NZXT, SHIPPED] {
        let mut shell = shell_on_dp1(source);
        shell.to_redraw();
        assert_eq!(shell.message("nzxt balanced").text, "balanced", "{source}");
        assert_eq!(shell.message("nzxt performance").text, "performance");
        assert_eq!(powermode::active(), Some(Mode::Performance));
        assert_eq!(shell.message("nzxt power-saver").text, "power-saver");
        assert_eq!(shell.message("powermode").text, "power-saver");
        assert_eq!(shell.message("nzxt toggle").text, "opened");
        assert!(shell.shows(Content::Widget(NAME)));
        assert_eq!(shell.message("nzxt close").text, "ok");
        assert!(!shell.shows(Content::Widget(NAME)));
    }
}

// ── The NZXT modes ───────────────────────────────────────────────────────────

/// The shell on DP-1 with `source`, the daemon at balanced and a Kraken
/// found.
fn cooling(source: &str) -> Shell {
    powermode::stand_in();
    let mut shell = shell_on_dp1(source);
    nzxt::stand_in(Some(read_at(40.0)));
    shell.to_redraw();
    shell
}

/// An NZXT mode run by hand, as a message names it.
fn picked(mode: NzxtMode) -> Option<Running> {
    Some(Running {
        mode,
        by: nzxt::By::User,
        power: None,
    })
}

/// Until the power mode switches, which the answer says, and GameMode is
/// followed for the governor's return, which ends it too; the mode already
/// running is answered alike and changes nothing.
#[test]
fn nzxt_quiet_runs_quiet_alone_and_leaves_the_power_mode() {
    let mut shell = cooling("return { gamemode = { games = false } }");
    assert!(!crate::gamemoded::followed());
    let quiet = "quiet for the cooler until the power mode switches";
    assert_eq!(shell.message("nzxt quiet").text, quiet);
    assert_eq!(nzxt::running(), picked(NzxtMode::Quiet));
    assert_eq!(powermode::active(), Some(Mode::Balanced), "as it was");
    assert!(crate::gamemoded::followed(), "for the governor's return");
    assert_eq!(shell.message("nzxt quiet").text, quiet);
    assert_eq!(nzxt::running(), picked(NzxtMode::Quiet));
    let full = "full for the cooler until the power mode switches";
    assert_eq!(shell.message("nzxt full").text, full);
    assert_eq!(nzxt::running(), picked(NzxtMode::Full));
    assert_eq!(shell.message("powermode performance").text, "performance");
    assert_eq!(nzxt::alone(), None, "the switch ends it");
    let named = nzxt::running().map(|r| (r.mode, r.by));
    assert_eq!(named, Some((NzxtMode::Full, nzxt::By::PowerMode)));
}

/// From the mode that runs, the power mode's choice or one picked, round
/// past full to quiet, the power mode staying as it is.
#[test]
fn nzxt_next_steps_from_the_running_nzxt_mode_round_to_quiet() {
    let mut shell = cooling(SHIPPED);
    for mode in [NzxtMode::Full, NzxtMode::Quiet, NzxtMode::Normal] {
        let answer = format!(
            "{} for the cooler until the power mode switches",
            mode.name()
        );
        assert_eq!(shell.message("nzxt next").text, answer);
        assert_eq!(nzxt::running(), picked(mode));
    }
    assert_eq!(powermode::active(), Some(Mode::Balanced));
}

/// A key bound to `nzxt performance` before the NZXT modes had names of
/// their own switches the power mode as it did, and the cooler runs what
/// that mode names, which needn't be the mode in its place. During a
/// game, where GameMode keeps the power mode from it, the cooler runs that
/// choice alone.
#[test]
fn the_old_words_still_switch_the_power_mode_and_the_cooler_follows_its_choice() {
    let source = "return { powermode = { nzxt = {
        power_saver = NzxtMode.Full, performance = NzxtMode.Quiet,
    } } }";
    let mut shell = cooling(source);
    assert_eq!(shell.message("nzxt performance").text, "performance");
    assert_eq!(powermode::active(), Some(Mode::Performance));
    let named = Running {
        mode: NzxtMode::Quiet,
        by: nzxt::By::PowerMode,
        power: Some(Mode::Performance),
    };
    assert_eq!(nzxt::running(), Some(named));
    powermode::stand_in_game();
    assert_eq!(shell.message("nzxt power-saver").text, alone_answer("full"));
    assert_eq!(nzxt::running(), picked(NzxtMode::Full));
    assert_eq!(powermode::active(), Some(Mode::Performance));
}

/// Which wins until it is off, and whose end would end a pick anyway:
/// nothing changes, and the answer says why.
#[test]
fn while_the_game_mode_runs_a_mode_message_is_refused_with_why() {
    let mut shell = cooling(SHIPPED);
    shell.message("gamemode on");
    let game = nzxt::running();
    assert_eq!(game.map(|r| r.by), Some(nzxt::By::GameMode));
    for line in ["nzxt quiet", "nzxt full", "nzxt next"] {
        let refused = "error: The game mode runs full until it is off";
        assert_eq!(shell.message(line).text, refused, "{line}");
        assert_eq!(nzxt::running(), game, "{line}");
    }
    assert_eq!(nzxt::alone(), None);
}

/// Where a mode would run nothing: without a cooler, or with the presets
/// off, as for another program.
#[test]
fn without_a_cooler_or_the_presets_a_mode_message_is_refused() {
    powermode::stand_in();
    let mut shell = shell_on_dp1(SHIPPED);
    shell.to_redraw();
    let none = "error: No NZXT cooler found";
    assert_eq!(shell.message("nzxt quiet").text, none);
    let mut shell = cooling("return { nzxt = { control = false } }");
    let off = "error: The presets are off, as nzxt.control has them";
    assert_eq!(shell.message("nzxt next").text, off);
    assert_eq!(nzxt::alone(), None);
}

/// During a game, as GameMode holds the CPU at performance through
/// intel_pstate: the Kraken found, with the presets on, and the daemon at
/// `active`.
fn gaming_at(active: Mode, source: &str) -> Shell {
    powermode::stand_in();
    let mut shell = shell_on_dp1(source);
    nzxt::stand_in(Some(read_at(40.0)));
    shell.to_redraw();
    if active != Mode::Balanced {
        let set = shell.message(&format!("powermode {}", active.name()));
        assert_eq!(set.text, active.name());
    }
    powermode::stand_in_game();
    assert!(nzxt::runs_presets());
    shell
}

/// What a message to the NZXT says of an NZXT mode the cooler runs alone.
fn alone_answer(mode: &str) -> String {
    format!("{mode} for the cooler; the CPU stays at performance while GameMode holds it")
}

/// Where GameMode keeps the power mode from it, the cooler runs the mode's
/// preset while the CPU stays at performance, which the power mode's own
/// message still refuses.
#[test]
fn during_a_game_a_locked_mode_switches_the_cooler_alone() {
    let mut shell = gaming_at(Mode::Balanced, SHIPPED);
    let by_user = |mode| Running {
        mode,
        by: nzxt::By::User,
        power: None,
    };
    assert_eq!(
        shell.message("nzxt power-saver").text,
        alone_answer("quiet")
    );
    assert_eq!(nzxt::running(), Some(by_user(NzxtMode::Quiet)));
    assert_eq!(
        powermode::active(),
        Some(Mode::Balanced),
        "the CPU's as it was"
    );
    assert_eq!(
        shell.message("powermode power-saver").text,
        "error: power-saver can't be set: GameMode holds performance"
    );
    assert_eq!(nzxt::running(), Some(by_user(NzxtMode::Quiet)));
    assert_eq!(shell.message("nzxt balanced").text, alone_answer("normal"));
    assert_eq!(nzxt::running(), Some(by_user(NzxtMode::Normal)));
}

/// Without devices, a preset alone would do nothing, and the power mode's
/// refusal says more.
#[test]
fn without_devices_a_locked_mode_is_refused_for_the_nzxt_as_for_the_power_mode() {
    powermode::stand_in();
    powermode::stand_in_game();
    let mut shell = shell_on_dp1(SHIPPED);
    shell.to_redraw();
    let refused = "error: power-saver can't be set: GameMode holds performance";
    assert_eq!(shell.message("nzxt power-saver").text, refused);
    assert_eq!(shell.message("powermode power-saver").text, refused);
    assert_eq!(nzxt::alone(), None);
    assert_eq!(shell.message("nzxt performance").text, "performance");
}

/// By any message, the panel's chips or the slider, even to the mode the
/// daemon has already, as during a game, where it stays at performance.
#[test]
fn a_switch_of_the_power_mode_ends_the_cooler_alone() {
    let mut shell = gaming_at(Mode::Performance, SHIPPED);
    shell.message("nzxt power-saver");
    assert_eq!(nzxt::alone(), Some(NzxtMode::Quiet));
    assert_eq!(shell.message("powermode performance").text, "performance");
    assert_eq!(nzxt::alone(), None);
    assert_eq!(nzxt::running().map(|r| r.by), Some(nzxt::By::PowerMode));
    shell.message("nzxt balanced");
    assert_eq!(nzxt::alone(), Some(NzxtMode::Normal));
    assert_eq!(shell.message("nzxt performance").text, "performance");
    assert_eq!(nzxt::alone(), None, "the NZXT's own switch");
}

/// GameMode signals again once it has put the governor back after the last
/// game, and the shell follows it for that while a preset runs alone, even
/// with `gamemode.games` off; a signal while the governor still pins the
/// mode changes nothing.
#[test]
fn the_cooler_alone_ends_as_gamemode_puts_the_governor_back() {
    let mut shell = gaming_at(Mode::Performance, "return { gamemode = { games = false } }");
    assert!(!crate::gamemoded::followed());
    shell.message("nzxt power-saver");
    shell.to_redraw();
    assert!(crate::gamemoded::followed(), "for the governor's return");
    crate::gamemoded::pretend_games(0, Vec::new());
    shell.to_redraw();
    assert_eq!(
        nzxt::alone(),
        Some(NzxtMode::Quiet),
        "the governor still pins"
    );
    powermode::stand_in_governor_back();
    crate::gamemoded::pretend_games(0, Vec::new());
    shell.to_redraw();
    assert_eq!(nzxt::alone(), None);
    assert_eq!(nzxt::running().map(|r| r.by), Some(nzxt::By::PowerMode));
    assert!(!crate::gamemoded::followed());
}

/// The game mode's own NZXT mode runs while it is on, and the cooler's
/// choice is refused, which the answer says: the game mode's end would end
/// it anyway.
#[test]
fn the_game_mode_s_preset_wins_over_the_cooler_alone_and_the_answer_says_so() {
    let mut shell = gaming_at(Mode::Performance, SHIPPED);
    shell.message("gamemode on");
    let game = Running {
        mode: NzxtMode::Full,
        by: nzxt::By::GameMode,
        power: None,
    };
    assert_eq!(nzxt::running(), Some(game));
    assert_eq!(
        shell.message("nzxt power-saver").text,
        "error: The game mode runs full until it is off"
    );
    assert_eq!(nzxt::running(), Some(game));
    shell.message("gamemode off");
    assert_eq!(nzxt::alone(), None);
}

// ── Rows crossed out ─────────────────────────────────────────────────────────

/// The command line's rows of the NZXT's switches crossed out now, with
/// why, by their lines.
fn crossed() -> Vec<(String, String)> {
    crate::shell::nzxt::barred()
}

fn rows(lines: &[&str], why: &str) -> Vec<(String, String)> {
    (lines.iter())
        .map(|l| ((*l).to_owned(), why.to_owned()))
        .collect()
}

/// All four, whichever mode the power mode has, but not the panel's
/// actions.
#[test]
fn the_nzxt_rows_are_crossed_while_the_game_mode_runs_its_preset() {
    powermode::stand_in();
    let mut shell = shell_on_dp1(SHIPPED);
    nzxt::stand_in(Some(read_at(40.0)));
    shell.to_redraw();
    assert!(crossed().is_empty());
    shell.message("gamemode on");
    let lines = ["nzxt next", "nzxt quiet", "nzxt normal", "nzxt full"];
    let why = "The game mode runs full until it is off";
    assert_eq!(crossed(), rows(&lines, why));
}

/// Which the cooler runs alone, or the power mode switches to.
#[test]
fn during_a_game_the_rows_the_cooler_runs_alone_are_not_crossed() {
    let _shell = gaming_at(Mode::Performance, SHIPPED);
    assert!(crossed().is_empty());
}

/// Which runs no preset without them, and leaves the switches to the
/// power mode.
#[test]
fn without_devices_the_game_mode_crosses_no_nzxt_row() {
    powermode::stand_in();
    let mut shell = shell_on_dp1(SHIPPED);
    shell.to_redraw();
    shell.message("gamemode on");
    assert!(crate::gamemode::on());
    assert!(crossed().is_empty());
}
