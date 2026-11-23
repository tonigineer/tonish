//! The bell's panel, on two tiles, its controls in the looks the settings
//! chose for them, as the network's and Bluetooth's are. Do not disturb's
//! has a switch and a choice of how long. The history's lists the
//! notifications by app, the app with the newest first and its newest at
//! the top: each with how long ago it came, its summary, its body up to
//! four lines and its actions as buttons, a dot on those unseen as the
//! panel opened, and × under the pointer; with Clear for each app, and
//! Clear all. Opening it marks every notification seen. Past the most a
//! panel grows to, the history scrolls inside its tile.

use std::cell::{Cell, RefCell};

use renderer::{Point, RoundedRect, Scene};

use super::server::{self, Notification, Reason, Serving};
use super::{Bodies, Quiet, dnd, dot, draw_icon, set_dnd, until_text};
use crate::fonts::{self, Family};
use crate::icons::symbols::Symbol;
use crate::looks::{self, Ink};
use crate::units::ago;
use crate::widgets::lines;
use crate::widgets::sheet::{HEADER, INSET, PAD, SPACE, Sheet, clip};
use crate::widgets::{Align, Pen, Pressed, grown};

/// At the shipped size: the panel's width; a tile's title row, and the
/// room under its last row; the room under Do not disturb's choice; an
/// app's heading; and the room under the last tile.
const WIDTH: f32 = 380.0;
const TITLE: f32 = 30.0;
const TILE_FOOT: f32 = 8.0;
const CHOICE_FOOT: f32 = 12.0;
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
    /// Do not disturb's switch, on its tile's title row.
    Dnd,
    Quiet(Quiet),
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
    /// Do not disturb's choice of how long.
    choice: [f32; 4],
    /// The history's window down the panel.
    view: (f32, f32),
    /// How high the whole history is, of which the window shows a part.
    content: f32,
    height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct State {
    /// Since it opened, once it has drawn.
    opened: Cell<bool>,
    /// Those unseen as it opened, which keep their dot while it shows.
    fresh: RefCell<Vec<u32>>,
    scroll: Cell<f32>,
    bodies: Bodies,
}

