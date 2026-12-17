//! The NZXT part's Kraken and presets: how the screen is turned, the
//! switch of the modes and the preset it shows, the curves dragged, added
//! to and taken from, the screen's cells with the pictures added and taken
//! off and a GIF's preview, and the lighting's effects and colours. The
//! power mode is the tests' stand-in daemon's, and the window is the
//! monitor's size, its corner the surface's.

use renderer::Scene;

use super::*;
use crate::changes::Changes;
use crate::config::{Config, NzxtTurn};
use crate::gamemode;
use crate::icons::sets::IconSet;
use crate::settings::areas::row_of;
use crate::settings::layout::targets;
use crate::settings::tests::{amid, drawn_in, show_on, window};
use crate::testing::{with_pen, written_in};
use crate::widgets::powermode;

const SIZE: (f32, f32) = (1920.0, 1080.0);

fn card() -> [Point; 2] {
    window(SIZE)
}

/// A press at `at`, which the other settings' tests make on a window a way
/// in from the surface's corner, and these on one at the corner.
fn press(s: &mut Settings, at: Point, config: &Config) -> Response {
    s.press((at.x, at.y), card(), config, SIZE, &Changes::default())
}

/// [`amid`] as a point, as this file's presses and pointers take it.
fn middle(r: [Point; 2]) -> Point {
    let (x, y) = amid(r);
    Point::new(x, y)
}

