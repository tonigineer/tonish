mod about;
mod away;
mod bar;
mod battery;
mod brightness;
mod card;
mod cards;
mod carrying;
mod frame;
mod gamemode;
mod hide;
mod hold;
mod indicator;
mod launcher;
mod layout;
mod light;
mod messages;
mod notifications;
mod nzxt;
mod panel;
mod power;
mod powermode;
mod profiles;
mod pulse;
mod reload;
mod scale;
mod theme;
mod timing;
mod unheld;
mod updates;
mod video;
mod window;
mod zoom;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use engine::{App, Button, Drawn, Output, Paint, SurfaceSpec};
use renderer::{Point, Scene};

use super::*;
use crate::hyprland::{self, Desktop};
use crate::profiles::Profiles;
use crate::testing::{Folder, output};

fn bar() -> On {
    On::Surface(OutputId(1), SurfaceId(0))
}

/// The two monitors of the tests with several, side by side.
const DP1: OutputId = OutputId(1);
const DP3: OutputId = OutputId(2);

/// The popup on DP-1, the tests' monitor.
const POPUP: On = On::Popup(OutputId(1));

impl Shell {
    /// The popup on DP-1, the tests' monitor.
    fn popup(&self) -> Option<engine::PopupSpec> {
        self.popups()
            .into_iter()
            .find(|p| p.parent.0 == OutputId(1))
    }
}

/// With its monitor known, as after the engine asked for its surfaces.
fn shell_on_dp1(source: &str) -> Shell {
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell
}

/// DP-1 as a monitor of 1920 × 1200 physical pixels at 1.25, 1536 × 960
/// logical ones.
fn monitor_at_1_25() -> Output {
    Output {
        size: (1536.0, 960.0),
        mode: Some(((1920, 1200), 60_000)),
        scale: 2,
        ..output(1, "DP-1")
    }
}

/// The frame's, the bar's and the notifications' surfaces on
/// [`monitor_at_1_25`] and the popup over them, each drawn as the engine
/// draws it and placed as the compositor places it, one over another over
/// black: the monitor's physical pixels, as premultiplied BGRA, 1920
/// across.
fn shown_at_1_25(shell: &mut Shell, time: Instant) -> Vec<u8> {
    let own = 1.25;
    let (w, h) = (1920usize, 1200usize);
    let listed = shell.surfaces(&monitor_at_1_25());
    let m = &shell.monitors[&DP1];
    let (screen, zoom) = (m.output.size, m.config.scale);
    let factor = own * zoom;
    let physical = |v: i32| (v as f32 * own).round() as usize;
    let mut shown = vec![0u8; w * h * 4];
    let mut over = |px: &[u8], (x0, y0): (usize, usize), (bw, bh): (usize, usize)| {
        for y in 0..bh.min(h - y0) {
            for x in 0..bw.min(w - x0) {
                let over = &px[(y * bw + x) * 4..][..4];
                let under = &mut shown[((y0 + y) * w + x0 + x) * 4..][..4];
                let through = 255 - u32::from(over[3]);
                for c in 0..4 {
                    under[c] = (u32::from(over[c]) + u32::from(under[c]) * through / 255) as u8;
                }
            }
        }
    };
    for (i, spec) in listed.iter().enumerate() {
        if !["frame", "panel", "notifications"].contains(&spec.name) {
            continue;
        }
        let l = engine::lands(spec, screen, zoom);
        let (top, right, bottom, left) = engine::logical(spec.clone(), zoom).shade;
        let (x0, y0) = (physical(l.at.0), physical(l.at.1));
        let x1 = physical(l.at.0 + l.band.0 + l.size.0 + right as i32);
        let y1 = physical(l.at.1 + l.band.1 + l.size.1 + bottom as i32);
        let (bw, bh) = (x1 - x0, y1 - y0);
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (l.size.0 as f32 / zoom, l.size.1 as f32 / zoom),
            scale: factor,
            time,
        };
        shell.draw(DP1, SurfaceId(i), &mut paint);
        let mut px = vec![0; bw * bh * 4];
        let origin = (physical(left as i32) as i32, physical(top as i32) as i32);
        renderer::cpu::draw_at(&mut px, bw, bh, factor, origin, &scene.shapes);
        over(&px, (x0, y0), (bw, bh));
    }
    // The popup covers the monitor from its corner, on the overlay layer,
    // over every other surface.
    if shell.popup().is_some() {
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (screen.0 / zoom, screen.1 / zoom),
            scale: factor,
            time,
        };
        shell.draw_popup(DP1, &mut paint);
        let mut px = vec![0; w * h * 4];
        renderer::cpu::draw(&mut px, w, h, factor, &scene.shapes);
        over(&px, (0, 0), (w, h));
    }
    shown
}

