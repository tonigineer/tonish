use super::*;
use crate::config::Config;
use crate::liquid::fixtures::{SIZE, bar, bottom, left};
use crate::liquid::{Bar, Look, draw};
use crate::testing::covered;
use crate::theme::Theme;
use engine::{Cursor, OutputId, Side, SurfaceId};
use renderer::Scene;

/// Below a bar 44 high along the top of a monitor 1920 × 1080, at 400.
fn hanging() -> Card {
    hanging_at(400.0, SIZE)
}

/// `size` large, below that bar at `home`.
fn hanging_at(home: f32, size: (f32, f32)) -> Card {
    let dock = Dock {
        edge: bar(),
        range: (154.0, 1766.0),
        corners: [None, None],
        island: false,
    };
    Card::new(popup(), vec![dock], size, home, animation(), 0.0)
}

/// Over the whole monitor.
fn popup() -> PopupSpec {
    PopupSpec {
        parent: (OutputId(1), SurfaceId(0)),
        at: (0, 0),
        size: (1920, 1080),
        grab: true,
        on_demand: false,
        input: Vec::new(),
        parent_at: (0, 0),
    }
}

/// The shipped motions, but for a neck that breaks 140 pixels out and a
/// bar that holds the card back by 0.35, which the tests' distances are
/// measured against: they need more room between a card the neck holds
/// and one it has let go than the shipped 50 pixels leave.
fn animation() -> Animation {
    let mut a = Config::default().animation;
    a.detaching.distance = 140.0;
    a.detaching.pull = 0.35;
    a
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
    assert_eq!(p.spec.input, [(260, 44, 280, 180)]);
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
    assert!(p.spec.input.iter().all(|&(_, y, _, _)| y > 400) && !p.spec.input.is_empty());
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
        island: false,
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
        island: false,
    });
    p.docks.push(Dock {
        edge: bottom,
        range: (178.0, 1742.0),
        corners: [Some(left), None],
        island: false,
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
    // Where it opened, unmoved, it is not.
    let p = opened();
    assert!(!p.pinned() && p.pose().pin == 0.0);
}

/// Where its heading has it, 26 in from its right side and 36 down from
/// its top.
#[test]
fn its_button_takes_a_click_that_starts_and_ends_on_it() {
    let mut p = let_go_beside_the_left_side((8.0 + 140.0 + 40.0, 700.0), false);
    // From 8 to 288, and down from 610: the button's middle at 262, 646.
    let (pin, card) = ((262.0, 646.0), (150.0, 700.0));
    assert_eq!(p.cursor(pin), Cursor::Pointer);
    assert!(p.press_button(pin) && p.release_button(pin));
    assert!(p.press_button(pin) && !p.release_button(card));
    assert!(!p.press_button(card) && !p.release_button(pin));
    // Pinned, under the pointer, the pin it shows grows.
    p.drag(pin);
    run(&mut p, 0.5);
    assert!(p.pose().pin > 1.1, "{:?}", p.pose());
}

/// Hanging from the bar, from 260 to 540 and down from 44, it shows a
/// cross, which closes it as the pin does.
#[test]
fn not_pinned_its_button_takes_a_click_too() {
    let mut p = opened();
    let at = (540.0 - 26.0, 44.0 + 36.0);
    assert!(!p.pinned() && p.press_button(at) && p.release_button(at));
}

#[test]
fn moved_by_its_grip_it_is_pinned_under_the_bar_too() {
    let mut p = opened();
    drag(&mut p, (400.0, 53.0), (900.0, 140.0));
    p.release();
    run(&mut p, 1.0);
    assert!(p.pinned() && !p.spec.grab, "{:?}", p.pose());
    assert!((p.pose().across - 90.0).abs() < 0.5, "{:?}", p.pose());
}

/// A press on the grip that wobbles a little moves nothing.
#[test]
fn a_press_on_its_grip_alone_leaves_it_where_it_opened() {
    let mut p = opened();
    drag(&mut p, (400.0, 53.0), (403.0, 55.0));
    p.release();
    run(&mut p, 1.0);
    assert!(!p.pinned());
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
        island: false,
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
    run(&mut p2, 0.8);
    assert_eq!(p2.pose().collapse, None);
}

#[test]
fn its_edge_moved_it_springs_after_it_from_where_it_was() {
    let mut p = opened();
    let before = p.edge.at(p.along.value, p.across.value);
    let mut docks = p.docks.clone();
    docks[0].edge.edge = 60.0;
    p.reframe(docks);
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
    assert!(!p.spec.grab && p.spec.input.is_empty());
    run(&mut p, 0.4);
    assert!(p.pose().ripple.is_some());
    run(&mut p, 2.0);
    assert!(p.gone());
}

#[test]
fn landing_its_far_side_sags_a_few_pixels_and_springs_back_once() {
    let mut p = hanging();
    let (mut lowest, mut highest) = (0.0f32, 0.0f32);
    for _ in 0..90 {
        p.step(1.0 / 60.0);
        let landing = p.pose().landing;
        (lowest, highest) = (lowest.min(landing), highest.max(landing));
    }
    assert!(highest > 3.0 && highest < 8.0, "{highest}");
    assert!(lowest > -0.1, "{lowest}");
    run(&mut p, 0.5);
    assert!(!p.moving());
}

#[test]
fn what_it_holds_arrives_after_the_drop_and_leaves_as_it_folds() {
    let mut p = hanging();
    run(&mut p, 0.15);
    assert_eq!(p.pose().opened(), 0.0);
    run(&mut p, 1.0);
    assert_eq!(p.pose().opened(), 1.0);
    p.close();
    run(&mut p, 0.1);
    assert!(p.pose().opened() < 0.05, "{:?}", p.pose());
    assert!(p.pose().grow > 0.5, "{:?}", p.pose());
}

/// However quickly it comes out, it keeps drawing until what it holds has
/// arrived.
#[test]
fn what_it_holds_arrives_after_a_quick_drop_too() {
    let mut p = hanging();
    p.anim.popout = Motion::within(0.05);
    let mut frames = 0;
    while p.moving() && frames < 120 {
        p.step(1.0 / 60.0);
        frames += 1;
    }
    assert_eq!(p.pose().opened(), 1.0);
}

/// Sent from 400 to where a card 440 by 300 hangs at 1200, it goes there
/// along the bar and grows to that size, its middle never going back on
/// its way, and it stays open all the way, rather than folding.
#[test]
fn a_rehung_card_slides_and_resizes_without_folding() {
    let mut p = opened();
    p.rehang(hanging_at(1200.0, (440.0, 300.0)));
    let mut along = p.pose().along;
    for _ in 0..30 {
        p.step(1.0 / 60.0);
        let pose = p.pose();
        assert!(!p.closing() && pose.grow > 0.99, "{pose:?}");
        assert!(pose.along >= along, "{pose:?}");
        along = pose.along;
    }
    run(&mut p, 1.0);
    assert!(!p.moving());
    let mut there = hanging_at(1200.0, (440.0, 300.0));
    run(&mut there, 1.5);
    assert_eq!(p.rect(), there.rect());
    assert!(p.spec.grab, "still loose, with the grab");
}

#[test]
fn arrived_runs_from_0_to_1_over_the_move() {
    let mut p = opened();
    assert_eq!(p.arrived(), 1.0, "going nowhere");
    p.rehang(hanging_at(1200.0, (440.0, 300.0)));
    let mut arrived = vec![p.arrived()];
    while p.moving() && arrived.len() < 120 {
        p.step(1.0 / 60.0);
        arrived.push(p.arrived());
    }
    assert_eq!(arrived[0], 0.0);
    assert!(arrived.windows(2).all(|a| a[1] >= a[0]), "{arrived:?}");
    assert!(arrived[10] > 0.5 && arrived[10] < 1.0, "{arrived:?}");
    assert_eq!(arrived.last(), Some(&1.0));
    // A resize once it is there is no move of its own.
    p.regrow((300.0, 200.0));
    assert_eq!(p.arrived(), 1.0);
}

#[test]
fn the_waves_where_it_docks_run_out_sooner_than_where_it_breaks() {
    let mut p = opened();
    pull(&mut p, 100.0);
    p.release();
    while p.pose().ripple.is_none() {
        p.step(1.0 / 60.0);
    }
    // A fifth of a second later, through what a broken neck's waves are
    // after a third.
    run(&mut p, 0.2);
    let (_, t) = p.pose().ripple.unwrap();
    assert!(t > 0.33, "{t}");
    run(&mut p, 0.45);
    let (_, t) = p.pose().ripple.unwrap();
    assert!(t >= p.anim.ripples.duration, "{t}");
}

#[test]
fn the_grip_shows_the_hand() {
    let mut p = opened();
    assert_eq!(p.cursor((400.0, 53.0)), Cursor::Grab);
    assert_eq!(p.cursor((400.0, 150.0)), Cursor::Default);
    p.hold((400.0, 53.0));
    assert_eq!(p.cursor((400.0, 150.0)), Cursor::Grabbing);
}

// ── The bar's island ─────────────────────────────────────────────────────────

/// Below a bar from 860 to 1060 that hangs from a frame 8 wide, 36 behind
/// its edge at 44, too short for it: the bar's island, open.
fn island() -> Card {
    let edge = Edge {
        straight: (860.0, 1060.0),
        ..bar()
    };
    let shape = Bar {
        ends: (860.0, 1060.0),
        rounded: (0.0, 0.0),
        back: (0.0, 0.0),
        past: 0.0,
        thickness: 44.0,
        hangs: Some((36.0, 14.0)),
        curves: None,
        reach: (0.0, 0.0),
        sides: [None, None],
        casts: false,
    };
    let dock = Look::new(&Config::default(), &animation()).bar_dock(edge, SIZE, Some(shape));
    assert!(dock.island);
    let mut p = Card::new(popup(), vec![dock], SIZE, 960.0, animation(), 0.0);
    run(&mut p, 1.5);
    p
}

/// Its top, where the grip is, on the frame's inside, and where it is
/// held, 9 below that.
const ISLAND_GRIP: (f32, f32) = (960.0, 8.0 + 9.0);

/// Taken by its grip, it eases into the bar and a card hanging from the
/// bar's edge below it, a frame at a time, and back into the island as
/// it is let go there.
#[test]
fn gripped_the_island_lets_go_into_the_bar_and_the_card() {
    let mut p = island();
    assert_eq!(p.pose().island, 1.0);
    assert_eq!(p.rect()[0].y, 8.0);
    assert!(p.on_grip(ISLAND_GRIP));
    p.hold(ISLAND_GRIP);
    let mut tops = vec![p.rect()[0].y];
    for _ in 0..30 {
        p.step(1.0 / 60.0);
        tops.push(p.rect()[0].y);
    }
    assert!(
        tops.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 6.0),
        "{tops:?}"
    );
    assert!(p.pose().island < 0.01, "{:?}", p.pose());
    assert!((p.rect()[0].y - 44.0).abs() < 0.5, "{tops:?}");
    p.release();
    run(&mut p, 1.0);
    assert_eq!(p.pose().island, 1.0);
    assert_eq!(p.rect()[0].y, 8.0);
}

/// Pulled off by its grip, the card breaks free of the bar as any card,
/// is never the island while it is free, and the bar draws back to its
/// own ends behind it.
#[test]
fn pulled_off_the_island_breaks_free_and_the_bar_draws_back() {
    let mut p = island();
    p.hold(ISLAND_GRIP);
    drag_steps(&mut p, ISLAND_GRIP, (960.0, 600.0), 30);
    run(&mut p, 0.5);
    assert!(p.out());
    p.release();
    run(&mut p, 1.5);
    assert!(p.out() && p.pose().island == 0.0, "{:?}", p.pose());
    assert!(p.rect()[0].y > 400.0, "{:?}", p.rect());
    let (mut scene, look) = (Scene::new(), Look::new(&Config::default(), &animation()));
    let bar = p.bar().unwrap();
    draw(
        &mut scene,
        &p.edge,
        Some(&bar),
        &look,
        &p.pose(),
        &Theme::builtin(),
    );
    assert!(covered(&scene, 861.0, 20.0) && covered(&scene, 1059.0, 20.0));
    assert!(!covered(&scene, 859.0, 20.0) && !covered(&scene, 1061.0, 20.0));
}