/// The window drawn with `config`, which also takes what it shows.
fn drawn(s: &mut Settings, config: &Config) -> Scene {
    drawn_in(s, SIZE, config, &Changes::default(), IconSet::Tonish).0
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
fn segment(p: &Placed, mode: NzxtMode) -> Point {
    let ([a, b], _) = switch_rect(p);
    let i = NzxtMode::ALL.iter().position(|&m| m == mode).unwrap();
    Point::new(a.x + (i as f32 + 0.5) * MODE_W, (a.y + b.y) / 2.0)
}

/// Whether row `path` is laid out.
fn shows(s: &Settings, path: &str) -> bool {
    s.placed(SIZE, path).is_some()
}

// ── The Kraken ───────────────────────────────────────────────────────────────

/// Each turn's chip sets it, which the row then reads back from the
/// settings, so that the chip chosen shows lit: the shipped turn's last,
/// which a press on changes nothing while it is the turn. The chips' values
/// are written apart from [`NzxtTurn::value`], in the order of
/// [`NzxtTurn::ALL`].
#[test]
fn the_screen_turned_row_sets_each_turn() {
    let mut config = Config::default();
    let mut s = Settings::default();
    let chips = targets(&show_on(&mut s, SIZE, "nzxt.orientation"));
    let n = NzxtTurn::ALL.len();
    assert_eq!(chips.len(), n);
    let r = row_of("nzxt.orientation").unwrap();
    let shipped = (NzxtTurn::ALL.iter())
        .position(|&t| t == config.nzxt.orientation)
        .unwrap();
    for i in (1..=n).map(|k| (shipped + k) % n) {
        let turn = NzxtTurn::ALL[i];
        let value = Value::Text(turn.value().into());
        let set = Response::Change(vec![("nzxt.orientation", value.clone())]);
        assert_eq!(press(&mut s, middle(chips[i].1), &config), set, "{turn:?}");
        (r.set)(&mut config, &value);
        assert_eq!(config.nzxt.orientation, turn);
        assert_eq!((r.get)(&config), value);
    }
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
    assert_eq!(s.preset_mode(), NzxtMode::Normal);
    assert!(shows(&s, "nzxt.normal.pump.liquid"));
    for path in [
        "nzxt.normal.pump.cpu",
        "nzxt.full.pump.liquid",
        "nzxt.quiet.screen.show",
        "nzxt.full.lighting.effect",
    ] {
        assert!(!shows(&s, path), "{path}");
    }
    assert_eq!(
        press(&mut s, segment(&p, NzxtMode::Normal), &config),
        Response::Nothing
    );
    let pressed = press(&mut s, segment(&p, NzxtMode::Full), &config);
    assert_eq!(pressed, Response::Redraw);
    s.take(&config);
    assert!(shows(&s, "nzxt.full.pump.liquid"));
    assert!(shows(&s, "nzxt.full.lighting.colors"));
    assert!(!shows(&s, "nzxt.normal.pump.liquid"));
    let mut cpu = config.clone();
    cpu.nzxt.full.fan.source = NzxtSource::Cpu;
    s.take(&cpu);
    assert!(shows(&s, "nzxt.full.fan.cpu"));
    assert!(!shows(&s, "nzxt.full.fan.liquid"));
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
    press(&mut s, segment(&p, NzxtMode::Quiet), &config);
    s.take(&config);
    s.take(&config);
    assert_eq!(s.preset_mode(), NzxtMode::Quiet, "kept");
    assert!(powermode::ask(powermode::Mode::Performance));
    s.take(&config);
    assert_eq!(s.preset_mode(), NzxtMode::Full, "moved");
    assert!(marked(&mut s, &config, "Running now"));
    let mut game = config.gamemode.clone();
    game.nzxt = NzxtMode::Quiet;
    gamemode::configure(&game);
    gamemode::set(true, gamemode::By::User);
    s.take(&config);
    assert_eq!(s.preset_mode(), NzxtMode::Quiet);
    assert!(marked(&mut s, &config, "Running now: game mode"));
    gamemode::set(false, gamemode::By::User);
    s.take(&config);
    assert_eq!(s.preset_mode(), NzxtMode::Full);
}

/// Where `powermode.nzxt` has balanced run full, and where a mode is
/// picked by hand: the switch moves to the NZXT mode itself, and its mark
/// stands under that mode's segment.
#[test]
fn the_switch_marks_the_nzxt_mode_that_runs_not_the_power_mode() {
    use crate::config::PowerModeNzxt;
    let config = Config::default();
    devices::follow(devices::Want::Presets(Box::new(devices::Follow {
        nzxt: config.nzxt.clone(),
        modes: PowerModeNzxt {
            balanced: NzxtMode::Full,
            ..PowerModeNzxt::OWN
        },
    })));
    let (mut s, p) = on_the_switch(&config);
    assert_eq!(powermode::active(), Some(powermode::Mode::Balanced));
    let under = |s: &mut Settings| {
        let scene = drawn(s, &config);
        let size = s.m.small() - 0.5;
        let at = written_in(&scene, Family::Sans, "Running now", size).unwrap();
        let left = at.iter().map(|r| r[0].x).fold(f32::INFINITY, f32::min);
        let right = at.iter().map(|r| r[1].x).fold(f32::NEG_INFINITY, f32::max);
        (left + right) / 2.0
    };
    for mode in [NzxtMode::Full, NzxtMode::Quiet] {
        if mode == NzxtMode::Quiet {
            devices::run_alone(mode);
            s.take(&config);
        }
        assert_eq!(s.preset_mode(), mode);
        let x = under(&mut s);
        assert!(
            (x - segment(&p, mode).x).abs() < MODE_W / 2.0,
            "{mode:?} at {x}"
        );
    }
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
    assert!(shows(&s, "nzxt.normal.pump.liquid"));
}

// ── Curves ───────────────────────────────────────────────────────────────────

/// The balanced pump's liquid curve, laid out, and its editor.
fn pump_curve(s: &mut Settings) -> (Placed, Editor) {
    let p = show_on(s, SIZE, "nzxt.normal.pump.liquid");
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
    let curve = &config.nzxt.normal.pump.liquid;
    assert_eq!(press(&mut s, e.point(curve[1]), &config), Response::Redraw);
    assert!(s.holding_block());
    let to = e.point((50.0, 70.0));
    assert!(s.drag((to.x, to.y), card()));
    assert!(!s.drag((to.x, to.y), card()), "nothing moved");
    let mut want = curve.clone();
    want[1] = (44.0, 70.0);
    let path = "nzxt.normal.pump.liquid";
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
    let curve = config.nzxt.normal.pump.liquid.clone();
    let on = e.point((40.0, 70.0));
    assert_eq!(press(&mut s, on, &config), Response::Redraw);
    let mut more = curve.clone();
    more.insert(2, (40.0, 70.0));
    let path = "nzxt.normal.pump.liquid";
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
    two.nzxt.normal.pump.liquid = vec![(20.0, 40.0), (55.0, 100.0)];
    s.take(&two);
    assert_eq!(right(&mut s, e.point((20.0, 40.0))), Response::Nothing);
    assert_eq!(
        right(&mut s, e.point((40.0, 20.0))),
        Response::Nothing,
        "off the line"
    );
}

// ── Pictures ─────────────────────────────────────────────────────────────────

/// Balanced's cells of what the screen shows.
const SHOWS: &str = "nzxt.normal.screen.show";
/// The pictures of [`with_pictures`], in the list's order rather than
/// their names'. The files need not be there: their cells show broken.
const GIF: &str = "~/Pictures/b.gif";
const STILL: &str = "~/Pictures/a.png";

/// The shipped settings with a GIF and a still picture.
fn with_pictures() -> Config {
    let mut config = Config::default();
    config.nzxt.pictures = vec![GIF.into(), STILL.into()];
    config
}

/// The settings on balanced's Screen cells, laid out for `config`.
fn on_the_cells(config: &Config) -> (Settings, Placed) {
    powermode::stand_in();
    let mut s = Settings::default();
    show_on(&mut s, SIZE, SHOWS);
    // Drawn once, which measures the rows above in the font, as the window
    // is before any pointer reaches it, and moves the cells with them.
    drawn(&mut s, config);
    let p = s.placed(SIZE, SHOWS).unwrap();
    (s, p)
}

/// The pointer moved to `at`, or with `None` off the window.
fn point(s: &mut Settings, at: Option<Point>) {
    s.hover(at.map(|a| (a.x, a.y)), card(), &Changes::default());
}

fn text(t: &str) -> Value {
    Value::Text(t.into())
}

fn list(files: &[&str]) -> Value {
    Value::List(files.iter().map(|&f| f.to_owned()).collect())
}

/// Liquid, Black, then the list's pictures in its order, each of which a
/// press sets the preset's screen to, and the + last.
#[test]
fn the_cells_come_from_the_list() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    let mut on = |k: usize| press(&mut s, middle(cell_rect(&p, k)), &config);
    let show = |what: &str| (SHOWS, text(what));
    let picture = |file: &str| ("nzxt.normal.screen.picture", text(file));
    assert_eq!(on(0), Response::Change(vec![show("liquid")]));
    assert_eq!(on(1), Response::Change(vec![show("black")]));
    for (k, file) in [(2, GIF), (3, STILL)] {
        let want = vec![show("picture"), picture(file)];
        assert_eq!(on(k), Response::Change(want), "{file}");
    }
    assert_eq!(on(4), Response::Redraw, "the +");
    assert_eq!(on(5), Response::Nothing, "none after it");
}

