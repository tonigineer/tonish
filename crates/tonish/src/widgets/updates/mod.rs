//! Updates: on the bar, a box, with how many packages have updates on one
//! corner or after it, and a dot on another corner while there is news
//! unread. On its panel, how many wait, large, beside buttons that check
//! again and update every package but those left out, in a terminal on the
//! panel, which takes the keys, as sudo asks for the password, or in a
//! terminal app. Under them,
//! two pages: the packages, grouped by how much each changes, where a hover
//! swaps a package's versions for a pill that leaves it out or takes it
//! back; and Arch's news, which the panel opens on while some is unread,
//! and where a click unfolds an item under its title.
//!
//! Its panel moves to what a click shows rather than drawing it at once:
//! the pages slide, an item unfolds, a list glides, a row's versions and
//! its pill swap, the terminal fades in, all clipped to the card as it
//! grows or shrinks to fit.

mod check;
mod history;
mod term;
#[cfg(test)]
mod tests;
mod version;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};
use tracing::warn;

use super::hover::{self, Tone};
use super::icon_badge::{self, Inside};
use super::sheet::{self, INSET, PAD, SPACE, Sheet, Turning, clip};
use super::{Align, Card, Fit, Line, Pen, Pressed, Widget, grown};
use crate::config;
use crate::fonts::{Face, Family};
use crate::icons::symbols::{self, Symbol, Symbols};
use crate::looks::{self, Ink};
use crate::motion::ease;
use check::Updates;
pub(crate) use check::{changed, follow};
use term::Term;
use version::Level;

pub const NAME: &str = "updates";

/// Whether the system's update runs, on the panel or in a terminal app,
/// which a restart waits for.
pub fn running() -> bool {
    term::running() || term::in_app()
}

/// Whether the system's update runs on the panel, which a quit stops; a
/// terminal app runs on without tonish.
pub fn on_panel() -> bool {
    term::running()
}

/// Whether an update has ended well since the shell last asked, with the
/// settings closing its panel then: true once for each, so that the panel
/// opened again stays. The shell asks, since it alone closes a card.
pub(crate) fn to_close() -> bool {
    term::to_close()
}

/// Tests' update on the panel, ended with `code` as its thread ends one,
/// with When It Ends set to `ended`.
#[cfg(test)]
pub(crate) fn stand_in_end(code: i32, ended: config::UpdateEnd) {
    term::stand_in(Some(Term {
        command: "true".into(),
        lines: Vec::new(),
        done: None,
        size: (WIDTH, TALLEST),
    }));
    term::finish(code, ended);
}

/// The packages its hover names a row each: on the card, as many as its
/// rows, and with pictures, more, as their room is larger; and how many
/// letters of their names its line holds, about what a line of a hover
/// takes beside the count before it reaches across a monitor's third.
const CARD_PACKAGES: usize = 4;
const PICTURED_PACKAGES: usize = 5;
const LINE_NAMES: usize = 36;

/// Along the bar at the shipped size: the room before the count beside
/// the box, and at either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The count on the box's bottom-right corner, where the sound puts an app
/// on its speaker and Bluetooth a device on its rune: where one digit's
/// middle sits from the box's middle, as shares of the ink's height; its
/// size to the em, as a share of the box, since it is a mark on the icon
/// rather than text beside it, as the badges are shares of theirs; and the
/// width of its halo, as a share of its size.
const CORNER: (f32, f32) = (0.45, 0.34);
const DIGITS: f32 = 8.0 / 15.0;
const HALO: f32 = 0.11;
/// The panel at the shipped size: its width, as the other panels with two
/// figures have it, a button with a picture while the update runs, a
/// package's row, a group's heading over its packages and a news item's
/// row, and the room under the list.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const BUTTON: f32 = 30.0;
const PACKAGE: f32 = 27.0;
const HEADING: f32 = 24.0;
const NEWS: f32 = 44.0;
const FOOT: f32 = 16.0;
/// A package's row at the shipped size: the most its versions take, and
/// the pill that leaves it out or takes it back, wide enough for either
/// word in a monospaced font.
const VERSIONS: f32 = 180.0;
const PILL: (f32, f32) = (70.0, 18.0);
/// How long a row's versions take to give way to its pill, or its pill to
/// its versions, and how far either slides as it does, at the shipped size.
const SWAP: Duration = Duration::from_millis(160);
const SWAP_SLIDE: f32 = 6.0;
/// At the shipped size: the strip of the days' upgrades under the band at
/// the top, which holds the title and the figures as the other panels with
/// two figures have it, its top and its bottom; and where the line under
/// it starts that holds the tabs at its left and the buttons that check
/// again and update at its right, which the band leaves no room for.
const STRIP: (f32, f32) = (75.0, 97.0);
const TOP: f32 = 104.0;
/// A day's column on the strip, as a share of its place, how deep the area
/// under the columns is tinted, and how far the days the pointer is not on
/// are dimmed while it is on one.
const STRIP_COLUMN: f32 = 0.62;
const STRIP_WASH: f32 = 0.13;
const STRIP_DIM: f32 = 0.4;
/// At the shipped size: the button that checks again, and Update's width.
const CHECK: f32 = 24.0;
const UPDATE: f32 = 70.0;
/// The tabs' line at the shipped size: how high it is, down to the line
/// under it, the middle of its words and buttons down from its top, the
/// tabs' words' size, and the room between two.
const TABS: f32 = 28.0;
const TAB_MIDDLE: f32 = 13.0;
const TAB: f32 = 10.0;
const TAB_GAP: f32 = 18.0;
/// Where the pages' lists start down the panel, under the tabs' line, and
/// the room their rows keep in from its sides, at the shipped size.
const LIST: f32 = TOP + TABS + 6.0;
const ROW_PAD: f32 = 8.0;
/// How high a line of the terminal is, as a share of its text's size.
const TERM_LINE: f32 = 4.0 / 3.0;
/// The lists at the shipped size: the panel's height at most, the GPU's
/// panel's, so that it stays wider than it is tall as the others do; how
/// far a notch of the wheel scrolls; and how far a list fades at its top
/// and at its bottom where more of it lies beyond.
const TALLEST: f32 = 358.0;
const NOTCH: f32 = 48.0;
const EDGE: (f32, f32) = (14.0, 18.0);
/// The news at the shipped size: the room under an item unfolded, and an
/// item's text, its sizes and lines, and how wide.
const UNFOLDED_FOOT: f32 = 12.0;
const HEADLINE: (f32, f32) = (12.0, 17.0);
const BODY: (f32, f32) = (11.0, 16.0);
const CODE: (f32, f32) = (10.5, 14.0);
const TEXT_W: f32 = WIDTH - 2.0 * INSET - 2.0 * ROW_PAD - 12.0;
/// How long a change on the panel takes to show.
const MOTION: Duration = sheet::TURN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Packages,
    News,
}

impl Page {
    const ALL: [Page; 2] = [Page::Packages, Page::News];

    /// What its tab says.
    fn word(self) -> &'static str {
        match self {
            Page::Packages => "Packages",
            Page::News => "News",
        }
    }
}

/// A group of the packages' list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// The packages to update, by how much they change.
    Level(Level),
    /// The packages left out of the update, whatever they change.
    LeftOut,
}

impl Group {
    /// Its heading's name.
    fn name(self) -> &'static str {
        match self {
            Group::Level(Level::Major) => "MAJOR",
            Group::Level(Level::Minor) => "MINOR",
            Group::Level(Level::Patch) => "PATCH",
            Group::Level(Level::Rebuild) => "REBUILD",
            Group::LeftOut => "LEFT OUT",
        }
    }

    /// Its colour on `s`, faded in, which its heading's dot and its new
    /// versions' tails take: the scheme's, or the one of `own` where the
    /// settings give the levels colours of their own. Those left out stay
    /// faint, whatever their level.
    fn color(self, s: &Sheet, own: &config::UpdatesColors) -> Rgba {
        let theme = s.pen.theme;
        let (mine, scheme) = match self {
            Group::Level(Level::Major) => (own.major, theme.bad),
            Group::Level(Level::Minor) => (own.minor, theme.alert),
            Group::Level(Level::Patch) => (own.patch, theme.good),
            Group::Level(Level::Rebuild) => (own.rebuild, theme.on_surface.alpha(0.62)),
            Group::LeftOut => return s.ink(0.32),
        };
        s.faded(if own.custom {
            mine.resolve(theme, scheme)
        } else {
            scheme
        })
    }
}

