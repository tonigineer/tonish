use engine::{Cursor, Key, PopupSpec, Side};
use renderer::Point;

use super::*;
use crate::icons::symbols::{Symbol, drawn};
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

/// With `Opens.Widget`, which keeps a panel at its widget on a bar down a
/// side too.
#[test]
fn a_click_on_a_widget_on_a_bar_down_the_left_hangs_its_panel_right_of_it() {
    let shell = panel_opening_on(&clock_and(
        "bar = { orientation = Orientation.Vertical, thickness = 30 },
        panel = { opens = Opens.Widget }",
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

/// Round its far side, 295 below the bar, in the glow's own colour, at
/// its width, and under every line.
#[test]
fn a_card_glows_round_its_line_as_the_bar_does() {
    let gold = renderer::Rgba::from_hex(0xffc40b, 1.0);
    let glow = r##"border = 2, border_glow = { width = 10, strength = 1, color = "#ffc40b" }"##;
    let mut shell = panel_opening_on(&clock_and(glow));
    let scene = play(&mut shell, 1.5);
    let glows = |s: &dyn renderer::Shape| s.soft() == 10.0 && s.color() == gold;
    let round: Vec<_> = (scene.shapes.iter())
        .filter(|s| glows(s.as_ref()))
        .map(|s| s.bounds())
        .collect();
    assert!(round.iter().any(|[_, p1]| p1.y > 300.0), "{round:?}");
    let outline = shell.theme.outline;
    let last = scene
        .shapes
        .iter()
        .rposition(|s| glows(s.as_ref()))
        .unwrap();
    let line = scene.shapes.iter().position(|s| s.color() == outline);
    assert!(Some(last) < line, "{last} and {line:?}");
    // Without a glow in the settings, none.
    let mut plain = panel_opening_on(&clock_and("border = 2"));
    let scene = play(&mut plain, 1.5);
    assert!(scene.shapes.iter().all(|s| s.color() != gold));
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

/// From the frame's inside at 8, where the bar was, rather than below the
/// bar's edge at 44, from its start: the bar's row, 36 deep, and the panel
/// below it, from the bar's edge.
#[test]
fn on_a_bar_too_short_for_it_a_card_takes_the_bar_s_place() {
    let mut shell = shell_on_dp1(ISLAND);
    click_on_bar(&mut shell, "system");
    assert_eq!(card(&shell), (740, 8, 440, 36 + 246));
    play(&mut shell, 1.5);
    assert_eq!(card(&shell), (740, 8, 440, 36 + 246));
    let p = shell.popup.as_ref().unwrap();
    assert_eq!(p.pose().island, 1.0);
    assert_eq!(p.rect()[0].y, 44.0);
}

/// The bar grows into the panel with its widgets where they were, at
/// every frame of the island's growth and after.
#[test]
fn the_bar_s_widgets_show_on_the_island_s_row() {
    let mut shell = shell_on_dp1(ISLAND);
    let held = bar_holds(&mut shell);
    assert!(!held.is_empty());
    click_on_bar(&mut shell, "system");
    for frame in 0..60 {
        let scene = play(&mut shell, if frame == 0 { 0.0 } else { 1.0 / 60.0 });
        assert_eq!(holds(&scene, &held), Some(255), "{frame}");
    }
}

/// Through the grab, as Hyprland reports a press over the bar: the clock
/// on the island's row takes the press, and the system's card goes to
/// the clock's panel, as on a bar the panel hangs below.
#[test]
fn a_press_on_another_widget_over_the_island_moves_its_panel() {
    let mut shell = island();
    let id = shell.popup.as_ref().unwrap().id();
    let at = clock(&mut shell);
    let at = on_popup(&mut shell, at);
    shell.pressed(POPUP, at, Button::Left);
    shell.released(POPUP, at, Button::Left);
    assert_eq!(shell.content, Content::Widget("clock"));
    let p = shell.popup.as_ref().unwrap();
    assert_eq!(p.id(), id);
    assert!(!p.closing());
}

#[test]
fn a_press_on_the_island_s_own_widget_closes_it() {
    let mut shell = island();
    let at = widget_on_bar(&mut shell, "system");
    let at = on_popup(&mut shell, at);
    shell.pressed(POPUP, at, Button::Left);
    shell.popup_dismissed();
    assert!(folding(&shell));
    assert!(!shell.shows(Content::Widget("system")));
}

/// From its first frames, clipped to the island as it grows: waiting a
/// fifth of a second, it stood empty at its full size.
#[test]
fn the_island_shows_what_it_holds_before_it_has_grown() {
    let mut shell = shell_on_dp1(ISLAND);
    click_on_bar(&mut shell, "system");
    let mut seen = Vec::new();
    for _ in 0..60 {
        let (_, icons) = drawn(|| play(&mut shell, 1.0 / 60.0));
        // Below the bar's row, which holds the system's own icon.
        let icons: Vec<_> = icons.into_iter().filter(|d| d.center.y > 44.0).collect();
        let grow = shell.popup.as_ref().unwrap().pose().grow;
        seen.push((grow, alpha(&icons, Symbol::Cpu)));
    }
    let first = seen.iter().position(|s| s.1.is_some()).expect("it shows");
    assert!(seen[first].0 < 0.9, "{seen:?}");
    assert!(
        seen.iter().filter(|s| s.0 > 0.99).all(|s| s.1.is_some()),
        "{seen:?}"
    );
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

/// Whether it folds from rest or as it opens, a frame or two in, the row
/// keeps them in full until the card has gone.
#[test]
fn the_bar_s_widgets_stay_on_the_island_s_row_as_it_folds() {
    for opening in [None, Some(0.0), Some(1.0 / 60.0)] {
        let mut shell = shell_on_dp1(ISLAND);
        let held = bar_holds(&mut shell);
        click_on_bar(&mut shell, "system");
        play(&mut shell, opening.unwrap_or(1.5));
        let seen = folded(&mut shell, &held);
        assert!(seen.iter().all(|s| s.1 == 255), "{opening:?}: {seen:?}");
    }
}

/// Under the hand, the bar is a bar again, with the card below it, its
/// widgets all but in full all the while: the last of the island's
/// spring as the row leaves takes no more than a few levels off them.
#[test]
fn taken_by_its_grip_the_island_gives_the_bar_its_widgets_back() {
    let held = bar_holds(&mut shell_on_dp1(ISLAND));
    let mut shell = island();
    assert_eq!(holds(&play(&mut shell, 0.0), &held), Some(255));
    let at = grip(&shell);
    shell.pressed(POPUP, at, Button::Left);
    let mut seen = Vec::new();
    for _ in 0..60 {
        seen.push(holds(&play(&mut shell, 1.0 / 60.0), &held));
    }
    assert!(seen.iter().all(|&a| a >= Some(250)), "{seen:?}");
    assert_eq!(seen.last(), Some(&Some(255)));
    assert_eq!(shell.popup.as_ref().unwrap().pose().row, 0.0);
}

/// In the bar's place, whether the bar touches the monitor's edge or a gap
/// keeps it off that, with the bar's row down to its edge at 44.
#[test]
fn a_floating_bar_becomes_a_panel_too_long_for_it() {
    for gap in [0, 8] {
        let shell = panel_opening_on(&clock_and(&format!(
            "bar = {{ length = 200, gap = {gap} }}"
        )));
        assert_eq!(card(&shell), (740, gap, 440, 44 + 295));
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
/// depth, as the bar's island all the way, below the bar's row.
#[test]
fn another_panel_resizes_the_island() {
    let mut shell = island();
    click_on_bar(&mut shell, "clock");
    for _ in 0..30 {
        play(&mut shell, 0.05);
        let card = shell.popup.as_ref().unwrap();
        assert_eq!(card.pose().island, 1.0);
        assert_eq!(card.rect()[0].y, 44.0);
    }
    assert_eq!(card(&shell), (740, 8, 440, 36 + 295));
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

/// The clock alone on a bar down the left, 44 thick.
const DOWN_THE_LEFT: &str = "bar = { orientation = Orientation.Vertical }";

/// The clock's panel opened by a click on the clock with `fields` set, at
/// rest: its box on the monitor, rounded.
fn opened_with(fields: &str) -> (f32, f32, f32, f32) {
    let mut shell = panel_opening_on(&clock_and(fields));
    play(&mut shell, 1.5);
    card_rect(&shell)
}

/// At the top right, in the monitor's own corner without a frame; and at
/// the top left for a bar down the right, whatever `panel.along` says.
#[test]
fn on_a_vertical_bar_a_panel_opens_at_the_top_away_from_the_bar() {
    assert_eq!(opened_with(DOWN_THE_LEFT), (1480.0, 0.0, 1920.0, 295.0));
    let start = format!("{DOWN_THE_LEFT}, panel = {{ along = Along.Start }}");
    assert_eq!(opened_with(&start), (1480.0, 0.0, 1920.0, 295.0));
    let mut shell = shell_on_dp1(&clock_and(DOWN_THE_LEFT));
    let mut monitor = shell.monitors.remove(&OutputId(1)).unwrap();
    monitor.screen.panels[0].anchor = Anchor::Right;
    shell.monitors.insert(OutputId(1), monitor);
    let on = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(on, at, Button::Left);
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (0.0, 0.0, 440.0, 295.0));
    assert_eq!(shell.popup.as_ref().unwrap().edge.side, Side::Below);
}

/// Below the clock, as `Opens.Widget` has it, whatever `panel.along`
/// says.
#[test]
fn on_a_horizontal_bar_a_panel_opens_at_its_widget() {
    let at_widget = (740.0, 44.0, 1180.0, 339.0);
    assert_eq!(opened_with(""), at_widget);
    assert_eq!(opened_with("panel = { along = Along.Start }"), at_widget);
    assert_eq!(opened_with("panel = { opens = Opens.Widget }"), at_widget);
}

/// The tray alone in the middle of the bar, "Chat" under its chevron and
/// "Mail" on the bar after it, with `fields` set.
fn tray_with(fields: &str) -> Shell {
    crate::widgets::tray::stand_in(&["Chat", "Mail"]);
    shell_on_dp1(&format!(
        r#"return {{ widgets = {{ left = {{}}, center = {{ "tray" }}, right = {{}} }},
            tray = {{ overflow = {{ apps = {{ "Chat" }} }} }}, {fields} }}"#
    ))
}

/// Where the tray's chevron is on DP-1's bar, on the bar's surface, or
/// "Mail"'s icon: the chevron before the tray's middle along the bar and
/// the icon after it, each reaching as far as that middle.
fn in_tray(shell: &mut Shell, chevron: bool) -> (f32, f32) {
    let (x, y) = widget_on_bar(shell, crate::widgets::tray::NAME);
    let d = if chevron { -6.0 } else { 6.0 };
    match shell.monitors[&DP1].config.bar.orientation {
        crate::panel::Orientation::Horizontal => (x + d, y),
        crate::panel::Orientation::Vertical => (x, y + d),
    }
}

/// A click on the tray's chevron, on the bar's surface.
fn click_chevron(shell: &mut Shell) {
    let bar = panel_on(shell);
    let at = in_tray(shell, true);
    shell.pressed(bar, at, Button::Left);
    shell.released(bar, at, Button::Left);
}

/// The side the open card hangs on its edge.
fn side(shell: &Shell) -> Side {
    shell.popup.as_ref().unwrap().edge.side
}

/// As every widget's panel does there with `Opens.Auto`: at the top right,
/// away from the bar down the left.
#[test]
fn on_a_vertical_bar_the_tray_s_overflow_opens_in_the_corner() {
    let mut shell = tray_with(DOWN_THE_LEFT);
    click_chevron(&mut shell);
    assert!(shell.shows(Content::Widget(crate::widgets::tray::NAME)));
    play(&mut shell, 1.5);
    let (_, top, right, _) = card_rect(&shell);
    assert_eq!((side(&shell), top, right), (Side::Below, 0.0, 1920.0));
}

/// The menu takes the overflow's place in the same card, which grows to
/// it where it hangs.
#[test]
fn a_menu_opened_in_the_overflow_stays_in_the_corner() {
    let mut shell = tray_with(DOWN_THE_LEFT);
    click_chevron(&mut shell);
    play(&mut shell, 1.5);
    let grid = card_rect(&shell);
    // On "Chat"'s tile, the first, 10 in from the panel's edges.
    let chat = (grid.0 + 25.0, grid.1 + 25.0);
    shell.pressed(POPUP, chat, Button::Right);
    shell.released(POPUP, chat, Button::Right);
    play(&mut shell, 1.5);
    let menu = card_rect(&shell);
    assert!(menu.2 - menu.0 > grid.2 - grid.0, "{menu:?} for {grid:?}");
    assert_eq!((side(&shell), menu.1, menu.2), (Side::Below, 0.0, 1920.0));
}

/// Beside the bar down the left, whose edge is at 44, as a context menu
/// opens where it was asked for.
#[test]
fn a_tray_icon_s_menu_opens_at_its_icon_whatever_panel_opens_says() {
    let mut shell = tray_with(DOWN_THE_LEFT);
    let bar = panel_on(&mut shell);
    let at = in_tray(&mut shell, false);
    shell.pressed(bar, at, Button::Right);
    shell.released(bar, at, Button::Right);
    assert!(shell.shows(Content::Widget(crate::widgets::tray::NAME)));
    play(&mut shell, 1.5);
    assert_eq!((side(&shell), card_rect(&shell).0), (Side::Right, 44.0));
}

/// The overflow's card folds in the corner while the menu's grows beside
/// the bar: the shell places the menu's while the overflow still shows.
#[test]
fn a_tray_icon_s_menu_opens_at_its_icon_from_the_open_overflow_too() {
    let mut shell = tray_with(DOWN_THE_LEFT);
    click_chevron(&mut shell);
    play(&mut shell, 1.5);
    assert_eq!(side(&shell), Side::Below);
    let at = in_tray(&mut shell, false);
    let over = on_popup(&mut shell, at);
    shell.pressed(POPUP, over, Button::Right);
    shell.released(POPUP, over, Button::Right);
    play(&mut shell, 3.0);
    assert!(shell.shows(Content::Widget(crate::widgets::tray::NAME)));
    assert!(!shell.popup.as_ref().unwrap().closing());
    assert_eq!((side(&shell), card_rect(&shell).0), (Side::Right, 44.0));
}

/// Below the bar along the top, whose edge is at 44, over the chevron,
/// where `Opens.Auto` has a panel open at its widget.
#[test]
fn on_a_horizontal_bar_the_overflow_hangs_from_the_chevron() {
    let mut shell = tray_with("");
    click_chevron(&mut shell);
    play(&mut shell, 1.5);
    let chevron = in_tray(&mut shell, true).0;
    let (left, top, right, _) = card_rect(&shell);
    assert_eq!((side(&shell), top), (Side::Below, 44.0));
    assert!(left < chevron && chevron < right, "{left} to {right}");
}

/// Docked to the monitor's edge on that side, beside a bar along the top
/// with its edge at 44: at the start and the end in the corner, against
/// the bar's edge or the monitor's, and in the middle halfway between
/// them.
#[test]
fn a_panel_opens_at_the_edge_and_place_the_settings_name() {
    let cases = [
        ("Right", "Start", (1480.0, 44.0, 1920.0, 339.0)),
        ("Right", "Middle", (1480.0, 415.0, 1920.0, 710.0)),
        ("Right", "End", (1480.0, 785.0, 1920.0, 1080.0)),
        ("Bottom", "Start", (0.0, 785.0, 440.0, 1080.0)),
        ("Bottom", "Middle", (740.0, 785.0, 1180.0, 1080.0)),
        ("Bottom", "End", (1480.0, 785.0, 1920.0, 1080.0)),
        ("Left", "Start", (0.0, 44.0, 440.0, 339.0)),
        ("Left", "Middle", (0.0, 415.0, 440.0, 710.0)),
        ("Left", "End", (0.0, 785.0, 440.0, 1080.0)),
    ];
    for (opens, along, at) in cases {
        let fields = format!("panel = {{ opens = Opens.{opens}, along = Along.{along} }}");
        assert_eq!(opened_with(&fields), at, "{opens} {along}");
    }
    // The top edge, beside a bar down the left with its edge at 44.
    let cases = [
        ("Start", (44.0, 0.0, 484.0, 295.0)),
        ("Middle", (762.0, 0.0, 1202.0, 295.0)),
        ("End", (1480.0, 0.0, 1920.0, 295.0)),
    ];
    for (along, at) in cases {
        let fields =
            format!("{DOWN_THE_LEFT}, panel = {{ opens = Opens.Top, along = Along.{along} }}");
        assert_eq!(opened_with(&fields), at, "{along}");
    }
}

/// The side the bar lies along is the bar's; and at a `scale` of 3 the
/// monitor is 360 deep, which leaves the right edge too short for a panel
/// 295 deep and its curves.
#[test]
fn a_panel_that_fits_no_dock_there_opens_at_its_widget() {
    let top = "panel = { opens = Opens.Top }";
    assert_eq!(opened_with(top), (740.0, 44.0, 1180.0, 339.0));
    let widget = format!("{DOWN_THE_LEFT}, panel = {{ opens = Opens.Widget }}");
    let left = format!("{DOWN_THE_LEFT}, panel = {{ opens = Opens.Left }}");
    assert_eq!(opened_with(&left), opened_with(&widget));
    assert_eq!(opened_with(&widget).0, 44.0);
    let short = opened_with("scale = 3, panel = { opens = Opens.Right }");
    assert_eq!(short, (100.0, 44.0, 540.0, 339.0));
}

/// Whether the popup on DP-1 shows the cards' fill at each of `points`.
fn filled<const N: usize>(shell: &mut Shell, points: [(usize, usize); N]) -> [bool; N] {
    let fill = shell.theme.surface;
    let px = popup_pixels(shell, &points);
    std::array::from_fn(|i| is(px[i], fill))
}

/// In the middle of the bottom edge of a frame 8 wide, from 740 to 1180
/// up from the frame's inside at 1072: beside it, its fill curves out into
/// the frame, as a card pulled there does, rather than meet it square.
#[test]
fn opened_at_the_frame_its_joints_curve_with_the_inverse_radius() {
    let joints = |inverse: f32| {
        let mut shell = panel_opening_on(&clock_and(&format!(
            "frame = {{ width = 8 }}, panel = {{ opens = Opens.Bottom,
            along = Along.Middle, inverse_radius = {inverse} }}"
        )));
        play(&mut shell, 1.5);
        assert_eq!(card_rect(&shell), (740.0, 777.0, 1180.0, 1072.0));
        (
            filled(&mut shell, [(736, 1069), (1183, 1069)]),
            filled(&mut shell, [(727, 1059), (1192, 1059)]),
        )
    };
    assert_eq!(joints(16.0), ([true; 2], [false; 2]));
    assert_eq!(joints(0.0), ([false; 2], [false; 2]));
}

/// A bar down the left in a frame 8 wide, whose panels open in the top
/// right corner, the clock's from 1472 to 1912 and from 8 down to 303.
fn in_the_corner(inverse: f32) -> Shell {
    let mut shell = panel_opening_on(&clock_and(&format!(
        "{DOWN_THE_LEFT}, frame = {{ width = 8, inverse_radius = 16 }},
        panel = {{ inverse_radius = {inverse} }}"
    )));
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (1472.0, 8.0, 1912.0, 303.0));
    shell
}

/// It takes the place of the frame's curve in the corner: its fill runs
/// along both edges all the way, with no strip of the windows' room
/// between it and either.
#[test]
fn at_an_edge_s_end_the_panel_fills_the_corner_and_touches_both_edges() {
    let mut shell = in_the_corner(16.0);
    let p = shell.popup.as_ref().unwrap();
    assert_eq!(p.edge.side, Side::Below);
    assert!(!p.closing());
    let fill = shell.theme.surface;
    let top: Vec<_> = (1472..1912).map(|x| (x, 8)).collect();
    let right: Vec<_> = (8..303).map(|y| (1911, y)).collect();
    for (points, edge) in [(top, "the top"), (right, "the right")] {
        let px = popup_pixels(&mut shell, &points);
        for (at, px) in points.iter().zip(px) {
            assert!(is(px, fill), "along {edge} at {at:?}: {px:?}");
        }
    }
}

/// Out into the top edge at its left and into the right edge under it,
/// where it leaves each; and only its corner toward the windows is round.
#[test]
fn in_the_corner_it_curves_into_each_edge_with_the_inverse_radius() {
    let mut shell = in_the_corner(16.0);
    let into = [(1468, 10), (1909, 306)];
    let past = [(1459, 20), (1899, 315)];
    assert_eq!(filled(&mut shell, into), [true; 2], "into the edges");
    assert_eq!(filled(&mut shell, past), [false; 2]);
    let round = filled(&mut shell, [(1472, 302), (1484, 290)]);
    assert_eq!(round, [false, true], "round toward the windows");
    let mut square = in_the_corner(0.0);
    assert_eq!(filled(&mut square, into), [false; 2]);
}

/// The clock's panel on [`monitor_at_1_25`] at tonish's scale of 1.25,
/// opened from a bar down the left 40 thick into the top right corner of a
/// frame 10 wide, in the cards' colour unless `frame` sets its own, with
/// `look` set, at rest: the monitor's physical pixels as
/// [`shown_at_1_25`] has them, the rows the card's side lies along the
/// frame's right side in, clear of the top's joint and of its curve into
/// the frame under it, the cards' fill as those pixels have it, and the
/// card's box.
fn cornered_at_1_25(
    look: &str,
    frame: &str,
) -> (Vec<u8>, std::ops::Range<usize>, [u8; 4], [Point; 2]) {
    let source = clock_and(&format!(
        "scale = 1.25, {look},
        bar = {{ orientation = Orientation.Vertical, thickness = 40 }},
        frame = {{ width = 10, inverse_radius = 25, {frame} }}"
    ));
    let mut shell = Shell::new(source);
    let listed = shell.surfaces(&monitor_at_1_25());
    let surface = SurfaceId(listed.iter().position(|s| s.name == "panel").unwrap());
    let m = &shell.monitors[&DP1];
    let p = m.panel(surface).unwrap();
    let k = (p.components.iter())
        .position(|c| c.widget().is_some_and(|w| w.name() == "clock"))
        .unwrap();
    let at = p.middle(k, p.size(m.size()));
    shell.pressed(On::Surface(DP1, surface), at, Button::Left);
    play(&mut shell, 1.5);
    let card = shell.popup.as_ref().unwrap();
    assert_eq!(card.edge.side, Side::Below);
    let [p0, p1] = card.rect();
    // The frame's inside on the right, which lands on 1905 physical pixels.
    assert_eq!(p1.x, 1219.2);
    let factor = 1.25 * 1.25;
    let rows = ((p0.y + 8.0) * factor) as usize..((p1.y - 8.0) * factor) as usize;
    let fill = shell.theme.surface;
    let shown = shown_at_1_25(&mut shell, Instant::now());
    (shown, rows, [fill.b, fill.g, fill.r, 255], [p0, p1])
}

/// On a monitor at 1.25 with tonish's own scale at 1.25: down the side it
/// lies against, the panel is one colour with the frame, from inside the
/// panel to the monitor's edge. The popup lies over the frame's tiles, so
/// what the panel cast past that side would darken the frame beside it, as
/// a grey line down the panel's whole side.
#[test]
fn a_panel_in_the_corner_casts_no_shadow_on_the_frame_beside_it() {
    for look in ["border = 0", "border = 0, shadow = { softness = 10 }"] {
        let (shown, rows, fill, _) = cornered_at_1_25(look, "");
        for y in rows {
            for x in 1890..1920 {
                let px = crate::testing::at(&shown, 1920, (x, y));
                assert!(
                    crate::testing::near(px, fill, 2),
                    "{look}: ({x}, {y}) is {px:?}, as BGRA"
                );
            }
        }
    }
}

/// On a monitor at 1.25 with tonish's own scale at 1.25, a surface's edge
/// at the frame's along the top lands a quarter into a physical pixel's
/// row, and the frame's shape has its edge where that row starts
/// ([`frame::Frame::lands`](crate::frame::Frame::lands)). Along the panel's
/// top, from its side to the frame's right side, that row is the panel's
/// fill alone, under a row of the frame's colour alone: no row of the two
/// mixed, or of what lies under both, runs between a frame and a panel
/// of another colour.
#[test]
fn a_panel_in_the_corner_fills_the_row_the_frame_s_edge_above_it_ends_in() {
    let cream = r##"theme = { overrides = {
        dark = { surface = "#fffaf3" }, light = { surface = "#fffaf3" } } }"##;
    let dark = [0x0b, 0x13, 0x1a, 0xff];
    for look in ["border = 0", "border = 0, shadow = { softness = 10 }"] {
        let look = format!("{look}, {cream}");
        let (shown, _, fill, [p0, p1]) = cornered_at_1_25(&look, r##"color = "#1a130b""##);
        assert_eq!(fill, [0xf3, 0xfa, 0xff, 0xff]);
        let factor = 1.25 * 1.25;
        assert!((p0.y * factor - 16.0).abs() < 1e-3, "{}", p0.y * factor);
        let columns = (p0.x * factor).ceil() as usize..(p1.x * factor) as usize;
        for x in columns {
            for (y, color) in [(15, dark), (16, fill)] {
                let px = crate::testing::at(&shown, 1920, (x, y));
                assert!(
                    crate::testing::near(px, color, 2),
                    "{look}: ({x}, {y}) is {px:?}, as BGRA"
                );
            }
        }
    }
}

#[test]
fn a_click_on_its_widget_closes_a_panel_opened_elsewhere() {
    let mut shell = panel_opening_on(&clock_and(DOWN_THE_LEFT));
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (1480.0, 0.0, 1920.0, 295.0));
    click_on_bar(&mut shell, "clock");
    assert!(folding(&shell));
    play(&mut shell, 2.0);
    assert_eq!(shell.popup(), None);
}

