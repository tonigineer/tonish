//! The NZXT part's presets: the switch of the modes and the preset it
//! shows, the curves dragged, added to and taken from, the pictures'
//! cells, and the lighting's effects and colours. The power mode is the
//! tests' stand-in daemon's, and the window is the monitor's size, its
//! corner the surface's.

use std::time::Instant;

use renderer::Scene;

use super::*;
use crate::changes::Changes;
use crate::config::Config;
use crate::gamemode;
use crate::settings::tests::show_on;
use crate::testing::{Folder, with_pen, written_in};
use crate::widgets::powermode;

const SIZE: (f32, f32) = (1920.0, 1080.0);

fn card() -> [Point; 2] {
    [Point::new(0.0, 0.0), Point::new(SIZE.0, SIZE.1)]
}

fn press(s: &mut Settings, at: Point, config: &Config) -> Response {
    s.press((at.x, at.y), card(), config, SIZE, &Changes::default())
}

fn middle([a, b]: [Point; 2]) -> Point {
    Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// The window drawn with `config`, which also takes what it shows.
fn drawn(s: &mut Settings, config: &Config) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| {
        let changes = Changes::default();
        s.draw(
            &mut scene,
            card(),
            1.0,
            config,
            SIZE,
            &changes,
            pen,
            Instant::now(),
        );
    });
    scene
}

/// The settings on the NZXT part's switch, with what runs as the stand-in
/// daemon has it.
fn on_the_switch(config: &Config) -> (Settings, Placed) {
    powermode::stand_in();
    let mut s = Settings::default();
    show_on(&mut s, SIZE, "nzxt.~preset");
    s.take(config);
    let p = s.placed(SIZE, "nzxt.~preset").unwrap();
    (s, p)
}

/// The middle of `mode`'s segment of the switch.
fn segment(p: &Placed, mode: Mode) -> Point {
    let ([a, b], _) = switch_rect(p);
    let i = Mode::ALL.iter().position(|&m| m == mode).unwrap();
    Point::new(a.x + (i as f32 + 0.5) * MODE_W, (a.y + b.y) / 2.0)
}

/// Whether row `path` is laid out.
fn shows(s: &Settings, path: &str) -> bool {
    s.placed(SIZE, path).is_some()
}

// ── The switch ───────────────────────────────────────────────────────────────

/// The window opens on the preset that runs; a press on another mode's
/// segment shows that one's rows instead, and a press on the one shown
/// does nothing. A curve on the source its channel doesn't follow stays
/// out too.
#[test]
fn the_switch_shows_the_rows_of_the_picked_mode_alone() {
    let config = Config::default();
    let (mut s, p) = on_the_switch(&config);
    assert_eq!(s.preset_mode(), Mode::Balanced);
    assert!(shows(&s, "nzxt.balanced.pump.liquid"));
    for path in [
        "nzxt.balanced.pump.cpu",
        "nzxt.performance.pump.liquid",
        "nzxt.power_saver.screen.show",
        "nzxt.performance.lighting.effect",
    ] {
        assert!(!shows(&s, path), "{path}");
    }
    assert_eq!(
        press(&mut s, segment(&p, Mode::Balanced), &config),
        Response::Nothing
    );
    let pressed = press(&mut s, segment(&p, Mode::Performance), &config);
    assert_eq!(pressed, Response::Redraw);
    s.take(&config);
    assert!(shows(&s, "nzxt.performance.pump.liquid"));
    assert!(shows(&s, "nzxt.performance.lighting.colors"));
    assert!(!shows(&s, "nzxt.balanced.pump.liquid"));
    let mut cpu = config.clone();
    cpu.nzxt.performance.fan.source = NzxtSource::Cpu;
    s.take(&cpu);
    assert!(shows(&s, "nzxt.performance.fan.cpu"));
    assert!(!shows(&s, "nzxt.performance.fan.liquid"));
}

/// Whether the switch's mark under the preset that runs says `text`, with
/// the window drawn with `config`.
fn marked(s: &mut Settings, config: &Config, text: &str) -> bool {
    let scene = drawn(s, config);
    let size = s.m.small() - 0.5;
    written_in(&scene, Family::Sans, text, size).is_some_and(|at| !at.is_empty())
}

