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

/// The bar is 44 thick, and 45 deep with its line of 1.5, on whole pixels,
/// its line from 43.5 to its surface's edge, which the card hangs from.
#[test]
fn a_hanging_card_covers_the_bars_border() {
    let mut shell = panel_opening_on(&clock_and("border = 1.5"));
    let scene = play(&mut shell, 1.0);
    // Over its shadow, the line's liquid reaches up as far as the bar's own
    // line, and the fill over it to the whole pixel past it, the edge's
    // overlap.
    assert_eq!(scene.shapes[1].bounds()[0].y, 45.0 - 1.5);
    assert_eq!(scene.shapes[2].bounds()[0].y, 45.0 - 2.0);
}

/// Below the bar's line, which runs outside its 44, and with its own line
/// round what it holds, 440 by 295, which takes the pointer too, from the
/// bar's line it covers to its own line's outside.
#[test]
fn a_card_hangs_from_the_outside_of_the_bar_s_line() {
    let mut shell = panel_opening_on(&clock_and("border = 4"));
    play(&mut shell, 1.5);
    let card_ = shell.popup.as_ref().unwrap();
    let [p0, p1] = card_.rect();
    assert_eq!((p0.y, p1.y - p0.y, p1.x - p0.x), (48.0, 295.0, 440.0));
    let [q0, q1] = card_.outline();
    assert_eq!((q0.x, q1.x, q1.y), (p0.x - 4.0, p1.x + 4.0, p1.y + 4.0));
    assert_eq!(card(&shell), (736, 44, 448, 4 + 295 + 4));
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
    // a pixel out of it, beside where the card was, over their shadow.
    let scene = play(&mut shell, 0.35);
    let edge = &scene.shapes[1];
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
    // Over its shadow.
    let card = &scene.shapes[1];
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
    // In the middle of the bar, out of a bridge's reach of the monitor's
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

// ── The bar's island ─────────────────────────────────────────────────────────

/// A bar 400 long, from 760 to 1160, which hangs from a frame 8 wide, 36
/// behind its edge at 44, with the clock at its start and the system's
/// figures at its end: their panels, 440 wide and 295 and 246 deep, are
/// too long for it.
const ISLAND: &str = r#"return {
    widgets = { left = { "clock" }, center = {}, right = { "system" } },
    bar = { length = 400, inverse_radius = 14 }, frame = { width = 8, inverse_radius = 16 } }"#;

/// In [`ISLAND`], the system's panel opened from a click on it, at rest.
fn island() -> Shell {
    let mut shell = shell_on_dp1(ISLAND);
    click_on_bar(&mut shell, "system");
    play(&mut shell, 1.5);
    shell
}

/// The boxes, on the monitor, of what DP-1's bar holds, as the bar draws
/// it itself, which the popup draws in the same place over the bar while a
/// card is out: its shapes less deep than the bar, which leaves out its
/// body.
fn bar_holds(shell: &mut Shell) -> Vec<[Point; 2]> {
    let (on, surface) = (panel_on(shell), panel_surface(shell));
    let scene = paint(shell, on);
    let m = &shell.monitors[&OutputId(1)];
    let panel = m.panel(surface).unwrap();
    let (x, y) = panel.origin(m.size());
    let moved = |p: Point| Point::new(p.x + x, p.y + y);
    (scene.shapes.iter().map(|s| s.bounds()))
        .filter(|[a, b]| b.y - a.y < 30.0)
        .map(|[a, b]| [moved(a), moved(b)])
        .collect()
}

/// How opaque `scene` draws the most opaque of the shapes at the boxes
/// `held` gives, where it draws any.
fn holds(scene: &Scene, held: &[[Point; 2]]) -> Option<u8> {
    let same = |a: Point, b: Point| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    (scene.shapes.iter())
        .filter(|s| {
            let [a, b] = s.bounds();
            held.iter().any(|h| same(h[0], a) && same(h[1], b))
        })
        .map(|s| s.color().a)
        .max()
}

/// From the frame's inside at 8, where the bar was, rather than below the
/// bar's edge at 44, from its start.
#[test]
fn on_a_bar_too_short_for_it_a_card_takes_the_bar_s_place() {
    let mut shell = shell_on_dp1(ISLAND);
    click_on_bar(&mut shell, "system");
    assert_eq!(card(&shell), (740, 8, 440, 246));
    play(&mut shell, 1.5);
    assert_eq!(card(&shell), (740, 8, 440, 246));
    assert_eq!(shell.popup.as_ref().unwrap().pose().island, 1.0);
}

/// So that the bar grows into the panel, rather than the panel over the bar.
#[test]
fn the_bar_s_widgets_are_gone_from_the_island_s_first_frame() {
    let mut shell = shell_on_dp1(ISLAND);
    let held = bar_holds(&mut shell);
    assert!(!held.is_empty());
    click_on_bar(&mut shell, "system");
    for frame in 0..60 {
        let scene = play(&mut shell, if frame == 0 { 0.0 } else { 1.0 / 60.0 });
        assert_eq!(holds(&scene, &held), None, "{frame}");
    }
}

/// The frames of the card as it folds at 60 Hz, until it has gone: how far
/// it is still grown, and how opaque what the bar holds is.
fn folded(shell: &mut Shell, held: &[[Point; 2]]) -> Vec<(f32, u8)> {
    shell.key(POPUP, Key::Escape);
    let mut seen = Vec::new();
    loop {
        let scene = play(shell, 1.0 / 60.0);
        let Some(card) = &shell.popup else {
            return seen;
        };
        seen.push((card.pose().grow, holds(&scene, held).unwrap_or(0)));
        assert!(seen.len() < 120, "still folding: {seen:?}");
    }
}

