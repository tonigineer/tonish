//! The power mode on the bar and on its panel: the symbols and the wheel,
//! the slider's stops, its drag, its motion and its lock, the header's line,
//! and the messages' choice. The daemon is the tests' stand-in, which takes
//! a switch at once, and the CPU's governor is the one a test sets.

use std::time::{Duration, Instant};

use engine::Button;
use renderer::{Point, Scene};

use super::governor::{self, Governor};
use super::ppd::stand_in::{self, BUSY};
use super::ppd::{self, Hold, Service};
use super::*;
use crate::config::Config;
use crate::icons::symbols::{Drawn, drawn};
use crate::panel::Orientation;
use crate::testing::{with_pen, written_in};
use crate::theme::Theme;

const FAILED: &str = "org.freedesktop.DBus.Error.Failed";

/// On a bar along the top at the shipped size, with `s` as the daemon's.
fn widget(s: Service) -> PowerMode {
    ppd::read_as(Ok(s));
    let config = Config::default();
    let symbols = Symbols::from_config(&config);
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    PowerMode::new(&symbols, crate::fonts::SHIPPED, fit)
}

/// The sample daemon with only `modes` offered, `active` among them.
fn offering(modes: &[Mode], active: Mode) -> Service {
    Service {
        modes: modes.to_vec(),
        active: Some(active),
        ..ppd::sample()
    }
}

/// The CPU's governor `name` through intel_pstate, as the sample daemon
/// writes its modes, with `games` as GameMode's count.
fn governed(name: &str, games: Option<i32>) -> Governor {
    let g = Governor {
        name: name.into(),
        driver: "intel_pstate".into(),
        games,
    };
    governor::read_as(g.clone());
    g
}

fn daemon() -> Service {
    ppd::service().unwrap().unwrap()
}

fn active() -> Option<Mode> {
    daemon().active
}

/// The panel at the top left of its surface.
fn rect(w: &PowerMode) -> [Point; 2] {
    let (width, height) = w.panel_size();
    [Point::new(0.0, 0.0), Point::new(width, height)]
}

/// On the slider's track, `at` stops from the power saver's.
fn on_slider(at: f32) -> Point {
    Point::new(Layout::of(&ppd::sample()).x(at), TOP + TRACK_AT)
}

/// The panel drawn at `now`, the pointer at `pointer`, as a frame draws
/// it, with the icons it drew.
fn frame(w: &PowerMode, pointer: Option<Point>, now: Instant) -> (Scene, Vec<Drawn>) {
    with_pen(|pen| {
        let mut scene = Scene::new();
        let ((), icons) = drawn(|| w.draw_card(&mut scene, rect(w)[0], 1.0, pointer, pen, now));
        (scene, icons)
    })
}

/// Frames at 60 a second for `seconds` from `start`, the pointer at
/// `pointer`, and the time of the next.
fn play(w: &PowerMode, pointer: Option<Point>, start: Instant, seconds: f32) -> Instant {
    let frames = (seconds * 60.0) as u32;
    for k in 0..frames {
        frame(w, pointer, start + Duration::from_secs_f32(k as f32 / 60.0));
    }
    start + Duration::from_secs_f32(frames as f32 / 60.0)
}

fn knob(w: &PowerMode) -> f32 {
    w.slide.borrow().as_ref().unwrap().knob.value
}

fn press(w: &PowerMode, at: Point) -> Pressed {
    w.press_panel(at, rect(w), Button::Left)
}

/// A press on the slider at `from` stops, a drag to `to` and the release
/// there, drawn for 0.7 s, and the time the frames after it go on from: no
/// earlier than the clock's, which stamps the release's ask, so that the
/// wait for the daemon counts from it.
fn drag(w: &PowerMode, from: f32, to: f32) -> Instant {
    let start = Instant::now();
    frame(w, None, start);
    press(w, on_slider(from));
    let start = play(w, Some(on_slider(from)), start, 0.2);
    let start = play(w, Some(on_slider(to)), start, 0.5);
    w.release_panel();
    start.max(Instant::now())
}

/// Whether the header's line under the title says `text`, whole, as the
/// panel draws it.
fn header_says(w: &PowerMode, text: &str) -> bool {
    let (scene, _) = frame(w, None, Instant::now());
    let size = sheet::PAIR_SUBTITLE_SIZE;
    written_in(&scene, Family::Sans, text, size).is_some_and(|at| !at.is_empty())
}

/// The modes the slider's stops show crossed out now.
fn crossed_out(s: &Service) -> Vec<Mode> {
    let stops = Stops::now(s);
    (Mode::ALL.into_iter())
        .filter(|m| stops.barred[m.stop()].is_some())
        .collect()
}

