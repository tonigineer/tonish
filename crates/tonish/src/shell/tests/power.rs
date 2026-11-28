//! The power menu on the shell's popup: the frames its motion and its
//! countdown keep coming. Its springs follow the clock rather than the
//! frames' times, so these tests draw as the time passes.

use engine::Key;

use super::*;
use crate::testing::until;

/// The menu on the bar, with Lock through a command that does nothing, so
/// that no test locks the screen it runs on.
const POWER: &str = r#"return { widgets = { right = { "power", "clock" } },
    power = { lock = "true", logout = "true" } }"#;

/// Draws the popup at the time now until it asks for no more frames, and
/// says whether it came to rest.
fn rests(shell: &mut Shell) -> bool {
    until(|| {
        play(shell, 0.0);
        !shell.animating(POPUP)
    })
}

#[test]
fn the_power_menu_is_drawn_at_every_frame_while_it_moves_or_counts_down() {
    let mut shell = shell_on_dp1(POWER);
    assert_eq!(shell.message("power open").text, "ok");
    play(&mut shell, 0.0);
    assert!(shell.animating(POPUP), "its rows rise");
    assert!(rests(&mut shell), "in their places");
    shell.key(Key::Char('L'));
    assert!(shell.animating(POPUP), "counting");
    shell.key(Key::Escape);
    assert!(rests(&mut shell), "stopped");
}

/// As the power menu's switch turns it, which the engine asks after every
/// batch of events; the power symbol draws again, with its cup or without.
#[test]
fn awake_toggles_and_prints_its_state() {
    let mut shell = shell_on_dp1(POWER);
    let _ = shell.to_redraw();
    assert_eq!(shell.message("awake").text, "off");
    assert!(!shell.awake());
    assert_eq!(shell.message("awake toggle").text, "on");
    assert!(shell.awake());
    assert!(redraws(&mut shell, bar()), "with its cup");
    assert_eq!(shell.message("awake show").text, "on");
    assert_eq!(shell.message("awake off").text, "ok");
    assert!(!shell.awake());
    assert!(redraws(&mut shell, bar()), "without");
    assert_eq!(shell.message("awake on").text, "ok");
    assert_eq!(shell.message("awake on").text, "ok");
    assert_eq!(shell.message("awake toggle").text, "off");
}
