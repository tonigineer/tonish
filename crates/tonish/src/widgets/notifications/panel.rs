//! The bell's panel: its band, with how many notifications ask for an
//! answer and how long since the last came, over two tiles, their buttons
//! in the look the settings chose for choices. Do not disturb's starts it
//! for one of three lengths, and while it holds, says until when and how
//! many it held back, with +1 hour and End in place of the lengths. The
//! history's lists the notifications by app, the app with the newest first
//! and its newest at the top: each with how long ago it came, its summary,
//! its body up to four lines and its actions as buttons, a dot on those
//! unseen as the panel opened, and × under the pointer; with Clear for
//! each app, and Clear all. Opening it marks every notification seen. Past
//! the most a panel grows to, the history scrolls inside its tile.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use jiff::Zoned;
use jiff::civil::Time;
use renderer::{Point, RoundedRect, Scene};

use super::server::{self, Notification, Reason, Serving, Urgency};
use super::{Bodies, Dnd, Quiet, TRACK, dnd, dot, draw_icon, set_dnd, until_text};
use crate::fonts::{self, Family};
use crate::icons::symbols::Symbol;
use crate::looks::{self, Ink};
use crate::units::{ago, minutes};
use crate::widgets::lines;
use crate::widgets::sheet::{self, BAND, INSET, PAD, SPACE, Sheet, clip};
use crate::widgets::{Align, Pen, Pressed, grown};

/// At the shipped size: the panel's width, as the other panels with a band
/// have it; a tile's title row, and the room under its last row; the room
/// under Do not disturb's buttons; an app's heading; and the room under the
/// last tile.
const WIDTH: f32 = sheet::PAIR_WIDTH;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 8.0;
const DND_FOOT: f32 = 12.0;
const GROUP: f32 = 30.0;
const FOOT: f32 = 16.0;
/// Where a tile's rows start and end across, at the shipped size.
const ROW_X: f32 = INSET + PAD;
const END: f32 = WIDTH - INSET - PAD;
/// At the shipped size: Clear all's width, an app's Clear's, and the most
/// an action's button takes, so that one or two of them don't stretch
/// across the whole row.
const CLEAR_ALL: f32 = 78.0;
const CLEAR: f32 = 58.0;
const ACTION: f32 = 120.0;
/// At the shipped size: the width of +1 hour and of End, and the room
/// between two of Do not disturb's buttons.
const DND_BUTTON: f32 = 64.0;
const DND_APART: f32 = 8.0;
/// An item at the shipped size: the room above and under it; where its
/// text starts, after its dot, and the room its time and × keep at the
/// end of its first line; its summary's and its body's size and line, and
/// how many of the body's lines show; the progress's room and thickness;
/// and its actions' room above them and between two.
const ITEM_TOP: f32 = 7.0;
const ITEM_BOTTOM: f32 = 9.0;
const TEXT_X: f32 = ROW_X + 12.0;
const END_ROOM: f32 = 44.0;
const SUMMARY: (f32, f32) = (12.0, 18.0);
const BODY: (f32, f32) = (11.0, 15.0);
const BODY_LINES: usize = 4;
const PROGRESS: (f32, f32) = (6.0, 4.0);
const ACTIONS: (f32, f32) = (8.0, 6.0);
const MOST_ACTIONS: usize = 3;
/// The most the panel grows to at the shipped size, past which the
/// history scrolls, as the updates' news do, and how far a notch of the
/// wheel scrolls it.
const TALLEST: f32 = 560.0;
const NOTCH: f32 = 48.0;

/// The width a body is laid out in, at the shipped size.
const TEXT_W: f32 = END - TEXT_X;

/// What a press on the panel does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// Do not disturb's buttons: one for each length while it is off, and
    /// +1 hour and End while it holds.
    Start(Quiet),
    Extend,
    End,
    ClearAll,
    /// The Clear on the heading of the app in that place.
    Clear(usize),
    Close(u32),
    Action(u32, usize),
    Item(u32),
}

/// What the history's tile draws, from the top down, at the shipped size.
enum Row<'a> {
    Group {
        index: usize,
        app: &'a str,
        icon: &'a str,
        top: f32,
    },
    Item {
        n: &'a Notification,
        top: f32,
        height: f32,
    },
    Empty {
        text: &'static str,
        top: f32,
    },
}

struct Layout<'a> {
    hits: Vec<(Hit, [f32; 4])>,
    rows: Vec<Row<'a>>,
    /// Do not disturb's tile and the history's, each from its top down.
    dnd: (f32, f32),
    history: (f32, f32),
    /// The history's window down the panel.
    view: (f32, f32),
    /// How high the whole history is, of which the window shows a part.
    content: f32,
    height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct State {
    /// When Do not disturb's morning button ends it.
    morning: Time,
    /// Those unseen as it opened, which keep their dot while it shows.
    fresh: RefCell<Vec<u32>>,
    scroll: Cell<f32>,
    bodies: Bodies,
}

impl State {
    pub(super) fn new(morning: Time) -> Self {
        Self {
            morning,
            ..Self::default()
        }
    }

    pub(super) fn size(&self, list: &[Notification]) -> (f32, f32) {
        let layout = self.layout(list, dnd(&Zoned::now()).as_ref());
        (WIDTH, layout.height)
    }

    /// How many of those unseen as the panel opened were kept quiet as
    /// they came. Opening it marks every one seen, and once seen, one no
    /// longer waits for anyone.
    fn held(&self, list: &[Notification]) -> usize {
        let fresh = self.fresh.borrow();
        (list.iter())
            .filter(|n| n.held && fresh.contains(&n.id))
            .count()
    }

    /// How many of `n`'s body's lines show: as laid out with the fonts,
    /// or guessed from its letters until it has been.
    fn lines(&self, n: &Notification) -> usize {
        let laid = (self.bodies.borrow().get(&n.id))
            .filter(|(body, _)| *body == n.body)
            .map(|(_, lines)| lines.len());
        let lines = laid.unwrap_or_else(|| {
            let guess = |t: &str| t.chars().count() as f32 * BODY.0 * 0.55;
            (n.body.lines())
                .map(|l| fonts::wrap(l.trim(), TEXT_W, guess).len())
                .sum()
        });
        lines.min(BODY_LINES)
    }

    fn item_height(&self, n: &Notification) -> f32 {
        let mut h = ITEM_TOP + SUMMARY.1 + self.lines(n) as f32 * BODY.1 + ITEM_BOTTOM;
        if n.value.is_some() {
            h += PROGRESS.0 + PROGRESS.1;
        }
        if !n.actions.is_empty() {
            h += ACTIONS.0 + looks::CHOICE;
        }
        h
    }

