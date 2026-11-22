//! A panel opened by a click, which closes once the pointer has been gone
//! from it and from its bar for `panel.close_after`.

use super::*;

/// The clock's panel opened by a click on the clock, at rest, closing
/// 100 ms after the pointer has gone, with the clock's middle on the bar.
fn opened_on_clock() -> (Shell, (f32, f32)) {
    let mut shell = panel_opening_on(&clock_and("panel = { close_after = 100 }"));
    play(&mut shell, 1.0);
    let at = clock(&mut shell);
    (shell, at)
}

/// Past `close_after`, and asked what to draw, as the engine asks once
/// `wake` has woken it.
fn past_close_after(shell: &mut Shell) {
    std::thread::sleep(std::time::Duration::from_millis(150));
    shell.to_redraw();
}

fn closing(shell: &Shell) -> bool {
    shell.popup.as_ref().is_none_or(|p| p.closing())
}

#[test]
fn a_panel_closes_once_the_pointer_has_been_away_from_it_and_its_bar() {
    let (mut shell, _) = opened_on_clock();
    shell.moved(POPUP, (960.0, 900.0));
    assert!(shell.wake().is_some(), "woken to close it");
    past_close_after(&mut shell);
    assert!(closing(&shell));
}

/// As sway sends it, on the bar's own surface.
#[test]
fn a_panel_stays_while_the_pointer_rests_on_its_bar() {
    let (mut shell, at) = opened_on_clock();
    let on = panel_on(&mut shell);
    shell.moved(POPUP, (960.0, 900.0));
    shell.left(POPUP);
    shell.moved(on, at);
    past_close_after(&mut shell);
    assert!(!closing(&shell));
}

/// As Hyprland sends it: the bar loses the pointer as the grab starts, and
/// the grab's surface has it over the bar from then on.
#[test]
fn a_panel_stays_while_the_pointer_rests_on_its_bar_through_the_popup() {
    let (mut shell, at) = opened_on_clock();
    let on = panel_on(&mut shell);
    shell.left(on);
    let at = on_popup(&mut shell, at);
    shell.moved(POPUP, at);
    past_close_after(&mut shell);
    assert!(!closing(&shell));
}
