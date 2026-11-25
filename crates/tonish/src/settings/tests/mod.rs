mod animation;
mod controls;
mod fields;
mod fonts;
mod metrics;
mod pages;
mod paints;
mod profiles;
mod schemes;
mod sections;
mod widgets;

use engine::Key;
use engine::Scroll as Wheel;
use renderer::Scene;

use super::layout::*;
use super::pages::*;
use super::picker::look_rect;
use super::scroll::{self, NOTCH, Scroll};
use super::widgets::clock::CODES;
use super::widgets::widget_rows;
use super::*;
use crate::config::PingStyle;
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, drawn};
use crate::looks::Look;
use crate::panel::Orientation;
use crate::testing::with_pen;

/// The panel's sizes at the shipped font.
fn m() -> Metrics {
    Metrics::default()
}

/// The card, which covers the monitor.
fn size() -> (f32, f32) {
    SCREEN
}

/// Scrolled `at`, still.
fn still(at: f32) -> Scroll {
    Scroll {
        at,
        to: at,
        slack: 0.0,
    }
}

/// A monitor's logical size.
const SCREEN: (f32, f32) = (1920.0, 1080.0);

fn none() -> Changes {
    Changes::default()
}

/// Capsules round the widgets, on the panel.
fn some() -> Changes {
    let mut c = Changes::default();
    c.set("widgets.capsule.show", Value::Bool(true));
    c
}

/// The card, a little way in from the monitor's corner, so that a test
/// tells where on the card from where on the monitor.
fn card() -> [Point; 2] {
    let (w, h) = size();
    [Point::new(100.0, 50.0), Point::new(100.0 + w, 50.0 + h)]
}

/// The settings drawn over the whole monitor, from its corner, over
/// `config` with `changes` made on the panel and the pen's icons in `set`,
/// and every icon they drew.
fn drawn_on(
    s: &mut Settings,
    config: &Config,
    changes: &Changes,
    set: IconSet,
) -> (Scene, Vec<Drawn>) {
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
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

/// A press at `at` on the card, which has changed nothing.
fn press(s: &mut Settings, at: (f32, f32), config: &Config) -> Response {
    s.press(at, card(), config, SCREEN, &none())
}

/// The page and the tab row `path` is on.
fn place(path: &str) -> (usize, usize) {
    let on = |t: &Tab| (t.groups.iter()).any(|g| g.rows.iter().any(|r| r.path == path));
    (PAGES.iter().enumerate())
        .find_map(|(page, p)| Some((page, p.tabs.iter().position(on)?)))
        .unwrap()
}

fn row(path: &str) -> &'static Row {
    row_of(path).unwrap()
}

/// Section `tab` of the page shown, unfolded, whether it starts folded or
/// not.
fn unfold(s: &mut Settings, tab: usize) {
    if !s.unfolded(tab) {
        s.flip(tab);
    }
}

/// The page and the tab row `path` is on, as [`place`] finds it, or for a
/// widget's row, the Bar page and its strip's section, with the widget
/// shown there.
fn place_in(s: &mut Settings, path: &str, config: &Config) -> (usize, usize) {
    let on = |t: &Tab| (t.groups.iter()).any(|g| g.rows.iter().any(|r| r.path == path));
    if PAGES.iter().any(|p| p.tabs.iter().any(on)) {
        return place(path);
    }
    let name = (crate::widgets::KINDS.iter())
        .find(|k| widget_rows(k.name).iter().any(|r| r.path == path))
        .unwrap()
        .name;
    s.take_parts(config);
    s.selected = Some(name.into());
    let page = PAGES.iter().position(|p| p.name == "Bar").unwrap();
    s.page = page;
    let tab = (0..s.tabs().len()).find(|&t| s.strip_of(t)).unwrap();
    (page, tab)
}

/// Row `path`, the panel on its page and scrolled to it, on a card `size`
/// large.
pub(super) fn show_on(s: &mut Settings, size: (f32, f32), path: &str) -> Placed {
    show_with(s, size, path, &Config::default())
}

/// As [`show_on`], with the widgets and their settings as `config` has
/// them, which decide what a widget's settings show.
fn show_with(s: &mut Settings, size: (f32, f32), path: &str, config: &Config) -> Placed {
    let (page, tab) = place_in(s, path, config);
    s.page = page;
    unfold(s, tab);
    s.scroll[page] = Scroll::default();
    let top = s.placed(size, path).unwrap().group[0].y;
    let [v0, v1] = s.view(size);
    // Its group's top at the top of the room, as far as the page scrolls,
    // or in a group taller than the room, its own.
    let most = s.lay(size).run.most();
    s.scroll[page] = still((top - v0.y).clamp(0.0, most));
    let mut p = s.placed(size, path).unwrap();
    if p.top() + p.height > v1.y {
        let at = s.scroll[page].at + p.top() - v0.y;
        s.scroll[page] = still(at.clamp(0.0, most));
        p = s.placed(size, path).unwrap();
    }
    // Under the strip, where it stays at the top of the room, back down to
    // where it ends.
    if let Some(pin) = s.lay(size).pin.filter(|&pin| p.top() < pin) {
        let at = s.scroll[page].at - (pin - p.top());
        s.scroll[page] = still(at.clamp(0.0, most));
        p = s.placed(size, path).unwrap();
    }
    let floor = s.lay(size).pin.unwrap_or(v0.y);
    assert!(
        p.top() >= floor && p.top() + p.height <= v1.y,
        "{path} is out of sight"
    );
    p
}

/// Row `path` on the card, scrolled to.
fn show(s: &mut Settings, path: &str) -> Placed {
    show_on(s, size(), path)
}

/// The page scrolled to where a press on tab `tab` takes it, its section
/// unfolded, there now.
fn scroll_to(s: &mut Settings, size: (f32, f32), tab: usize) {
    unfold(s, tab);
    let run = s.lay(size).run;
    let page = &mut s.scroll[s.page];
    let at = page.bring(&run, tab);
    page.jump(at);
}

/// The middle of row `path`'s control on the monitor, as [`show`] shows
/// it: of its second option, where it has several, and of a slider's
/// track rather than of the corners before it.
fn control(s: &mut Settings, path: &str) -> (f32, f32) {
    let targets: Vec<_> = (targets(&show(s, path)).into_iter())
        .filter(|(hit, _)| !matches!(hit, Hit::Corner(..)))
        .collect();
    middle(targets[1.min(targets.len() - 1)].1)
}

/// The middle of row `path`'s text field on the monitor.
fn field(s: &mut Settings, path: &str) -> (f32, f32) {
    middle(field_rect(&show(s, path)))
}

/// The middle of `r` on the card.
fn middle([a, b]: [Point; 2]) -> (f32, f32) {
    let [p0, _] = card();
    (p0.x + (a.x + b.x) / 2.0, p0.y + (a.y + b.y) / 2.0)
}

fn typed(s: &mut Settings, text: &str) {
    for c in text.chars() {
        assert_eq!(s.key(Key::Char(c)), Some(Response::Redraw));
    }
}
