//! The battery: what UPower's answers make of it, the battery and the text
//! on the bar, and the panel's level, graph, rows, stops and devices. UPower
//! is what a test has the widget read, and the power mode the tests'
//! stand-in daemon, which switches at once.

use renderer::{Point, Rgba, Scene};

use super::panel::Layout;
use super::upower::{
    self, Battery as Read, Device, History, Limit, Missing, Properties, battery_of, history_of,
};
use super::*;
use crate::config::{BadgeCorner, Config};
use crate::icons::badge::{self, Glyph};
use crate::icons::sets::IconSet;
use crate::icons::symbols::{BATTERY_INSIDE, Drawn, drawn};
use crate::testing::{until, with_pen, written_in};
use crate::widgets::powermode::{self, Mode};

/// UPower's `Type` of a mouse, which has a battery of its own.
const MOUSE: u32 = 5;

/// The display device of a laptop on its battery, at 79 %, 3 h 42 min
/// from empty, drawing 9.5 W.
fn display() -> Properties {
    Properties {
        kind: Some(2),
        is_present: Some(true),
        power_supply: Some(true),
        percentage: Some(79.0),
        state: Some(2),
        time_to_empty: Some(3 * 3600 + 42 * 60),
        time_to_full: Some(0),
        energy_rate: Some(9.5),
        ..Properties::default()
    }
}

/// The battery behind it, at 75 % of new after 212 cycles, held between
/// 70 and 80 %, with a history.
fn own() -> (String, Properties) {
    let p = Properties {
        kind: Some(2),
        is_present: Some(true),
        power_supply: Some(true),
        percentage: Some(79.0),
        capacity: Some(75.0),
        charge_cycles: Some(212),
        charge_threshold_supported: Some(true),
        charge_threshold_enabled: Some(true),
        charge_start_threshold: Some(70),
        charge_end_threshold: Some(80),
        has_history: Some(true),
        ..Properties::default()
    };
    ("/org/freedesktop/UPower/devices/battery_BAT0".into(), p)
}

/// The mains, which UPower lists among its devices too.
fn mains() -> (String, Properties) {
    let p = Properties {
        kind: Some(1),
        power_supply: Some(true),
        ..Properties::default()
    };
    ("/org/freedesktop/UPower/devices/line_power_AC".into(), p)
}

fn mouse() -> (String, Properties) {
    let p = Properties {
        kind: Some(MOUSE),
        is_present: Some(true),
        power_supply: Some(false),
        model: Some("MX Master 3".into()),
        percentage: Some(54.0),
        ..Properties::default()
    };
    (
        "/org/freedesktop/UPower/devices/mouse_hidpp_battery_0".into(),
        p,
    )
}

/// The battery the display device and its own make, with the mouse.
fn sample() -> Read {
    battery_of(&display(), &[mains(), own(), mouse()]).unwrap()
}

/// On the mains, held at the limit: UPower's pending charge, with no time.
fn held() -> Read {
    Read {
        state: State::PendingCharge,
        percentage: 80.0,
        to_empty: 0,
        rate: 0.0,
        ..sample()
    }
}

/// Charging, 25 min from full.
fn charging() -> Read {
    Read {
        state: State::Charging,
        to_full: 25 * 60,
        ..sample()
    }
}

/// On its battery at 12 %, under the shipped alert level of 15.
fn low() -> Read {
    Read {
        percentage: 12.0,
        ..sample()
    }
}

/// On the mains and full, as UPower says it.
fn full() -> Read {
    Read {
        state: State::Full,
        percentage: 100.0,
        to_empty: 0,
        rate: 0.0,
        ..sample()
    }
}

/// On a bar along the top at the shipped size, with the shipped settings,
/// showing `read` as UPower's.
fn widget(read: Option<Result<Read, Missing>>) -> Battery {
    widget_with(&Config::default().battery, read)
}

fn widget_with(settings: &config::BatterySettings, read: Option<Result<Read, Missing>>) -> Battery {
    built(settings, Orientation::Horizontal, shipped_corner(), read)
}

/// With the shipped settings, on a bar that lies `orientation`, with the
/// badges on `corner`.
fn widget_on(
    orientation: Orientation,
    corner: BadgeCorner,
    read: Option<Result<Read, Missing>>,
) -> Battery {
    built(&Config::default().battery, orientation, corner, read)
}

fn built(
    settings: &config::BatterySettings,
    orientation: Orientation,
    corner: BadgeCorner,
    read: Option<Result<Read, Missing>>,
) -> Battery {
    upower::read_as(read);
    let config = Config::default();
    let mut symbols = Symbols::from_config(&config);
    symbols.badge_corner = corner;
    let fit = Fit::new(orientation, config.bar.thickness);
    with_pen(|pen| Battery::new(settings, &symbols, crate::fonts::SHIPPED, fit, pen.fonts))
}

/// The corner the badges ship on, which the tests' pen has.
fn shipped_corner() -> BadgeCorner {
    Config::default().icons.badge_corner
}

