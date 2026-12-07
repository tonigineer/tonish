//! The power mode's messages, and its panel followed while it shows, for
//! the governor GameMode sets.
//! The daemon is the tests' stand-in, which switches at once.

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
