//! The operating system's logo on the bar, and its panel, which tells of the
//! system, its hardware and tonish, as a fetch program would, in tiles as
//! the system's and the GPU's panels have them.
//!
//! The logo is the icon os-release names, from the icon theme, so that every
//! distribution brings its own, drawn in its colour or one of the scheme's
//! by its shape, or in its own colours. What the panel tells is read from
//! `/etc`, `/proc` and `/sys` at most every few seconds while it shows, and
//! what it tells of tonish from the About page's figures, which the shell
//! keeps up while the panel shows as it does while the page shows.

mod boots;
mod info;

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Bitmap, Circle, Pixmap, Point, Rgba, RoundedRect, Scene, Shape};

use super::sheet::{self, FACT, HEADER, PAD, SPACE, Sheet};
use super::{Align, Fit, Pen, Widget};
use crate::about;
use crate::config;
use crate::fonts::Family;
use crate::icons::symbols::Symbols;
use crate::icons::{self, Icon};
use crate::sync::lock;
use crate::theme::Theme;
use crate::units::duration;
use info::{Info, os_release, short_gpu};

pub(crate) use info::monitor_row;

pub const NAME: &str = "os";

/// The room on either side of the logo along the bar, at the shipped size.
const ROOM: f32 = 6.0;
/// The panel's width, as wide as the system's, for the names of the
/// hardware.
const WIDTH: f32 = 380.0;
/// The facts on their tiles, two to a row, and the uptime's place among
/// them, which shows the boots' statistics under the pointer.
const FACTS: usize = 8;
const UPTIME: usize = 1;
/// A tile of rows: where its first row's line is on it, how far apart the
/// rows are, and the room under the last.
const FIRST: f32 = 40.0;
const ROW: f32 = 24.0;
const UNDER: f32 = 18.0;
const FOOT: f32 = 20.0;
/// The rows on the tile of tonish's figures, and those on the hardware's
/// before the monitors', which have a row each.
const TONISH_ROWS: usize = 5;
const HARDWARE_ROWS: usize = 4;
/// The boots' statistics, on a tile in place of the facts' under the
/// uptime's row, three rows of them, 170 high: its name's line, as a
/// fact's; its graph's top and bottom, and the line of the days' letters
/// under it; and its three figures' values and what they are, under them,
/// with the rules between them from and to.
const STATS_NAME: f32 = 15.0;
const CHART: (f32, f32) = (27.0, 82.0);
const LETTERS: f32 = 91.0;
const FIGURES: (f32, f32) = (122.0, 140.0);
const RULES: (f32, f32) = (108.0, 150.0);
/// How long the boots' statistics stay once the pointer has left the
/// uptime and them, for it to cross the gap between the two.
const GRACE: Duration = Duration::from_millis(250);
/// How long what the panel tells is kept before it is read again: its
/// figures change by the minute, and counting the packages reads a folder
/// of thousands.
const FRESH: Duration = Duration::from_secs(5);
/// How soon the bar is drawn again while the logo is on its way from the
/// icons' thread, whose nudge draws only the launcher's list again.
const COMING: Duration = Duration::from_millis(100);

