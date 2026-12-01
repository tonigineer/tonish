mod about;
mod animation;
mod areas;
mod controls;
mod fields;
mod fonts;
mod metrics;
mod offer;
mod paints;
mod previews;
mod profiles;
mod rows;
mod schemes;
mod search;
mod widgets;

use engine::Key;
use engine::Scroll as Wheel;
use renderer::Scene;

use super::areas::*;
use super::layout::*;
use super::picker::look_rect;
use super::scroll::{NOTCH, Scroll};
use super::*;
use crate::config::PingStyle;
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, drawn};
use crate::looks::Look;
use crate::panel::Orientation;
use crate::testing::with_pen;
use crate::widgets::Align;

/// The window's sizes at the shipped font.
fn m() -> Metrics {
    Metrics::default()
}

/// The window, as large as the monitor, as one maximized is: wide enough
/// for the sidebar beside two columns of groups.
fn size() -> (f32, f32) {
    SCREEN
}

/// A window as it opens where the compositor leaves its size to it: the
/// sidebar beside one column.
const FLOATING: (f32, f32) = (980.0, 700.0);
/// A window tiled in a narrow column, whose sidebar folds.
const NARROW: (f32, f32) = (560.0, 700.0);

/// Scrolled `at`, still.
fn still(at: f32) -> Scroll {
    Scroll {
        at,
        to: at,
        picked: false,
    }
}

/// A monitor's logical size.
const SCREEN: (f32, f32) = (1920.0, 1080.0);

fn none() -> Changes {
    Changes::default()
}

/// Capsules round the widgets, set in the window.
fn some() -> Changes {
    let mut c = Changes::default();
    c.set("widgets.capsule.show", Value::Bool(true));
    c
}

/// The window's box, a little way in from the corner the pointer is
/// measured from, so that a test tells where in the window from where on
/// the surface.
fn card() -> [Point; 2] {
    let (w, h) = size();
    [Point::new(100.0, 50.0), Point::new(100.0 + w, 50.0 + h)]
}

/// The box of a window `size` large whose corner is the surface's, as the
/// shell hands it over, so that a place in the window is one on the surface.
fn window(size: (f32, f32)) -> [Point; 2] {
    [Point::new(0.0, 0.0), Point::new(size.0, size.1)]
}

/// The middle of `r`, in the window.
fn amid([a, b]: [Point; 2]) -> (f32, f32) {
    ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// The settings drawn in a window `size` large, from its corner, over
/// `config` with `changes` made in the window and the pen's icons in `set`,
/// and every icon they drew.
fn drawn_in(
    s: &mut Settings,
    size: (f32, f32),
    config: &Config,
    changes: &Changes,
    set: IconSet,
) -> (Scene, Vec<Drawn>) {
    let full = window(size);
    let mut scene = Scene::new();
    let ((), icons) = with_pen(|pen| {
        pen.icons.set = set;
        drawn(|| {
            let now = Instant::now();
            s.draw(&mut scene, full, 1.0, config, SCREEN, changes, pen, now);
        })
    });
    (scene, icons)
}

/// As [`drawn_in`], in a window as large as the monitor.
fn drawn_on(
    s: &mut Settings,
    config: &Config,
    changes: &Changes,
    set: IconSet,
) -> (Scene, Vec<Drawn>) {
    drawn_in(s, SCREEN, config, changes, set)
}

/// Where `text` is written in `scene` in `face` at `size`, in whatever
/// colour: the box of each line whose glyphs are the pen's for it, which
/// they are wherever the line stands. None without a font to write in.
fn written_in(
    scene: &Scene,
    face: crate::fonts::Family,
    text: &str,
    size: f32,
) -> Option<Vec<[Point; 2]>> {
    let mut want = Scene::new();
    with_pen(|pen| {
        let at = Point::new(0.0, 0.0);
        pen.write_in(
            face,
            &mut want,
            text,
            at,
            Align::Start,
            size,
            pen.theme.on_surface,
        );
    });
    let want = want.shapes.first()?.coverage()?;
    let same = |shape: &dyn renderer::Shape| {
        shape
            .coverage()
            .is_some_and(|c| c.size == want.size && c.data == want.data)
    };
    Some(
        scene
            .shapes
            .iter()
            .filter(|s| same(s.as_ref()))
            .map(|s| s.bounds())
            .collect(),
    )
}

/// As [`written_in`], in the sans-serif font.
fn written(scene: &Scene, text: &str, size: f32) -> Option<Vec<[Point; 2]>> {
    written_in(scene, crate::fonts::Family::Sans, text, size)
}

/// Whether the first box lies inside the second, give or take a pixel at
/// its end.
fn inside([c, d]: [Point; 2], [a, b]: [Point; 2]) -> bool {
    c.x >= a.x && d.x <= b.x + 1.0 && c.y >= a.y && d.y <= b.y
}

/// A press at `at` on the window, which has changed nothing.
fn press(s: &mut Settings, at: (f32, f32), config: &Config) -> Response {
    s.press(at, card(), config, SCREEN, &none())
}

/// The area and the part of it that row `path` is in.
fn place(path: &str) -> (usize, usize) {
    let holds = |p: &Part| (p.groups.iter()).any(|g| g.rows.iter().any(|r| r.path == path));
    (AREAS.iter().enumerate())
        .find_map(|(a, area)| Some((a, area.parts.iter().position(holds)?)))
        .unwrap_or_else(|| panic!("no row {path}"))
}

/// The area called `name`, by its place in the sidebar.
fn area(name: &str) -> usize {
    (AREAS.iter().position(|a| a.name == name)).unwrap_or_else(|| panic!("no area {name}"))
}

fn row(path: &str) -> &'static Row {
    row_of(path).unwrap()
}

