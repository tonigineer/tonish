//! The wheel over a graph on a widget's panel zooms it: with Shift held,
//! or with the wheel alone where Shift can't be known.

use std::time::Duration;

use engine::Scroll;

use super::*;

/// In [`FRAMED`], the system's panel opened from a click on it, at rest.
fn system_opened() -> Shell {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    shell
}

/// The middle of the graph on the active card, a panel of two figures at
/// the shipped size, as the system's is.
fn on_active_graph(shell: &Shell) -> (f32, f32) {
    let [p0, _] = shell.popup.as_ref().unwrap().rect();
    let [f0, f1] = crate::widgets::sheet::pair_graph(p0, crate::fonts::SHIPPED);
    ((f0.x + f1.x) / 2.0, (f0.y + f1.y) / 2.0)
}

/// A zoom has the panel drawn at every frame while its springs move, which
/// tells whether the wheel zoomed.
#[test]
fn shift_and_the_wheel_zoom_a_graph_and_the_wheel_alone_does_not() {
    let mut shell = system_opened();
    let at = on_active_graph(&shell);
    assert!(!shell.animating(POPUP), "at rest");
    shell.scrolled(POPUP, at, Scroll::Steps(-1.0), Some(false));
    assert!(!shell.animating(POPUP), "the wheel alone");
    shell.scrolled(POPUP, at, Scroll::Steps(-1.0), Some(true));
    assert!(shell.animating(POPUP), "with Shift");
}

/// A zoom has no rows for the fingers to follow, so their pixels zoom as
/// notches do.
#[test]
fn shift_and_a_touchpad_s_fingers_zoom_a_graph_too() {
    let mut shell = system_opened();
    let at = on_active_graph(&shell);
    shell.scrolled(POPUP, at, Scroll::Pixels(-40.0), Some(false));
    assert!(!shell.animating(POPUP), "without Shift");
    shell.scrolled(POPUP, at, Scroll::Pixels(-40.0), Some(true));
    assert!(shell.animating(POPUP), "with Shift");
}

/// As on a pinned card, which doesn't have the keyboard.
#[test]
fn the_wheel_alone_zooms_where_shift_cannot_be_known() {
    let (mut shell, _) = pinned("system");
    let at = on_active_graph(&shell);
    assert!(!shell.animating(POPUP), "at rest");
    shell.scrolled(POPUP, at, Scroll::Steps(-1.0), None);
    assert!(shell.animating(POPUP));
}

/// Until its springs rest, and no longer, as the frames step them.
#[test]
fn a_panel_draws_every_frame_while_its_graph_zooms() {
    let mut shell = system_opened();
    let at = on_active_graph(&shell);
    shell.scrolled(POPUP, at, Scroll::Steps(-1.0), Some(true));
    let start = Instant::now();
    let mut frames = 0;
    while shell.animating(POPUP) {
        assert!(start.elapsed() < Duration::from_secs(3), "never at rest");
        std::thread::sleep(Duration::from_millis(16));
        paint(&mut shell, POPUP);
        frames += 1;
    }
    assert!(frames > 10, "{frames}");
}