// ── On the bar ───────────────────────────────────────────────────────────────

fn on_bar(w: &PowerMode) -> Vec<Drawn> {
    let ((), icons) = drawn(|| {
        with_pen(|pen| w.draw(&mut Scene::new(), Point::new(200.0, 20.0), pen));
    });
    icons
}

#[test]
fn the_bar_shows_each_mode_s_symbol() {
    for (mode, symbol) in [
        (Some(Mode::PowerSaver), Symbol::Leaf),
        (Some(Mode::Balanced), Symbol::Gauge),
        (Some(Mode::Performance), Symbol::Bolt),
        (None, Symbol::Gauge),
    ] {
        let w = widget(Service {
            active: mode,
            ..ppd::sample()
        });
        let icons = on_bar(&w);
        let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
        assert_eq!(symbols, [symbol], "{mode:?}");
        let rest = with_pen(|pen| pen.icons.rest(pen.theme));
        assert_eq!(icons[0].color, rest, "{mode:?}");
    }
}

/// Faint, as Bluetooth's rune is while it is off; and nothing before the
/// daemon is first read, which would only flash.
#[test]
fn without_the_service_the_gauge_is_struck_through() {
    let config = Config::default();
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let w = PowerMode::new(&Symbols::from_config(&config), crate::fonts::SHIPPED, fit);
    assert!(on_bar(&w).is_empty(), "unread");
    ppd::read_as(Err("org.freedesktop.DBus.Error.ServiceUnknown".into()));
    let icons = on_bar(&w);
    assert_eq!(icons.len(), 1);
    assert_eq!(icons[0].symbol, Symbol::GaugeOff);
    let rest = with_pen(|pen| pen.icons.rest(pen.theme));
    assert_eq!(icons[0].color, rest.faded(0.5));
    assert_eq!(w.show(&Zoned::now()), "no power-profiles-daemon");
}

/// The thread starts again at every `follow(true)` while the bus can't be
/// reached, and fails alike each time; a change has the NZXT thread look
/// for its devices.
#[test]
fn an_unreachable_bus_draws_the_widget_again_only_for_a_new_error() {
    ppd::unreachable("no bus");
    assert!(ppd::changed());
    assert!(matches!(ppd::service(), Some(Err(_))));
    ppd::unreachable("no bus");
    assert!(!ppd::changed(), "the same error");
    ppd::unreachable("another");
    assert!(ppd::changed());
}

/// Up toward performance and down toward the power saver, a mode a notch
/// and no further than the ends, over those offered alone; a touchpad's
/// fractions add up to a notch.
#[test]
fn the_wheel_steps_through_the_modes_the_service_offers() {
    let w = widget(ppd::sample());
    w.scroll(-1.0);
    assert_eq!(active(), Some(Mode::Performance));
    w.scroll(-1.0);
    assert_eq!(active(), Some(Mode::Performance), "no further");
    w.scroll(1.0);
    w.scroll(1.0);
    assert_eq!(active(), Some(Mode::PowerSaver));
    w.scroll(0.5);
    w.scroll(-0.5);
    w.scroll(-0.5);
    assert_eq!(active(), Some(Mode::PowerSaver), "half a notch up");
    w.scroll(-0.5);
    assert_eq!(active(), Some(Mode::Balanced));
    let w = widget(offering(
        &[Mode::Balanced, Mode::Performance],
        Mode::Balanced,
    ));
    w.scroll(1.0);
    assert_eq!(active(), Some(Mode::Balanced), "no power saver offered");
}

/// As the panel's slider skips them: balanced refused since the panel
/// opened, and every mode but performance under the governor GameMode
/// sets, which the stand-in would take.
#[test]
fn the_wheel_skips_the_modes_that_can_t_be_set_now() {
    let w = widget(offering(&Mode::ALL, Mode::Performance));
    stand_in::refuse(Some((FAILED, "No")));
    ppd::set(&daemon(), Mode::Balanced, true);
    stand_in::refuse(None);
    w.scroll(1.0);
    assert_eq!(active(), Some(Mode::PowerSaver), "balanced skipped");
    w.scroll(-1.0);
    assert_eq!(active(), Some(Mode::Performance));
    governed("performance", Some(1));
    w.scroll(1.0);
    assert_eq!(active(), Some(Mode::Performance), "never asked");
}

// ── The slider ───────────────────────────────────────────────────────────────

