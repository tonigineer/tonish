//! The droplet on the bar, its hover, and the small panel: its readings,
//! the power mode's chips and the running preset summed up. The devices
//! are what a test stands in for the thread, which never starts, and the
//! power mode is the tests' stand-in daemon.

use std::time::Duration;

use engine::Button;
use jiff::Zoned;
use renderer::{Point, Rgba, Scene};

use super::kraken::Status;
use super::made_up::status_at;
use super::*;
use crate::config::Config;
use crate::gamemode;
use crate::icons::symbols::{Drawn, drawn};
use crate::testing::{with_pen, written_in};
use crate::theme::Theme;

const KRAKEN: &str = "Kraken 2023 Elite";

/// The thread's state with a Kraken read as `status`, an RGB Controller
/// where `rgb`, and `running` the preset in force.
fn found(status: Option<Status>, rgb: bool, running: Option<Running>) -> State {
    State {
        looked: true,
        kraken: Some(KrakenState {
            name: KRAKEN,
            side: 640,
            status,
        }),
        rgb,
        running,
        ..State::default()
    }
}

fn by_mode(mode: Mode) -> Option<Running> {
    Some(Running {
        mode,
        by: By::PowerMode,
    })
}

/// On a bar along the top at the shipped size, with the shipped presets.
fn widget() -> Nzxt {
    widget_of(&Config::default())
}

/// As [`widget`], with `config`'s settings.
fn widget_of(config: &Config) -> Nzxt {
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let symbols = Symbols::from_config(config);
    with_pen(|pen| Nzxt::new(&config.nzxt, &symbols, config.font.size, fit, pen.fonts))
}

/// What it draws on the bar, and the icons among it.
fn on_bar(w: &Nzxt) -> (Scene, Vec<Drawn>) {
    let mut scene = Scene::new();
    let ((), icons) = drawn(|| {
        with_pen(|pen| w.draw(&mut scene, Point::new(200.0, 20.0), pen));
    });
    (scene, icons)
}

/// The colour `text` is written in at `size`, where it is written alone on
/// its line.
fn ink_of(scene: &Scene, text: &str, size: f32) -> Option<Rgba> {
    let mut want = Scene::new();
    with_pen(|pen| {
        let at = Point::new(0.0, 0.0);
        let ink = pen.theme.on_surface;
        pen.write(&mut want, text, at, Align::Start, size, ink);
    });
    let want = want.shapes.first()?.coverage()?;
    (scene.shapes.iter())
        .find(|s| (s.coverage()).is_some_and(|c| c.size == want.size && c.data == want.data))
        .map(|s| s.color())
}

fn theme() -> Theme {
    Theme::builtin()
}

// ── On the bar ───────────────────────────────────────────────────────────────

/// Rounded to a degree, in the text's colour; the alert's from 80 % of the
/// Kraken's critical 59 °C, and the bad one's from it on.
#[test]
fn the_bar_shows_the_liquid_temperature_tinted_by_its_heat() {
    let w = widget();
    let t = theme();
    for (liquid, text, ink) in [
        (31.5, "32°", t.on_surface),
        (47.0, "47°", t.on_surface),
        (47.5, "48°", t.alert),
        (59.0, "59°", t.bad),
    ] {
        stand_in(Some(found(Some(status_at(liquid)), false, None)));
        let (scene, icons) = on_bar(&w);
        assert_eq!(ink_of(&scene, text, w.size * w.k), Some(ink), "{liquid}");
        assert_eq!(icons.len(), 1);
        let rest = with_pen(|pen| pen.icons.rest(pen.theme));
        let droplet = if liquid < 47.2 { rest } else { ink };
        assert_eq!(
            (icons[0].symbol, icons[0].color),
            (Symbol::Droplet, droplet)
        );
    }
    assert_eq!(w.show(&Zoned::now()), "59.0 °C");
}