impl State {
    pub(super) fn size(&self, list: &[Notification]) -> (f32, f32) {
        let layout = self.layout(list);
        (WIDTH, layout.height)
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

    fn layout<'a>(&self, list: &'a [Notification]) -> Layout<'a> {
        let mut hits = Vec::new();
        // Do not disturb: its title row works its switch, as the network's
        // and Bluetooth's do, and its choice takes a third each.
        let top = HEADER;
        hits.push((Hit::Dnd, [INSET, top, WIDTH - INSET, top + TITLE]));
        let y0 = top + TITLE;
        let choice = [ROW_X, y0, END, y0 + looks::CHOICE];
        let third = (END - ROW_X) / Quiet::ALL.len() as f32;
        for (i, quiet) in Quiet::ALL.into_iter().enumerate() {
            let x = ROW_X + i as f32 * third;
            hits.push((Hit::Quiet(quiet), [x, choice[1], x + third, choice[3]]));
        }
        let dnd = (top, choice[3] + CHOICE_FOOT);
        // The history, with Clear all where a switch would be.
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
            choice,
            view,
            content: y,
            height: history.1 + FOOT,
        }
    }

    fn hit(&self, at: Point, p0: Point, size: f32) -> Option<Hit> {
        let g1 = grown(size, 1.0);
        let (x, y) = ((at.x - p0.x) / g1, (at.y - p0.y) / g1);
        let list = server::history();
        let layout = self.layout(&list);
        (layout.hits.into_iter())
            .find(|&(_, [x0, y0, x1, y1])| x >= x0 && x <= x1 && y >= y0 && y <= y1)
            .map(|(hit, _)| hit)
    }

    pub(super) fn press(&self, at: Point, [p0, _]: [Point; 2], size: f32) -> Pressed {
        let now = jiff::Zoned::now();
        match self.hit(at, p0, size) {
            Some(Hit::Dnd) if dnd(&now).is_some() => set_dnd(None),
            // Turned on by its switch, until turned off, as `tonish msg
            // notifications dnd` turns it on.
            Some(Hit::Dnd) => set_dnd(Some(Quiet::Off.from(&now))),
            Some(Hit::Quiet(quiet)) => set_dnd(Some(quiet.from(&now))),
            Some(Hit::ClearAll) => {
                server::clear(None);
                self.scroll.set(0.0);
            }
            Some(Hit::Clear(index)) => {
                let list = server::history();
                let mut apps: Vec<&str> = Vec::new();
                for n in &list {
                    if !apps.contains(&n.app.as_str()) {
                        apps.push(&n.app);
                    }
                }
                if let Some(app) = apps.get(index) {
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
        let layout = self.layout(&list);
        let most = (layout.content - (layout.view.1 - layout.view.0)).max(0.0);
        let to = (self.scroll.get() + steps * NOTCH).clamp(0.0, most);
        if to == self.scroll.get() {
            return false;
        }
        self.scroll.set(to);
        true
    }

    pub(super) fn closed(&self) {
        self.opened.set(false);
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
        if !self.opened.replace(true) {
            *self.fresh.borrow_mut() = (list.iter()).filter(|n| !n.seen).map(|n| n.id).collect();
        }
        // One that comes while it shows is seen there.
        server::mark_seen();
        self.measure(pen, &list, size);
        let lit = pointer.and_then(|at| self.hit(at, p0, size));
        let before = clip(scene, [p0, p1], [0.0, 0.0, 0.0, grown(size, 14.0)]);
        let mut s = Sheet::new(scene, pen, p0, size, fade).wide(WIDTH);
        let now = jiff::Zoned::now();
        let quiet = dnd(&now);
        let unseen = self.fresh.borrow().len();
        let subtitle = match (&quiet, unseen) {
            (Some(d), _) => format!("Do not disturb {}", until_text(d, &now)),
            (None, 0) => "Nothing new".to_owned(),
            (None, n) => format!("{n} new"),
        };
        let (symbol, accent) = match quiet {
            Some(_) => (Symbol::Moon, s.pen.theme.secondary),
            None => (Symbol::Bell, s.pen.theme.primary),
        };
        s.header(symbol, "Notifications", &subtitle, accent);
        let layout = self.layout(&list);
        let (left, right) = (s.left(), s.right());

        let (top, bottom) = layout.dnd;
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "Do not disturb", "");
        lines::draw_switch(&mut s, top, quiet.is_some(), lit == Some(Hit::Dnd));
        let chosen = quiet.as_ref().map(|d| d.quiet);
        draw_choice(&mut s, layout.choice, chosen, lit);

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
            let (track, fill) = (s.ink(0.12), s.faded(theme.primary));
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

/// Do not disturb's choice of how long, in `[x0, y0, x1, y1]` at the
/// shipped size: `chosen` while it holds, none while it is off.
fn draw_choice(s: &mut Sheet, [x0, y0, x1, y1]: [f32; 4], chosen: Option<Quiet>, lit: Option<Hit>) {
    let labels = Quiet::ALL.map(Quiet::label);
    let words: Vec<&str> = labels.iter().map(String::as_str).collect();
    let index = |q: Quiet| Quiet::ALL.iter().position(|&a| a == q);
    let hover = match lit {
        Some(Hit::Quiet(q)) => index(q),
        _ => None,
    };
    let at = control_at(s, x0, (y0 + y1) / 2.0);
    let width = s.g(x1 - x0);
    let ink = Ink::new(s.pen.theme, s.fade);
    let look = s.pen.controls.choice;
    let chosen = chosen.and_then(index);
    looks::choice(s.scene, s.pen, look, at, width, &words, chosen, hover, ink);
}

/// A button that says `word` in `[x0, y0, x1, y1]` at the shipped size, in
/// the choice's look the settings chose, as [`looks::button`] draws it.
fn button(s: &mut Sheet, [x0, y0, x1, y1]: [f32; 4], word: &str, lit: bool) {
    let at = control_at(s, x0, (y0 + y1) / 2.0);
    let width = s.g(x1 - x0);
    let ink = Ink::new(s.pen.theme, s.fade);
    let look = s.pen.controls.choice;
    looks::button(s.scene, s.pen, look, at, width, word, lit, ink);
}

/// The top-left corner of a choice's or a button's box from `x` across
/// and its middle `middle` down the layout at the shipped size: the
/// controls keep their own height whatever the panel's size, as the
/// switch does.
fn control_at(s: &Sheet, x: f32, middle: f32) -> Point {
    Point::new(s.p0.x + s.g(x), s.p0.y + s.g(middle) - looks::CHOICE / 2.0)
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
    use jiff::Zoned;
    use renderer::snapshot::Picture;

    use super::*;
    use crate::fonts::SHIPPED;
    use crate::testing::with_pen;
    use crate::widgets::notifications::server::{Signal, sample, stand_in, told};

    /// The panel at the top left of its surface, at the shipped size.
    fn rect() -> [Point; 2] {
        [Point::new(0.0, 0.0), Point::new(WIDTH, TALLEST)]
    }

    /// The box of what `hit` takes a press on, in the panel showing the
    /// history as it is, at the shipped size.
    fn hit_box(state: &State, hit: Hit) -> [f32; 4] {
        let list = server::history();
        let layout = state.layout(&list);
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
        server::follow(true, 50);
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
        let state = State::default();
        let rows: Vec<String> = (state.layout(&list).rows.iter())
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
        let state = State::default();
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
        let state = State::default();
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
        let state = State::default();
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
        let state = State::default();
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

    /// As `tonish msg notifications dnd` turns it on.
    #[test]
    fn the_switch_turns_do_not_disturb_on_until_off_and_off_again() {
        let state = State::default();
        let now = Zoned::now();
        assert_eq!(press(&state, Hit::Dnd), Pressed::Redraw);
        let on = dnd(&now).unwrap();
        assert_eq!((on.until, on.quiet), (None, Quiet::Off));
        assert_eq!(press(&state, Hit::Dnd), Pressed::Redraw);
        assert_eq!(dnd(&now), None);
    }

    /// In its own third of the choice, and only there.
    #[test]
    fn a_choice_turns_do_not_disturb_on_for_as_long_and_shows_it() {
        let state = State::default();
        let now = Zoned::now();
        let off = painted(&state, soft());
        let list = server::history();
        let [x0, y0, x1, y1] = state.layout(&list).choice;
        let third = (x1 - x0) / 3.0;
        for (i, quiet) in Quiet::ALL.into_iter().enumerate() {
            assert_eq!(press(&state, Hit::Quiet(quiet)), Pressed::Redraw);
            let d = dnd(&now).unwrap();
            assert_eq!(d.quiet, quiet);
            if quiet == Quiet::Hour {
                let left = now.duration_until(d.until.as_ref().unwrap());
                let hour = jiff::SignedDuration::from_hours(1);
                assert!((left - hour).abs() < jiff::SignedDuration::from_secs(5));
            }
            let shown = painted(&state, soft());
            let changed: Vec<_> = (differ(&off, &shown).into_iter())
                .filter(|&p| within(p, [x0, y0, x1, y1]))
                .collect();
            let own = [x0 + i as f32 * third, y0, x0 + (i + 1) as f32 * third, y1];
            assert!(!changed.is_empty(), "{quiet:?}");
            assert!(changed.iter().all(|&p| within(p, own)), "{quiet:?}");
        }
    }

    /// The switch in the toggles' look and the choice and every button in
    /// the choices', each changing nothing but its own.
    #[test]
    fn the_controls_take_the_looks_the_settings_chose() {
        let mut n = sample("Mail", "Hi");
        n.actions = vec![("reply".into(), "Reply".into())];
        let id = kept(n);
        let state = State::default();
        let list = server::history();
        let layout = state.layout(&list);
        let plain = painted(&state, soft());
        let toggled = painted(
            &state,
            crate::config::Controls {
                toggle: looks::Look::Brutal,
                ..soft()
            },
        );
        let (top, _) = layout.dnd;
        let switch = [WIDTH / 2.0, top, WIDTH, top + TITLE];
        let changed = differ(&plain, &toggled);
        assert!(!changed.is_empty());
        assert!(
            changed.iter().all(|&p| within(p, switch)),
            "the switch's alone"
        );
        let chosen = painted(
            &state,
            crate::config::Controls {
                choice: looks::Look::Brutal,
                ..soft()
            },
        );
        let changed = differ(&plain, &chosen);
        let grown = |[x0, y0, x1, y1]: [f32; 4]| [x0 - 3.0, y0 - 3.0, x1 + 3.0, y1 + 3.0];
        let controls = [
            layout.choice,
            hit_box(&state, Hit::ClearAll),
            hit_box(&state, Hit::Clear(0)),
            hit_box(&state, Hit::Action(id, 0)),
        ]
        .map(grown);
        for control in controls {
            assert!(changed.iter().any(|&p| within(p, control)), "{control:?}");
        }
        assert!(
            changed
                .iter()
                .all(|&p| controls.iter().any(|&c| within(p, c)))
        );
    }

    /// Inside the history's tile, past the most the panel grows to, a notch
    /// at a time and no further than its end; and a press finds what shows
    /// where it lands.
    #[test]
    fn a_long_history_scrolls() {
        let ids: Vec<u32> = (0..30)
            .map(|i| kept(sample("Mail", &format!("Note {i}"))))
            .collect();
        let state = State::default();
        let list = server::history();
        assert_eq!(state.size(&list), (WIDTH, TALLEST));
        let first = middle(&state, Hit::Item(ids[29]));
        assert!(!state.scroll(-1.0), "already at the top");
        assert!(state.scroll(1.0));
        assert_eq!(state.scroll.get(), NOTCH);
        assert!(state.scroll(1000.0));
        let layout = state.layout(&list);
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
