use super::*;
use crate::config::Config;
use crate::liquid::fixtures::{SIZE, bar, bottom, left};
use engine::{Cursor, OutputId, Side, SurfaceId};

/// Below a bar 44 high along the top of a monitor 1920 × 1080, at 400.
fn hanging() -> Card {
    let spec = PopupSpec {
        parent: (OutputId(1), SurfaceId(0)),
        at: (0, 0),
        size: (1920, 1080),
        grab: true,
        on_demand: false,
        input: None,
        parent_at: (0, 0),
    };
    let dock = Dock {
        edge: bar(),
        range: (154.0, 1766.0),
        corners: [None, None],
    };
    Card::new(
        spec,
        vec![dock],
        (0.0, 1920.0),
        SIZE,
        400.0,
        Config::default().animation,
    )
}

fn run(p: &mut Card, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        p.step(1.0 / 60.0);
    }
}

fn opened() -> Card {
    let mut p = hanging();
    run(&mut p, 1.5);
    p
}

/// Drags the grip it holds from `from` to `to`, over `frames` frames.
fn drag_steps(p: &mut Card, from: (f32, f32), to: (f32, f32), frames: u32) {
    for i in 1..=frames {
        let t = i as f32 / frames as f32;
        p.drag((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        p.step(1.0 / 60.0);
    }
}

/// Takes the grip and drags it to `y` on the monitor, frame by frame.
fn pull(p: &mut Card, y: f32) {
    p.hold((400.0, 44.0 + 9.0));
    drag_steps(p, (400.0, 53.0), (400.0, y), 30);
    run(p, 0.5);
}

/// Pulled off the bar, free, half a second after it was let go.
fn pull_off(p: &mut Card) {
    pull(p, 600.0);
    p.release();
    run(p, 0.5);
}

/// Where its grip is across the monitor, 9 below its top, out from the
/// bar's edge at 44 and half the card's depth of 180 above its middle.
fn grip(p: &Card) -> f32 {
    p.pose().across + 44.0 - 90.0 + 9.0
}

#[test]
fn opened_it_rests_where_it_hangs_and_takes_the_pointer_over_the_card() {
    let p = opened();
    assert!(!p.moving());
    assert_eq!(p.spec.input, Some((260, 44, 280, 180)));
}

#[test]
fn let_go_before_the_neck_breaks_it_springs_back() {
    let mut p = opened();
    pull(&mut p, 140.0);
    assert!(!p.out() && p.spec.grab);
    p.release();
    run(&mut p, 1.0);
    assert!((p.pose().across - 90.0).abs() < 0.5, "{:?}", p.pose());
}

#[test]
fn pulled_far_enough_the_neck_breaks_and_the_card_is_free() {
    let mut p = opened();
    pull(&mut p, 600.0);
    assert!(p.out());
    // Free, it lets go of the keyboard and of clicks outside, once it
    // is let go.
    assert!(p.spec.grab);
    p.release();
    assert!(!p.spec.grab);
    run(&mut p, 1.0);
    assert!(p.pose().across > 400.0, "{:?}", p.pose());
    assert!(p.spec.input.is_some_and(|(_, y, _, _)| y > 400));
}

#[test]
fn the_break_kicks_the_bar_and_leaves_a_drop_where_the_neck_hung() {
    let mut p = opened();
    p.hold((400.0, 53.0));
    let mut kicked = false;
    let mut drop = None;
    for i in 1..=40 {
        p.drag((400.0, 53.0 + 600.0 * i as f32 / 40.0));
        p.step(1.0 / 60.0);
        kicked |= p.pose().bounce.abs() > 1.0;
        drop = drop.or(p.pose().collapse);
    }
    assert!(kicked && p.pose().ripple.is_some());
    // Under the card, as far out as the card was when it broke, which
    // has gone on since.
    let drop = drop.unwrap();
    assert!((drop.along - 400.0).abs() < 1.0, "{drop:?}");
    assert!(drop.out > 100.0 && drop.out < p.pose().across, "{drop:?}");
}

#[test]
fn let_go_near_the_bar_a_free_card_joins_it_again() {
    let mut p = opened();
    pull_off(&mut p);
    p.hold((400.0, grip(&p)));
    let from = grip(&p);
    drag_steps(&mut p, (400.0, from), (400.0, 60.0), 30);
    p.release();
    assert!(!p.out());
    run(&mut p, 1.0);
    assert!((p.pose().across - 90.0).abs() < 0.5, "{:?}", p.pose());
}

/// Takes the grip and drags it to `to`, frame by frame, and holds it
/// there for half a second.
fn drag(p: &mut Card, from: (f32, f32), to: (f32, f32)) {
    p.hold(from);
    drag_steps(p, from, to, 30);
    run(p, 0.5);
}

#[test]
fn while_the_neck_holds_the_bar_pulls_the_card_back() {
    let mut p = opened();
    pull(&mut p, 140.0);
    // Held 9 px below its top edge, which the pointer at 140 puts 87 px
    // below where it hangs, at 177.
    let across = p.pose().across;
    assert!(across > 100.0 && across < 170.0, "{:?}", p.pose());
}

#[test]
fn let_go_on_its_neck_it_docks_where_it_is_along_the_bar() {
    let mut p = opened();
    drag(&mut p, (400.0, 53.0), (900.0, 140.0));
    assert!(!p.out());
    p.release();
    run(&mut p, 1.0);
    let card = p.pose();
    assert!((card.along - 900.0).abs() < 0.5, "{card:?}");
    assert!((card.across - 90.0).abs() < 0.5, "{card:?}");
}

#[test]
fn it_docks_no_further_than_the_bar_reaches() {
    let mut p = opened();
    // 64 past where it may dock, along the bar: it sags off its end.
    drag(&mut p, (400.0, 53.0), (1830.0, 53.0));
    assert!(!p.out() && p.pose().across > 120.0, "{:?}", p.pose());
    p.release();
    run(&mut p, 1.5);
    assert!((p.pose().along - 1766.0).abs() < 0.5, "{:?}", p.pose());
    assert!((p.pose().across - 90.0).abs() < 0.5, "{:?}", p.pose());
}

#[test]
fn dragged_far_past_where_it_docks_it_tears_off_the_bars_end() {
    let mut p = opened();
    drag(&mut p, (400.0, 53.0), (1910.0, 53.0));
    assert!(p.out(), "{:?}", p.pose());
}

#[test]
fn a_free_card_let_go_while_a_neck_reaches_it_docks() {
    let mut p = opened();
    pull_off(&mut p);
    // Back to where the neck shows again but has not joined yet: the
    // card's centre 167 px from the bar, half way to breaking.
    let from = (400.0, grip(&p));
    drag(&mut p, from, (700.0, 130.0));
    assert!(p.out(), "{:?}", p.pose());
    p.release();
    assert!(!p.out());
    run(&mut p, 1.0);
    let card = p.pose();
    assert!((card.along - 700.0).abs() < 0.5, "{card:?}");
    assert!((card.across - 90.0).abs() < 0.5, "{card:?}");
}

#[test]
fn thrown_back_at_the_bar_a_free_card_docks_where_it_comes_to_rest() {
    let mut p = opened();
    pull_off(&mut p);
    p.hold((400.0, grip(&p)));
    p.drag((400.0, 140.0));
    p.step(1.0 / 60.0);
    p.release();
    run(&mut p, 1.5);
    assert!(!p.out());
    assert!((p.pose().across - 90.0).abs() < 0.5, "{:?}", p.pose());
}

#[test]
fn a_free_card_docks_to_another_edge_it_is_let_go_near_without_a_jump() {
    let mut p = opened();
    // A frame 8 wide down the left side, below the bar.
    let left = Edge {
        straight: (60.0, 1072.0),
        ..left()
    };
    p.docks.push(Dock {
        edge: left,
        range: (150.0, 982.0),
        corners: [None, None],
    });
    pull_off(&mut p);
    // The grip to where the card's left side is 40 from the frame's,
    // its middle 81 below the grip, at 681.
    let middle = |p: &Card| p.edge.at(p.along.value, p.across.value);
    let from = (400.0, grip(&p));
    let to = (8.0 + 40.0 + 140.0, 600.0);
    p.hold(from);
    for i in 1..=60 {
        let t = i as f32 / 60.0;
        let before = middle(&p);
        p.drag((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        p.step(1.0 / 60.0);
        let after = middle(&p);
        let moved = (after.x - before.x).hypot(after.y - before.y);
        assert!(moved < 40.0, "a jump of {moved} at {i}: {:?}", p.edge);
    }
    run(&mut p, 0.5);
    assert_eq!(p.edge, left);
    p.release();
    run(&mut p, 1.5);
    assert!(!p.out());
    let card = p.pose();
    assert!((card.across - 140.0).abs() < 0.5, "{card:?}");
    assert!((card.along - 681.0).abs() < 1.0, "{card:?}");
}

/// Pulled off the bar, and let go free with its middle at `to`, beside
/// the left side of a frame 8 wide, which meets the frame's bottom at
/// 1072 in a corner. `fast` lets go as the hand arrives, while the card
/// still trails it.
fn let_go_beside_the_left_side(to: (f32, f32), fast: bool) -> Card {
    let mut p = opened();
    let (bottom, left) = (bottom(), left());
    p.docks.push(Dock {
        edge: left,
        range: (164.0, 952.0),
        corners: [None, Some(bottom)],
    });
    p.docks.push(Dock {
        edge: bottom,
        range: (178.0, 1742.0),
        corners: [Some(left), None],
    });
    pull_off(&mut p);
    // Held by the grip on its top, 81 above its middle.
    let from = (400.0, grip(&p));
    let to = (to.0, to.1 - 81.0);
    if fast {
        p.hold(from);
        drag_steps(&mut p, from, to, 6);
    } else {
        drag(&mut p, from, to);
    }
    p.release();
    run(&mut p, 1.5);
    assert_eq!(p.edge, left);
    assert!(!p.out());
    p
}

#[test]
fn let_go_near_a_corner_it_docks_in_the_corner_against_both_edges() {
    // 52 from where it sits against the bottom, its middle 90 above it.
    let p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 930.0), false);
    let card = p.pose();
    assert!((card.along - 982.0).abs() < 0.5, "{card:?}");
    assert!((card.across - 140.0).abs() < 0.5, "{card:?}");
    assert_eq!(card.detached(Side::Right), 0.0);
}

#[test]
fn pulled_off_its_edge_in_a_corner_it_hangs_from_the_edge_across() {
    let mut p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 930.0), false);
    // Along the bottom, away from the left side, by the grip on top.
    drag(
        &mut p,
        (148.0, 982.0 - 90.0 + 9.0),
        (548.0, 982.0 - 90.0 + 9.0),
    );
    assert!(!p.out(), "{:?}", p.pose());
    assert_eq!(p.edge.side, Side::Above);
    p.release();
    run(&mut p, 1.5);
    let card = p.pose();
    assert!(!p.out());
    assert!((card.across - 90.0).abs() < 0.5, "{card:?}");
    assert!(card.along > 400.0, "{card:?}");
}