const SHIPPED: &str = "return {}";

/// Takes the grip at `grip` and pulls the card off the bar, then docks it
/// to the left side of a frame 8 wide, low on the monitor, where it is
/// pinned.
fn pin(shell: &mut Shell, grip: (f32, f32)) {
    pin_on(shell, DP1, grip);
}

/// As [`pin`], on monitor `output`.
fn pin_on(shell: &mut Shell, output: OutputId, grip: (f32, f32)) {
    let on = On::Popup(output);
    shell.pressed(on, grip, Button::Left);
    for (x, y) in [
        (grip.0, 300.0),
        (grip.0, 600.0),
        (300.0, 550.0),
        (178.0, 509.0),
    ] {
        shell.moved(on, (x, y));
        play_on(shell, output, 0.2);
    }
    shell.released(on, (178.0, 509.0), Button::Left);
    play_on(shell, output, 1.5);
}

/// A frame round the monitor, and on the bar the system's and the GPU's
/// figures at its start, whose panels are 440 wide and 246 and 354 deep,
/// and the clock at its end, whose panel is 440 wide too and 295 deep.
const FRAMED: &str = r#"return { frame = { width = 8 },
    widgets = { left = { "system", "gpu" }, center = {}, right = { "clock" } } }"#;

/// In [`FRAMED`], widget `name`'s panel opened from a click on it, 440
/// wide, pinned to the frame's left side, from 8 to 448, its top at 500
/// and its bottom where its height puts it; with the bar's surface.
fn pinned(name: &str) -> (Shell, On) {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, name);
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    pin(&mut shell, grip);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    (shell, bar)
}

/// In [`FRAMED`], the system's panel opened from a click on it, at rest.
fn system_opened() -> Shell {
    let mut shell = shell_on_dp1(FRAMED);
    let bar = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "system");
    shell.pressed(bar, at, Button::Left);
    play(&mut shell, 1.5);
    shell
}

/// The grip of the active card, 9 below the middle of its top.
fn grip(shell: &Shell) -> (f32, f32) {
    let [p0, p1] = shell.popup.as_ref().unwrap().rect();
    ((p0.x + p1.x) / 2.0, p0.y + 9.0)
}

/// The settings' window.
const WINDOW: On = On::Window;

/// The size the settings' window asks for, which a compositor that leaves
/// the size to it gives it, as the tests do.
fn window_size(shell: &Shell) -> (f32, f32) {
    let spec = shell.window().expect("the settings are open");
    (spec.size.0 as f32, spec.size.1 as f32)
}

/// A window `size` large as the box the settings are laid out in, from the
/// corner the pointer is measured from.
fn window_box(size: (f32, f32)) -> [renderer::Point; 2] {
    [
        renderer::Point::new(0.0, 0.0),
        renderer::Point::new(size.0, size.1),
    ]
}

/// The settings' window drawn `size` large, as the engine draws it at the
/// size the compositor gave it.
fn draw_window(shell: &mut Shell, size: (f32, f32)) -> Scene {
    let mut scene = Scene::new();
    let mut paint = Paint {
        scene: &mut scene,
        size,
        scale: 1.0,
        time: Instant::now(),
    };
    shell.draw_window(&mut paint);
    scene
}

/// The shipped settings, with the settings' window opened by a right-click
/// at `x` on the bar along the top, and drawn at the size it asks for.
fn settings_opened(x: f32) -> Shell {
    let mut shell = shell_on_dp1(SHIPPED);
    shell.pressed(bar(), (x, 20.0), Button::Right);
    let size = window_size(&shell);
    draw_window(&mut shell, size);
    shell
}