/// A change of what runs moves the switch to it, the power mode's or the
/// game mode's, and a pick stays until the next change.
#[test]
fn the_switch_follows_what_runs_and_keeps_a_pick_until_it_changes() {
    let config = Config::default();
    let (mut s, p) = on_the_switch(&config);
    press(&mut s, segment(&p, Mode::PowerSaver), &config);
    s.take(&config);
    s.take(&config);
    assert_eq!(s.preset_mode(), Mode::PowerSaver, "kept");
    assert!(powermode::ask(Mode::Performance));
    s.take(&config);
    assert_eq!(s.preset_mode(), Mode::Performance, "moved");
    assert!(marked(&mut s, &config, "Running now"));
    let mut game = config.gamemode.clone();
    game.nzxt = Mode::PowerSaver;
    gamemode::configure(&game);
    gamemode::set(true, gamemode::By::User);
    s.take(&config);
    assert_eq!(s.preset_mode(), Mode::PowerSaver);
    assert!(marked(&mut s, &config, "Running now: game mode"));
    gamemode::set(false, gamemode::By::User);
    s.take(&config);
    assert_eq!(s.preset_mode(), Mode::Performance);
}

/// With `nzxt.control` off nothing runs the presets, though the switch
/// still picks the one to edit.
#[test]
fn with_the_presets_off_no_preset_is_marked_running() {
    let mut config = Config::default();
    let (mut s, _) = on_the_switch(&config);
    assert!(marked(&mut s, &config, "Running now"));
    config.nzxt.control = false;
    s.take(&config);
    assert!(!marked(&mut s, &config, "Running now"));
    assert!(shows(&s, "nzxt.balanced.pump.liquid"));
}

// ── Curves ───────────────────────────────────────────────────────────────────

/// The balanced pump's liquid curve, laid out, and its editor.
fn pump_curve(s: &mut Settings) -> (Placed, Editor) {
    let p = show_on(s, SIZE, "nzxt.balanced.pump.liquid");
    let e = editor(&p, NzxtSource::Liquid, Channel::Pump);
    (p, e)
}

/// Held, it follows the pointer, kept a degree from its neighbours, and
/// the curve is written once, at the release.
#[test]
fn a_dragged_point_is_written_at_the_release() {
    powermode::stand_in();
    let config = Config::default();
    let mut s = Settings::default();
    let (_, e) = pump_curve(&mut s);
    let curve = &config.nzxt.balanced.pump.liquid;
    assert_eq!(press(&mut s, e.point(curve[1]), &config), Response::Redraw);
    assert!(s.holding_block());
    let to = e.point((50.0, 70.0));
    assert!(s.drag((to.x, to.y), card()));
    assert!(!s.drag((to.x, to.y), card()), "nothing moved");
    let mut want = curve.clone();
    want[1] = (44.0, 70.0);
    let path = "nzxt.balanced.pump.liquid";
    assert_eq!(
        s.release(&config),
        Response::Change(vec![(path, Value::Points(want))])
    );
    assert!(!s.holding_block());
}

/// A press on the line holds a new point where it was pressed, which the
/// release writes; a right click on a point takes it away, down to two.
#[test]
fn a_point_is_added_on_the_line_and_taken_away_with_a_right_click() {
    powermode::stand_in();
    let config = Config::default();
    let mut s = Settings::default();
    let (_, e) = pump_curve(&mut s);
    let curve = config.nzxt.balanced.pump.liquid.clone();
    let on = e.point((40.0, 70.0));
    assert_eq!(press(&mut s, on, &config), Response::Redraw);
    let mut more = curve.clone();
    more.insert(2, (40.0, 70.0));
    let path = "nzxt.balanced.pump.liquid";
    assert_eq!(
        s.release(&config),
        Response::Change(vec![(path, Value::Points(more))])
    );
    let right =
        |s: &mut Settings, at: Point| s.press_right((at.x, at.y), card(), &Changes::default());
    let mut fewer = curve.clone();
    fewer.remove(1);
    assert_eq!(
        right(&mut s, e.point(curve[1])),
        Response::Change(vec![(path, Value::Points(fewer))])
    );
    let mut two = config.clone();
    two.nzxt.balanced.pump.liquid = vec![(20.0, 40.0), (55.0, 100.0)];
    s.take(&two);
    assert_eq!(right(&mut s, e.point((20.0, 40.0))), Response::Nothing);
    assert_eq!(
        right(&mut s, e.point((40.0, 20.0))),
        Response::Nothing,
        "off the line"
    );
}

