//! The operating system's logo on the bar, and its panel, which tells of the
//! user, the system and its hardware, as a fetch program would, under a band
//! as the other panels have it.
//!
//! The logo is the icon os-release names, from the icon theme, so that every
//! distribution brings its own, drawn in its colour or one of the scheme's
//! by its shape, or in its own colours. What the panel tells is read from
//! `/etc`, `/proc` and `/sys` at most every few seconds while it shows, and
//! the GPU's name, where nothing else names it, from the About area's
//! figures, which the shell keeps up while the panel shows as it does while
//! the area shows.

mod boots;
mod face;
mod info;

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Bitmap, Circle, Pixmap, Point, Rgba, RoundedRect, Scene, Shape};

use super::graph::{self, Graph, Series, Under};
use super::hover::{Mark, Tone};
use super::sheet::{self, PAD, PairValue, SPACE, Sheet};
use super::{Align, Card, Fit, Line, Pen, Widget};
use crate::about;
use crate::config;
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::icons::{self, Icon};
use crate::sync::lock;
use crate::theme::Theme;
use crate::units::Span;
use info::{Fact, Info, os_release};

pub(crate) use info::monitor_row;

pub const NAME: &str = "os";

/// The room on either side of the logo along the bar, at the shipped size.
const ROOM: f32 = 6.0;
const WIDTH: f32 = sheet::PAIR_WIDTH;
/// The facts the band shows as its figures; the system's tile has the
/// rest, two to a line, in as many lines as `SYSTEM_LINES`.
const BAND_FACTS: [&str; 2] = ["Uptime", "Packages"];
const SYSTEM_LINES: usize = 3;
/// The user's tile under the band: how high it is, and how far across the
/// picture on it is.
const USER: f32 = 66.0;
const FACE: f32 = 40.0;
/// How far across the picture is under the pointer, and the lines of the
/// user's tile down it: the name's, the account's and the groups'.
const FACE_LARGE: f32 = 128.0;
const USER_LINES: [f32; 3] = [23.0, 40.0, 55.0];
/// The groups a desktop's accounts are in as a matter of course, for a
/// device each, which the user's tile leaves out: what is left says what
/// this user may do that another may not.
const USUAL_GROUPS: [&str; 11] = [
    "users", "audio", "video", "storage", "power", "input", "optical", "lp", "scanner", "network",
    "render",
];
/// The groups that administer the system, and those whose service does as
/// root what its members ask, each in a colour of their own on the tile.
const ADMIN_GROUPS: [&str; 4] = ["wheel", "sudo", "adm", "root"];
const SERVICE_GROUPS: [&str; 6] = ["docker", "libvirt", "kvm", "lxd", "incus", "vboxusers"];
/// A group's chip on the user's tile: how high it is, the room beside its
/// name in it, and the room between two.
const CHIP: (f32, f32, f32) = (15.0, 6.0, 5.0);
/// How much higher a line of the system's tile is where a fact on it has a
/// note, which stands under the fact's value on a line of its own: beside
/// it, `Wayland + XWayland` is cut short in half the tile's width.
const NOTE: f32 = 13.0;
/// A tile of rows: where its first row's line is on it, how far apart the
/// rows are, and the room under the last; and the room under the last
/// tile, as the sound's panel has it.
const FIRST: f32 = 40.0;
const ROW: f32 = 24.0;
const UNDER: f32 = 18.0;
const FOOT: f32 = 16.0;
/// The rows on the hardware's tile before the monitors', which have a row
/// each.
const HARDWARE_ROWS: usize = 4;
/// The boots' statistics, 170 high, in the middle of the tile that takes
/// the place of the system's and the hardware's: its name's line; its
/// graph's frame, which leaves the room under it for the days' letters and
/// the line under them; and its three figures' values and what they are,
/// under them, with the rules between them from and to.
const STATS: f32 = 170.0;
const STATS_NAME: f32 = 15.0;
const CHART: (f32, f32) = (25.0, 72.0);
const FIGURES: (f32, f32) = (122.0, 140.0);
const RULES: (f32, f32) = (108.0, 150.0);
/// The scale of the boots' graph, the hours of a day.
const HOURS: [(f32, &str); 3] = [(0.0, "0"), (0.5, "12h"), (1.0, "24h")];
/// How long the boots' statistics stay once the pointer has left the
/// uptime and them, for it to cross the gap between the two.
const GRACE: Duration = Duration::from_millis(250);
/// How long the pointer rests on the uptime before the statistics come up,
/// so that one on its way across the band to the button that closes the
/// panel brings up nothing.
const DWELL: Duration = Duration::from_millis(300);
/// How long the statistics take to come up in the tiles' place and to go
/// again, and how far below their place they start, at the shipped size.
const TURN: Duration = Duration::from_millis(220);
const RISE: f32 = 12.0;
/// How long what the panel tells is kept before it is read again: its
/// figures change by the minute, and counting the packages reads a folder
/// of thousands.
const FRESH: Duration = Duration::from_secs(5);
/// How soon the bar is drawn again while the logo is on its way from the
/// icons' thread, whose nudge draws only the launcher's list again.
const COMING: Duration = Duration::from_millis(100);

/// Each monitor's row on the panel, as the shell last knew its monitors,
/// for the panel's size before it opens, which the About area's figures
/// tell only once it shows.
static MONITORS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// The monitors the panel lists, each as [`monitor_row`] has it.
pub(crate) fn set_monitors(rows: Vec<(String, String)>) {
    *lock(&MONITORS) = rows;
}

