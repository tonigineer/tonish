//! Hyprland's workspaces on the bar: a mark for each, in one of several
//! looks, which a click goes to and the wheel steps through, and its
//! special workspaces, which a click shows or hides. Its panel lists them
//! all with the windows on each.

mod panel;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use engine::Button;
use jiff::Zoned;
use renderer::{Bitmap, Circle, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::{Align, BarPress, Fit, Pen, Pressed, Widget};
use crate::config;
use crate::fonts::{Face, Family};
use crate::hyprland::{self, Desktop, short};
use crate::icons::symbols::Symbol;
use crate::icons::{self, Icon};
use crate::motion::ease;
use crate::panel::Orientation;
use crate::sync::lock;

pub const NAME: &str = "workspaces";

/// A tile's size across the bar at the shipped size, which the widget is
/// scaled to fit; and the room at either end along it.
const ACROSS: f32 = 24.0;
const ROOM: f32 = 4.0;
/// What marks a special workspace that shows, as the sound marks an app
/// that hears the microphone.
const ORANGE: u32 = 0xe8894f;
const GLIDE: Duration = Duration::from_millis(320);
const STRETCH: Duration = Duration::from_millis(440);
const FRAME: Duration = Duration::from_millis(16);
/// How long a special workspace takes to open on the bar, or to close.
const OPENING: Duration = Duration::from_millis(340);
/// Farther than any part of a workspace's drawing reaches, so that a window
/// cut at the moving mark's edge is open on its other sides.
const FAR: f32 = 1.0e4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Dots,
    Pill,
    Named,
    Dashes,
    Plain,
    Tiles,
    Segments,
    Pips,
    Icons,
    Faces,
    Map,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Monitors {
    Own,
    All,
    Grouped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Special {
    Chips,
    Badge,
    One,
    Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Icon,
    Apps,
    Initial,
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Glide,
    Stretch,
    Still,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Tiles,
    List,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspaces {
    size: f32,
    k: f32,
    orientation: Orientation,
    mark: Mark,
    monitors: Monitors,
    special: Special,
    tag: Tag,
    empty: bool,
    look: Look,
    motion: Motion,
    /// The monitor whose bar it is on, by its connector's name, which the
    /// shell gives it once the bar is laid out.
    monitor: String,
    glide: RefCell<Glide>,
    /// The desktop's generation last drawn.
    seen: Cell<u64>,
    /// What a touchpad scrolled short of a whole step.
    wheel: Cell<f32>,
    opening: RefCell<Opening>,
}

/// The special workspace in front, as the one chip and the stage show it,
/// on its way open or closed: which, which way, how far it was when it set
/// out, and since when. It keeps the one that closes until it has.
#[derive(Clone, Debug, Default, PartialEq)]
struct Opening {
    shown: Option<String>,
    open: bool,
    start: f32,
    at: Option<Instant>,
    /// Whether it has seen the desktop once: what shows then is open
    /// already, rather than opening as the bar comes up.
    primed: bool,
}

impl Opening {
    fn amount(&self, now: Instant) -> f32 {
        let Some(at) = self.at else {
            return if self.open { 1.0 } else { 0.0 };
        };
        let t = ease(now.duration_since(at).as_secs_f32() / OPENING.as_secs_f32());
        if self.open {
            self.start + (1.0 - self.start) * t
        } else {
            self.start * (1.0 - t)
        }
    }

    /// Turns toward `target`, the one that shows now, if it changed.
    fn toward(&mut self, target: Option<&str>, now: Instant, still: bool) {
        if !self.primed || still {
            *self = Opening {
                shown: target.map(String::from),
                open: target.is_some(),
                start: 0.0,
                at: None,
                primed: true,
            };
            return;
        }
        match target {
            Some(t) if !(self.open && self.shown.as_deref() == Some(t)) => {
                // Back the way it came where it was closing.
                let start = if self.shown.as_deref() == Some(t) {
                    self.amount(now)
                } else {
                    0.0
                };
                *self = Opening {
                    shown: Some(t.into()),
                    open: true,
                    start,
                    at: Some(now),
                    primed: true,
                };
            }
            None if self.open => {
                self.start = self.amount(now);
                self.open = false;
                self.at = Some(now);
            }
            _ => {}
        }
    }

    fn moving(&self) -> bool {
        self.at.is_some_and(|at| at.elapsed() < OPENING)
    }
}

/// How the mark of the workspace in use is drawn: across the bar where from
/// its middle and how high, how round, and filled and edged in what, at
/// the shipped size.
struct Lit {
    off: f32,
    h: f32,
    r: f32,
    body: Option<Rgba>,
    edge: Option<Rgba>,
}

/// How a workspace is drawn: in its own look, or in that of the workspace
/// in use where the moving mark covers it, `Ringed` where that mark is only
/// its ring, under a special workspace, and so no ground for dark text.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shade {
    Own,
    Lit,
    Ringed,
}

/// The mark of the workspace in use on its way from one to the next: where
/// it set out from and where it goes, along the bar, and since when.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Glide {
    from: (f32, f32),
    to: Option<(f32, f32)>,
    at: Option<Instant>,
}

/// A workspace as this bar shows it.
#[derive(Clone, Debug)]
struct Ws {
    id: i64,
    name: String,
    windows: u32,
    /// In use on the monitor with the focus.
    focused: bool,
    /// In use on another monitor.
    shown: bool,
    /// The special workspace showing over it, if one is.
    cover: Option<String>,
    urgent: bool,
    /// On this bar's monitor, which the others' marks are fainter than.
    own: bool,
    classes: Vec<String>,
    monitor: String,
}

#[derive(Clone, Debug)]
struct Sp {
    /// Its full name, "special:" and all.
    name: String,
    windows: u32,
    shown: bool,
    urgent: bool,
    classes: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
enum What {
    Ws(usize),
    Sep,
    /// A monitor's mark before its workspaces, by its place in `groups`.
    Group(usize),
    Chip(usize),
    One,
    Stage(usize),
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    what: What,
    /// Along the bar from the marks' start, and how long, at the shipped size.
    at: f32,
    len: f32,
}

/// What the bar shows, laid out.
struct View {
    ws: Vec<Ws>,
    sp: Vec<Sp>,
    slots: Vec<Slot>,
    /// Each monitor's group: its name, whether it is this bar's, and where
    /// it runs along the bar.
    groups: Vec<(String, bool, f32, f32)>,
    total: f32,
    /// The special workspace that shows over this bar's monitor, or over
    /// any where the bar shows every monitor's workspaces.
    here: Option<usize>,
    /// The one the chip or the stage shows, which may be closing, and how
    /// far open it is, from 0 to 1.
    front: Option<(usize, f32)>,
}

/// How long a line of `text` is at `size`, guessed without the font, as the
/// bar is laid out without one: Chinese and Japanese signs are a square
/// each, Latin letters a little over half one.
fn text_w(text: &str, size: f32) -> f32 {
    (text.chars())
        .map(|c| if c as u32 >= 0x2e80 { 1.0 } else { 0.58 })
        .sum::<f32>()
        * size
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The picture of a special workspace, by what its name says it holds.
fn picture_of(name: &str) -> Symbol {
    let n = short(name).to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&[
        "chat", "comm", "discord", "vesktop", "message", "social", "talk",
    ]) {
        Symbol::Chat
    } else if has(&["term", "scratch", "shell", "console"]) {
        Symbol::Terminal
    } else if has(&["media", "music", "spotify", "audio", "video", "player"]) {
        Symbol::Music
    } else {
        Symbol::Layers
    }
}

/// The icon's name for a window of `class` of process `pid`: its desktop
/// file's, found by the class it says its windows have, by the program the
/// process runs, as the sound finds an app's, or by its name; else the
/// class itself, which many themes name their icons after. A browser such
/// as Zen has the class "zen", the program "zen-bin" and the icon
/// "zen-browser", none of them the others.
fn icon_name(class: &str, pid: i64) -> String {
    static KEPT: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let lower = class.to_lowercase();
    if let Some(found) = lock(&KEPT).as_ref().and_then(|k| k.get(&lower)) {
        return found.clone();
    }
    let exe = std::fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .and_then(|p| Some(p.file_name()?.to_str()?.to_lowercase()))
        .filter(|_| pid > 0)
        .unwrap_or_default();
    let program = |exec: &str| {
        let first = exec.split_whitespace().next().unwrap_or_default();
        (std::path::Path::new(first).file_name())
            .and_then(|f| f.to_str())
            .unwrap_or_default()
            .to_lowercase()
    };
    let apps = crate::widgets::launcher::apps::all();
    // By its name before its program: a game's shortcut runs Steam's
    // program too, with its own icon.
    let tries: [&dyn Fn(&crate::widgets::launcher::apps::App) -> bool; 5] = [
        &|a| a.wm_class.eq_ignore_ascii_case(class),
        &|a| a.name.to_lowercase() == lower || a.icon.to_lowercase() == lower,
        &|a| !exe.is_empty() && program(&a.exec) == exe,
        &|a| program(&a.exec) == lower,
        &|a| {
            let p = program(&a.exec);
            p.len() > 2 && lower.starts_with(&p)
        },
    ];
    let found = (tries.iter())
        .find_map(|t| apps.iter().find(|a| t(a)))
        .map_or_else(|| lower.clone(), |a| a.icon.clone());
    lock(&KEPT)
        .get_or_insert_with(HashMap::new)
        .insert(lower, found.clone());
    found
}

/// Turns places along the bar from the marks' start, at the shipped size,
/// into points on the surface.
struct Geo {
    c: Point,
    k: f32,
    start: f32,
    vertical: bool,
}

impl Geo {
    /// `a` along the bar and `off` across it from its middle.
    fn p(&self, a: f32, off: f32) -> Point {
        let (a, off) = ((self.start + a) * self.k, off * self.k);
        if self.vertical {
            Point::new(self.c.x + off, self.c.y + a)
        } else {
            Point::new(self.c.x + a, self.c.y + off)
        }
    }

    /// The box from `a0` to `a1` along and `h` across round `off`.
    fn rect(&self, a0: f32, a1: f32, off: f32, h: f32) -> [Point; 2] {
        let (p, q) = (self.p(a0, off - h / 2.0), self.p(a1, off + h / 2.0));
        [
            Point::new(p.x.min(q.x), p.y.min(q.y)),
            Point::new(p.x.max(q.x), p.y.max(q.y)),
        ]
    }

    /// A box `side` square round `a` along.
    fn square(&self, a: f32, off: f32, side: f32) -> [Point; 2] {
        let c = self.p(a, off);
        let h = side * self.k / 2.0;
        [Point::new(c.x - h, c.y - h), Point::new(c.x + h, c.y + h)]
    }
}

fn fill(scene: &mut Scene, [p0, p1]: [Point; 2], r: f32, color: Rgba) {
    scene.push(RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color,
    });
}

fn ring(scene: &mut Scene, [p0, p1]: [Point; 2], r: f32, width: f32, color: Rgba) {
    scene.push(
        RoundedRect {
            p0,
            p1,
            radii: [r; 4],
            color,
        }
        .outline(width, color),
    );
}

/// The font to set `text` in where the settings' lacks a sign of it, as a
/// Latin font lacks the Chinese names a workspace may have: the one
/// fontconfig picks for that sign, as tonish's text has no fallback.
fn fallback(pen: &mut Pen, text: &str) -> Option<String> {
    let font = pen.fonts.get(Family::Sans)?;
    let missing = text.chars().find(|c| !c.is_whitespace() && !font.has(*c))?;
    Some(format!(":charset={:x}", missing as u32))
}

/// As [`Pen::write`], in the fallback font where the settings' lacks a sign.
#[allow(clippy::too_many_arguments)]
pub(super) fn write(
    scene: &mut Scene,
    pen: &mut Pen,
    text: &str,
    at: Point,
    align: Align,
    size: f32,
    color: Rgba,
) {
    match fallback(pen, text) {
        Some(pattern) => pen.write_in(Face::Named(&pattern), scene, text, at, align, size, color),
        None => pen.write(scene, text, at, align, size, color),
    }
}

/// `text` with the middle of its capitals at `c`.
fn label(scene: &mut Scene, pen: &mut Pen, text: &str, c: Point, size: f32, color: Rgba) {
    let lift = pen.capitals(0.0, size);
    write(
        scene,
        pen,
        text,
        Point::new(c.x, c.y - lift),
        Align::Middle,
        size,
        color,
    );
}

/// The icon named `class` by [`icon_name`], `side` square round `c`, with a
/// rim of `rim` round it where it lies on another; its first letter on a
/// tile where the theme has no such icon.
fn face(scene: &mut Scene, pen: &mut Pen, class: &str, c: Point, side: f32, rim: Option<Rgba>) {
    faded_face(scene, pen, class, c, side, rim, 1.0);
}

/// As [`face`], at `opacity`.
#[allow(clippy::too_many_arguments)]
fn faded_face(
    scene: &mut Scene,
    pen: &mut Pen,
    class: &str,
    c: Point,
    side: f32,
    rim: Option<Rgba>,
    opacity: f32,
) {
    let h = side / 2.0;
    let (p0, p1) = (Point::new(c.x - h, c.y - h), Point::new(c.x + h, c.y + h));
    let px = (side * pen.scale).round() as u32;
    // Nothing until the icon is read, not even its rim, which would show
    // as an empty square meanwhile.
    let icon = icons::icon(class, px);
    if matches!(icon, Icon::Coming) {
        return;
    }
    if let Some(rim) = rim {
        let w = (side * 0.1).max(1.0);
        let grown = [
            Point::new(p0.x - w, p0.y - w),
            Point::new(p1.x + w, p1.y + w),
        ];
        fill(scene, grown, side * 0.3 + w, rim.faded(opacity));
    }
    match icon {
        Icon::Ready(pixmap) => scene.push(Bitmap::new(pixmap, p0, pen.scale, opacity)),
        Icon::Coming => {}
        Icon::Missing => {
            let accent = pen.theme.primary;
            fill(scene, [p0, p1], side * 0.3, accent.faded(0.3 * opacity));
            let letter: String = class.chars().take(1).flat_map(char::to_uppercase).collect();
            label(scene, pen, &letter, c, side * 0.62, accent.faded(opacity));
        }
    }
}

impl Workspaces {
    pub fn new(settings: &config::WorkspacesSettings, size: f32, fit: Fit) -> Self {
        let mark = match settings.marks.as_str() {
            "dots" => match settings.dots.as_str() {
                "dots" => Mark::Dots,
                "named" => Mark::Named,
                "dashes" => Mark::Dashes,
                _ => Mark::Pill,
            },
            "apps" => match settings.apps.as_str() {
                "faces" => Mark::Faces,
                "map" => Mark::Map,
                "active" => Mark::Active,
                _ => Mark::Icons,
            },
            _ => match settings.names.as_str() {
                "plain" => Mark::Plain,
                "segments" => Mark::Segments,
                "pips" => Mark::Pips,
                _ => Mark::Tiles,
            },
        };
        Self {
            size,
            k: fit.scale(ACROSS),
            orientation: fit.orientation,
            mark,
            monitors: match settings.monitors.as_str() {
                "all" => Monitors::All,
                "grouped" => Monitors::Grouped,
                _ => Monitors::Own,
            },
            special: match settings.special.as_str() {
                "badge" => Special::Badge,
                "one" => Special::One,
                "stage" => Special::Stage,
                _ => Special::Chips,
            },
            tag: match settings.tag.as_str() {
                "apps" => Tag::Apps,
                "initial" => Tag::Initial,
                "name" => Tag::Name,
                _ => Tag::Icon,
            },
            empty: settings.empty,
            look: if settings.panel == "tiles" {
                Look::Tiles
            } else {
                Look::List
            },
            motion: match settings.motion.as_str() {
                "glide" => Motion::Glide,
                "none" => Motion::Still,
                _ => Motion::Stretch,
            },
            monitor: String::new(),
            glide: RefCell::new(Glide::default()),
            seen: Cell::new(0),
            wheel: Cell::new(0.0),
            opening: RefCell::new(Opening::default()),
        }
    }

    pub(crate) fn set_monitor(&mut self, name: &str) {
        self.monitor = name.into();
    }

    /// The part of a step the wheel has turned short of a whole one, for
    /// the shell's tests.
    #[cfg(test)]
    pub(crate) fn wheel(&self) -> f32 {
        self.wheel.get()
    }

    pub(crate) fn across(&self) -> f32 {
        ACROSS * self.k
    }

    fn vertical(&self) -> bool {
        self.orientation == Orientation::Vertical
    }

    // ── What shows ───────────────────────────────────────────────────────────

    fn view(&self, d: &Desktop) -> View {
        let mine = (d.monitors.iter())
            .find(|m| m.name == self.monitor)
            .or_else(|| d.focused())
            .or(d.monitors.first());
        let mine = mine.map(|m| m.name.clone()).unwrap_or_default();
        let focused = d.focused().map(|m| m.workspace);
        let order = |name: &str| (d.monitors.iter()).position(|m| m.name == name);
        let classes = |id: i64| {
            d.clients_on(id)
                .map(|c| icon_name(&c.class, c.pid))
                .collect()
        };
        let mut normal: Vec<_> = (d.workspaces.iter())
            .filter(|w| !w.special)
            .filter(|w| self.monitors != Monitors::Own || w.monitor == mine)
            .collect();
        normal.sort_by_key(|w| (order(&w.monitor), w.id));
        let ws: Vec<Ws> = (normal.iter())
            .map(|w| Ws {
                id: w.id,
                name: w.name.clone(),
                windows: w.windows,
                focused: focused == Some(w.id),
                shown: focused != Some(w.id) && d.monitors.iter().any(|m| m.workspace == w.id),
                cover: (d.monitors.iter())
                    .find(|m| m.workspace == w.id)
                    .and_then(|m| m.special.clone()),
                urgent: d.urgent(w.id),
                own: w.monitor == mine,
                classes: classes(w.id),
                monitor: w.monitor.clone(),
            })
            .collect();

        let showing: Vec<(&str, &str)> = (d.monitors.iter())
            .filter_map(|m| Some((m.special.as_deref()?, m.name.as_str())))
            .collect();
        let target = (showing.iter())
            .find(|(_, m)| *m == mine || self.monitors != Monitors::Own)
            .map(|(s, _)| *s);
        let mut opening = self.opening.borrow_mut();
        let now = Instant::now();
        let animated = matches!(self.special, Special::One | Special::Stage);
        opening.toward(target, now, self.motion == Motion::Still || !animated);
        let amount = opening.amount(now);
        let front_name = opening.shown.clone().filter(|_| amount > 0.0);
        drop(opening);
        let mut sp: Vec<Sp> = (d.workspaces.iter())
            .filter(|w| w.special)
            .map(|w| Sp {
                name: w.name.clone(),
                windows: w.windows,
                shown: showing.iter().any(|(s, _)| *s == w.name),
                urgent: d.urgent(w.id),
                classes: classes(w.id),
            })
            .filter(|s| {
                s.windows > 0 || s.shown || self.empty || front_name.as_ref() == Some(&s.name)
            })
            .collect();
        if self.empty {
            for name in &d.specials {
                if !sp.iter().any(|s| &s.name == name) {
                    sp.push(Sp {
                        name: name.clone(),
                        windows: 0,
                        shown: false,
                        urgent: false,
                        classes: Vec::new(),
                    });
                }
            }
        }
        sp.sort_by(|a, b| short(&a.name).cmp(short(&b.name)));
        let here = target.and_then(|t| sp.iter().position(|x| x.name == t));
        let front = (front_name.as_ref())
            .and_then(|n| sp.iter().position(|x| &x.name == n))
            .map(|i| (i, amount));

        let mut v = View {
            ws,
            sp,
            slots: Vec::new(),
            groups: Vec::new(),
            total: 0.0,
            here,
            front,
        };
        self.lay_out(&mut v);
        v
    }

    fn lay_out(&self, v: &mut View) {
        let mut x = 0.0;
        let mut slots: Vec<Slot> = Vec::new();
        let mut place = |slots: &mut Vec<Slot>, what: What, len: f32, gap: f32| {
            if !slots.is_empty() {
                x += gap;
            }
            slots.push(Slot { what, at: x, len });
            x += len;
        };
        let gap = self.gap();
        let mut last: Option<&str> = None;
        let mut groups: Vec<(String, bool, f32, f32)> = Vec::new();
        for (i, w) in v.ws.iter().enumerate() {
            let new_monitor = last.is_some_and(|l| l != w.monitor);
            match self.monitors {
                Monitors::All if new_monitor => place(&mut slots, What::Sep, 1.0, 8.0),
                Monitors::Grouped if last != Some(w.monitor.as_str()) => {
                    if let Some(g) = groups.last_mut() {
                        g.3 = slots.last().map_or(0.0, |s| s.at + s.len);
                    }
                    let g = groups.len();
                    place(&mut slots, What::Group(g), 14.0, 12.0);
                    let start = slots.last().map_or(0.0, |s| s.at);
                    groups.push((w.monitor.clone(), w.own, start, start));
                }
                _ => {}
            }
            let after_mark = matches!(slots.last(), Some(s) if matches!(s.what, What::Ws(_)));
            place(
                &mut slots,
                What::Ws(i),
                self.ws_len(w),
                if after_mark { gap } else { 6.0 },
            );
            last = Some(w.monitor.as_str());
        }
        if let Some(g) = groups.last_mut() {
            g.3 = slots.last().map_or(0.0, |s| s.at + s.len);
        }
        match self.special {
            Special::Chips if !v.sp.is_empty() => {
                place(&mut slots, What::Sep, 1.0, 9.0);
                for (i, s) in v.sp.iter().enumerate() {
                    let len = match self.tag {
                        Tag::Name => text_w(short(&s.name), 11.5) + 14.0,
                        Tag::Apps => (s.classes.len().clamp(1, 3) as f32 - 1.0) * 7.0 + 24.0,
                        _ => 24.0,
                    };
                    place(
                        &mut slots,
                        What::Chip(i),
                        len,
                        if i == 0 { 9.0 } else { 4.0 },
                    );
                }
            }
            Special::One if !v.sp.is_empty() => {
                place(&mut slots, What::Sep, 1.0, 9.0);
                let closed = 8.0 + 13.0 + 5.0 + text_w(&self.counted(v).to_string(), 11.0) + 8.0;
                let len = match v.front {
                    Some((h, amount)) => {
                        let open = 8.0 + 13.0 + 6.0 + text_w(short(&v.sp[h].name), 11.5) + 10.0;
                        lerp(closed, open, amount)
                    }
                    None => closed,
                };
                place(&mut slots, What::One, len, 9.0);
            }
            Special::Stage => {
                if let Some((h, amount)) = v.front {
                    let s = &v.sp[h];
                    let faces = s.classes.len().min(3) as f32;
                    let apps = if faces > 0.0 {
                        4.0 + 14.0 + (faces - 1.0) * 7.0
                    } else {
                        0.0
                    };
                    let len = 9.0 + 13.0 + 6.0 + text_w(short(&s.name), 11.5) + apps + 7.0;
                    place(&mut slots, What::Stage(h), len * amount, 10.0 * amount);
                }
            }
            _ => {}
        }
        v.total = slots.last().map_or(0.0, |s| s.at + s.len);
        v.slots = slots;
        v.groups = groups;
    }

    /// The special workspaces with windows, which the one chip counts.
    fn counted(&self, v: &View) -> usize {
        v.sp.iter().filter(|s| s.windows > 0).count()
    }

    fn gap(&self) -> f32 {
        match self.mark {
            Mark::Dots => 9.0,
            Mark::Pill => 7.0,
            Mark::Named => 6.0,
            Mark::Dashes => 5.0,
            Mark::Plain | Mark::Pips => 14.0,
            Mark::Tiles | Mark::Icons => 4.0,
            Mark::Segments => 0.0,
            Mark::Faces => 5.0,
            Mark::Map => 6.0,
            Mark::Active => 7.0,
        }
    }

    fn ws_len(&self, w: &Ws) -> f32 {
        let v = self.vertical();
        let faces = w.classes.len().min(4) as f32;
        match self.mark {
            Mark::Dots => 8.0,
            Mark::Pill if w.focused => 24.0,
            Mark::Pill => 7.0,
            Mark::Named => 22.0,
            Mark::Dashes if w.focused => 26.0,
            Mark::Dashes => 12.0,
            Mark::Plain if v => 18.0,
            Mark::Plain => text_w(&w.name, 13.5).max(8.0),
            Mark::Tiles if v => 24.0,
            Mark::Tiles => (text_w(&w.name, 12.0) + 12.0).max(24.0),
            Mark::Segments => {
                let base = if v {
                    24.0
                } else {
                    (text_w(&w.name, 12.0) + 14.0).max(26.0)
                };
                base + if w.focused { 4.0 } else { 0.0 }
            }
            Mark::Pips if v => 24.0,
            Mark::Pips => text_w(&w.name, 13.0).max(w.windows.min(5) as f32 * 5.0),
            Mark::Icons if v => 7.0 + 16.0 + faces * 18.0 + 3.0,
            Mark::Icons => {
                let icons = if faces > 0.0 {
                    4.0 + faces * 18.0 - 4.0
                } else {
                    0.0
                };
                7.0 + text_w(&w.name, 12.0) + icons + 7.0
            }
            Mark::Faces => 26.0,
            Mark::Map if v => 18.0,
            Mark::Map => 30.0,
            Mark::Active if w.focused => {
                let faces = w.classes.len().min(3) as f32;
                if v {
                    24.0 + faces * 16.0 + 6.0
                } else {
                    let apps = if faces > 0.0 {
                        5.0 + 14.0 + (faces - 1.0) * 6.0
                    } else {
                        0.0
                    };
                    8.0 + text_w(&w.name, 12.0) + apps + 5.0 + text_w("0", 10.5) + 9.0
                }
            }
            Mark::Active => 6.0,
        }
    }

    // ── The motion ───────────────────────────────────────────────────────────

    fn span(&self) -> Duration {
        match self.motion {
            Motion::Stretch => STRETCH,
            _ => GLIDE,
        }
    }

    /// Where the mark of the workspace in use is now, set on its way to
    /// `target` where that moved.
    fn glide_to(&self, target: Option<(f32, f32)>, now: Instant) -> Option<(f32, f32)> {
        let mut g = self.glide.borrow_mut();
        let Some(t) = target else {
            *g = Glide::default();
            return None;
        };
        match g.to {
            None => {
                *g = Glide {
                    from: t,
                    to: Some(t),
                    at: None,
                }
            }
            Some(to) if to != t => {
                let from = self.glide_at(&g, now);
                *g = Glide {
                    from,
                    to: Some(t),
                    at: Some(now),
                };
            }
            _ => {}
        }
        Some(self.glide_at(&g, now))
    }

    fn glide_at(&self, g: &Glide, now: Instant) -> (f32, f32) {
        let Some(to) = g.to else {
            return (0.0, 0.0);
        };
        let Some(at) = g.at else {
            return to;
        };
        let t = now.duration_since(at).as_secs_f32() / self.span().as_secs_f32();
        if t >= 1.0 || self.motion == Motion::Still {
            return to;
        }
        let from = g.from;
        match self.motion {
            Motion::Stretch => {
                // The edge ahead reaches over first, and the one behind
                // follows, as a drop of liquid moves.
                let (lead, trail) = (ease(t * 1.7), ease((t - 0.35) / 0.65));
                if to.0 >= from.0 {
                    (lerp(from.0, to.0, trail), lerp(from.1, to.1, lead))
                } else {
                    (lerp(from.0, to.0, lead), lerp(from.1, to.1, trail))
                }
            }
            _ => (lerp(from.0, to.0, ease(t)), lerp(from.1, to.1, ease(t))),
        }
    }

    // ── Drawing ──────────────────────────────────────────────────────────────

    /// How the workspace in use is lit, which glides from one to the next.
    fn lit(&self, gold: Rgba) -> Option<Lit> {
        let lit = |off, h, r, body, edge| Lit {
            off,
            h,
            r,
            body,
            edge,
        };
        let tint = |a: f32, e: f32| (Some(gold.faded(a)), Some(gold.faded(e)));
        Some(match self.mark {
            Mark::Dots => lit(0.0, 8.0, 4.0, Some(gold), None),
            Mark::Pill => lit(0.0, 7.0, 3.5, Some(gold), None),
            Mark::Named => lit(0.0, 22.0, 11.0, Some(gold), None),
            Mark::Dashes => lit(9.0, 3.0, 1.5, Some(gold), None),
            Mark::Plain => lit(11.0, 2.0, 1.0, Some(gold), None),
            Mark::Tiles => lit(0.0, 24.0, 7.0, tint(0.18, 0.6).0, tint(0.18, 0.6).1),
            Mark::Segments => lit(0.0, 22.0, 7.0, Some(gold), None),
            Mark::Pips => return None,
            Mark::Icons => lit(0.0, 22.0, 8.0, tint(0.14, 0.55).0, tint(0.14, 0.55).1),
            Mark::Faces => lit(0.0, 26.0, 8.0, tint(0.16, 0.6).0, tint(0.16, 0.6).1),
            Mark::Map => lit(0.0, 18.0, 4.0, None, Some(gold)),
            Mark::Active => lit(0.0, 24.0, 12.0, Some(gold.faded(0.16)), None),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_view(
        &self,
        scene: &mut Scene,
        center: Point,
        pen: &mut Pen,
        d: &Desktop,
        v: &View,
        now: Instant,
    ) {
        let g = Geo {
            c: center,
            k: self.k,
            start: -v.total / 2.0,
            vertical: self.vertical(),
        };
        let theme = pen.theme;
        let gold = theme.primary;
        let ink = theme.on_surface;
        let k = self.k;
        // While a special workspace stands in front, the workspaces fade.
        let staged = match (self.special, v.front) {
            (Special::Stage, Some((_, amount))) => amount,
            _ => 0.0,
        };
        let dim_all = lerp(1.0, 0.35, staged);

        // Behind the marks: this monitor's group, and the segments' capsule.
        for (_, own, a0, a1) in &v.groups {
            if *own {
                fill(
                    scene,
                    g.rect(a0 - 5.0, a1 + 4.0, 0.0, 28.0),
                    9.0 * k,
                    ink.alpha(0.05),
                );
            }
        }
        if self.mark == Mark::Segments {
            let mut run: Option<(f32, f32)> = None;
            let mut runs = Vec::new();
            for s in &v.slots {
                match s.what {
                    What::Ws(_) => {
                        run = Some(run.map_or((s.at, s.at + s.len), |(a, _)| (a, s.at + s.len)))
                    }
                    _ => runs.extend(run.take()),
                }
            }
            runs.extend(run);
            for (a0, a1) in runs {
                let color = ink.alpha(0.06 * dim_all);
                fill(scene, g.rect(a0 - 2.0, a1 + 2.0, 0.0, 26.0), 9.0 * k, color);
            }
        }

        // The mark of the workspace in use, on its way where it moves.
        let target = v.slots.iter().find_map(|s| match s.what {
            What::Ws(i) if v.ws[i].focused => Some((s.at, s.at + s.len)),
            _ => None,
        });
        let lit_at = self.glide_to(target, now).map(|(a0, a1)| {
            if self.mark == Mark::Plain {
                (a0 - 2.0, a1 + 2.0)
            } else {
                (a0, a1)
            }
        });
        let covered = target
            .and_then(|_| v.ws.iter().find(|w| w.focused))
            .is_some_and(|w| w.cover.is_some() && self.special != Special::Stage);
        if let (
            Some(Lit {
                off,
                h,
                r,
                body,
                edge,
            }),
            Some((a0, a1)),
        ) = (self.lit(gold), lit_at)
        {
            let rect = g.rect(a0, a1, off, h);
            let dim = dim_all;
            match (covered, body) {
                // Under a special workspace, only its outline.
                (true, _) => ring(scene, rect, r * k, 1.5, gold.faded(0.75 * dim)),
                (false, Some(b)) => fill(scene, rect, r * k, b.faded(dim)),
                _ => {}
            }
            if let Some(e) = edge.filter(|_| !covered) {
                ring(scene, rect, r * k, 1.5, e.faded(dim));
            }
        }
        let lit_shade = if covered { Shade::Ringed } else { Shade::Lit };

        for s in &v.slots {
            let (a0, a1) = (s.at, s.at + s.len);
            let mid = (a0 + a1) / 2.0;
            match s.what {
                What::Ws(i) => {
                    let w = &v.ws[i];
                    let dim = dim_all * if w.own { 1.0 } else { 0.4 };
                    let draw = |scene: &mut Scene, pen: &mut Pen, shade| {
                        self.draw_ws(scene, pen, &g, d, w, (a0, a1), dim, shade);
                    };
                    match lit_at {
                        Some((l0, l1)) if l0 <= a0 && l1 >= a1 => draw(scene, pen, lit_shade),
                        Some((l0, l1)) if l0 < a1 && l1 > a0 => {
                            // The moving mark crosses the slot: each part in
                            // the look of what covers it, cut at the mark's
                            // edges rather than drawn over one another, as
                            // the lit look over the own one would show the
                            // own one at the glyphs' antialiased edges. The
                            // two windows' coverages sum to one across a cut.
                            let outer = scene.set_window(None);
                            let parts = [
                                (-FAR, l0, Shade::Own),
                                (l0, l1, lit_shade),
                                (l1, FAR, Shade::Own),
                            ];
                            for (b0, b1, shade) in parts {
                                if b1 <= a0 || b0 >= a1 {
                                    continue;
                                }
                                let part = Window::new(g.rect(b0, b1, 0.0, FAR));
                                scene.set_window(Some(outer.map_or(part, |o| part.within(o))));
                                draw(scene, pen, shade);
                            }
                            scene.set_window(outer);
                        }
                        _ => draw(scene, pen, Shade::Own),
                    }
                    if w.urgent {
                        scene.push(Circle {
                            center: g.p(a1, -9.0),
                            r: 2.6 * k,
                            color: Rgba::from_hex(ORANGE, dim),
                        });
                    }
                    if let (Special::Badge, Some(name)) = (self.special, &w.cover) {
                        let c = g.p(a1 + 1.0, -9.0);
                        scene.push(Circle {
                            center: c,
                            r: 8.0 * k,
                            color: theme.surface,
                        });
                        scene.push(Circle {
                            center: c,
                            r: 6.8 * k,
                            color: Rgba::from_hex(ORANGE, 1.0),
                        });
                        pen.icon(scene, picture_of(name), c, 8.5 * k, theme.surface);
                    }
                }
                What::Sep => {
                    fill(scene, g.rect(a0, a1, 0.0, 16.0), 0.0, ink.alpha(0.14));
                }
                What::Group(gi) => {
                    let (_, own, _, _) = &v.groups[gi];
                    let focused = d.focused().map(|m| &m.name) == Some(&v.groups[gi].0);
                    let color = if focused {
                        gold
                    } else {
                        ink.alpha(if *own { 0.8 } else { 0.4 })
                    };
                    pen.icon(scene, Symbol::Display, g.p(mid, 0.0), 13.0 * k, color);
                }
                What::Chip(i) => self.draw_chip(scene, pen, &g, &v.sp[i], (a0, a1)),
                What::One => {
                    // From the count to the name: the chip widens as its
                    // tint turns orange, the count fading out first and
                    // the name in once there is room for it.
                    let rect = g.rect(a0, a1, 0.0, 24.0);
                    let orange = Rgba::from_hex(ORANGE, 1.0);
                    let at = g.p(a0 + 8.0 + 6.5, 0.0);
                    let amount = v.front.map_or(0.0, |(_, a)| a);
                    let (closed, open) = (1.0 - amount, amount);
                    fill(scene, rect, 12.0 * k, ink.alpha(0.06 * closed));
                    fill(scene, rect, 12.0 * k, orange.faded(0.18 * open));
                    if open > 0.0 {
                        ring(scene, rect, 12.0 * k, 1.5, orange.faded(0.7 * open));
                    }
                    let fade_out = (1.0 - amount * 4.0).clamp(0.0, 1.0);
                    if fade_out > 0.0 {
                        let color = ink.alpha(0.75 * fade_out);
                        pen.icon(scene, Symbol::Layers, at, 13.0 * k, color);
                        let n = self.counted(v).to_string();
                        let c = g.p(a0 + 8.0 + 13.0 + 5.0 + text_w(&n, 11.0) / 2.0, 0.0);
                        label(scene, pen, &n, c, 11.0 * k, color);
                    }
                    let fade_in = ((amount - 0.25) / 0.45).clamp(0.0, 1.0);
                    if let Some((h, _)) = v.front.filter(|_| fade_in > 0.0) {
                        let s = &v.sp[h];
                        let light = Rgba::from_hex(0xf0a77a, fade_in);
                        // The name shows as far as the chip has grown,
                        // fading out at its end, rather than past it.
                        let before = scene.set_window(Some(Window {
                            rect,
                            fade: [0.0, 0.0, 10.0 * k, 0.0],
                        }));
                        pen.icon(scene, picture_of(&s.name), at, 13.0 * k, light);
                        let text = short(&s.name);
                        let tw = text_w(text, 11.5);
                        let c = g.p(a0 + 8.0 + 13.0 + 6.0 + tw / 2.0, 0.0);
                        label(scene, pen, text, c, 11.5 * k, light);
                        scene.set_window(before);
                    }
                }
                What::Stage(h) => {
                    // It grows out from the workspaces as they step back,
                    // and what it holds shows once it is nearly open.
                    let s = &v.sp[h];
                    let amount = v.front.map_or(1.0, |(_, a)| a);
                    if amount <= 0.0 {
                        continue;
                    }
                    let rect = g.rect(a0, a1, 0.0, 26.0 * lerp(0.6, 1.0, amount));
                    let orange = Rgba::from_hex(ORANGE, 1.0);
                    fill(scene, rect, 13.0 * k, orange.faded(0.2 * amount));
                    let inside = ((amount - 0.2) / 0.5).clamp(0.0, 1.0);
                    if inside <= 0.0 {
                        continue;
                    }
                    let light = Rgba::from_hex(0xf0a77a, inside);
                    let before = scene.set_window(Some(Window {
                        rect,
                        fade: [0.0, 0.0, 10.0 * k, 0.0],
                    }));
                    let at = g.p(a0 + 9.0 + 6.5, 0.0);
                    pen.icon(scene, picture_of(&s.name), at, 13.0 * k, light);
                    let text = short(&s.name);
                    let tw = text_w(text, 11.5);
                    let x = a0 + 9.0 + 13.0 + 6.0;
                    label(scene, pen, text, g.p(x + tw / 2.0, 0.0), 11.5 * k, light);
                    let rim = Some(theme.surface);
                    for (j, class) in s.classes.iter().take(3).enumerate() {
                        let c = g.p(x + tw + 4.0 + 7.0 + j as f32 * 7.0, 0.0);
                        let rim = (j > 0).then_some(rim).flatten();
                        faded_face(scene, pen, class, c, 14.0 * k, rim, inside);
                    }
                    scene.set_window(before);
                }
            }
        }
    }

    /// The workspaces as the bar's strip shows them, round `center`, at
    /// `fade`: a dot in the middle of each one's slot, in the accent for
    /// the one in view on this monitor, fainter for another monitor's, and
    /// in orange for one that asks for attention. The special ones are left
    /// out, as the strip is no place to open them from. The dots' sizes are
    /// tonish's pixels rather than the widget's, as the strip's thickness
    /// doesn't follow the bar's.
    pub(crate) fn draw_strip(&self, scene: &mut Scene, center: Point, fade: f32, pen: &mut Pen) {
        self.seen.set(hyprland::generation());
        let Some(d) = hyprland::desktop() else {
            return;
        };
        let v = self.view(&d);
        let g = Geo {
            c: center,
            k: self.k,
            start: -v.total / 2.0,
            vertical: self.vertical(),
        };
        let theme = pen.theme;
        for s in &v.slots {
            let What::Ws(i) = s.what else {
                continue;
            };
            let w = &v.ws[i];
            let in_view = w.own && (w.focused || w.shown);
            let dim = if w.own { 1.0 } else { 0.4 };
            let (r, color) = if w.urgent {
                (1.5, Rgba::from_hex(ORANGE, dim))
            } else if in_view {
                (2.0, theme.primary)
            } else {
                (1.5, theme.on_surface.alpha(0.42 * dim))
            };
            scene.push(Circle {
                center: g.p(s.at + s.len / 2.0, 0.0),
                r,
                color: color.faded(fade),
            });
        }
    }

    /// Workspace `w` in its slot from `a0` to `a1`, in `shade`. The lit
    /// shades leave out the mark of the workspace in use, drawn already.
    #[allow(clippy::too_many_arguments)]
    fn draw_ws(
        &self,
        scene: &mut Scene,
        pen: &mut Pen,
        g: &Geo,
        d: &Desktop,
        w: &Ws,
        (a0, a1): (f32, f32),
        dim: f32,
        shade: Shade,
    ) {
        let theme = pen.theme;
        let lit = shade != Shade::Own;
        let (gold, ink, dark) = (theme.primary, theme.on_surface, theme.surface);
        let k = self.k;
        let mid = (a0 + a1) / 2.0;
        let a = |x: f32| x * dim;
        // The text's colour: on the gold, the surface's; lit, or for one
        // another monitor shows, gold; then by its windows.
        let text_color = |gold_fill: bool| {
            if gold_fill && shade == Shade::Lit {
                dark.faded(dim)
            } else if lit {
                gold.faded(dim)
            } else if w.shown {
                gold.faded(0.85 * dim)
            } else if w.windows > 0 {
                ink.alpha(a(0.88))
            } else {
                ink.alpha(a(0.35))
            }
        };
        let shown_ring = |scene: &mut Scene, rect, r: f32| {
            if w.shown {
                ring(scene, rect, r * k, 1.5, gold.faded(0.75 * dim));
            }
        };
        match self.mark {
            Mark::Dots | Mark::Pill => {
                let h = if self.mark == Mark::Dots { 8.0 } else { 7.0 };
                let rect = g.rect(a0, a1, 0.0, h);
                if lit {
                } else if w.shown {
                    shown_ring(scene, rect, h / 2.0);
                } else if w.windows > 0 {
                    fill(scene, rect, h / 2.0 * k, ink.alpha(a(0.6)));
                } else if self.mark == Mark::Dots {
                    ring(scene, rect, 4.0 * k, 1.5, ink.alpha(a(0.35)));
                } else {
                    fill(scene, rect, h / 2.0 * k, ink.alpha(a(0.22)));
                }
            }
            Mark::Dashes => {
                let rect = g.rect(a0, a1, 9.0, 3.0);
                if !lit {
                    let color = if w.shown {
                        gold.faded(0.5 * dim)
                    } else if w.windows > 0 {
                        ink.alpha(a(0.55))
                    } else {
                        ink.alpha(a(0.18))
                    };
                    fill(scene, rect, 1.5 * k, color);
                }
            }
            Mark::Named => {
                let rect = g.rect(a0, a1, 0.0, 22.0);
                if w.shown {
                    shown_ring(scene, rect, 11.0);
                } else if !lit && w.windows > 0 {
                    ring(scene, rect, 11.0 * k, 1.0, ink.alpha(a(0.25)));
                }
                label(
                    scene,
                    pen,
                    &w.name,
                    g.p(mid, 0.0),
                    11.0 * k,
                    text_color(true),
                );
            }
            Mark::Plain => {
                label(
                    scene,
                    pen,
                    &w.name,
                    g.p(mid, 0.0),
                    13.5 * k,
                    text_color(false),
                );
            }
            Mark::Tiles => {
                let rect = g.rect(a0, a1, 0.0, 24.0);
                if w.shown {
                    shown_ring(scene, rect, 7.0);
                } else if !lit && w.windows > 0 {
                    fill(scene, rect, 7.0 * k, ink.alpha(a(0.06)));
                }
                label(
                    scene,
                    pen,
                    &w.name,
                    g.p(mid, 0.0),
                    12.0 * k,
                    text_color(false),
                );
            }
            Mark::Segments => {
                if w.shown {
                    shown_ring(scene, g.rect(a0, a1, 0.0, 22.0), 7.0);
                }
                label(
                    scene,
                    pen,
                    &w.name,
                    g.p(mid, 0.0),
                    12.0 * k,
                    text_color(true),
                );
            }
            Mark::Pips => {
                let color = text_color(false);
                label(scene, pen, &w.name, g.p(mid, -3.0), 13.0 * k, color);
                let n = w.windows.min(5) as f32;
                for j in 0..n as usize {
                    let along = mid + (j as f32 - (n - 1.0) / 2.0) * 5.0;
                    scene.push(Circle {
                        center: g.p(along, 9.0),
                        r: 1.5 * k,
                        color: if lit || w.shown {
                            color
                        } else {
                            ink.alpha(a(0.6))
                        },
                    });
                }
            }
            Mark::Icons => {
                let rect = g.rect(a0, a1, 0.0, 22.0);
                shown_ring(scene, rect, 8.0);
                let (name_at, mut x) = if self.vertical() {
                    (a0 + 7.0 + 8.0, a0 + 7.0 + 16.0 + 2.0)
                } else {
                    let tw = text_w(&w.name, 12.0);
                    (a0 + 7.0 + tw / 2.0, a0 + 7.0 + tw + 4.0)
                };
                label(
                    scene,
                    pen,
                    &w.name,
                    g.p(name_at, 0.0),
                    12.0 * k,
                    text_color(false),
                );
                for class in w.classes.iter().take(4) {
                    face(scene, pen, class, g.p(x + 7.0, 0.0), 14.0 * k, None);
                    x += 18.0;
                }
            }
            Mark::Faces => {
                let rect = g.rect(a0, a1, 0.0, 26.0);
                if w.shown {
                    shown_ring(scene, rect, 8.0);
                } else if !lit {
                    let bg = if w.windows > 0 { 0.05 } else { 0.03 };
                    fill(scene, rect, 8.0 * k, ink.alpha(a(bg)));
                }
                let n = w.classes.len().min(3);
                if n == 0 {
                    label(
                        scene,
                        pen,
                        &w.name,
                        g.p(mid, 0.0),
                        11.0 * k,
                        text_color(false),
                    );
                }
                let side = if n == 1 { 16.0 } else { 14.0 };
                let rim = dark.faded(dim);
                for (j, class) in w.classes.iter().take(3).enumerate() {
                    let o = (j as f32 - (n as f32 - 1.0) / 2.0) * 4.0;
                    let c = g.p(mid + o, o);
                    face(scene, pen, class, c, side * k, (j > 0).then_some(rim));
                }
            }
            Mark::Map => {
                let rect = g.rect(a0, a1, 0.0, if self.vertical() { 24.0 } else { 18.0 });
                if w.shown {
                    shown_ring(scene, rect, 4.0);
                } else if !lit {
                    let edge = if w.windows > 0 { 0.3 } else { 0.18 };
                    ring(scene, rect, 4.0 * k, 1.0, ink.alpha(a(edge)));
                }
                self.draw_map(scene, d, w, rect, (gold, ink), dim, lit);
            }
            Mark::Active => {
                if !lit {
                    let rect = g.rect(a0, a1, 0.0, 6.0);
                    if w.shown {
                        shown_ring(scene, rect, 3.0);
                    } else {
                        let alpha = if w.windows > 0 { 0.6 } else { 0.22 };
                        fill(scene, rect, 3.0 * k, ink.alpha(a(alpha)));
                    }
                    return;
                }
                let faces = w.classes.len().min(3);
                if self.vertical() {
                    label(scene, pen, &w.name, g.p(a0 + 12.0, 0.0), 12.0 * k, gold);
                    for (j, class) in w.classes.iter().take(3).enumerate() {
                        let c = g.p(a0 + 24.0 + 8.0 + j as f32 * 16.0, 0.0);
                        face(scene, pen, class, c, 14.0 * k, None);
                    }
                    return;
                }
                let tw = text_w(&w.name, 12.0);
                label(
                    scene,
                    pen,
                    &w.name,
                    g.p(a0 + 8.0 + tw / 2.0, 0.0),
                    12.0 * k,
                    gold,
                );
                let mut x = a0 + 8.0 + tw + 5.0;
                let rim = Some(dark);
                for (j, class) in w.classes.iter().take(3).enumerate() {
                    face(
                        scene,
                        pen,
                        class,
                        g.p(x + 7.0, 0.0),
                        14.0 * k,
                        (j > 0).then_some(rim).flatten(),
                    );
                    x += 6.0;
                }
                if faces > 0 {
                    x += 8.0 + 5.0;
                }
                let n = w.windows.to_string();
                let c = g.p(x + text_w(&n, 10.5) / 2.0, 0.0);
                label(scene, pen, &n, c, 10.5 * k, ink.alpha(0.7));
            }
        }
    }

    /// The windows on `w`, small, as they lie on its monitor, in `rect`, in
    /// the accent where `lit`.
    #[allow(clippy::too_many_arguments)]
    fn draw_map(
        &self,
        scene: &mut Scene,
        d: &Desktop,
        w: &Ws,
        [p0, p1]: [Point; 2],
        (gold, ink): (Rgba, Rgba),
        dim: f32,
        lit: bool,
    ) {
        let Some(m) = d.monitors.iter().find(|m| m.name == w.monitor) else {
            return;
        };
        let inset = 2.0 * self.k;
        let (x0, y0) = (p0.x + inset, p0.y + inset);
        let (iw, ih) = (
            (p1.x - p0.x - 2.0 * inset).max(1.0),
            (p1.y - p0.y - 2.0 * inset).max(1.0),
        );
        let mut clients: Vec<_> = d.clients_on(w.id).collect();
        clients.sort_by_key(|c| c.floating);
        for (j, c) in clients.iter().enumerate() {
            let fx = ((c.at.0 - m.x) / m.width).clamp(0.0, 1.0);
            let fy = ((c.at.1 - m.y) / m.height).clamp(0.0, 1.0);
            let fw = (c.size.0 / m.width).clamp(0.0, 1.0 - fx);
            let fh = (c.size.1 / m.height).clamp(0.0, 1.0 - fy);
            if fw <= 0.0 || fh <= 0.0 {
                continue;
            }
            let gap = 0.6 * self.k;
            let q0 = Point::new(x0 + fx * iw + gap, y0 + fy * ih + gap);
            let q1 = Point::new(x0 + (fx + fw) * iw - gap, y0 + (fy + fh) * ih - gap);
            let color = if lit {
                gold.faded(if j == 0 { 1.0 } else { 0.55 } * dim)
            } else {
                ink.alpha(0.5 * dim)
            };
            fill(scene, [q0, q1], 1.5 * self.k, color);
        }
    }

    /// A special workspace's chip after the workspaces, marked by its tag.
    fn draw_chip(&self, scene: &mut Scene, pen: &mut Pen, g: &Geo, s: &Sp, (a0, a1): (f32, f32)) {
        let theme = pen.theme;
        let (ink, dark) = (theme.on_surface, theme.surface);
        let orange = Rgba::from_hex(ORANGE, 1.0);
        let light = Rgba::from_hex(0xf0a77a, 1.0);
        let k = self.k;
        let mid = (a0 + a1) / 2.0;
        let rect = g.rect(a0, a1, 0.0, 24.0);
        let has = s.windows > 0;
        let tinted = s.shown && !matches!(self.tag, Tag::Initial | Tag::Name);
        if tinted {
            fill(scene, rect, 7.0 * k, orange.faded(0.18));
            ring(scene, rect, 7.0 * k, 1.5, orange.faded(0.7));
        }
        let color = if s.shown {
            light
        } else if has {
            ink.alpha(0.75)
        } else {
            ink.alpha(0.28)
        };
        match self.tag {
            Tag::Icon => pen.icon(scene, picture_of(&s.name), g.p(mid, 0.0), 14.0 * k, color),
            Tag::Apps => {
                if s.classes.is_empty() {
                    ring(
                        scene,
                        g.square(mid, 0.0, 20.0),
                        6.0 * k,
                        1.0,
                        ink.alpha(0.25),
                    );
                }
                let n = s.classes.len().min(3) as f32;
                let rim = dark;
                for (j, class) in s.classes.iter().take(3).enumerate() {
                    let c = g.p(mid + (j as f32 - (n - 1.0) / 2.0) * 7.0, 0.0);
                    face(scene, pen, class, c, 15.0 * k, (j > 0).then_some(rim));
                }
            }
            Tag::Initial => {
                let first: String = short(&s.name).chars().take(1).collect();
                let (text, color) = if s.shown {
                    fill(scene, rect, 7.0 * k, orange);
                    (first.to_uppercase(), dark)
                } else if has {
                    fill(scene, rect, 7.0 * k, ink.alpha(0.06));
                    (first.to_uppercase(), ink.alpha(0.85))
                } else {
                    (first.to_lowercase(), ink.alpha(0.28))
                };
                label(scene, pen, &text, g.p(mid, 0.0), 11.5 * k, color);
            }
            Tag::Name => {
                label(scene, pen, short(&s.name), g.p(mid, 0.0), 11.5 * k, color);
                if s.shown {
                    fill(scene, g.rect(a0 + 7.0, a1 - 7.0, 9.0, 2.0), k, orange);
                }
            }
        }
        // A dot for windows on it, where nothing else tells.
        if has && !s.shown && matches!(self.tag, Tag::Icon | Tag::Initial) {
            scene.push(Circle {
                center: g.p(a1 - 4.0, 7.5),
                r: 2.0 * k,
                color: ink.alpha(0.7),
            });
        }
        if s.urgent {
            let c = g.p(a1 - 2.0, -10.0);
            scene.push(Circle {
                center: c,
                r: 4.6 * k,
                color: dark,
            });
            scene.push(Circle {
                center: c,
                r: 3.4 * k,
                color: orange,
            });
        }
    }

    // ── Moving between them ──────────────────────────────────────────────────

    /// What lies at `along` from the widget's middle.
    fn at(&self, v: &View, along: f32) -> Option<What> {
        let x = along / self.k + v.total / 2.0;
        let slack = (self.gap() / 2.0).max(2.0);
        (v.slots.iter())
            .find(|s| x >= s.at - slack && x <= s.at + s.len + slack)
            .map(|s| s.what)
    }
}

impl Widget for Workspaces {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        let Some(d) = hyprland::desktop() else {
            return 0.0;
        };
        let v = self.view(&d);
        if v.slots.is_empty() {
            return 0.0;
        }
        (v.total + 2.0 * ROOM) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        self.seen.set(hyprland::generation());
        let Some(d) = hyprland::desktop() else {
            return;
        };
        let v = self.view(&d);
        self.draw_view(scene, center, pen, &d, &v, Instant::now());
    }

    fn show(&self, _now: &Zoned) -> String {
        let Some(d) = hyprland::desktop() else {
            return "no Hyprland".into();
        };
        let v = self.view(&d);
        let mut words: Vec<String> = (v.ws.iter())
            .map(|w| {
                if w.focused {
                    format!("[{}]", w.name)
                } else {
                    w.name.clone()
                }
            })
            .collect();
        for s in &v.sp {
            let name = short(&s.name);
            words.push(if s.shown {
                format!("({name})")
            } else {
                name.into()
            });
        }
        words.join(" ")
    }

    fn panel_size(&self) -> (f32, f32) {
        self.panel_size_now()
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.draw_panel_now(scene, rect, fade, pointer, pen);
    }

    fn press_panel(&self, at: Point, rect: [Point; 2], button: Button) -> Pressed {
        if button != Button::Left {
            return Pressed::Nothing;
        }
        self.press_panel_at(at, rect)
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        self.target_at(at, rect).is_some()
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    /// A frame at a time while the mark of the workspace in use moves or a
    /// special workspace opens, and one as soon as the desktop changed,
    /// which may set either moving.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        if self.motion == Motion::Still {
            return None;
        }
        if hyprland::generation() != self.seen.get() || self.opening.borrow().moving() {
            return Some(FRAME);
        }
        let g = self.glide.borrow();
        g.at.filter(|at| at.elapsed() < self.span()).map(|_| FRAME)
    }

    /// A click goes to the workspace under it, or shows or hides the
    /// special one; on the one chip, it hides the one that shows, or opens
    /// the panel to pick one from while none does. A middle click opens the
    /// panel anywhere on it.
    fn press_bar(&self, along: f32, button: Button) -> BarPress {
        match button {
            Button::Middle => return BarPress::Panel,
            Button::Left => {}
            _ => return BarPress::Usual,
        }
        let Some(d) = hyprland::desktop() else {
            return BarPress::Usual;
        };
        let v = self.view(&d);
        match self.at(&v, along) {
            Some(What::Ws(i)) => {
                hyprland::go(v.ws[i].id);
                BarPress::Done
            }
            Some(What::Chip(i) | What::Stage(i)) => {
                hyprland::toggle_special(&v.sp[i].name);
                BarPress::Done
            }
            Some(What::One) => match v.here {
                Some(h) => {
                    hyprland::toggle_special(&v.sp[h].name);
                    BarPress::Done
                }
                None => BarPress::Panel,
            },
            _ => BarPress::Usual,
        }
    }

    /// Steps through this monitor's workspaces, down for the next.
    fn scroll(&self, steps: f32) {
        // A touchpad scrolls in fractions of a step.
        let total = self.wheel.get() + steps;
        let whole = total.trunc();
        self.wheel.set(total - whole);
        if whole == 0.0 {
            return;
        }
        let Some(d) = hyprland::desktop() else {
            return;
        };
        let v = self.view(&d);
        let own: Vec<&Ws> = v.ws.iter().filter(|w| w.own).collect();
        let Some(i) = own.iter().position(|w| w.focused || w.shown) else {
            return;
        };
        let j = (i as i64 + whole as i64).clamp(0, own.len() as i64 - 1) as usize;
        if j != i {
            hyprland::go(own[j].id);
        }
    }
}
