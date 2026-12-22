//! Several cards at once: pinned ones stay while others open, and fold
//! only from what opened them or their pin.

use engine::{Key, Side};

use super::*;
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, Symbol, drawn};
use crate::testing::covered;

/// The system's panel opened from a click on it, pinned to the frame's
/// left side, from 8 to 448, its top at 500.
fn pinned_system() -> (Shell, On) {
    pinned("system")
}

fn open_cards(shell: &Shell) -> usize {
    (shell.others.iter().map(|o| &o.card))
        .chain(&shell.popup)
        .filter(|p| !p.closing())
        .count()
}

/// The pin of the system's or the GPU's panel pinned to the frame's side,
/// where the panels of two figures have their button, 26 in from its right
/// side and 23 down.
const PIN: (f32, f32) = (448.0 - 26.0, 500.0 + 23.0);

#[test]
fn pinned_only_a_click_on_its_pin_closes_the_card() {
    let (mut shell, bar) = pinned_system();
    let docked = card(&shell);
    // A click on the bar beside every widget leaves it be.
    shell.pressed(bar, (900.0, 20.0), Button::Left);
    play(&mut shell, 0.5);
    assert_eq!(card(&shell), docked);
    // Its button, a pin now, at its heading's end, closes it.
    shell.pressed(POPUP, PIN, Button::Left);
    shell.released(POPUP, PIN, Button::Left);
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// Its button shows a cross that turns into the pin as it is pinned, both
/// 26 in from its right side and 23 down.
#[test]
fn the_button_of_a_pinned_card_is_its_pin() {
    let shows = |shell: &mut Shell, at: (f32, f32)| {
        let primary = shell.theme.primary;
        let (_, icons) = drawn(|| paint(shell, POPUP));
        let on = |d: &&Drawn| (d.center.x - at.0).abs() < 1.0 && (d.center.y - at.1).abs() < 1.0;
        let pin = (icons.iter().filter(on)).any(|d| d.symbol == Symbol::Pin && d.color == primary);
        let cross = icons.iter().filter(on).any(|d| d.symbol == Symbol::Close);
        (pin, cross)
    };
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let [_, p1] = shell.popup.as_ref().unwrap().rect();
    assert_eq!(shows(&mut shell, (p1.x - 26.0, 44.0 + 23.0)), (false, true));
    let (mut shell, _) = pinned_system();
    assert!(shows(&mut shell, PIN).0);
}

/// The close button is the set's cross, in the colour and at the size the
/// button has in every set, level with the title of the clock's band.
#[test]
fn a_card_s_close_button_is_the_set_s_close() {
    let framed = FRAMED.replacen(
        "return {",
        "return { icons = { set = IconSet.GameIcons },",
        1,
    );
    let mut shell = shell_on_dp1(&framed);
    let bar = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let [_, p1] = shell.popup.as_ref().unwrap().rect();
    let button = (p1.x - 26.0, 44.0 + 23.0);
    let (_, icons) = drawn(|| paint(&mut shell, POPUP));
    let close = (icons.iter()).find(|d| d.symbol == Symbol::Close).unwrap();
    assert_eq!(close.set, IconSet::GameIcons);
    assert!((close.center.x - button.0).abs() < 1.0 && (close.center.y - button.1).abs() < 1.0);
    assert_eq!(close.color, shell.theme.on_surface.alpha(0.6));
    assert_eq!(close.side, 18.0);
}

/// The clock's panel opens loose, with the grab, on the same popup as the
/// pinned panel, which takes the pointer over itself too, and folds alone
/// at a click outside.
#[test]
fn beside_a_pinned_panel_another_opens_and_folds_alone() {
    let (mut shell, bar) = pinned_system();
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

/// The press goes to the pinned panel, which the keys follow, as the loose
/// one folds as at any click outside it.
#[test]
fn a_press_on_a_pinned_panel_folds_the_loose_one_and_brings_it() {
    let (mut shell, bar) = pinned_system();
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    shell.pressed(POPUP, (228.0, 700.0), Button::Left);
    shell.released(POPUP, (228.0, 700.0), Button::Left);
    assert_eq!(shell.content, Content::Widget("system"));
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
    let grip = grip(&shell);
    pin(&mut shell, grip);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// The GPU's panel pinned, from 8 to 448 and 500 to 854, with the
/// system's panel docked on its right side: pulled off the bar and let go
/// there. The system's is as wide as the GPU's, which leaves it no room for
/// its curves along the GPU's top, and is shallow enough for them down its
/// side.
fn docked_on_gpu() -> Shell {
    let (mut shell, bar) = pinned("gpu");
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0, 300.0), (900.0, 560.0), (668.0, 560.0)] {
        shell.moved(POPUP, to);
        play(&mut shell, 0.3);
    }
    shell.released(POPUP, (668.0, 560.0), Button::Left);
    play(&mut shell, 1.5);
    shell
}

/// The card that shows widget `name`'s panel, active or waiting.
fn card_of<'a>(shell: &'a Shell, name: &'static str) -> &'a liquid::Card {
    let content = Content::Widget(name);
    (shell
        .others
        .iter()
        .find(|o| o.content == content)
        .map(|o| &o.card))
    .or(shell.popup.as_ref().filter(|_| shell.content == content))
    .unwrap()
}

fn clock_card(shell: &Shell) -> &liquid::Card {
    card_of(shell, "clock")
}

fn system_card(shell: &Shell) -> &liquid::Card {
    card_of(shell, "system")
}

#[test]
fn let_go_on_a_pinned_card_s_side_a_card_docks_to_it() {
    let shell = docked_on_gpu();
    let card = system_card(&shell);
    assert!(card.on_another() && card.pinned(), "{:?}", card.rect());
    let [p0, p1] = card.rect();
    assert!(
        (p0.x - 448.0).abs() < 0.5 && p0.y > 500.0 && p1.y < 854.0,
        "{p0:?} {p1:?}"
    );
}

#[test]
fn a_card_docked_to_another_moves_with_it() {
    let mut shell = docked_on_gpu();
    let before = system_card(&shell).rect();
    // The GPU's panel down the frame by its grip, 50 further down.
    shell.pressed(POPUP, (178.0, 509.0), Button::Left);
    for y in [520.0, 540.0, 559.0] {
        shell.moved(POPUP, (178.0, y));
        play(&mut shell, 0.2);
    }
    shell.released(POPUP, (178.0, 559.0), Button::Left);
    play(&mut shell, 1.5);
    let gpu = shell.popup.as_ref().unwrap().rect();
    let after = system_card(&shell).rect();
    let moved = gpu[0].y - 500.0;
    assert!(moved > 30.0, "{gpu:?}");
    assert!((after[0].x - gpu[1].x).abs() < 0.5, "{after:?} {gpu:?}");
    assert!(
        (after[0].y - before[0].y - moved).abs() < 0.5,
        "{before:?} {after:?}"
    );
}

/// Its pin closes the GPU's panel, and the system's panel docked to it
/// folds into it first.
#[test]
fn a_card_folds_after_the_cards_docked_to_it() {
    let mut shell = docked_on_gpu();
    shell.pressed(POPUP, PIN, Button::Left);
    shell.released(POPUP, PIN, Button::Left);
    play(&mut shell, 0.1);
    assert!(system_card(&shell).closing());
    assert!(shell.popup.as_ref().is_some_and(|p| !p.closing()));
    play(&mut shell, 3.0);
    assert_eq!(shell.popup(), None);
}

/// Over each other by more than the pixel cards may meet by.
fn overlap(a: [renderer::Point; 2], b: [renderer::Point; 2]) -> bool {
    let t = 1.0 + 1e-3;
    a[0].x + t < b[1].x && b[0].x + t < a[1].x && a[0].y + t < b[1].y && b[0].y + t < a[1].y
}

/// Opens the clock's panel, pulls it off the bar by its grip and lets it go
/// with the grip at `to`.
fn clock_to(shell: &mut Shell, to: (f32, f32)) {
    let bar = panel_on(shell);
    let at = clock(shell);
    shell.pressed(bar, at, Button::Left);
    play(shell, 1.5);
    let grip = grip(shell);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0, 300.0), (to.0, 300.0), to] {
        shell.moved(POPUP, to);
        play(shell, 0.3);
    }
    shell.released(POPUP, to, Button::Left);
    play(shell, 1.5);
}

