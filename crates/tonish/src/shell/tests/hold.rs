//! A press the tray holds on to, as its icons are dragged between the bar
//! and the panel under the chevron, on whichever surface the compositor
//! reports the pointer.

use super::*;
use crate::widgets::tray;
use engine::Cursor;

const DOWN_THE_LEFT: &str = "bar = { orientation = Orientation.Vertical }";

/// The tray alone in the middle of DP-1's bar, with `bar`'s apps on it and
/// `hidden`'s under its chevron.
fn tray_of(bar: &[&str], hidden: &[&str], fields: &str) -> Shell {
    tray::stand_in(&[bar, hidden].concat());
    let apps: Vec<String> = hidden.iter().map(|a| format!("{a:?}")).collect();
    shell_on_dp1(&format!(
        r#"return {{ widgets = {{ left = {{}}, center = {{ "tray" }}, right = {{}} }},
            tray = {{ overflow = {{ apps = {{ {} }} }} }}, {fields} }}"#,
        apps.join(", ")
    ))
}

/// The apps' order on the bar, and those under the chevron, as set.
fn set(shell: &Shell) -> (Vec<String>, Vec<String>) {
    let tray = &shell.monitors[&DP1].config.tray;
    (tray.order.clone(), tray.overflow.apps.clone())
}

/// `along` pixels further along the bar than the tray's middle.
fn at_tray(shell: &mut Shell, along: f32) -> (f32, f32) {
    let (x, y) = widget_on_bar(shell, tray::NAME);
    match shell.monitors[&DP1].config.bar.orientation {
        crate::panel::Orientation::Horizontal => (x + along, y),
        crate::panel::Orientation::Vertical => (x, y + along),
    }
}

/// Dragged from `from` on `on` to `to` on `over`, and let go there.
fn drag(shell: &mut Shell, (on, from): (On, (f32, f32)), (over, to): (On, (f32, f32))) {
    shell.pressed(on, from, Button::Left);
    assert!(shell.holding.is_some(), "held");
    for _ in 0..3 {
        shell.moved(over, to);
    }
    shell.released(over, to, Button::Left);
    assert!(shell.holding.is_none(), "let go");
}

/// The panel under the chevron open at rest, and its one app's middle on
/// the popup.
fn overflow_opened(shell: &mut Shell) -> (f32, f32) {
    let bar = panel_on(shell);
    let at = at_tray(shell, -6.0);
    shell.pressed(bar, at, Button::Left);
    shell.released(bar, at, Button::Left);
    play(shell, 1.5);
    assert!(shell.shows(Content::Widget(tray::NAME)));
    let (left, top, right, bottom) = card_rect(shell);
    ((left + right) / 2.0, (top + bottom) / 2.0)
}

/// `at` on the popup, which covers the monitor, as a place on DP-1's bar's
/// surface, as sway keeps the pointer on it while the button is held.
fn off_bar(shell: &mut Shell, at: (f32, f32)) -> (f32, f32) {
    let (x, y) = on_popup(shell, (0.0, 0.0));
    (at.0 - x, at.1 - y)
}

#[test]
fn an_icon_dragged_along_the_bar_sets_the_order_on_a_bar_either_way() {
    for bar in ["", DOWN_THE_LEFT] {
        let mut shell = tray_of(&["Mail", "News"], &[], bar);
        let on = panel_on(&mut shell);
        let (from, to) = (at_tray(&mut shell, -6.0), at_tray(&mut shell, 24.0));
        drag(&mut shell, (on, from), (on, to));
        assert_eq!(set(&shell).0, ["News", "Mail"], "{bar}");
    }
}

#[test]
fn the_pointer_grabs_while_a_press_is_held() {
    let mut shell = tray_of(&["Mail", "News"], &[], "");
    let on = panel_on(&mut shell);
    let at = at_tray(&mut shell, -6.0);
    shell.pressed(on, at, Button::Left);
    assert_eq!(shell.cursor(on, at), Cursor::Grabbing);
    shell.released(on, at, Button::Left);
    assert_ne!(shell.cursor(on, at), Cursor::Grabbing);
}