/// How far one badge reaches past the battery along its bar, before it and
/// after it, with the badges on `corner`.
fn badge_reach(w: &Battery, corner: BadgeCorner) -> (f32, f32) {
    let mut symbols = Symbols::from_config(&Config::default());
    symbols.badge_corner = corner;
    icon_badge::reach(&symbols, w.side, w.orientation, 1)
}

/// Where the tests draw it on the bar.
fn center() -> Point {
    Point::new(200.0, 20.0)
}

/// The widget drawn on the bar, with the icons it drew.
fn on_bar(w: &Battery) -> (Scene, Vec<Drawn>) {
    on_bar_with(w, shipped_corner())
}

/// As [`on_bar`], by a pen with the badges on `corner`.
fn on_bar_with(w: &Battery, corner: BadgeCorner) -> (Scene, Vec<Drawn>) {
    with_pen(|pen| {
        pen.icons.badge_corner = corner;
        let mut scene = Scene::new();
        let ((), icons) = drawn(|| w.draw(&mut scene, center(), pen));
        (scene, icons)
    })
}

/// Whether the bar's text says `text`.
fn says(w: &Battery, scene: &Scene, text: &str) -> bool {
    written_in(scene, Family::Sans, text, w.size * w.k).is_some_and(|at| !at.is_empty())
}

/// The battery's fill: the one shape in the scheme's accent, or its bad
/// colour.
fn reading(scene: &Scene, color: Rgba) -> Option<&dyn renderer::Shape> {
    (scene.shapes.iter())
        .map(|s| s.as_ref())
        .find(|s| s.color() == color)
}

/// The glyph `w` draws in its badge on `corner`, if it wears one there:
/// the one seated on that corner, as a badge seats its glyph.
fn glyph_on(w: &Battery, corner: BadgeCorner) -> Option<badge::Drawn> {
    let ((), glyphs) = badge::drawn(|| {
        on_bar_with(w, corner);
    });
    let (icon_at, _) = w.places(center());
    let at = icon_badge::corner(icon_at, w.side * w.k, corner);
    (glyphs.into_iter()).find(|g| g.center == badge::seat(at, g.side, 1.0))
}

/// The badge on `corner` of the battery, if it wears one there: the colour
/// of the disc as large as a badge round the glyph seated on that corner,
/// and the glyph.
fn badge_on(w: &Battery, corner: BadgeCorner, scene: &Scene) -> Option<(Rgba, Glyph)> {
    let glyph = glyph_on(w, corner)?;
    let [p0, p1] = disc(w, glyph.center);
    let same = |a: Point, b: Point| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    let color = (scene.shapes.iter())
        .find(|s| same(s.bounds()[0], p0) && same(s.bounds()[1], p1))
        .map(|s| s.color())?;
    Some((color, glyph.glyph))
}

/// [`badge_on`] the corner the badges ship on.
fn badge(w: &Battery, scene: &Scene) -> Option<(Rgba, Glyph)> {
    badge_on(w, shipped_corner(), scene)
}

/// A badge's disc on the battery, round `at`.
fn disc(w: &Battery, at: Point) -> [Point; 2] {
    let half = with_pen(|pen| icon_badge::size(&pen.icons, w.side * w.k)) / 2.0;
    [
        Point::new(at.x - half, at.y - half),
        Point::new(at.x + half, at.y + half),
    ]
}

/// tonish's glyph of `symbol`, which a badge holds.
fn glyph(symbol: Symbol) -> Glyph {
    badge::glyph(symbol).unwrap()
}

/// A badge's colour, as shipped.
fn badge_color(kind: Kind) -> Rgba {
    with_pen(|pen| icon_badge::color(pen, kind))
}

/// How many shapes, other than the text, reach past the icons' box: a
/// ring round the battery would.
fn outside_the_icon(w: &Battery, scene: &Scene) -> usize {
    let (at, _) = w.places(center());
    let half = w.side * w.k / 2.0 + 0.5;
    let ink = with_pen(|pen| pen.theme.on_surface.alpha(0.9));
    (scene.shapes.iter())
        .filter(|s| s.color() != ink)
        .map(|s| s.bounds())
        .filter(|[p0, p1]| {
            p0.x < at.x - half || p0.y < at.y - half || p1.x > at.x + half || p1.y > at.y + half
        })
        .count()
}

/// The panel drawn at the top left of its surface, the pointer nowhere.
fn panel(w: &Battery) -> Scene {
    with_pen(|pen| {
        let mut scene = Scene::new();
        let (width, height) = w.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
        w.draw_panel(&mut scene, rect, 1.0, None, pen);
        scene
    })
}

/// Whether a row of the panel says `text`.
fn panel_says(scene: &Scene, text: &str, size: f32) -> bool {
    written_in(scene, Family::Sans, text, size).is_some_and(|at| !at.is_empty())
}

// ── What UPower answers ──────────────────────────────────────────────────────