fn monitors() -> Vec<(String, String)> {
    lock(&MONITORS).clone()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Os {
    /// The icon's name, from the settings or os-release.
    logo: String,
    /// The icons' box, which the logo fills on the bar.
    side: f32,
    /// As `os.color` has it, and the look's colour, which goes over it
    /// where it is one of its own.
    color: String,
    look: config::Paint,
    /// How the system calls itself, for messages.
    system: String,
    /// The distribution's colour, which "distro" draws in.
    distro: Option<Rgba>,
    /// The bar's text size, which the panel grows with.
    size: f32,
    /// What fitting the bar scales the logo by, and its length along it.
    k: f32,
    length: f32,
    /// The last logos drawn tinted, each from the pixmap the icons' thread
    /// drew, which only a new pixmap or colour draws again: at most one on
    /// the bar and one on the panel.
    tinted: RefCell<Vec<Tinted>>,
    waiting: Cell<bool>,
    /// Whether the boots' statistics show, and until when they stay once
    /// the pointer has left the uptime and them.
    stats: Cell<bool>,
    stats_until: Cell<Option<Instant>>,
    /// Since when the pointer has rested on the uptime, for [`DWELL`].
    rested: Cell<Option<Instant>>,
    /// How far the statistics are up, from 0, the tiles alone, to 1, and
    /// when the panel last drew them on their way.
    up: Cell<f32>,
    stepped: Cell<Option<Instant>>,
    info: RefCell<Option<(Instant, Box<Info>)>>,
}

#[derive(Clone, Debug, PartialEq)]
struct Tinted {
    from: Arc<Pixmap>,
    color: Rgba,
    pixmap: Arc<Pixmap>,
}

impl Os {
    pub fn new(settings: &config::Os, symbols: &Symbols, size: f32, fit: Fit) -> Self {
        let release = os_release(Path::new("/"));
        let logo = match settings.logo.trim() {
            "" => release.logo.clone(),
            name => name.to_owned(),
        };
        let side = symbols.side;
        let k = fit.scale(side.max(size * super::LINE));
        Self {
            logo,
            color: settings.color.clone(),
            look: settings.look.color,
            system: release.name,
            distro: release.color,
            size,
            k,
            length: (side + 2.0 * ROOM) * k,
            side,
            tinted: RefCell::default(),
            waiting: Cell::new(false),
            stats: Cell::new(false),
            stats_until: Cell::new(None),
            rested: Cell::new(None),
            up: Cell::new(0.0),
            stepped: Cell::new(None),
            info: RefCell::default(),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side * self.k
    }

    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// The logo `px` physical pixels square, in the colour the settings
    /// give it in scheme `t`, or none while it is on its way or missing.
    fn picture(&self, px: u32, t: &Theme) -> Option<Arc<Pixmap>> {
        let from = match icons::icon(&self.logo, px) {
            Icon::Ready(p) => p,
            Icon::Coming => {
                self.waiting.set(true);
                return None;
            }
            Icon::Missing => return None,
        };
        let Some(color) = self.tint(t) else {
            return Some(from);
        };
        let mut tinted = self.tinted.borrow_mut();
        if let Some(t) = (tinted.iter()).find(|t| Arc::ptr_eq(&t.from, &from) && t.color == color) {
            return Some(t.pixmap.clone());
        }
        let pixmap = tint(&from, color);
        if tinted.len() >= 2 {
            tinted.remove(0);
        }
        tinted.push(Tinted {
            from,
            color,
            pixmap: pixmap.clone(),
        });
        Some(pixmap)
    }

    /// The colour the logo takes in `t`, the theme of the bar or of the
    /// panel it is drawn on, none for its own.
    fn tint(&self, t: &Theme) -> Option<Rgba> {
        match (self.look, self.color.as_str()) {
            (config::Paint::Scheme, "own") => None,
            (config::Paint::Scheme, _) => Some(self.distro.unwrap_or(t.primary)),
            (look, _) => Some(look.resolve(t, t.primary)),
        }
    }

    /// The colour of the panel's marks: the logo's, or for a logo in its
    /// own colours, the distribution's.
    fn hue(&self, t: &Theme) -> Rgba {
        (self.tint(t).or(self.distro)).unwrap_or(t.primary)
    }

    /// The logo, `side` across, its middle at `center`, or a ring and a dot
    /// where there is none, as the logo widget draws tonish's.
    fn draw_logo(
        &self,
        scene: &mut Scene,
        center: Point,
        side: f32,
        (scale, t): (f32, &Theme),
        fade: f32,
    ) {
        let px = (side * scale).round().max(1.0) as u32;
        match self.picture(px, t) {
            Some(p) => {
                let (w, h) = p.size();
                let at = Point::new(
                    center.x - w as f32 / scale / 2.0,
                    center.y - h as f32 / scale / 2.0,
                );
                scene.push(Bitmap::new(p, at, scale, fade));
            }
            None => {
                let color = self.tint(t).unwrap_or(t.primary);
                let color = color.faded(fade);
                let ring = Circle {
                    center,
                    r: side * 0.4,
                    color,
                };
                scene.push(ring.outline(side * 0.11, color));
                scene.push(Circle {
                    r: side * 0.13,
                    ..ring
                });
            }
        }
    }

    /// How far the statistics are up now, on their way up or down as `up`
    /// has it, by the time since the panel last drew them on it. A draw
    /// that finds them at rest starts the way rather than taking a step of
    /// it, since the last draw may be long ago.
    fn step(&self, up: bool, now: Instant) -> f32 {
        let since = self.stepped.get();
        let passed = since.map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        let step = passed / TURN.as_secs_f32();
        let at = self.up.get();
        let at = if up { at + step } else { at - step }.clamp(0.0, 1.0);
        self.up.set(at);
        let there = at == if up { 1.0 } else { 0.0 };
        self.stepped.set((!there).then_some(now));
        at
    }

    /// The user's tile, its top `top` down the layout: the picture, round,
    /// or the name's first letter on a disc in `color` while it comes and
    /// where there is none; the name, with the login name at the host at
    /// the right; and under them the account's number, home and groups.
    /// Returns the picture's box.
    fn draw_user(&self, s: &mut Sheet, top: f32, info: &Info, color: Rgba) -> [Point; 2] {
        let (left, right) = (s.left(), s.right());
        s.tile(left, right, top, top + USER);
        let pad = s.g(PAD);
        let side = s.g(FACE);
        let center = Point::new(left + pad + side / 2.0, s.p0.y + s.g(top + USER / 2.0));
        let corner = Point::new(center.x - side / 2.0, center.y - side / 2.0);
        let (size, line) = (s.g(12.5), top + USER_LINES[0]);
        match self.face(s, info, side) {
            Some(pixmap) => {
                s.scene
                    .push(Bitmap::new(pixmap, corner, s.pen.scale, s.fade));
            }
            None => {
                s.scene.push(Circle {
                    center,
                    r: side / 2.0,
                    color: color.faded(0.16 * s.fade),
                });
                let initial: String = (info.user.chars().take(1))
                    .flat_map(char::to_uppercase)
                    .collect();
                let big = s.g(16.0);
                let at = Point::new(center.x, center.y + big * 0.36);
                let ink = s.faded(color);
                s.pen.write(s.scene, &initial, at, Align::Middle, big, ink);
            }
        }
        let x = left + pad + side + s.g(12.0);
        let (at, small, ink) = (s.at(right - pad, line), s.g(10.5), s.ink(0.5));
        s.pen
            .write(s.scene, &info.user_host, at, Align::End, small, ink);
        let room = (right - pad - x) * 0.55;
        let name = s.pen.fit_in(Family::Sans, &info.user, room, size);
        let (at, ink) = (s.at(x, line), s.ink(0.92));
        s.pen.write(s.scene, &name, at, Align::Start, size, ink);
        let small = s.g(10.0);
        let account: Vec<String> = [("UID", &info.uid), ("Home", &info.home)]
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| format!("{name} {value}"))
            .collect();
        let text = account.join("  ·  ");
        let text = s.pen.fit_in(Family::Sans, &text, right - pad - x, small);
        let (at, ink) = (s.at(x, top + USER_LINES[1]), s.ink(0.5));
        s.pen.write(s.scene, &text, at, Align::Start, small, ink);
        group_chips(
            s,
            (x, right - pad),
            top + USER_LINES[2],
            &info.groups,
            color,
        );
        [corner, Point::new(corner.x + side, corner.y + side)]
    }

    /// The user's picture `side` across, or none while it comes, which
    /// has the panel drawn again soon, and where there is none.
    fn face(&self, s: &Sheet, info: &Info, side: f32) -> Option<Arc<Pixmap>> {
        let (path, written) = info.face.as_ref()?;
        let px = (side * s.pen.scale).round().max(1.0) as usize;
        match face::face(path, *written, px) {
            face::Face::Ready(pixmap) => Some(pixmap),
            face::Face::Coming => {
                self.waiting.set(true);
                None
            }
            face::Face::Missing => None,
        }
    }

    /// The picture large, over what is under it, from the corner of the
    /// small one at `small`, while the pointer is on that; on a disc of the
    /// panel's own colour, which parts it from the tiles' text.
    fn draw_face_large(
        &self,
        s: &mut Sheet,
        small: [Point; 2],
        info: &Info,
        pointer: Option<Point>,
    ) {
        let r = (small[1].x - small[0].x) / 2.0;
        let center = Point::new(small[0].x + r, small[0].y + r);
        if !pointer.is_some_and(|at| (at.x - center.x).hypot(at.y - center.y) <= r) {
            return;
        }
        let side = s.g(FACE_LARGE);
        let Some(pixmap) = self.face(s, info, side) else {
            return;
        };
        let rim = s.g(3.0);
        s.scene.push(Circle {
            center: Point::new(small[0].x + side / 2.0, small[0].y + side / 2.0),
            r: side / 2.0 + rim,
            color: s.faded(s.pen.theme.surface),
        });
        s.scene
            .push(Bitmap::new(pixmap, small[0], s.pen.scale, s.fade));
    }

    /// What the panel tells, read again once it is older than [`FRESH`].
    fn info(&self) -> Info {
        let mut kept = self.info.borrow_mut();
        match &*kept {
            Some((at, info)) if at.elapsed() < FRESH => (**info).clone(),
            _ => {
                let info = Info::read(Path::new("/"), &|k| std::env::var(k).ok());
                *kept = Some((Instant::now(), Box::new(info.clone())));
                info
            }
        }
    }

    /// The facts its hover tells, and a fact's value by its name.
    fn hover_facts(&self) -> (Info, impl Fn(&str) -> String) {
        let info = self.info();
        let facts = info.facts();
        let fact = move |name: &str| {
            (facts.iter())
                .find(|(n, ..)| *n == name)
                .map_or_else(String::new, |(_, v, _)| v.clone())
        };
        (info, fact)
    }

    /// Its hover's marks' colour: the logo's, the distribution's or the
    /// look's own, which the hover is drawn in as its accent.
    fn hover_tone(&self) -> Tone {
        match self.look {
            config::Paint::Scheme => self.distro.map_or(Tone::Accent, Tone::Own),
            _ => Tone::Accent,
        }
    }

    pub(super) fn card_size(&self) -> (f32, f32) {
        let [.., hardware] = self.tiles(HARDWARE_ROWS + monitors().len().max(1));
        (self.grown(WIDTH), self.grown(hardware.1 + FOOT))
    }

    /// The panel's tiles with `hardware` rows on the hardware's, as
    /// [`tiles`] lays them out for the notes the system's facts have now.
    fn tiles(&self, hardware: usize) -> [(f32, f32); 3] {
        tiles(hardware, noted(&system_facts(&self.info())))
    }

    fn draw_card(
        &self,
        scene: &mut Scene,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let info = self.info();
        let figures = about::figures();
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let color = self.hue(s.pen.theme);
        let second = s.pen.theme.secondary;
        let (band, system): (Vec<Fact>, Vec<Fact>) = (info.facts().into_iter()).partition(is_band);
        let fact = |name: &str| {
            (band.iter())
                .find(|(n, ..)| *n == name)
                .map_or(("–", ""), |(_, value, note)| {
                    (value.as_str(), note.as_str())
                })
        };
        let since = since(info.uptime, s.pen.now);
        // In minutes, as what the panel tells is read only every few
        // seconds, and its seconds would stand still between.
        let uptime = PairValue::Span(Span::minutes(info.uptime));
        let (packages, managers) = fact("Packages");
        let pair = [
            ("Uptime", uptime, since.as_str(), color),
            ("Packages", PairValue::Text(packages), managers, second),
        ];
        let mark = |scene: &mut Scene, pen: &mut Pen, centre: Point, side: f32| {
            self.draw_logo(scene, centre, side * 1.1, (pen.scale, pen.theme), fade);
        };
        let big = s.g(sheet::PAIR_BIG);
        s.marked_band(
            (mark, color),
            (&info.name, None),
            &pair,
            Family::Sans.into(),
            big,
        );

        let hardware = info.hardware(&monitors(), figures.gpu.as_deref());
        let [user_tile, system_tile, hardware_tile] = tiles(hardware.len(), noted(&system));
        let face = self.draw_user(&mut s, user_tile.0, &info, color);
        // The boots' statistics take the place of both tiles once the
        // pointer has rested on the uptime, and while it is on them.
        let (left, right) = (s.left(), s.right());
        let below = (system_tile.0, hardware_tile.1);
        let within = |x: (f32, f32), y: (f32, f32)| {
            pointer.is_some_and(|at| {
                (x.0..x.1).contains(&at.x) && (p0.y + s.g(y.0)..p0.y + s.g(y.1)).contains(&at.y)
            })
        };
        // Only the uptime brings them up; once up, they keep for as long as
        // the pointer is on them too.
        let [u0, u1] = s.pair_figure(0);
        let now = Instant::now();
        let on_uptime = within((u0, u1), (0.0, sheet::BAND));
        let rested = on_uptime.then(|| self.rested.get().unwrap_or(now));
        self.rested.set(rested);
        let dwelt = rested.is_some_and(|since| now.duration_since(since) >= DWELL);
        let was = self.stats.get();
        let hot = dwelt || (was && (on_uptime || within((left, right), below)));
        if hot {
            self.stats_until.set(Some(now + GRACE));
        }
        let stats = hot || (was && self.stats_until.get().is_some_and(|t| now < t));
        self.stats.set(stats);
        // Eased out, so that they slow into their place; the tiles fade as
        // far as the statistics have come, and come back as they go.
        let up = 1.0 - (1.0 - self.step(stats, now)).powi(3);
        if up > 0.0 {
            let now = s.pen.now.clone();
            s.fade = fade * up;
            s.p0.y = p0.y + s.g(RISE) * (1.0 - up);
            uptime_stats(&mut s, below, color, &now, pointer);
            (s.fade, s.p0.y) = (fade * (1.0 - up), p0.y);
        }
        if up < 1.0 {
            cells(&mut s, system_tile.0, "System", &system, color);
            let memory = info.memory.share();
            let heading = ("Hardware", std::env::consts::ARCH);
            rows(
                &mut s,
                hardware_tile.0,
                heading,
                &hardware,
                color,
                Some((3, memory)),
            );
        }
        s.fade = fade;
        self.draw_face_large(&mut s, face, &info, pointer);
    }
}

/// A tile with `rows` rows.
fn tile_height(rows: usize) -> f32 {
    FIRST + rows.saturating_sub(1) as f32 * ROW + UNDER
}

/// The groups the user's tile shows of `groups`, each with the kind it is
/// drawn as: those that administer the system first, then those of a
/// service that acts as root, then the rest, without the usual ones.
fn told_groups(groups: &[String]) -> Vec<(&str, GroupKind)> {
    let kind = |name: &str| {
        if ADMIN_GROUPS.contains(&name) {
            GroupKind::Admin
        } else if SERVICE_GROUPS.contains(&name) {
            GroupKind::Service
        } else {
            GroupKind::Other
        }
    };
    let mut told: Vec<(&str, GroupKind)> = (groups.iter())
        .map(String::as_str)
        .filter(|name| !USUAL_GROUPS.contains(name))
        .map(|name| (name, kind(name)))
        .collect();
    told.sort_by_key(|(_, kind)| *kind);
    told
}

/// What a group lets its members do, in the order the tile shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum GroupKind {
    Admin,
    Service,
    Other,
}