/// Each monitor's row on the panel, as the shell last knew its monitors,
/// for the panel's size before it opens, which the About page's figures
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
    color: String,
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

    /// The colour the logo takes, none for its own.
    fn tint(&self, t: &Theme) -> Option<Rgba> {
        match self.color.as_str() {
            "own" => None,
            "distro" => Some(self.distro.unwrap_or(t.primary)),
            role => Some(t.role(role).unwrap_or(t.primary)),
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

    pub(super) fn card_size(&self) -> (f32, f32) {
        let hardware = HARDWARE_ROWS + monitors().len().max(1);
        let height = facts_bottom() + tile_height(hardware) + SPACE + tile_height(TONISH_ROWS);
        (self.grown(WIDTH), self.grown(height + FOOT))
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
        let (left, right) = (s.left(), s.right());
        let size = self.size;
        let g = |v| super::grown(size, v);
        let mark = |scene: &mut Scene, pen: &Pen, middle: Point, side: f32| {
            self.draw_logo(scene, middle, side * 1.1, (pen.scale, pen.theme), fade);
        };
        let words = (info.name.as_str(), info.user_host.as_str());
        sheet::marked_heading(
            s.scene,
            s.pen,
            p0,
            g,
            (left, right),
            mark,
            words,
            color,
            fade,
        );

        // The boots' statistics take the place of the facts under the
        // uptime's row while the pointer is on the uptime, or on them.
        let ([u0, u1], uy) = fact_at(&s, UPTIME);
        let below = (uy + FACT + SPACE, facts_bottom() - SPACE);
        let within = |x: (f32, f32), y: (f32, f32)| {
            pointer.is_some_and(|at| {
                (x.0..x.1).contains(&at.x) && (p0.y + s.g(y.0)..p0.y + s.g(y.1)).contains(&at.y)
            })
        };
        // Only the uptime brings them up; once up, they keep for as long as
        // the pointer is on them too.
        let on_them = self.stats.get() && within((left, right), below);
        let hot = within((u0, u1), (uy, uy + FACT)) || on_them;
        let now = Instant::now();
        if hot {
            self.stats_until.set(Some(now + GRACE));
        }
        let stats = hot || self.stats_until.get().is_some_and(|t| now < t);
        self.stats.set(stats);
        for (k, (name, value, note)) in info.facts().into_iter().enumerate() {
            let (xs, y) = fact_at(&s, k);
            if stats && y >= below.0 {
                continue;
            }
            s.colored_fact(xs, y, (name, &note), &value, color);
        }
        if stats {
            let now = s.pen.now.clone();
            uptime_stats(&mut s, below, color, &now, pointer);
        }

        let top = facts_bottom();
        let arch = std::env::consts::ARCH;
        let hardware = info.hardware(&monitors(), figures.gpu.as_deref());
        let memory = info.memory.share();
        let heading = ("Hardware", arch, s.ink(0.35));
        rows(&mut s, top, heading, &hardware, color, Some((3, memory)));
        let top = top + tile_height(hardware.len()) + SPACE;
        let version = format!("{} · {}", about::version(), build_profile());
        let heading = ("tonish", version.as_str(), s.faded(color));
        rows(&mut s, top, heading, &tonish(&figures), color, None);
    }
}

/// A tile with `rows` rows.
fn tile_height(rows: usize) -> f32 {
    FIRST + rows.saturating_sub(1) as f32 * ROW + UNDER
}

/// Where the facts' tiles end, down the layout.
fn facts_bottom() -> f32 {
    HEADER + FACTS.div_ceil(2) as f32 * (FACT + SPACE)
}

/// Fact `k`'s tile on `s`: from where to where across, and its top down
/// the layout.
fn fact_at(s: &Sheet, k: usize) -> ([f32; 2], f32) {
    let (left, right) = (s.left(), s.right());
    let half = (right - left - s.g(SPACE)) / 2.0;
    let x0 = left + (half + s.g(SPACE)) * (k % 2) as f32;
    ([x0, x0 + half], HEADER + (k / 2) as f32 * (FACT + SPACE))
}

/// A tile whose top is `top`, its title after a dot in `color` and a note
/// in its ink, and a row for each of `lines`, its name at the left and its
/// value at the right, a faint rule between two, or under row `meter.0` a
/// meter of its share `meter.1` in `color`.
fn rows(
    s: &mut Sheet,
    top: f32,
    (title, note, note_ink): (&str, &str, Rgba),
    lines: &[(String, String)],
    color: Rgba,
    meter: Option<(usize, f32)>,
) {
    let (left, right) = (s.left(), s.right());
    s.tile(left, right, top, top + tile_height(lines.len()));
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
    let (at, small) = (s.at(right - pad, top + 17.0), s.g(9.0));
    s.pen.write(s.scene, note, at, Align::End, small, note_ink);
    let (x0, x1) = (left + pad, right - pad);
    let (size, gap) = (s.g(10.5), s.g(12.0));
    for (k, (name, value)) in lines.iter().enumerate() {
        let y = top + FIRST + k as f32 * ROW;
        let (at, ink) = (s.at(x0, y), s.ink(0.5));
        s.pen.write(s.scene, name, at, Align::Start, size, ink);
        let room = x1 - x0 - s.pen.width(name, size) - gap;
        let value = s.pen.fit_in(Family::Sans, value, room, size);
        let (at, ink) = (s.at(x1, y), s.ink(0.92));
        s.pen.write(s.scene, &value, at, Align::End, size, ink);
        let under = s.p0.y + s.g(y + ROW / 2.0);
        if let Some((_, share)) = meter.filter(|(row, _)| *row == k) {
            let room = [Point::new(x0, under - 1.0), Point::new(x1, under + 1.0)];
            let (track, fill) = (s.ink(0.06), s.faded(color));
            sheet::draw_meter(s.scene, room, Some(share), track, fill);
        } else if k + 1 < lines.len() {
            let line = under;
            let color = s.ink(0.05);
            s.scene.push(renderer::RoundedRect {
                p0: Point::new(x0, line),
                p1: Point::new(x1, line + 1.0),
                radii: [0.0; 4],
                color,
            });
        }
    }
}

fn build_profile() -> &'static str {
    if env!("TONISH_PROFILE") == "release" {
        "release"
    } else {
        "debug"
    }
}