/// Dragged into the pinned system's panel and on along it, in small steps
/// as a hand moves, the clock's panel stops short of it and slides along
/// it, and is over it at no frame.
#[test]
fn a_held_panel_keeps_off_the_others() {
    let (mut shell, bar) = pinned_system();
    let at = clock(&mut shell);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let mut hand = grip(&shell);
    shell.pressed(POPUP, hand, Button::Left);
    for to in [
        (hand.0, 300.0),
        (178.0, 300.0),
        (178.0, 700.0),
        (400.0, 720.0),
    ] {
        let from = hand;
        for k in 1..=20 {
            let t = k as f32 / 20.0;
            hand = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
            shell.moved(POPUP, hand);
            play(&mut shell, 0.02);
            let (clock, system) = (clock_card(&shell).rect(), system_card(&shell).rect());
            assert!(!overlap(clock, system), "at {hand:?}: {clock:?} {system:?}");
        }
    }
    shell.released(POPUP, hand, Button::Left);
    play(&mut shell, 1.5);
    let (clock, system) = (clock_card(&shell).rect(), system_card(&shell).rect());
    assert!(!overlap(clock, system), "{clock:?} {system:?}");
    // Up against it, with no gap.
    assert!(
        clock[0].x >= 448.0 - 1.01 && clock[0].x < 448.0 + 0.5,
        "{clock:?}"
    );
}

