use engine::{Cursor, Key, PopupSpec};
use renderer::Point;

use super::*;
use crate::panel::Anchor;

#[test]
fn a_click_on_a_widget_on_a_bar_along_the_top_hangs_its_panel_below_it() {
    let mut shell = shell_on_dp1(&clock_and(""));
    assert_eq!(shell.popup(), None);
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    // Over the whole monitor, the card centred on the widget, below the
    // bar along the monitor's top.
    let want = PopupSpec {
        parent: (OutputId(1), SurfaceId(0)),
        at: (0, 0),
        size: (1920, 1080),
        grab: true,
        on_demand: false,
        input: vec![(740, 44, 440, 295)],
        parent_at: (0, 0),
    };
    assert_eq!(shell.popup(), Some(want));
}

#[test]
fn a_click_on_a_widget_on_a_bar_down_the_left_hangs_its_panel_right_of_it() {
    let shell = panel_opening_on(&clock_and(
        "bar = { orientation = Orientation.Vertical, thickness = 30 }",
    ));
    // 295 deep from 392.5, centred down the monitor, which the input
    // covers to the whole pixel at either end.
    assert_eq!(card(&shell), (30, 392, 440, 296));
}

#[test]
fn a_bar_along_the_bottom_has_its_panels_above_it() {
    let mut shell = shell_on_dp1(&clock_and(""));
    let mut monitor = shell.monitors.remove(&OutputId(1)).unwrap();
    monitor.screen.panels[0].anchor = Anchor::Bottom;
    shell.monitors.insert(OutputId(1), monitor);
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    let (_, y, _, h) = card(&shell);
    assert_eq!(y + h, 1080 - 44);
}

#[test]
fn a_hanging_card_covers_the_bars_border() {
    let mut shell = panel_opening_on(&clock_and("border = 1.5"));
    let scene = play(&mut shell, 1.0);
    // The line's liquid reaches up as far as the bar's own line, and the
    // fill over it to the whole pixel past it, the edge's overlap.
    assert_eq!(scene.shapes[0].bounds()[0].y, 44.0 - 1.5);
    assert_eq!(scene.shapes[1].bounds()[0].y, 44.0 - 2.0);
}

/// Against the monitor's side, as a card let go there settles, rather than
/// kept off it by its concave corner's room of 14, which left a sliver of
/// the bar beside it.
#[test]
fn near_the_panels_start_a_card_sits_flush_against_the_monitor_s_side() {
    let source = r#"return { widgets = { left = { "clock" }, center = {}, right = {} } }"#;
    let shell = panel_opening_on(source);
    assert_eq!(card(&shell).0, 0);
}

/// On a bar 1000 long, with its concave corners and rounded ends, and
/// the card's own concave corners of 14.
#[test]
fn near_a_shorter_bars_end_a_card_stays_under_its_straight_edge() {
    let at_the = |part: &str| {
        let source = format!(
            r#"return {{ widgets = {{ left = {{}}, center = {{}}, right = {{}}, {part} = {{ "clock" }} }},
                bar = {{ length = 1000, radius = 12, inverse_radius = 20 }} }}"#
        );
        card(&panel_opening_on(&source)).0
    };
    // The bar's surface is 1040 long, in the middle of the monitor from
    // 440: 20 of room at each end, then 12 of rounded corner, so its
    // straight inner edge runs from 32 to 1008 on it.
    assert_eq!(at_the("right") - 440, 1008 - 14 - 440);
    assert_eq!(at_the("left") - 440, 32 + 14);
}

#[test]
fn on_a_bar_too_short_for_it_a_card_hangs_from_its_middle() {
    let source = r#"return { widgets = { left = { "clock" }, center = {}, right = {} },
        bar = { length = 200 } }"#;
    let shell = panel_opening_on(source);
    assert_eq!(card(&shell), ((1920 - 440) / 2, 44, 440, 295));
}

#[test]
fn a_click_beside_the_card_folds_it_back() {
    let mut shell = panel_opening();
    // Left of the card, which runs from 740.
    shell.pressed(POPUP, (100.0, 100.0), Button::Left);
    assert!(folding(&shell));
}

#[test]
fn a_click_outside_the_card_that_reaches_it_folds_it_back() {
    let mut shell = panel_opening();
    shell.pressed(POPUP, (-105.9, 17.2), Button::Right);
    assert!(folding(&shell));
}

#[test]
fn another_click_on_a_panel_folds_the_card_back() {
    let mut shell = panel_opening();
    shell.pressed(bar(), (300.0, 20.0), Button::Left);
    assert!(folding(&shell));
}

#[test]
fn a_click_inside_the_card_keeps_it_open() {
    let mut shell = panel_opening();
    shell.pressed(POPUP, (960.0, 250.0), Button::Left);
    assert!(shell.popup().unwrap().grab);
}

#[test]
fn escape_and_a_click_outside_tonish_fold_the_card_back() {
    let mut shell = panel_opening();
    shell.key(POPUP, Key::Escape);
    assert!(folding(&shell));
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    shell.popup_dismissed();
    assert!(folding(&shell));
}