/// Before the thread first looks, and while a Kraken found isn't read yet.
#[test]
fn without_a_kraken_the_droplet_is_faded_with_a_dash() {
    let w = widget();
    let rest = with_pen(|pen| pen.icons.rest(pen.theme));
    for state in [None, Some(State::default()), Some(found(None, true, None))] {
        stand_in(state.clone());
        let (scene, icons) = on_bar(&w);
        assert_eq!(icons[0].color, rest.faded(0.5), "{state:?}");
        let dash = ink_of(&scene, "–", w.size * w.k);
        assert_eq!(dash, Some(theme().on_surface.faded(0.5)), "{state:?}");
        assert_eq!(w.show(&Zoned::now()), "none");
    }
}

/// As the power mode's slider has them; the bar's own, tinted by the heat,
/// where balanced's runs for want of the daemon.
#[test]
fn the_droplet_takes_the_running_mode_s_colour() {
    let t = theme();
    for (running, color) in [
        (by_mode(Mode::PowerSaver), t.good),
        (by_mode(Mode::Balanced), t.primary),
        (by_mode(Mode::Performance), t.bad),
        (
            Some(Running {
                mode: Mode::PowerSaver,
                by: By::GameMode,
            }),
            t.good,
        ),
    ] {
        let w = widget();
        stand_in(Some(found(Some(status_at(30.0)), false, running)));
        assert_eq!(on_bar(&w).1[0].color, color, "{running:?}");
        assert!(!w.moving(), "the first frame has the mode's at once");
    }
    let w = widget();
    let fallback = Some(Running {
        mode: Mode::Balanced,
        by: By::Fallback,
    });
    stand_in(Some(found(Some(status_at(50.0)), false, fallback)));
    assert_eq!(on_bar(&w).1[0].color, t.alert);
}

/// From the colour it shows to the new mode's, over the crossover's time,
/// after which it rests; the daemon found or lost changes it at once.
#[test]
fn a_new_mode_s_colour_glides_in() {
    let t = theme();
    let w = widget();
    stand_in(Some(found(
        Some(status_at(30.0)),
        false,
        by_mode(Mode::PowerSaver),
    )));
    on_bar(&w);
    stand_in(Some(found(
        Some(status_at(30.0)),
        false,
        by_mode(Mode::Performance),
    )));
    let between = on_bar(&w).1[0].color;
    assert!(w.moving());
    assert!(between != t.bad && between.g >= t.bad.g, "{between:?}");
    let glide = w.glide.get().unwrap();
    let since = glide.since.unwrap() - crate::theme::FADE - Duration::from_millis(1);
    w.glide.set(Some(Glide {
        since: Some(since),
        ..glide
    }));
    assert!(!w.moving());
    assert_eq!(on_bar(&w).1[0].color, t.bad);
    assert_eq!(w.glide.get().unwrap().since, None, "at rest");
    stand_in(Some(found(Some(status_at(30.0)), false, None)));
    let rest = with_pen(|pen| pen.icons.rest(pen.theme));
    assert_eq!(on_bar(&w).1[0].color, rest);
    assert!(!w.moving());
}

/// The readings, and the preset in force, named for the game mode where
/// it is what runs it.
#[test]
fn the_hover_names_the_preset_and_the_game_mode() {
    let w = widget();
    let figures = || {
        let hover = w.facts(&Zoned::now()).unwrap();
        (hover.figures().into_iter())
            .map(|(l, v)| (l.to_owned(), v.to_owned()))
            .collect::<Vec<_>>()
    };
    let pair = |l: &str, v: &str| (l.to_owned(), v.to_owned());
    stand_in(None);
    assert_eq!(figures(), [pair("Liquid", "none")]);
    stand_in(Some(found(
        Some(status_at(31.5)),
        false,
        by_mode(Mode::Balanced),
    )));
    let readings = [
        pair("Liquid", "31.5 °C"),
        pair("Pump", "2000 rpm · 60 %"),
        pair("Fan", "900 rpm · 40 %"),
    ];
    assert_eq!(
        figures(),
        [&readings[..], &[pair("Preset", "Balanced")]].concat()
    );
    let game = Some(Running {
        mode: Mode::Performance,
        by: By::GameMode,
    });
    stand_in(Some(found(Some(status_at(31.5)), false, game)));
    let preset = pair("Preset", "Performance · game mode");
    assert_eq!(figures(), [&readings[..], &[preset]].concat());
}