#[test]
fn docked_away_from_the_bar_it_is_pinned_and_takes_no_grab() {
    let p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 700.0), false);
    assert!(p.pinned() && !p.spec.grab);
    assert!((p.pose().pin - 1.0).abs() < 0.01, "{:?}", p.pose());
    // On the bar, wherever along it, it is not.
    let mut p = opened();
    assert!(!p.pinned() && p.pose().pin == 0.0);
    drag(&mut p, (400.0, 53.0), (900.0, 140.0));
    p.release();
    run(&mut p, 1.0);
    assert!(!p.pinned());
}

#[test]
fn its_pin_takes_a_click_that_starts_and_ends_on_it() {
    let mut p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 700.0), false);
    // From 8 to 288, and down from 610: the pin's middle at 272, 626.
    let (pin, card) = ((272.0, 626.0), (150.0, 700.0));
    assert_eq!(p.cursor(pin), Cursor::Pointer);
    assert!(p.press_pin(pin) && p.release_pin(pin));
    assert!(p.press_pin(pin) && !p.release_pin(card));
    assert!(!p.press_pin(card) && !p.release_pin(pin));
    // Under the pointer, it grows.
    p.drag(pin);
    run(&mut p, 0.5);
    assert!(p.pose().pin > 1.1, "{:?}", p.pose());
}