    fn layout<'a>(&self, list: &'a [Notification], quiet: Option<&Dnd>) -> Layout<'a> {
        let mut hits = Vec::new();
        // Do not disturb's buttons in the row under its title, either way,
        // so that its tile keeps its height: off, a length in each third;
        // on, +1 hour and End at the right, and the rest takes no press.
        let top = BAND;
        let (y0, y1) = (top + TITLE, top + TITLE + looks::CHOICE);
        match quiet {
            None => {
                let offered = Quiet::offered(self.morning);
                let n = offered.len() as f32;
                let w = (END - ROW_X - DND_APART * (n - 1.0)) / n;
                for (i, quiet) in offered.into_iter().enumerate() {
                    let x = ROW_X + i as f32 * (w + DND_APART);
                    hits.push((Hit::Start(quiet), [x, y0, x + w, y1]));
                }
            }
            Some(d) => {
                let x = END - DND_BUTTON;
                // Until I stop has no end to move.
                if d.quiet != Quiet::Stopped {
                    let x = x - DND_APART - DND_BUTTON;
                    hits.push((Hit::Extend, [x, y0, x + DND_BUTTON, y1]));
                }
                hits.push((Hit::End, [x, y0, END, y1]));
            }
        }
        let dnd = (top, y1 + DND_FOOT);
        // The history, with Clear all at its title's right, where other
        // panels' tiles have their switch.
        let top = dnd.1 + SPACE;
        if !list.is_empty() {
            let middle = top + TITLE / 2.0;
            let half = looks::CHOICE / 2.0;
            hits.push((
                Hit::ClearAll,
                [END - CLEAR_ALL, middle - half, END, middle + half],
            ));
        }
        let view_top = top + TITLE;
        let scroll = self.scroll.get();
        let mut rows = Vec::new();
        let mut y = 0.0;
        if list.is_empty() {
            let text = match server::serving() {
                Serving::Yes => "Nothing new",
                Serving::Waiting => "Another program shows notifications",
                Serving::Unavailable => "Notifications unavailable",
                Serving::Off => "Notifications are off",
            };
            rows.push(Row::Empty {
                text,
                top: view_top,
            });
            y = lines::ROW;
        }
        // By app, in the order of each app's newest.
        let mut groups: Vec<(&str, Vec<&Notification>)> = Vec::new();
        for n in list {
            match groups.iter_mut().find(|(app, _)| *app == n.app) {
                Some((_, items)) => items.push(n),
                None => groups.push((&n.app, vec![n])),
            }
        }
        let mut item_hits = Vec::new();
        for (index, (app, items)) in groups.iter().enumerate() {
            let at = view_top + y - scroll;
            let icon = items
                .iter()
                .map(|n| n.icon.as_str())
                .find(|i| !i.is_empty());
            rows.push(Row::Group {
                index,
                app,
                icon: icon.unwrap_or_default(),
                top: at,
            });
            let y0 = at + (GROUP - looks::CHOICE) / 2.0;
            item_hits.push((
                Hit::Clear(index),
                [END - CLEAR, y0, END, y0 + looks::CHOICE],
            ));
            y += GROUP;
            for n in items {
                let at = view_top + y - scroll;
                let height = self.item_height(n);
                rows.push(Row::Item { n, top: at, height });
                let close = [
                    END - 18.0,
                    at + 2.0,
                    END + 4.0,
                    at + ITEM_TOP + SUMMARY.1 + 2.0,
                ];
                item_hits.push((Hit::Close(n.id), close));
                for (i, [x0, x1]) in buttons(n).into_iter().enumerate() {
                    let y1 = at + height - ITEM_BOTTOM;
                    item_hits.push((Hit::Action(n.id, i), [x0, y1 - looks::CHOICE, x1, y1]));
                }
                item_hits.push((Hit::Item(n.id), [ROW_X - 6.0, at, END + 6.0, at + height]));
                y += height;
            }
        }
        let most = TALLEST - view_top - TILE_FOOT - FOOT;
        let view = (view_top, view_top + y.min(most));
        // Only what shows in the window takes a press.
        hits.extend(
            (item_hits.into_iter())
                .filter(|(_, [_, y0, _, y1])| *y1 > view.0 && *y0 < view.1)
                .map(|(hit, [x0, y0, x1, y1])| (hit, [x0, y0.max(view.0), x1, y1.min(view.1)])),
        );
        let history = (top, view.1 + TILE_FOOT);
        Layout {
            hits,
            rows,
            dnd,
            history,
            view,
            content: y,
            height: history.1 + FOOT,
        }
    }

    fn hit(&self, at: Point, p0: Point, size: f32) -> Option<Hit> {
        let g1 = grown(size, 1.0);
        let (x, y) = ((at.x - p0.x) / g1, (at.y - p0.y) / g1);
        let list = server::history();
        let layout = self.layout(&list, dnd(&Zoned::now()).as_ref());
        (layout.hits.into_iter())
            .find(|&(_, [x0, y0, x1, y1])| x >= x0 && x <= x1 && y >= y0 && y <= y1)
            .map(|(hit, _)| hit)
    }

    pub(super) fn press(&self, at: Point, [p0, _]: [Point; 2], size: f32) -> Pressed {
        let now = Zoned::now();
        match self.hit(at, p0, size) {
            Some(Hit::Start(quiet)) => set_dnd(Some(quiet.from(&now))),
            Some(Hit::Extend) => {
                if let Some(mut d) = dnd(&now) {
                    d.extend();
                    set_dnd(Some(d));
                }
            }
            Some(Hit::End) => set_dnd(None),
            Some(Hit::ClearAll) => {
                server::clear(None);
                self.scroll.set(0.0);
            }
            Some(Hit::Clear(index)) => {
                let list = server::history();
                if let Some(app) = apps(&list).get(index) {
                    server::clear(Some(app));
                }
            }
            Some(Hit::Close(id)) => server::close(id, Reason::Dismissed),
            Some(Hit::Action(id, i)) => {
                if let Some((key, _)) = server::get(id).and_then(|n| n.actions.get(i).cloned()) {
                    server::invoke(id, &key);
                }
            }
            // The app's own answer to a click on it, which mostly shows its
            // window, over the panel.
            Some(Hit::Item(id)) if server::get(id).is_some_and(|n| n.default) => {
                server::invoke(id, "default");
                return Pressed::Close;
            }
            Some(Hit::Item(_)) | None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    pub(super) fn pressable(&self, at: Point, [p0, _]: [Point; 2], size: f32) -> bool {
        match self.hit(at, p0, size) {
            Some(Hit::Item(id)) => server::get(id).is_some_and(|n| n.default),
            hit => hit.is_some(),
        }
    }

    /// The history, a notch of the wheel at a time, as far as its end.
    pub(super) fn scroll(&self, steps: f32) -> bool {
        let list = server::history();
        let layout = self.layout(&list, dnd(&Zoned::now()).as_ref());
        let most = (layout.content - (layout.view.1 - layout.view.0)).max(0.0);
        let to = (self.scroll.get() + steps * NOTCH).clamp(0.0, most);
        if to == self.scroll.get() {
            return false;
        }
        self.scroll.set(to);
        true
    }

    /// Before its first draw, which marks every one seen.
    pub(super) fn opened(&self) {
        let list = server::history();
        *self.fresh.borrow_mut() = (list.iter()).filter(|n| !n.seen).map(|n| n.id).collect();
    }

    pub(super) fn closed(&self) {
        self.fresh.borrow_mut().clear();
        self.scroll.set(0.0);
    }

    /// Lays out the bodies not laid out yet with the fonts. Where one
    /// takes another number of lines than guessed, the panel is the wrong
    /// height, and asks again.
    fn measure(&self, pen: &mut Pen, list: &[Notification], size: f32) {
        let width = grown(size, TEXT_W);
        let body = grown(size, BODY.0);
        let mut resized = false;
        for n in list {
            let known = (self.bodies.borrow().get(&n.id)).is_some_and(|(b, _)| *b == n.body);
            if known {
                continue;
            }
            let before = self.lines(n);
            let lines: Vec<String> = (n.body.lines())
                .filter(|l| !l.trim().is_empty())
                .flat_map(|l| fonts::wrap(l.trim(), width, |t| pen.width(t, body)))
                .collect();
            self.bodies
                .borrow_mut()
                .insert(n.id, (n.body.clone(), lines));
            resized |= self.lines(n) != before;
        }
        // Those that went are laid out no more.
        self.bodies
            .borrow_mut()
            .retain(|id, _| list.iter().any(|n| n.id == *id));
        if resized {
            server::tell();
        }
    }

    pub(super) fn draw(
        &self,
        scene: &mut Scene,
        [p0, p1]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
        size: f32,
    ) {
        let list = server::history();
        // One that comes while it shows is seen there.
        server::mark_seen();
        self.measure(pen, &list, size);
        let lit = pointer.and_then(|at| self.hit(at, p0, size));
        let before = clip(scene, [p0, p1], [0.0, 0.0, 0.0, grown(size, 14.0)]);
        let mut s = Sheet::new(scene, pen, p0, size, fade).wide(WIDTH);
        let now = Zoned::now();
        let quiet = dnd(&now);
        let theme = s.pen.theme;
        let [(asks, who), (when, app)] = figures(&list, Instant::now());
        // Nothing waiting needs no colour.
        let asking = match waiting(&list).len() {
            0 => theme.on_surface.alpha(0.6),
            _ => theme.alert,
        };
        let pair = [
            ("Waiting", asks.as_str(), who.as_str(), asking),
            // The second colour, as the panels of two figures give their
            // second: in most schemes the accent is too near the alert
            // colour that Waiting takes for the two to tell apart.
            ("Last", when.as_str(), app.as_str(), theme.secondary),
        ];
        let symbol = match quiet {
            Some(_) => Symbol::Moon,
            None => Symbol::Bell,
        };
        let subtitle = kept(&list);
        let big = s.g(sheet::PAIR_BIG);
        let title = (symbol, "Notifications", Some(subtitle.as_str()));
        s.band(title, &pair, Family::Sans.into(), big);
        let layout = self.layout(&list, quiet.as_ref());
        let (left, right) = (s.left(), s.right());

        let held = self.held(&list);
        draw_dnd(&mut s, &layout, quiet.as_ref(), held, &now, lit);

        let (top, bottom) = layout.history;
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "History", "");
        for &(hit, rect) in &layout.hits {
            if hit == Hit::ClearAll {
                button(&mut s, rect, "Clear all", lit == Some(hit));
            }
        }
        let window = [
            Point::new(s.p0.x, s.p0.y + s.g(layout.view.0)),
            Point::new(s.p0.x + s.g(WIDTH), s.p0.y + s.g(layout.view.1)),
        ];
        let inside = clip(s.scene, window, [0.0, s.g(6.0), 0.0, s.g(10.0)]);
        for row in &layout.rows {
            match *row {
                Row::Empty { text, top } => lines::draw_empty(&mut s, top, text),
                Row::Group {
                    index,
                    app,
                    icon,
                    top,
                } => draw_group(&mut s, index, app, icon, top, lit),
                Row::Item { n, top, height } => self.draw_item(&mut s, n, top, height, lit),
            }
        }
        s.scene.set_window(inside);
        s.scene.set_window(before);
    }

    fn draw_item(&self, s: &mut Sheet, n: &Notification, top: f32, height: f32, lit: Option<Hit>) {
        let theme = s.pen.theme;
        let (k, left) = (s.g(1.0), s.p0.x);
        let g = move |v: f32| v * k;
        let x = move |v: f32| left + v * k;
        let on = lit == Some(Hit::Item(n.id))
            || lit == Some(Hit::Close(n.id))
            || matches!(lit, Some(Hit::Action(id, _)) if id == n.id);
        if on {
            let color = s.ink(0.04);
            s.scene.push(RoundedRect {
                p0: s.at(x(ROW_X - 6.0), top + 2.0),
                p1: s.at(x(END + 6.0), top + height - 2.0),
                radii: [g(9.0); 4],
                color,
            });
        }
        let first = top + ITEM_TOP + SUMMARY.1 / 2.0;
        if self.fresh.borrow().contains(&n.id) {
            let color = match n.urgency {
                server::Urgency::Critical => theme.bad,
                _ => theme.primary,
            };
            dot(s.scene, s.at(x(ROW_X + 3.0), first), g(3.0), s.faded(color));
        }
        let size = g(SUMMARY.0);
        let room = g(TEXT_W - END_ROOM);
        let summary = s.pen.fit_in(Family::Sans, &n.summary, room, size);
        let at = s.at(x(TEXT_X), first);
        let ink = s.ink(0.95);
        s.pen.write(s.scene, &summary, at, Align::Start, size, ink);
        let end = x(END);
        if on {
            let c = s.at(end - g(7.0), first);
            let close = lit == Some(Hit::Close(n.id));
            let ink = s.ink(if close { 0.9 } else { 0.55 });
            s.pen.icon(s.scene, Symbol::Close, c, g(13.0), ink);
        } else {
            let when = ago(n.came.elapsed().as_secs());
            let small = g(9.5);
            let at = s.at(end, first);
            let ink = s.ink(0.42);
            s.pen.write(s.scene, &when, at, Align::End, small, ink);
        }
        let mut y = top + ITEM_TOP + SUMMARY.1;
        let lines: Vec<String> = (self.bodies.borrow().get(&n.id))
            .map(|(_, lines)| lines.clone())
            .unwrap_or_default();
        let shown = self.lines(n).min(lines.len());
        for (i, line) in lines.iter().take(shown).enumerate() {
            let body = g(BODY.0);
            let text = if i + 1 == shown && lines.len() > shown {
                let rest = lines[i..].join(" ");
                s.pen.fit_in(Family::Sans, &rest, g(TEXT_W), body)
            } else {
                line.clone()
            };
            let at = s.at(x(TEXT_X), y + BODY.1 / 2.0);
            let ink = s.ink(0.7);
            s.pen.write(s.scene, &text, at, Align::Start, body, ink);
            y += BODY.1;
        }
        if let Some(share) = n.value {
            y += PROGRESS.0;
            let room = [s.at(x(TEXT_X), y), s.at(x(END), y + PROGRESS.1)];
            let (track, fill) = (s.ink(TRACK), s.faded(theme.primary));
            crate::widgets::sheet::draw_meter(s.scene, room, Some(share), track, fill);
        }
        for (i, [x0, x1]) in buttons(n).into_iter().enumerate() {
            let y1 = top + height - ITEM_BOTTOM;
            let (_, label) = &n.actions[i];
            let lit = lit == Some(Hit::Action(n.id, i));
            button(s, [x0, y1 - looks::CHOICE, x1, y1], label, lit);
        }
    }
}

