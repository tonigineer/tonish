//! Several cards at once: pinned ones stay while others open, and fold
//! only from what opened them or their pin.

use super::*;
use crate::panel::Component;

const FRAMED: &str = "return { frame = { width = 8 } }";

/// Takes the grip at `grip` and pulls the card off the bar, then docks it
/// to the frame's left side, low on the monitor, where it is pinned.
fn pin(shell: &mut Shell, grip: (f32, f32)) {
    shell.pressed(POPUP, grip, Button::Left);
    for (x, y) in [
        (grip.0, 300.0),
        (grip.0, 600.0),
        (300.0, 550.0),
        (178.0, 509.0),
    ] {
        shell.moved(POPUP, (x, y));
        play(shell, 0.2);
    }
    shell.released(POPUP, (178.0, 509.0), Button::Left);
    play(shell, 1.5);
}

/// The settings opened from a right-click at 400 on the bar, pinned to the
/// frame's left side, from 8 to 568, their top at 500.
fn pinned_settings() -> (Shell, On) {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    shell.pressed(bar, (400.0, 20.0), Button::Right);
    play(&mut shell, 1.5);
    pin(&mut shell, (400.0, 53.0));
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    (shell, bar)
}

/// Where the clock's middle is on DP-1's bar.
fn clock(shell: &mut Shell) -> (f32, f32) {
    let surface = panel_surface(shell);
    let m = &shell.monitors[&OutputId(1)];
    let p = m.panel(surface).unwrap();
    let k = (p.components.iter())
        .position(|c| matches!(c, Component::Clock(_)))
        .unwrap();
    p.middle(k, p.size(m.output.size))
}

fn open_cards(shell: &Shell) -> usize {
    (shell.others.iter().map(|o| &o.card))
        .chain(&shell.popup)
        .filter(|p| !p.closing())
        .count()
}