#[test]
fn the_display_device_s_properties_make_the_battery() {
    let b = sample();
    assert_eq!(b.percentage, 79.0);
    assert_eq!(b.state, State::Discharging);
    assert_eq!((b.to_empty, b.to_full), (3 * 3600 + 42 * 60, 0));
    assert_eq!(b.rate, 9.5);
    assert_eq!(b.capacity, Some(75.0));
    assert_eq!(b.cycles, Some(212));
    let limit = Limit {
        on: true,
        start: 70,
        end: 80,
    };
    assert_eq!(b.limit, Some(limit));
    assert_eq!(b.history.as_deref(), Some(own().0.as_str()));
    assert_eq!(bar_text(&b, false, true).as_deref(), Some("3:42"));
    assert_eq!(words(&b), "79% · 3h 42min left");
}

#[test]
fn a_pending_charge_is_held_at_the_limit_with_no_time() {
    let p = Properties {
        state: Some(5),
        percentage: Some(80.0),
        time_to_empty: Some(0),
        ..display()
    };
    let b = battery_of(&p, &[own()]).unwrap();
    assert_eq!(b.state, State::PendingCharge);
    assert_eq!(time_left(&b), None);
    assert_eq!(bar_text(&b, false, true).as_deref(), Some("80%"));
    assert_eq!(words(&b), "Held at 80% to save the battery");
}

/// Neither the battery that powers the machine nor the mains.
#[test]
fn a_device_without_power_supply_is_listed_among_the_devices() {
    let b = sample();
    let mouse = Device {
        kind: MOUSE,
        model: "MX Master 3".into(),
        percentage: 54.0,
    };
    assert_eq!(b.devices, [mouse]);
    let gone = Properties {
        is_present: Some(false),
        ..mouse_props()
    };
    let b = battery_of(&display(), &[own(), ("/gone".into(), gone)]).unwrap();
    assert!(b.devices.is_empty(), "a device unplugged");
}

fn mouse_props() -> Properties {
    mouse().1
}

/// UPower says it doesn't know the cycles with -1, and a battery whose
/// firmware can't hold a limit has none to show.
#[test]
fn unknown_cycles_and_an_unsupported_limit_are_left_out() {
    let (path, p) = own();
    let p = Properties {
        charge_cycles: Some(-1),
        charge_threshold_supported: Some(false),
        capacity: Some(0.0),
        ..p
    };
    let b = battery_of(&display(), &[(path, p)]).unwrap();
    assert_eq!((b.cycles, b.limit, b.capacity), (None, None, None));
    let names: Vec<_> = panel::rows(&b).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["State", "Power drawn"]);
    let names: Vec<_> = panel::rows(&sample()).into_iter().map(|(n, _)| n).collect();
    let all = ["State", "Power drawn", "Health", "Cycles", "Charge limit"];
    assert_eq!(names, all);
}

/// UPower answers the newest first; a level past either end is kept to it.
#[test]
fn the_history_s_points_are_kept_in_time_order() {
    let h = history_of(vec![(300, 70.0, 2), (200, 101.0, 4), (100, -1.0, 1)]);
    assert_eq!(h.points, [(100, 0.0), (200, 100.0), (300, 70.0)]);
}

/// A desktop's display device is no battery, and one unplugged is none.
#[test]
fn without_a_battery_the_reading_says_so() {
    let desktop = Properties {
        kind: Some(0),
        is_present: Some(false),
        ..Properties::default()
    };
    assert_eq!(battery_of(&desktop, &[mains()]), Err(Missing::NoBattery));
    let unplugged = Properties {
        is_present: Some(false),
        ..display()
    };
    assert_eq!(battery_of(&unplugged, &[]), Err(Missing::NoBattery));
}

// ── On the bar ───────────────────────────────────────────────────────────────

/// Filled from the left to 79 %, in the accent, with nothing round it,
/// and the time beside it.
#[test]
fn on_battery_the_battery_is_filled_to_its_level() {
    let w = widget(Some(Ok(sample())));
    let (scene, icons) = on_bar(&w);
    let (icon_at, text_at) = w.places(center());
    let side = w.side * w.k;
    let symbols: Vec<_> = icons.iter().map(|d| (d.symbol, d.set)).collect();
    assert_eq!(symbols, [(Symbol::Battery, IconSet::Tonish)]);
    assert_eq!((icons[0].center, icons[0].side), (icon_at, side));
    let primary = with_pen(|pen| pen.theme.primary);
    let [p0, p1] = reading(&scene, primary).expect("the fill").bounds();
    let [left, top, right, bottom] = BATTERY_INSIDE;
    let at = |v: f32| (v - 12.0) * side / 24.0;
    let full = (right - left) * side / 24.0;
    assert!(
        (p0.x - (icon_at.x + at(left))).abs() < 0.01,
        "from the left"
    );
    assert!(((p1.x - p0.x) - 0.79 * full).abs() < 0.01, "to 79%");
    assert!((p0.y - (icon_at.y + at(top))).abs() < 0.01);
    assert!((p1.y - (icon_at.y + at(bottom))).abs() < 0.01);
    assert_eq!(outside_the_icon(&w, &scene), 0, "no ring");
    assert!(says(&w, &scene, "3:42"));
    assert!(text_at.x > icon_at.x, "the text after the battery");
}