/// How a send goes before all else, then why the last failed, the
/// chooser, a picture the list doesn't hold, a black screen, and how many
/// pictures there are.
#[test]
fn the_line_under_the_pictures_says_what_matters_most() {
    let settings = Config::default().nzxt;
    let mut screen = settings.normal.screen.clone();
    let listed = |paths: &[&str]| -> Vec<Thumbnail> {
        (paths.iter())
            .map(|&path| Thumbnail {
                path: path.into(),
                gif: false,
                pixmap: None,
                broken: false,
            })
            .collect()
    };
    let two = listed(&["~/a.png", "~/b.png"]);
    let state = |sending, unsent: Option<&str>| devices::State {
        sending,
        unsent: unsent.map(str::to_owned),
        ..devices::State::default()
    };
    let sending = state(Some((1_500_000, 3_000_000)), Some("busy"));
    let said = says(&screen, Some(&sending), &two);
    assert_eq!(said, ("Sending 1.5 of 3.0 MB to the screen".into(), false));
    let failed = state(None, Some("the Kraken didn't answer"));
    let said = says(&screen, Some(&failed), &two);
    assert_eq!(said, ("Not sent: the Kraken didn't answer".into(), true));
    screen.show = NzxtShows::Picture;
    screen.picture = "~/elsewhere/c.png".into();
    let said = says(&screen, None, &two);
    assert_eq!(said, ("c.png isn't one of the pictures".into(), true));
    screen.picture = "~/a.png".into();
    let said = says(&screen, None, &two);
    assert_eq!(said, ("2 pictures · PNGs, JPEGs and GIFs".into(), false));
    assert_eq!(
        says(&screen, None, &two[..1]).0,
        "1 picture · PNGs, JPEGs and GIFs"
    );
    screen.show = NzxtShows::Black;
    let said = says(&screen, None, &two);
    assert_eq!(
        said,
        ("The screen is black, its backlight off".into(), false)
    );
    screen.show = NzxtShows::Liquid;
    assert_eq!(
        says(&screen, None, &[]).0,
        "No pictures yet: + adds PNGs, JPEGs and GIFs"
    );
    chooser::refuse(PICTURES, "no xdg-desktop-portal".into());
    let said = says(&screen, None, &two);
    assert_eq!(
        said,
        ("Choosing failed: no xdg-desktop-portal".into(), true)
    );
    chooser::open(PICTURES, Choose::Pictures, "");
    let said = says(&screen, None, &two);
    assert_eq!(said, ("Choosing pictures…".into(), false));
    let said = says(&screen, Some(&failed), &two);
    assert_eq!(said.0, "Not sent: the Kraken didn't answer");
}