/// The apps the history holds notifications from, in the order their
/// headings have in it: that of each app's newest.
fn apps<'a>(list: impl IntoIterator<Item = &'a Notification>) -> Vec<&'a str> {
    let mut apps: Vec<&str> = Vec::new();
    for n in list {
        if !apps.contains(&n.app.as_str()) {
            apps.push(&n.app);
        }
    }
    apps
}

/// What the band says under its title: how many the history keeps, and
/// from how many apps.
fn kept(list: &[Notification]) -> String {
    let apps = match apps(list).len() {
        1 => "1 app".to_owned(),
        n => format!("{n} apps"),
    };
    match list.len() {
        0 => "Nothing kept".to_owned(),
        n => format!("{n} kept from {apps}"),
    }
}

/// The notifications that ask for an answer, newest first: those with an
/// action of their own, past the click on the notification itself, and
/// the critical ones, which ask for attention.
fn waiting(list: &[Notification]) -> Vec<&Notification> {
    (list.iter())
        .filter(|n| !n.actions.is_empty() || n.urgency == Urgency::Critical)
        .collect()
}

/// How long before `now` the newest came, and its app, or a dash with
/// nothing kept. A replacement keeps its place in the history, but came
/// again.
fn last(list: &[Notification], now: Instant) -> (String, String) {
    let newest = (list.iter()).reduce(|a, b| if b.came > a.came { b } else { a });
    match newest {
        Some(n) => {
            let secs = now.saturating_duration_since(n.came).as_secs();
            (ago(secs), n.app.clone())
        }
        None => ("–".to_owned(), "nothing kept".to_owned()),
    }
}