/// The badge says that it charges, so no bolt lies over the fill, which
/// shows the level alone.
#[test]
fn charging_a_bolt_badge_sits_on_the_battery_s_corner() {
    let w = widget(Some(Ok(charging())));
    let (scene, icons) = on_bar(&w);
    let (icon_at, _) = w.places(center());
    let side = w.side * w.k;
    let (rest, primary, surface) = with_pen(|pen| {
        (
            pen.icons.rest(pen.theme),
            pen.theme.primary,
            pen.theme.surface,
        )
    });
    let drawn: Vec<_> = icons
        .iter()
        .map(|d| (d.symbol, d.center, d.color))
        .collect();
    assert_eq!(
        drawn,
        [(Symbol::Battery, icon_at, rest)],
        "no bolt of the set's"
    );
    let on = glyph_on(&w, shipped_corner()).expect("a glyph on the corner");
    assert_eq!((on.glyph, on.color), (glyph(Symbol::Bolt), surface));
    let d = with_pen(|pen| icon_badge::size(&pen.icons, side));
    assert!(on.side < d, "as small as a badge holds it");
    let bolt = (badge_color(Kind::BatteryCharging), glyph(Symbol::Bolt));
    assert_eq!(badge(&w, &scene), Some(bolt));
    assert!(reading(&scene, primary).is_some(), "the fill");
    assert!(says(&w, &scene, "0:25"), "the time to full");
}

/// The mark is tonish's own glyph, as bold as the symbols' are, cut out of
/// the disc in the bar's colour; the battery keeps its bad colour.
#[test]
fn low_on_battery_it_wears_an_exclamation_mark() {
    let w = widget(Some(Ok(low())));
    let (scene, icons) = on_bar(&w);
    let (bad, surface) = with_pen(|pen| (pen.theme.bad, pen.theme.surface));
    let drawn: Vec<_> = icons.iter().map(|d| (d.symbol, d.color)).collect();
    assert_eq!(drawn, [(Symbol::Battery, bad)], "no symbol in the badge");
    let mark = (badge_color(Kind::BatteryLow), badge::BANG);
    assert_eq!(badge(&w, &scene), Some(mark));
    let on = glyph_on(&w, shipped_corner()).unwrap();
    assert_eq!(on.color, surface, "cut out of the disc");
    let written = (scene.shapes.iter()).any(|s| s.coverage().is_some() && s.color() == surface);
    assert!(!written, "no letter");
}

/// Full as UPower says it, or on the mains at 100 % without a limit that
/// holds it, which some firmware calls a pending charge; under that, a
/// pending charge without a limit says nothing.
#[test]
fn full_on_the_mains_it_wears_a_tick() {
    let tick = Some((badge_color(Kind::BatteryFull), glyph(Symbol::Check)));
    let pending = |percentage: f32, limit: Option<Limit>| Read {
        state: State::PendingCharge,
        percentage,
        limit,
        ..full()
    };
    let off = Limit {
        on: false,
        start: 70,
        end: 80,
    };
    for (read, want) in [
        (full(), tick),
        (pending(100.0, None), tick),
        (pending(99.5, Some(off)), tick),
        (pending(99.0, None), None),
        (pending(80.0, Some(off)), None),
    ] {
        let at = (read.state, read.percentage);
        let w = widget(Some(Ok(read)));
        let (scene, _) = on_bar(&w);
        assert_eq!(badge(&w, &scene), want, "{at:?}");
    }
}

/// While the limit is on and UPower has the charge pending, whatever the
/// level, so that a battery held at 100 % wears the shield and not the tick.
#[test]
fn held_at_the_limit_it_wears_a_shield() {
    let shield = Some((badge_color(Kind::BatteryHeld), glyph(Symbol::Shield)));
    let at_100 = Read {
        percentage: 100.0,
        ..held()
    };
    for read in [held(), at_100] {
        let level = read.percentage;
        let w = widget(Some(Ok(read)));
        let (scene, _) = on_bar(&w);
        assert_eq!(badge(&w, &scene), shield, "{level}");
    }
}

/// Not at 100 % either, while it still runs on the battery.
#[test]
fn on_battery_above_the_alert_it_wears_no_badge() {
    let at = |percentage: f32| Read {
        percentage,
        ..sample()
    };
    for read in [sample(), at(16.0), at(100.0)] {
        let level = read.percentage;
        let w = widget(Some(Ok(read)));
        let (scene, icons) = on_bar(&w);
        assert_eq!(badge(&w, &scene), None, "{level}");
        assert_eq!(icons.len(), 1, "{level}: the battery alone");
        assert_eq!(outside_the_icon(&w, &scene), 0, "{level}");
    }
}

/// On the charger it is no longer a warning, and it charges.
#[test]
fn a_low_battery_on_the_charger_wears_the_bolt() {
    let read = Read {
        state: State::Charging,
        ..low()
    };
    let w = widget(Some(Ok(read)));
    let (scene, icons) = on_bar(&w);
    let bolt = (badge_color(Kind::BatteryCharging), glyph(Symbol::Bolt));
    assert_eq!(badge(&w, &scene), Some(bolt));
    let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
    assert_eq!(symbols, [Symbol::Battery]);
}

