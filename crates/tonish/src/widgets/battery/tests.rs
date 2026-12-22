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
use crate::config::Config;
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, drawn};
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

/// On a bar along the top at the shipped size, with the shipped settings,
/// showing `read` as UPower's.
fn widget(read: Option<Result<Read, Missing>>) -> Battery {
    widget_with(&Config::default().battery, read)
}

fn widget_with(settings: &config::BatterySettings, read: Option<Result<Read, Missing>>) -> Battery {
    upower::read_as(read);
    let config = Config::default();
    let symbols = Symbols::from_config(&config);
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    with_pen(|pen| Battery::new(settings, &symbols, crate::fonts::SHIPPED, fit, pen.fonts))
}

/// Where the tests draw it on the bar.
fn center() -> Point {
    Point::new(200.0, 20.0)
}

/// The widget drawn on the bar, with the icons it drew.
fn on_bar(w: &Battery) -> (Scene, Vec<Drawn>) {
    with_pen(|pen| {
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
    assert_eq!(words(&b), "79% · 3 h 42 min left");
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

/// The bar's own colour under the bolt edges it, so that it reads over
/// the fill, which still shows the level.
#[test]
fn charging_a_bolt_sits_over_the_battery() {
    let charging = Read {
        state: State::Charging,
        to_full: 25 * 60,
        ..sample()
    };
    let w = widget(Some(Ok(charging)));
    let (scene, icons) = on_bar(&w);
    let (icon_at, _) = w.places(center());
    let side = w.side * w.k;
    let (rest, surface, primary) = with_pen(|pen| {
        (
            pen.icons.rest(pen.theme),
            pen.theme.surface,
            pen.theme.primary,
        )
    });
    let drawn: Vec<_> = icons.iter().map(|d| (d.symbol, d.color, d.side)).collect();
    assert_eq!(
        drawn,
        [
            (Symbol::Battery, rest, side),
            (Symbol::Bolt, surface, side * BOLT_EDGE),
            (Symbol::Bolt, rest, side * BOLT),
        ]
    );
    assert!(icons.iter().all(|d| d.center == icon_at), "one middle");
    assert!(
        reading(&scene, primary).is_some(),
        "the fill under the bolt"
    );
    assert_eq!(outside_the_icon(&w, &scene), 0, "no ring");
    assert!(says(&w, &scene, "0:25"), "the time to full");
}

/// A set's own battery has a level drawn into it, so the bar draws
/// tonish's, which the fill fits, in the set's style; the bolt is the
/// set's.
#[test]
fn every_icon_set_draws_the_battery_filled() {
    let charging = Read {
        state: State::Charging,
        ..sample()
    };
    let w = widget(Some(Ok(charging)));
    for set in IconSet::ALL {
        let (scene, icons, primary) = with_pen(|pen| {
            pen.icons.set = set;
            let mut scene = Scene::new();
            let ((), icons) = drawn(|| w.draw(&mut scene, center(), pen));
            (scene, icons, pen.theme.primary)
        });
        let sets: Vec<_> = icons.iter().map(|d| (d.symbol, d.set)).collect();
        assert_eq!(
            sets,
            [
                (Symbol::Battery, IconSet::Tonish),
                (Symbol::Bolt, set),
                (Symbol::Bolt, set),
            ],
            "{set:?}"
        );
        assert!(reading(&scene, primary).is_some(), "{set:?}'s fill");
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
/// battery in the widget's middle.
#[test]
fn with_both_off_the_battery_stands_alone_and_the_widget_is_as_long_as_it() {
    let settings = config::BatterySettings {
        level: false,
        time: false,
        ..Config::default().battery
    };
    for read in [sample(), held()] {
        let w = widget_with(&settings, Some(Ok(read.clone())));
        let (scene, icons) = on_bar(&w);
        assert_eq!(icons.len(), 1, "the battery alone");
        for text in ["79%", "80%", "3:42", "79% 3:42"] {
            assert!(!says(&w, &scene, text), "{text} at {}%", read.percentage);
        }
    }
    let config = Config::default();
    let symbols = Symbols::from_config(&config);
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let fit = Fit::new(orientation, config.bar.thickness);
        let w = with_pen(|pen| {
            Battery::new(&settings, &symbols, crate::fonts::SHIPPED, fit, pen.fonts)
        });
        let alone = (2.0 * ROOM + w.side) * w.k;
        assert!((w.length() - alone).abs() < 1e-4, "{orientation:?}");
        let (icon_at, _) = w.places(center());
        let off = (icon_at.x - center().x).hypot(icon_at.y - center().y);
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