#[test]
fn pinned_only_a_click_on_its_pin_closes_the_card() {
    let (mut shell, bar) = pinned_settings();
    let docked = card(&shell);
    // A click on the bar beside every widget leaves it be.
    shell.pressed(bar, (900.0, 20.0), Button::Left);
    play(&mut shell, 0.5);
    assert_eq!(card(&shell), docked);
    // Its button, a pin now, at its heading's end, closes it.
    let pin = (568.0 - 26.0, 500.0 + 36.0);
    shell.pressed(POPUP, pin, Button::Left);
    shell.released(POPUP, pin, Button::Left);
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// Its button shows a cross that turns into the pin as it is pinned, both
/// at its heading's end, 26 in from its right side and 36 down.
#[test]
fn the_button_of_a_pinned_card_is_its_pin() {
    let shows = |shell: &mut Shell, at: (f32, f32)| {
        let primary = shell.theme.primary;
        let scene = paint(shell, POPUP);
        let pin = (scene.shapes.iter()).any(|s| {
            s.color() == primary && s.distance(renderer::Point::new(at.0, at.1 + 4.0)) < 0.0
        });
        let ink = shell.theme.on_surface.r;
        let cross = (scene.shapes.iter())
            .filter(|s| s.color().r == ink)
            .any(|s| s.distance(renderer::Point::new(at.0, at.1)) < 2.0);
        (pin, cross)
    };
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    shell.pressed(bar, (400.0, 20.0), Button::Right);
    play(&mut shell, 1.5);
    let [_, p1] = shell.popup.as_ref().unwrap().rect();
    assert_eq!(shows(&mut shell, (p1.x - 26.0, 44.0 + 36.0)), (false, true));
    let (mut shell, _) = pinned_settings();
    assert!(shows(&mut shell, (568.0 - 26.0, 500.0 + 36.0)).0);
}

#[test]
fn pinned_settings_fold_at_a_right_click_on_a_bar() {
    let (mut shell, bar) = pinned_settings();
    shell.pressed(bar, (900.0, 20.0), Button::Right);
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// The panel opens loose, with the grab, on the same popup as the pinned
/// settings, which take the pointer over themselves too, and folds alone
/// at a click outside.
#[test]
fn beside_pinned_settings_a_widget_s_panel_opens_and_folds_alone() {
    let (mut shell, bar) = pinned_settings();
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    assert_eq!(shell.content, Content::Widget("clock"));
    assert_eq!(open_cards(&shell), 2);
    let popup = shell.popup().unwrap();
    assert!(popup.grab && popup.input.len() == 2, "{popup:?}");
    shell.popup_dismissed();
    play(&mut shell, 2.0);
    assert_eq!(open_cards(&shell), 1);
    let popup = shell.popup().unwrap();
    assert!(!popup.grab && popup.input.len() == 1, "{popup:?}");
}

/// The press goes to the settings, which the keys follow, as the panel
/// folds as at any click outside it.
#[test]
fn a_press_on_pinned_settings_folds_the_loose_panel_and_brings_them() {
    let (mut shell, bar) = pinned_settings();
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    shell.pressed(POPUP, (288.0, 800.0), Button::Left);
    shell.released(POPUP, (288.0, 800.0), Button::Left);
    assert_eq!(shell.content, Content::Settings);
    assert!(shell.others.iter().all(|o| o.card.closing()));
    play(&mut shell, 2.0);
    assert_eq!(open_cards(&shell), 1);
}

/// One panel for each widget: the click that would open it again folds
/// the pinned one instead.
#[test]
fn a_click_on_a_widget_whose_panel_is_pinned_folds_it() {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let [p0, p1] = shell.popup.as_ref().unwrap().rect();
    pin(&mut shell, ((p0.x + p1.x) / 2.0, p0.y + 9.0));
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// Pinned settings, from 8 to 568 and 500 to 900, with the clock's panel,
/// 280 by 344, docked on their top, its middle at 288: pulled off the bar
/// and let go there.
fn docked_on_settings() -> Shell {
    let (mut shell, bar) = pinned_settings();
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let [p0, p1] = shell.popup.as_ref().unwrap().rect();
    let grip = ((p0.x + p1.x) / 2.0, p0.y + 9.0);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [
        (grip.0, 300.0),
        (600.0, 120.0),
        (288.0, 120.0),
        (288.0, 165.0),
    ] {
        shell.moved(POPUP, to);
        play(&mut shell, 0.3);
    }
    shell.released(POPUP, (288.0, 165.0), Button::Left);
    play(&mut shell, 1.5);
    shell
}

fn clock_card(shell: &Shell) -> &liquid::Card {
    let clock = Content::Widget("clock");
    (shell
        .others
        .iter()
        .find(|o| o.content == clock)
        .map(|o| &o.card))
    .or(shell.popup.as_ref().filter(|_| shell.content == clock))
    .unwrap()
}

#[test]
fn let_go_on_a_pinned_card_s_side_a_card_docks_to_it() {
    let shell = docked_on_settings();
    let card = clock_card(&shell);
    assert!(card.on_another() && card.pinned(), "{:?}", card.rect());
    let [p0, p1] = card.rect();
    assert!(
        (p1.y - 500.0).abs() < 0.5 && (p0.x + p1.x - 576.0).abs() < 1.0,
        "{p0:?} {p1:?}"
    );
}

#[test]
fn a_card_docked_to_another_moves_with_it() {
    let mut shell = docked_on_settings();
    let before = clock_card(&shell).rect();
    // The settings down the frame by their grip, 50 further down.
    shell.pressed(POPUP, (288.0, 509.0), Button::Left);
    for y in [520.0, 540.0, 559.0] {
        shell.moved(POPUP, (288.0, y));
        play(&mut shell, 0.2);
    }
    shell.released(POPUP, (288.0, 559.0), Button::Left);
    play(&mut shell, 1.5);
    let settings = shell.popup.as_ref().unwrap().rect();
    let after = clock_card(&shell).rect();
    let moved = settings[0].y - 500.0;
    assert!(moved > 30.0, "{settings:?}");
    assert!(
        (after[1].y - settings[0].y).abs() < 0.5,
        "{after:?} {settings:?}"
    );
    assert!(
        (after[0].y - before[0].y - moved).abs() < 0.5,
        "{before:?} {after:?}"
    );
}

/// Its pin closes the settings, and the clock's panel docked to them folds
/// into them first.
#[test]
fn a_card_folds_after_the_cards_docked_to_it() {
    let mut shell = docked_on_settings();
    let pin = (568.0 - 26.0, 500.0 + 36.0);
    shell.pressed(POPUP, pin, Button::Left);
    shell.released(POPUP, pin, Button::Left);
    play(&mut shell, 0.1);
    assert!(clock_card(&shell).closing());
    assert!(shell.popup.as_ref().is_some_and(|p| !p.closing()));
    play(&mut shell, 3.0);
    assert_eq!(shell.popup(), None);
}

/// Over each other by more than the pixel cards may meet by.
fn overlap(a: [renderer::Point; 2], b: [renderer::Point; 2]) -> bool {
    let t = 1.0 + 1e-3;
    a[0].x + t < b[1].x && b[0].x + t < a[1].x && a[0].y + t < b[1].y && b[0].y + t < a[1].y
}

fn settings_card(shell: &Shell) -> &liquid::Card {
    let settings = Content::Settings;
    (shell
        .others
        .iter()
        .find(|o| o.content == settings)
        .map(|o| &o.card))
    .or(shell.popup.as_ref().filter(|_| shell.content == settings))
    .unwrap()
}

/// Opens the clock's panel, pulls it off the bar by its grip and lets it go
/// with the grip at `to`.
fn clock_to(shell: &mut Shell, to: (f32, f32)) {
    let bar = panel_on(shell);
    let at = clock(shell);
    shell.pressed(bar, at, Button::Left);
    play(shell, 1.5);
    let [p0, p1] = shell.popup.as_ref().unwrap().rect();
    let grip = ((p0.x + p1.x) / 2.0, p0.y + 9.0);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0, 300.0), (to.0, 300.0), to] {
        shell.moved(POPUP, to);
        play(shell, 0.3);
    }
    shell.released(POPUP, to, Button::Left);
    play(shell, 1.5);
}

/// Dragged into the pinned settings and on along them, in small steps as a
/// hand moves, the clock's panel stops short of them and slides along
/// them, and is over them at no frame.
#[test]
fn a_held_panel_keeps_off_the_others() {
    let (mut shell, bar) = pinned_settings();
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let [p0, p1] = shell.popup.as_ref().unwrap().rect();
    let mut hand = ((p0.x + p1.x) / 2.0, p0.y + 9.0);
    shell.pressed(POPUP, hand, Button::Left);
    for to in [
        (hand.0, 300.0),
        (178.0, 300.0),
        (178.0, 700.0),
        (400.0, 760.0),
    ] {
        let from = hand;
        for k in 1..=20 {
            let t = k as f32 / 20.0;
            hand = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            shell.moved(POPUP, hand);
            play(&mut shell, 0.02);
            let (clock, settings) = (clock_card(&shell).rect(), settings_card(&shell).rect());
            assert!(
                !overlap(clock, settings),
                "at {hand:?}: {clock:?} {settings:?}"
            );
        }
    }
    shell.released(POPUP, hand, Button::Left);
    play(&mut shell, 1.5);
    let (clock, settings) = (clock_card(&shell).rect(), settings_card(&shell).rect());
    assert!(!overlap(clock, settings), "{clock:?} {settings:?}");
    // Up against them, with no gap.
    assert!(
        clock[0].x >= 568.0 - 1.01 && clock[0].x < 568.0 + 0.5,
        "{clock:?}"
    );
}

/// Free of every edge, the clock's panel let go over the settings, free
/// too, moves the least way off them that keeps it on the monitor.
#[test]
fn a_panel_let_go_over_another_moves_off_it() {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    shell.pressed(bar, (400.0, 20.0), Button::Right);
    play(&mut shell, 1.5);
    shell.pressed(POPUP, (400.0, 53.0), Button::Left);
    for to in [(400.0, 300.0), (960.0, 400.0)] {
        shell.moved(POPUP, to);
        play(&mut shell, 0.3);
    }
    shell.released(POPUP, (960.0, 400.0), Button::Left);
    play(&mut shell, 1.5);
    assert!(settings_card(&shell).out());
    clock_to(&mut shell, (1000.0, 450.0));
    let (clock, settings) = (clock_card(&shell), settings_card(&shell));
    assert!(clock.out(), "{:?}", clock.rect());
    assert!(
        !overlap(clock.rect(), settings.rect()),
        "{:?} {:?}",
        clock.rect(),
        settings.rect()
    );
    let [p0, p1] = clock.rect();
    assert!(
        p0.x >= 0.0 && p0.y >= 0.0 && p1.x <= 1920.0 && p1.y <= 1080.0,
        "{p0:?} {p1:?}"
    );
}

/// The settings opened where the clock's panel is pinned beside the bar
/// hang from the bar beside it instead.
#[test]
fn a_panel_opened_where_another_is_pinned_hangs_beside_it() {
    let mut shell = shell_on_dp1(FRAMED);
    clock_to(&mut shell, (178.0, 300.0));
    assert!(
        clock_card(&shell).pinned(),
        "{:?}",
        clock_card(&shell).rect()
    );
    let bar = panel_on(&mut shell);
    shell.pressed(bar, (400.0, 20.0), Button::Right);
    play(&mut shell, 1.5);
    let (clock, settings) = (clock_card(&shell), settings_card(&shell));
    assert!(
        !overlap(clock.rect(), settings.rect()),
        "{:?} {:?}",
        clock.rect(),
        settings.rect()
    );
    assert_eq!(settings.rect()[0].y, 44.0, "{:?}", settings.rect());
}

/// Where widget `name`'s middle is on the monitor, which is where it is on
/// the popup too.
fn on_monitor(shell: &mut Shell, name: &str) -> (f32, f32) {
    let surface = panel_surface(shell);
    let m = &shell.monitors[&OutputId(1)];
    let p = m.panel(surface).unwrap();
    let k = (p.components.iter())
        .position(|c| c.widget().is_some_and(|w| w.name() == name))
        .unwrap();
    let (x, y) = p.middle(k, p.size(m.size()));
    let (ox, oy) = p.origin(m.size());
    (ox + x, oy + y)
}

/// Hyprland keeps the pointer on the grab's surface while the grab lasts,
/// over the bar too, and ends the grab just after the press.
#[test]
fn a_press_on_another_widget_through_the_grab_opens_its_panel_in_one_click() {
    let mut shell =
        shell_on_dp1(r#"return { widgets = { left = { "system", "gpu" }, right = { "clock" } } }"#);
    let bar = panel_on(&mut shell);
    let surface = panel_surface(&mut shell);
    let (system, gpu) = (
        on_monitor(&mut shell, "system"),
        on_monitor(&mut shell, "gpu"),
    );
    let origin = {
        let m = &shell.monitors[&OutputId(1)];
        m.panel(surface).unwrap().origin(m.size())
    };
    shell.pressed(
        bar,
        (system.0 - origin.0, system.1 - origin.1),
        Button::Left,
    );
    play(&mut shell, 1.0);
    assert_eq!(shell.content, Content::Widget("system"));
    assert!(shell.loose());

    shell.pressed(POPUP, gpu, Button::Left);
    shell.released(POPUP, gpu, Button::Left);
    shell.popup_dismissed();
    play(&mut shell, 1.0);
    assert_eq!(shell.content, Content::Widget("gpu"));
    assert!(shell.loose());
    assert_eq!(open_cards(&shell), 1);

    // A dismissal of its own, at a click outside tonish, still folds it.
    shell.popup_dismissed();
    assert!(folding(&shell));
}