/// Free of every edge, the clock's panel let go over the system's, free
/// too, moves the least way off it that keeps it on the monitor.
#[test]
fn a_panel_let_go_over_another_moves_off_it() {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0, 300.0), (960.0, 400.0)] {
        shell.moved(POPUP, to);
        play(&mut shell, 0.3);
    }
    shell.released(POPUP, (960.0, 400.0), Button::Left);
    play(&mut shell, 1.5);
    assert!(system_card(&shell).out());
    clock_to(&mut shell, (1000.0, 450.0));
    let (clock, system) = (clock_card(&shell), system_card(&shell));
    assert!(clock.out(), "{:?}", clock.rect());
    assert!(
        !overlap(clock.rect(), system.rect()),
        "{:?} {:?}",
        clock.rect(),
        system.rect()
    );
    let [p0, p1] = clock.rect();
    assert!(
        p0.x >= 0.0 && p0.y >= 0.0 && p1.x <= 1920.0 && p1.y <= 1080.0,
        "{p0:?} {p1:?}"
    );
}

/// With a line 4 wide round each, as the last test lets them go: their
/// lines keep apart too, rather than lie over each other.
#[test]
fn cards_at_rest_keep_their_lines_apart() {
    let mut shell = shell_on_dp1(&FRAMED.replacen("return { ", "return { border = 4, ", 1));
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0, 300.0), (960.0, 400.0)] {
        shell.moved(POPUP, to);
        play(&mut shell, 0.3);
    }
    shell.released(POPUP, (960.0, 400.0), Button::Left);
    play(&mut shell, 1.5);
    clock_to(&mut shell, (1000.0, 450.0));
    let (clock, system) = (clock_card(&shell), system_card(&shell));
    assert!(clock.out() && system.out());
    let (a, b) = (clock.outline(), system.outline());
    assert!(!overlap(a, b), "{a:?} {b:?}");
    let [p0, p1] = a;
    assert!(
        p0.x >= 0.0 && p0.y >= 0.0 && p1.x <= 1920.0 && p1.y <= 1080.0,
        "{p0:?} {p1:?}"
    );
}

/// The system's panel opened where the clock's is pinned beside the bar
/// hangs from the bar beside it instead.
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
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let (clock, system) = (clock_card(&shell), system_card(&shell));
    assert!(
        !overlap(clock.rect(), system.rect()),
        "{:?} {:?}",
        clock.rect(),
        system.rect()
    );
    assert_eq!(system.rect()[0].y, 44.0, "{:?}", system.rect());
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

// ── To another widget ────────────────────────────────────────────────────────

