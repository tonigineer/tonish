use engine::{Cursor, Key, PopupSpec};
use renderer::Point;

use super::*;
use crate::panel::Anchor;

#[test]
fn a_right_click_on_a_bar_along_the_top_hangs_the_settings_below_it() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.popup(), None);
    shell.pressed(bar(), (400.5, 20.0), Button::Right);
    // Over the whole monitor, the card centred on the click, below the
    // bar along the monitor's top.
    let want = PopupSpec {
        parent: (OutputId(1), SurfaceId(0)),
        at: (0, 0),
        size: (1920, 1080),
        grab: true,
        on_demand: false,
        input: Some((120, 44, 561, 400)),
        parent_at: (0, 0),
    };
    assert_eq!(shell.popup(), Some(want));
}

#[test]
fn a_right_click_on_a_bar_down_the_left_hangs_the_settings_right_of_it() {
    let mut shell =
        shell_on_dp1("return { bar = { orientation = Orientation.Vertical, thickness = 30 } }");
    shell.pressed(bar(), (12.0, 300.0), Button::Right);
    assert_eq!(card(&shell), (30, 100, 560, 400));
}

#[test]
fn a_bar_along_the_bottom_has_the_settings_above_it() {
    let mut shell = shell_on_dp1(SHIPPED);
    let mut monitor = shell.monitors.remove(&OutputId(1)).unwrap();
    monitor.screen.panels[0].anchor = Anchor::Bottom;
    shell.monitors.insert(OutputId(1), monitor);
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
    let (_, y, _, h) = card(&shell);
    assert_eq!(y + h, 1080 - 44);
}

#[test]
fn hanging_settings_cover_the_bars_border() {
    let mut shell = shell_on_dp1("return { border = 1.5 }");
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
    let scene = play(&mut shell, 1.0);
    // The line's liquid reaches up over the bar's own line.
    assert_eq!(scene.shapes[0].bounds()[0].y, 44.0 - 2.0);
}

#[test]
fn near_the_panels_start_the_settings_stay_on_it() {
    let shell = opening(5.0);
    // Clear of the concave corner's room of 14 beside the card.
    assert_eq!(card(&shell).0, 14);
}

/// On a bar 1000 long, with its concave corners and rounded ends, and
/// the settings' own concave corners of 14.
#[test]
fn near_a_shorter_bars_end_the_settings_stay_under_its_straight_edge() {
    let mut shell =
        shell_on_dp1("return { bar = { length = 1000, radius = 12, inverse_radius = 20 } }");
    // The bar's surface is 1040 long, in the middle of the monitor from
    // 440: 20 of room at each end, then 12 of rounded corner, so its
    // straight inner edge runs from 32 to 1008 on it.
    shell.pressed(bar(), (1000.0, 20.0), Button::Right);
    assert_eq!(card(&shell).0 - 440, 1008 - 14 - 560);
    shell.pressed(bar(), (21.0, 20.0), Button::Right);
    assert_eq!(card(&shell).0 - 440, 32 + 14);
}

#[test]
fn on_a_bar_too_short_for_them_the_settings_hang_from_its_middle() {
    let mut shell = shell_on_dp1("return { bar = { length = 200 } }");
    shell.pressed(bar(), (150.0, 20.0), Button::Right);
    assert_eq!(card(&shell), ((1920 - 560) / 2, 44, 560, 400));
}

#[test]
fn a_click_beside_the_card_folds_the_settings_back() {
    let mut shell = opening(400.0);
    // Left of the card, which runs from 120.
    shell.pressed(On::Popup, (100.0, 100.0), Button::Left);
    assert!(folding(&shell));
}

#[test]
fn a_click_outside_the_settings_that_reaches_them_folds_them_back() {
    let mut shell = opening(400.0);
    shell.pressed(On::Popup, (-105.9, 17.2), Button::Right);
    assert!(folding(&shell));
}

#[test]
fn another_click_on_a_panel_folds_the_settings_back() {
    let mut shell = opening(400.0);
    shell.pressed(bar(), (300.0, 20.0), Button::Left);
    assert!(folding(&shell));
}