/// A chip for each of `groups` that [`told_groups`] tells, on the line `y`
/// down the layout from `x0`, each its name on a tint of its colour: the
/// scheme's alert colour for a group that administers the system, its
/// second colour for a service's, and `color` for the rest. Whole chips
/// only: those the room to `x1` doesn't hold are counted on a last one,
/// such as `+2`, rather than cut.
fn group_chips(s: &mut Sheet, (x0, x1): (f32, f32), y: f32, groups: &[String], color: Rgba) {
    let told = told_groups(groups);
    let size = s.g(9.5);
    let (high, inside, apart) = (s.g(CHIP.0), s.g(CHIP.1), s.g(CHIP.2));
    let middle = s.pen.capitals(s.p0.y + s.g(y), size);
    let (alert, second, ink) = (s.pen.theme.alert, s.pen.theme.secondary, s.ink(0.6));
    let chip = |s: &mut Sheet, x: f32, text: &str, color: Rgba| {
        let wide = s.pen.width(text, size) + 2.0 * inside;
        s.scene.push(RoundedRect {
            p0: Point::new(x, middle - high / 2.0),
            p1: Point::new(x + wide, middle + high / 2.0),
            radii: [high / 2.0; 4],
            color: color.faded(0.16 * s.fade),
        });
        let (at, ink) = (Point::new(x + inside, s.p0.y + s.g(y)), s.faded(color));
        s.pen.write(s.scene, text, at, Align::Start, size, ink);
        wide
    };
    let mut x = x0;
    for (k, (name, kind)) in told.iter().enumerate() {
        let color = match kind {
            GroupKind::Admin => alert,
            GroupKind::Service => second,
            GroupKind::Other => color,
        };
        // Room for this chip, and for the count of those after it where
        // there are any.
        let left = told.len() - k - 1;
        let count = format!("+{}", left + 1);
        let after = if left > 0 {
            apart + s.pen.width(&count, size) + 2.0 * inside
        } else {
            0.0
        };
        let wide = s.pen.width(name, size) + 2.0 * inside;
        if x + wide + after > x1 {
            chip(s, x, &count, ink);
            return;
        }
        x += chip(s, x, name, color) + apart;
    }
}

/// Whether `fact` is one of the band's figures rather than the system's
/// tile's.
fn is_band(fact: &Fact) -> bool {
    BAND_FACTS.contains(&fact.0)
}

/// The facts on the system's tile, those the band leaves.
fn system_facts(info: &Info) -> Vec<Fact> {
    (info.facts().into_iter()).filter(|f| !is_band(f)).collect()
}

/// How many lines of `facts`, two to a line, have a fact with a note.
fn noted(facts: &[Fact]) -> usize {
    (facts.chunks(2))
        .filter(|line| line.iter().any(|(.., note)| !note.is_empty()))
        .count()
}

