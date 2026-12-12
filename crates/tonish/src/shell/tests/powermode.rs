//! The power mode's messages, its panel followed while it shows, for the
//! governor GameMode sets, and the command line's rows of its switches
//! crossed out where they would set no mode. The daemon is the tests'
//! stand-in, which switches at once.

use super::*;
use crate::widgets::powermode::{self, NAME};

/// The widget at the bar's end, before the clock.
const POWERMODE: &str = r#"return { widgets = { right = { "powermode", "clock" } } }"#;

/// Whether its panel was opened from the bar or by a message without the
/// widget on one, from the first frame to the card's going, and not while
/// the card shows another panel.
#[test]
fn the_power_mode_s_panel_is_followed_only_while_a_card_shows_it() {
    powermode::stand_in();
    let mut shell = shell_on_dp1(POWERMODE);
    shell.to_redraw();
    assert!(!shell.powermode_followed);
    click_on_bar(&mut shell, NAME);
    shell.to_redraw();
    assert!(shell.powermode_followed, "opened from the bar");
    play(&mut shell, 1.0);
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(!shell.powermode_followed, "the clock's panel in its place");
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("powermode open").text, "ok");
    shell.to_redraw();
    assert!(shell.powermode_followed, "opened without the bar");
    play(&mut shell, 1.0);
    shell.message("powermode close");
    shell.to_redraw();
    assert!(going(&shell));
    assert!(shell.powermode_followed, "while it folds");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(!shell.powermode_followed);
}

/// `show` prints the mode, `next` and a mode's name switch it and print
/// the one set, and the panel's actions answer as any widget's.
#[test]
fn powermode_switches_and_prints_the_mode_with_the_widget_on_the_bar_or_not() {
    powermode::stand_in();
    for source in [POWERMODE, SHIPPED] {
        let mut shell = shell_on_dp1(source);
        shell.to_redraw();
        assert_eq!(shell.message("powermode").text, "balanced", "{source}");
        assert_eq!(shell.message("powermode next").text, "performance");
        assert_eq!(shell.message("powermode show").text, "performance");
        assert_eq!(shell.message("powermode next").text, "power-saver");
        assert_eq!(shell.message("powermode balanced").text, "balanced");
        assert_eq!(shell.message("powermode toggle").text, "opened");
        assert!(shell.shows(Content::Widget(NAME)));
        assert_eq!(shell.message("powermode close").text, "ok");
        assert!(!shell.shows(Content::Widget(NAME)));
    }
}

// ── Rows crossed out ─────────────────────────────────────────────────────────

/// The command line's rows of the power mode's switches crossed out now,
/// with why, by their lines.
fn crossed() -> Vec<(String, String)> {
    crate::shell::powermode::barred()
}

fn rows(lines: &[&str], why: &str) -> Vec<(String, String)> {
    (lines.iter())
        .map(|l| ((*l).to_owned(), why.to_owned()))
        .collect()
}

/// As the panel's header says it: power-saver, balanced, and the next,
/// which from performance is the power saver; not performance, which
/// GameMode's governor leaves open.
#[test]
fn the_barred_power_modes_are_crossed_in_the_header_s_words() {
    powermode::stand_in();
    let mut shell = shell_on_dp1(SHIPPED);
    assert!(crossed().is_empty());
    assert_eq!(shell.message("powermode performance").text, "performance");
    powermode::stand_in_game();
    let lines = [
        "powermode next",
        "powermode power-saver",
        "powermode balanced",
    ];
    assert_eq!(
        crossed(),
        rows(&lines, "Locked: GameMode holds performance")
    );
}

#[test]
fn without_the_daemon_every_switch_is_crossed() {
    powermode::stand_in_missing();
    let lines = [
        "powermode next",
        "powermode power-saver",
        "powermode balanced",
        "powermode performance",
    ];
    let why = "Locked: power-profiles-daemon isn't running";
    assert_eq!(crossed(), rows(&lines, why));
}

/// As while nothing follows the daemon, which a message would still ask.
#[test]
fn before_the_daemon_is_read_no_switch_is_crossed() {
    powermode::stand_in_game();
    assert!(crossed().is_empty());
}