#[test]
fn a_drag_released_near_a_stop_sets_its_mode_on_the_service() {
    let w = widget(ppd::sample());
    drag(&w, 1.0, 1.8);
    assert_eq!(active(), Some(Mode::Performance));
    drag(&w, 2.0, 0.4);
    assert_eq!(active(), Some(Mode::PowerSaver));
    // Nearer the mode it was on, which isn't asked for again.
    stand_in::refuse(Some((FAILED, "asked again")));
    drag(&w, 0.0, 0.45);
    assert_eq!(ppd::refused(), None);
    assert_eq!(active(), Some(Mode::PowerSaver));
}

/// Stiffly while the button is held, then softly and past it, a bounce.
#[test]
fn the_knob_follows_the_drag_then_snaps_to_the_nearest_stop() {
    let w = widget(ppd::sample());
    let start = Instant::now();
    frame(&w, None, start);
    assert_eq!(knob(&w), 1.0, "on the active mode as it opens");
    assert!(!w.panel_moving());
    press(&w, on_slider(0.2));
    let start = play(&w, Some(on_slider(0.2)), start, 0.3);
    assert!((knob(&w) - 0.2).abs() < 0.01, "{}", knob(&w));
    let start = play(&w, Some(on_slider(1.6)), start, 0.3);
    assert!((knob(&w) - 1.6).abs() < 0.01, "{}", knob(&w));
    w.release_panel();
    let mut furthest = knob(&w);
    let mut now = start.max(Instant::now());
    for _ in 0..60 {
        now = play(&w, None, now, 1.0 / 60.0);
        furthest = furthest.max(knob(&w));
    }
    assert!(furthest > 2.0, "past the stop: {furthest}");
    assert!((knob(&w) - 2.0).abs() < 0.01, "{}", knob(&w));
    play(&w, None, now, 1.0);
    assert!(!w.panel_moving(), "at rest, no more frames");
}

/// Lifted, grown and in its mode's colour, the theme's good, accent and
/// bad as the meters have them; the others faint, at their places.
#[test]
fn the_stop_nearest_the_knob_takes_its_mode_s_colour() {
    let t = Theme::builtin();
    let colours = [t.good, t.primary, t.bad];
    for mode in Mode::ALL {
        let w = widget(Service {
            active: Some(mode),
            ..ppd::sample()
        });
        let (_, icons) = frame(&w, None, Instant::now());
        let stops: Vec<&Drawn> = (icons.iter())
            .filter(|d| (d.center.y - (TOP + SYMBOLS_AT)).abs() < LIFT + 0.5)
            .collect();
        assert_eq!(stops.len(), 3, "{mode:?}");
        for (i, (stop, &colour)) in stops.iter().zip(&colours).enumerate() {
            let nearest = i == mode.stop();
            assert_eq!(stop.symbol, Mode::ALL[i].symbol());
            assert_eq!(stop.color == colour, nearest, "{mode:?}: {i}");
            let (lift, side) = if nearest {
                (LIFT, SYMBOL * (1.0 + GROW))
            } else {
                (0.0, SYMBOL)
            };
            assert_eq!(stop.center.y, TOP + SYMBOLS_AT - lift, "{mode:?}: {i}");
            assert!((stop.side - side).abs() < 1e-3, "{mode:?}: {i}");
        }
    }
}

/// A notch at a time, the knob leaning towards it while the daemon
/// answers; nowhere but over the slider.
#[test]
fn the_wheel_over_the_slider_steps_one_mode() {
    let w = widget(ppd::sample());
    frame(&w, None, Instant::now());
    let rect = rect(&w);
    assert!(w.scroll_panel(on_slider(1.0), rect, -1.0));
    assert_eq!(active(), Some(Mode::Performance));
    let asked = w.slide.borrow().as_ref().unwrap().asked;
    assert_eq!(
        asked.map(|(m, _, at)| (m, at)),
        Some((Mode::Performance, 1.3))
    );
    assert!(w.scroll_panel(on_slider(2.0), rect, 1.0));
    assert_eq!(active(), Some(Mode::Balanced));
    let above = Point::new(150.0, TOP - 10.0);
    assert!(!w.scroll_panel(above, rect, 1.0));
    assert_eq!(active(), Some(Mode::Balanced));
}