#[test]
fn without_a_battery_there_is_no_badge() {
    for missing in [Missing::NoBattery, Missing::Unreachable("no UPower".into())] {
        let w = widget(Some(Err(missing.clone())));
        let (scene, icons) = on_bar(&w);
        assert_eq!(badge(&w, &scene), None, "{missing:?}");
        let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
        assert_eq!(symbols, [Symbol::BatteryOff], "{missing:?}");
        assert_eq!(outside_the_icon(&w, &scene), 0, "{missing:?}");
    }
}

/// Held at the limit, the hover's second figure says so, after the shield
/// the bar's badge holds.
#[test]
fn held_at_the_limit_the_hover_says_so_after_a_shield() {
    let w = widget(Some(Ok(held())));
    let facts = w.facts(&Zoned::now()).unwrap();
    assert_eq!(facts.figures()[1], ("Held", "at 80% to save the battery"));
    let shield = crate::widgets::hover::Mark::Symbol(Symbol::Shield);
    assert_eq!(facts.marks()[1], Some(shield));
}

/// On its battery the hover's second figure is the time left, rounded up
/// to the minute, as a duration, which a hover draws with its units faint.
#[test]
fn on_its_battery_the_hover_says_the_time_left_as_a_duration() {
    let w = widget(Some(Ok(sample())));
    let facts = w.facts(&Zoned::now()).unwrap();
    assert_eq!(facts.figures()[1], ("Left", "3h 42min"));
    let left = Span::minutes(3 * 3600 + 42 * 60);
    assert_eq!(facts.spans()[1], Some(left));
}

/// One badge's room on the badges' side along the bar, whatever the state
/// and without a battery, so that the bar's parts don't move as the state
/// changes. Down a side the badge reaches across the bar too, so the
/// widget is scaled to keep the badge on the bar.
#[test]
fn its_length_keeps_the_badge_s_room_in_every_state() {
    let thickness = Config::default().bar.thickness;
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let unread = widget_on(orientation, shipped_corner(), None);
        let (before, after) = badge_reach(&unread, shipped_corner());
        assert!(before + after > 0.0);
        let (k, text_w) = (unread.k, unread.text_w);
        let text = match orientation {
            Orientation::Horizontal => text_w,
            Orientation::Vertical => unread.size * crate::widgets::LINE,
        };
        let want = 2.0 * ROOM + unread.side + before + after + GAP + text;
        assert!((unread.length() - want * k).abs() < 1e-3, "{orientation:?}");
        assert!(unread.across() <= thickness, "{orientation:?}");
        for read in [
            Ok(sample()),
            Ok(charging()),
            Ok(low()),
            Ok(full()),
            Ok(held()),
            Err(Missing::NoBattery),
        ] {
            let state = read.as_ref().map(|b| (b.state, b.percentage)).ok();
            let w = widget_on(orientation, shipped_corner(), Some(read));
            let said = format!("{orientation:?} {state:?}");
            assert_eq!(w.length(), unread.length(), "{said}");
            assert_eq!(w.across(), unread.across(), "{said}");
            let (scene, _) = on_bar(&w);
            let (along, across) = (w.length() / 2.0 + 0.01, w.across() / 2.0 + 0.01);
            for s in &scene.shapes {
                let [a, b] = s.bounds();
                let (a_along, b_along, a_across, b_across, mid_along, mid_across) =
                    match orientation {
                        Orientation::Horizontal => (a.x, b.x, a.y, b.y, center().x, center().y),
                        Orientation::Vertical => (a.y, b.y, a.x, b.x, center().y, center().x),
                    };
                assert!(
                    a_along >= mid_along - along && b_along <= mid_along + along,
                    "{said} along: {a:?} {b:?}"
                );
                if orientation == Orientation::Vertical {
                    assert!(
                        a_across >= mid_across - across && b_across <= mid_across + across,
                        "{said} across: {a:?} {b:?}"
                    );
                }
            }
        }
    }
}

/// On every corner the badge is on that corner of the battery, and the
/// widget keeps its room on that side alone, as long as on any other.
#[test]
fn the_badge_follows_the_icons_corner() {
    let length = widget(None).length();
    for corner in [
        BadgeCorner::TopLeft,
        BadgeCorner::TopRight,
        BadgeCorner::BottomLeft,
        BadgeCorner::BottomRight,
    ] {
        let w = widget_on(Orientation::Horizontal, corner, Some(Ok(charging())));
        let (scene, _) = on_bar_with(&w, corner);
        let bolt = (badge_color(Kind::BatteryCharging), glyph(Symbol::Bolt));
        assert_eq!(badge_on(&w, corner, &scene), Some(bolt), "{corner:?}");
        let (before, after) = badge_reach(&w, corner);
        let left = matches!(corner, BadgeCorner::TopLeft | BadgeCorner::BottomLeft);
        assert_eq!((before > 0.0, after > 0.0), (left, !left), "{corner:?}");
        assert_eq!(w.length(), length, "{corner:?}");
        let (icon_at, _) = w.places(center());
        let start = icon_at.x - w.side * w.k / 2.0 - (center().x - length / 2.0);
        assert!(
            (start - (ROOM + before) * w.k).abs() < 1e-3,
            "{corner:?}: {start}"
        );
        let (first, last) = (scene.shapes.iter()).fold((f32::MAX, f32::MIN), |(a, b), s| {
            let [p0, p1] = s.bounds();
            (a.min(p0.x), b.max(p1.x))
        });
        assert!(
            first >= center().x - length / 2.0 && last <= center().x + length / 2.0,
            "{corner:?}: {first} to {last}"
        );
    }
}