#[test]
fn beside_the_bar_on_an_edge_it_runs_on_into_it_is_pinned() {
    let mut p = opened();
    // The bar from 500 to 1400 along an edge that runs on past it.
    p.bar = (500.0, 1400.0);
    drag(&mut p, (400.0, 53.0), (300.0, 53.0));
    p.release();
    run(&mut p, 1.0);
    assert!(p.pinned(), "{:?}", p.pose());
}

#[test]
fn let_go_further_from_a_corner_it_docks_where_it_is() {
    let p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 700.0), false);
    assert!((p.pose().along - 700.0).abs() < 1.0, "{:?}", p.pose());
}

#[test]
fn let_go_on_its_way_it_docks_where_it_was_headed() {
    let p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 930.0), true);
    assert!((p.pose().along - 982.0).abs() < 0.5, "{:?}", p.pose());
}

/// The bar ending at 1140, and the card's middle docking at most at
/// 1000.
fn shorten(p: &mut Card) {
    p.edge.straight = (0.0, 1140.0);
    p.dock = (154.0, 1000.0);
    p.docks = vec![Dock {
        edge: p.edge,
        range: p.dock,
        corners: [None, None],
    }];
}

#[test]
fn near_the_bar_but_past_its_end_a_free_card_stays_free() {
    let mut p = opened();
    shorten(&mut p);
    pull_off(&mut p);
    let from = (400.0, grip(&p));
    drag(&mut p, from, (1500.0, 130.0));
    assert!(p.pose().detached(Side::Below) >= 0.995, "{:?}", p.pose());
    p.release();
    run(&mut p, 1.5);
    assert!(p.out());
    assert!(p.pose().across > 150.0, "{:?}", p.pose());
}