/// The settings showing area `area` from part `part`'s heading, as
/// [`from_heading`] leaves them in a window as large as the monitor, and
/// as they are once drawn with `config`.
fn showing(area: usize, part: usize, config: &Config) -> Settings {
    let mut s = Settings::default();
    turn_to(&mut s, area, part, config);
    s
}

/// As [`showing`], for settings that show something else.
fn turn_to(s: &mut Settings, area: usize, part: usize, config: &Config) {
    s.clear_search();
    s.area = area;
    s.take(config);
    from_heading(s, part, size());
}

/// Part `part` of the area that shows, its tab marked and its heading
/// under the strip in a window `size` large, as its tab's click leaves the
/// page once it has glided there. Picked, it stays at its heading through a
/// draw in a window of any size, which the tests that draw every part in
/// several rely on.
fn from_heading(s: &mut Settings, part: usize, size: (f32, f32)) {
    s.part[s.area] = part;
    let start = s.lay(size).start(part);
    *s.scrolled_mut() = Scroll {
        at: start,
        to: start,
        picked: true,
    };
}

/// The page's glide, after a wheel's notch or a tab's click, in a window
/// `size` large, a frame of a 60 Hz monitor at a time until it rests, with
/// `each` called after every frame. Returns the frames it took.
fn glide_on(s: &mut Settings, size: (f32, f32), mut each: impl FnMut(&Settings)) -> usize {
    let mut now = Instant::now();
    let mut frames = 0;
    while s.moving() {
        frames += 1;
        assert!(frames < 120, "the page never rests");
        now += std::time::Duration::from_micros(16_667);
        s.advance(now, size);
        each(s);
    }
    frames
}

/// As [`glide_on`], with nothing to check on the way.
fn glided(s: &mut Settings, size: (f32, f32)) -> usize {
    glide_on(s, size, |_| {})
}

/// Row `path`, the window on its area and scrolled to it, in a window
/// `size` large.
pub(super) fn show_on(s: &mut Settings, size: (f32, f32), path: &str) -> Placed {
    show_with(s, size, path, &Config::default())
}

/// As [`show_on`], with the widgets and their settings as `config` has
/// them, which decide the rows that apply.
fn show_with(s: &mut Settings, size: (f32, f32), path: &str, config: &Config) -> Placed {
    let (area, part) = place(path);
    turn_to(s, area, part, config);
    *s.scrolled_mut() = Scroll::default();
    let shown =
        |s: &Settings| (s.placed(size, path)).unwrap_or_else(|| panic!("{path} does not apply"));
    let top = shown(s).group[0].y;
    let [v0, v1] = s.view(size);
    // Its group's top at the top of the room, as far as the page scrolls,
    // or in a group taller than the room, its own.
    let most = s.lay(size).run.most();
    *s.scrolled_mut() = still((top - v0.y).clamp(0.0, most));
    let mut p = shown(s);
    if p.top() + p.height > v1.y {
        let at = s.scrolled().at + p.top() - v0.y;
        *s.scrolled_mut() = still(at.clamp(0.0, most));
        p = shown(s);
    }
    // A row taller than the room shows from its top.
    let whole = p.top() + p.height <= v1.y + 0.5 || (p.top() - v0.y).abs() < 0.5;
    assert!(p.top() >= v0.y - 0.5 && whole, "{path} is out of sight");
    p
}

/// Row `path` in the window, scrolled to.
fn show(s: &mut Settings, path: &str) -> Placed {
    show_on(s, size(), path)
}

/// The middle of row `path`'s control on the surface, as [`show`] shows
/// it: of its second option, where it has several, and of a slider's
/// track rather than of the corners before it.
fn control(s: &mut Settings, path: &str) -> (f32, f32) {
    let targets: Vec<_> = (targets(&show(s, path)).into_iter())
        .filter(|(hit, _)| !matches!(hit, Hit::Corner(..)))
        .collect();
    middle(targets[1.min(targets.len() - 1)].1)
}

/// The middle of row `path`'s text field on the surface.
fn field(s: &mut Settings, path: &str) -> (f32, f32) {
    middle(field_rect(&show(s, path)))
}

/// The middle of `r` in the window, on the surface.
fn middle([a, b]: [Point; 2]) -> (f32, f32) {
    let [p0, _] = card();
    (p0.x + (a.x + b.x) / 2.0, p0.y + (a.y + b.y) / 2.0)
}

fn typed(s: &mut Settings, text: &str) {
    for c in text.chars() {
        assert_eq!(s.key(Key::Char(c)), Some(Response::Redraw));
    }
}