/// The knob swings back to the mode the daemon kept, and the slider shakes,
/// 3 pixels at first and away from the mode asked for; the header says why
/// until the panel closes.
#[test]
fn a_refused_switch_springs_back_shakes_and_says_why_until_the_panel_closes() {
    let w = widget(ppd::sample());
    stand_in::refuse(Some((FAILED, "No such profile")));
    let start = drag(&w, 1.0, 2.0);
    assert_eq!(active(), Some(Mode::Balanced));
    assert_eq!(
        ppd::refused(),
        Some(Refusal::Other("No such profile".into()))
    );
    let spacing = Layout::of(&daemon()).spacing();
    let (mut first, mut widest) = (None, 0.0f32);
    let mut now = start;
    for _ in 0..90 {
        now = play(&w, None, now, 1.0 / 60.0);
        let shake = w.slide.borrow().as_ref().unwrap().shake.value * spacing;
        if first.is_none() && shake.abs() > 0.1 {
            first = Some(shake);
        }
        widest = widest.max(shake.abs());
    }
    assert!(
        first.is_some_and(|f| f < 0.0),
        "away from performance: {first:?}"
    );
    assert!((2.0..4.0).contains(&widest), "{widest} px");
    play(&w, None, now, 1.5);
    assert!(
        (knob(&w) - 1.0).abs() < 0.01,
        "back on balanced: {}",
        knob(&w)
    );
    assert!(!w.panel_moving());
    assert!(header_says(&w, "Not switched: No such profile"));
    w.panel_closed();
    assert_eq!(ppd::refused(), None);
    assert!(header_says(&w, "Balanced"));
}

/// Whatever is the daemon's or the governor's, each line tonish writes
/// there fits whole on the one line, in the sans-serif fontconfig gives
/// the tests; the daemon's own words are cut short.
#[test]
fn the_header_s_line_fits_one_line() {
    let pinned = |games| {
        governed("performance", games);
        widget(offering(&Mode::ALL, Mode::Performance))
    };
    let refused = |name, text| {
        governed("powersave", None);
        let w = widget(ppd::sample());
        stand_in::refuse(Some((name, text)));
        ppd::set(&daemon(), Mode::Performance, true);
        w
    };
    let held = |degraded: &[&str], holds| {
        governed("powersave", None);
        widget(Service {
            active: Some(Mode::Performance),
            degraded: degraded.iter().map(|&r| r.into()).collect(),
            holds,
            ..ppd::sample()
        })
    };
    let steam = || Hold {
        profile: "performance".into(),
        app: "com.valvesoftware.Steam".into(),
        reason: "game running".into(),
    };
    // Each case's daemon, governor and refusals, and then none for the next.
    let says = |w: PowerMode, line: &str| {
        assert!(header_says(&w, line), "{line}");
        ppd::forget_refusals();
        stand_in::refuse(None);
    };
    says(pinned(Some(1)), "Locked: GameMode holds performance");
    says(pinned(Some(0)), "Locked: governor is performance");
    let alone = widget(offering(&[Mode::Balanced], Mode::Balanced));
    says(alone, "Locked: no other mode offered");
    says(
        refused(FAILED, BUSY),
        "Not switched: governor is performance",
    );
    let denied = "org.freedesktop.DBus.Error.AccessDenied";
    says(
        refused(denied, "Not authorized"),
        "Not switched: session not allowed",
    );
    let hot = ["lap-detected", "high-operating-temperature"];
    says(
        held(&hot, Vec::new()),
        "Held back: on your lap, running hot",
    );
    says(held(&[], vec![steam()]), "Steam holds Performance");
    let none = widget(offering(&[], Mode::Balanced));
    says(none, "power-profiles-daemon offers no mode");
    let long = "Failed to activate platform driver 'platform_profile': Error writing \
        '/sys/firmware/acpi/platform_profile': Operation not permitted";
    let w = refused(FAILED, long);
    let (scene, _) = frame(&w, None, Instant::now());
    let band = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .map(|s| s.bounds())
        .filter(|[a, _]| a.y > sheet::PAIR_SUBTITLE - 10.0 && a.y < TOP);
    let right = band.map(|[_, b]| b.x).fold(0.0, f32::max);
    // A glyph's coverage reaches past its advance by a pixel or two.
    assert!(right < WIDTH - sheet::INSET + 2.0, "{right}");
}

/// In this order: a refusal, then why performance is held back, then the
/// first program that holds a mode, then the mode, which alone isn't in the
/// alert's colour; a lock before them all.
#[test]
fn the_header_says_a_refusal_then_held_back_then_a_hold() {
    let steam = Hold {
        profile: "performance".into(),
        app: "com.valvesoftware.Steam".into(),
        reason: "game running".into(),
    };
    let mut s = Service {
        active: Some(Mode::Performance),
        degraded: vec!["lap-detected".into(), "a-later-reason".into()],
        holds: vec![steam],
        ..ppd::sample()
    };
    let busy = Refusal::Busy;
    let line = |s: &Service, refused| header_line(s, s.active, None, refused);
    let said = |text: &str| (text.to_owned(), true);
    assert_eq!(
        line(&s, Some(&busy)),
        said("Not switched: governor is performance")
    );
    assert_eq!(
        line(&s, None),
        said("Held back: on your lap, a-later-reason")
    );
    let locked = Barred::Pinned("GameMode holds performance");
    let first = header_line(&s, s.active, Some(&locked), Some(&busy));
    assert_eq!(first, said("Locked: GameMode holds performance"));
    s.active = Some(Mode::Balanced);
    assert_eq!(
        line(&s, None),
        said("Steam holds Performance"),
        "held back at performance alone"
    );
    s.holds.clear();
    assert_eq!(line(&s, None), ("Balanced".to_owned(), false));
    s.active = None;
    assert_eq!(
        line(&s, None),
        ("A mode tonish doesn't know".to_owned(), false)
    );
}