/// The user's tile, the system's, `noted` of whose lines have a note, and
/// the hardware's, with `hardware` rows, each its top and its bottom down
/// the layout.
fn tiles(hardware: usize, noted: usize) -> [(f32, f32); 3] {
    let user = (sheet::BAND, sheet::BAND + USER);
    let top = user.1 + SPACE;
    let system = (top, top + tile_height(SYSTEM_LINES) + noted as f32 * NOTE);
    let top = system.1 + SPACE;
    [user, system, (top, top + tile_height(hardware))]
}

/// The system's name, or "OS" where its os-release gives none.
fn or_os(name: &str) -> &str {
    if name.is_empty() { "OS" } else { name }
}

/// When the machine started, `uptime` seconds before `now`: the time on
/// the same day, the weekday and the time within six days, and the date
/// before that.
fn since(uptime: u64, now: &Zoned) -> String {
    let back = jiff::SignedDuration::from_secs(i64::try_from(uptime).unwrap_or(i64::MAX));
    let Ok(at) = now.checked_sub(back) else {
        return String::new();
    };
    let format = if at.date() == now.date() {
        "since %H:%M"
    } else if uptime < 6 * 86_400 {
        "since %a %H:%M"
    } else {
        "since %-d %b"
    };
    at.strftime(format).to_string()
}

/// The heading of a tile whose top is `top`: its title after a dot in
/// `color`, and a note, faint, at its right. Returns where the lines on the
/// tile start and end across.
fn tile_heading(s: &mut Sheet, top: f32, (title, note): (&str, &str), color: Rgba) -> (f32, f32) {
    let (left, right) = (s.left(), s.right());
    let pad = s.g(PAD);
    let (size, line) = (s.g(10.0), s.p0.y + s.g(top + 17.0));
    let middle = s.pen.capitals(line, size);
    let dot = Circle {
        center: Point::new(left + pad + s.g(3.0), middle),
        r: s.g(3.0),
        color: s.faded(color),
    };
    s.scene.push(dot);
    let (at, ink) = (s.at(left + pad + s.g(11.0), top + 17.0), s.ink(0.75));
    s.pen.write(s.scene, title, at, Align::Start, size, ink);
    let (at, small, ink) = (s.at(right - pad, top + 17.0), s.g(9.0), s.ink(0.35));
    s.pen.write(s.scene, note, at, Align::End, small, ink);
    (left + pad, right - pad)
}

/// A faint rule across from `x0` to `x1` under the line whose middle is
/// `y` down the layout.
fn rule_under(s: &mut Sheet, x0: f32, x1: f32, y: f32) {
    let line = s.p0.y + s.g(y + ROW / 2.0);
    let color = s.ink(0.05);
    s.scene.push(RoundedRect {
        p0: Point::new(x0, line),
        p1: Point::new(x1, line + 1.0),
        radii: [0.0; 4],
        color,
    });
}

/// A tile whose top is `top`, titled `title`, with `facts` two to a line, a
/// fact's note under its value, on a line that is [`NOTE`] higher for it,
/// and a faint rule between two lines.
fn cells(s: &mut Sheet, top: f32, title: &str, facts: &[Fact], color: Rgba) {
    let lines = facts.len().div_ceil(2);
    let (left, right) = (s.left(), s.right());
    let bottom = top + tile_height(lines) + noted(facts) as f32 * NOTE;
    s.tile(left, right, top, bottom);
    let (x0, x1) = tile_heading(s, top, (title, ""), color);
    let gap = s.g(PAD * 2.0);
    let half = (x1 - x0 - gap) / 2.0;
    let mut y = top + FIRST;
    for (l, line) in facts.chunks(2).enumerate() {
        let mut low = 0.0;
        for (k, (name, value, note)) in line.iter().enumerate() {
            let a = x0 + (half + gap) * k as f32;
            s.cell([a, a + half], y, name, value, None);
            if !note.is_empty() {
                low = NOTE;
                let (at, size, ink) = (s.at(a + half, y + NOTE), s.g(10.0), s.ink(0.6));
                s.pen.write(s.scene, note, at, Align::End, size, ink);
            }
        }
        if l + 1 < lines {
            rule_under(s, x0, x1, y + low);
        }
        y += ROW + low;
    }
}

/// A tile whose top is `top`, its title and a note, and a row for each of
/// `lines`, its name at the left and its value at the right, a faint rule
/// between two, or under row `meter.0` a meter of its share `meter.1` in
/// `color`.
fn rows(
    s: &mut Sheet,
    top: f32,
    heading: (&str, &str),
    lines: &[(String, String)],
    color: Rgba,
    meter: Option<(usize, f32)>,
) {
    let (left, right) = (s.left(), s.right());
    s.tile(left, right, top, top + tile_height(lines.len()));
    let (x0, x1) = tile_heading(s, top, heading, color);
    let (size, gap) = (s.g(10.5), s.g(12.0));
    for (k, (name, value)) in lines.iter().enumerate() {
        let y = top + FIRST + k as f32 * ROW;
        let (at, ink) = (s.at(x0, y), s.ink(0.5));
        s.pen.write(s.scene, name, at, Align::Start, size, ink);
        let room = x1 - x0 - s.pen.width(name, size) - gap;
        let value = s.pen.fit_in(Family::Sans, value, room, size);
        let (at, ink) = (s.at(x1, y), s.ink(0.92));
        s.pen.write(s.scene, &value, at, Align::End, size, ink);
        if let Some((_, share)) = meter.filter(|(row, _)| *row == k) {
            let under = s.p0.y + s.g(y + ROW / 2.0);
            let room = [Point::new(x0, under - 1.0), Point::new(x1, under + 1.0)];
            let (track, fill) = (s.ink(0.06), s.faded(color));
            sheet::draw_meter(s.scene, room, Some(share), track, fill);
        } else if k + 1 < lines.len() {
            rule_under(s, x0, x1, y);
        }
    }
}

/// `from`'s shape in `color`: its alpha, and the colour for the rest, so
/// that a logo of one colour takes the scheme's.
fn tint(from: &Pixmap, color: Rgba) -> Arc<Pixmap> {
    let rgba = (from.rgba().as_chunks::<4>().0.iter())
        .flat_map(|p| {
            let a = (u16::from(p[3]) * u16::from(color.a) / 255) as u8;
            [color.r, color.g, color.b, a]
        })
        .collect();
    Pixmap::new(from.size(), rgba)
}

