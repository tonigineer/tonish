//! Updates: on the bar, a box, how many packages have updates, and a dot
//! while there is news unread; on its panel, a page of the packages, each
//! of which a hover offers to leave out, and one of Arch's news, which the
//! panel opens on while some is unread, and where a click unfolds an item
//! under its title. Buttons with pictures check again and update every
//! package but those left out, in a terminal on the panel, which takes the
//! keys, as sudo asks for the password.
//!
//! Its panel moves to what a click shows rather than drawing it at once:
//! the pages slide, an item unfolds, the list glides to it, the terminal
//! fades in, all clipped to the card as it grows or shrinks to fit.

mod check;
mod term;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Window};
use tracing::warn;

use super::sheet::{HEADER, INSET, PAD, SPACE, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config;
use crate::fonts::{Face, Family};
use crate::icons::symbols::{self, Symbol, Symbols};
use check::Updates;
pub(crate) use check::{changed, follow};
use term::Term;

pub const NAME: &str = "updates";

/// Whether the system's update runs, which a restart waits for and a quit
/// stops.
pub fn running() -> bool {
    term::running()
}

/// Along the bar at the shipped size: the room before the count, and at
/// either end.
const GAP: f32 = 5.0;
const ROOM: f32 = 6.0;
/// The panel at the shipped size: its width, its buttons' row and a
/// button, a tile's title, a package's row and a news item's, the most
/// packages listed, and the room under the last tile.
const WIDTH: f32 = 360.0;
const TOOLS: f32 = 38.0;
const BUTTON: f32 = 30.0;
const TITLE: f32 = 30.0;
const PACKAGE: f32 = 28.0;
const NEWS: f32 = 44.0;
const MOST: usize = 10;
const FOOT: f32 = 16.0;
/// Running the update: the panel's size, a line of the terminal, and its
/// text.
const TERM: (f32, f32) = (620.0, 460.0);
const LINE: f32 = 14.0;
const MONO: f32 = 10.5;
/// The news: the panel's height at most, how far a notch of the wheel
/// scrolls, and the room under an item unfolded, at the shipped size; and
/// an item's text, its sizes and lines, and how wide.
const TALLEST: f32 = 600.0;
const NOTCH: f32 = 48.0;
const UNFOLDED_FOOT: f32 = 12.0;
const HEADLINE: (f32, f32) = (12.0, 17.0);
const BODY: (f32, f32) = (11.0, 16.0);
const CODE: f32 = 14.0;
const TEXT_W: f32 = WIDTH - 2.0 * INSET - 2.0 * PAD - 12.0;
/// How long a change on the panel takes to show.
const MOTION: Duration = Duration::from_millis(280);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Packages,
    News,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Updater {
    size: f32,
    k: f32,
    /// The icons' box, which its picture on the bar fills.
    side: f32,
    page: Cell<Page>,
    /// The page before, while the new one slides in.
    turned: Cell<Option<(Page, Instant)>>,
    /// Whether the panel chose its page since it opened, which it does
    /// once, for the news where some is unread.
    opened: Cell<bool>,
    /// The news item unfolded, by its place, and the one before, folding
    /// while it unfolds.
    article: Cell<Option<usize>>,
    unfolded: Cell<Option<(Option<usize>, Instant)>>,
    /// How far the news are scrolled, at the shipped size, and where from
    /// it glides there.
    scroll: Cell<f32>,
    scroll_from: Cell<(f32, Option<Instant>)>,
    /// Since when the terminal shows, or the pages again, fading in.
    viewed: Cell<Option<Instant>>,
    /// Each news item's text in lines, by its link, laid out once.
    bodies: RefCell<HashMap<String, Body>>,
    /// Drawn on the settings, where a widget no bar holds shows made-up
    /// updates, its reader resting.
    stand_in: bool,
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
    /// A package's row, and the button on it that leaves it out of the
    /// update, or takes it in again.
    Row(usize),
    Exclude(usize),
    News(usize),
    /// The button on an unfolded item's row that opens it in the browser.
    Browser(usize),
    Stop,
    Back,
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

/// `text` in lines no wider than `width` in `face` at `size`, broken
/// between words, and inside a word too long for a line of its own, as a
/// link is.
fn wrap(pen: &mut Pen, face: Face, text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let joined = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if pen.width_in(face, &joined, size) <= width {
            line = joined;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        for c in word.chars() {
            line.push(c);
            if pen.width_in(face, &line, size) > width {
                line.pop();
                lines.push(std::mem::take(&mut line));
                line.push(c);
            }
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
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

/// The news items not read yet.
fn unread(u: &Updates) -> usize {
    u.news.iter().filter(|n| !check::read(&n.link)).count()
}

/// `x` across and `y` down from the panel's corner at the shipped size,
/// on the monitor.
fn pt(s: &Sheet, x: f32, y: f32) -> Point {
    Point::new(s.p0.x + s.g(x), s.p0.y + s.g(y))
}

/// `symbol` in `ink`, in the middle of `rect` on the monitor.
fn icon_in(s: &mut Sheet, rect: [Point; 2], symbol: Symbol, ink: Rgba) {
    let c = Point::new((rect[0].x + rect[1].x) / 2.0, (rect[0].y + rect[1].y) / 2.0);
    let side = (rect[1].y - rect[0].y) * 0.6;
    s.pen.icon(s.scene, symbol, c, side, ink);
}

/// Fast, then settling, as `t` runs from 0 to 1.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// How far a change begun at `since` has come, from 0 to 1, eased.
fn progress(since: Option<Instant>) -> f32 {
    since.map_or(1.0, |s| {
        ease(s.elapsed().as_secs_f32() / MOTION.as_secs_f32())
    })
}

/// Clips what is pushed from now on to `rect` as well as to the window set
/// already, its edges fading over `fade` where they are the inner ones.
/// Returns the window before, to set again after.
fn clip(scene: &mut Scene, rect: [Point; 2], fade: [f32; 4]) -> Option<Window> {
    let outer = scene.set_window(None);
    let mut w = Window { rect, fade };
    if let Some(o) = outer {
        let ([a, b], [c, d]) = (rect, o.rect);
        if c.x > a.x {
            (w.rect[0].x, w.fade[0]) = (c.x, o.fade[0]);
        }
        if c.y > a.y {
            (w.rect[0].y, w.fade[1]) = (c.y, o.fade[1]);
        }
        if d.x < b.x {
            (w.rect[1].x, w.fade[2]) = (d.x, o.fade[2]);
        }
        if d.y < b.y {
            (w.rect[1].y, w.fade[3]) = (d.y, o.fade[3]);
        }
    }
    scene.set_window(Some(w));
    outer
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
                let h = lines.len() as f32 * CODE + 12.0;
                marks.push((y, Mark::Block(h), String::new()));
                for (i, line) in lines.into_iter().enumerate() {
                    marks.push((y + 6.0 + i as f32 * CODE, Mark::Code, line.to_owned()));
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
        _settings: &config::UpdatesSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
    ) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            page: Cell::new(Page::Packages),
            turned: Cell::new(None),
            opened: Cell::new(false),
            article: Cell::new(None),
            unfolded: Cell::new(None),
            scroll: Cell::new(0.0),
            scroll_from: Cell::new((0.0, None)),
            viewed: Cell::new(None),
            bodies: RefCell::new(HashMap::new()),
            stand_in: false,
        }
    }

    pub(crate) fn stand_in(&mut self) {
        self.stand_in = true;
    }

    /// The updates as checked, or the made-up ones while it stands in for a
    /// widget no bar holds.
    fn updates(&self) -> Updates {
        if self.stand_in && !check::followed() {
            return check::sample();
        }
        check::updates()
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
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
        self.turned.set(Some((before, Instant::now())));
        if before == Page::News {
            check::mark_read(&self.updates().news);
        }
    }

    /// Whether something on the panel is on its way, for a frame at a time.
    fn moving(&self) -> bool {
        let since = [
            self.turned.get().map(|t| t.1),
            self.unfolded.get().map(|u| u.1),
            self.scroll_from.get().1,
            self.viewed.get(),
        ];
        since.into_iter().flatten().any(|s| s.elapsed() < MOTION)
    }

    /// How far the news are scrolled now, on the way to where they go.
    fn scrolled(&self) -> f32 {
        let (from, since) = self.scroll_from.get();
        from + (self.scroll.get() - from) * progress(since)
    }

    fn scroll_to(&self, to: f32) {
        let now = self.scrolled();
        self.scroll_from.set((now, Some(Instant::now())));
        self.scroll.set(to);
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
        let most = TALLEST - (HEADER + TOOLS + SPACE + TITLE + 6.0 + FOOT);
        (content, content.min(most))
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
            let (w, h) = TERM;
            let hit = if t.done.is_some() {
                Hit::Back
            } else {
                Hit::Stop
            };
            let y = h - FOOT - BUTTON;
            return (vec![(hit, [INSET, y, INSET + BUTTON, y + BUTTON])], w, h);
        }
        let y = HEADER + (TOOLS - BUTTON) / 2.0;
        let at = |x: f32| [x, y, x + BUTTON, y + BUTTON];
        let right = WIDTH - INSET;
        let mut hits = vec![
            (Hit::Tab(Page::Packages), at(INSET)),
            (Hit::Tab(Page::News), at(INSET + BUTTON + 6.0)),
            (Hit::Check, at(right - 2.0 * BUTTON - 6.0)),
            (Hit::Update, at(right - BUTTON)),
        ];
        let mut y = HEADER + TOOLS + SPACE + TITLE;
        match page {
            Page::Packages => {
                for i in 0..u.packages.len().min(MOST) {
                    let row = [INSET, y, right, y + PACKAGE];
                    let button = [right - PAD - 22.0, y + 3.0, right - PAD, y + PACKAGE - 3.0];
                    hits.push((Hit::Exclude(i), button));
                    hits.push((Hit::Row(i), row));
                    y += PACKAGE;
                }
                let more = u.packages.len() > MOST;
                if u.packages.is_empty() || more {
                    y += PACKAGE;
                }
            }
            Page::News => {
                let (_, view) = self.news_height(u);
                let (top, bottom) = (y, y + view);
                let scroll = self.scrolled();
                for (i, row, _) in self.news_rows(u) {
                    let at = top + row - scroll;
                    let (y0, y1) = (at.max(top), (at + NEWS).min(bottom));
                    if y1 <= y0 {
                        continue;
                    }
                    if self.article.get() == Some(i) && at >= top && at + NEWS <= bottom {
                        let x = right - PAD - 26.0;
                        hits.push((Hit::Browser(i), [x, at + 9.0, x + 26.0, at + 35.0]));
                    }
                    hits.push((Hit::News(i), [INSET, y0, right, y1]));
                }
                y = bottom;
            }
        }
        (hits, WIDTH, y + 6.0 + FOOT)
    }

    fn hit(&self, at: Point, p0: Point) -> Option<Hit> {
        let (x, y) = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        let (hits, ..) = self.layout(&self.updates(), term::term().as_ref());
        (hits.into_iter())
            .find(|&(_, [x0, y0, x1, y1])| x >= x0 && x <= x1 && y >= y0 && y <= y1)
            .map(|(hit, _)| hit)
    }

    /// A button with a picture, in the box `[x0, y0, x1, y1]` at the
    /// shipped size: filled in `fill` where given, tinted while `on`, faint
    /// otherwise, and faded where it does nothing now.
    #[allow(clippy::too_many_arguments)]
    fn button(
        &self,
        s: &mut Sheet,
        [x0, y0, x1, y1]: [f32; 4],
        symbol: Symbol,
        fill: Option<Rgba>,
        on: bool,
        lit: bool,
        idle: bool,
    ) {
        let rect = [
            Point::new(s.p0.x + s.g(x0), s.p0.y + s.g(y0)),
            Point::new(s.p0.x + s.g(x1), s.p0.y + s.g(y1)),
        ];
        let theme = s.pen.theme;
        let fade = if idle { 0.45 } else { 1.0 };
        let (bg, ink) = match (fill, on) {
            (Some(f), _) => (
                f.faded((if lit { 1.0 } else { 0.85 }) * fade * s.fade),
                theme.surface.faded(s.fade),
            ),
            (None, true) => (
                theme.primary.faded(0.18 * s.fade),
                theme.primary.faded(s.fade),
            ),
            (None, false) => (s.ink(if lit { 0.1 } else { 0.05 }), s.ink(0.75 * fade)),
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
        let lit = pointer.and_then(|at| self.hit(at, p0));
        let (_, w, _) = self.layout(&u, t.as_ref());
        let before = clip(scene, [p0, p1], [0.0, 0.0, 0.0, self.g(14.0)]);
        let e = progress(self.viewed.get());
        let at = Point::new(p0.x, p0.y + self.g(10.0) * (1.0 - e));
        let mut s = Sheet::new(scene, pen, at, self.size, fade * e).wide(w);
        match &t {
            Some(t) => self.draw_term(&mut s, t, lit),
            None => self.draw_pages(&mut s, &u, lit),
        }
        scene.set_window(before);
    }

    fn draw_pages(&self, s: &mut Sheet, u: &Updates, lit: Option<Hit>) {
        let n = counted(u);
        let subtitle = match (u.checking, n, &u.checked) {
            (true, _, _) => "Checking…".to_owned(),
            (false, 0, Some(at)) => format!("Up to date · checked {at}"),
            (false, 1, Some(at)) => format!("1 update · checked {at}"),
            (false, n, Some(at)) => format!("{n} updates · checked {at}"),
            (false, _, None) => "Not checked yet".to_owned(),
        };
        let accent = s.pen.theme.primary;
        s.header(Symbol::Package, "Updates", &subtitle, accent);
        let (hits, ..) = self.layout(u, None);
        let accent = s.pen.theme.primary;
        let page = self.page.get();
        let e = progress(self.turned.get().map(|t| t.1));
        let from = self.turned.get().map(|t| t.0).filter(|_| e < 1.0);
        let rect_of = |hit: Hit| {
            (hits.iter())
                .find(|(h, _)| *h == hit)
                .map_or([0.0; 4], |&(_, r)| r)
        };
        // The tabs: a pill under the page shown, gliding from the one
        // before.
        for p in [Page::Packages, Page::News] {
            let r = rect_of(Hit::Tab(p));
            let lit = lit == Some(Hit::Tab(p));
            s.scene.push(RoundedRect {
                p0: pt(s, r[0], r[1]),
                p1: pt(s, r[2], r[3]),
                radii: [s.g(9.0); 4],
                color: s.ink(if lit { 0.1 } else { 0.05 }),
            });
        }
        let (a, b) = (
            rect_of(Hit::Tab(from.unwrap_or(page))),
            rect_of(Hit::Tab(page)),
        );
        let x = a[0] + (b[0] - a[0]) * e;
        s.scene.push(RoundedRect {
            p0: pt(s, x, b[1]),
            p1: pt(s, x + BUTTON, b[3]),
            radii: [s.g(9.0); 4],
            color: accent.faded(0.18 * s.fade),
        });
        for p in [Page::Packages, Page::News] {
            let symbol = match p {
                Page::Packages => Symbol::Package,
                Page::News => Symbol::News,
            };
            let ink = if p == page {
                s.faded(accent)
            } else {
                s.ink(0.75)
            };
            let r = rect_of(Hit::Tab(p));
            icon_in(s, [pt(s, r[0], r[1]), pt(s, r[2], r[3])], symbol, ink);
            // A dot on the news' button while some is unread.
            if p == Page::News && unread(u) > 0 {
                s.scene.push(Circle {
                    center: pt(s, r[2] - 6.0, r[1] + 6.0),
                    r: s.g(3.5),
                    color: s.faded(accent),
                });
            }
        }
        let is = |h: Hit| lit == Some(h);
        let check = rect_of(Hit::Check);
        self.button(
            s,
            check,
            Symbol::Refresh,
            None,
            false,
            is(Hit::Check),
            u.checking,
        );
        let fill = (n > 0).then_some(accent);
        let update = rect_of(Hit::Update);
        self.button(
            s,
            update,
            Symbol::Install,
            fill,
            false,
            is(Hit::Update),
            n == 0,
        );
        // The pages under the buttons: the one before sliding out, the new
        // one in from the side of its tab, both fading at the card's sides.
        let window = [
            pt(s, 0.0, HEADER + TOOLS),
            pt(s, WIDTH, TALLEST.max(HEADER + TOOLS)),
        ];
        let before = clip(s.scene, window, [s.g(INSET), 0.0, s.g(INSET), 0.0]);
        let (x0, fade) = (s.p0.x, s.fade);
        let way = if page == Page::News { 1.0 } else { -1.0 };
        let slide = s.g(56.0);
        if let Some(from) = from {
            s.p0.x = x0 - way * slide * e;
            // Gone well before the new one is all there, so that the two
            // are never both half seen for long.
            s.fade = fade * (1.0 - e).powi(2);
            let (old, ..) = self.layout_on(u, None, from);
            self.draw_page(s, u, from, &old, None);
        }
        s.p0.x = x0 + way * slide * (1.0 - e);
        s.fade = fade * e;
        self.draw_page(s, u, page, &hits, lit);
        (s.p0.x, s.fade) = (x0, fade);
        s.scene.set_window(before);
    }

    fn draw_page(
        &self,
        s: &mut Sheet,
        u: &Updates,
        page: Page,
        hits: &[(Hit, [f32; 4])],
        lit: Option<Hit>,
    ) {
        match page {
            Page::Packages => self.draw_packages(s, u, hits, lit),
            Page::News => self.draw_news(s, u, lit),
        }
    }

    fn draw_packages(
        &self,
        s: &mut Sheet,
        u: &Updates,
        hits: &[(Hit, [f32; 4])],
        lit: Option<Hit>,
    ) {
        let (left, right) = (s.left(), s.right());
        let top = HEADER + TOOLS + SPACE;
        let rows = u.packages.len().clamp(1, MOST + 1) as f32;
        s.tile(left, right, top, top + TITLE + rows * PACKAGE + 6.0);
        let ignored = check::ignored();
        let aur = u.packages.iter().filter(|p| p.aur).count();
        let note = match (aur, ignored.len()) {
            (0, 0) => String::new(),
            (a, 0) => format!("{a} from the AUR"),
            (0, i) => format!("{i} left out"),
            (a, i) => format!("{a} from the AUR · {i} left out"),
        };
        s.tile_title(left, right, top, "Packages", &note);
        let (size, small) = (s.g(11.0), s.g(9.5));
        let theme = s.pen.theme;
        for (i, p) in u.packages.iter().take(MOST).enumerate() {
            let y0 = s.p0.y + s.g(top + TITLE + i as f32 * PACKAGE);
            let middle = y0 + s.g(PACKAGE / 2.0);
            let out = ignored.contains(&p.name);
            let hovered = matches!(lit, Some(Hit::Row(r) | Hit::Exclude(r)) if r == i);
            if hovered {
                s.scene.push(RoundedRect {
                    p0: Point::new(left + s.g(4.0), y0 + s.g(1.0)),
                    p1: Point::new(right - s.g(4.0), y0 + s.g(PACKAGE - 1.0)),
                    radii: [s.g(8.0); 4],
                    color: s.ink(0.05),
                });
            }
            let x = left + s.g(PAD);
            // The button that leaves it out, while the pointer is on its
            // row, and while it is out, the one that takes it in again.
            let end = if hovered || out {
                let rect = (hits.iter())
                    .find(|(h, _)| *h == Hit::Exclude(i))
                    .map_or([0.0; 4], |&(_, r)| r);
                let symbol = if out {
                    Symbol::Include
                } else {
                    Symbol::Exclude
                };
                let c = Point::new(s.p0.x + s.g((rect[0] + rect[2]) / 2.0), middle);
                let side = s.g(17.0);
                let on = lit == Some(Hit::Exclude(i));
                let ink = match (on, out) {
                    (true, false) => s.faded(theme.alert),
                    (true, true) => s.faded(theme.primary),
                    (false, _) => s.ink(0.55),
                };
                s.pen.icon(s.scene, symbol, c, side, ink);
                s.p0.x + s.g(rect[0] - 6.0)
            } else {
                right - s.g(PAD)
            };
            let versions = if out {
                "left out".to_owned()
            } else {
                format!("{} → {}", p.old, p.new)
            };
            let vw = s.pen.width(&versions, small).min(s.g(160.0));
            let versions = s.pen.fit_in(Family::Sans, &versions, vw, small);
            let mut name_room = end - vw - s.g(10.0) - x;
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
            let at = Point::new(end, middle - s.pen.capitals(0.0, small));
            let ink = s.ink(if out { 0.35 } else { 0.5 });
            s.pen.write(s.scene, &versions, at, Align::End, small, ink);
        }
        let n = u.packages.len();
        let empty = if n == 0 {
            Some(if u.checking {
                "Looking for updates…".to_owned()
            } else {
                "Everything is up to date".to_owned()
            })
        } else if n > MOST {
            Some(format!("and {} more", n - MOST))
        } else {
            None
        };
        if let Some(text) = empty {
            let row = if n == 0 { 0.5 } else { MOST as f32 + 0.5 };
            let middle = s.p0.y + s.g(top + TITLE + row * PACKAGE);
            let at = Point::new(left + s.g(PAD), middle - s.pen.capitals(0.0, small));
            let ink = s.ink(0.45);
            s.pen.write(s.scene, &text, at, Align::Start, small, ink);
        }
    }

    /// The news in a window the wheel scrolls, each item a row with its
    /// title and date, and the one unfolded with its text under it on a
    /// band of its own and a button that opens it in the browser.
    fn draw_news(&self, s: &mut Sheet, u: &Updates, lit: Option<Hit>) {
        self.measure(s.pen, u);
        let (left, right) = (s.left(), s.right());
        let top = HEADER + TOOLS + SPACE;
        let (content, view) = self.news_height(u);
        s.tile(left, right, top, top + TITLE + view + 6.0);
        let fresh = u.news.iter().filter(|n| !check::read(&n.link)).count();
        let note = if fresh > 0 {
            format!("{fresh} unread")
        } else {
            String::new()
        };
        s.tile_title(left, right, top, "Arch news", &note);
        let (size, small) = (s.g(11.0), s.g(9.5));
        if u.news.is_empty() {
            let middle = s.p0.y + s.g(top + TITLE + PACKAGE / 2.0);
            let at = Point::new(left + s.g(PAD), middle - s.pen.capitals(0.0, small));
            let ink = s.ink(0.45);
            s.pen
                .write(s.scene, "No news read", at, Align::Start, small, ink);
            return;
        }
        let list = top + TITLE;
        let window = [pt(s, -INSET, list), pt(s, WIDTH + INSET, list + view)];
        let before = clip(s.scene, window, [0.0, s.g(6.0), 0.0, s.g(14.0)]);
        let scroll = self.scrolled();
        let accent = s.pen.theme.primary;
        for (i, row, open) in self.news_rows(u) {
            let y = list + row - scroll;
            if y > list + view || y + NEWS + open < list {
                continue;
            }
            let item = &u.news[i];
            let unfolded = self.article.get() == Some(i);
            if open > 0.0 {
                s.scene.push(RoundedRect {
                    p0: pt(s, INSET + 4.0, y + 2.0),
                    p1: pt(s, WIDTH - INSET - 4.0, y + NEWS + open - 2.0),
                    radii: [s.g(9.0); 4],
                    color: s.ink(0.045),
                });
            }
            if lit == Some(Hit::News(i)) {
                s.scene.push(RoundedRect {
                    p0: pt(s, INSET + 4.0, y + 2.0),
                    p1: pt(s, WIDTH - INSET - 4.0, y + NEWS - 2.0),
                    radii: [s.g(9.0); 4],
                    color: s.ink(0.05),
                });
            }
            let y0 = s.p0.y + s.g(y);
            let fresh = !check::read(&item.link);
            let x = left + s.g(PAD + 12.0);
            if fresh {
                s.scene.push(Circle {
                    center: Point::new(left + s.g(PAD + 3.0), y0 + s.g(15.0)),
                    r: s.g(3.5),
                    color: s.faded(accent),
                });
            }
            let mut end = right - s.g(PAD);
            if unfolded {
                let r = [right - s.g(PAD + 26.0), y0 + s.g(9.0)];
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
        s.scene.set_window(before);
        // While the news are higher than the window, a thumb at its side.
        if content > view {
            let most = content - view;
            let track = s.g(view);
            let thumb = track * view / content;
            let along = (scroll / most).clamp(0.0, 1.0);
            let y0 = s.p0.y + s.g(list) + (track - thumb) * along;
            let x = right + s.g(8.0);
            s.scene.push(RoundedRect {
                p0: Point::new(x - 1.5, y0),
                p1: Point::new(x + 1.5, y0 + thumb),
                radii: [1.5; 4],
                color: s.ink(0.25),
            });
        }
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
        let x = s.left() + s.g(PAD + 12.0);
        let right = s.right() - s.g(PAD);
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
                    let size = s.g(MONO);
                    let middle = pt(s, 0.0, y + CODE / 2.0).y;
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

    /// The update running, or ended: what it printed, its last lines, on a
    /// dark tile in a monospaced font, and a button that stops it, or once
    /// it ended, goes back to the packages.
    fn draw_term(&self, s: &mut Sheet, t: &Term, lit: Option<Hit>) {
        let (title, ok) = match t.done {
            None => ("Updating", true),
            Some(0) => ("Updated", true),
            Some(_) => ("The update failed", false),
        };
        let accent = s.pen.theme.primary;
        s.header(Symbol::Package, title, &t.command, accent);
        let (_, h) = TERM;
        let (left, right) = (s.left(), s.right());
        let top = HEADER;
        let bottom = h - FOOT - BUTTON - SPACE;
        s.scene.push(RoundedRect {
            p0: Point::new(left, s.p0.y + s.g(top)),
            p1: Point::new(right, s.p0.y + s.g(bottom)),
            radii: [s.g(10.0); 4],
            color: Rgba::from_hex(0x000000, 0.35 * s.fade),
        });
        let face = Face::Named("monospace");
        let size = s.g(MONO);
        let room = (right - left) - s.g(2.0 * PAD);
        let rows = ((bottom - top - 2.0 * 10.0) / LINE).floor().max(1.0) as usize;
        let shown = &t.lines[t.lines.len().saturating_sub(rows)..];
        for (i, line) in shown.iter().enumerate() {
            let y = s.p0.y + s.g(top + 10.0 + (i as f32 + 0.5) * LINE);
            let text = s.pen.fit_in(face, line, room, size);
            let ink = s.ink(0.85);
            let at = Point::new(left + s.g(PAD), y);
            s.pen
                .write_in(face, s.scene, &text, at, Align::Start, size, ink);
        }
        let (hits, ..) = self.layout(&Updates::default(), Some(t));
        for (hit, rect) in hits {
            let is = lit == Some(hit);
            match hit {
                Hit::Stop => self.button(
                    s,
                    rect,
                    Symbol::Stop,
                    Some(s.pen.theme.alert),
                    false,
                    is,
                    false,
                ),
                _ => self.button(s, rect, Symbol::ChevronLeft, None, false, is, false),
            }
        }
        let note = match t.done {
            None => "Type here: the keys go to the update".to_owned(),
            Some(code) if ok => format!("Done · exit {code}"),
            Some(code) => format!("Ended · exit {code}"),
        };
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

    /// The box, and after it how many have updates, where any have.
    fn length(&self) -> f32 {
        let n = counted(&self.updates());
        let text = if n > 0 {
            GAP + text_w(&n.to_string(), self.size)
        } else {
            0.0
        };
        (self.side + 2.0 * ROOM + text) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let u = self.updates();
        let k = self.k;
        let side = self.side * k;
        let x0 = center.x - self.length() / 2.0 + ROOM * k;
        let c = Point::new(x0 + side / 2.0, center.y);
        let theme = pen.theme;
        let n = counted(&u);
        // In the accent while there is something to update or it updates.
        let rest = pen.icons.rest(theme);
        let ink = if term::running() || n > 0 {
            theme.primary
        } else if u.checking {
            rest.faded(0.5)
        } else {
            rest
        };
        pen.icon(scene, Symbol::Package, c, side, ink);
        // A dot on the box's corner while there is news unread.
        if unread(&u) > 0 {
            let high = side * symbols::INK;
            let dot = Point::new(c.x + high * 0.42, c.y - high * 0.38);
            scene.push(Circle {
                center: dot,
                r: high * 0.2,
                color: theme.surface,
            });
            scene.push(Circle {
                center: dot,
                r: high * 0.13,
                color: theme.primary,
            });
        }
        if n > 0 {
            let size = self.size * k;
            let at = Point::new(x0 + side + GAP * k, center.y - pen.capitals(0.0, size));
            pen.write(
                scene,
                &n.to_string(),
                at,
                Align::Start,
                size,
                theme.on_surface.alpha(0.9),
            );
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        match counted(&self.updates()) {
            0 => "up to date".into(),
            1 => "1 update".into(),
            n => format!("{n} updates"),
        }
    }

    fn panel_size(&self) -> (f32, f32) {
        let u = self.updates();
        self.choose_page(&u);
        let (_, w, h) = self.layout(&u, term::term().as_ref());
        (self.g(w), self.g(h))
    }

    /// How many wait, then how many of them the AUR's are, and the news
    /// not read yet, which the bar shows only as a dot.
    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        let u = self.updates();
        let waiting = waiting(&u);
        let count = match waiting.len() {
            0 => "up to date".to_owned(),
            n => n.to_string(),
        };
        let mut h = super::Hover::lead(
            Mark::Symbol(Symbol::Package),
            Tone::Accent,
            "Updates",
            count,
        );
        let aur = waiting.iter().filter(|p| p.aur).count();
        if aur > 0 {
            h = h.fact(
                Mark::Symbol(Symbol::Package),
                Tone::Second,
                "AUR",
                aur.to_string(),
            );
        }
        let news = unread(&u);
        if news > 0 {
            h = h.fact(
                Mark::Symbol(Symbol::News),
                Tone::Alert,
                "News",
                format!("{news} unread"),
            );
        }
        Some(h)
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

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2]) -> Pressed {
        match self.hit(at, p0) {
            Some(Hit::Tab(page)) => self.turn(page),
            Some(Hit::Check) => check::ask(),
            Some(Hit::Update) if counted(&self.updates()) > 0 => {
                term::run(&term::command(&check::ignored()));
                self.viewed.set(Some(Instant::now()));
            }
            Some(Hit::Exclude(i)) => {
                if let Some(p) = self.updates().packages.get(i) {
                    check::toggle_ignored(&p.name);
                }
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
                let to = match open {
                    Some(i) => (i as f32 * NEWS).min(most),
                    None => self.scroll.get().min(most),
                };
                self.scroll_to(to);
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
            Some(Hit::Back) => {
                term::dismiss();
                self.viewed.set(Some(Instant::now()));
            }
            _ => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        !matches!(self.hit(at, p0), None | Some(Hit::Row(_)))
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    /// The news, gliding a notch of the wheel at a time, as far as their
    /// end.
    fn scroll_panel(&self, _at: Point, _rect: [Point; 2], steps: f32) -> bool {
        if self.page.get() != Page::News || term::term().is_some() {
            return false;
        }
        let (content, view) = self.news_height(&self.updates());
        let most = (content - view).max(0.0);
        let to = (self.scroll.get() + steps * NOTCH).clamp(0.0, most);
        if to == self.scroll.get() {
            return false;
        }
        self.scroll_to(to);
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
        self.turned.set(None);
        self.viewed.set(None);
        self.scroll.set(0.0);
        self.scroll_from.set((0.0, None));
    }

    /// A frame at a time while something on the panel is on its way;
    /// otherwise the checks and the update nudge the shell.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        self.moving().then_some(Duration::from_millis(12))
    }
}