/// What the panel tells of tonish, from the About page's figures.
fn tonish(f: &about::Figures) -> Vec<(String, String)> {
    let (hash, dirty) = about::commit_hash();
    let built = match (hash.is_empty(), dirty) {
        (true, _) => about::built(),
        (false, false) => format!("{} · {hash}", about::built()),
        (false, true) => format!("{} · {hash}, changed", about::built()),
    };
    let monitors = match f.monitors.len() {
        0 => String::new(),
        1 => " on 1 monitor".to_owned(),
        n => format!(" on {n} monitors"),
    };
    let drawing = match &f.gpu {
        Some(gpu) if f.on == "gpu" => format!("on the GPU, {}", short_gpu(gpu)),
        _ => "on the CPU".to_owned(),
    };
    let memory = match f.gpu_own {
        Some((_, bytes)) if bytes > 0 => format!(
            "{:.0} MiB, {:.0} MiB on the GPU",
            f.mem.rss as f64 / 1024.0,
            bytes as f64 / (1u64 << 20) as f64
        ),
        _ => format!("{:.0} MiB", f.mem.rss as f64 / 1024.0),
    };
    [
        ("Built", built),
        ("Running", format!("{}{monitors}", about::running_for())),
        ("Drawing", drawing),
        (
            "Frames",
            format!("{} a second, {:.1} ms each", f.fps, f.frame_ms),
        ),
        ("Memory", memory),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .to_vec()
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
/// tinted in `color` as the facts' are: the hours up on each of the last
/// two weeks' days, how long a boot lasted on average, the longest uptime,
/// and how far back the journal goes.
fn uptime_stats(
    s: &mut Sheet,
    (top, bottom): (f32, f32),
    color: Rgba,
    now: &Zoned,
    pointer: Option<Point>,
) {
    let (left, right) = (s.left(), s.right());
    s.scene.push(RoundedRect {
        p0: s.at(left, top),
        p1: s.at(right, bottom),
        radii: [s.g(10.0); 4],
        color: color.faded(0.09 * s.fade),
    });
    let pad = s.g(PAD);
    let (x0, x1) = (left + pad, right - pad);
    let (small, note) = (s.g(9.5), s.g(8.5));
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
            let (at, ink) = (s.at(x0, (top + bottom) / 2.0), s.ink(0.5));
            s.pen.write(s.scene, why, at, Align::Start, small, ink);
            return;
        }
    };
    // A column a day, as high as the hours it was up of 24, today the last,
    // as the system's graphs draw theirs; the one under the pointer lit,
    // and its day told beside the title.
    let (c0, c1) = (s.p0.y + s.g(top + CHART.0), s.p0.y + s.g(top + CHART.1));
    let step = (x1 - x0) / stats.days.len() as f32;
    let w = (step * 0.6).max(0.75);
    let letters = s.p0.y + s.g(top + LETTERS + 6.0);
    let lit = pointer
        .filter(|p| (x0..x1).contains(&p.x) && (c0..letters).contains(&p.y))
        .map(|p| (((p.x - x0) / step) as usize).min(stats.days.len() - 1));
    // Beside the title, in two parts, the second in bold: the day under
    // the pointer and how long it was up, or the boots and the share up.
    let bold = s.pen.fonts.weighted(700);
    let (said, stressed) = readout(&stats, lit);
    let stress = match lit.map(|k| stats.days[k].1) {
        Some(hours) if hours > 0.0 => s.ink(0.95),
        Some(_) => s.ink(0.6),
        None => s.faded(color),
    };
    let face = crate::fonts::Face::Named(&bold);
    let size = if lit.is_some() { small } else { note };
    let at = s.at(x1, top + STATS_NAME);
    s.pen
        .write_in(face, s.scene, &stressed, at, Align::End, size, stress);
    let stressed_w = s.pen.width_in(face, &stressed, size) + s.g(5.0);
    let at = s.at(x1 - stressed_w, top + STATS_NAME);
    s.pen
        .write(s.scene, &said, at, Align::End, note, s.ink(0.5));
    let tiny = s.g(7.5);
    let (bright, dim) = (s.faded(color), s.faded(color.faded(0.55)));
    let last = stats.days.len() - 1;
    for (k, &(letter, hours, _)) in stats.days.iter().enumerate() {
        let on = lit == Some(k);
        let track = if on { s.ink(0.12) } else { s.ink(0.06) };
        let fill = if lit.is_none() || on { bright } else { dim };
        let x = x0 + k as f32 * step + (step - w) / 2.0;
        let column = |y0: f32, color: Rgba| RoundedRect {
            p0: Point::new(x, y0),
            p1: Point::new(x + w, c1),
            radii: [0.0; 4],
            color,
        };
        s.scene.push(column(c0, track));
        if hours > 0.0 {
            s.scene
                .push(column(c1 - (c1 - c0) * (hours / 24.0).min(1.0), fill));
        }
        let ink = if on || (lit.is_none() && k == last) {
            s.ink(0.85)
        } else {
            s.ink(0.35)
        };
        let at = s.at(x + w / 2.0, top + LETTERS);
        s.pen
            .write(s.scene, &letter.to_string(), at, Align::Middle, tiny, ink);
    }

    // Three figures side by side, each its value large and bold over what
    // it is, small, with a faint rule between two; the longest uptime, the
    // record, in the colour.
    let (longest, day) = &stats.longest;
    let (since, boots) = &stats.since;
    let figures = [
        (
            duration(stats.average),
            "a boot on average".to_owned(),
            s.ink(0.95),
        ),
        (
            duration(*longest),
            format!("longest, {day}"),
            s.faded(color),
        ),
        (
            format!("{boots} boots"),
            format!("since {since}"),
            s.ink(0.95),
        ),
    ];
    let third = (x1 - x0) / 3.0;
    let (big, caption) = (s.g(14.0), s.g(8.5));
    for (k, (value, what, ink)) in figures.iter().enumerate() {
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
        let value = s.pen.fit_in(face, value, room, big);
        let at = s.at(x + pad, top + FIGURES.0);
        s.pen
            .write_in(face, s.scene, &value, at, Align::Start, big, *ink);
        let what = s.pen.fit_in(Family::Sans, what, room, caption);
        let (at, faint) = (s.at(x + pad, top + FIGURES.1), s.ink(0.45));
        s.pen
            .write(s.scene, &what, at, Align::Start, caption, faint);
    }
}