// ── Pictures ─────────────────────────────────────────────────────────────────

/// A folder with two pictures, and the settings that take their pictures
/// from it.
fn with_pictures(folder: &Folder) -> Config {
    for name in ["a.png", "b.gif"] {
        std::fs::write(folder.path().join(name), b"").unwrap();
    }
    let mut config = Config::default();
    config.nzxt.pictures = folder.path().display().to_string();
    config
}

/// The liquid's cell first, then the folder's pictures in order, each of
/// which a press sets the preset's screen to.
#[test]
fn a_picture_s_cell_writes_the_preset() {
    powermode::stand_in();
    let folder = Folder::new("settings-nzxt-cells");
    let config = with_pictures(&folder);
    let mut s = Settings::default();
    show_on(&mut s, SIZE, "nzxt.balanced.screen.show");
    s.take(&config);
    let p = s.placed(SIZE, "nzxt.balanced.screen.show").unwrap();
    let picture = press(&mut s, middle(cell_rect(&p, 2)), &config);
    let want = vec![
        ("nzxt.balanced.screen.show", Value::Text("picture".into())),
        ("nzxt.balanced.screen.picture", Value::Text("b.gif".into())),
    ];
    assert_eq!(picture, Response::Change(want));
    let liquid = press(&mut s, middle(cell_rect(&p, 0)), &config);
    let want = vec![("nzxt.balanced.screen.show", Value::Text("liquid".into()))];
    assert_eq!(liquid, Response::Change(want));
    assert_eq!(
        press(&mut s, middle(cell_rect(&p, 3)), &config),
        Response::Nothing,
        "no third"
    );
}

/// How a send goes before all else, then why the last failed; a picture
/// the folder doesn't hold; and how many of the folder's show.
#[test]
fn the_line_under_the_pictures_says_what_matters_most() {
    let settings = Config::default().nzxt;
    let folder = &settings.pictures;
    let mut screen = settings.balanced.screen.clone();
    let listed = |names: &[&str]| -> Vec<Thumbnail> {
        (names.iter())
            .map(|&name| Thumbnail {
                name: name.into(),
                gif: false,
                pixmap: None,
                broken: false,
            })
            .collect()
    };
    let two = listed(&["a.png", "b.png"]);
    let state = |sending, unsent: Option<&str>| devices::State {
        sending,
        unsent: unsent.map(str::to_owned),
        ..devices::State::default()
    };
    let sending = state(Some((1_500_000, 3_000_000)), Some("busy"));
    let said = says(&settings, &screen, Some(&sending), &two, 2);
    assert_eq!(said, ("Sending 1.5 of 3.0 MB to the screen".into(), false));
    let failed = state(None, Some("the Kraken didn't answer"));
    let said = says(&settings, &screen, Some(&failed), &two, 2);
    assert_eq!(said, ("Not sent: the Kraken didn't answer".into(), true));
    screen.show = NzxtShows::Picture;
    screen.picture = "c.png".into();
    let said = says(&settings, &screen, None, &two, 2);
    assert_eq!(said, (format!("c.png isn't in {folder}"), true));
    screen.picture = "a.png".into();
    assert_eq!(
        says(&settings, &screen, None, &two, 2),
        (String::new(), false)
    );
    assert_eq!(
        says(&settings, &screen, None, &two, 1).0,
        format!("1 of the 2 pictures in {folder}")
    );
    screen.show = NzxtShows::Liquid;
    assert_eq!(
        says(&settings, &screen, None, &[], 0).0,
        format!("No pictures in {folder} yet")
    );
}

// ── Lighting ─────────────────────────────────────────────────────────────────

