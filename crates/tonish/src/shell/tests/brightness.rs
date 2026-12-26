//! The brightness's messages, its panel opened with the widget on the bar
//! and without it, and the wheel over the widget. Its monitors are
//! stand-ins, since its thread reads nothing under test.

use engine::Scroll;

use super::*;
use crate::widgets::brightness::{self, NAME};
use crate::widgets::sheet::PAIR_WIDTH;

/// The widget at the bar's end, before the clock.
const BRIGHTNESS: &str = r#"return { widgets = { right = { "brightness", "clock" } } }"#;

/// DP-1 and DP-3 side by side, each at half its brightness.
fn side_by_side(source: &str) -> Shell {
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    brightness::stand_in(&[("DP-1", Some(50)), ("DP-3", Some(50))]);
    shell
}

/// The keys that send these are pressed on the focused monitor, which
/// they turn alone; one without a level is named in the error.
#[test]
fn up_and_down_turn_the_focused_monitor_alone() {
    let mut shell = side_by_side(SHIPPED);
    hyprland("DP-3", &[]);
    assert_eq!(shell.message("brightness up").text, "ok");
    assert_eq!(shell.message("brightness").text, "DP-1 50% DP-3 55%");
    hyprland("DP-1", &[]);
    for _ in 0..2 {
        assert_eq!(shell.message("brightness down").text, "ok");
    }
    assert_eq!(shell.message("brightness show").text, "DP-1 40% DP-3 55%");
    brightness::stand_in(&[("DP-1", None)]);
    let error = "error: DP-1 has no brightness tonish can set";
    assert_eq!(shell.message("brightness up").text, error);
}

/// From the middle of the focused monitor's bar, as the power menu opens
/// there without its widget.
#[test]
fn a_message_opens_the_panel_without_the_widget_on_the_bar() {
    let mut shell = side_by_side(SHIPPED);
    hyprland("DP-3", &[]);
    assert!(shell.widget_on(DP3, NAME).is_none());
    assert_eq!(shell.message("brightness toggle").text, "opened");
    assert!(shell.shows(Content::Widget(NAME)));
    let on: Vec<_> = (shell.popups().iter()).map(|p| p.parent.0).collect();
    assert_eq!(on, [DP3]);
    play(&mut shell, 1.0);
    let (x0, _, x1, _) = card_rect(&shell);
    assert_eq!(((x0 + x1) / 2.0, x1 - x0), (960.0, PAIR_WIDTH));
    assert_eq!(shell.message("brightness close").text, "ok");
    assert!(!shell.shows(Content::Widget(NAME)));
}

/// Docked to the left edge, in its corner under the bar along the top, whose
/// edge is at 44, rather than from the bar's middle; a panel whose widget is
/// on the bar opens at it all the same.
#[test]
fn without_its_widget_the_panel_opens_where_panel_unheld_says() {
    let unheld = "panel = { unheld = Opens.Left, along = Along.Start }";
    let mut shell = side_by_side(&format!("return {{ {unheld} }}"));
    hyprland("DP-3", &[]);
    assert_eq!(shell.message("brightness open").text, "ok");
    play(&mut shell, 1.5);
    let (x0, y0, x1, _) = card_rect(&shell);
    assert_eq!((x0, y0, x1 - x0), (0.0, 44.0, PAIR_WIDTH));
    let held = r#"widgets = { left = {}, center = { "brightness" }, right = {} }"#;
    let mut shell = side_by_side(&format!("return {{ {held}, {unheld} }}"));
    hyprland("DP-3", &[]);
    assert_eq!(shell.message("brightness open").text, "ok");
    play(&mut shell, 1.5);
    let (x0, y0, x1, _) = card_rect(&shell);
    assert_eq!(((x0 + x1) / 2.0, y0), (960.0, 44.0));
}

/// The bar on each monitor turns its own monitor: the one it is on.
#[test]
fn the_wheel_over_the_widget_turns_its_own_monitor() {
    let mut shell = side_by_side(BRIGHTNESS);
    let at = shell.widget_on(DP3, NAME).unwrap();
    let bar = On::Surface(DP3, at.surface);
    shell.scrolled(bar, at.middle, Scroll::Steps(-1.0), None);
    assert_eq!(shell.message("brightness").text, "DP-1 50% DP-3 55%");
    let at = shell.widget_on(DP1, NAME).unwrap();
    let bar = On::Surface(DP1, at.surface);
    shell.scrolled(bar, at.middle, Scroll::Steps(1.0), None);
    assert_eq!(shell.message("brightness").text, "DP-1 45% DP-3 55%");
}

/// Nothing polls the monitors, so that a change made with a monitor's own
/// buttons shows as the panel opens, however it opens.
#[test]
fn opening_the_panel_reads_the_levels_again() {
    let mut shell = shell_on_dp1(BRIGHTNESS);
    assert!(!brightness::read_asked());
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, NAME);
    shell.pressed(bar, at, Button::Left);
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(brightness::read_asked());
    assert_eq!(shell.message("brightness close").text, "ok");
    assert!(!brightness::read_asked());
    assert_eq!(shell.message("brightness open").text, "ok");
    assert!(brightness::read_asked(), "by a message");
}