/// The boots' statistics on a tile from `top` to `bottom` down the layout,
/// tinted in `color`: the hours up on each of the last two weeks' days, how
/// long a boot lasted on average, the longest uptime, and how far back the
/// journal goes.
fn uptime_stats(
    s: &mut Sheet,
    (top, bottom): (f32, f32),
    color: Rgba,
    now: &Zoned,
    pointer: Option<Point>,
) {
    let (left, right) = (s.left(), s.right());
    s.tinted_tile(left, right, top, bottom, color);
    let middle = (top + bottom) / 2.0;
    // The two tiles leave the statistics more room than they need.
    let top = top + ((bottom - top - STATS) / 2.0).max(0.0);
    let pad = s.g(PAD);
    let (x0, x1) = (left + pad, right - pad);
    let small = s.g(9.5);
    let (at, ink) = (s.at(x0, top + STATS_NAME), s.faded(color.faded(0.95)));
    s.pen
        .write(s.scene, "Last two weeks", at, Align::Start, small, ink);
    let stats = match boots::boots() {
        Ok(Some(spans)) => boots::stats(&spans, now).ok_or("The journal lists no boots"),
        Ok(None) => Err("Reading the journal…"),
        Err(()) => Err("The journal lists no boots"),
    };
    let stats = match stats {
        Ok(stats) => stats,
        Err(why) => {
            let (at, ink) = (s.at(x0, middle), s.ink(0.5));
            s.pen.write(s.scene, why, at, Align::Start, small, ink);
            return;
        }
    };
    let frame = [s.at(x0, top + CHART.0), s.at(x1, top + CHART.1)];
    let hours: Vec<Option<f32>> = (stats.days.iter()).map(|d| Some(d.1 / 24.0)).collect();
    let today = stats.days.len().saturating_sub(1);
    let letters: Vec<(char, bool)> = (stats.days.iter().enumerate())
        .map(|(k, d)| (d.0, k == today))
        .collect();
    let graph = Graph {
        frame,
        series: Series::Single(&hours),
        marks: &HOURS,
        under: Under::Letters(&letters),
        colors: [color; 2],
        shift: None,
        wash: false,
        // The fortnight counted as all the readings there are, so that its
        // stretches start at its first day.
        taken: hours.len() as u64,
        view: None,
    };
    let lit = graph.draw(s, pointer).map(|r| r.start);
    let (said, value) = readout(&stats, lit);
    let off = lit.is_some_and(|k| stats.days[k].1 <= 0.0);
    let ink = if off {
        s.pen.theme.on_surface.alpha(0.6)
    } else {
        color
    };
    // A day's time up is drawn from its pieces, where the readout would
    // set it as text.
    let up = up_on(&stats, lit);
    let values = match up {
        Some(_) => vec![],
        None => vec![(value, ink)],
    };
    graph::readout(s, frame, &said, &[], &values, Family::Sans.into(), false);
    if let Some(up) = up {
        let (at, small, ink) = (
            graph::readout_end(s, frame),
            s.g(graph::SMALL),
            s.faded(ink),
        );
        (s.pen).write_span(Family::Sans, s.scene, &up, at, Align::End, small, ink);
    }

    // Three figures side by side, each its value large and bold over what
    // it is, small, with a faint rule between two; the longest uptime, the
    // record, in the colour.
    let bold = s.pen.fonts.weighted(700);
    let face = crate::fonts::Face::Named(&bold);
    let (longest, day) = &stats.longest;
    let (since, boots) = &stats.since;
    let lasting = |secs: u64| {
        let span = Span::of(secs);
        (span.to_string(), Some(span))
    };
    let figures = [
        (
            lasting(stats.average),
            "a boot on average".to_owned(),
            s.ink(0.95),
        ),
        (lasting(*longest), format!("longest, {day}"), s.faded(color)),
        (
            (format!("{boots} boots"), None),
            format!("since {since}"),
            s.ink(0.95),
        ),
    ];
    let third = (x1 - x0) / 3.0;
    let (big, caption) = (s.g(14.0), s.g(8.5));
    for (k, ((value, span), what, ink)) in figures.iter().enumerate() {
        let x = x0 + k as f32 * third;
        let pad = if k == 0 { 0.0 } else { s.g(12.0) };
        if k > 0 {
            let (r0, r1) = (s.p0.y + s.g(top + RULES.0), s.p0.y + s.g(top + RULES.1));
            s.scene.push(RoundedRect {
                p0: Point::new(x, r0),
                p1: Point::new(x + 1.0, r1),
                radii: [0.0; 4],
                color: s.ink(0.08),
            });
        }
        let room = third - pad - s.g(6.0);
        let at = s.at(x + pad, top + FIGURES.0);
        // A duration too long for its room is cut as its text is, which an
        // ellipsis can end.
        match span.filter(|span| s.pen.span_width(face, span, big) <= room) {
            Some(span) => {
                (s.pen).write_span(face, s.scene, &span, at, Align::Start, big, *ink);
            }
            None => {
                let value = s.pen.fit_in(face, value, room, big);
                s.pen
                    .write_in(face, s.scene, &value, at, Align::Start, big, *ink);
            }
        }
        let what = s.pen.fit_in(Family::Sans, what, room, caption);
        let (at, faint) = (s.at(x + pad, top + FIGURES.1), s.ink(0.45));
        s.pen
            .write(s.scene, &what, at, Align::Start, caption, faint);
    }
}

/// What the line under the statistics' graph tells: day `lit`'s date and
/// how long the machine was up then, or without one, the days and the
/// share of them it was up.
fn readout(stats: &boots::Stats, lit: Option<usize>) -> (String, String) {
    match (lit.and_then(|k| stats.days.get(k)), up_on(stats, lit)) {
        (Some((_, _, date)), Some(up)) => (date.clone(), up.to_string()),
        (Some((_, _, date)), None) => (date.clone(), "off".into()),
        (None, _) => (
            format!("last {} days", stats.days.len()),
            format!("{:.0}% up", stats.up * 100.0),
        ),
    }
}

/// How long the machine was up on day `lit`, where it was up at all.
fn up_on(stats: &boots::Stats, lit: Option<usize>) -> Option<Span> {
    let (_, hours, _) = stats.days.get(lit?)?;
    (*hours > 0.0).then(|| Span::of((hours * 3600.0) as u64))
}