/// What the statistics tell beside their title, in two parts, the second
/// stressed: day `lit`'s date and how long the machine was up then, or
/// without one, the boots and the share of the two weeks it was up.
fn readout(stats: &boots::Stats, lit: Option<usize>) -> (String, String) {
    match lit.and_then(|k| stats.days.get(k)) {
        Some((_, hours, date)) if *hours > 0.0 => (date.clone(), duration((hours * 3600.0) as u64)),
        Some((_, _, date)) => (date.clone(), "off".into()),
        None => (
            format!("{} boots ·", stats.boots),
            format!("{:.0}% up", stats.up * 100.0),
        ),
    }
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
        let (x, y) = sheet::BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        use crate::icons::symbols::Symbol;
        let info = self.info();
        let facts = info.facts();
        let value = |name: &str| {
            (facts.iter())
                .find(|(n, ..)| *n == name)
                .map_or_else(String::new, |(_, v, _)| v.clone())
        };
        // The logo's colour, by the role the settings name, which follows
        // the scheme the hover is drawn in.
        let tone = match self.color.as_str() {
            "distro" | "own" => self.distro.map_or(Tone::Accent, Tone::Own),
            "second" => Tone::Second,
            "alert" => Tone::Alert,
            "accent" => Tone::Accent,
            hex => crate::config::parse_color(hex).map_or(Tone::Accent, Tone::Own),
        };
        let day = info.uptime as f32 / 86400.0;
        Some(
            super::Hover::default()
                .item(Mark::Dot, tone, value("Kernel"))
                .meter(Mark::Symbol(Symbol::Clock), tone, day, value("Uptime"))
                .item(
                    Mark::Dot,
                    Tone::Faint,
                    format!("{} packages", value("Packages")),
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

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        // When the statistics' grace ends, as well as while the logo comes.
        let grace = (self.stats_until.get())
            .filter(|_| self.stats.get())
            .map(|t| t.saturating_duration_since(Instant::now()) + Duration::from_millis(5));
        let coming = self.waiting.get().then_some(COMING);
        grace.into_iter().chain(coming).min()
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
        let settings = config::Os {
            capsule: false,
            logo: "no-such-icon-anywhere".into(),
            color: color.into(),
        };
        let symbols = Symbols::from_config(&config::Config::default());
        Os::new(
            &settings,
            &symbols,
            13.0,
            Fit::new(Orientation::Horizontal, 28.0),
        )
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

    #[test]
    fn the_logo_takes_the_scheme_s_colour_or_its_own() {
        let t = Theme::builtin();
        assert_eq!(os("accent").tint(&t), Some(t.primary));
        assert_eq!(os("second").tint(&t), Some(t.secondary));
        let red = Rgba::from_hex(0xff0000, 1.0);
        assert_eq!(os("#ff0000").tint(&t), Some(red));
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

    /// The statistics take the place of the facts under the uptime's row
    /// once the pointer is on the uptime, and only the uptime brings them
    /// up. They stay while it is on them, and a grace after it leaves both,
    /// for it to cross the gap between the two.
    #[test]
    fn the_uptime_s_statistics_replace_the_facts_under_it_under_the_pointer() {
        let os = os("accent");
        let (w, h) = os.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let ((xs, y), (left, right)) = with_pen(|pen| {
            let mut scene = Scene::new();
            let s = Sheet::new(&mut scene, pen, rect[0], os.size, 1.0).wide(WIDTH);
            (fact_at(&s, UPTIME), (s.left(), s.right()))
        });
        let below = (y + FACT + SPACE, facts_bottom() - SPACE);
        // The tile in their place, as wide as the panel's lines and as high
        // as the three rows of facts it stands for, and whether the fact
        // under the uptime shows.
        let stats = |pointer| {
            let mut scene = Scene::new();
            with_pen(|pen| os.draw_panel(&mut scene, rect, 1.0, pointer, pen));
            let any = |xs: [f32; 2], ys: (f32, f32)| {
                (scene.shapes.iter()).any(|s| {
                    let [a, b] = s.bounds();
                    near_tile(a, b, xs, ys)
                })
            };
            let fact_below = (below.0, below.0 + FACT);
            (any([left, right], below), any(xs, fact_below))
        };
        let shown = (true, false);
        let facts = (false, true);
        let on = Point::new((xs[0] + xs[1]) / 2.0, y + FACT / 2.0);
        let on_them = Point::new(on.x, below.1 - 4.0);
        assert_eq!(stats(Some(on_them)), facts, "not from the facts below");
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
        assert_eq!(stats(Some(Point::new(on.x, 10.0))), facts);
    }

    #[test]
    fn the_statistics_tell_the_day_under_the_pointer_or_the_two_weeks() {
        let day = |hours: f32, date: &str| ('T', hours, date.to_owned());
        let stats = boots::Stats {
            days: vec![day(16.85, "Thu 5 Nov"), day(0.0, "Fri 6 Nov")],
            boots: 31,
            up: 0.79,
            average: 0,
            longest: (0, String::new()),
            since: (String::new(), 0),
        };
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(readout(&stats, Some(0)), pair("Thu 5 Nov", "16 h 51 min"));
        assert_eq!(readout(&stats, Some(1)), pair("Fri 6 Nov", "off"));
        assert_eq!(readout(&stats, None), pair("31 boots ·", "79% up"));
    }

    /// Whether `[a, b]` is the tile across `xs` from `ys.0` to `ys.1`.
    fn near_tile(a: Point, b: Point, xs: [f32; 2], ys: (f32, f32)) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        near(a.x, xs[0]) && near(b.x, xs[1]) && near(a.y, ys.0) && near(b.y, ys.1)
    }

    #[test]
    fn without_its_icon_the_logo_is_a_ring_and_the_panel_draws_on_its_card() {
        let os = os("accent");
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