// ── On the panel ─────────────────────────────────────────────────────────────

const P0: Point = Point { x: 0.0, y: 0.0 };

fn rect(w: &Nzxt) -> [Point; 2] {
    let (width, height) = w.panel_size();
    [P0, Point::new(width, height)]
}

/// The panel drawn with the pointer at `pointer`.
fn panel(w: &Nzxt, pointer: Option<Point>) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| w.draw_card(&mut scene, P0, 1.0, pointer, pen));
    scene
}

/// The middle of `mode`'s chip.
fn chip(w: &Nzxt, mode: Mode) -> Point {
    let x0 = w.g(sheet::INSET);
    let each = (w.g(WIDTH - sheet::INSET) - x0) / Mode::ALL.len() as f32;
    let i = Mode::ALL.iter().position(|&m| m == mode).unwrap();
    Point::new(x0 + each * (i as f32 + 0.5), w.g(MODES))
}

fn button(w: &Nzxt) -> Point {
    w.settings_button(P0)
}

fn press(w: &Nzxt, at: Point) -> Pressed {
    w.press_panel(at, rect(w), Button::Left)
}

/// Whether the summary's line says `text`, as far as it fits beside the
/// button.
fn sums_up(scene: &Scene, w: &Nzxt, text: &str) -> bool {
    let size = w.g(10.0);
    let room = w.button_box(P0)[0].x - w.g(sheet::INSET + 2.0 * sheet::PAD);
    let text = with_pen(|pen| pen.fit_in(Family::Sans, text, room, size));
    written_in(scene, Family::Sans, &text, size).is_some_and(|at| !at.is_empty())
}

/// Whether the band's subtitle says `text`, on as many lines as it takes.
fn subtitled(scene: &Scene, w: &Nzxt, text: &str) -> bool {
    let size = w.g(sheet::PAIR_SUBTITLE_SIZE);
    let room = w.g(sheet::PAIR_TITLE_W - sheet::PAIR_TITLE_IN);
    let lines = with_pen(|pen| crate::fonts::wrap(text, room, |l| pen.width(l, size)));
    (lines.iter())
        .all(|l| written_in(scene, Family::Sans, l, size).is_some_and(|at| !at.is_empty()))
}

/// What the thread says before it looked and where it found nothing, in
/// the band alone, which a press does nothing on.
#[test]
fn with_no_device_the_panel_says_so_in_its_band_alone() {
    let w = widget();
    for (state, says) in [
        (None, "Looking for NZXT devices…"),
        (Some(State::default()), "Looking for NZXT devices…"),
        (
            Some(State {
                looked: true,
                ..State::default()
            }),
            "No NZXT cooler found",
        ),
    ] {
        stand_in(state);
        assert_eq!(w.panel_size().1, w.g(BAND_ALONE));
        assert!(subtitled(&panel(&w, None), &w, says), "{says}");
        assert_eq!(press(&w, button(&w)), Pressed::Nothing);
        assert!(!w.pressable(button(&w), rect(&w)));
    }
}