#[test]
fn let_go_under_the_end_of_the_bar_a_free_card_slides_in_to_dock() {
    let mut p = opened();
    shorten(&mut p);
    pull_off(&mut p);
    // Its middle under the bar, 60 in from its end, its far side past it.
    let from = (400.0, grip(&p));
    drag(&mut p, from, (1080.0, 130.0));
    assert!(p.pose().detached(Side::Below) < 0.995, "{:?}", p.pose());
    p.release();
    run(&mut p, 1.5);
    assert!(!p.out());
    assert!((p.pose().along - 1000.0).abs() < 0.5, "{:?}", p.pose());
}

#[test]
fn as_the_neck_breaks_the_drop_it_leaves_shrinks_away() {
    let mut p = opened();
    pull(&mut p, 600.0);
    assert!(p.out());
    p.release();
    let card = p.pose();
    assert!(!card.joined, "{card:?}");
    // Just after the break, most of the drop is still there; soon after,
    // none.
    let mut p2 = opened();
    p2.hold((400.0, 53.0));
    let mut seen = false;
    for i in 1..=40 {
        p2.drag((400.0, 53.0 + 600.0 * i as f32 / 40.0));
        p2.step(1.0 / 60.0);
        seen |= p2.pose().collapse.is_some_and(|c| c.left > 0.2);
    }
    assert!(seen);
    run(&mut p2, 0.5);
    assert_eq!(p2.pose().collapse, None);
}

#[test]
fn its_edge_moved_it_springs_after_it_from_where_it_was() {
    let mut p = opened();
    let before = p.edge.at(p.along.value, p.across.value);
    let mut docks = p.docks.clone();
    docks[0].edge.edge = 60.0;
    p.reframe(docks, (0.0, 1920.0));
    let now = p.edge.at(p.along.value, p.across.value);
    assert!((now.x - before.x).abs() < 1e-3 && (now.y - before.y).abs() < 1e-3);
    run(&mut p, 1.5);
    assert_eq!(p.edge.edge, 60.0);
    assert!((p.pose().across - 90.0).abs() < 0.5, "{:?}", p.pose());
}

#[test]
fn closed_hanging_it_folds_back_and_leaves_waves() {
    let mut p = opened();
    p.close();
    assert!(!p.spec.grab && p.spec.input.is_none());
    run(&mut p, 0.4);
    assert!(p.pose().ripple.is_some());
    run(&mut p, 2.0);
    assert!(p.gone());
}

#[test]
fn the_grip_shows_the_hand() {
    let mut p = opened();
    assert_eq!(p.cursor((400.0, 53.0)), Cursor::Grab);
    assert_eq!(p.cursor((400.0, 150.0)), Cursor::Default);
    p.hold((400.0, 53.0));
    assert_eq!(p.cursor((400.0, 150.0)), Cursor::Grabbing);
}