/// The popup drawn a frame at a time, 60 a second, for `seconds`, with
/// `each` told after every frame of the icons drawn below the bar, where
/// the panels draw theirs.
fn frames(shell: &mut Shell, seconds: f32, mut each: impl FnMut(&Shell, Vec<Drawn>)) {
    let start = Instant::now();
    for i in 1..=(seconds * 60.0) as u32 {
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (1920.0, 1080.0),
            scale: 1.0,
            time: start + std::time::Duration::from_secs_f32(i as f32 / 60.0),
        };
        let ((), icons) = drawn(|| shell.draw_popup(OutputId(1), &mut paint));
        each(
            shell,
            icons.into_iter().filter(|d| d.center.y > 44.0).collect(),
        );
    }
}

fn active_id(shell: &Shell) -> u64 {
    shell.popup.as_ref().unwrap().id()
}

fn arrived(shell: &Shell) -> f32 {
    shell.popup.as_ref().unwrap().arrived()
}

/// Whether widget `name` takes its panel for shown, its graph sliding, as
/// it does from a draw of the panel until it hears that the panel closed.
fn slides(shell: &mut Shell, name: &str) -> bool {
    let surface = panel_surface(shell);
    let w = shell.monitors[&OutputId(1)].panel_widget(surface, name);
    let now = jiff::Zoned::now();
    w.unwrap().next_change(&now) == Some(crate::widgets::graph::SLIDE_EVERY)
}

/// From the system's panel in the bar's first corner to the clock in its
/// last: the same card, open all the way, and at the clock's panel's place
/// and size once there, as if the clock's had opened alone.
#[test]
fn a_click_on_another_widget_moves_the_open_panel_there() {
    let mut shell = system_opened();
    let id = active_id(&shell);
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    frames(&mut shell, 1.0, |shell, _| {
        let p = shell.popup.as_ref().unwrap();
        assert_eq!(p.id(), id);
        assert!(!p.closing() && p.pose().grow > 0.99, "{:?}", p.pose());
        assert!(shell.others.is_empty(), "nothing folds beside it");
    });
    assert!(shell.loose());
    let mut alone = shell_on_dp1(FRAMED);
    click_on_bar(&mut alone, "clock");
    play(&mut alone, 1.5);
    assert_eq!(card_rect(&shell), card_rect(&alone));
}

/// As from a key bound to `tonish msg clock open`.
#[test]
fn a_message_opening_another_panel_moves_the_open_one() {
    let mut shell = system_opened();
    let id = active_id(&shell);
    assert_eq!(shell.message("clock open").text, "ok");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert_eq!(active_id(&shell), id);
    assert!(shell.others.is_empty());
    assert!(arrived(&shell) < 0.01, "on its way");
}

/// The clock's panel pulled along the bar by its grip and let go there is
/// pinned under the bar, where the user put it.
#[test]
fn a_pinned_panel_stays_and_the_next_one_opens_beside_it() {
    let mut shell = shell_on_dp1(FRAMED);
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    shell.pressed(POPUP, grip, Button::Left);
    for x in [grip.0 - 100.0, grip.0 - 200.0] {
        shell.moved(POPUP, (x, grip.1 + 20.0));
        play(&mut shell, 0.2);
    }
    shell.released(POPUP, (grip.0 - 200.0, grip.1 + 20.0), Button::Left);
    play(&mut shell, 1.5);
    let clock = clock_card(&shell);
    assert!(clock.pinned() && !clock.out(), "{:?}", clock.rect());
    let (id, rect) = (clock.id(), clock.rect());
    click_on_bar(&mut shell, "system");
    play(&mut shell, 1.5);
    assert_eq!(shell.content, Content::Widget("system"));
    assert_ne!(active_id(&shell), id);
    let clock = clock_card(&shell);
    assert_eq!((clock.id(), clock.rect()), (id, rect));
    assert!(clock.pinned());
}