/// A press on a mode's chip switches the power mode, which the devices
/// follow; the active mode's chip does nothing, nor does a right click.
/// The game mode on changes none of it, and the summary says what runs.
#[test]
fn the_chips_switch_the_mode() {
    powermode::stand_in();
    let w = widget();
    stand_in(Some(found(
        Some(status_at(30.0)),
        true,
        by_mode(Mode::Balanced),
    )));
    assert!(!w.pressable(chip(&w, Mode::Balanced), rect(&w)));
    assert_eq!(press(&w, chip(&w, Mode::Balanced)), Pressed::Nothing);
    let right = w.press_panel(chip(&w, Mode::Performance), rect(&w), Button::Right);
    assert_eq!(right, Pressed::Nothing);
    assert_eq!(powermode::active(), Some(Mode::Balanced));
    assert!(w.pressable(chip(&w, Mode::Performance), rect(&w)));
    assert_eq!(press(&w, chip(&w, Mode::Performance)), Pressed::Redraw);
    assert_eq!(powermode::active(), Some(Mode::Performance));
    gamemode::configure(&Config::default().gamemode);
    gamemode::set(true, gamemode::By::User);
    let game = Some(Running {
        mode: Mode::Performance,
        by: By::GameMode,
    });
    stand_in(Some(found(Some(status_at(30.0)), true, game)));
    assert_eq!(press(&w, chip(&w, Mode::PowerSaver)), Pressed::Redraw);
    assert_eq!(powermode::active(), Some(Mode::PowerSaver));
    assert!(sums_up(&panel(&w, None), &w, "Performance for game mode"));
    gamemode::set(false, gamemode::By::User);
}

/// While GameMode holds the governor at performance, which the drivers
/// keep the other modes from, and without the daemon, where balanced's
/// preset runs; in the alert's colour in place of the subtitle.
#[test]
fn a_mode_that_can_t_be_set_is_crossed_out_and_the_header_says_why() {
    powermode::stand_in();
    let w = widget();
    stand_in(Some(found(
        Some(status_at(30.0)),
        true,
        by_mode(Mode::Performance),
    )));
    assert!(powermode::ask(Mode::Performance));
    powermode::stand_in_game();
    let offered = powermode::offered();
    let barred = Mode::ALL.map(|m| offered.barred(m));
    assert_eq!(barred, [true, true, false]);
    let alert = "Locked: GameMode holds performance";
    assert_eq!(offered.alert.as_deref(), Some(alert));
    for mode in [Mode::PowerSaver, Mode::Balanced] {
        assert!(!w.pressable(chip(&w, mode), rect(&w)));
        assert_eq!(press(&w, chip(&w, mode)), Pressed::Nothing);
    }
    assert_eq!(powermode::active(), Some(Mode::Performance));
    let in_alert = |scene: &Scene| {
        let alert = theme().alert;
        (scene.shapes.iter()).any(|s| s.coverage().is_some() && s.color() == alert)
    };
    assert!(in_alert(&panel(&w, None)));
    powermode::stand_in_missing();
    let offered = powermode::offered();
    assert_eq!(Mode::ALL.map(|m| offered.barred(m)), [true, false, true]);
    let alert = "Locked: power-profiles-daemon isn't running";
    assert_eq!(offered.alert.as_deref(), Some(alert));
    assert_eq!(press(&w, chip(&w, Mode::Performance)), Pressed::Nothing);
    assert!(in_alert(&panel(&w, None)));
}

/// What the preset in force does, in two lines, and the button to the
/// settings, where each preset is set.
#[test]
fn the_small_panel_sums_up_the_running_preset_and_opens_the_settings() {
    powermode::stand_in();
    let w = widget();
    stand_in(Some(found(
        Some(status_at(30.0)),
        true,
        by_mode(Mode::Balanced),
    )));
    let scene = panel(&w, None);
    assert!(sums_up(&scene, &w, "Pump and fan follow the liquid"));
    assert!(sums_up(
        &scene,
        &w,
        "Screen shows the liquid · Fixed lighting"
    ));
    stand_in(Some(found(
        Some(status_at(30.0)),
        false,
        by_mode(Mode::Performance),
    )));
    let scene = panel(&w, None);
    assert!(sums_up(&scene, &w, "Screen shows the liquid"));
    assert!(w.pressable(button(&w), rect(&w)));
    assert_eq!(press(&w, button(&w)), Pressed::Settings(NAME));
    let right = w.press_panel(button(&w), rect(&w), Button::Right);
    assert_eq!(right, Pressed::Nothing);
    let denied = State {
        denied: true,
        ..found(Some(status_at(30.0)), true, by_mode(Mode::Balanced))
    };
    stand_in(Some(denied));
    let scene = panel(&w, None);
    assert!(sums_up(
        &scene,
        &w,
        "Needs access to the devices: see the book"
    ));
    assert_eq!(w.panel_size().1, w.g(SUMMARY + TILE + FOOT));
}