impl Widget for Os {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        self.length
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        self.waiting.set(false);
        self.draw_logo(scene, center, self.across(), (pen.scale, pen.theme), 1.0);
    }

    fn show(&self, _now: &Zoned) -> String {
        self.system.clone()
    }

    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    /// The system's name by a dot in the logo's colour, and how long it
    /// has been up.
    fn hover_line(&self, _now: &Zoned) -> Option<Line> {
        let (info, _) = self.hover_facts();
        Some(
            Line::new()
                .figure(Mark::Dot, self.hover_tone(), "", or_os(&info.name))
                .lasting(None, Tone::Second, "Up", Span::of(info.uptime)),
        )
    }

    /// Under the system's name, how long it has been up, the kernel's
    /// release without the distribution's build, and the packages.
    fn hover_card(&self, _now: &Zoned) -> Option<Card> {
        let (info, fact) = self.hover_facts();
        let tone = self.hover_tone();
        let kernel = fact("Kernel");
        let release = kernel.split('-').next().unwrap_or_default();
        Some(
            Card::new(or_os(&info.name))
                .lasting(
                    Mark::Symbol(Symbol::Clock),
                    tone,
                    "Up",
                    Span::of(info.uptime),
                )
                .row(Mark::Dot, tone, "Kernel", release)
                .row(
                    Mark::Symbol(Symbol::Package),
                    Tone::Second,
                    "Packages",
                    fact("Packages"),
                ),
        )
    }

    /// As the card, with the compositor, since when it has been up, the
    /// kernel's whole release and the shell.
    fn hover_pictures(&self, now: &Zoned) -> Option<Card> {
        let (info, fact) = self.hover_facts();
        let tone = self.hover_tone();
        let up = format!("Up {}", since(info.uptime, now));
        Some(
            Card::new(or_os(&info.name))
                .aside(fact("Compositor"))
                .lasting(
                    Mark::Symbol(Symbol::Clock),
                    tone,
                    up.trim(),
                    Span::of(info.uptime),
                )
                .row(Mark::Dot, tone, "Kernel", fact("Kernel"))
                .row(
                    Mark::Symbol(Symbol::Package),
                    Tone::Second,
                    "Packages",
                    fact("Packages"),
                )
                .row(
                    Mark::Symbol(Symbol::Terminal),
                    Tone::Second,
                    "Shell",
                    fact("Shell"),
                ),
        )
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if fade > 0.0 {
            self.draw_card(scene, p0, fade, pointer, pen);
        }
    }

    /// For the uptime's statistics under the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// While the statistics come up or go.
    fn panel_moving(&self) -> bool {
        self.up.get() != if self.stats.get() { 1.0 } else { 0.0 }
    }

    /// The statistics are down the next time it opens, wherever the
    /// pointer was as it closed.
    fn panel_closed(&self) {
        self.stats.set(false);
        self.stats_until.set(None);
        self.rested.set(None);
        self.up.set(0.0);
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        // When the statistics' grace ends, or the pointer has rested on the
        // uptime for long enough, as well as while a picture comes.
        let after =
            |t: Instant| t.saturating_duration_since(Instant::now()) + Duration::from_millis(5);
        let grace = (self.stats_until.get())
            .filter(|_| self.stats.get())
            .map(after);
        let dwell = (self.rested.get())
            .filter(|_| !self.stats.get())
            .map(|since| after(since + DWELL));
        let coming = self.waiting.get().then_some(COMING);
        grace.into_iter().chain(dwell).chain(coming).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::Orientation;
    use crate::testing::with_pen;

    #[test]
    fn a_tinted_logo_keeps_its_shape_in_the_colour() {
        let from = Pixmap::new((2, 1), vec![10, 20, 30, 255, 200, 100, 0, 128]);
        let color = Rgba::from_hex(0xc9a96e, 1.0);
        let tinted = tint(&from, color);
        assert_eq!(
            tinted.rgba(),
            [0xc9, 0xa9, 0x6e, 255, 0xc9, 0xa9, 0x6e, 128]
        );
    }

    fn os(color: &str) -> Os {
        os_in(color, config::Paint::Scheme)
    }

    /// With `os.color` at `color`, and its look's colour at `look`.
    fn os_in(color: &str, look: config::Paint) -> Os {
        let mut settings = config::Config::default().os;
        settings.color = color.into();
        settings.look.color = look;
        let symbols = Symbols::from_config(&config::Config::default());
        Os::new(
            &settings,
            &symbols,
            13.0,
            Fit::new(Orientation::Horizontal, 28.0),
        )
    }

    /// The OS as it has read a made-up machine: Arch Linux on Hyprland, up
    /// 4h 58min, its kernel a release of Arch's own build, with three
    /// packages.
    fn read_arch() -> Os {
        let folder = crate::testing::Folder::new("os-hover");
        let root = folder.path();
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("etc/os-release", "PRETTY_NAME=\"Arch Linux\"\n");
        write("proc/sys/kernel/osrelease", "6.17.9-arch1-1\n");
        write("proc/uptime", "17880.52 230000.10\n");
        for package in ["mesa", "linux", "zsh"] {
            std::fs::create_dir_all(root.join("var/lib/pacman/local").join(package)).unwrap();
        }
        let env = |key: &str| match key {
            "SHELL" => Some("/usr/bin/zsh".to_owned()),
            "HYPRLAND_INSTANCE_SIGNATURE" => Some("x".to_owned()),
            _ => None,
        };
        let info = Info::read(root, &env);
        let os = os("distro");
        *os.info.borrow_mut() = Some((Instant::now(), Box::new(info)));
        os
    }

    /// The kernel's release up to the first hyphen on the card, without
    /// the distribution's build, and whole with pictures, beside the shell
    /// and the compositor; on the line, the system's name and how long it
    /// has been up.
    #[test]
    fn the_os_s_card_shortens_the_kernel_and_its_pictures_keep_it_whole() {
        let os = read_arch();
        let now = Zoned::now();
        let card = os.hover_card(&now).unwrap();
        assert_eq!(card.heading(), ("Arch Linux", ""));
        let rows = [("Up", "4h 58min"), ("Kernel", "6.17.9"), ("Packages", "3")];
        assert_eq!(card.rows(), rows);
        let pictures = os.hover_pictures(&now).unwrap();
        assert_eq!(pictures.heading(), ("Arch Linux", "Hyprland"));
        assert_eq!(pictures.rows()[1], ("Kernel", "6.17.9-arch1-1"));
        assert_eq!(pictures.rows()[3], ("Shell", "zsh"));
        let line = os.hover_line(&now).unwrap();
        assert_eq!(line.figures(), [("", "Arch Linux"), ("Up", "4h 58min")]);
        // A duration in every form, which a hover draws from its pieces.
        let up = Some(Span::of(17880));
        assert_eq!(line.spans(), [None, up]);
        assert_eq!(card.spans(), [up, None, None]);
        assert_eq!(pictures.spans()[0], up);
    }

    /// In minutes, each number in the logo's colour and its unit after it,
    /// fainter, in the uptime's column, where its text is not written.
    #[test]
    fn the_band_s_uptime_draws_its_units_faint() {
        let os = read_arch();
        let (w, h) = os.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let mut scene = Scene::new();
        let color = with_pen(|pen| {
            os.draw_panel(&mut scene, rect, 1.0, None, pen);
            os.hue(pen.theme)
        });
        let unit = color.faded(crate::widgets::UNIT_INK);
        let [x0, x1] = sheet::pair_figure_across(0);
        let mut figure: Vec<([Point; 2], Rgba)> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| (s.bounds(), s.color()))
            .collect();
        let units: Vec<[Point; 2]> = (figure.iter())
            .filter(|(_, ink)| *ink == unit)
            .map(|(b, _)| *b)
            .collect();
        assert_eq!(units.len(), 2, "h and min");
        // What is written on the units' line, from the left.
        let line = (units[0][0].y + units[0][1].y) / 2.0;
        figure.retain(|([a, b], _)| a.y < line && line < b.y && a.x >= x0 - 1.0);
        figure.retain(|([a, _], _)| a.x < x1);
        figure.sort_by(|a, b| a.0[0].x.total_cmp(&b.0[0].x));
        let inks: Vec<Rgba> = figure.iter().map(|f| f.1).collect();
        assert_eq!(inks, [color, unit, color, unit]);
        assert!(figure[3].0[1].x <= x1 + 1.0, "{figure:?}");
        let text = crate::testing::written_in(&scene, Family::Sans, "4h 58min", sheet::PAIR_BIG);
        assert!(text.is_none_or(|lines| lines.is_empty()));
    }

    /// The time it started, the uptime before now: at 22:52:40, 17:54.
    #[test]
    fn the_os_s_pictures_say_since_when_it_is_up() {
        let os = read_arch();
        let now = jiff::civil::date(2026, 12, 9)
            .at(22, 52, 40, 0)
            .to_zoned(jiff::tz::TimeZone::UTC)
            .unwrap();
        let pictures = os.hover_pictures(&now).unwrap();
        assert_eq!(pictures.rows()[0], ("Up since 17:54", "4h 58min"));
    }

    #[test]
    fn the_logo_is_as_large_as_the_icons_box() {
        let mut config = config::Config::default();
        config.icons.size = 18.0;
        let fit = Fit::new(Orientation::Horizontal, 40.0);
        let os = Os::new(&config.os, &Symbols::from_config(&config), 13.0, fit);
        assert_eq!(os.across(), 18.0);
        assert_eq!(os.length(), 18.0 + 2.0 * ROOM);
    }

    /// A colour of its look's own over either of `os.color`'s.
    #[test]
    fn the_logo_takes_its_look_s_colour_or_the_distribution_s_or_its_own() {
        use config::{Paint, Role};
        let t = Theme::builtin();
        let red = Rgba::from_hex(0xff0000, 1.0);
        for color in ["distro", "own"] {
            let tint = |look| os_in(color, look).tint(&t);
            assert_eq!(tint(Paint::Role(Role::Accent)), Some(t.primary));
            assert_eq!(tint(Paint::Role(Role::Second)), Some(t.secondary));
            assert_eq!(tint(Paint::Own(red)), Some(red));
        }
        assert_eq!(os("own").tint(&t), None);
        // The distribution's colour where os-release gives one, and the
        // accent where it gives none, for the logo and the panel alike.
        let arch = Rgba::from_rgb(23, 147, 209, 1.0);
        let distro = Os {
            distro: Some(arch),
            ..os("distro")
        };
        assert_eq!(distro.tint(&t), Some(arch));
        let none = Os {
            distro: None,
            ..os("distro")
        };
        assert_eq!(
            none.tint(&t),
            Some(t.primary),
            "this machine's os-release left out"
        );
        let own = Os {
            distro: Some(arch),
            ..os("own")
        };
        assert_eq!((own.tint(&t), own.hue(&t)), (None, arch));
    }

    /// The statistics take the place of the system's and the hardware's
    /// tiles once the pointer is on the uptime's figure on the band, and
    /// only the uptime brings them up. They stay while it is on them, and a
    /// grace after it leaves both, for it to cross the gap between the two.
    #[test]
    fn the_uptime_s_statistics_replace_the_tiles_under_the_pointer() {
        let os = os("distro");
        let (w, h) = os.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let (figures, (left, right)) = with_pen(|pen| {
            let mut scene = Scene::new();
            let s = Sheet::new(&mut scene, pen, rect[0], os.size, 1.0).wide(WIDTH);
            ([s.pair_figure(0), s.pair_figure(1)], (s.left(), s.right()))
        });
        let [_, system, hardware] = os.tiles(HARDWARE_ROWS + monitors().len().max(1));
        let below = (system.0, hardware.1);
        // The tile in their place, as wide as the panel's lines and as high
        // as both tiles it stands for, and whether the system's tile shows.
        let stats = |pointer| {
            let mut scene = Scene::new();
            with_pen(|pen| os.draw_panel(&mut scene, rect, 1.0, pointer, pen));
            if os.panel_moving() {
                arrive(&os);
                scene = Scene::new();
                with_pen(|pen| os.draw_panel(&mut scene, rect, 1.0, pointer, pen));
            }
            let any = |xs: [f32; 2], ys: (f32, f32)| {
                (scene.shapes.iter()).any(|s| {
                    let [a, b] = s.bounds();
                    near_tile(a, b, xs, ys)
                })
            };
            (any([left, right], below), any([left, right], system))
        };
        let shown = (true, false);
        let facts = (false, true);
        let middle = |[x0, x1]: [f32; 2]| Point::new((x0 + x1) / 2.0, sheet::BAND / 2.0);
        let on = middle(figures[0]);
        let on_them = Point::new(on.x, below.1 - 4.0);
        assert_eq!(stats(Some(on_them)), facts, "not from the tiles");
        assert_eq!(stats(Some(on)), facts, "not before the pointer has rested");
        let dwell = os.next_change(&Zoned::now()).unwrap();
        assert!(dwell <= DWELL + Duration::from_millis(5), "{dwell:?}");
        assert_eq!(stats(None), facts, "it left before that");
        assert_eq!(stats(Some(on)), facts, "and rests anew");
        rest(&os);
        assert_eq!(stats(Some(on)), shown);
        assert_eq!(stats(Some(on_them)), shown, "the pointer moved onto them");
        assert_eq!(stats(None), shown, "the grace");
        let grace = os.next_change(&Zoned::now()).unwrap();
        assert!(grace <= GRACE + Duration::from_millis(5), "{grace:?}");
        os.stats_until
            .set(Some(Instant::now() - Duration::from_millis(1)));
        assert_eq!(stats(None), facts, "the grace over");
        let next = os.next_change(&Zoned::now());
        assert!(
            next.is_none_or(|d| d == COMING),
            "the logo's, if any: {next:?}"
        );
        assert_eq!(stats(Some(middle(figures[1]))), facts, "the packages");
    }

    /// Without the groups every desktop account is in, those that
    /// administer the system first and a service's next; and on the tile a
    /// chip for each, whole, with the rest counted where the line is short.
    #[test]
    fn the_groups_told_are_the_ones_that_set_the_user_apart() {
        let groups: Vec<String> = [
            "users", "power", "docker", "games", "video", "audio", "wheel",
        ]
        .map(String::from)
        .to_vec();
        let told = told_groups(&groups);
        let want = [
            ("wheel", GroupKind::Admin),
            ("docker", GroupKind::Service),
            ("games", GroupKind::Other),
        ];
        assert_eq!(told, want);
        // The chips' tints, by their left and right edges.
        let chips = |x1: f32| {
            let mut scene = Scene::new();
            with_pen(|pen| {
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                let color = Rgba::from_hex(0xffffff, 1.0);
                group_chips(&mut s, (10.0, x1), 20.0, &groups, color);
            });
            (scene.shapes.iter())
                .map(|s| s.bounds())
                .filter(|[a, b]| b.y - a.y == CHIP.0)
                .map(|[a, b]| (a.x, b.x))
                .collect::<Vec<_>>()
        };
        let all = chips(400.0);
        assert_eq!(all.len(), 3);
        assert!(all.windows(2).all(|w| w[1].0 - w[0].1 == CHIP.2), "{all:?}");
        // Short of the third, the second makes way for the count too where
        // both don't fit, and no chip passes the line's end.
        let short = chips(all[1].1 + 1.0);
        assert!(short.len() < 3 && !short.is_empty(), "{short:?}");
        assert!(short.iter().all(|c| c.1 <= all[1].1 + 1.0), "{short:?}");
        assert_eq!(short[0], all[0]);
    }

    /// A fact with a note has it under its value, on a line of the
    /// system's tile that is higher for it, which pushes the hardware's
    /// tile and the panel's foot down by as much.
    #[test]
    fn a_note_stands_under_its_fact_on_a_higher_line() {
        let fact = |name, note: &str| (name, "x".to_owned(), note.to_owned());
        let plain = [fact("a", ""), fact("b", ""), fact("c", ""), fact("d", "")];
        let one = [
            fact("a", ""),
            fact("b", "+ y"),
            fact("c", ""),
            fact("d", ""),
        ];
        let both = [
            fact("a", "+ y"),
            fact("b", "+ y"),
            fact("c", "+ y"),
            fact("d", ""),
        ];
        assert_eq!((noted(&plain), noted(&one), noted(&both)), (0, 1, 2));
        let [_, system, hardware] = tiles(4, 0);
        let [_, higher, lower] = tiles(4, 1);
        assert_eq!(higher.1 - system.1, NOTE);
        assert_eq!((lower.0 - hardware.0, lower.1 - hardware.1), (NOTE, NOTE));
        // The tile drawn is as high as the layout has it, and the note is
        // written lower than its fact's value.
        let drawn = |facts: &[Fact]| {
            let mut scene = Scene::new();
            with_pen(|pen| {
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                cells(
                    &mut s,
                    system.0,
                    "System",
                    facts,
                    Rgba::from_hex(0xffffff, 1.0),
                );
            });
            let [a, b] = scene.shapes[0].bounds();
            (b.y - a.y, scene.shapes.len())
        };
        let (flat, shapes) = drawn(&plain);
        let (high, more) = drawn(&one);
        assert_eq!(high - flat, NOTE);
        assert!(more > shapes, "the note is written");
    }

    /// With the pointer on the picture, it shows large from the small one's
    /// corner, over the tiles; off it, and without a picture, only small.
    #[test]
    fn the_picture_shows_large_under_the_pointer() {
        let os = read_arch();
        let path = Path::new("/nowhere/.face");
        let written = std::time::SystemTime::UNIX_EPOCH;
        if let Some((_, info)) = &mut *os.info.borrow_mut() {
            info.face = Some((path.to_owned(), written));
        }
        for side in [FACE, FACE_LARGE] {
            let px = side as usize;
            face::made(
                path,
                written,
                px,
                Pixmap::new((px, px), vec![255; px * px * 4]),
            );
        }
        let (w, h) = os.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        // The squares drawn, by how far across they are.
        let squares = |pointer| {
            let mut scene = Scene::new();
            with_pen(|pen| os.draw_panel(&mut scene, rect, 1.0, pointer, pen));
            let mut sides: Vec<f32> = (scene.shapes.iter())
                .map(|s| s.bounds())
                .map(|[a, b]| (b.x - a.x, b.y - a.y))
                .filter(|(w, h)| w == h && (*w == FACE || *w == FACE_LARGE))
                .map(|(w, _)| w)
                .collect();
            sides.sort_by(f32::total_cmp);
            sides
        };
        let on = with_pen(|pen| {
            let mut none = Scene::new();
            let s = Sheet::new(&mut none, pen, rect[0], os.size, 1.0).wide(WIDTH);
            Point::new(s.left() + PAD + FACE / 2.0, sheet::BAND + USER / 2.0)
        });
        assert_eq!(squares(None), [FACE]);
        assert_eq!(squares(Some(on)), [FACE, FACE_LARGE]);
        let beside = Point::new(on.x + FACE, on.y);
        assert_eq!(squares(Some(beside)), [FACE]);
    }

    /// The pointer has rested where it is for as long as the statistics
    /// wait for it.
    fn rest(os: &Os) {
        os.rested.set(Some(Instant::now() - DWELL));
    }

    /// The statistics are where they were on their way to.
    fn arrive(os: &Os) {
        os.up.set(if os.stats.get() { 1.0 } else { 0.0 });
    }

    /// On their way up, the statistics and the tiles both show, each as
    /// faint as the other is clear, and the statistics below their place;
    /// the way takes [`TURN`], and the panel asks for frames throughout.
    #[test]
    fn the_statistics_rise_into_the_tiles_place_as_the_tiles_fade() {
        let os = os("distro");
        let (w, h) = os.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let on = with_pen(|pen| {
            let mut none = Scene::new();
            let s = Sheet::new(&mut none, pen, rect[0], os.size, 1.0).wide(WIDTH);
            let [x0, x1] = s.pair_figure(0);
            Point::new((x0 + x1) / 2.0, sheet::BAND / 2.0)
        });
        let [_, system, hardware] = os.tiles(HARDWARE_ROWS + monitors().len().max(1));
        // The tops of the shapes as high as both tiles together: the
        // statistics' tile, wherever it is on its way.
        let tile_tops = |os: &Os| {
            let mut scene = Scene::new();
            with_pen(|pen| os.draw_panel(&mut scene, rect, 1.0, Some(on), pen));
            (scene.shapes.iter())
                .map(|s| s.bounds())
                .filter(|[a, b]| (b.y - a.y - (hardware.1 - system.0)).abs() < 0.5)
                .map(|[a, _]| a.y)
                .collect::<Vec<_>>()
        };
        assert!(tile_tops(&os).is_empty(), "the pointer has only just come");
        assert!(!os.panel_moving());
        rest(&os);
        assert!(tile_tops(&os).is_empty(), "the way starts at this draw");
        assert!(os.panel_moving());
        os.stepped.set(Some(Instant::now() - TURN / 2));
        let [top] = tile_tops(&os)[..] else {
            panic!("the statistics' tile alone")
        };
        assert!(top > system.0 && top < system.0 + RISE, "{top}");
        assert!(os.panel_moving());
        os.stepped.set(Some(Instant::now() - TURN));
        assert_eq!(tile_tops(&os), [system.0]);
        assert!(!os.panel_moving());
        os.panel_closed();
        assert_eq!((os.stats.get(), os.up.get()), (false, 0.0));
    }

    /// The panel's tiles, by their tops and bottoms down it, drawn with the
    /// pointer at `pointer`, at rest there: every shape as wide as the
    /// panel's lines.
    fn tiles_drawn(os: &Os, pointer: Option<Point>) -> (Vec<(f32, f32)>, Scene) {
        let (w, h) = os.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        with_pen(|pen| os.draw_panel(&mut Scene::new(), rect, 1.0, pointer, pen));
        rest(os);
        with_pen(|pen| os.draw_panel(&mut Scene::new(), rect, 1.0, pointer, pen));
        arrive(os);
        let mut scene = Scene::new();
        let (left, right) = with_pen(|pen| {
            os.draw_panel(&mut scene, rect, 1.0, pointer, pen);
            let mut none = Scene::new();
            let s = Sheet::new(&mut none, pen, rect[0], os.size, 1.0).wide(WIDTH);
            (s.left(), s.right())
        });
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        let mut tiles: Vec<(f32, f32)> = (scene.shapes.iter())
            .map(|s| s.bounds())
            .filter(|[a, b]| near(a.x, left) && near(b.x, right))
            .map(|[a, b]| (a.y, b.y))
            .collect();
        tiles.sort_by(|a, b| a.0.total_cmp(&b.0));
        (tiles, scene)
    }

    /// Every fact the band leaves, two to a line, in the system's tile
    /// under the band, and the hardware's tile a space under it, at the
    /// panel's foot: a fact more than the system's lines hold would push
    /// its tile into the hardware's.
    #[test]
    fn the_system_s_tile_holds_the_facts_the_band_leaves_and_the_hardware_s_follows() {
        let os = os("distro");
        let (tiles, _) = tiles_drawn(&os, None);
        let [user, system, hardware] = tiles[..] else {
            panic!("{tiles:?}")
        };
        assert_eq!((user.0, user.1), (sheet::BAND, sheet::BAND + USER));
        assert_eq!(system.0, user.1 + SPACE, "under the user's");
        assert_eq!(hardware.0, system.1 + SPACE, "{tiles:?}");
        assert_eq!(hardware.1 + FOOT, os.panel_size().1);
    }

    /// The statistics' tile, drawn with the pointer on the uptime, by its
    /// top and its bottom, and the shapes on it, each by its top and its
    /// bottom, from the top down.
    fn on_the_statistics(os: &Os) -> ((f32, f32), Vec<(f32, f32)>) {
        let on = with_pen(|pen| {
            let mut none = Scene::new();
            let s = Sheet::new(&mut none, pen, Point::new(0.0, 0.0), os.size, 1.0).wide(WIDTH);
            let [x0, x1] = s.pair_figure(0);
            Point::new((x0 + x1) / 2.0, sheet::BAND / 2.0)
        });
        let (tiles, scene) = tiles_drawn(os, Some(on));
        let [_, tile] = tiles[..] else {
            panic!("{tiles:?}")
        };
        let mut on_it: Vec<(f32, f32)> = (scene.shapes.iter())
            .map(|s| s.bounds())
            .filter(|[a, b]| a.y > tile.0 + 0.5 && b.y < tile.1 - 0.5)
            .map(|[a, b]| (a.y, b.y))
            .collect();
        on_it.sort_by(|a, b| a.0.total_cmp(&b.0));
        (tile, on_it)
    }

    /// The tile in the place of both is higher than the statistics, which
    /// stand in its middle, and what the journal says in their place where
    /// it lists no boots stands in its middle too.
    #[test]
    fn the_statistics_and_what_stands_for_them_keep_to_their_tile_s_middle() {
        let os = os("distro");
        let now = jiff::Timestamp::now().as_microsecond();
        let hour = 3_600_000_000;
        boots::answered(Some(vec![
            (now - 30 * hour, now - 20 * hour),
            (now - hour, now),
        ]));
        let (tile, on_it) = on_the_statistics(&os);
        let middle = (tile.0 + tile.1) / 2.0;
        let top = on_it.iter().map(|s| s.0).fold(f32::MAX, f32::min);
        let bottom = on_it.iter().map(|s| s.1).fold(f32::MIN, f32::max);
        let drawn = (top + bottom) / 2.0;
        assert!((middle - drawn).abs() < 10.0, "{drawn} for {middle}");
        boots::answered(None);
        let (tile, on_it) = on_the_statistics(&os);
        let middle = (tile.0 + tile.1) / 2.0;
        // Under the statistics' name, which keeps its place.
        let said = on_it.last().map(|s| (s.0 + s.1) / 2.0);
        assert!(
            said.is_some_and(|y| (middle - y).abs() < 6.0),
            "{said:?} for {middle}"
        );
    }

    /// The time alone on the day of the boot, its weekday within six days,
    /// and its date before that.
    #[test]
    fn the_uptime_says_since_when_by_the_time_the_weekday_or_the_date() {
        // A Sunday.
        let now: Zoned = "2026-11-29T12:22:00+00:00[UTC]".parse().unwrap();
        let hours = |h: u64| h * 3600;
        assert_eq!(since(hours(2), &now), "since 10:22");
        assert_eq!(since(hours(13), &now), "since Sat 23:22", "yesterday");
        assert_eq!(since(hours(5 * 24 + 20), &now), "since Mon 16:22");
        assert_eq!(since(hours(6 * 24), &now), "since 23 Nov");
        assert_eq!(since(u64::MAX, &now), "", "before time began");
    }

    /// On the line under the graph, as the system's graphs tell theirs.
    #[test]
    fn the_statistics_tell_the_day_under_the_pointer_or_the_two_weeks() {
        let day = |hours: f32, date: &str| ('T', hours, date.to_owned());
        let stats = boots::Stats {
            days: vec![day(16.85, "Thu 5 Nov"), day(0.0, "Fri 6 Nov")],
            up: 0.79,
            average: 0,
            longest: (0, String::new()),
            since: (String::new(), 0),
        };
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(readout(&stats, Some(0)), pair("Thu 5 Nov", "16h 51min"));
        assert_eq!(readout(&stats, Some(1)), pair("Fri 6 Nov", "off"));
        assert_eq!(readout(&stats, None), pair("last 2 days", "79% up"));
    }

    /// Whether `[a, b]` is the tile across `xs` from `ys.0` to `ys.1`.
    fn near_tile(a: Point, b: Point, xs: [f32; 2], ys: (f32, f32)) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        near(a.x, xs[0]) && near(b.x, xs[1]) && near(a.y, ys.0) && near(b.y, ys.1)
    }

    #[test]
    fn without_its_icon_the_logo_is_a_ring_and_the_panel_draws_on_its_card() {
        let os = os("distro");
        let mut scene = Scene::new();
        with_pen(|pen| os.draw(&mut scene, Point::new(20.0, 14.0), pen));
        assert!(!scene.shapes.is_empty());
        let (w, h) = os.panel_size();
        assert_eq!(w, WIDTH);
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let mut scene = Scene::new();
        with_pen(|pen| os.draw_panel(&mut scene, rect, 1.0, None, pen));
        for shape in &scene.shapes {
            let [a, b] = shape.bounds();
            assert!(a.x >= -1.0 && a.y >= -1.0 && b.x <= w + 1.0 && b.y <= h + 1.0);
        }
    }
}