/// What the packages' list holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Entry {
    /// A group's heading, with how many packages it holds.
    Heading(Group, usize),
    /// The package in that place in the updates, in its group.
    Package(usize, Group),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Updater {
    size: f32,
    k: f32,
    /// The icons' box, which its picture on the bar fills.
    side: f32,
    /// How the bar shows the count, and its colour, the accent's where
    /// none.
    count: config::CountStyle,
    color: config::Paint,
    /// Whether it shows Arch's news, on a page of the panel's own and as a
    /// dot on the bar.
    news: bool,
    colors: config::UpdatesColors,
    /// The update that Update runs, and the terminal it shows in on the
    /// panel.
    update: config::UpdateSettings,
    terminal: config::UpdateTerminal,
    /// What runs the update in a terminal app: the launcher's
    /// `run.terminal`, one terminal for the desktop.
    terminal_app: String,
    page: Cell<Page>,
    turned: Turning<Page>,
    /// Whether the panel chose its page since it opened, which it does
    /// once, for the news where some is unread.
    opened: Cell<bool>,
    /// The news item unfolded, by its place, and the one before, folding
    /// while it unfolds.
    article: Cell<Option<usize>>,
    unfolded: Cell<Option<(Option<usize>, Instant)>>,
    /// Each page's list's scroll, the packages' and then the news', kept
    /// while the panel is open.
    scrolls: [Scroll; 2],
    /// The package whose row the pointer is on, by its place, and since
    /// when its versions give way to its pill; and the one the pointer was
    /// on before, since when its pill gives way to its versions again.
    hovered: Cell<Option<(usize, Instant)>>,
    unhovered: Cell<Option<(usize, Instant)>>,
    /// Since when the terminal shows, or the pages again, fading in.
    viewed: Cell<Option<Instant>>,
    /// Whether the panel showed the terminal when it last drew, none since
    /// it opened: the terminal comes and goes at a press, and goes at the
    /// update's end too, which fades the pages in as a press does.
    showed: Cell<Option<bool>>,
    /// Each news item's text in lines, by its link, laid out once.
    bodies: RefCell<HashMap<String, Body>>,
}

/// How far a page's list is scrolled, at the shipped size, and where from
/// it glides there.
#[derive(Clone, Debug, Default, PartialEq)]
struct Scroll {
    to: Cell<f32>,
    from: Cell<(f32, Option<Instant>)>,
}

impl Scroll {
    /// How far it is scrolled now, on the way to where it goes.
    fn now(&self) -> f32 {
        let (from, since) = self.from.get();
        from + (self.to.get() - from) * progress(since)
    }

    fn glide(&self, to: f32) {
        self.from.set((self.now(), Some(Instant::now())));
        self.to.set(to);
    }

    fn reset(&self) {
        self.to.set(0.0);
        self.from.set((0.0, None));
    }
}