/// The band's figures, each with what says more under it: how many ask
/// for an answer, over their apps, and how long since the last came, over
/// its app.
fn figures(list: &[Notification], now: Instant) -> [(String, String); 2] {
    let waiting = waiting(list);
    let asks = match waiting.len() {
        0 => ("0".to_owned(), "nothing to answer".to_owned()),
        n => (n.to_string(), apps(waiting).join(", ")),
    };
    [asks, last(list, now)]
}

/// What Do not disturb's tile says under until when, while it holds: the
/// time left, where it ends, and how many it held back.
fn quiet_note(d: &Dnd, held: usize, now: &Zoned) -> String {
    let held = match held {
        0 => "nothing held back".to_owned(),
        n => format!("{n} held back"),
    };
    match &d.until {
        Some(u) => {
            let secs = u64::try_from(now.duration_until(u).as_secs()).unwrap_or(0);
            format!("{} left · {held}", minutes(secs))
        }
        None => held,
    }
}

/// Do not disturb's tile, where `layout` has it and its buttons. Off: its
/// title, and a button for each length. On: tinted in the second colour,
/// the moon, until when, naming the quiet hours where they turned it on,
/// and under it [`quiet_note`] with `held`, beside +1 hour and End.
fn draw_dnd(
    s: &mut Sheet,
    layout: &Layout,
    quiet: Option<&Dnd>,
    held: usize,
    now: &Zoned,
    lit: Option<Hit>,
) {
    let ((top, bottom), hits) = (layout.dnd, &layout.hits);
    let (left, right) = (s.left(), s.right());
    let Some(d) = quiet else {
        s.tile(left, right, top, bottom);
        let note = "pop-ups wait in the history";
        s.tile_title(left, right, top, "Do not disturb", note);
        for &(hit, rect) in hits {
            if let Hit::Start(quiet) = hit {
                button(s, rect, &quiet.label(), lit == Some(hit));
            }
        }
        return;
    };
    let second = s.pen.theme.secondary;
    s.tinted_tile(left, right, top, bottom, second);
    let row = top + TITLE + looks::CHOICE / 2.0;
    let first = top + 18.0;
    let moon = s.at(s.p0.x + s.g(ROW_X + 8.0), (first + row) / 2.0);
    let ink = s.faded(second);
    s.pen.icon(s.scene, Symbol::Moon, moon, s.g(16.0), ink);
    let x = s.p0.x + s.g(ROW_X + 26.0);
    let size = s.g(12.0);
    let quiet = match d.quiet {
        Quiet::Hours(_) => "Quiet hours",
        _ => "Quiet",
    };
    let until = format!("{quiet} {}", until_text(d, now));
    let until = s
        .pen
        .fit_in(Family::Sans, &until, s.p0.x + s.g(END) - x, size);
    let (at, ink) = (s.at(x, first), s.ink(0.92));
    s.pen.write(s.scene, &until, at, Align::Start, size, ink);
    let buttons = (hits.iter()).filter(|(hit, _)| matches!(hit, Hit::Extend | Hit::End));
    let start = buttons.map(|&(_, [x0, ..])| x0).fold(END, f32::min);
    let size = s.g(9.5);
    let room = s.p0.x + s.g(start - DND_APART) - x;
    let note = s
        .pen
        .fit_in(Family::Sans, &quiet_note(d, held, now), room, size);
    let (at, ink) = (s.at(x, row), s.ink(0.55));
    s.pen.write(s.scene, &note, at, Align::Start, size, ink);
    for &(hit, rect) in hits {
        match hit {
            Hit::Extend => button(s, rect, "+1 hour", lit == Some(hit)),
            Hit::End => {
                // A choice of one, chosen, in the second colour, as the
                // tile is: every look marks a chosen segment, where a
                // button shows its accent only in some, so that End stands
                // apart from +1 hour in each.
                let mut theme = s.pen.theme.clone();
                theme.primary = second;
                let ink = Ink::new(&theme, s.fade);
                let [x0, y0, x1, y1] = rect;
                let at = s.control_at(x0, (y0 + y1) / 2.0);
                let (width, look) = (s.g(x1 - x0), s.pen.controls.choice);
                let hover = (lit == Some(hit)).then_some(0);
                looks::choice(
                    s.scene,
                    s.pen,
                    look,
                    at,
                    width,
                    &["End"],
                    Some(0),
                    hover,
                    ink,
                );
            }
            _ => {}
        }
    }
}