/// The power menu comes out of the monitor's right edge, round a corner
/// from the bar, which no card turns: either way, one card folds while the
/// other grows.
#[test]
fn the_power_menu_out_of_the_right_edge_folds_and_grows_as_before() {
    use crate::widgets::power;
    let mut shell = shell_on_dp1(
        r#"return { widgets = { left = { "clock" }, center = {}, right = { "power" } } }"#,
    );
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    let clock = active_id(&shell);
    click_on_bar(&mut shell, power::NAME);
    assert_eq!(shell.content, Content::Widget(power::NAME));
    assert_ne!(active_id(&shell), clock);
    assert!(clock_card(&shell).closing());
    play(&mut shell, 1.5);
    let menu = active_id(&shell);
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert_ne!(active_id(&shell), menu);
    assert!(card_of(&shell, power::NAME).closing());
}

/// Already on its way back into the bar, the system's panel folds on, and
/// the clock's grows beside it.
#[test]
fn a_click_while_the_panel_folds_opens_a_new_one() {
    let mut shell = system_opened();
    let id = active_id(&shell);
    shell.popup_dismissed();
    play(&mut shell, 0.05);
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert_ne!(active_id(&shell), id);
    assert!(system_card(&shell).closing());
}

/// The system's panel is drawn as the card starts on its way, fainter at
/// each frame, and is gone by two thirds of the way.
#[test]
fn the_old_panel_fades_out_as_the_card_starts_to_move() {
    let mut shell = system_opened();
    let (_, icons) = drawn(|| paint(&mut shell, POPUP));
    let full = alpha(&icons, Symbol::Cpu).expect("the system's panel draws its CPU");
    click_on_bar(&mut shell, "clock");
    let mut out = Vec::new();
    frames(&mut shell, 1.0, |shell, icons| {
        out.push((arrived(shell), alpha(&icons, Symbol::Cpu)));
    });
    let shown: Vec<_> = out.iter().map_while(|&(_, a)| a).collect();
    assert!(shown.len() >= 2, "{out:?}");
    assert!(shown[0] <= full, "{out:?}");
    assert!(shown.windows(2).all(|a| a[1] <= a[0]), "{out:?}");
    assert!(shown.last() < shown.first(), "{out:?}");
    let (gone, _) = out[shown.len()];
    assert!(gone < 0.7, "{out:?}");
    assert!(
        out[shown.len()..].iter().all(|&(_, a)| a.is_none()),
        "{out:?}"
    );
}

/// The clock's panel shows only past a quarter of the way, stronger at
/// each frame, and as strongly as it shows opened alone once there.
#[test]
fn the_new_panel_fades_in_as_the_card_settles() {
    let mut alone = shell_on_dp1(FRAMED);
    click_on_bar(&mut alone, "clock");
    play(&mut alone, 1.5);
    let (_, icons) = drawn(|| paint(&mut alone, POPUP));
    let full = alpha(&icons, Symbol::Clock).expect("the clock's panel draws its clock");
    let mut shell = system_opened();
    click_on_bar(&mut shell, "clock");
    let mut came = Vec::new();
    frames(&mut shell, 1.0, |shell, icons| {
        came.push((arrived(shell), alpha(&icons, Symbol::Clock)));
    });
    let first = came.iter().position(|(_, a)| a.is_some()).unwrap();
    assert!(came[first].0 > 0.25, "{came:?}");
    let shown: Vec<_> = came[first..].iter().map(|&(_, a)| a.unwrap()).collect();
    assert!(shown.windows(2).all(|a| a[1] >= a[0]), "{came:?}");
    assert!(shown[0] < full && shown.last() == Some(&full), "{came:?}");
}

/// The one fades out as the other fades in: at every frame, the two
/// together show as strongly as one panel alone, where they showed
/// neither for a frame or two half way.
#[test]
fn moving_between_panels_never_shows_an_empty_card() {
    let mut alone = shell_on_dp1(FRAMED);
    click_on_bar(&mut alone, "clock");
    play(&mut alone, 1.5);
    let (_, icons) = drawn(|| paint(&mut alone, POPUP));
    let clock = f32::from(alpha(&icons, Symbol::Clock).unwrap());
    let mut shell = system_opened();
    let (_, icons) = drawn(|| paint(&mut shell, POPUP));
    let cpu = f32::from(alpha(&icons, Symbol::Cpu).unwrap());
    click_on_bar(&mut shell, "clock");
    let mut seen = Vec::new();
    frames(&mut shell, 1.0, |shell, icons| {
        let share = |s, full| alpha(&icons, s).map_or(0.0, |a| f32::from(a) / full);
        seen.push((
            arrived(shell),
            share(Symbol::Cpu, cpu) + share(Symbol::Clock, clock),
        ));
    });
    assert!(seen.iter().all(|&(_, shows)| shows > 0.9), "{seen:?}");
}