/// The band alone, with nothing under it.
#[test]
fn without_the_service_the_panel_says_so() {
    let config = Config::default();
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let w = PowerMode::new(&Symbols::from_config(&config), crate::fonts::SHIPPED, fit);
    sheet::assert_band_alone(&w, WIDTH, "Looking for power-profiles-daemon…");
    ppd::read_as(Err("org.freedesktop.DBus.Error.ServiceUnknown".into()));
    sheet::assert_band_alone(&w, WIDTH, "power-profiles-daemon isn't running");
    assert!(matches!(press(&w, on_slider(1.0)), Pressed::Nothing));
}

/// Its tile under the slider's, its title line pressable, only where the
/// machine runs on a battery and the daemon can follow it.
#[test]
fn the_battery_switch_shows_only_with_a_battery() {
    let laptop = Service {
        battery: true,
        ..ppd::sample()
    };
    let (_, bottom) = Layout::of(&laptop).tile.unwrap();
    let (top, _) = Layout::of(&laptop).battery.unwrap();
    assert_eq!(top, bottom + SPACE);
    let old = Service {
        battery_aware: None,
        ..laptop.clone()
    };
    for (s, shown) in [(laptop, true), (ppd::sample(), false), (old, false)] {
        let l = Layout::of(&s);
        assert_eq!(l.battery.is_some(), shown, "{s:?}");
        let w = widget(s);
        let (_, height) = w.panel_size();
        assert_eq!(height, l.bottom + FOOT);
        assert_eq!(writes_title(&w, "Follow the battery"), shown);
        let title = Point::new(WIDTH / 2.0, l.battery.map_or(0.0, |(top, _)| top) + 10.0);
        assert_eq!(w.pressable(title, rect(&w)), shown);
    }
}

/// Each press on its title line has the daemon follow the battery, or
/// stop.
#[test]
fn a_press_on_the_battery_switch_s_title_turns_it() {
    let laptop = Service {
        battery: true,
        ..ppd::sample()
    };
    let (top, _) = Layout::of(&laptop).battery.unwrap();
    let title = Point::new(WIDTH / 2.0, top + 10.0);
    let w = widget(laptop);
    assert!(matches!(press(&w, title), Pressed::Redraw));
    assert_eq!(daemon().battery_aware, Some(false));
    press(&w, title);
    assert_eq!(daemon().battery_aware, Some(true));
}

/// Why performance is held back, only while it is the mode, then a line
/// for each program that holds a mode, by the last part of its ID.
#[test]
fn the_hover_says_what_holds_performance_back_and_who_holds_a_mode() {
    let hold = |app: &str, profile: &str| Hold {
        profile: profile.into(),
        app: app.into(),
        reason: "game running".into(),
    };
    let s = Service {
        active: Some(Mode::Performance),
        degraded: vec!["lap-detected".into(), "high-operating-temperature".into()],
        holds: vec![
            hold("com.valvesoftware.Steam", "performance"),
            hold("org.example.Saver", "power-saver"),
        ],
        ..ppd::sample()
    };
    let figures = |w: &PowerMode| {
        let hover = w.facts(&Zoned::now()).unwrap();
        (hover.figures().into_iter())
            .map(|(l, v)| (l.to_owned(), v.to_owned()))
            .collect::<Vec<_>>()
    };
    let pair = |l: &str, v: &str| (l.to_owned(), v.to_owned());
    let held = [pair("Steam", "Performance"), pair("Saver", "Power saver")];
    let w = widget(s.clone());
    assert_eq!(
        figures(&w),
        [
            &[
                pair("Power mode", "Performance"),
                pair("Held back", "on your lap, running hot"),
            ][..],
            &held[..],
        ]
        .concat()
    );
    let w = widget(Service {
        active: Some(Mode::Balanced),
        ..s
    });
    assert_eq!(
        figures(&w),
        [&[pair("Power mode", "Balanced")][..], &held[..]].concat()
    );
}

/// Whether the panel writes `text` as a tile's title.
fn writes_title(w: &PowerMode, text: &str) -> bool {
    let (scene, _) = frame(w, None, Instant::now());
    written_in(&scene, Family::Sans, text, 10.0).is_some_and(|at| !at.is_empty())
}