/// Each source, a picture by its file's name, a black screen, the lighting
/// off, and the controller alone.
#[test]
fn the_summary_says_what_each_device_follows() {
    let mut preset = Config::default().nzxt.balanced;
    let kraken = found(None, false, None);
    let both = found(None, true, None);
    let rgb = State {
        kraken: None,
        rgb: true,
        ..State::default()
    };
    preset.fan.source = NzxtSource::Cpu;
    preset.screen.show = NzxtShows::Picture;
    preset.screen.picture = "~/Pictures/cat.gif".into();
    let lines = summary(&preset, Mode::Balanced, &both, None);
    let want = [
        "Pump follows the liquid, fan the CPU",
        "Screen shows cat.gif · Fixed lighting",
    ];
    assert_eq!(lines, want);
    assert_eq!(
        summary(&preset, Mode::Balanced, &kraken, None)[1],
        "Screen shows cat.gif"
    );
    preset.screen.show = NzxtShows::Black;
    assert_eq!(
        summary(&preset, Mode::Balanced, &kraken, None)[1],
        "Screen black"
    );
    preset.lighting.effect = NzxtEffect::Off;
    assert_eq!(
        summary(&preset, Mode::Balanced, &rgb, None),
        ["Lighting off", ""]
    );
}

/// Which the power mode's chips don't show. The two don't fit one line
/// beside the Settings… button at the shipped size, so the mode takes the
/// first, and the screen and the lighting give way to the cooling.
#[test]
fn while_the_game_mode_runs_a_preset_the_panel_names_its_mode_over_the_cooling() {
    let mut preset = Config::default().nzxt.power_saver;
    preset.pump.source = NzxtSource::Cpu;
    preset.fan.source = NzxtSource::Cpu;
    assert_eq!(
        summary(
            &preset,
            Mode::PowerSaver,
            &found(None, true, None),
            Some(By::GameMode)
        ),
        ["Power saver for game mode", "Pump and fan follow the CPU"]
    );
    powermode::stand_in();
    let w = widget();
    let game = Some(Running {
        mode: Mode::Performance,
        by: By::GameMode,
    });
    stand_in(Some(found(Some(status_at(30.0)), true, game)));
    let scene = panel(&w, None);
    assert!(sums_up(&scene, &w, "Performance for game mode"));
    assert!(sums_up(&scene, &w, "Pump and fan follow the liquid"));
}

/// As it names the game mode's: a message chose it while GameMode held
/// the power mode at performance, which the chips go on showing.
#[test]
fn the_summary_names_a_preset_run_alone() {
    let preset = Config::default().nzxt.power_saver;
    assert_eq!(
        summary(
            &preset,
            Mode::PowerSaver,
            &found(None, true, None),
            Some(By::User)
        ),
        [
            "Power saver for the cooler alone",
            "Pump and fan follow the liquid"
        ]
    );
    powermode::stand_in();
    let w = widget();
    let alone = Some(Running {
        mode: Mode::PowerSaver,
        by: By::User,
    });
    stand_in(Some(found(Some(status_at(30.0)), true, alone)));
    let scene = panel(&w, None);
    assert!(sums_up(&scene, &w, "Power saver for the cooler alone"));
}