/// The system's widget hears that its panel closed only once the panel
/// has faded out: told while the panel was still drawn, it would take it
/// for shown again, and keep its graph sliding with nothing to show.
#[test]
fn the_old_panel_goes_once_it_has_faded_out() {
    let mut shell = system_opened();
    assert!(slides(&mut shell, "system"));
    let id = active_id(&shell);
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.leaving, Some((Content::Widget("system"), id)));
    frames(&mut shell, 1.0, |_, _| {});
    assert_eq!(shell.leaving, None);
    assert!(!slides(&mut shell, "system"));
}

#[test]
fn a_fold_while_moving_drops_the_old_panel() {
    let mut shell = system_opened();
    click_on_bar(&mut shell, "clock");
    frames(&mut shell, 2.0 / 60.0, |_, _| {});
    assert!(shell.leaving.is_some());
    shell.popup_dismissed();
    assert_eq!(shell.leaving, None);
    frames(&mut shell, 1.0, |_, icons| {
        assert_eq!(alpha(&icons, Symbol::Cpu), None);
    });
    assert!(!slides(&mut shell, "system"));
}

/// Sent on to the clock before the system's panel has faded out, the card
/// goes on fading that one out, and the GPU's, which it was going to show,
/// never shows.
#[test]
fn moved_on_before_the_old_panel_has_faded_the_card_fades_that_one_out() {
    let mut shell = system_opened();
    let id = active_id(&shell);
    click_on_bar(&mut shell, "gpu");
    frames(&mut shell, 1.0 / 60.0, |_, _| {});
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert_eq!(shell.leaving, Some((Content::Widget("system"), id)));
    let mut old = Vec::new();
    frames(&mut shell, 1.0, |_, icons| {
        assert_eq!(alpha(&icons, Symbol::Gpu), None);
        old.push(alpha(&icons, Symbol::Cpu));
    });
    assert!(old[0].is_some(), "{old:?}");
}

/// Sent back to the system's widget before its panel has faded out, the
/// card shows it again, and the widget never hears that it closed.
#[test]
fn sent_back_on_its_way_the_card_shows_the_first_panel_again() {
    let mut shell = system_opened();
    let (id, rect) = (active_id(&shell), card_rect(&shell));
    click_on_bar(&mut shell, "clock");
    frames(&mut shell, 2.0 / 60.0, |_, _| {});
    click_on_bar(&mut shell, "system");
    assert_eq!(shell.content, Content::Widget("system"));
    assert_eq!(shell.leaving, None);
    frames(&mut shell, 1.0, |_, _| {});
    assert_eq!((active_id(&shell), card_rect(&shell)), (id, rect));
    assert!(slides(&mut shell, "system"));
}

// ── Beside a short bar ───────────────────────────────────────────────────────

/// A bar 1800 long, from 60 to 1860, 22 thick, which hangs from a frame 6
/// wide whose sides curve into its top with a radius of 10, with the
/// system's figures at its start: their panel, 440 wide and 246 deep,
/// opens in the corner between the bar and the frame's left side, from 6
/// to 446. Between the bar's end, the frame's top and side and the card's
/// top lies a pocket from 6 to 60 along and from 6 to 22 down.
const BESIDE_A_SHORT_BAR: &str = r#"return {
    widgets = { left = { "system" }, center = {}, right = { "clock" } },
    bar = { length = 1800, thickness = 22, inverse_radius = 8 },
    frame = { width = 6, inverse_radius = 10 } }"#;

/// Points inside that pocket.
const POCKET: [(f32, f32); 3] = [(20.0, 14.0), (40.0, 9.0), (57.0, 19.0)];