#[test]
fn a_click_inside_the_settings_keeps_them_open() {
    let mut shell = opening(400.0);
    shell.pressed(On::Popup, (300.0, 150.0), Button::Left);
    assert!(shell.popup().unwrap().grab);
}

#[test]
fn escape_and_a_click_outside_tonish_fold_the_settings_back() {
    let mut shell = opening(400.0);
    shell.key(Key::Escape);
    assert!(folding(&shell));
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
    shell.popup_dismissed();
    assert!(folding(&shell));
}

#[test]
fn folding_back_draws_its_first_frame_at_once() {
    let mut shell = opened(400.0);
    shell.key(Key::Escape);
    assert_eq!(shell.to_redraw(), Redraw::Surfaces(vec![On::Popup]));
}

#[test]
fn folding_back_leaves_waves_before_the_settings_are_gone() {
    let mut shell = opened(400.0);
    shell.key(Key::Escape);
    // Some 0.15 s after the card went in: the bar's edge rises in crests
    // a pixel out of it, beside where the card was.
    let scene = play(&mut shell, 0.35);
    let edge = &scene.shapes[0];
    let crests = (200..600)
        .filter(|&x| edge.distance(Point::new(x as f32, 45.0)) < 0.0)
        .count();
    assert!(crests > 0 && crests < 400, "{crests} pixels a pixel out");
    assert!(shell.popup().is_some());
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

#[test]
fn the_settings_animate_only_while_they_move() {
    let mut shell = opening(400.0);
    assert!(shell.animating(On::Popup));
    play(&mut shell, 1.0);
    assert!(!shell.animating(On::Popup));
    assert!(!shell.animating(bar()));
}

#[test]
fn settings_the_engine_closed_stay_closed() {
    let mut shell = opening(400.0);
    shell.popup_closed();
    assert_eq!(shell.popup(), None);
}

#[test]
fn opened_the_card_fills_its_part_of_the_settings() {
    let mut shell = opening(400.0);
    let scene = play(&mut shell, 1.0);
    let card = &scene.shapes[0];
    // From the bar's edge at 44, 400 deep.
    assert!(card.distance(Point::new(400.0, 244.0)) < 0.0);
    assert!(card.distance(Point::new(400.0, 443.5)) < 0.0);
    assert!(card.distance(Point::new(400.0, 444.5)) > 0.0);
}

#[test]
fn opening_the_card_starts_as_a_drop_narrower_than_it_is_deep() {
    let mut shell = opening(400.0);
    // A few frames in, about a quarter of the way.
    let scene = play(&mut shell, 0.05);
    let card = &scene.shapes[0];
    let deep = (44..300)
        .filter(|&y| card.distance(Point::new(400.0, y as f32)) < 0.0)
        .count();
    let wide = (0..1920)
        .filter(|&x| card.distance(Point::new(x as f32, 46.0)) < 0.0)
        .count();
    assert!(
        deep > 0 && wide < settings::Metrics::default().size().0 as usize,
        "{deep} deep, {wide} wide"
    );
}

#[test]
fn the_grip_pulls_the_card_off_the_bar() {
    let mut shell = opened(400.0);
    shell.pressed(On::Popup, (400.0, 53.0), Button::Left);
    assert_eq!(shell.cursor(On::Popup, (400.0, 53.0)), Cursor::Grabbing);
    for y in (53..700).step_by(20) {
        shell.moved(On::Popup, (400.0, y as f32));
        play(&mut shell, 1.0 / 60.0);
    }
    shell.released(On::Popup, (400.0, 700.0), Button::Left);
    play(&mut shell, 1.0);
    // Free of the bar, low on the monitor, it holds no grab.
    let popup = shell.popup().unwrap();
    assert!(!popup.grab);
    assert!(card(&shell).1 > 400, "{:?}", card(&shell));
}

#[test]
fn pinned_only_a_click_on_its_pin_closes_the_card() {
    let mut shell = shell_on_dp1("return { frame = { width = 8 } }");
    let bar = panel_on(&mut shell);
    shell.pressed(bar, (400.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    // Off the bar by its grip, and to the frame's left side, where it
    // docks, from 8 to 568, its top at 500.
    shell.pressed(On::Popup, (400.0, 53.0), Button::Left);
    for (x, y) in [
        (400.0, 300.0),
        (400.0, 600.0),
        (300.0, 550.0),
        (178.0, 509.0),
    ] {
        shell.moved(On::Popup, (x, y));
        play(&mut shell, 0.2);
    }
    shell.released(On::Popup, (178.0, 509.0), Button::Left);
    play(&mut shell, 1.5);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    let docked = card(&shell);
    // Clicks on the bar, with either button, leave it be.
    shell.pressed(bar, (900.0, 20.0), Button::Left);
    shell.pressed(bar, (900.0, 20.0), Button::Right);
    play(&mut shell, 0.5);
    assert_eq!(card(&shell), docked);
    // Its pin, 16 in from its top right corner, closes it.
    let pin = (568.0 - 16.0, 500.0 + 16.0);
    shell.pressed(On::Popup, pin, Button::Left);
    shell.released(On::Popup, pin, Button::Left);
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// Pulled off the bar and dragged back onto it by the grip, the card
/// holds no grab, and takes it again at the next press on the grip.
#[test]
fn docked_again_by_its_grip_it_takes_the_grab_at_the_next_press() {
    // In the middle of the bar, out of a neck's reach of the monitor's
    // sides, which a card off the bar would dock to.
    let mut shell = opened(960.0);
    let drag = |shell: &mut Shell, from: f32, to: f32| {
        shell.pressed(On::Popup, (960.0, from), Button::Left);
        for i in 1..=30 {
            let y = from + (to - from) * i as f32 / 30.0;
            shell.moved(On::Popup, (960.0, y));
            play(shell, 1.0 / 60.0);
        }
        shell.released(On::Popup, (960.0, to), Button::Left);
        play(shell, 1.5);
    };
    drag(&mut shell, 53.0, 700.0);
    assert!(!shell.popup().unwrap().grab);
    let grip = card(&shell).1 as f32 + 9.0;
    drag(&mut shell, grip, 60.0);
    assert_eq!(card(&shell).1, 44, "{:?}", card(&shell));
    assert!(!shell.popup().unwrap().grab);
    shell.pressed(On::Popup, (960.0, 53.0), Button::Left);
    assert!(shell.popup().unwrap().grab);
}

#[test]
fn the_grip_goes_dark_as_the_pointer_leaves_the_card() {
    let mut shell = opened(400.0);
    shell.moved(On::Popup, (400.0, 53.0));
    assert_eq!(shell.popup.as_ref().unwrap().pose().grip, 0.5);
    shell.to_redraw();
    shell.left(On::Popup);
    assert_eq!(shell.popup.as_ref().unwrap().pose().grip, 0.0);
    assert_eq!(shell.to_redraw(), Redraw::Surfaces(vec![On::Popup]));
}

/// The settings opened in the middle of a bar 44 thick across the top,
/// then its full screen button, left of the close button.
#[test]
fn the_settings_cover_the_monitor_on_their_own_and_go_back_to_a_panel() {
    let mut shell = opened(800.0);
    assert_eq!(card_rect(&shell), (520.0, 44.0, 1080.0, 444.0));
    shell.pressed(On::Popup, (1080.0 - 56.0, 44.0 + 38.0), Button::Left);
    play(&mut shell, 1.0);
    // All of it, the bar too, joined to no edge, and no grip to pull.
    assert_eq!(card_rect(&shell), (0.0, 0.0, 1920.0, 1080.0));
    let p = shell.popup.as_ref().unwrap();
    assert!(!p.pose().joined && !p.pinned());
    assert!(!p.on_grip((960.0, 9.0)));
    // A panel again where it hung before.
    shell.pressed(On::Popup, (1920.0 - 56.0, 38.0), Button::Left);
    play(&mut shell, 1.0);
    assert_eq!(card_rect(&shell), (520.0, 44.0, 1080.0, 444.0));
    assert!(shell.popup.as_ref().unwrap().pose().joined);
    // Left covering it, opened again, a panel all the same, where the
    // right-click was.
    shell.pressed(On::Popup, (1080.0 - 56.0, 44.0 + 38.0), Button::Left);
    play(&mut shell, 1.0);
    shell.close();
    play(&mut shell, 2.0);
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    assert_eq!(card_rect(&shell), (120.0, 44.0, 680.0, 444.0));
}

/// Filling the monitor, the settings stay for a click elsewhere, on a bar
/// or another monitor, as a window does, and close only from themselves.
/// They hold no grab, which would keep every click for them, and take the
/// keyboard when clicked.
#[test]
fn filling_the_monitor_the_settings_stay_for_clicks_elsewhere_and_take_keys_on_demand() {
    let mut shell = opened(800.0);
    assert!(shell.popup().unwrap().grab);
    shell.pressed(On::Popup, (1080.0 - 56.0, 44.0 + 38.0), Button::Left);
    play(&mut shell, 1.0);
    let spec = shell.popup().unwrap();
    assert!(!spec.grab && spec.on_demand);
    shell.pressed(bar(), (300.0, 20.0), Button::Left);
    shell.popup_dismissed();
    play(&mut shell, 0.5);
    assert!(!folding(&shell) && !shell.popup.as_ref().unwrap().closing());
    shell.key(Key::Escape);
    assert!(shell.popup.as_ref().unwrap().closing());
}

/// The settings opened in the middle of the bar, the clock's format's
/// field shown, which a press types into. Escape leaves the field, and then
/// the panel.
#[test]
fn while_a_field_is_typed_into_it_takes_the_keys_escape_too() {
    let mut shell = opened(960.0);
    let card = shell.popup.as_ref().unwrap().rect();
    let at = shell.settings.field_on("clock.format", card);
    shell.pressed(On::Popup, at, Button::Left);
    assert!(shell.settings.editing());
    shell.key(Key::Escape);
    assert!(!shell.settings.editing());
    assert!(!shell.popup.as_ref().unwrap().closing());
    shell.key(Key::Escape);
    assert!(shell.popup.as_ref().unwrap().closing());
}

/// Filling the monitor, they show what a setting does in an animation,
/// which keeps them drawing, at most at 60 frames a second, until they
/// are a panel again.
#[test]
fn covering_the_monitor_the_settings_run_the_motions_animation_while_in_sight() {
    let mut shell = opened(800.0);
    assert!(!shell.animating(On::Popup));
    shell.pressed(On::Popup, (1080.0 - 56.0, 44.0 + 38.0), Button::Left);
    play(&mut shell, 2.0);
    // Its sections folded, nothing runs.
    assert!(!shell.animating(On::Popup));
    shell
        .settings
        .show("animation.wobble.amount", (1920.0, 1080.0));
    play(&mut shell, 1.0);
    assert!(shell.animating(On::Popup));
    assert_eq!(shell.max_fps(On::Popup), Some(DEMO_FPS));
    shell.pressed(On::Popup, (1920.0 - 56.0, 38.0), Button::Left);
    assert!(!shell.demo());
    play(&mut shell, 3.0);
    assert!(!shell.animating(On::Popup));
    assert_eq!(shell.max_fps(On::Popup), None);
}

/// Beside a bar down the left side too.
#[test]
fn beside_a_bar_down_the_side_the_settings_cover_the_monitor_too() {
    let mut shell = shell_on_dp1("return { bar = { orientation = Orientation.Vertical } }");
    shell.pressed(bar(), (20.0, 540.0), Button::Right);
    play(&mut shell, 1.0);
    let (_, y0, x1, _) = card_rect(&shell);
    shell.pressed(On::Popup, (x1 - 56.0, y0 + 38.0), Button::Left);
    play(&mut shell, 1.0);
    assert_eq!(card_rect(&shell), (0.0, 0.0, 1920.0, 1080.0));
}