/// Its colours' row only where it takes colours, and its speed's only
/// where it isn't off; an effect that takes fewer colours than it has cuts
/// them to as many, and one that takes none keeps them for the next.
#[test]
fn an_effect_that_takes_no_colours_shows_no_colour_rows() {
    powermode::stand_in();
    let mut config = Config::default();
    let mut s = Settings::default();
    show_on(&mut s, SIZE, "nzxt.balanced.lighting.effect");
    assert!(shows(&s, "nzxt.balanced.lighting.colors"));
    for (effect, colours, speed) in [
        (NzxtEffect::Rainbow, false, true),
        (NzxtEffect::Off, false, false),
        (NzxtEffect::Wave, true, true),
    ] {
        config.nzxt.balanced.lighting.effect = effect;
        s.take(&config);
        let shown = (
            shows(&s, "nzxt.balanced.lighting.colors"),
            shows(&s, "nzxt.balanced.lighting.speed"),
        );
        assert_eq!(shown, (colours, speed), "{effect:?}");
    }
    let p = s.placed(SIZE, "nzxt.balanced.lighting.effect").unwrap();
    let chip = |effect| {
        middle(
            effect_rects(&p)
                .into_iter()
                .find(|&(e, _)| e == effect)
                .unwrap()
                .1,
        )
    };
    let two = [Rgba::from_hex(0xe0362c, 1.0), Rgba::from_hex(0xff9f1c, 1.0)];
    config.nzxt.balanced.lighting.colors = two.to_vec();
    let fixed = press(&mut s, chip(NzxtEffect::Fixed), &config);
    let want = vec![
        ("nzxt.balanced.lighting.effect", Value::Text("fixed".into())),
        (
            "nzxt.balanced.lighting.colors",
            Value::List(vec!["#e0362c".into()]),
        ),
    ];
    assert_eq!(fixed, Response::Change(want));
    let rainbow = press(&mut s, chip(NzxtEffect::Rainbow), &config);
    let want = vec![(
        "nzxt.balanced.lighting.effect",
        Value::Text("rainbow".into()),
    )];
    assert_eq!(rainbow, Response::Change(want));
}

/// A Kraken alone has nothing to light: the group goes once the thread
/// has looked, but not before, while nothing is known of the devices.
#[test]
fn the_lighting_is_left_out_without_an_rgb_controller() {
    let config = Config::default();
    let (mut s, _) = on_the_switch(&config);
    let effect = "nzxt.balanced.lighting.effect";
    assert!(shows(&s, effect), "before the thread looked");
    let kraken = devices::State {
        looked: true,
        kraken: Some(devices::KrakenState {
            name: "Kraken 2023 Elite",
            side: 640,
            status: None,
        }),
        ..devices::State::default()
    };
    devices::stand_in(Some(kraken.clone()));
    s.take(&config);
    assert!(!shows(&s, effect));
    assert!(shows(&s, "nzxt.balanced.screen.show"));
    devices::stand_in(Some(devices::State {
        rgb: true,
        ..kraken
    }));
    s.take(&config);
    assert!(shows(&s, effect));
}

/// A swatch, and a place on the hue strip, set the colour picked, the
/// first until another is; the round after the colours adds one.
#[test]
fn a_swatch_sets_the_colour_picked() {
    powermode::stand_in();
    let mut config = Config::default();
    config.nzxt.balanced.lighting.effect = NzxtEffect::Wave;
    config.nzxt.balanced.lighting.colors = vec![Rgba::from_hex(0xe0362c, 1.0); 2];
    let mut s = Settings::default();
    show_on(&mut s, SIZE, "nzxt.balanced.lighting.colors");
    s.take(&config);
    drawn(&mut s, &config);
    let p = s.placed(SIZE, "nzxt.balanced.lighting.colors").unwrap();
    let accent = crate::config::color_text(s.swatches()[0]);
    let path = "nzxt.balanced.lighting.colors";
    let list = |c: &[&str]| Value::List(c.iter().map(|&c| c.to_owned()).collect());
    let first = press(&mut s, swatch_at(&p, 0), &config);
    assert_eq!(
        first,
        Response::Change(vec![(path, list(&[&accent, "#e0362c"]))])
    );
    assert_eq!(press(&mut s, round_at(&p, 1), &config), Response::Redraw);
    let [a, b] = strip_rect(&p);
    let red = press(&mut s, Point::new(a.x, (a.y + b.y) / 2.0), &config);
    assert_eq!(
        red,
        Response::Change(vec![(path, list(&["#e0362c", "#ff0000"]))])
    );
    let more = press(&mut s, round_at(&p, 2), &config);
    assert_eq!(
        more,
        Response::Change(vec![(path, list(&["#e0362c", "#e0362c", "#e0362c"]))])
    );
}