/// A news item's text laid out in lines, each at its offset down from the
/// top at the shipped size, and how high it all is.
#[derive(Clone, Debug, PartialEq)]
struct Body {
    marks: Vec<(f32, Mark, String)>,
    height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    /// The title, whole, where the row cut it.
    Headline,
    Text,
    /// A line of a list's item, the first with its bullet.
    Item(bool),
    Code,
    /// The box behind lines of code, this high.
    Block(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Tab(Page),
    Check,
    Update,
    /// A package's row, and the pill in its versions' place that leaves
    /// it out of the update, or takes it in again.
    Row(usize),
    Exclude(usize),
    News(usize),
    /// The button on an unfolded item's row that opens it in the browser.
    Browser(usize),
    Stop,
    Back,
    /// A day's place on the strip, which tells of that day while the
    /// pointer is on it, and does nothing pressed.
    Day(usize),
}

/// How long a line of `text` is at `size`, guessed without the font, as
/// the bar is laid out without one.
fn text_w(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.6
}

/// The keys typed while the update runs, as a terminal sends them. Escape
/// closes the panel instead, which leaves it running.
pub(crate) fn key(key: engine::Key) -> bool {
    use engine::Key;
    if !term::running() {
        return false;
    }
    let text = match key {
        Key::Char(c) => c.to_string(),
        Key::Enter | Key::ShiftEnter => "\r".into(),
        Key::Backspace => "\u{7f}".into(),
        Key::Tab => "\t".into(),
        Key::Up => "\u{1b}[A".into(),
        Key::Down => "\u{1b}[B".into(),
        Key::Right => "\u{1b}[C".into(),
        Key::Left => "\u{1b}[D".into(),
        Key::Delete => "\u{1b}[3~".into(),
        _ => return false,
    };
    term::input(&text);
    true
}

/// `text` in `color` with its start at `at`, `size` to the em, inside a
/// halo in the bar's colour that cuts what lies under it away from each
/// letter. The halo is the same text stamped round it, since an `Outline` of
/// a `Text` follows the coverage its distance reproduces rather than the
/// glyph, and has no `sdf`, which would draw every frame with it on the CPU.
/// The stamps keep to whole physical pixels, as the text does, so that no
/// side of the halo rounds away.
fn write_haloed(scene: &mut Scene, pen: &mut Pen, text: &str, at: Point, size: f32, color: Rgba) {
    let (halo, scale, surface) = (HALO * size, pen.scale, pen.theme.surface);
    let on_pixels = |v: f32| (v * scale).round() / scale;
    for i in 0..8 {
        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let off = Point::new(at.x + on_pixels(halo * cos), at.y + on_pixels(halo * sin));
        pen.write(scene, text, off, Align::Start, size, surface);
    }
    pen.write(scene, text, at, Align::Start, size, color);
}

/// `text` in lines no wider than `width` in `face` at `size`.
fn wrap(pen: &mut Pen, face: Face, text: &str, width: f32, size: f32) -> Vec<String> {
    crate::fonts::wrap(text, width, |line| pen.width_in(face, line, size))
}

/// The packages to update: those not left out.
fn waiting(u: &Updates) -> Vec<&check::Package> {
    let ignored = check::ignored();
    (u.packages.iter())
        .filter(|p| !ignored.contains(&p.name))
        .collect()
}

fn counted(u: &Updates) -> usize {
    waiting(u).len()
}

/// Whether Update starts the update: some wait, and none runs already, as
/// one in a terminal app may while the panel shows its pages.
fn can_update(u: &Updates) -> bool {
    counted(u) > 0 && !running()
}

/// The packages in their groups, each group with the places in
/// `u.packages` of its packages, in their order: the levels, the most
/// first, and then those `ignored` leaves out. No group is empty.
fn groups(u: &Updates, ignored: &[String]) -> Vec<(Group, Vec<usize>)> {
    let group = |p: &check::Package| {
        if ignored.contains(&p.name) {
            Group::LeftOut
        } else {
            Group::Level(version::level(&p.old, &p.new))
        }
    };
    (Level::ALL.map(Group::Level).into_iter())
        .chain([Group::LeftOut])
        .map(|g| {
            let places = (u.packages.iter().enumerate())
                .filter(|(_, p)| group(p) == g)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            (g, places)
        })
        .filter(|(_, places)| !places.is_empty())
        .collect()
}

/// The packages' list: each heading and row with its top down the list,
/// and how high it all is, at the shipped size.
fn entries(u: &Updates) -> (Vec<(f32, Entry)>, f32) {
    let mut entries = Vec::new();
    let mut y = 0.0;
    for (group, places) in groups(u, &check::ignored()) {
        entries.push((y, Entry::Heading(group, places.len())));
        y += HEADING;
        for i in places {
            entries.push((y, Entry::Package(i, group)));
            y += PACKAGE;
        }
    }
    (entries, y)
}

/// How many of the packages with updates are left out.
fn left_out(u: &Updates) -> usize {
    u.packages.len() - counted(u)
}

/// What the top says: under the title, when the packages were checked; the
/// packages' figure, how many wait or that none do, with how many of them
/// the AUR's are and how many are left out under it; and the history's,
/// how many were upgraded in the strip's days, in how many runs, or on the
/// day `lit` the pointer is on.
struct Top {
    checked: String,
    packages: (String, String),
    history: (String, String),
}

fn top(u: &Updates, lit: Option<usize>) -> Top {
    let n = counted(u);
    let count = match (n, &u.checked) {
        (0, Some(_)) => "Up to date".to_owned(),
        (0, None) => "–".to_owned(),
        (n, _) => n.to_string(),
    };
    let aur = waiting(u).iter().filter(|p| p.aur).count();
    let out = left_out(u);
    // In few words, as a figure's line has the room of its column, which a
    // monospaced font fills at about 20 letters.
    let under = match (aur, out) {
        _ if n == 0 && u.checked.is_none() => "not checked yet".to_owned(),
        (0, 0) if n == 0 => "nothing waits".to_owned(),
        (0, 0) => "none from the AUR".to_owned(),
        (aur, 0) => format!("{aur} from the AUR"),
        (0, out) => format!("{out} left out"),
        (aur, out) => format!("{aur} AUR · {out} left out"),
    };
    let checked = match (u.checking, &u.checked) {
        (true, _) => "checking…".to_owned(),
        (false, Some(at)) => format!("checked {at}"),
        (false, None) => "not checked yet".to_owned(),
    };
    let runs = |n: u32| {
        if n == 1 {
            "1 run".to_owned()
        } else {
            format!("{n} runs")
        }
    };
    let history = match (&u.history, lit) {
        (None, _) => ("–".to_owned(), "no pacman log".to_owned()),
        (Some(h), Some(k)) if k < h.days.len() => {
            let (date, packages, started) = h.days[k];
            let day = date.strftime("%-d %b").to_string();
            // A day's upgrades may belong to a run that began the day
            // before, which counts there.
            let under = match started {
                0 => day,
                n => format!("{day} · {}", runs(n)),
            };
            (packages.to_string(), under)
        }
        (Some(h), _) => {
            let under = format!("{} · {} days", runs(h.runs()), h.days.len());
            (h.packages().to_string(), under)
        }
    };
    Top {
        checked,
        packages: (count, under),
        history,
    }
}

/// How many packages wait, "2 updates", or that none do, as the hover
/// heads with it.
fn how_many(u: &Updates) -> String {
    match (counted(u), &u.checked) {
        (0, Some(_)) => "up to date".to_owned(),
        (0, None) => "not checked yet".to_owned(),
        (1, _) => "1 update".to_owned(),
        (n, _) => format!("{n} updates"),
    }
}

/// The names of `waiting`, the AUR's marked, as many as fit in
/// [`LINE_NAMES`] letters and one at the least, then how many more wait.
fn names(waiting: &[&check::Package]) -> String {
    let name = |p: &check::Package| {
        if p.aur {
            format!("{} (AUR)", p.name)
        } else {
            p.name.clone()
        }
    };
    let mut line = String::new();
    let mut shown = 0;
    for p in waiting {
        let next = name(p);
        let more = waiting.len() - shown - 1;
        let tail = if more > 0 {
            more.to_string().len() + 3
        } else {
            0
        };
        let wanted = line.chars().count() + 2 + next.chars().count() + tail;
        if shown > 0 && wanted > LINE_NAMES {
            break;
        }
        if shown > 0 {
            line.push_str(", ");
        }
        line.push_str(&next);
        shown += 1;
    }
    match waiting.len() - shown {
        0 => line,
        more => format!("{line} +{more}"),
    }
}

/// `old` to `new` as a hover's row writes it, shortened where `short`
/// unless that leaves the two the same, as a rebuild's are.
fn versions(old: &str, new: &str, short: bool) -> String {
    let (o, n) = (version::short(old), version::short(new));
    if short && o != n {
        format!("{o} → {n}")
    } else {
        format!("{old} → {new}")
    }
}

/// Its hover's card in `u`: how many wait, with when they were
/// checked; a row for each of the first `most`, their versions whole in
/// the `pictures` form and shortened in the card; and the news unread,
/// which the pictures form names even where none is.
fn hover_of(u: &Updates, most: usize, pictures: bool) -> Card {
    let news = unread(u);
    // Room for the news under the packages, as the card's rows run out.
    let most = if news > 0 && !pictures {
        most - 1
    } else {
        most
    };
    let card = Card::new(how_many(u)).aside(top(u, None).checked);
    let card = (waiting(u).into_iter().take(most)).fold(card, |card, p| {
        let (label, tone) = if p.aur {
            (format!("{} · AUR", p.name), Tone::Second)
        } else {
            (p.name.clone(), Tone::Accent)
        };
        let value = versions(&p.old, &p.new, !pictures);
        card.row(hover::Mark::Symbol(Symbol::Package), tone, label, value)
    });
    let (tone, news) = match news {
        0 if pictures => (Tone::Faint, "nothing unread".to_owned()),
        0 => return card,
        n => (Tone::Alert, format!("{n} unread")),
    };
    card.row(hover::Mark::Symbol(Symbol::News), tone, "News", news)
}

/// The news items not read yet.
fn unread(u: &Updates) -> usize {
    u.news.iter().filter(|n| !check::read(&n.link)).count()
}

/// `x` across and `y` down from the panel's corner at the shipped size,
/// on the monitor.
fn pt(s: &Sheet, x: f32, y: f32) -> Point {
    Point::new(s.p0.x + s.g(x), s.p0.y + s.g(y))
}

/// The box of `hit` among `hits`, at the shipped size.
fn rect_of(hits: &[(Hit, [f32; 4])], hit: Hit) -> [f32; 4] {
    (hits.iter())
        .find(|(h, _)| *h == hit)
        .map_or([0.0; 4], |&(_, r)| r)
}

/// `symbol` in `ink`, in the middle of `rect` on the monitor.
fn icon_in(s: &mut Sheet, rect: [Point; 2], symbol: Symbol, ink: Rgba) {
    let c = Point::new((rect[0].x + rect[1].x) / 2.0, (rect[0].y + rect[1].y) / 2.0);
    let side = (rect[1].y - rect[0].y) * 0.6;
    s.pen.icon(s.scene, symbol, c, side, ink);
}

/// Eased in and out alike, so that a swap turned back midway carries on
/// from where it was.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a change begun at `since` has come, from 0 to 1, eased.
fn progress(since: Option<Instant>) -> f32 {
    since.map_or(1.0, |s| {
        ease(s.elapsed().as_secs_f32() / MOTION.as_secs_f32())
    })
}

/// A list from `top` down the panel at the shipped size, `content` high in
/// a window `view` high, scrolled `scroll` down: what `rows` draws, clipped
/// to the window, and a thumb at the window's side while the list is
/// higher than it.
fn draw_list(
    s: &mut Sheet,
    top: f32,
    (content, view): (f32, f32),
    scroll: f32,
    rows: impl FnOnce(&mut Sheet),
) {
    let most = (content - view).max(0.0);
    let window = [pt(s, -INSET, top), pt(s, WIDTH + INSET, top + view)];
    // Each edge fades only as far as the list goes on past it, so that the
    // first and the last rows stand clear at the ends, and the fade grows
    // in as the list glides away from an end rather than popping in.
    let fade = [
        0.0,
        s.g(scroll.clamp(0.0, EDGE.0)),
        0.0,
        s.g((most - scroll).clamp(0.0, EDGE.1)),
    ];
    let before = clip(s.scene, window, fade);
    rows(s);
    s.scene.set_window(before);
    if most > 0.0 {
        let track = s.g(view);
        let thumb = track * view / content;
        let along = (scroll / most).clamp(0.0, 1.0);
        let y0 = s.p0.y + s.g(top) + (track - thumb) * along;
        let x = s.right() + s.g(8.0);
        s.scene.push(RoundedRect {
            p0: Point::new(x - 1.5, y0),
            p1: Point::new(x + 1.5, y0 + thumb),
            radii: [1.5; 4],
            color: s.ink(0.25),
        });
    }
}

/// A group's heading in the packages' list, from `top` down the panel at
/// the shipped size: a dot in its colour, `color`, hollow for those left
/// out, its name, and at the right how many it holds.
fn draw_heading(s: &mut Sheet, top: f32, (group, color): (Group, Rgba), count: usize) {
    let size = s.g(8.5);
    let middle = s.p0.y + s.g(top + 15.0);
    let x = s.left() + s.g(ROW_PAD);
    let r = s.g(3.0);
    let center = Point::new(x + r, middle);
    if group == Group::LeftOut {
        let ring = Circle {
            center,
            r: r - 0.5,
            color: Rgba::from_hex(0, 0.0),
        };
        s.scene.push(ring.outline(1.0, color));
    } else {
        s.scene.push(Circle { center, r, color });
    }
    let ink = s.ink(if group == Group::LeftOut { 0.32 } else { 0.42 });
    let lift = s.pen.capitals(0.0, size);
    let at = Point::new(x + 2.0 * r + s.g(7.0), middle - lift);
    s.pen
        .write(s.scene, group.name(), at, Align::Start, size, ink);
    let at = Point::new(s.right() - s.g(ROW_PAD), middle - lift);
    s.pen
        .write(s.scene, &count.to_string(), at, Align::End, size, ink);
}

/// News item `item`'s text in lines `g` grows to the panel's size: its
/// title whole first where its row cuts it.
fn lay_out(pen: &mut Pen, item: &check::News, g: impl Fn(f32) -> f32) -> Body {
    use check::Block;
    let sans = Face::Of(Family::Sans);
    let width = g(TEXT_W);
    let mut marks = Vec::new();
    let mut y = 2.0;
    if pen.width(&item.title, g(11.0)) > g(TEXT_W - 34.0) {
        for line in wrap(pen, sans, &item.title, width, g(HEADLINE.0)) {
            marks.push((y, Mark::Headline, line));
            y += HEADLINE.1;
        }
        y += 6.0;
    }
    for block in &item.body {
        match block {
            Block::Text(text) => {
                for line in wrap(pen, sans, text, width, g(BODY.0)) {
                    marks.push((y, Mark::Text, line));
                    y += BODY.1;
                }
            }
            Block::Item(text) => {
                let lines = wrap(pen, sans, text, width - g(14.0), g(BODY.0));
                for (i, line) in lines.into_iter().enumerate() {
                    marks.push((y, Mark::Item(i == 0), line));
                    y += BODY.1;
                }
            }
            Block::Code(text) => {
                let lines: Vec<&str> = text.lines().collect();
                let h = lines.len() as f32 * CODE.1 + 12.0;
                marks.push((y, Mark::Block(h), String::new()));
                for (i, line) in lines.into_iter().enumerate() {
                    marks.push((y + 6.0 + i as f32 * CODE.1, Mark::Code, line.to_owned()));
                }
                y += h;
            }
        }
        y += 8.0;
    }
    Body {
        marks,
        height: (y - 8.0).max(0.0),
    }
}

impl Updater {
    pub fn new(
        settings: &config::UpdatesSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        terminal_app: &str,
    ) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            count: settings.count,
            color: settings.color,
            news: settings.news,
            colors: settings.colors,
            update: settings.update.clone(),
            terminal: settings.terminal.clone(),
            terminal_app: terminal_app.to_owned(),
            page: Cell::new(Page::Packages),
            turned: Turning::new(),
            opened: Cell::new(false),
            article: Cell::new(None),
            unfolded: Cell::new(None),
            scrolls: Default::default(),
            hovered: Cell::new(None),
            unhovered: Cell::new(None),
            viewed: Cell::new(None),
            showed: Cell::new(None),
            bodies: RefCell::new(HashMap::new()),
        }
    }

    /// The updates as checked, without the news where it shows none, which
    /// a check may have read for another monitor's bar, or before the
    /// settings turned them off.
    fn updates(&self) -> Updates {
        let mut u = check::updates();
        if !self.news {
            u.news.clear();
        }
        u
    }

    /// Where the pages' lists start down the panel, at the shipped size.
    fn list(&self) -> f32 {
        LIST
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    /// How high the box's ink is, before the zoom, which the count on its
    /// corner is placed from.
    fn high(&self) -> f32 {
        self.side * symbols::INK
    }

    /// Along the bar, from the widget's start and before the zoom, where
    /// the count of `n` starts and where its halo ends: one digit centred
    /// on the box's corner, and more running out to the right of it. It is
    /// estimated with `text_w`, as `length` has no fonts to measure with.
    fn corner(&self, n: usize) -> (f32, f32) {
        let size = self.side * DIGITS;
        let start = ROOM + self.side / 2.0 + CORNER.0 * self.high() - text_w("0", size) / 2.0;
        (start, start + text_w(&n.to_string(), size) + HALO * size)
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// As it opens: the news where some is unread, else the packages.
    fn choose_page(&self, u: &Updates) {
        if !self.opened.replace(true) {
            let page = if unread(u) > 0 {
                Page::News
            } else {
                Page::Packages
            };
            self.page.set(page);
        }
    }

    /// Leaves the page shown for `page`, sliding; the news shown are read
    /// once they were.
    fn turn(&self, page: Page) {
        let before = self.page.replace(page);
        if before == page {
            return;
        }
        self.turned.start(before);
        if before == Page::News {
            check::mark_read(&self.updates().news);
        }
    }

    /// Whether something on the panel is on its way, for a frame at a time.
    fn moving(&self) -> bool {
        let since = [self.unfolded.get().map(|u| u.1), self.viewed.get()];
        let scrolls = self.scrolls.iter().map(|s| s.from.get().1);
        let swaps = [self.hovered.get(), self.unhovered.get()];
        self.turned.turns()
            || (since.into_iter().chain(scrolls))
                .flatten()
                .any(|s| s.elapsed() < MOTION)
            || (swaps.into_iter().flatten()).any(|(_, s)| s.elapsed() < SWAP)
    }

    /// How far the row of the package in place `i` has given its versions'
    /// place to its pill, from 0 to 1, not eased.
    fn swapped(&self, i: usize) -> f32 {
        let t = |since: Instant| (since.elapsed().as_secs_f32() / SWAP.as_secs_f32()).min(1.0);
        match (self.hovered.get(), self.unhovered.get()) {
            (Some((h, since)), _) if h == i => t(since),
            (_, Some((h, since))) if h == i => 1.0 - t(since),
            _ => 0.0,
        }
    }

    /// The pointer is on the row of the package in place `under`, or on
    /// none. Where that changed, the row it left swaps back and the row it
    /// came to swaps in, each from as far as it had come.
    fn hover(&self, under: Option<usize>) {
        let before = self.hovered.get().map(|h| h.0);
        if before == under {
            return;
        }
        let now = Instant::now();
        let back = |done: f32| now.checked_sub(SWAP.mul_f32(done)).unwrap_or(now);
        let left = before.map(|i| (i, back(1.0 - self.swapped(i))));
        let came = under.map(|i| (i, back(self.swapped(i))));
        self.unhovered.set(left);
        self.hovered.set(came);
    }

    /// How far the list on `page` is scrolled now, no further than its end
    /// as it is, which a check or a package left out may have moved.
    fn scrolled(&self, u: &Updates, page: Page) -> f32 {
        let (content, view) = self.list_height(u, page);
        (self.scroll(page).now()).clamp(0.0, (content - view).max(0.0))
    }

    fn scroll(&self, page: Page) -> &Scroll {
        &self.scrolls[page as usize]
    }

    fn body_height(&self, link: &str) -> f32 {
        self.bodies.borrow().get(link).map_or(0.0, |b| b.height)
    }

    /// How high the news are, with the item unfolded, and the window they
    /// scroll in, once every change is done, at the shipped size.
    fn news_height(&self, u: &Updates) -> (f32, f32) {
        if u.news.is_empty() {
            return (PACKAGE, PACKAGE);
        }
        let open = (self.article.get())
            .and_then(|i| u.news.get(i))
            .map_or(0.0, |n| self.body_height(&n.link) + UNFOLDED_FOOT);
        let content = u.news.len() as f32 * NEWS + open;
        (content, content.min(TALLEST - self.list() - FOOT))
    }

    /// How high the list on `page` is, and the window it scrolls in, once
    /// every change is done, at the shipped size.
    fn list_height(&self, u: &Updates, page: Page) -> (f32, f32) {
        match page {
            Page::Packages if u.packages.is_empty() => (PACKAGE, PACKAGE),
            Page::Packages => {
                let (_, content) = entries(u);
                (content, content.min(TALLEST - self.list() - FOOT))
            }
            Page::News => self.news_height(u),
        }
    }

    /// Each news item as it is now: its place, its row's top in the list,
    /// and how much of its text shows under it, unfolding or folding.
    fn news_rows(&self, u: &Updates) -> Vec<(usize, f32, f32)> {
        let e = progress(self.unfolded.get().map(|u| u.1));
        let before = self.unfolded.get().and_then(|u| u.0);
        let mut y = 0.0;
        (u.news.iter().enumerate())
            .map(|(i, n)| {
                let share = if self.article.get() == Some(i) {
                    e
                } else if before == Some(i) {
                    1.0 - e
                } else {
                    0.0
                };
                let open = (self.body_height(&n.link) + UNFOLDED_FOOT) * share;
                let row = (i, y, open);
                y += NEWS + open;
                row
            })
            .collect()
    }

    /// Lays out the news' texts not laid out yet; where the one unfolded
    /// was among them, the panel is the wrong height, and asks again.
    fn measure(&self, pen: &mut Pen, u: &Updates) {
        let size = self.size;
        let mut resized = false;
        for (i, item) in u.news.iter().enumerate() {
            if self.bodies.borrow().contains_key(&item.link) {
                continue;
            }
            let body = lay_out(pen, item, |v| grown(size, v));
            resized |= self.article.get() == Some(i);
            self.bodies.borrow_mut().insert(item.link.clone(), body);
        }
        if resized {
            check::tell();
        }
    }

    /// Where each part of the panel that a press does something on is, and
    /// how wide and high the panel is, at the shipped size.
    fn layout(&self, u: &Updates, t: Option<&Term>) -> (Vec<(Hit, [f32; 4])>, f32, f32) {
        self.layout_on(u, t, self.page.get())
    }

    /// As [`Updater::layout`], with `page` shown.
    fn layout_on(
        &self,
        u: &Updates,
        t: Option<&Term>,
        page: Page,
    ) -> (Vec<(Hit, [f32; 4])>, f32, f32) {
        if let Some(t) = t {
            let (w, h) = t.size;
            let hit = if t.done.is_some() {
                Hit::Back
            } else {
                Hit::Stop
            };
            let y = h - FOOT - BUTTON;
            return (vec![(hit, [INSET, y, INSET + BUTTON, y + BUTTON])], w, h);
        }
        let right = WIDTH - INSET;
        let update = right - UPDATE;
        let check = update - 6.0 - CHECK;
        let (middle, half) = (TOP + TAB_MIDDLE, looks::CHOICE / 2.0);
        let mut hits = vec![
            (
                Hit::Check,
                [
                    check,
                    middle - CHECK / 2.0,
                    check + CHECK,
                    middle + CHECK / 2.0,
                ],
            ),
            (
                Hit::Update,
                [update, middle - half, update + UPDATE, middle + half],
            ),
        ];
        // Each day's place on the strip, from the oldest at the left.
        let days = u.history.as_ref().map_or(0, |h| h.days.len());
        let step = (right - INSET) / days.max(1) as f32;
        for k in 0..days {
            let x = INSET + step * k as f32;
            hits.push((Hit::Day(k), [x, STRIP.0, x + step, STRIP.1]));
        }
        // Each tab as wide as its word is guessed to be, as the panel is
        // laid out without the font, and News with room for its dot.
        let mut x = INSET;
        for p in Page::ALL.into_iter().filter(|_| self.news) {
            let w = text_w(p.word(), TAB) + if p == Page::News { 11.0 } else { 0.0 };
            hits.push((Hit::Tab(p), [x, TOP, x + w, TOP + TABS]));
            x += w + TAB_GAP;
        }
        let mut y = self.list();
        match page {
            Page::Packages => {
                let (_, view) = self.list_height(u, page);
                let (top, bottom) = (y, y + view);
                let scroll = self.scrolled(u, page);
                let hovered = self.hovered.get().map(|h| h.0);
                for (row, entry) in entries(u).0 {
                    let Entry::Package(i, _) = entry else {
                        continue;
                    };
                    let at = top + row - scroll;
                    let (y0, y1) = (at.max(top), (at + PACKAGE).min(bottom));
                    if y1 <= y0 {
                        continue;
                    }
                    // A press leaves a package out only on its pill, so
                    // that a click on a row, as to read it, changes
                    // nothing; and only on the row the pointer is on,
                    // where the pill shows, so that a press on a row that
                    // has yet to show it leaves nothing out unseen.
                    let pill = [
                        right - ROW_PAD - PILL.0,
                        (at + (PACKAGE - PILL.1) / 2.0).max(top),
                        right - ROW_PAD,
                        (at + (PACKAGE + PILL.1) / 2.0).min(bottom),
                    ];
                    if hovered == Some(i) && pill[3] > pill[1] {
                        hits.push((Hit::Exclude(i), pill));
                    }
                    hits.push((Hit::Row(i), [INSET, y0, right, y1]));
                }
                y = bottom;
            }
            Page::News => {
                let (_, view) = self.news_height(u);
                let (top, bottom) = (y, y + view);
                let scroll = self.scrolled(u, page);
                for (i, row, _) in self.news_rows(u) {
                    let at = top + row - scroll;
                    let (y0, y1) = (at.max(top), (at + NEWS).min(bottom));
                    if y1 <= y0 {
                        continue;
                    }
                    if self.article.get() == Some(i) && at >= top && at + NEWS <= bottom {
                        let x = right - ROW_PAD - 26.0;
                        hits.push((Hit::Browser(i), [x, at + 9.0, x + 26.0, at + 35.0]));
                    }
                    hits.push((Hit::News(i), [INSET, y0, right, y1]));
                }
                y = bottom;
            }
        }
        (hits, WIDTH, y + FOOT)
    }

    /// The panel's size while the terminal shows, at the shipped size: the
    /// terminal's own where the settings give it one, or else the pages'
    /// as they are at the press, so that the press doesn't resize it.
    fn term_size(&self) -> (f32, f32) {
        match self.terminal.size {
            config::TerminalSize::Panel => {
                let (_, w, h) = self.layout(&self.updates(), None);
                (w, h)
            }
            config::TerminalSize::Own => (self.terminal.width, self.terminal.height),
        }
    }

    fn hit(&self, at: Point, p0: Point) -> Option<Hit> {
        let (x, y) = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        let (hits, ..) = self.layout(&self.updates(), term::term().as_ref());
        (hits.into_iter())
            .find(|&(_, [x0, y0, x1, y1])| x >= x0 && x <= x1 && y >= y0 && y <= y1)
            .map(|(hit, _)| hit)
    }

    /// A button with a picture, in the box `[x0, y0, x1, y1]` at the
    /// shipped size: filled in `fill` where given, faint otherwise, and
    /// faded where it does nothing now.
    fn button(
        &self,
        s: &mut Sheet,
        [x0, y0, x1, y1]: [f32; 4],
        symbol: Symbol,
        fill: Option<Rgba>,
        lit: bool,
        idle: bool,
    ) {
        let rect = [
            Point::new(s.p0.x + s.g(x0), s.p0.y + s.g(y0)),
            Point::new(s.p0.x + s.g(x1), s.p0.y + s.g(y1)),
        ];
        let theme = s.pen.theme;
        let fade = if idle { 0.45 } else { 1.0 };
        let (bg, ink) = match fill {
            Some(f) => (
                f.faded((if lit { 1.0 } else { 0.85 }) * fade * s.fade),
                theme.surface.faded(s.fade),
            ),
            None => (s.ink(if lit { 0.1 } else { 0.05 }), s.ink(0.75 * fade)),
        };
        s.scene.push(RoundedRect {
            p0: rect[0],
            p1: rect[1],
            radii: [s.g(9.0); 4],
            color: bg,
        });
        icon_in(s, rect, symbol, ink);
    }

    /// What the panel shows, clipped to the card `rect` as it is now, which
    /// grows or shrinks to the size laid out; the terminal, or the pages
    /// again, fading in and rising to their place.
    fn draw_card(
        &self,
        scene: &mut Scene,
        [p0, p1]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let u = self.updates();
        self.choose_page(&u);
        let t = term::term();
        let shows = t.is_some();
        if self.showed.replace(Some(shows)).is_some_and(|s| s != shows) {
            self.viewed.set(Some(Instant::now()));
        }
        let lit = pointer.and_then(|at| self.hit(at, p0));
        let under = match lit {
            Some(Hit::Row(i) | Hit::Exclude(i)) => Some(i),
            _ => None,
        };
        self.hover(under);
        // Again, for the pill that the hover may have just put there.
        let lit = pointer.and_then(|at| self.hit(at, p0));
        let (_, w, _) = self.layout(&u, t.as_ref());
        let before = clip(scene, [p0, p1], [0.0, 0.0, 0.0, self.g(14.0)]);
        let e = progress(self.viewed.get());
        let at = Point::new(p0.x, p0.y + self.g(10.0) * (1.0 - e));
        let mut s = Sheet::new(scene, pen, at, self.size, fade * e).wide(w);
        match &t {
            Some(t) => self.draw_term(&mut s, &u, t, lit),
            None => self.draw_pages(&mut s, &u, lit),
        }
        scene.set_window(before);
    }

    fn draw_pages(&self, s: &mut Sheet, u: &Updates, lit: Option<Hit>) {
        let (hits, ..) = self.layout(u, None);
        let day = match lit {
            Some(Hit::Day(k)) => Some(k),
            _ => None,
        };
        self.draw_top(s, u, None, day);
        self.draw_history(s, u, day);
        self.draw_buttons(s, u, &hits, lit);
        if !self.news {
            s.rule(TOP + TABS);
            self.draw_packages(s, u, lit);
            return;
        }
        let page = self.page.get();
        let (from, e) = self.turned.now();
        self.draw_tabs(s, u, &hits, lit, (from, e));
        // The new page comes in from the side of its tab.
        let window = [pt(s, 0.0, TOP + TABS), pt(s, WIDTH, TALLEST.max(LIST))];
        let way = if page == Page::News { 1.0 } else { -1.0 };
        let old = from.map(|from| move |s: &mut Sheet| self.draw_page(s, u, from, None));
        let new = |s: &mut Sheet| self.draw_page(s, u, page, lit);
        sheet::turn(s, window, (way, e), old, new);
    }

    /// The band at the top, as the other panels with two figures have it,
    /// the terminal's too, so that the top stays as it was when Update is
    /// pressed: the title and what is under it, `words` where given, or else
    /// "Updates" with when the packages were checked; and beside them the
    /// packages' figure and the history's, of the day `lit` while the
    /// pointer is on it.
    fn draw_top(
        &self,
        s: &mut Sheet,
        u: &Updates,
        words: Option<(&str, &str)>,
        lit: Option<usize>,
    ) {
        let top = top(u, lit);
        let theme = s.pen.theme;
        let figures: [sheet::PairFigure; 2] = [
            ("Packages", &top.packages.0, &top.packages.1, theme.primary),
            ("Upgraded", &top.history.0, &top.history.1, theme.secondary),
        ];
        let (title, under) = words.unwrap_or(("Updates", &top.checked));
        // A terminal of a size of its own may be narrower than the band,
        // and leaves out the figures that would reach past its side.
        let fit = (0..figures.len())
            .take_while(|&i| s.pair_figure(i)[1] <= s.right())
            .count();
        let big = s.g(sheet::PAIR_BIG);
        let title = (Symbol::Package, title, Some(under));
        s.band(title, &figures[..fit], Family::Sans.into(), big);
    }

    /// The strip: a column for each day, as high as the packages upgraded
    /// on it, the busiest day the strip's height, over a faint area as the
    /// graphs have, in the history's colour; the day `lit` the pointer is
    /// on bright and the others dimmed, as the graphs light a column.
    fn draw_history(&self, s: &mut Sheet, u: &Updates, lit: Option<usize>) {
        let Some(h) = &u.history else {
            return;
        };
        let most = h.days.iter().map(|d| d.1).max().unwrap_or(0).max(1) as f32;
        let (left, right) = (s.left(), s.right());
        let step = (right - left) / h.days.len().max(1) as f32;
        let w = (step * STRIP_COLUMN).max(1.0);
        let (top, bottom) = (s.p0.y + s.g(STRIP.0), s.p0.y + s.g(STRIP.1));
        let color = s.pen.theme.secondary;
        for (k, &(_, packages, _)) in h.days.iter().enumerate() {
            if packages == 0 {
                continue;
            }
            let fade = if lit.is_some_and(|l| l != k) {
                STRIP_DIM
            } else {
                1.0
            };
            let height = ((bottom - top) * packages as f32 / most).max(s.g(1.5));
            let x = left + step * k as f32;
            s.scene.push(RoundedRect {
                p0: Point::new(x, bottom - height),
                p1: Point::new(x + step, bottom),
                radii: [0.0; 4],
                color: color.faded(STRIP_WASH * fade * s.fade),
            });
            let x = x + (step - w) / 2.0;
            s.scene.push(RoundedRect {
                p0: Point::new(x, bottom - height),
                p1: Point::new(x + w, bottom),
                radii: [(w / 2.0).min(1.0); 4],
                color: color.faded(fade * s.fade),
            });
        }
    }

    /// The buttons that check again and update, at the right of the tabs'
    /// line, Update faded while none wait or one runs in a terminal app,
    /// when a press on it does nothing.
    fn draw_buttons(&self, s: &mut Sheet, u: &Updates, hits: &[(Hit, [f32; 4])], lit: Option<Hit>) {
        let can = can_update(u);
        let is = |h: Hit| lit == Some(h);
        let check = rect_of(hits, Hit::Check);
        self.button(s, check, Symbol::Refresh, None, is(Hit::Check), u.checking);
        let [x0, y0, x1, y1] = rect_of(hits, Hit::Update);
        let at = s.control_at(x0, (y0 + y1) / 2.0);
        let width = s.g(x1 - x0);
        let ink = Ink::new(s.pen.theme, s.fade * if can { 1.0 } else { 0.45 });
        let look = s.pen.controls.choice;
        let lit = is(Hit::Update) && can;
        looks::button(s.scene, s.pen, look, at, width, "Update", lit, ink);
    }

    /// The tabs' words, the one shown brighter, a line in the accent under
    /// it gliding from the one `from` before as `e` runs from 0 to 1, a
    /// hairline under them all, and a dot after News while some is unread.
    fn draw_tabs(
        &self,
        s: &mut Sheet,
        u: &Updates,
        hits: &[(Hit, [f32; 4])],
        lit: Option<Hit>,
        (from, e): (Option<Page>, f32),
    ) {
        let page = self.page.get();
        let accent = s.pen.theme.primary;
        let size = s.g(TAB);
        let middle = s.p0.y + s.g(TOP + TAB_MIDDLE);
        let unread = unread(u) > 0;
        let mut spans = [(0.0, 0.0); 2];
        for (i, p) in Page::ALL.into_iter().enumerate() {
            let x = s.p0.x + s.g(rect_of(hits, Hit::Tab(p))[0]);
            let shown = if p == page {
                e
            } else if from == Some(p) {
                1.0 - e
            } else {
                0.0
            };
            let hover = if lit == Some(Hit::Tab(p)) { 0.2 } else { 0.0 };
            let ink = s.ink((0.5 + hover + 0.45 * shown).min(0.95));
            let at = Point::new(x, middle - s.pen.capitals(0.0, size));
            s.pen.write(s.scene, p.word(), at, Align::Start, size, ink);
            let mut end = x + s.pen.width(p.word(), size);
            if p == Page::News && unread {
                let r = s.g(3.0);
                let center = Point::new(end + s.g(5.0) + r, middle);
                let color = s.faded(accent);
                s.scene.push(Circle { center, r, color });
                end = center.x + r;
            }
            spans[i] = (x, end);
        }
        let bottom = s.p0.y + s.g(TOP + TABS);
        s.rule(TOP + TABS);
        let span = |p: Page| spans[p as usize];
        let (a, b) = (span(from.unwrap_or(page)), span(page));
        let (x0, x1) = (a.0 + (b.0 - a.0) * e, a.1 + (b.1 - a.1) * e);
        s.scene.push(RoundedRect {
            p0: Point::new(x0, bottom - 1.0),
            p1: Point::new(x1, bottom + 1.0),
            radii: [1.0; 4],
            color: s.faded(accent),
        });
    }

    fn draw_page(&self, s: &mut Sheet, u: &Updates, page: Page, lit: Option<Hit>) {
        match page {
            Page::Packages => self.draw_packages(s, u, lit),
            Page::News => self.draw_news(s, u, lit),
        }
    }

    /// Every package in a window the wheel scrolls, under the headings of
    /// their groups.
    fn draw_packages(&self, s: &mut Sheet, u: &Updates, lit: Option<Hit>) {
        let list = self.list();
        if u.packages.is_empty() {
            let text = if u.checking {
                "Looking for updates…"
            } else {
                "Everything is up to date"
            };
            let small = s.g(9.5);
            let middle = s.p0.y + s.g(list + PACKAGE / 2.0);
            let at = Point::new(s.left() + s.g(ROW_PAD), middle - s.pen.capitals(0.0, small));
            let ink = s.ink(0.45);
            s.pen.write(s.scene, text, at, Align::Start, small, ink);
            return;
        }
        let (entries, content) = entries(u);
        let (_, view) = self.list_height(u, Page::Packages);
        let scroll = self.scrolled(u, Page::Packages);
        draw_list(s, list, (content, view), scroll, |s| {
            for (row, entry) in entries {
                let y = list + row - scroll;
                if y > list + view || y + PACKAGE < list {
                    continue;
                }
                match entry {
                    Entry::Heading(group, count) => {
                        let color = group.color(s, &self.colors);
                        draw_heading(s, y, (group, color), count);
                    }
                    Entry::Package(i, group) => {
                        self.draw_package(s, &u.packages[i], (i, group), y, lit);
                    }
                }
            }
        });
    }

    /// Package `p`, in place `i` and in `group`, on its row from `top` down
    /// the panel at the shipped size: its name, the AUR's tag where it is
    /// the AUR's, and at the right its versions, the new one's tail in its
    /// group's colour, which give way to its pill under the pointer.
    fn draw_package(
        &self,
        s: &mut Sheet,
        p: &check::Package,
        (i, group): (usize, Group),
        top: f32,
        lit: Option<Hit>,
    ) {
        let (left, right) = (s.left(), s.right());
        let (size, small) = (s.g(11.0), s.g(9.5));
        let theme = s.pen.theme;
        let y0 = s.p0.y + s.g(top);
        let middle = y0 + s.g(PACKAGE / 2.0);
        let out = group == Group::LeftOut;
        if matches!(lit, Some(Hit::Row(r) | Hit::Exclude(r)) if r == i) {
            s.scene.push(RoundedRect {
                p0: Point::new(left, y0),
                p1: Point::new(right, y0 + s.g(PACKAGE)),
                radii: [s.g(8.0); 4],
                color: s.ink(0.045),
            });
        }
        let x = left + s.g(ROW_PAD);
        let end = right - s.g(ROW_PAD);
        // Where the versions are too long together, the old one is cut
        // short and the new one kept whole, since the new one is what the
        // update brings.
        let cut = version::tail(&p.old, &p.new);
        let (same, tail) = p.new.split_at(cut);
        let (gap, arrow) = (s.g(3.0), "→");
        let new_w = s.pen.width(same, small) + s.pen.width(tail, small);
        let arrow_w = s.pen.width(arrow, small) + 2.0 * gap;
        let room = (s.g(VERSIONS) - new_w - arrow_w).max(0.0);
        let old = s.pen.fit_in(Family::Sans, &p.old, room, small);
        let old_w = s.pen.width(&old, small);
        let versions_x = end - old_w - arrow_w - new_w;
        let pill_x = end - s.g(PILL.0);
        let mut name_room = versions_x.min(pill_x) - s.g(10.0) - x;
        if p.aur {
            let tag_w = s.g(30.0);
            name_room -= tag_w + s.g(6.0);
            let name_w = s.pen.width(&p.name, size).min(name_room);
            let tx = x + name_w + s.g(6.0);
            s.scene.push(RoundedRect {
                p0: Point::new(tx, middle - s.g(7.0)),
                p1: Point::new(tx + tag_w, middle + s.g(7.0)),
                radii: [s.g(4.0); 4],
                color: s.faded(theme.secondary.alpha(if out { 0.08 } else { 0.2 })),
            });
            let at = Point::new(tx + tag_w / 2.0, middle - s.pen.capitals(0.0, s.g(8.5)));
            let ink = s.faded(theme.secondary.alpha(if out { 0.45 } else { 1.0 }));
            s.pen
                .write(s.scene, "AUR", at, Align::Middle, s.g(8.5), ink);
        }
        let name = s.pen.fit_in(Family::Sans, &p.name, name_room, size);
        let ink = s.ink(if out { 0.4 } else { 0.9 });
        let lift = s.pen.capitals(0.0, size);
        s.pen.write(
            s.scene,
            &name,
            Point::new(x, middle - lift),
            Align::Start,
            size,
            ink,
        );
        if out {
            // Struck through, as a list does what it leaves out.
            let w = s.pen.width(&name, size);
            s.scene.push(RoundedRect {
                p0: Point::new(x, middle - 0.5),
                p1: Point::new(x + w, middle + 0.5),
                radii: [0.0; 4],
                color: s.ink(0.4),
            });
        }
        let swap = smooth(self.swapped(i));
        let fade = s.fade;
        let lift = s.pen.capitals(0.0, small);
        if swap < 1.0 {
            s.fade = fade * (1.0 - swap);
            let pieces = if out {
                [
                    (old.as_str(), s.ink(0.26)),
                    (same, s.ink(0.26)),
                    (tail, s.ink(0.26)),
                ]
            } else {
                [
                    (old.as_str(), s.ink(0.36)),
                    (same, s.ink(0.5)),
                    (tail, group.color(s, &self.colors)),
                ]
            };
            let mut at = Point::new(versions_x - s.g(SWAP_SLIDE) * swap, middle - lift);
            for (k, (text, ink)) in pieces.into_iter().enumerate() {
                s.pen.write(s.scene, text, at, Align::Start, small, ink);
                at.x += s.pen.width(text, small);
                if k == 0 {
                    let ink = s.ink(0.28);
                    let middle = Point::new(at.x + gap, at.y);
                    s.pen
                        .write(s.scene, arrow, middle, Align::Start, small, ink);
                    at.x += arrow_w;
                }
            }
        }
        if swap > 0.0 {
            s.fade = fade * swap;
            let (word, color) = if out {
                ("Take back", theme.primary)
            } else {
                ("Leave out", theme.bad)
            };
            let on = lit == Some(Hit::Exclude(i));
            let x0 = pill_x + s.g(SWAP_SLIDE) * (1.0 - swap);
            let half = s.g(PILL.1) / 2.0;
            s.scene.push(RoundedRect {
                p0: Point::new(x0, middle - half),
                p1: Point::new(x0 + s.g(PILL.0), middle + half),
                radii: [s.g(6.0); 4],
                color: s.faded(color.alpha(if on { 0.24 } else { 0.14 })),
            });
            let at = Point::new(x0 + s.g(PILL.0) / 2.0, middle - lift);
            let ink = s.faded(color);
            s.pen.write(s.scene, word, at, Align::Middle, small, ink);
        }
        s.fade = fade;
    }

    /// The news in a window the wheel scrolls, each item a row with its
    /// title and date, and the one unfolded with its text under it on a
    /// band of its own and a button that opens it in the browser.
    fn draw_news(&self, s: &mut Sheet, u: &Updates, lit: Option<Hit>) {
        self.measure(s.pen, u);
        let (left, right) = (s.left(), s.right());
        let (content, view) = self.news_height(u);
        let (size, small) = (s.g(11.0), s.g(9.5));
        if u.news.is_empty() {
            let middle = s.p0.y + s.g(LIST + PACKAGE / 2.0);
            let at = Point::new(left + s.g(ROW_PAD), middle - s.pen.capitals(0.0, small));
            let ink = s.ink(0.45);
            s.pen
                .write(s.scene, "No news read", at, Align::Start, small, ink);
            return;
        }
        let scroll = self.scrolled(u, Page::News);
        let accent = s.pen.theme.primary;
        draw_list(s, LIST, (content, view), scroll, |s| {
            for (i, row, open) in self.news_rows(u) {
                let y = LIST + row - scroll;
                if y > LIST + view || y + NEWS + open < LIST {
                    continue;
                }
                let item = &u.news[i];
                let unfolded = self.article.get() == Some(i);
                if open > 0.0 {
                    s.scene.push(RoundedRect {
                        p0: pt(s, INSET, y + 2.0),
                        p1: pt(s, WIDTH - INSET, y + NEWS + open - 2.0),
                        radii: [s.g(9.0); 4],
                        color: s.ink(0.045),
                    });
                }
                if lit == Some(Hit::News(i)) {
                    s.scene.push(RoundedRect {
                        p0: pt(s, INSET, y + 2.0),
                        p1: pt(s, WIDTH - INSET, y + NEWS - 2.0),
                        radii: [s.g(9.0); 4],
                        color: s.ink(0.05),
                    });
                }
                let y0 = s.p0.y + s.g(y);
                let fresh = !check::read(&item.link);
                let x = left + s.g(ROW_PAD + 12.0);
                if fresh {
                    s.scene.push(Circle {
                        center: Point::new(left + s.g(ROW_PAD + 3.0), y0 + s.g(15.0)),
                        r: s.g(3.5),
                        color: s.faded(accent),
                    });
                }
                let mut end = right - s.g(ROW_PAD);
                if unfolded {
                    let r = [right - s.g(ROW_PAD + 26.0), y0 + s.g(9.0)];
                    let rect = [
                        Point::new(r[0], r[1]),
                        Point::new(r[0] + s.g(26.0), r[1] + s.g(26.0)),
                    ];
                    let on = lit == Some(Hit::Browser(i));
                    s.scene.push(RoundedRect {
                        p0: rect[0],
                        p1: rect[1],
                        radii: [s.g(8.0); 4],
                        color: s.ink(if on { 0.12 } else { 0.06 }),
                    });
                    let ink = if on { s.faded(accent) } else { s.ink(0.7) };
                    icon_in(s, rect, Symbol::External, ink);
                    end = rect[0].x - s.g(8.0);
                }
                let title = s.pen.fit_in(Family::Sans, &item.title, end - x, size);
                let ink = s.ink(if fresh || unfolded { 0.95 } else { 0.7 });
                let at = Point::new(x, y0 + s.g(15.0));
                s.pen.write(s.scene, &title, at, Align::Start, size, ink);
                let ink = s.ink(0.45);
                let at = Point::new(x, y0 + s.g(31.0));
                s.pen
                    .write(s.scene, &item.date, at, Align::Start, small, ink);
                if open > 0.0 {
                    let full = self.body_height(&item.link) + UNFOLDED_FOOT;
                    self.draw_body(s, &item.link, y + NEWS, open, (open / full).min(1.0));
                }
            }
        });
    }

    /// The text of the item at `link`, from `top` down, as much of it as
    /// `open` shows, `shown` from 0 to 1, fading in and sliding down to its
    /// place as it unfolds.
    fn draw_body(&self, s: &mut Sheet, link: &str, top: f32, open: f32, shown: f32) {
        let bodies = self.bodies.borrow();
        let Some(body) = bodies.get(link) else {
            return;
        };
        let rect = [pt(s, -INSET, top), pt(s, WIDTH + INSET, top + open)];
        let before = clip(s.scene, rect, [0.0, 0.0, 0.0, s.g(10.0)]);
        let fade = s.fade;
        s.fade *= shown;
        let x = s.left() + s.g(ROW_PAD + 12.0);
        let right = s.right() - s.g(ROW_PAD);
        let lift = (1.0 - shown) * 10.0;
        let sans = Family::Sans;
        let mono = Face::Named("monospace");
        for (dy, mark, text) in &body.marks {
            let y = top + dy - lift;
            if y > top + open {
                break;
            }
            match *mark {
                Mark::Headline => {
                    let (size, line) = HEADLINE;
                    let at = pt(s, 0.0, y + line / 2.0);
                    let ink = s.ink(0.95);
                    s.pen.write_in(
                        sans,
                        s.scene,
                        text,
                        Point::new(x, at.y),
                        Align::Start,
                        s.g(size),
                        ink,
                    );
                }
                Mark::Text | Mark::Item(_) => {
                    let (size, line) = BODY;
                    let middle = pt(s, 0.0, y + line / 2.0).y;
                    let indent = if matches!(mark, Mark::Item(_)) {
                        s.g(14.0)
                    } else {
                        0.0
                    };
                    if *mark == Mark::Item(true) {
                        s.scene.push(Circle {
                            center: Point::new(x + s.g(4.0), middle),
                            r: s.g(2.0),
                            color: s.faded(s.pen.theme.primary),
                        });
                    }
                    let ink = s.ink(0.8);
                    s.pen.write_in(
                        sans,
                        s.scene,
                        text,
                        Point::new(x + indent, middle),
                        Align::Start,
                        s.g(size),
                        ink,
                    );
                }
                Mark::Block(h) => {
                    s.scene.push(RoundedRect {
                        p0: Point::new(x - s.g(4.0), pt(s, 0.0, y).y),
                        p1: Point::new(right, pt(s, 0.0, y + h).y),
                        radii: [s.g(8.0); 4],
                        color: Rgba::from_hex(0x000000, 0.3 * s.fade),
                    });
                }
                Mark::Code => {
                    let (size, line) = CODE;
                    let size = s.g(size);
                    let middle = pt(s, 0.0, y + line / 2.0).y;
                    let room = right - x - s.g(10.0);
                    let cut = s.pen.fit_in(mono, text, room, size);
                    let ink = s.ink(0.85);
                    s.pen.write_in(
                        mono,
                        s.scene,
                        &cut,
                        Point::new(x + s.g(4.0), middle),
                        Align::Start,
                        size,
                        ink,
                    );
                }
            }
        }
        s.fade = fade;
        s.scene.set_window(before);
    }

    /// The update running, or ended: under the band, with the command under
    /// its title, what it printed, its last lines, on a tile in the
    /// terminal's font and colours, and a button that stops it, or once it
    /// ended, goes back to the packages.
    fn draw_term(&self, s: &mut Sheet, u: &Updates, t: &Term, lit: Option<Hit>) {
        let ending = t.done.map(term::ending);
        let title = ending.as_ref().map_or("Updating", |e| e.0);
        let ok = t.done.is_none_or(|code| code == 0);
        self.draw_top(s, u, Some((title, &t.command)), None);
        let (_, h) = t.size;
        let (left, right) = (s.left(), s.right());
        let top = sheet::BAND;
        let bottom = h - FOOT - BUTTON - SPACE;
        let look = &self.terminal;
        let theme = s.pen.theme;
        let tile = look.background.resolve(theme, theme.raised);
        s.scene.push(RoundedRect {
            p0: Point::new(left, s.p0.y + s.g(top)),
            p1: Point::new(right, s.p0.y + s.g(bottom)),
            radii: [s.g(10.0); 4],
            color: tile.faded(look.opacity / 100.0 * s.fade),
        });
        let pattern = crate::fonts::pattern(&look.font.family, 400);
        let face = Face::Named(&pattern);
        let (size, line) = (s.g(look.font.size), look.font.size * TERM_LINE);
        let ink = (look.color.resolve(theme, theme.on_surface)).faded(0.85 * s.fade);
        let room = (right - left) - s.g(2.0 * PAD);
        let rows = ((bottom - top - 2.0 * 10.0) / line).floor().max(1.0) as usize;
        let shown = &t.lines[t.lines.len().saturating_sub(rows)..];
        for (i, text) in shown.iter().enumerate() {
            let y = s.p0.y + s.g(top + 10.0 + (i as f32 + 0.5) * line);
            let text = s.pen.fit_in(face, text, room, size);
            let at = Point::new(left + s.g(PAD), y);
            s.pen
                .write_in(face, s.scene, &text, at, Align::Start, size, ink);
        }
        let (hits, ..) = self.layout(&Updates::default(), Some(t));
        for (hit, rect) in hits {
            let is = lit == Some(hit);
            match hit {
                Hit::Stop => {
                    let alert = Some(s.pen.theme.alert);
                    self.button(s, rect, Symbol::Stop, alert, is, false);
                }
                _ => self.button(s, rect, Symbol::ChevronLeft, None, is, false),
            }
        }
        let note = ending.map_or("Type here: the keys go to the update".to_owned(), |e| e.1);
        let small = s.g(9.5);
        let y = s.p0.y + s.g(h - FOOT - BUTTON / 2.0);
        let at = Point::new(left + s.g(BUTTON + 12.0), y - s.pen.capitals(0.0, small));
        let ink = if ok {
            s.ink(0.5)
        } else {
            s.faded(s.pen.theme.alert)
        };
        s.pen.write(s.scene, &note, at, Align::Start, small, ink);
    }
}

impl Widget for Updater {
    fn name(&self) -> &'static str {
        NAME
    }

    /// The box, and the count where any have updates: on its corner,
    /// longer only by what the count reaches past the room round it, which
    /// more than one digit does; or after it.
    fn length(&self) -> f32 {
        let n = counted(&self.updates());
        let boxed = self.side + 2.0 * ROOM;
        let length = match self.count {
            _ if n == 0 => boxed,
            config::CountStyle::Hidden => boxed,
            // The halo's end, and the room after it that Bluetooth keeps
            // after its badges.
            config::CountStyle::Corner => boxed.max(self.corner(n).1 + 0.1 * self.high()),
            config::CountStyle::Beside => boxed + GAP + text_w(&n.to_string(), self.size),
        };
        length * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let u = self.updates();
        let k = self.k;
        let side = self.side * k;
        let start = center.x - self.length() / 2.0;
        let c = Point::new(start + ROOM * k + side / 2.0, center.y);
        let theme = pen.theme;
        let n = counted(&u);
        // In the accent while there is something to update or it updates.
        let rest = pen.icons.rest(theme);
        let ink = if running() || n > 0 {
            theme.primary
        } else if u.checking {
            rest.faded(0.5)
        } else {
            rest
        };
        pen.icon(scene, Symbol::Package, c, side, ink);
        if unread(&u) > 0 {
            // Above the count where the count holds the badges' corner:
            // the count is text, which a dot over it would hide.
            let counted = n > 0 && self.count == config::CountStyle::Corner;
            let corner = match pen.icons.badge_corner {
                config::BadgeCorner::BottomRight if counted => config::BadgeCorner::TopRight,
                corner => corner,
            };
            let color = icon_badge::color(pen, icon_badge::Kind::News);
            let badges = vec![(Inside::Nothing, color)];
            icon_badge::stack_on(scene, pen, c, side, corner, badges);
        }
        let high = self.high() * k;
        let color = self.color.resolve(theme, theme.primary);
        match self.count {
            _ if n == 0 => {}
            config::CountStyle::Hidden => {}
            config::CountStyle::Corner => {
                let size = self.side * DIGITS * k;
                let x = start + self.corner(n).0 * k;
                let y = c.y + CORNER.1 * high;
                let at = Point::new(x, y - pen.capitals(0.0, size));
                write_haloed(scene, pen, &n.to_string(), at, size, color);
            }
            config::CountStyle::Beside => {
                let size = self.size * k;
                let x = start + (ROOM + GAP) * k + side;
                let at = Point::new(x, center.y - pen.capitals(0.0, size));
                pen.write(scene, &n.to_string(), at, Align::Start, size, color);
            }
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        match counted(&self.updates()) {
            0 => "up to date".into(),
            1 => "1 update".into(),
            n => format!("{n} updates"),
        }
    }

    /// Where the other panels with two figures have it, grown as the panel
    /// is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let u = self.updates();
        self.choose_page(&u);
        let (_, w, h) = self.layout(&u, term::term().as_ref());
        (self.g(w), self.g(h))
    }

    /// How many wait, and as many of their names as fit, with how many
    /// more there are.
    fn hover_line(&self, _now: &Zoned) -> Option<Line> {
        let u = self.updates();
        let line = Line::new().figure(
            hover::Mark::Symbol(Symbol::Package),
            Tone::Accent,
            "",
            how_many(&u),
        );
        let waiting = waiting(&u);
        if waiting.is_empty() {
            return Some(line);
        }
        Some(line.figure(None, Tone::Second, "", names(&waiting)))
    }

    /// How many wait, a row for each of the first, with its versions
    /// shortened, and the news unread.
    fn hover_card(&self, _now: &Zoned) -> Option<Card> {
        Some(hover_of(&self.updates(), CARD_PACKAGES, false))
    }

    /// As the card, with more of them and their versions whole, and the
    /// news unread or that none is.
    fn hover_pictures(&self, _now: &Zoned) -> Option<Card> {
        Some(hover_of(&self.updates(), PICTURED_PACKAGES, true))
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.draw_card(scene, rect, fade, pointer, pen);
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        match self.hit(at, p0) {
            Some(Hit::Tab(page)) => self.turn(page),
            Some(Hit::Check) => check::ask(),
            Some(Hit::Update) if can_update(&self.updates()) => {
                let command = term::command(&self.update, &check::ignored());
                match self.update.run {
                    config::UpdateRun::Panel => {
                        let (size, kept) = (self.term_size(), self.terminal.lines as usize);
                        term::run(&command, &self.update, size, kept);
                    }
                    config::UpdateRun::Terminal => term::open(&command, &self.terminal_app),
                }
            }
            // The package moves to its new group at once, and whichever
            // row then lies under the pointer swaps in from the start.
            Some(Hit::Exclude(i)) => {
                if let Some(p) = self.updates().packages.get(i) {
                    check::toggle_ignored(&p.name);
                }
                self.hovered.set(None);
                self.unhovered.set(None);
            }
            // An item unfolds, or folds where it was unfolded, and the
            // list glides to it, as far as it scrolls.
            Some(Hit::News(i)) => {
                let u = self.updates();
                if let Some(item) = u.news.get(i) {
                    check::mark_read(std::slice::from_ref(item));
                }
                let before = self.article.get();
                let open = (before != Some(i)).then_some(i);
                self.unfolded.set(Some((before, Instant::now())));
                self.article.set(open);
                let (content, view) = self.news_height(&u);
                let most = (content - view).max(0.0);
                let scroll = self.scroll(Page::News);
                let to = match open {
                    Some(i) => (i as f32 * NEWS).min(most),
                    None => scroll.to.get().min(most),
                };
                scroll.glide(to);
            }
            Some(Hit::Browser(i)) => {
                if let Some(item) = self.updates().news.get(i) {
                    let line = format!("xdg-open '{}'", item.link);
                    if let Err(e) = crate::desktop::start(&mut crate::desktop::command("sh", &line))
                    {
                        warn!(link = %item.link, "cannot open the news: {e}");
                    }
                }
                return Pressed::Close;
            }
            Some(Hit::Stop) => term::input("\u{3}"),
            Some(Hit::Back) => term::dismiss(),
            _ => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        !matches!(self.hit(at, p0), None | Some(Hit::Row(_) | Hit::Day(_)))
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    /// The list on the page shown, gliding a notch of the wheel at a time,
    /// as far as its end.
    fn scroll_panel(&self, _at: Point, _rect: [Point; 2], steps: f32) -> bool {
        if term::term().is_some() {
            return false;
        }
        let page = self.page.get();
        let (content, view) = self.list_height(&self.updates(), page);
        let most = (content - view).max(0.0);
        let scroll = self.scroll(page);
        let to = (scroll.to.get() + steps * NOTCH).clamp(0.0, most);
        if to == scroll.to.get() {
            return false;
        }
        scroll.glide(to);
        true
    }

    fn draws_resize(&self) -> bool {
        true
    }

    /// The news seen on the panel is read once it closes.
    fn panel_closed(&self) {
        if self.page.get() == Page::News {
            check::mark_read(&self.updates().news);
        }
        self.opened.set(false);
        self.article.set(None);
        self.unfolded.set(None);
        self.turned.end();
        self.viewed.set(None);
        self.showed.set(None);
        self.hovered.set(None);
        self.unhovered.set(None);
        for scroll in &self.scrolls {
            scroll.reset();
        }
    }

    /// A frame at a time while something on the panel is on its way;
    /// otherwise the checks and the update nudge the shell.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        self.moving().then_some(Duration::from_millis(12))
    }
}