/// A stop for each of the three, the one the daemon doesn't offer with its
/// symbol struck through and its name crossed out.
#[test]
fn every_mode_has_a_stop_and_one_not_offered_is_crossed_out() {
    let s = offering(&[Mode::Balanced, Mode::Performance], Mode::Balanced);
    let w = widget(s.clone());
    assert_eq!(crossed_out(&s), [Mode::PowerSaver]);
    let (_, icons) = frame(&w, None, Instant::now());
    let stops: Vec<Symbol> = (icons.iter())
        .filter(|d| (d.center.y - (TOP + SYMBOLS_AT)).abs() < LIFT + 0.5)
        .map(|d| d.symbol)
        .collect();
    assert_eq!(stops, [Symbol::LeafOff, Symbol::Gauge, Symbol::Bolt]);
    assert_eq!(w.slide.borrow().as_ref().unwrap().crossed[0].value, 1.0);
}

/// Where the governor at performance leaves the daemon's CPU driver no
/// other preference; not through intel_pstate's passive mode, nor for a
/// daemon that writes the CPU nothing.
#[test]
fn the_governor_at_performance_crosses_out_all_but_performance() {
    let s = ppd::sample();
    governed("performance", None);
    assert_eq!(crossed_out(&s), [Mode::PowerSaver, Mode::Balanced]);
    governor::read_as(Governor {
        driver: "intel_cpufreq".into(),
        ..governed("performance", None)
    });
    assert!(crossed_out(&s).is_empty(), "passive");
    governed("performance", None);
    let platform = Service {
        cpu_driver: None,
        ..s.clone()
    };
    assert!(crossed_out(&platform).is_empty(), "no CPU driver");
    governed("powersave", None);
    assert!(crossed_out(&s).is_empty());
}

/// As the game mode asks while a game runs: by the daemon's CPU driver as
/// last read, and by the governor's own before the daemon is read.
#[test]
fn whether_the_governor_pins_the_daemon_now() {
    governed("performance", Some(1));
    assert!(governor_pins(), "the daemon unread");
    ppd::read_as(Ok(ppd::sample()));
    assert!(governor_pins());
    ppd::read_as(Ok(Service {
        cpu_driver: None,
        ..ppd::sample()
    }));
    assert!(!governor_pins(), "a daemon that writes the CPU nothing");
    ppd::read_as(Ok(ppd::sample()));
    governor::read_as(Governor {
        driver: "acpi-cpufreq".into(),
        ..governed("performance", Some(1))
    });
    assert!(!governor_pins(), "a driver that takes any preference");
}

/// The knob stays, the pointer shows nothing to press, and the header says
/// who holds the governor at performance.
#[test]
fn a_locked_slider_takes_no_press_drag_or_wheel_and_says_why() {
    for (games, why) in [
        (Some(2), "Locked: GameMode holds performance"),
        (None, "Locked: governor is performance"),
    ] {
        governed("performance", games);
        let w = widget(offering(&Mode::ALL, Mode::Performance));
        let start = Instant::now();
        frame(&w, None, start);
        let rect = rect(&w);
        assert!(!w.pressable(on_slider(0.0), rect));
        assert!(matches!(press(&w, on_slider(0.0)), Pressed::Nothing));
        play(&w, Some(on_slider(0.0)), start, 0.5);
        w.release_panel();
        assert!(!w.scroll_panel(on_slider(2.0), rect, 1.0));
        assert_eq!(knob(&w), 2.0);
        assert_eq!(active(), Some(Mode::Performance));
        assert!(header_says(&w, why), "{why}");
    }
}

/// Until the panel closes, but not one the session was refused, which
/// another session might set, and one refused as busy only while the
/// governor is performance, which it is no longer once the game quits.
#[test]
fn a_refused_mode_stays_crossed_out_until_the_panel_closes() {
    governed("powersave", None);
    let w = widget(ppd::sample());
    let refuse = |name, text, mode| {
        stand_in::refuse(Some((name, text)));
        ppd::set(&daemon(), mode, true);
    };
    refuse(FAILED, "No such profile", Mode::Performance);
    assert_eq!(crossed_out(&daemon()), [Mode::Performance]);
    refuse(
        "org.freedesktop.DBus.Error.AccessDenied",
        "",
        Mode::PowerSaver,
    );
    assert_eq!(crossed_out(&daemon()), [Mode::Performance], "the session's");
    w.panel_closed();
    assert!(crossed_out(&daemon()).is_empty());
    refuse(FAILED, BUSY, Mode::PowerSaver);
    assert!(
        crossed_out(&daemon()).is_empty(),
        "the governor isn't performance"
    );
    // A driver the pin doesn't name, refused all the same.
    governor::read_as(Governor {
        driver: "a-later-driver".into(),
        ..governed("performance", None)
    });
    assert_eq!(crossed_out(&daemon()), [Mode::PowerSaver]);
    governed("powersave", None);
    assert!(crossed_out(&daemon()).is_empty(), "the game quit");
}