/// Settings `fields`, the fields of a Luau table, with the clock alone in
/// the middle of the bar.
fn clock_and(fields: &str) -> String {
    format!(
        r#"return {{ widgets = {{ left = {{}}, center = {{ "clock" }}, right = {{}} }}, {fields} }}"#
    )
}

/// Where widget `name`'s middle is on DP-1's bar, on the bar's surface.
fn widget_on_bar(shell: &mut Shell, name: &str) -> (f32, f32) {
    let surface = panel_surface(shell);
    let m = &shell.monitors[&OutputId(1)];
    let p = m.panel(surface).unwrap();
    let k = (p.components.iter())
        .position(|c| c.widget().is_some_and(|w| w.name() == name))
        .unwrap();
    p.middle(k, p.size(m.size()))
}

/// Presses widget `name` on DP-1's bar and lets go, as a click does.
fn click_on_bar(shell: &mut Shell, name: &str) {
    let bar = panel_on(shell);
    let at = widget_on_bar(shell, name);
    shell.pressed(bar, at, Button::Left);
    shell.released(bar, at, Button::Left);
}

/// Where the clock's middle is on DP-1's bar, on the bar's surface.
fn clock(shell: &mut Shell) -> (f32, f32) {
    widget_on_bar(shell, "clock")
}

/// Where `at` on DP-1's bar is on the popup, which covers the monitor, as
/// Hyprland reports the pointer over the bar while a grab lasts.
fn on_popup(shell: &mut Shell, at: (f32, f32)) -> (f32, f32) {
    let surface = panel_surface(shell);
    let m = &shell.monitors[&OutputId(1)];
    let [p0, _] = m.panel(surface).unwrap().rect(m.size());
    (p0.x + at.0, p0.y + at.1)
}

/// Settings `source`, the clock's panel opening from a click on the clock.
fn panel_opening_on(source: &str) -> Shell {
    let mut shell = shell_on_dp1(source);
    let on = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(on, at, Button::Left);
    shell
}

/// The clock alone in the middle of the bar along the top, its panel
/// opening from a click on it: 440 wide and 295 deep, from 740 to 1180
/// and from the bar's edge at 44 down to 339.
fn panel_opening() -> Shell {
    panel_opening_on(&clock_and(""))
}

/// As [`panel_opening`], a second and a half later, open and at rest.
fn panel_opened() -> Shell {
    let mut shell = panel_opening();
    play(&mut shell, 1.5);
    shell
}

/// The frames of DP-1's popup at 60 Hz for `seconds`, while it has one,
/// the last one left in the returned scene.
fn play(shell: &mut Shell, seconds: f32) -> Scene {
    play_on(shell, DP1, seconds)
}

/// As [`play`], on the popup of monitor `output`.
fn play_on(shell: &mut Shell, output: OutputId, seconds: f32) -> Scene {
    let mut scene = Scene::new();
    let start = Instant::now();
    for i in 0..=(seconds * 60.0) as u32 {
        let Some(spec) = shell.popups().into_iter().find(|p| p.parent.0 == output) else {
            break;
        };
        scene.clear();
        let mut paint = Paint {
            scene: &mut scene,
            size: (spec.size.0 as f32, spec.size.1 as f32),
            scale: 1.0,
            time: start + std::time::Duration::from_secs_f32(i as f32 / 60.0),
        };
        shell.draw_popup(output, &mut paint);
    }
    scene
}

/// Past a timer of 100 ms, and asked what to draw, as the engine asks once
/// `wake` has woken it.
fn past_100_ms(shell: &mut Shell) {
    std::thread::sleep(std::time::Duration::from_millis(150));
    shell.to_redraw();
}

/// Whether the active card folds back into the bar and has yet to go.
fn going(shell: &Shell) -> bool {
    (shell.popup.as_ref()).is_some_and(|card| card.closing() && !card.gone())
}

fn folding(shell: &Shell) -> bool {
    shell.popup().is_some_and(|p| !p.grab && p.input.is_empty())
}