/// An app's heading in the history: its icon and its name, and its Clear.
fn draw_group(s: &mut Sheet, index: usize, app: &str, icon: &str, top: f32, lit: Option<Hit>) {
    let middle = top + GROUP / 2.0;
    let side = s.g(16.0);
    let x = s.p0.x + s.g(ROW_X);
    let y = s.p0.y + s.g(middle);
    let rect = [
        Point::new(x, y - side / 2.0),
        Point::new(x + side, y + side / 2.0),
    ];
    let fade = s.fade;
    draw_icon(s.scene, s.pen, icon, app, rect, fade);
    let size = s.g(11.0);
    let name_x = x + side + s.g(8.0);
    let room = s.p0.x + s.g(END - CLEAR - 10.0) - name_x;
    let name = s.pen.fit_in(Family::Sans, app, room, size);
    let at = Point::new(name_x, y - s.pen.capitals(0.0, size));
    let ink = s.ink(0.7);
    s.pen.write(s.scene, &name, at, Align::Start, size, ink);
    let y0 = middle - looks::CHOICE / 2.0;
    let rect = [END - CLEAR, y0, END, y0 + looks::CHOICE];
    button(s, rect, "Clear", lit == Some(Hit::Clear(index)));
}

/// A button that says `word` in `[x0, y0, x1, y1]` at the shipped size, in
/// the choice's look the settings chose, as [`looks::button`] draws it.
fn button(s: &mut Sheet, rect: [f32; 4], word: &str, lit: bool) {
    let ink = Ink::new(s.pen.theme, s.fade);
    button_in(s, rect, word, lit, ink);
}

/// As [`button`], in `ink`.
fn button_in(s: &mut Sheet, [x0, y0, x1, y1]: [f32; 4], word: &str, lit: bool, ink: Ink) {
    let at = s.control_at(x0, (y0 + y1) / 2.0);
    let width = s.g(x1 - x0);
    let look = s.pen.controls.choice;
    looks::button(s.scene, s.pen, look, at, width, word, lit, ink);
}