/// The × of a picture's cell, as a disc at its top right, in `scene`.
fn x_drawn(scene: &Scene, p: &Placed, k: usize) -> Option<Rgba> {
    let disc = Circle {
        center: x_at(p, k),
        r: X_R,
        color: Rgba::from_rgb(0, 0, 0, 1.0),
    };
    (scene.shapes.iter())
        .find(|s| s.bounds() == disc.bounds())
        .map(|s| s.color())
}

/// Over the picture's cell, and red while the pointer is on it; none on
/// the liquid's cell or black's, or with the pointer off the cells.
#[test]
fn the_x_shows_on_the_cell_under_the_pointer() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    let pictures = [2, 3];
    for (k, x) in [(0, None), (1, None), (2, Some(2)), (3, Some(3)), (4, None)] {
        point(&mut s, Some(middle(cell_rect(&p, k))));
        let scene = drawn(&mut s, &config);
        for i in pictures {
            let shown = x_drawn(&scene, &p, i).is_some();
            assert_eq!(shown, x == Some(i), "the pointer on cell {k}, the × of {i}");
        }
    }
    point(&mut s, Some(x_at(&p, 3)));
    let scene = drawn(&mut s, &config);
    let bad = with_pen(|pen| pen.theme.bad);
    assert_eq!(x_drawn(&scene, &p, 3), Some(bad), "on the ×");
    point(&mut s, None);
    let scene = drawn(&mut s, &config);
    assert!(pictures.iter().all(|&i| x_drawn(&scene, &p, i).is_none()));
}

/// Rather than choosing the picture, though it lies over its cell's
/// corner.
#[test]
fn a_press_on_the_x_takes_the_picture_off_the_list() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    let gone = press(&mut s, x_at(&p, 2), &config);
    assert_eq!(gone, Response::Change(vec![(PICTURES, list(&[STILL]))]));
}

/// Those that showed it, in the same change, and none that showed
/// another; a picture the list holds twice stays once, and so do they.
#[test]
fn a_picture_taken_off_turns_its_presets_to_the_liquid() {
    let mut config = with_pictures();
    let nzxt = &mut config.nzxt;
    for (screen, picture) in [
        (&mut nzxt.quiet.screen, STILL),
        (&mut nzxt.normal.screen, GIF),
        (&mut nzxt.full.screen, GIF),
    ] {
        screen.show = NzxtShows::Picture;
        screen.picture = picture.into();
    }
    let liquid = text("liquid");
    let want = vec![
        (PICTURES, list(&[STILL])),
        ("nzxt.normal.screen.show", liquid.clone()),
        ("nzxt.full.screen.show", liquid),
    ];
    assert_eq!(removed(&config.nzxt, 0), Response::Change(want));
    config.nzxt.pictures.push(GIF.into());
    let want = vec![(PICTURES, list(&[STILL, GIF]))];
    assert_eq!(removed(&config.nzxt, 0), Response::Change(want));
    assert_eq!(removed(&config.nzxt, 3), Response::Nothing);
}

/// For pictures, which the line under the cells then says.
#[test]
fn a_press_on_the_plus_opens_the_chooser_for_pictures() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    let plus = middle(cell_rect(&p, 4));
    assert_eq!(press(&mut s, plus, &config), Response::Redraw);
    assert!(chooser::choosing(PICTURES));
    let scene = drawn(&mut s, &config);
    let size = s.m.about_size();
    let said = written_in(&scene, Family::Light, "Choosing pictures…", size);
    assert!(said.is_some_and(|at| !at.is_empty()));
}