/// How wide the line round a hover's badge is on DP-1.
fn hover_line(shell: &Shell) -> f32 {
    let config = &shell.monitors[&DP1].config;
    crate::widgets::hover::line(&config.hover, crate::panel::bar_edges(config))
}

/// Where the card is on the monitor, which takes the pointer.
fn card(shell: &Shell) -> (i32, i32, i32, i32) {
    shell.popup().unwrap().input[0]
}

/// Where the card is on the monitor now, rounded.
fn card_rect(shell: &Shell) -> (f32, f32, f32, f32) {
    let [a, b] = shell.popup.as_ref().unwrap().rect();
    let r = |v: f32| v.round();
    (r(a.x), r(a.y), r(b.x), r(b.y))
}

/// What the popup on DP-1 shows at `points` on it now, drawn by the CPU.
fn popup_pixels(shell: &mut Shell, points: &[(usize, usize)]) -> Vec<[u8; 4]> {
    let scene = paint(shell, POPUP);
    let picture = renderer::snapshot::Picture::paint((1920.0, 1080.0), 1.0, &scene.shapes);
    let at = |&(x, y): &(usize, usize)| {
        let i = (y * picture.w as usize + x) * 4;
        picture.px[i..i + 4].try_into().unwrap()
    };
    points.iter().map(at).collect()
}

/// Whether `px` is the opaque colour `c`.
fn is(px: [u8; 4], c: renderer::Rgba) -> bool {
    px == [c.r, c.g, c.b, 255]
}

/// The active card's box as the popup draws it now.
fn drawn_box(shell: &Shell) -> [renderer::Point; 2] {
    let card = shell.popup.as_ref().unwrap();
    let m = &shell.monitors[&OutputId(1)];
    let look = liquid::Look::new(&m.config, &m.animation());
    liquid::drawn_box(&card.edge, &look, &card.pose())
}

/// What `on`, the card's surface, the settings' window or one of DP-1's
/// surfaces at its size, draws now.
fn paint(shell: &mut Shell, on: On) -> Scene {
    paint_at(shell, on, Instant::now())
}

/// As [`paint`], the frame at `time`.
fn paint_at(shell: &mut Shell, on: On, time: Instant) -> Scene {
    let size = match on {
        On::Surface(_, SurfaceId(si)) => match shell.surfaces(&output(1, "DP-1"))[si].size {
            (0, h) => (1920.0, h as f32),
            (w, 0) => (w as f32, 1080.0),
            (w, h) => (w as f32, h as f32),
        },
        On::Popup(_) => (1920.0, 1080.0),
        On::Window => window_size(shell),
    };
    let mut scene = Scene::new();
    let mut paint = Paint {
        scene: &mut scene,
        size,
        scale: 1.0,
        time,
    };
    match on {
        On::Surface(output, surface) => shell.draw(output, surface, &mut paint),
        On::Popup(o) => shell.draw_popup(o, &mut paint),
        On::Window => shell.draw_window(&mut paint),
    }
    scene
}