/// None of them while the shape is still the panel's, and then a little more
/// at each frame.
#[test]
fn the_bar_s_widgets_come_back_only_as_the_island_folds_into_the_bar() {
    let held = bar_holds(&mut shell_on_dp1(ISLAND));
    let seen = folded(&mut island(), &held);
    let early = |&&(grow, _): &&(f32, u8)| grow > 0.25;
    assert!(seen.iter().filter(early).all(|s| s.1 == 0), "{seen:?}");
    assert!(seen.is_sorted_by_key(|s| s.1), "{seen:?}");
    let between = seen.iter().filter(|s| (1..255).contains(&s.1));
    assert!(between.count() >= 3, "{seen:?}");
    assert_eq!(seen.last().unwrap().1, 255);
}

/// Under the hand, the bar is a bar again, with the card below it.
#[test]
fn taken_by_its_grip_the_island_gives_the_bar_its_widgets_back() {
    let held = bar_holds(&mut shell_on_dp1(ISLAND));
    let mut shell = island();
    assert_eq!(holds(&play(&mut shell, 0.0), &held), None);
    let at = grip(&shell);
    shell.pressed(POPUP, at, Button::Left);
    let scene = play(&mut shell, 1.0);
    assert_eq!(holds(&scene, &held), Some(255));
}

/// Closed after a frame or two, it has never grown as far as the widgets
/// wait for, and would show most of them at once.
#[test]
fn closed_as_it_opens_the_island_gives_the_widgets_back_gradually() {
    for opening in [0.0, 1.0 / 60.0] {
        let mut shell = shell_on_dp1(ISLAND);
        let held = bar_holds(&mut shell);
        click_on_bar(&mut shell, "system");
        play(&mut shell, opening);
        let seen = folded(&mut shell, &held);
        assert_eq!(seen[0].1, 0, "{seen:?}");
        assert!(seen.windows(2).all(|w| w[1].1 - w[0].1 < 64), "{seen:?}");
        assert_eq!(seen.last().unwrap().1, 255);
    }
}

/// In the bar's place, whether the bar touches the monitor's edge or a gap
/// keeps it off that.
#[test]
fn a_floating_bar_becomes_a_panel_too_long_for_it() {
    for gap in [0, 8] {
        let shell = panel_opening_on(&clock_and(&format!(
            "bar = {{ length = 200, gap = {gap} }}"
        )));
        assert_eq!(card(&shell), (740, gap, 440, 295));
        assert_eq!(shell.popup.as_ref().unwrap().pose().island, 1.0);
    }
}

/// Folding, it shrinks back to the bar's box, from 760 to 1160 and down
/// to the bar's edge, a little at each frame, and the bar's widgets are
/// back on it before it has gone.
#[test]
fn the_island_shrinks_back_into_the_bar_as_it_closes() {
    let mut shell = island();
    let held = {
        // What the bar holds, as it drew itself before the card opened.
        let mut fresh = shell_on_dp1(ISLAND);
        bar_holds(&mut fresh)
    };
    shell.key(POPUP, Key::Escape);
    let mut boxes = Vec::new();
    let mut back = None;
    while shell.popup.as_ref().is_some_and(|p| p.pose().grow > 0.001) {
        let scene = play(&mut shell, 1.0 / 60.0);
        boxes.push(drawn_box(&shell));
        back = back.or(holds(&scene, &held).filter(|&a| a == 255));
        assert!(boxes.len() < 120, "still folding: {:?}", boxes.last());
    }
    let size = |[a, b]: [Point; 2]| (b.x - a.x, b.y);
    assert!(
        boxes
            .windows(2)
            .all(|w| size(w[1]).0 <= size(w[0]).0 + 1e-3 && size(w[1]).1 <= size(w[0]).1 + 1e-3),
        "{boxes:?}"
    );
    let [a, b] = *boxes.last().unwrap();
    assert!(
        (a.x - 760.0).abs() < 0.5 && (b.x - 1160.0).abs() < 0.5,
        "{a:?} {b:?}"
    );
    assert!((b.y - 44.0).abs() < 0.5, "{b:?}");
    assert_eq!(back, Some(255));
}

/// The clock's panel in place of the system's grows the island to its
/// depth, as the bar's island all the way.
#[test]
fn another_panel_resizes_the_island() {
    let mut shell = island();
    click_on_bar(&mut shell, "clock");
    for _ in 0..30 {
        play(&mut shell, 0.05);
        let card = shell.popup.as_ref().unwrap();
        assert_eq!(card.pose().island, 1.0);
        assert_eq!(card.rect()[0].y, 8.0);
    }
    assert_eq!(card(&shell), (740, 8, 440, 295));
}

/// On a bar 1000 long that hangs from the frame too, the clock's panel
/// hangs below the bar's edge from the clock.
#[test]
fn a_panel_that_fits_the_bar_hangs_below_it_as_before() {
    let shell = panel_opening_on(&clock_and(
        "bar = { length = 1000, inverse_radius = 14 }, frame = { width = 8, inverse_radius = 16 }",
    ));
    assert_eq!(card(&shell), (740, 44, 440, 295));
    assert_eq!(shell.popup.as_ref().unwrap().pose().island, 0.0);
}