/// With `nzxt.control` off, as for another program, in place of the
/// preset, which nothing applies: and no alert for access, which reading
/// alone doesn't need.
#[test]
fn with_the_presets_off_the_panel_and_the_hover_say_so() {
    powermode::stand_in();
    let mut config = Config::default();
    config.nzxt.control = false;
    let w = widget_of(&config);
    stand_in(Some(State {
        denied: true,
        ..found(Some(status_at(30.0)), true, None)
    }));
    let scene = panel(&w, None);
    assert!(sums_up(&scene, &w, "Presets off"));
    assert!(sums_up(
        &scene,
        &w,
        "The devices keep what they were last set"
    ));
    let hover = w.facts(&Zoned::now()).unwrap();
    assert_eq!(hover.figures().last(), Some(&("Preset", "Off")));
}

// ── On the command line ──────────────────────────────────────────────────────

/// What the command line's rows of the modes say with `config`'s presets,
/// for the devices `state`, by their lines.
fn abouts(config: &Config, state: Option<State>) -> Vec<(String, String)> {
    stand_in(state);
    command_abouts(&config.nzxt)
}

/// Read off each shipped curve at 43 °C, the degree nearest the liquid's,
/// as the Kraken's table has it.
#[test]
fn the_command_line_says_what_each_preset_runs_at_the_liquid_now() {
    let found = found(Some(status_at(42.8)), true, by_mode(Mode::Balanced));
    let rows = abouts(&Config::default(), Some(found));
    let line = |line: &str, about: &str| (line.to_owned(), about.to_owned());
    assert_eq!(
        rows,
        [
            line(
                "nzxt power-saver",
                "Power saver's preset: pump 52% · fan 39% at 43 °C"
            ),
            line(
                "nzxt balanced",
                "Balanced's preset: pump 76% · fan 64% at 43 °C"
            ),
            line(
                "nzxt performance",
                "Performance's preset: pump 93% · fan 86% at 43 °C"
            ),
        ]
    );
}

/// Whose flat duty is its CPU curve's at the CPU's temperature, as the
/// devices are written it; the liquid's curve where the CPU's can't be
/// read.
#[test]
fn a_channel_on_the_cpu_says_the_cpu_s_temperature_too() {
    let mut config = Config::default();
    config.nzxt.balanced.fan.source = NzxtSource::Cpu;
    let read = |cpu| State {
        cpu,
        ..found(Some(status_at(42.8)), true, by_mode(Mode::Balanced))
    };
    let balanced = |rows: Vec<(String, String)>| rows[1].1.clone();
    assert_eq!(
        balanced(abouts(&config, Some(read(Some(55.0))))),
        "Balanced's preset: pump 76% · fan 42% at 43 °C, CPU 55 °C"
    );
    let rows = abouts(&config, Some(read(Some(55.0))));
    assert!(rows[0].1.ends_with("at 43 °C"), "{}", rows[0].1);
    assert_eq!(
        balanced(abouts(&config, Some(read(None)))),
        "Balanced's preset: pump 76% · fan 64% at 43 °C"
    );
}

/// Where there is nothing a preset would run at, or nothing runs one.
#[test]
fn without_a_reading_or_with_control_off_the_rows_keep_their_help() {
    let config = Config::default();
    assert!(abouts(&config, None).is_empty());
    let unread = found(None, true, by_mode(Mode::Balanced));
    assert!(abouts(&config, Some(unread)).is_empty());
    let rgb = State {
        kraken: None,
        rgb: true,
        ..State::default()
    };
    assert!(abouts(&config, Some(rgb)).is_empty());
    let read = found(Some(status_at(42.8)), true, by_mode(Mode::Balanced));
    assert_eq!(abouts(&config, Some(read.clone())).len(), 3);
    let mut off = config.clone();
    off.nzxt.control = false;
    assert!(abouts(&off, Some(read)).is_empty());
}
