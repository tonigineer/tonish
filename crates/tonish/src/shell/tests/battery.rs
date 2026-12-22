//! The battery's panel, whose last day is read only while a card shows
//! it, whether a bar holds the widget or not.

use super::*;
use crate::widgets::battery::{NAME, history_wanted};

/// The widget at the bar's end, before the clock.
const BATTERY: &str = r#"return { widgets = { right = { "battery", "clock" } } }"#;

/// Opened from the bar or by a message without the widget on one, from
/// the first frame to the card's going, and not while the card shows
/// another panel; and the power mode, whose stops it has, with it.
#[test]
fn the_history_is_read_only_while_the_panel_shows() {
    let mut shell = shell_on_dp1(BATTERY);
    shell.to_redraw();
    assert!(!history_wanted(), "on the bar alone");
    click_on_bar(&mut shell, NAME);
    shell.to_redraw();
    assert!(history_wanted(), "opened from the bar");
    assert!(crate::widgets::powermode::followed());
    play(&mut shell, 1.0);
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(!history_wanted(), "the clock's panel in its place");
    assert!(!crate::widgets::powermode::followed());
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("battery open").text, "ok");
    shell.to_redraw();
    assert!(history_wanted(), "opened without the bar");
    play(&mut shell, 1.0);
    shell.message("battery close");
    shell.to_redraw();
    assert!(going(&shell));
    assert!(history_wanted(), "while it folds");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(!history_wanted());
}