#[test]
fn folding_back_draws_its_first_frame_at_once() {
    let mut shell = panel_opened();
    // The bar the clock is on, drawn as the panel opened.
    shell.to_redraw();
    shell.key(POPUP, Key::Escape);
    assert_eq!(shell.to_redraw(), Redraw::Surfaces(vec![POPUP]));
}

#[test]
fn folding_back_leaves_waves_before_the_card_is_gone() {
    let mut shell = panel_opened();
    shell.key(POPUP, Key::Escape);
    // Some 0.15 s after the card went in: the bar's edge rises in crests
    // a pixel out of it, beside where the card was.
    let scene = play(&mut shell, 0.35);
    let edge = &scene.shapes[0];
    let crests = (760..1160)
        .filter(|&x| edge.distance(Point::new(x as f32, 45.0)) < 0.0)
        .count();
    assert!(crests > 0 && crests < 400, "{crests} pixels a pixel out");
    assert!(shell.popup().is_some());
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

#[test]
fn a_card_animates_only_while_it_moves() {
    let mut shell = panel_opening();
    assert!(shell.animating(POPUP));
    play(&mut shell, 1.5);
    assert!(!shell.animating(POPUP));
    assert!(!shell.animating(bar()));
}

#[test]
fn a_card_the_engine_closed_stays_closed() {
    let mut shell = panel_opening();
    shell.popup_closed(OutputId(1));
    assert_eq!(shell.popup(), None);
}

#[test]
fn opened_the_card_fills_its_part_of_the_popup() {
    let mut shell = panel_opening();
    let scene = play(&mut shell, 1.0);
    let card = &scene.shapes[0];
    // From the bar's edge at 44, 295 deep.
    assert!(card.distance(Point::new(960.0, 244.0)) < 0.0);
    assert!(card.distance(Point::new(960.0, 338.5)) < 0.0);
    assert!(card.distance(Point::new(960.0, 339.5)) > 0.0);
}

#[test]
fn opening_the_card_starts_as_a_drop_narrower_than_it_is_deep() {
    let mut shell = panel_opening();
    // A few frames in, about a quarter of the way.
    let scene = play(&mut shell, 0.05);
    let card = &scene.shapes[0];
    let deep = (44..300)
        .filter(|&y| card.distance(Point::new(960.0, y as f32)) < 0.0)
        .count();
    let wide = (0..1920)
        .filter(|&x| card.distance(Point::new(x as f32, 46.0)) < 0.0)
        .count();
    assert!(deep > 0 && wide < 280, "{deep} deep, {wide} wide");
}

#[test]
fn the_grip_pulls_the_card_off_the_bar() {
    let mut shell = panel_opened();
    shell.pressed(POPUP, (960.0, 53.0), Button::Left);
    assert_eq!(shell.cursor(POPUP, (960.0, 53.0)), Cursor::Grabbing);
    for y in (53..600).step_by(20) {
        shell.moved(POPUP, (960.0, y as f32));
        play(&mut shell, 1.0 / 60.0);
    }
    shell.released(POPUP, (960.0, 600.0), Button::Left);
    play(&mut shell, 1.0);
    // Free of the bar, low on the monitor, it holds no grab.
    let popup = shell.popup().unwrap();
    assert!(!popup.grab);
    assert!(card(&shell).1 > 400, "{:?}", card(&shell));
}

/// Pulled off the bar and dragged back onto it by the grip, the card is
/// pinned there, as anywhere a hand moved it: it holds no grab, and takes
/// none at the next press either, and a click elsewhere leaves it.
#[test]
fn docked_again_under_the_bar_by_its_grip_it_stays_pinned() {
    // In the middle of the bar, out of a neck's reach of the monitor's
    // sides, which a card off the bar would dock to.
    let mut shell = panel_opened();
    let drag = |shell: &mut Shell, from: f32, to: f32| {
        shell.pressed(POPUP, (960.0, from), Button::Left);
        for i in 1..=30 {
            let y = from + (to - from) * i as f32 / 30.0;
            shell.moved(POPUP, (960.0, y));
            play(shell, 1.0 / 60.0);
        }
        shell.released(POPUP, (960.0, to), Button::Left);
        play(shell, 1.5);
    };
    drag(&mut shell, 53.0, 600.0);
    assert!(!shell.popup().unwrap().grab);
    let grip = card(&shell).1 as f32 + 9.0;
    drag(&mut shell, grip, 60.0);
    assert_eq!(card(&shell).1, 44, "{:?}", card(&shell));
    assert!(!shell.popup().unwrap().grab);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    shell.pressed(POPUP, (960.0, 53.0), Button::Left);
    assert!(!shell.popup().unwrap().grab);
    shell.popup_dismissed();
    play(&mut shell, 1.0);
    assert!(shell.popup().is_some());
}

#[test]
fn the_grip_goes_dark_as_the_pointer_leaves_the_card() {
    let mut shell = panel_opened();
    shell.moved(POPUP, (960.0, 53.0));
    assert_eq!(shell.popup.as_ref().unwrap().pose().grip, 0.5);
    shell.to_redraw();
    shell.left(POPUP);
    assert_eq!(shell.popup.as_ref().unwrap().pose().grip, 0.0);
    assert_eq!(shell.to_redraw(), Redraw::Surfaces(vec![POPUP]));
}