/// What DP-1, a monitor at scale 2, shows down column `x` of tonish's
/// pixels, at tonish's `scale` of `zoom`, in physical pixels from its top:
/// the surfaces `names`, "popup" for the popup, in order from the lowest,
/// each anchored to the top left or spanning, drawn at the size and the
/// place the engine lands it at, as premultiplied RGBA.
fn shown_down(shell: &mut Shell, zoom: f32, names: &[&str], x: f32) -> Vec<[u8; 4]> {
    let factor = 2.0 * zoom;
    let screen = shell.monitors[&DP1].size();
    let rows = (screen.1 * factor) as usize;
    let mut shown = vec![[0u8; 4]; rows];
    for &name in names {
        let (on, at, size) = if name == "popup" {
            (POPUP, (0.0, 0.0), screen)
        } else {
            let s = spec(shell, DP1, name).unwrap();
            let (top, left) = (s.margin.0 as f32, s.margin.3 as f32);
            let w = if s.size.0 == 0 {
                screen.0
            } else {
                s.size.0 as f32
            };
            let [p0, p1] = [(left, top), (left + w, top + s.size.1 as f32)]
                .map(|(x, y)| crate::landing::point(renderer::Point::new(x, y), zoom));
            (
                on(shell, DP1, name),
                (p0.x, p0.y),
                (p1.x - p0.x, p1.y - p0.y),
            )
        };
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size,
            scale: factor,
            time: Instant::now(),
        };
        match on {
            On::Popup(o) => shell.draw_popup(o, &mut paint),
            On::Surface(o, s) => shell.draw(o, s, &mut paint),
            On::Window => unreachable!("no window is named"),
        }
        let p = renderer::snapshot::Picture::paint(size, factor, &scene.shapes);
        let (x0, y0) = ((at.0 * factor).round(), (at.1 * factor).round() as usize);
        let column = (x * factor - x0).floor();
        if column < 0.0 || column >= p.w as f32 {
            continue;
        }
        for (row, dst) in shown.iter_mut().skip(y0).take(p.h as usize).enumerate() {
            let src = crate::testing::at(&p.px, p.w as usize, (column as usize, row));
            let under = 255 - src[3] as u16;
            *dst = std::array::from_fn(|i| src[i] + ((dst[i] as u16 * under + 127) / 255) as u8);
        }
    }
    shown
}

/// Whether `shown`, down from the bar's line at `line` in tonish's pixels to
/// `to`, at `factor` physical pixels to one of tonish's, is the opaque
/// `fill` alone: what hangs from the bar covers its line.
fn fill_alone(
    shown: &[[u8; 4]],
    (line, to): (f32, f32),
    factor: f32,
    fill: renderer::Rgba,
) -> Result<(), String> {
    let want = [fill.r, fill.g, fill.b, 255];
    let rows = (line * factor).floor() as usize..(to * factor).ceil() as usize;
    match rows
        .into_iter()
        .find(|&r| !crate::testing::near(shown[r], want, 2))
    {
        Some(r) => Err(format!("row {r}: {:?}", shown[r])),
        None => Ok(()),
    }
}

/// A frame the engine has shown, as it tells the shell, which hands a bar
/// to the popup that draws it and back.
const FRAME: Drawn = Drawn {
    took: std::time::Duration::ZERO,
    waited: std::time::Duration::ZERO,
    gpu: false,
};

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

/// The column's frame on monitor `id` at `time`, where it is listed, shown
/// and told to the shell as shown, and its surface as listed then.
fn column_drawn(shell: &mut Shell, id: OutputId, time: Instant) -> Option<(Scene, SurfaceSpec)> {
    let spec = spec(shell, id, "notifications")?;
    let on = on(shell, id, "notifications");
    let mut scene = Scene::new();
    let mut paint = Paint {
        scene: &mut scene,
        size: (spec.size.0 as f32, spec.size.1 as f32),
        scale: 1.0,
        time,
    };
    let On::Surface(_, si) = on else {
        unreachable!("the column is a surface");
    };
    shell.draw(id, si, &mut paint);
    shell.drew(on, FRAME);
    Some((scene, spec))
}

/// The column's frames on DP-1 at 60 Hz from `from`, `frames` of them or
/// until it goes, with `each` told after every frame, and the bar's own
/// frames as the shell asks for them: whether the column has gone.
fn column_frames(
    shell: &mut Shell,
    from: Instant,
    frames: u32,
    mut each: impl FnMut(&mut Shell, &Scene, &SurfaceSpec),
) -> bool {
    for i in 0..frames {
        let time = from + std::time::Duration::from_secs_f32(i as f32 / 60.0);
        let Some((scene, spec)) = column_drawn(shell, DP1, time) else {
            return true;
        };
        each(shell, &scene, &spec);
        // The bar's own frame, which the column waits for to go.
        let bar = panel_on(shell);
        if redraws(shell, bar) {
            paint(shell, bar);
            shell.drew(bar, FRAME);
        }
    }
    shell.column.is_none()
}

/// How strongly `symbol` is drawn among `icons`, if it is.
fn alpha(
    icons: &[crate::icons::symbols::Drawn],
    symbol: crate::icons::symbols::Symbol,
) -> Option<u8> {
    (icons.iter().filter(|d| d.symbol == symbol))
        .map(|d| d.color.a)
        .max()
}