/// In [`ISLAND`], whose bar is too short for the system's panel: opened at
/// the right edge's end, the panel leaves the bar a bar, rather than take
/// its place from across the monitor.
#[test]
fn a_panel_opened_at_another_edge_leaves_a_short_bar_as_it_is() {
    let source = ISLAND.replacen("return {", "return { panel = { opens = Opens.Right },", 1);
    let mut shell = shell_on_dp1(&source);
    click_on_bar(&mut shell, "system");
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (1472.0, 826.0, 1912.0, 1072.0));
    assert_eq!(shell.popup.as_ref().unwrap().pose().island, 0.0);
}

/// On a monitor at 1.25 with tonish's own scale at 1.25: left of where the
/// panel's top begins to curve into the frame's edge, 14 from the panel's
/// side, the rows about that edge show what they show far from the panel,
/// the frame alone, without a shadow. The liquid's box runs on 2 past the
/// curve, and fills the edge there as far as the edge's overlap: over an
/// edge that ended inside a pixel's row, that lay on the frame's own soft
/// row as a short lighter stretch beside the joint.
#[test]
fn a_panel_in_the_corner_leaves_the_frame_s_edge_beside_its_joint_as_it_is() {
    let cream = r##"theme = { overrides = {
        dark = { surface = "#fffaf3" }, light = { surface = "#fffaf3" } } }"##;
    let look = format!(
        "border = 0, shadow = {{ strength = 0 }}, panel = {{ inverse_radius = 14 }}, {cream}"
    );
    let (shown, _, _, [p0, _]) = cornered_at_1_25(&look, r##"color = "#1a130b""##);
    let factor = 1.25 * 1.25;
    let curve = ((p0.x - 14.0) * factor).floor() as usize;
    let edge = (p0.y * factor).round() as usize;
    for y in edge - 2..=edge + 2 {
        let far = crate::testing::at(&shown, 1920, (curve - 200, y));
        for x in curve - 20..curve {
            let px = crate::testing::at(&shown, 1920, (x, y));
            assert!(
                crate::testing::near(px, far, 2),
                "({x}, {y}) is {px:?}, as BGRA, and {far:?} far from the panel"
            );
        }
    }
}