/// "Chat" dragged out of the panel under the chevron to the bar's end, over
/// the popup or over the bar itself.
fn chat_dragged_out(over_popup: bool) {
    let mut shell = tray_of(&["Mail"], &["Chat"], "");
    let tile = overflow_opened(&mut shell);
    let bar = panel_on(&mut shell);
    let end = at_tray(&mut shell, 24.0);
    let to = if over_popup {
        (POPUP, on_popup(&mut shell, end))
    } else {
        (bar, end)
    };
    drag(&mut shell, (POPUP, tile), to);
    assert_eq!(set(&shell), (names(&["Mail", "Chat"]), Vec::new()));
}

/// As Hyprland reports the bar, on the popup, which has the grab.
#[test]
fn an_icon_dragged_out_of_the_panel_shows_on_the_bar_under_the_popup() {
    chat_dragged_out(true);
}

/// As sway reports it.
#[test]
fn an_icon_dragged_out_of_the_panel_shows_on_the_bar() {
    chat_dragged_out(false);
}

/// "Mail" dragged from the bar onto "Chat" in the panel under the chevron,
/// over the popup or with the bar keeping the pointer.
fn mail_dragged_in(over_popup: bool) {
    let mut shell = tray_of(&["Mail"], &["Chat"], "");
    let tile = overflow_opened(&mut shell);
    let bar = panel_on(&mut shell);
    let from = at_tray(&mut shell, 6.0);
    let to = if over_popup {
        (POPUP, tile)
    } else {
        (bar, off_bar(&mut shell, tile))
    };
    drag(&mut shell, (bar, from), to);
    let mut apps = set(&shell).1;
    apps.sort();
    assert_eq!(apps, ["Chat", "Mail"]);
}

#[test]
fn an_icon_dragged_from_the_bar_into_the_panel_hides_there() {
    mail_dragged_in(true);
}

#[test]
fn an_icon_dragged_into_the_panel_hides_there_where_the_bar_keeps_the_pointer() {
    mail_dragged_in(false);
}

#[test]
fn an_icon_let_go_off_the_bar_or_on_another_monitor_changes_nothing() {
    for to in [
        (On::Surface(DP3, SurfaceId(0)), (900.0, 10.0)),
        (POPUP, (300.0, 700.0)),
    ] {
        let mut shell = tray_of(&["Mail", "News"], &[], "");
        shell.surfaces(&output(2, "DP-3"));
        let was = set(&shell);
        let bar = panel_on(&mut shell);
        let from = at_tray(&mut shell, -6.0);
        drag(&mut shell, (bar, from), to);
        assert_eq!(set(&shell), was);
    }
}

/// As where the compositor lost the release of a drag.
#[test]
fn another_press_ends_a_held_one_without_a_drop() {
    let mut shell = tray_of(&["Mail", "News"], &[], "");
    let was = set(&shell);
    let bar = panel_on(&mut shell);
    let (from, to) = (at_tray(&mut shell, -6.0), at_tray(&mut shell, 24.0));
    shell.pressed(bar, from, Button::Left);
    shell.moved(bar, to);
    shell.pressed(bar, (5.0, 5.0), Button::Left);
    assert!(shell.holding.is_none());
    assert_eq!(set(&shell), was);
}

/// So that no window under the grab takes the motion or the release.
#[test]
fn the_card_takes_its_monitor_s_input_while_a_press_is_held() {
    let mut shell = tray_of(&["Mail"], &["Chat"], "");
    let tile = overflow_opened(&mut shell);
    let covers = |shell: &Shell| shell.popup.as_ref().is_some_and(liquid::Card::covers);
    assert!(!covers(&shell));
    shell.pressed(POPUP, tile, Button::Left);
    assert!(covers(&shell));
    shell.moved(POPUP, (300.0, 700.0));
    shell.released(POPUP, (300.0, 700.0), Button::Left);
    assert!(!covers(&shell));
}

/// As one unplugged during a drag.
#[test]
fn a_monitor_gone_while_a_press_is_held_on_it_lets_it_go() {
    let mut shell = tray_of(&["Mail", "News"], &[], "");
    let bar = panel_on(&mut shell);
    let from = at_tray(&mut shell, -6.0);
    shell.pressed(bar, from, Button::Left);
    shell.output_removed(DP1);
    assert!(shell.holding.is_none(), "still held");
    shell.surfaces(&output(2, "DP-3"));
    assert_ne!(
        shell.cursor(On::Surface(DP3, SurfaceId(0)), (900.0, 10.0)),
        Cursor::Grabbing
    );
}

fn names(of: &[&str]) -> Vec<String> {
    of.iter().map(|&n| n.to_owned()).collect()
}