/// From the first stop that can be set to the last, and the wheel steps
/// over a stop that can't.
#[test]
fn the_drag_reaches_only_the_stops_that_can_be_set() {
    let s = offering(&[Mode::Balanced, Mode::Performance], Mode::Performance);
    let w = widget(s.clone());
    let start = Instant::now();
    frame(&w, None, start);
    press(&w, on_slider(0.0));
    play(&w, Some(on_slider(0.0)), start, 1.0);
    assert!((knob(&w) - 1.0).abs() < 0.01, "{}", knob(&w));
    w.release_panel();
    assert_eq!(active(), Some(Mode::Balanced));
    let stops = Stops::now(&daemon());
    assert_eq!(stops.within(0.2), 1.0);
    assert_eq!(stops.nearest(0.2), Some(Mode::Balanced));
    assert_eq!(stops.step(-1), None, "nothing below balanced");
    assert_eq!(stops.step(1), Some(Mode::Performance));
    // The power saver open and balanced refused: the wheel skips balanced.
    let s = offering(&Mode::ALL, Mode::Performance);
    let refusals = [(Mode::Balanced, Refusal::Other("No".into()))];
    let stops = Stops::of(&s, &Governor::default(), &refusals);
    assert_eq!(stops.step(-1), Some(Mode::PowerSaver));
    assert_eq!(stops.nearest(1.1), Some(Mode::Performance));
}

// ── Messages ─────────────────────────────────────────────────────────────────

/// Why, in the words the panel's header would use, and the daemon never
/// asked, which here would refuse.
#[test]
fn a_message_for_a_crossed_out_mode_says_why_without_the_daemon() {
    stand_in::refuse(Some((FAILED, "asked")));
    widget(offering(
        &[Mode::Balanced, Mode::Performance],
        Mode::Balanced,
    ));
    let answer = switch(Some(Mode::PowerSaver), Duration::from_secs(1));
    assert_eq!(answer, Err("this machine has no power-saver mode".into()));
    governed("performance", Some(1));
    widget(offering(&Mode::ALL, Mode::Performance));
    let answer = switch(Some(Mode::Balanced), Duration::from_secs(1));
    let why = "balanced can't be set: GameMode holds performance";
    assert_eq!(answer, Err(why.into()));
    // One that can be set is asked for, and the daemon's refusal answered.
    governed("powersave", None);
    let answer = switch(Some(Mode::Balanced), Duration::from_secs(1));
    assert_eq!(answer, Err("power-profiles-daemon refused: asked".into()));
    stand_in::refuse(None);
    let answer = switch(Some(Mode::Balanced), Duration::from_secs(1));
    assert_eq!(
        (answer, active()),
        (Ok(Mode::Balanced), Some(Mode::Balanced))
    );
}

/// Round from performance to the power saver; where none can be set, why
/// the first offered can't.
#[test]
fn next_skips_the_modes_that_can_t_be_set() {
    let open = Governor::default();
    let next = |s: &Service, g: &Governor| choose(s, None, &Stops::of(s, g, &[]));
    let s = offering(&Mode::ALL, Mode::Performance);
    assert_eq!(next(&s, &open), Ok(Mode::PowerSaver));
    let s = offering(&[Mode::PowerSaver, Mode::Balanced], Mode::Balanced);
    assert_eq!(
        next(&s, &open),
        Ok(Mode::PowerSaver),
        "performance not offered"
    );
    let pinned = Governor {
        name: "performance".into(),
        driver: "intel_pstate".into(),
        games: None,
    };
    let s = offering(&Mode::ALL, Mode::Performance);
    let why = "power-saver can't be set: governor is performance";
    assert_eq!(next(&s, &pinned), Err(why.into()));
    let alone = offering(&[Mode::Balanced], Mode::Balanced);
    let none = "power-profiles-daemon offers no other power mode";
    assert_eq!(next(&alone, &open), Err(none.into()));
    let empty = offering(&[], Mode::Balanced);
    let none = "power-profiles-daemon offers no power mode";
    assert_eq!(next(&empty, &open), Err(none.into()));
}