/// The battery is the applied set's, an empty one that the level fills; the
/// bolt in its badge is tonish's glyph in every set.
#[test]
fn every_icon_set_draws_the_battery_filled() {
    let w = widget(Some(Ok(charging())));
    for set in IconSet::ALL {
        let ((scene, icons, primary), glyphs) = badge::drawn(|| {
            with_pen(|pen| {
                pen.icons.set = set;
                let mut scene = Scene::new();
                let ((), icons) = drawn(|| w.draw(&mut scene, center(), pen));
                (scene, icons, pen.theme.primary)
            })
        });
        let sets: Vec<_> = icons.iter().map(|d| (d.symbol, d.set)).collect();
        assert_eq!(sets, [(Symbol::Battery, set)], "{set:?}");
        let glyphs: Vec<_> = glyphs.iter().map(|g| g.glyph).collect();
        assert_eq!(glyphs, [glyph(Symbol::Bolt)], "{set:?}");
        assert!(reading(&scene, primary).is_some(), "{set:?}'s fill");
    }
}

/// At a full battery, the fill's box has the body's wall round it on every
/// side, in any set, and covers no pixel the wall inks by more than half,
/// but for the one its edge lands in: the wall is drawn on whole pixels,
/// and the fill is not. Four physical pixels to tonish's one, so that a
/// hairline's wall inks a pixel that far too.
#[test]
fn the_fill_lies_inside_every_set_s_battery() {
    let full = Read {
        percentage: 100.0,
        ..sample()
    };
    let w = widget(Some(Ok(full)));
    for set in IconSet::ALL {
        with_pen(|pen| {
            (pen.icons.set, pen.scale) = (set, 4.0);
            let mut scene = Scene::new();
            w.draw(&mut scene, center(), pen);
            let [f0, f1] = reading(&scene, pen.theme.primary).unwrap().bounds();
            let shell = scene.shapes.iter().find(|s| s.pixels().is_some()).unwrap();
            let ([b0, b1], pixels) = (shell.bounds(), shell.pixels().unwrap());
            let (across, down) = pixels.size;
            let step = (b1.x - b0.x) / across as f32;
            let wall: Vec<Point> = (0..across * down)
                .filter(|i| pixels.rgba[4 * i + 3] > 128)
                .map(|i| {
                    let (x, y) = ((i % across) as f32, (i / across) as f32);
                    Point::new(b0.x + (x + 0.5) * step, b0.y + (y + 0.5) * step)
                })
                .collect();
            let within = |p: &Point| {
                p.x > f0.x + step && p.x < f1.x - step && p.y > f0.y + step && p.y < f1.y - step
            };
            assert!(!wall.iter().any(within), "{set:?}: {f0:?} to {f1:?}");
            let middle = Point::new((f0.x + f1.x) / 2.0, (f0.y + f1.y) / 2.0);
            let near = |a: f32, b: f32| (a - b).abs() < step;
            let (left, right) = (
                wall.iter().any(|p| near(p.y, middle.y) && p.x < f0.x),
                wall.iter().any(|p| near(p.y, middle.y) && p.x > f1.x),
            );
            let (over, under) = (
                wall.iter().any(|p| near(p.x, middle.x) && p.y < f0.y),
                wall.iter().any(|p| near(p.x, middle.x) && p.y > f1.y),
            );
            assert!(left && right && over && under, "{set:?}: no wall round it");
        });
    }
}

/// UPower has no time while the limit holds it, so the level stands in
/// for the time alone.
#[test]
fn held_at_the_limit_it_shows_the_percentage() {
    let w = widget(Some(Ok(held())));
    let (scene, _) = on_bar(&w);
    assert!(says(&w, &scene, "80%"));
}

/// The level first, then the time, as the hover has them; held at the
/// limit, the level alone, with no second level standing in.
#[test]
fn with_the_level_and_the_time_on_both_stand_beside_the_battery() {
    let settings = config::BatterySettings {
        level: true,
        ..Config::default().battery
    };
    let w = widget_with(&settings, Some(Ok(sample())));
    let (scene, _) = on_bar(&w);
    assert!(says(&w, &scene, "79% 3:42"));
    assert_eq!(bar_text(&held(), true, true).as_deref(), Some("80%"));
}