/// Asks the shell, which takes its answer, so that a second ask sees only
/// what changed since.
fn redraws(shell: &mut Shell, on: On) -> bool {
    match shell.to_redraw() {
        Redraw::Everything => true,
        Redraw::Surfaces(ons) => ons.contains(&on),
        Redraw::Nothing => false,
    }
}

fn names(shell: &mut Shell) -> Vec<&'static str> {
    let specs = shell.surfaces(&output(1, "DP-1"));
    specs.iter().map(|s| s.name).collect()
}

/// The bar's surface on DP-1, wherever the frame's tiles put it.
fn panel_surface(shell: &mut Shell) -> SurfaceId {
    SurfaceId(names(shell).iter().position(|n| *n == "panel").unwrap())
}

fn panel_on(shell: &mut Shell) -> On {
    On::Surface(OutputId(1), panel_surface(shell))
}

fn figures(shell: &mut Shell) -> bool {
    names(shell).contains(&"hud")
}

/// Settings in a file of their own, in a folder of their own, where the
/// changes the settings' window makes beside them are the test's own too.
struct Saved {
    _folder: Folder,
    path: PathBuf,
}

impl Saved {
    fn new(name: &str, text: &str) -> Self {
        let folder = Folder::new(name);
        let path = folder.path().join("config.luau");
        fs::write(&path, text).unwrap();
        Self {
            _folder: folder,
            path,
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    /// Read from the file, with DP-1 known.
    fn shell(&self) -> Shell {
        let mut shell = Shell::read(self.path.clone()).unwrap();
        shell.surfaces(&output(1, "DP-1"));
        shell
    }

    /// As [`Saved::shell`], with the active profile kept in the test's
    /// folder too, where outside the tests the state folder keeps it, which
    /// the tests have none of.
    fn shell_with_profiles(&self) -> Shell {
        let mut shell = self.shell();
        let folder = self.path.parent().unwrap().to_path_buf();
        let state = folder.join("state");
        shell.profiles = Some(Profiles::at(folder, Some(state)));
        shell.profiles_changed();
        shell
    }

    /// Writes `text` to `file`, a path beside the settings.
    fn put(&self, file: &str, text: &str) {
        let path = self.path.with_file_name(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Saves `text` over the settings, and returns whether that changed
    /// `shell`'s surfaces.
    fn save(&self, shell: &mut Shell, text: &str) -> bool {
        fs::write(&self.path, text).unwrap();
        shell.changed(&self.path)
    }
}

/// What monitor `id` lists.
fn specs(shell: &mut Shell, id: OutputId) -> Vec<SurfaceSpec> {
    let name = if id == DP1 { "DP-1" } else { "DP-3" };
    shell.surfaces(&output(id.0, name))
}

/// Surface `name` on monitor `id`, where it is listed.
fn spec(shell: &mut Shell, id: OutputId, name: &str) -> Option<SurfaceSpec> {
    specs(shell, id).into_iter().find(|s| s.name == name)
}

/// Surface `name` on monitor `id`, as the engine tells it.
fn on(shell: &mut Shell, id: OutputId, name: &str) -> On {
    let i = specs(shell, id).iter().position(|s| s.name == name);
    On::Surface(id, SurfaceId(i.unwrap()))
}

/// Hyprland's desktop with DP-1 and DP-3 side by side, the focus on
/// `focused`, and those in `fullscreen` showing a fullscreen window, read
/// at the next nudge.
fn hyprland(focused: &str, fullscreen: &[&str]) {
    let monitor = |id: i64, name: &str| hyprland::Monitor {
        id,
        name: name.into(),
        focused: name == focused,
        workspace: id + 1,
        special: None,
        fullscreen: fullscreen.contains(&name),
        app_fullscreen: fullscreen.contains(&name),
        reserved: [0.0; 4],
        x: id as f32 * 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    hyprland::stand_in(Desktop {
        monitors: vec![monitor(0, "DP-1"), monitor(1, "DP-3")],
        ..Desktop::default()
    });
}