/// Which the command line crosses out: one the daemon doesn't offer as
/// missing, rather than as the slider's lock, which says nothing of it;
/// none where it can be set.
#[test]
fn a_mode_the_daemon_doesn_t_offer_is_crossed_as_missing() {
    widget(offering(
        &[Mode::Balanced, Mode::Performance],
        Mode::Balanced,
    ));
    assert_eq!(
        unswitched(Some(Mode::PowerSaver)).as_deref(),
        Some("This machine has no power-saver mode")
    );
    assert_eq!(unswitched(Some(Mode::Performance)), None);
    assert_eq!(unswitched(None), None);
    widget(offering(&[Mode::Balanced], Mode::Balanced));
    assert_eq!(
        unswitched(None).as_deref(),
        Some("Locked: no other mode offered")
    );
}

/// Every switch the daemon takes from tonish, from the panel's chips or a
/// message, to the mode it has too, but not one it refuses, which a preset
/// the NZXT devices run alone outlasts.
#[test]
fn every_switch_the_daemon_takes_counts_but_not_a_refusal() {
    widget(ppd::sample());
    let before = switches();
    assert!(ask(Mode::Performance));
    assert_eq!(switches(), before + 1, "the chips");
    let answer = switch(Some(Mode::Performance), Duration::from_secs(1));
    assert_eq!(answer, Ok(Mode::Performance));
    assert_eq!(switches(), before + 2, "a message to the mode it has");
    stand_in::refuse(Some((FAILED, "asked")));
    let answer = switch(Some(Mode::Balanced), Duration::from_secs(1));
    assert!(answer.is_err());
    assert!(ask(Mode::Balanced));
    assert_eq!(switches(), before + 2, "refused");
}

/// While the governor keeps the daemon from a mode, a message to the NZXT
/// devices runs that mode alone, and switches the power mode to the rest;
/// the next goes round from the mode they run, past one not offered.
#[test]
fn a_message_to_the_nzxt_runs_a_mode_the_governor_bars_alone() {
    widget(offering(
        &[Mode::Balanced, Mode::Performance],
        Mode::Performance,
    ));
    governed("powersave", None);
    assert_eq!(pinned(Some(Mode::Balanced), Mode::Performance), None);
    governed("performance", Some(1));
    assert_eq!(
        pinned(Some(Mode::Balanced), Mode::Performance),
        Some(Pinned::Alone(Mode::Balanced, "GameMode"))
    );
    assert_eq!(
        pinned(None, Mode::Performance),
        Some(Pinned::Alone(Mode::Balanced, "GameMode")),
        "past the power saver"
    );
    assert_eq!(
        pinned(None, Mode::Balanced),
        Some(Pinned::Switch(Mode::Performance))
    );
    assert_eq!(
        pinned(Some(Mode::Performance), Mode::Balanced),
        Some(Pinned::Switch(Mode::Performance))
    );
    governed("performance", Some(0));
    assert_eq!(
        pinned(Some(Mode::Balanced), Mode::Performance),
        Some(Pinned::Alone(Mode::Balanced, "its governor"))
    );
}

// ── The NZXT presets ─────────────────────────────────────────────────────────

/// The NZXT widget's state with a Kraken found, or with none.
fn kraken(found: bool) {
    let kraken = found.then_some(crate::widgets::nzxt::KrakenState {
        name: "Kraken 2023 Elite",
        side: 640,
        status: None,
    });
    crate::widgets::nzxt::stand_in(Some(crate::widgets::nzxt::State {
        looked: true,
        kraken,
        ..Default::default()
    }));
}

/// With a Kraken, a row under the slider, whose press opens the settings
/// at the NZXT part, where each mode's preset is set; without one, none,
/// and the panel ends under the slider.
#[test]
fn the_nzxt_presets_row_shows_with_a_kraken_and_opens_the_settings() {
    let w = widget(ppd::sample());
    kraken(false);
    let without = w.panel_size().1;
    assert!(Layout::of(&ppd::sample()).nzxt.is_none());
    kraken(true);
    let (top, bottom) = Layout::of(&ppd::sample()).nzxt.unwrap();
    assert_eq!(w.panel_size().1, without + w.g(SPACE + NZXT_ROW));
    let row = Point::new(WIDTH / 2.0, (top + bottom) / 2.0);
    let (scene, icons) = frame(&w, None, Instant::now());
    assert!(icons.iter().any(|d| d.symbol == Symbol::Droplet));
    let said = written_in(&scene, Family::Sans, "NZXT presets", 10.5);
    assert!(said.is_some_and(|at| !at.is_empty()));
    assert!(w.pressable(row, rect(&w)));
    assert_eq!(
        press(&w, row),
        Pressed::Settings(crate::widgets::nzxt::NAME)
    );
    kraken(false);
    assert_eq!(press(&w, row), Pressed::Nothing);
}