/// An item's actions' buttons across the panel at the shipped size, as
/// wide as each other, from the start of its text, each as wide as its
/// share of the row but no wider than [`ACTION`].
fn buttons(n: &Notification) -> Vec<[f32; 2]> {
    let count = n.actions.len().min(MOST_ACTIONS);
    if count == 0 {
        return Vec::new();
    }
    let gap = ACTIONS.1;
    let w = ((TEXT_W - gap * (count - 1) as f32) / count as f32).min(ACTION);
    (0..count)
        .map(|i| {
            let x = TEXT_X + i as f32 * (w + gap);
            [x, x + w]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::Zoned;
    use renderer::snapshot::Picture;

    use super::*;
    use crate::config::Config;
    use crate::fonts::SHIPPED;
    use crate::testing::with_pen;
    use crate::widgets::notifications::server::{Signal, sample, stand_in, told};

    /// The panel's state with the shipped settings.
    fn state() -> State {
        State::new(Config::default().notifications.dnd.morning)
    }

    /// The lengths of Do not disturb the panel offers with the shipped
    /// settings, until 08:00 among them.
    fn offered() -> [Quiet; 3] {
        Quiet::offered(Config::default().notifications.dnd.morning)
    }

    /// The panel at the top left of its surface, at the shipped size.
    fn rect() -> [Point; 2] {
        [Point::new(0.0, 0.0), Point::new(WIDTH, TALLEST)]
    }

    /// The panel laid out for `list`, with Do not disturb as it is now.
    fn laid<'a>(state: &State, list: &'a [Notification]) -> Layout<'a> {
        state.layout(list, dnd(&Zoned::now()).as_ref())
    }

    /// What takes a press, in the panel showing the history and Do not
    /// disturb as they are.
    fn hits(state: &State) -> Vec<Hit> {
        let list = server::history();
        laid(state, &list)
            .hits
            .into_iter()
            .map(|(h, _)| h)
            .collect()
    }

    /// The box of what `hit` takes a press on, in the panel showing the
    /// history and Do not disturb as they are, at the shipped size.
    fn hit_box(state: &State, hit: Hit) -> [f32; 4] {
        let list = server::history();
        let layout = laid(state, &list);
        let found = layout.hits.iter().find(|(h, _)| *h == hit);
        found.unwrap_or_else(|| panic!("no {hit:?}")).1
    }

    fn middle(state: &State, hit: Hit) -> Point {
        let [x0, y0, x1, y1] = hit_box(state, hit);
        Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    }

    fn press(state: &State, hit: Hit) -> Pressed {
        state.press(middle(state, hit), rect(), SHIPPED)
    }

    /// `n` sent, and kept for the panel, as once off the column.
    fn kept(n: Notification) -> u32 {
        server::follow(true, 50, false);
        let id = stand_in(0, n);
        server::shelve(id);
        told();
        id
    }

    /// From Mail, from Chat, and from Mail again, in turn.
    fn three() -> [u32; 3] {
        [
            sample("Mail", "First"),
            sample("Chat", "Hello"),
            sample("Mail", "Second"),
        ]
        .map(kept)
    }

    fn summaries() -> Vec<String> {
        server::history().into_iter().map(|n| n.summary).collect()
    }

    /// The panel drawn at the shipped size, with the controls in the looks
    /// `controls` gives, and rasterised.
    fn painted(state: &State, controls: crate::config::Controls) -> Picture {
        with_pen(|pen| {
            pen.controls = controls;
            let mut scene = Scene::new();
            state.draw(&mut scene, rect(), 1.0, None, pen, SHIPPED);
            Picture::paint((WIDTH, TALLEST), 1.0, &scene.shapes)
        })
    }

    fn soft() -> crate::config::Controls {
        crate::config::Controls {
            slider: looks::Look::Soft,
            toggle: looks::Look::Soft,
            choice: looks::Look::Soft,
        }
    }

    /// The boxes in which two pictures of the panel differ, by the rows
    /// and the columns they differ in.
    fn differ(a: &Picture, b: &Picture) -> Vec<(f32, f32)> {
        let w = a.w as usize;
        (a.px.chunks(4).zip(b.px.chunks(4)).enumerate())
            .filter(|(_, (p, q))| p != q)
            .map(|(i, _)| ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5))
            .collect()
    }

    fn within(at: (f32, f32), [x0, y0, x1, y1]: [f32; 4]) -> bool {
        at.0 >= x0 && at.0 <= x1 && at.1 >= y0 && at.1 <= y1
    }

    /// The app with the newest first, and its newest at the top.
    #[test]
    fn the_panel_groups_by_app_newest_first() {
        three();
        let list = server::history();
        let state = state();
        let rows: Vec<String> = (laid(&state, &list).rows.iter())
            .map(|r| match r {
                Row::Group { app, .. } => format!("{app}:"),
                Row::Item { n, .. } => n.summary.clone(),
                Row::Empty { text, .. } => (*text).to_owned(),
            })
            .collect();
        assert_eq!(rows, ["Mail:", "Second", "First", "Chat:", "Hello"]);
    }

    /// Each dismissed, as the app hears; and Clear all clears the rest.
    #[test]
    fn clear_on_an_app_clears_its_items_alone() {
        let [first, hello, second] = three();
        let state = state();
        assert_eq!(press(&state, Hit::Clear(0)), Pressed::Redraw);
        assert_eq!(summaries(), ["Hello"]);
        assert_eq!(
            told(),
            [
                Signal::Closed(second, Reason::Dismissed),
                Signal::Closed(first, Reason::Dismissed),
            ]
        );
        assert_eq!(press(&state, Hit::ClearAll), Pressed::Redraw);
        assert!(summaries().is_empty());
        assert_eq!(told(), [Signal::Closed(hello, Reason::Dismissed)]);
    }

    #[test]
    fn the_x_on_an_item_closes_it_as_dismissed() {
        let [_, hello, _] = three();
        let state = state();
        assert!(state.pressable(middle(&state, Hit::Close(hello)), rect(), SHIPPED));
        assert_eq!(press(&state, Hit::Close(hello)), Pressed::Redraw);
        assert_eq!(told(), [Signal::Closed(hello, Reason::Dismissed)]);
        assert_eq!(summaries(), ["Second", "First"]);
    }

    /// Which closes it, as any action does but a resident one's; and a
    /// click on the item itself invokes its own answer, and closes the
    /// panel for the app's window, where it has one.
    #[test]
    fn an_action_s_button_invokes_its_key() {
        let mut n = sample("Mail", "Hi");
        n.actions = vec![
            ("reply".into(), "Reply".into()),
            ("mark".into(), "Mark read".into()),
        ];
        let id = kept(n);
        let state = state();
        assert_eq!(press(&state, Hit::Action(id, 1)), Pressed::Redraw);
        assert_eq!(
            told(),
            [
                Signal::Invoked(id, "mark".into()),
                Signal::Closed(id, Reason::Dismissed)
            ]
        );
        let plain = kept(sample("Chat", "Hello"));
        let on_it = middle(&state, Hit::Item(plain));
        assert!(!state.pressable(on_it, rect(), SHIPPED));
        assert_eq!(press(&state, Hit::Item(plain)), Pressed::Nothing);
        assert!(told().is_empty());
        let mut n = sample("Chat", "Call");
        n.default = true;
        let call = kept(n);
        assert!(state.pressable(middle(&state, Hit::Item(call)), rect(), SHIPPED));
        assert_eq!(press(&state, Hit::Item(call)), Pressed::Close);
        assert_eq!(
            told(),
            [
                Signal::Invoked(call, "default".into()),
                Signal::Closed(call, Reason::Dismissed)
            ]
        );
    }

    /// Those unseen as it opened keep their dot while it shows; one that
    /// comes meanwhile is seen there, without one.
    #[test]
    fn opening_the_panel_marks_everything_seen() {
        let ids = three();
        assert_eq!(server::unseen(), (3, 0));
        let state = state();
        state.opened();
        painted(&state, soft());
        assert_eq!(server::unseen(), (0, 0));
        let [first, hello, second] = ids;
        assert_eq!(*state.fresh.borrow(), [second, hello, first]);
        let late = kept(sample("Chat", "Late"));
        painted(&state, soft());
        assert_eq!(server::unseen(), (0, 0));
        assert!(!state.fresh.borrow().contains(&late));
        state.closed();
        assert!(state.fresh.borrow().is_empty());
    }

    /// However soon it opens again: drawn folding shut after it closed, it
    /// has not opened.
    #[test]
    fn those_unseen_get_their_dot_at_every_opening() {
        three();
        let state = state();
        state.opened();
        painted(&state, soft());
        state.closed();
        painted(&state, soft());
        let late = kept(sample("Chat", "Late"));
        state.opened();
        assert_eq!(*state.fresh.borrow(), [late]);
    }

    fn figure(figure: &str, under: &str) -> (String, String) {
        (figure.to_owned(), under.to_owned())
    }

    fn with_a_button(app: &str, summary: &str) -> Notification {
        let mut n = sample(app, summary);
        n.actions = vec![("reply".into(), "Reply".into())];
        n
    }

    fn critical(app: &str, summary: &str) -> Notification {
        let mut n = sample(app, summary);
        n.urgency = Urgency::Critical;
        n
    }

    /// The panel drawn at the shipped size.
    fn scene(state: &State) -> Scene {
        with_pen(|pen| {
            let mut scene = Scene::new();
            state.draw(&mut scene, rect(), 1.0, None, pen, SHIPPED);
            scene
        })
    }

    /// The colours of the texts the panel draws.
    fn inks(state: &State) -> Vec<renderer::Rgba> {
        (scene(state).shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.color())
            .collect()
    }

    /// Newest first, each app once; one with a click on itself alone, or
    /// a low one, asks for nothing.
    #[test]
    fn waiting_counts_those_with_buttons_or_critical_and_names_their_apps() {
        kept(with_a_button("Chat", "Call"));
        let mut click = sample("Mail", "Plain");
        click.default = true;
        kept(click);
        let mut low = sample("Updates", "Done");
        low.urgency = Urgency::Low;
        kept(low);
        kept(critical("Backup", "Disk full"));
        kept(with_a_button("Chat", "Again"));
        let [waiting, _] = figures(&server::history(), Instant::now());
        assert_eq!(waiting, figure("3", "Chat, Backup"));
    }

    /// And in the alert colour where one does.
    #[test]
    fn nothing_waiting_shows_a_faint_zero() {
        let state = state();
        let alert = crate::theme::Theme::builtin().alert;
        kept(sample("Mail", "Plain"));
        let [waiting, _] = figures(&server::history(), Instant::now());
        assert_eq!(waiting, figure("0", "nothing to answer"));
        assert!(!inks(&state).contains(&alert));
        kept(critical("Backup", "Disk full"));
        assert!(inks(&state).contains(&alert));
    }

    /// The newest by when it came: a replacement keeps its place in the
    /// history, but came again.
    #[test]
    fn last_says_how_long_since_the_newest_and_its_app() {
        let start = Instant::now();
        let came = |app: &str, summary: &str, secs: u64| {
            let mut n = sample(app, summary);
            n.came = start + Duration::from_secs(secs);
            n
        };
        let mail = kept(came("Mail", "First", 0));
        kept(came("Chat", "Hello", 60));
        let last = |secs: u64| {
            let [_, last] = figures(&server::history(), start + Duration::from_secs(secs));
            last
        };
        assert_eq!(last(90), figure("now", "Chat"));
        assert_eq!(last(60 + 4 * 60 + 30), figure("4 min", "Chat"));
        assert_eq!(last(60 + 3 * 3600), figure("3 h", "Chat"));
        let again = stand_in(mail, came("Mail", "Again", 600));
        server::shelve(again);
        assert_eq!(summaries(), ["Hello", "Again"]);
        assert_eq!(last(600), figure("now", "Mail"));
    }

    #[test]
    fn an_empty_history_has_a_dash_for_last() {
        assert_eq!(
            figures(&[], Instant::now()),
            [
                figure("0", "nothing to answer"),
                figure("–", "nothing kept")
            ]
        );
    }

    /// Until when, over the time left, rounded up to the minute, and how
    /// many were held back; until I stop, which has no time left, the count
    /// alone. The tile is tinted in the second colour, with the moon, as
    /// the band's chip has it.
    #[test]
    fn on_the_tile_says_until_when_and_the_time_left() {
        let at = |hour: i8, minute: i8| {
            (jiff::civil::date(2026, 11, 2).at(hour, minute, 0, 0))
                .in_tz("UTC")
                .unwrap()
        };
        let start = at(14, 30);
        let says = |quiet: Quiet, now: &Zoned, held: usize| {
            let d = quiet.from(&start);
            (until_text(&d, now), quiet_note(&d, held, now))
        };
        assert_eq!(
            says(Quiet::Hour, &start, 0),
            figure("until 15:30", "1 h left · nothing held back")
        );
        assert_eq!(
            says(Quiet::Hour, &at(14, 43), 3),
            figure("until 15:30", "47 min left · 3 held back")
        );
        assert_eq!(
            says(offered()[1], &start, 1),
            figure("until 08:00 tomorrow", "17 h 30 min left · 1 held back")
        );
        assert_eq!(
            says(Quiet::Stopped, &start, 2),
            figure("until you end it", "2 held back")
        );
        let state = state();
        let tint = crate::theme::Theme::builtin().secondary.faded(0.09);
        let drawing = || {
            let (scene, icons) = crate::icons::symbols::drawn(|| scene(&state));
            let moons = icons.iter().filter(|i| i.symbol == Symbol::Moon).count();
            (moons, scene.shapes.iter().any(|s| s.color() == tint))
        };
        assert_eq!(drawing(), (0, false));
        set_dnd(Some(Quiet::Hour.from(&Zoned::now())));
        assert_eq!(drawing(), (2, true));
    }

    /// Turned on by quiet hours, the tile names them before until when;
    /// turned on from the panel, it says Quiet alone.
    #[test]
    fn on_by_quiet_hours_the_tile_names_them() {
        let state = state();
        let now = Zoned::now();
        let said = |quiet: Quiet| {
            set_dnd(Some(quiet.from(&now)));
            let until = until_text(&dnd(&now).unwrap(), &now);
            let scene = scene(&state);
            ["Quiet hours", "Quiet"].map(|words| {
                let text = format!("{words} {until}");
                crate::testing::written_in(&scene, Family::Sans, &text, 12.0)
                    .is_some_and(|at| at.len() == 1)
            })
        };
        let seven = Time::constant(7, 0, 0, 0);
        assert_eq!(said(Quiet::Hours(seven)), [true, false]);
        assert_eq!(said(Quiet::Hour), [false, true]);
    }

    #[test]
    fn the_subtitle_counts_what_the_history_keeps_and_its_apps() {
        assert_eq!(super::kept(&server::history()), "Nothing kept");
        kept(sample("Mail", "First"));
        assert_eq!(super::kept(&server::history()), "1 kept from 1 app");
        kept(sample("Chat", "Hello"));
        kept(sample("Mail", "Second"));
        assert_eq!(super::kept(&server::history()), "3 kept from 2 apps");
    }

    /// Each as wide as the others across the tile's row, the room between
    /// them taking no press; a press starts it for as long as its button
    /// says, and the tile keeps its height.
    #[test]
    fn off_the_tile_offers_three_lengths_and_a_press_starts_one() {
        let labels = offered().map(Quiet::label);
        assert_eq!(labels, ["For 1 hour", "Until 08:00", "Until I stop"]);
        let state = state();
        let starts = offered().map(Hit::Start);
        assert_eq!(hits(&state), starts);
        let boxes = starts.map(|hit| hit_box(&state, hit));
        assert_eq!(boxes[0][0], ROW_X);
        assert!((boxes[2][2] - END).abs() < 1e-3, "{boxes:?}");
        for pair in boxes.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            assert!((b[0] - a[2] - DND_APART).abs() < 1e-3, "{a:?} {b:?}");
            assert!(((a[2] - a[0]) - (b[2] - b[0])).abs() < 1e-3, "{a:?} {b:?}");
            let between = Point::new((a[2] + b[0]) / 2.0, (a[1] + a[3]) / 2.0);
            assert_eq!(state.hit(between, rect()[0], SHIPPED), None);
        }
        let list = server::history();
        let tile = laid(&state, &list).dnd;
        for quiet in offered() {
            let now = Zoned::now();
            assert_eq!(press(&state, Hit::Start(quiet)), Pressed::Redraw);
            let left = |d: Dnd| (d.quiet, d.until.map(|u| now.duration_until(&u).as_secs()));
            assert_eq!(left(dnd(&now).unwrap()), left(quiet.from(&now)));
            assert_eq!(laid(&state, &list).dnd, tile, "{quiet:?}");
            set_dnd(None);
        }
    }

    /// From where it would have ended, however long is left; and from the
    /// tile's +1 hour.
    #[test]
    fn plus_one_hour_moves_the_end_an_hour_later() {
        let now = (jiff::civil::date(2026, 11, 2).at(23, 30, 0, 0))
            .in_tz("UTC")
            .unwrap();
        let later = |d: Dnd| {
            let mut d = d;
            d.extend();
            d.until.map(|u| u.strftime("%d %H:%M").to_string())
        };
        assert_eq!(later(Quiet::Hour.from(&now)).as_deref(), Some("03 01:30"));
        assert_eq!(later(offered()[1].from(&now)).as_deref(), Some("03 09:00"));
        let state = state();
        let start = Zoned::now();
        set_dnd(Some(Quiet::Hour.from(&start)));
        let before = dnd(&start).unwrap().until.unwrap();
        assert_eq!(press(&state, Hit::Extend), Pressed::Redraw);
        assert_eq!(press(&state, Hit::Extend), Pressed::Redraw);
        let after = dnd(&start).unwrap();
        let two = jiff::SignedDuration::from_hours(2);
        assert_eq!(after.until, Some(before.checked_add(two).unwrap()));
        assert_eq!(after.quiet, Quiet::Hour);
    }

    /// Whichever length started it, the tile offers the lengths again.
    #[test]
    fn end_turns_it_off() {
        let state = state();
        for quiet in offered() {
            set_dnd(Some(quiet.from(&Zoned::now())));
            assert!(!hits(&state).contains(&Hit::Start(quiet)), "{quiet:?}");
            assert_eq!(press(&state, Hit::End), Pressed::Redraw);
            assert_eq!(dnd(&Zoned::now()), None, "{quiet:?}");
            assert_eq!(hits(&state), offered().map(Hit::Start));
        }
    }

    /// At the tile's right, where +1 hour is beside it for the others:
    /// until you end it has no end to move.
    #[test]
    fn until_i_stop_has_end_alone() {
        let state = state();
        let mut d = Quiet::Stopped.from(&Zoned::now());
        d.extend();
        assert_eq!(d.until, None);
        set_dnd(Some(d));
        assert_eq!(hits(&state), [Hit::End]);
        let end = hit_box(&state, Hit::End);
        assert_eq!((end[0], end[2]), (END - DND_BUTTON, END));
        set_dnd(Some(Quiet::Hour.from(&Zoned::now())));
        assert_eq!(hits(&state), [Hit::Extend, Hit::End]);
        assert_eq!(hit_box(&state, Hit::End), end);
        let extend = hit_box(&state, Hit::Extend);
        assert_eq!(extend[2], END - DND_BUTTON - DND_APART);
    }

    /// While the panel shows after it came: once seen, it waits for no
    /// one, and the next time the panel opens, it counts no more. One
    /// that went to the history off the column was never held back.
    #[test]
    fn a_notification_kept_quiet_counts_as_held_back_until_seen() {
        server::follow(true, 50, false);
        let held = stand_in(0, sample("Mail", "Quiet"));
        server::hold(held);
        kept(sample("Chat", "Shown"));
        assert!(server::get(held).unwrap().held);
        let state = state();
        state.opened();
        painted(&state, soft());
        let list = server::history();
        assert_eq!(state.held(&list), 1);
        state.closed();
        state.opened();
        painted(&state, soft());
        assert_eq!(state.held(&server::history()), 0);
    }

    /// Every button in the choices' look, with Do not disturb off and on,
    /// each changing nothing but its own; and the toggles' look changes
    /// nothing, with no switch on the panel.
    #[test]
    fn the_controls_take_the_looks_the_settings_chose() {
        let id = kept(with_a_button("Mail", "Hi"));
        let state = state();
        for quiet in [None, Some(Quiet::Hour)] {
            set_dnd(quiet.map(|q| q.from(&Zoned::now())));
            let plain = painted(&state, soft());
            let toggled = painted(
                &state,
                crate::config::Controls {
                    toggle: looks::Look::Brutal,
                    ..soft()
                },
            );
            assert!(differ(&plain, &toggled).is_empty(), "{quiet:?}");
            let chosen = painted(
                &state,
                crate::config::Controls {
                    choice: looks::Look::Brutal,
                    ..soft()
                },
            );
            let changed = differ(&plain, &chosen);
            let grown = |[x0, y0, x1, y1]: [f32; 4]| [x0 - 3.0, y0 - 3.0, x1 + 3.0, y1 + 3.0];
            let dnd = match quiet {
                None => offered().map(Hit::Start).to_vec(),
                Some(_) => vec![Hit::Extend, Hit::End],
            };
            let rest = [Hit::ClearAll, Hit::Clear(0), Hit::Action(id, 0)];
            let controls: Vec<[f32; 4]> = (dnd.into_iter().chain(rest))
                .map(|hit| grown(hit_box(&state, hit)))
                .collect();
            for control in &controls {
                let changes = changed.iter().any(|&p| within(p, *control));
                assert!(changes, "{quiet:?} {control:?}");
            }
            let inside = |p| controls.iter().any(|&c| within(p, c));
            assert!(changed.iter().all(|&p| inside(p)), "{quiet:?}");
        }
    }

    /// Inside the history's tile, past the most the panel grows to, a notch
    /// at a time and no further than its end; and a press finds what shows
    /// where it lands.
    #[test]
    fn a_long_history_scrolls() {
        let ids: Vec<u32> = (0..30)
            .map(|i| kept(sample("Mail", &format!("Note {i}"))))
            .collect();
        let state = state();
        let list = server::history();
        assert_eq!(state.size(&list), (WIDTH, TALLEST));
        let first = middle(&state, Hit::Item(ids[29]));
        assert!(!state.scroll(-1.0), "already at the top");
        assert!(state.scroll(1.0));
        assert_eq!(state.scroll.get(), NOTCH);
        assert!(state.scroll(1000.0));
        let layout = laid(&state, &list);
        let end = layout.content - (layout.view.1 - layout.view.0);
        assert_eq!(state.scroll.get(), end);
        assert!(!state.scroll(1.0), "at the end");
        assert_ne!(
            state.hit(first, rect()[0], SHIPPED),
            Some(Hit::Item(ids[29]))
        );
        let last = middle(&state, Hit::Item(ids[0]));
        assert!(last.y < layout.view.1);
        state.scroll(-1000.0);
        assert_eq!(
            state.hit(first, rect()[0], SHIPPED),
            Some(Hit::Item(ids[29]))
        );
    }
}