#[test]
fn with_the_level_alone_the_time_is_left_out() {
    let settings = config::BatterySettings {
        level: true,
        time: false,
        ..Config::default().battery
    };
    let w = widget_with(&settings, Some(Ok(sample())));
    let (scene, _) = on_bar(&w);
    assert!(says(&w, &scene, "79%"));
    assert!(!says(&w, &scene, "3:42"));
    assert!(!says(&w, &scene, "79% 3:42"));
}

/// No text and none of its room, across the bar and down a side, the
/// battery and its badge's room in the widget's middle.
#[test]
fn with_both_off_the_battery_stands_alone_and_the_widget_is_as_long_as_it() {
    let settings = config::BatterySettings {
        level: false,
        time: false,
        ..Config::default().battery
    };
    for (read, shield) in [(sample(), None), (held(), Some(glyph(Symbol::Shield)))] {
        let w = widget_with(&settings, Some(Ok(read.clone())));
        let (scene, icons) = on_bar(&w);
        let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
        assert_eq!(symbols, [Symbol::Battery], "the battery alone");
        let wears = badge(&w, &scene).map(|(_, glyph)| glyph);
        assert_eq!(wears, shield, "and its badge");
        for text in ["79%", "80%", "3:42", "79% 3:42"] {
            assert!(!says(&w, &scene, text), "{text} at {}%", read.percentage);
        }
    }
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let w = built(&settings, orientation, shipped_corner(), None);
        let (before, after) = badge_reach(&w, shipped_corner());
        assert!(before + after > 0.0, "{orientation:?}");
        let alone = (2.0 * ROOM + w.side + before + after) * w.k;
        assert!((w.length() - alone).abs() < 1e-4, "{orientation:?}");
        let (icon_at, _) = w.places(center());
        let along = (before - after) / 2.0 * w.k;
        let want = match orientation {
            Orientation::Horizontal => Point::new(center().x + along, center().y),
            Orientation::Vertical => Point::new(center().x, center().y + along),
        };
        let off = (icon_at.x - want.x).hypot(icon_at.y - want.y);
        assert!(off < 1e-4, "{orientation:?} off by {off}");
    }
}

/// Below `battery.alert` on battery, but not while it charges back.
#[test]
fn below_the_alert_level_it_takes_the_bad_colour() {
    let low = Read {
        percentage: 12.0,
        ..sample()
    };
    let (bad, primary, rest) =
        with_pen(|pen| (pen.theme.bad, pen.theme.primary, pen.icons.rest(pen.theme)));
    let w = widget(Some(Ok(low.clone())));
    let (scene, icons) = on_bar(&w);
    assert_eq!(icons[0].color, bad);
    let [left, _, right, _] = BATTERY_INSIDE;
    let full = (right - left) * w.side * w.k / 24.0;
    let [p0, p1] = reading(&scene, bad).expect("the fill").bounds();
    assert!(
        ((p1.x - p0.x) - 0.12 * full).abs() < 0.01,
        "the fill to 12%"
    );
    assert!(reading(&scene, primary).is_none());
    let charging = Read {
        state: State::Charging,
        ..low.clone()
    };
    let w = widget(Some(Ok(charging)));
    let (scene, icons) = on_bar(&w);
    assert_eq!(icons[0].color, rest);
    assert!(reading(&scene, bad).is_none());
    assert!(reading(&scene, primary).is_some(), "the fill in the accent");
    let above = Read {
        percentage: 16.0,
        ..low
    };
    let (_, icons) = on_bar(&widget(Some(Ok(above))));
    assert_eq!(icons[0].color, rest, "at 16% over the shipped 15");
}

/// Whatever it shows, or without a battery, so that the bar's parts don't
/// move as the time changes.
#[test]
fn its_length_keeps_room_for_the_widest_text() {
    let w = widget(None);
    let widest = with_pen(|pen| {
        (widest(false, true).iter())
            .map(|t| pen.fonts.measure(Family::Sans, t, w.size))
            .fold(0.0, f32::max)
    });
    assert!(w.text_w >= widest);
    let length = w.length();
    for read in [
        Some(Ok(sample())),
        Some(Ok(held())),
        Some(Err(Missing::NoBattery)),
    ] {
        assert_eq!(widget(read).length(), length);
    }
    let level = config::BatterySettings {
        level: true,
        time: false,
        ..Config::default().battery
    };
    let percent_w = with_pen(|pen| pen.fonts.measure(Family::Sans, "100%", w.size));
    assert!(widget_with(&level, None).text_w >= percent_w);
    let both = config::BatterySettings {
        level: true,
        ..Config::default().battery
    };
    let both_w = with_pen(|pen| pen.fonts.measure(Family::Sans, "100% 00:00", w.size));
    let longest = widget_with(&both, None);
    assert!(longest.text_w >= both_w);
    assert!(longest.length() > length, "longer than the time alone");
    for read in [Some(Ok(sample())), Some(Ok(held()))] {
        assert_eq!(widget_with(&both, read).length(), longest.length());
    }
}