/// How far the ends of the bar the active card opened from run on toward
/// the frame's sides, from where the cards are drawn now.
fn reach(shell: &Shell) -> (f32, f32) {
    let card = shell.popup.as_ref().unwrap();
    let m = &shell.monitors[&DP1];
    let look = liquid::Look::new(&m.config, &m.animation());
    shell.bar_reach(DP1, &card.bar().unwrap(), &look)
}

/// Whether the popup covers the whole pocket.
fn pocket_filled(shell: &mut Shell) -> bool {
    let scene = paint(shell, POPUP);
    POCKET.iter().all(|&(x, y)| covered(&scene, x, y))
}

#[test]
fn a_card_docked_beside_a_short_bar_leaves_no_pocket() {
    let mut shell = shell_on_dp1(BESIDE_A_SHORT_BAR);
    click_on_bar(&mut shell, "system");
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (6.0, 22.0, 446.0, 268.0));
    assert!(pocket_filled(&mut shell));
    // To the frame's side, from the bar's end, and the bar's other end,
    // with no card beside it, stays where it is.
    assert_eq!(reach(&shell), (60.0 - 6.0, 0.0));
    let scene = paint(&mut shell, POPUP);
    assert!(covered(&scene, 1859.0, 14.0) && !covered(&scene, 1861.0, 14.0));
}

/// As the card opens into the corner, the bar's end runs on with its side,
/// never past it, to the frame's side, and draws back as the card folds,
/// with nothing left once the card has gone.
#[test]
fn the_bar_s_end_follows_the_card_into_the_corner_and_back() {
    let mut shell = shell_on_dp1(BESIDE_A_SHORT_BAR);
    click_on_bar(&mut shell, "system");
    let side = |shell: &Shell| {
        let card = shell.popup.as_ref().unwrap();
        let m = &shell.monitors[&DP1];
        let look = liquid::Look::new(&m.config, &m.animation());
        liquid::drawn_box(&card.edge, &look, &card.pose())[0].x
    };
    let mut ends = Vec::new();
    frames(&mut shell, 1.5, |shell, _| {
        ends.push((60.0 - reach(shell).0, side(shell)))
    });
    let past = |end: f32, side: f32| end < side.clamp(6.0, 60.0) - 1e-3;
    assert!(!ends.iter().any(|&(end, side)| past(end, side)), "{ends:?}");
    assert!(
        ends.iter().any(|&(end, _)| end > 6.0 && end < 60.0),
        "{ends:?}"
    );
    assert_eq!(ends.last().map(|&(end, _)| end), Some(6.0), "{ends:?}");
    shell.key(POPUP, Key::Escape);
    let mut back = Vec::new();
    frames(&mut shell, 2.0, |shell, _| {
        if shell.popup.is_some() {
            back.push(60.0 - reach(shell).0);
        }
    });
    assert_eq!(shell.popup(), None);
    assert!(back.windows(2).all(|w| w[1] >= w[0] - 1e-3), "{back:?}");
    assert!(back.iter().any(|&end| end > 6.0 && end < 60.0), "{back:?}");
    assert_eq!(back.last(), Some(&60.0), "{back:?}");
}

/// Docked to the frame's side below the bar, and held up its side against
/// the bar's edge, the card fills the pocket from its own edge too.
#[test]
fn a_card_on_the_side_against_the_bar_fills_the_pocket_too() {
    let mut shell = shell_on_dp1(BESIDE_A_SHORT_BAR);
    click_on_bar(&mut shell, "system");
    play(&mut shell, 1.5);
    // Pulled off the bar, and let go with its top at 67 beside the side.
    let grip = grip(&shell);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0 + 300.0, 500.0), (356.0, 176.0), (256.0, 76.0)] {
        for _ in 0..10 {
            shell.moved(POPUP, to);
            play(&mut shell, 0.03);
        }
    }
    shell.released(POPUP, (256.0, 76.0), Button::Left);
    play(&mut shell, 1.5);
    assert_eq!(shell.popup.as_ref().unwrap().edge.side, Side::Right);
    assert_eq!(card_rect(&shell), (6.0, 67.0, 446.0, 313.0));
    assert_eq!(reach(&shell), (0.0, 0.0));
    assert!(!pocket_filled(&mut shell));
    // Up the side by its grip, until its top is at the bar's edge.
    let from = (256.0, 76.0);
    shell.pressed(POPUP, from, Button::Left);
    for k in 1..=20 {
        shell.moved(POPUP, (from.0, from.1 - 62.0 * k as f32 / 20.0));
        play(&mut shell, 0.03);
    }
    assert_eq!(shell.popup.as_ref().unwrap().edge.side, Side::Right);
    assert_eq!(card_rect(&shell).1, 22.0);
    assert_eq!(reach(&shell).0, 60.0 - 6.0);
    assert!(pocket_filled(&mut shell));
}