/// Its backlight is off, whatever the row would say.
#[test]
fn the_brightness_row_is_left_out_while_the_screen_is_black() {
    let mut config = Config::default();
    let (mut s, _) = on_the_cells(&config);
    let brightness = "nzxt.normal.screen.brightness";
    assert!(shows(&s, brightness));
    config.nzxt.normal.screen.show = NzxtShows::Black;
    s.take(&config);
    assert!(!shows(&s, brightness));
    assert!(shows(&s, SHOWS));
}

/// Whether `name` is written in `scene` as the preview names its GIF,
/// right of the cell whose bottom-right corner is `b`.
fn previewed(s: &Settings, scene: &Scene, name: &str, [_, b]: [Point; 2]) -> bool {
    let size = s.m.small() - 0.5;
    let at = written_in(scene, Family::Sans, name, size).unwrap_or_default();
    at.iter().any(|[a, _]| a.x > b.x)
}

/// Beside its cell, with its name, and the window draws its frames.
#[test]
fn pointing_at_a_gif_shows_its_preview() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    let cell = cell_rect(&p, 2);
    point(&mut s, Some(middle(cell)));
    let scene = drawn(&mut s, &config);
    assert!(previewed(&s, &scene, "b.gif", cell));
    assert!(s.animating());
}

/// Its cell shows all there is to it.
#[test]
fn a_still_picture_has_no_preview() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    let cell = cell_rect(&p, 3);
    point(&mut s, Some(middle(cell)));
    let scene = drawn(&mut s, &config);
    assert!(!previewed(&s, &scene, "a.png", cell));
    assert!(!s.animating());
}

/// Before one is, and once the pointer has left the one it was on, which
/// lets the preview go.
#[test]
fn nothing_animates_with_no_gif_pointed_at() {
    let config = with_pictures();
    let (mut s, p) = on_the_cells(&config);
    drawn(&mut s, &config);
    assert!(!s.animating());
    point(&mut s, Some(middle(cell_rect(&p, 2))));
    drawn(&mut s, &config);
    assert!(s.animating());
    point(&mut s, None);
    drawn(&mut s, &config);
    assert!(!s.animating());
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
    show_on(&mut s, SIZE, "nzxt.normal.lighting.effect");
    assert!(shows(&s, "nzxt.normal.lighting.colors"));
    for (effect, colours, speed) in [
        (NzxtEffect::Rainbow, false, true),
        (NzxtEffect::Off, false, false),
        (NzxtEffect::Wave, true, true),
    ] {
        config.nzxt.normal.lighting.effect = effect;
        s.take(&config);
        let shown = (
            shows(&s, "nzxt.normal.lighting.colors"),
            shows(&s, "nzxt.normal.lighting.speed"),
        );
        assert_eq!(shown, (colours, speed), "{effect:?}");
    }
    let p = s.placed(SIZE, "nzxt.normal.lighting.effect").unwrap();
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
    config.nzxt.normal.lighting.colors = two.to_vec();
    let fixed = press(&mut s, chip(NzxtEffect::Fixed), &config);
    let want = vec![
        ("nzxt.normal.lighting.effect", Value::Text("fixed".into())),
        (
            "nzxt.normal.lighting.colors",
            Value::List(vec!["#e0362c".into()]),
        ),
    ];
    assert_eq!(fixed, Response::Change(want));
    let rainbow = press(&mut s, chip(NzxtEffect::Rainbow), &config);
    let want = vec![("nzxt.normal.lighting.effect", Value::Text("rainbow".into()))];
    assert_eq!(rainbow, Response::Change(want));
}

/// A Kraken alone has nothing to light: the group goes once the thread
/// has looked, but not before, while nothing is known of the devices.
#[test]
fn the_lighting_is_left_out_without_an_rgb_controller() {
    let config = Config::default();
    let (mut s, _) = on_the_switch(&config);
    let effect = "nzxt.normal.lighting.effect";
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
    assert!(shows(&s, "nzxt.normal.screen.show"));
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
    config.nzxt.normal.lighting.effect = NzxtEffect::Wave;
    config.nzxt.normal.lighting.colors = vec![Rgba::from_hex(0xe0362c, 1.0); 2];
    let mut s = Settings::default();
    show_on(&mut s, SIZE, "nzxt.normal.lighting.colors");
    s.take(&config);
    drawn(&mut s, &config);
    let p = s.placed(SIZE, "nzxt.normal.lighting.colors").unwrap();
    let accent = crate::config::color_text(s.swatches()[0]);
    let path = "nzxt.normal.lighting.colors";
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