/// And nothing before UPower is first read, which would only flash.
#[test]
fn without_upower_it_shows_a_battery_struck_through() {
    let w = widget(None);
    let (scene, icons) = on_bar(&w);
    assert!(icons.is_empty() && scene.shapes.is_empty(), "unread");
    for missing in [Missing::NoBattery, Missing::Unreachable("no UPower".into())] {
        let w = widget(Some(Err(missing.clone())));
        let (scene, icons) = on_bar(&w);
        let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
        assert_eq!(symbols, [Symbol::BatteryOff], "{missing:?}");
        assert_eq!(scene.shapes.len(), 1, "no fill and no text: {missing:?}");
    }
    assert_eq!(
        widget(Some(Err(Missing::NoBattery))).show(&Zoned::now()),
        "no battery"
    );
    assert_eq!(
        widget(Some(Ok(sample()))).show(&Zoned::now()),
        "79% 3:42 left"
    );
}

// ── The panel ────────────────────────────────────────────────────────────────

/// A mark across the level's meter at the limit's end, and the limit in
/// the tile's note; neither while the limit is off.
#[test]
fn the_panel_marks_the_charge_limit_on_the_level() {
    let mark = |scene: &Scene| {
        let ink = with_pen(|pen| pen.theme.on_surface.alpha(0.75));
        (scene.shapes.iter())
            .filter(|s| s.color() == ink)
            .map(|s| s.bounds())
            .find(|[p0, p1]| (p1.x - p0.x - 2.0).abs() < 0.01)
    };
    let w = widget(Some(Ok(sample())));
    let scene = panel(&w);
    assert!(panel_says(&scene, "Limit 80%", 9.0));
    let [p0, p1] = mark(&scene).expect("the limit's mark");
    let (left, right) = (
        sheet::INSET + sheet::PAD,
        panel::WIDTH - sheet::INSET - sheet::PAD,
    );
    let along = ((p0.x + p1.x) / 2.0 - left) / (right - left);
    assert!((along - 0.8).abs() < 0.001, "{along}");
    let off = Read {
        limit: Some(Limit {
            on: false,
            start: 70,
            end: 80,
        }),
        ..sample()
    };
    let scene = panel(&widget(Some(Ok(off))));
    assert!(mark(&scene).is_none());
    assert!(!panel_says(&scene, "Limit 80%", 9.0));
    assert!(panel_says(&scene, "Off", sheet::ROW));
}

/// Where UPower keeps no history, the panel is the graph's room shorter.
#[test]
fn without_history_the_panel_leaves_the_graph_out() {
    upower::history_as(History {
        points: vec![(1, 50.0)],
    });
    let with = Layout::of(&sample());
    let without = Layout::of(&Read {
        history: None,
        ..sample()
    });
    assert!(with.graph.is_some() && without.graph.is_none());
    assert!(without.bottom < with.bottom);
    let w = widget(Some(Ok(sample())));
    assert!(panel_says(&panel(&w), "Last 24 hours", 9.5));
    let w = widget(Some(Ok(Read {
        history: None,
        ..sample()
    })));
    assert!(!panel_says(&panel(&w), "Last 24 hours", 9.5));
}

#[test]
fn the_panel_lists_the_other_devices_batteries() {
    let scene = panel(&widget(Some(Ok(sample()))));
    assert!(panel_says(&scene, "Devices", 10.0));
    assert!(panel_says(&scene, "MX Master 3", sheet::ROW));
    assert!(panel_says(&scene, "54%", sheet::ROW));
    let alone = Read {
        devices: Vec::new(),
        ..sample()
    };
    let scene = panel(&widget(Some(Ok(alone.clone()))));
    assert!(!panel_says(&scene, "Devices", 10.0));
    assert!(Layout::of(&alone).devices.is_none());
}

/// As `tonish msg powermode` switches it, through the tests' daemon.
#[test]
fn a_press_on_a_power_mode_s_stop_switches_it() {
    powermode::stand_in();
    let w = widget(Some(Ok(sample())));
    let (top, _) = Layout::of(&sample()).mode.expect("the power mode's row");
    let i = Mode::ALL
        .iter()
        .position(|m| *m == Mode::Performance)
        .unwrap();
    let [x0, y0, x1, y1] = panel::stop_rect(top, i);
    let at = Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (width, height) = w.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
    assert!(w.pressable(at, rect));
    let below = Point::new(at.x, y1 + 30.0);
    assert_eq!(
        w.press_panel(below, rect, engine::Button::Left),
        Pressed::Nothing
    );
    assert_eq!(
        w.press_panel(at, rect, engine::Button::Left),
        Pressed::Redraw
    );
    assert!(until(|| powermode::active() == Some(Mode::Performance)));
}

#[test]
fn without_power_profiles_daemon_the_power_mode_row_is_left_out() {
    powermode::stand_in_missing();
    assert!(Layout::of(&sample()).mode.is_none());
    let scene = panel(&widget(Some(Ok(sample()))));
    assert!(!panel_says(&scene, "Power mode", sheet::ROW));
    powermode::stand_in();
    assert!(Layout::of(&sample()).mode.is_some());
    let scene = panel(&widget(Some(Ok(sample()))));
    assert!(panel_says(&scene, "Power mode", sheet::ROW));
}