/// With a gap, the strip above the bar runs on round its end and closes
/// nothing off; spanning the monitor, the bar has no end beside a side,
/// and draws itself.
#[test]
fn a_spanning_or_gapped_bar_never_reaches() {
    let opened = |bar: &str| {
        let with = format!("inverse_radius = 8, {bar}");
        let mut shell = shell_on_dp1(&BESIDE_A_SHORT_BAR.replace("inverse_radius = 8", &with));
        click_on_bar(&mut shell, "system");
        play(&mut shell, 1.5);
        assert_eq!(card_rect(&shell).0, 6.0, "{bar}");
        shell
    };
    assert_eq!(reach(&opened("gap = 4")), (0.0, 0.0));
    assert_eq!(opened("length = 0").popup.unwrap().bar(), None);
}

// ── At a fractional scale ────────────────────────────────────────────────────

/// At a `scale` of 1.25, on a monitor 1536 × 864 of tonish's pixels,
/// below a bar 22 thick that spans it, whose edge lands at 22.4 while the
/// sides start at 22: the system's panel, 440 wide, docked to the right
/// side and moved up it by its grip, stays on the side, stops against the
/// bar and docks in the corner, melted into the bar too.
#[test]
fn at_a_fractional_scale_a_card_moved_up_the_side_docks_in_the_corner() {
    let mut shell = shell_on_dp1(
        r#"return { scale = 1.25,
            widgets = { left = { "system" }, center = {}, right = { "clock" } },
            bar = { thickness = 22, inverse_radius = 0 },
            frame = { width = 0, inverse_radius = 0 },
            corners = { radius = 10 },
            panel = { radius = 8, inverse_radius = 8 } }"#,
    );
    click_on_bar(&mut shell, "system");
    play(&mut shell, 1.5);
    // Pulled off the bar, and let go with its middle where it sits against
    // the right side.
    let grip = grip(&shell);
    shell.pressed(POPUP, grip, Button::Left);
    for to in [(grip.0, 400.0), (1316.0, 400.0)] {
        for _ in 0..10 {
            shell.moved(POPUP, to);
            play(&mut shell, 0.03);
        }
    }
    shell.released(POPUP, (1316.0, 400.0), Button::Left);
    play(&mut shell, 1.5);
    assert_eq!(shell.popup.as_ref().unwrap().edge.side, Side::Left);
    assert_eq!(card_rect(&shell).2, 1536.0);
    // Up the side by its grip, far past the bar, and held there.
    let (x, y) = (1316.0, card_rect(&shell).1 + 9.0);
    shell.pressed(POPUP, (x, y), Button::Left);
    for k in 1..=30 {
        shell.moved(POPUP, (x, y - 600.0 * k as f32 / 30.0));
        play(&mut shell, 0.03);
        let card = shell.popup.as_ref().unwrap();
        assert!(
            card.edge.side == Side::Left && !card.out(),
            "{k}: {:?}",
            card.edge
        );
    }
    play(&mut shell, 0.5);
    shell.released(POPUP, (x, y - 600.0), Button::Left);
    play(&mut shell, 1.5);
    let card = shell.popup.as_ref().unwrap();
    assert!(
        card.edge.side == Side::Left && !card.out(),
        "{:?}",
        card.edge
    );
    let (left, top, right, _) = card_rect(&shell);
    assert_eq!((top, right), (22.0, 1536.0));
    // Beside its side, the curve into the bar's edge, and below that curve
    // nothing.
    let scene = paint(&mut shell, POPUP);
    assert!(covered(&scene, left - 2.0, 24.4) && !covered(&scene, left - 2.0, 34.4));
}
