//! The bell's panel: its band, with how many notifications ask for an
//! answer and how long since the last came, over Do not disturb's tile and,
//! while it keeps any, the history's. Do not disturb's starts it with a
//! choice of three lengths, and while it holds, says until when and how
//! many it held back, with +1 hour and End in place of the lengths, each
//! in the look the settings chose for choices. The history's lists the
//! notifications by app, the app with the newest first and its newest at
//! the top: each with how long ago it came, its summary, its body up to
//! four lines and its actions, a dot on those unseen as the panel opened,
//! and × under the pointer; with Clear for each app, and Clear all. Its
//! controls are words, which light up under the pointer, so that its
//! notifications stand out rather than a key for everything they offer.
//! Every control is as wide as its word. Opening it marks every
//! notification seen. Past the most a panel grows to, the history scrolls
//! inside its tile.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

use jiff::Zoned;
use jiff::civil::Time;
use renderer::{Point, Rgba, RoundedRect, Scene};

use super::server::{self, Notification, Reason, Serving, Urgency};
use super::{Bodies, Dnd, Quiet, TRACK, dnd, dot, draw_icon, set_dnd, until_text};
use crate::fonts::{self, Family};
use crate::icons::symbols::Symbol;
use crate::looks::{self, Ink};
use crate::units::{ago, minutes};
use crate::widgets::sheet::{self, BAND, INSET, PAD, SPACE, Sheet, TITLE_LINE, clip};
use crate::widgets::{Align, Pen, Pressed, grown};

/// At the shipped size: the panel's width, as the other panels with a band
/// have it; a tile's title row, and the room under its last row; the room
/// under Do not disturb's controls; an app's heading; and the room under the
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
/// At the shipped size, the room between +1 hour and End.
const DND_APART: f32 = 8.0;
/// What the controls say, which the panel measures before it lays them
/// out.
const CLEAR_ALL_WORD: &str = "Clear all";
const CLEAR_WORD: &str = "Clear";
const EXTEND_WORD: &str = "+1 hour";
const END_WORD: &str = "End";
/// At the shipped size, how far past either side of a word that acts it
/// takes a press, and lights up. It takes one as high as a button, so
/// that it is as easy to hit as one.
const REACH: f32 = 6.0;
/// An item at the shipped size: the room above and under it; where its
/// text starts, after its dot, and the room its time and × keep at the
/// end of its first line; its summary's and its body's size and line, and
/// how many of the body's lines show; the progress's room and thickness;
/// its actions' room above them and between two, the row they are on,
/// and how many of them show.
const ITEM_TOP: f32 = 7.0;
const ITEM_BOTTOM: f32 = 9.0;
const TEXT_X: f32 = ROW_X + 12.0;
const END_ROOM: f32 = 44.0;
const SUMMARY: (f32, f32) = (12.0, 18.0);
const BODY: (f32, f32) = (11.0, 15.0);
const BODY_LINES: usize = 4;
const PROGRESS: (f32, f32) = (6.0, 4.0);
const ACTIONS: (f32, f32) = (8.0, 16.0);
const ACTION_ROW: f32 = 16.0;
const MOST_ACTIONS: usize = 3;
/// Until the pen has measured them, a control is guessed to keep this
/// much room round its word at the shipped size, about what a button
/// keeps in most looks.
const GUESSED_ROOM: f32 = 26.0;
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
    /// Do not disturb's controls: the choice's segment for each length
    /// while it is off, and +1 hour and End while it holds.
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
}

struct Layout<'a> {
    hits: Vec<(Hit, [f32; 4])>,
    rows: Vec<Row<'a>>,
    /// Do not disturb's tile and the history's, each from its top down:
    /// with nothing kept, the panel has no history.
    dnd: (f32, f32),
    history: Option<(f32, f32)>,
    /// The history's window down the panel.
    view: (f32, f32),
    /// How high the whole history is, of which the window shows a part.
    content: f32,
    height: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct State {
    /// When Do not disturb's morning length ends it.
    morning: Time,
    /// Those unseen as it opened, which keep their dot while it shows.
    fresh: RefCell<Vec<u32>>,
    scroll: Cell<f32>,
    bodies: Bodies,
    widths: RefCell<Widths>,
}

/// The controls' widths at the shipped size, as the pen measured them as
/// the panel drew: the layout has none, for a press and for the panel's
/// size, and guesses each from its word until then.
#[derive(Clone, Debug, Default, PartialEq)]
struct Widths {
    /// Do not disturb's: the lengths' choice's, +1 hour's and End's.
    dnd: Option<[f32; 3]>,
    /// The history's words, by what they say.
    words: HashMap<String, f32>,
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
            (n.body.lines())
                .map(|l| fonts::wrap(l.trim(), TEXT_W, |t| guess(t, BODY.0)).len())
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
            h += ACTIONS.0 + ACTION_ROW;
        }
        h
    }

    /// How wide `word` is, which acts in the history, as measured, or
    /// guessed until it has been.
    fn word_width(&self, word: &str) -> f32 {
        let measured = self.widths.borrow().words.get(word).copied();
        measured.unwrap_or_else(|| guess(word, looks::WORD))
    }

    /// How wide Do not disturb's controls are, the lengths' choice, +1 hour
    /// and End, as measured, or guessed until they have been.
    fn dnd_widths(&self) -> [f32; 3] {
        let measured = self.widths.borrow().dnd;
        measured.unwrap_or_else(|| {
            let word = |w: &str| guess(w, looks::WORD);
            let lengths = Quiet::offered(self.morning).map(|q| word(&q.label()));
            let widest = lengths.into_iter().fold(0.0, f32::max);
            let control = |w: f32| w + GUESSED_ROOM;
            [
                lengths.len() as f32 * control(widest),
                control(word(EXTEND_WORD)),
                control(word(END_WORD)),
            ]
        })
    }

    fn layout<'a>(&self, list: &'a [Notification], quiet: Option<&Dnd>) -> Layout<'a> {
        let mut hits = Vec::new();
        // Do not disturb's controls in the row under its title, either way,
        // so that its tile keeps its height: off, the lengths' choice from
        // the row's start, a segment for each; on, +1 hour and End at the
        // right, and the rest takes no press.
        let top = BAND;
        let (y0, y1) = (top + TITLE, top + TITLE + looks::CHOICE);
        let [lengths, extend, end] = self.dnd_widths();
        match quiet {
            None => {
                let offered = Quiet::offered(self.morning);
                let segment = lengths.min(END - ROW_X) / offered.len() as f32;
                for (i, quiet) in offered.into_iter().enumerate() {
                    let x = ROW_X + i as f32 * segment;
                    hits.push((Hit::Start(quiet), [x, y0, x + segment, y1]));
                }
            }
            Some(d) => {
                let x = END - end;
                // Until I stop has no end to move.
                if d.quiet != Quiet::Stopped {
                    let x = x - DND_APART - extend;
                    hits.push((Hit::Extend, [x, y0, x + extend, y1]));
                }
                hits.push((Hit::End, [x, y0, END, y1]));
            }
        }
        let dnd = (top, y1 + DND_FOOT);
        if list.is_empty() {
            return Layout {
                hits,
                rows: Vec::new(),
                dnd,
                history: None,
                view: (dnd.1, dnd.1),
                content: 0.0,
                height: dnd.1 + FOOT,
            };
        }
        // The history, with Clear all at its title's right, where other
        // panels' tiles have their switch.
        let top = dnd.1 + SPACE;
        let clear_all = [END - self.word_width(CLEAR_ALL_WORD), END];
        hits.push((Hit::ClearAll, word_box(clear_all, top + TITLE_LINE)));
        let view_top = top + TITLE;
        let scroll = self.scroll.get();
        let mut rows = Vec::new();
        let mut y = 0.0;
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
            item_hits.push((Hit::Clear(index), self.clear_box(at)));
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
                for (i, rect) in self.actions(n, at, height).into_iter().enumerate() {
                    item_hits.push((Hit::Action(n.id, i), rect));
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
            history: Some(history),
            view,
            content: y,
            height: history.1 + FOOT,
        }
    }

    /// The box of the Clear on an app's heading from `top` down, at its
    /// end, at the shipped size.
    fn clear_box(&self, top: f32) -> [f32; 4] {
        let clear = [END - self.word_width(CLEAR_WORD), END];
        word_box(clear, top + GROUP / 2.0)
    }

    /// The boxes of `n`'s actions' words, its item `height` high from `top`
    /// down, at the shipped size: side by side on its last row from the
    /// start of its text, each as wide as its word. Only those that would
    /// reach past the row's end are cut short, and those with no room left
    /// don't show.
    fn actions(&self, n: &Notification, top: f32, height: f32) -> Vec<[f32; 4]> {
        let middle = top + height - ITEM_BOTTOM - ACTION_ROW / 2.0;
        let mut x = TEXT_X;
        let mut boxes = Vec::new();
        for (_, label) in n.actions.iter().take(MOST_ACTIONS) {
            if x >= END {
                break;
            }
            let w = self.word_width(label).min(END - x);
            boxes.push(word_box([x, x + w], middle));
            x += w + ACTIONS.1;
        }
        boxes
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
        self.measure_controls(pen, list, size);
    }

    /// Measures the controls' words not measured yet, in the layout's
    /// units: the words are [`looks::WORD`] to the em whatever the panel's
    /// size, as the controls keep their height. A control's width changes
    /// no height, and the layout that follows in the same draw places it,
    /// so unlike a body's lines, it needs no new size.
    fn measure_controls(&self, pen: &mut Pen, list: &[Notification], size: f32) {
        let k = grown(size, 1.0);
        let mut widths = self.widths.borrow_mut();
        if widths.dnd.is_none() {
            let labels = Quiet::offered(self.morning).map(Quiet::label);
            let lengths = looks::choice_width(pen, &labels.each_ref().map(String::as_str));
            let extend = looks::button_width(pen, pen.controls.choice, EXTEND_WORD);
            // End is a choice of one, for the reason `draw_dnd` gives.
            let end = looks::choice_width(pen, &[END_WORD]);
            widths.dnd = Some([lengths, extend, end].map(|w| w / k));
        }
        let actions = (list.iter())
            .flat_map(|n| n.actions.iter().take(MOST_ACTIONS))
            .map(|(_, label)| label.as_str());
        let words: Vec<&str> = [CLEAR_ALL_WORD, CLEAR_WORD]
            .into_iter()
            .chain(actions)
            .collect();
        for &word in &words {
            if !widths.words.contains_key(word) {
                let w = pen.width(word, looks::WORD) / k;
                widths.words.insert(word.to_owned(), w);
            }
        }
        // Those that went are measured no more.
        widths
            .words
            .retain(|word, _| words.contains(&word.as_str()));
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
        let subtitle = kept(&list, server::serving());
        let big = s.g(sheet::PAIR_BIG);
        let title = (symbol, "Notifications", Some(subtitle.as_str()));
        s.band(title, &pair, Family::Sans.into(), big);
        let layout = self.layout(&list, quiet.as_ref());

        let held = self.held(&list);
        draw_dnd(&mut s, &layout, quiet.as_ref(), held, &now, lit);
        self.draw_history(&mut s, &layout, lit);
        s.scene.set_window(before);
    }

    /// The history's tile, where `layout` has one, with Clear all at its
    /// title's end, and its rows in its window.
    fn draw_history(&self, s: &mut Sheet, layout: &Layout, lit: Option<Hit>) {
        let Some((top, bottom)) = layout.history else {
            return;
        };
        let (left, right) = (s.left(), s.right());
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "History", "");
        for &(hit, rect) in &layout.hits {
            if hit == Hit::ClearAll {
                let inks = (s.ink(0.5), s.ink(0.9));
                word_button(s, rect, CLEAR_ALL_WORD, inks, lit == Some(hit));
            }
        }
        let window = [
            Point::new(s.p0.x, s.p0.y + s.g(layout.view.0)),
            Point::new(s.p0.x + s.g(WIDTH), s.p0.y + s.g(layout.view.1)),
        ];
        let inside = clip(s.scene, window, [0.0, s.g(6.0), 0.0, s.g(10.0)]);
        for row in &layout.rows {
            match *row {
                Row::Group {
                    index,
                    app,
                    icon,
                    top,
                } => self.draw_group(s, index, app, icon, top, lit),
                Row::Item { n, top, height } => self.draw_item(s, n, top, height, lit),
            }
        }
        s.scene.set_window(inside);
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
        // In the accent, as the words a page links with are, with a faint
        // dot between two.
        let inks = (theme.primary.faded(0.85 * s.fade), s.faded(theme.primary));
        let boxes = self.actions(n, top, height);
        for pair in boxes.windows(2) {
            let ([_, _, end, _], [start, y0, _, y1]) = (pair[0], pair[1]);
            let at = s.at(x((end + start) / 2.0), (y0 + y1) / 2.0);
            let ink = s.ink(0.35);
            s.pen
                .write(s.scene, "·", at, Align::Middle, looks::WORD, ink);
        }
        for (i, (&rect, (_, label))) in boxes.iter().zip(&n.actions).enumerate() {
            let on = lit == Some(Hit::Action(n.id, i));
            word_button(s, rect, label, inks, on);
        }
    }

    /// An app's heading in the history: its icon and its name, and its
    /// Clear.
    fn draw_group(
        &self,
        s: &mut Sheet,
        index: usize,
        app: &str,
        icon: &str,
        top: f32,
        lit: Option<Hit>,
    ) {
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
        let clear = self.clear_box(top);
        let room = s.p0.x + s.g(clear[0] - 4.0) - name_x;
        let name = s.pen.fit_in(Family::Sans, app, room, size);
        let at = Point::new(name_x, y - s.pen.capitals(0.0, size));
        let ink = s.ink(0.7);
        s.pen.write(s.scene, &name, at, Align::Start, size, ink);
        let inks = (s.ink(0.5), s.ink(0.9));
        word_button(s, clear, CLEAR_WORD, inks, lit == Some(Hit::Clear(index)));
    }
}

/// How wide `text` is at `size`, guessed from its letters, for the layout
/// until the pen has measured it: a body's lines and the controls' words.
fn guess(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.55
}

/// The box that a word that acts from `x0` to `x1` across takes a press
/// in, round its `middle` down the layout, at the shipped size.
fn word_box([x0, x1]: [f32; 2], middle: f32) -> [f32; 4] {
    let half = looks::CHOICE / 2.0;
    [x0 - REACH, middle - half, x1 + REACH, middle + half]
}

/// A word that acts, as the history's controls are, [`REACH`] in from
/// either side of its box `rect` at the shipped size, as [`word_box`]
/// has it: in `ink`, and under the pointer, `on`, in `lit` over a faint
/// tint that fills the box but for a little above and under it.
fn word_button(
    s: &mut Sheet,
    [x0, y0, x1, y1]: [f32; 4],
    word: &str,
    (ink, lit): (Rgba, Rgba),
    on: bool,
) {
    let left = s.p0.x;
    if on {
        let color = s.ink(0.06);
        s.scene.push(RoundedRect {
            p0: s.at(left + s.g(x0), y0 + 3.0),
            p1: s.at(left + s.g(x1), y1 - 3.0),
            radii: [s.g(6.0); 4],
            color,
        });
    }
    // Half a pixel to spare: the box is as wide as the word measured, and
    // the way through the layout's units can take a hair off that.
    let room = s.g(x1 - x0 - 2.0 * REACH) + 0.5;
    let word = s.pen.fit_in(Family::Sans, word, room, looks::WORD);
    let at = s.at(left + s.g(x0 + REACH), (y0 + y1) / 2.0);
    let ink = if on { lit } else { ink };
    s.pen
        .write(s.scene, &word, at, Align::Start, looks::WORD, ink);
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
/// from how many apps; or with nothing kept, why, where `serving` says
/// that tonish shows none, as the bell's hover says it, since the panel
/// has no history to say it in then.
fn kept(list: &[Notification], serving: Serving) -> String {
    let apps = match apps(list).len() {
        1 => "1 app".to_owned(),
        n => format!("{n} apps"),
    };
    let none = match serving {
        Serving::Yes => "Nothing kept",
        Serving::Waiting => "Another program shows them",
        Serving::Unavailable => "Notifications unavailable",
        Serving::Off => "Notifications are off",
    };
    match list.len() {
        0 => none.to_owned(),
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

/// Do not disturb's tile, where `layout` has it and its controls. Off: its
/// title, and the lengths' choice, with none chosen. On: tinted in the
/// second colour, the moon, until when, naming the quiet hours where they
/// turned it on, and under it [`quiet_note`] with `held`, beside +1 hour
/// and End.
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
        let starts: Vec<(Quiet, [f32; 4])> = (hits.iter())
            .filter_map(|&(hit, rect)| match hit {
                Hit::Start(quiet) => Some((quiet, rect)),
                _ => None,
            })
            .collect();
        let (Some(&(_, [x0, y0, _, y1])), Some(&(_, [_, _, x1, _]))) =
            (starts.first(), starts.last())
        else {
            return;
        };
        let labels: Vec<String> = starts.iter().map(|&(quiet, _)| quiet.label()).collect();
        let words: Vec<&str> = labels.iter().map(String::as_str).collect();
        let hover = (starts.iter()).position(|&(quiet, _)| lit == Some(Hit::Start(quiet)));
        let ink = Ink::new(s.pen.theme, s.fade);
        let at = s.control_at(x0, (y0 + y1) / 2.0);
        let (width, look) = (s.g(x1 - x0), s.pen.controls.choice);
        looks::choice(s.scene, s.pen, look, at, width, &words, None, hover, ink);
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
            Hit::Extend => button(s, rect, EXTEND_WORD, lit == Some(hit)),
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
                    &[END_WORD],
                    Some(0),
                    hover,
                    ink,
                );
            }
            _ => {}
        }
    }
}

/// A button that says `word` in `[x0, y0, x1, y1]` at the shipped size, in
/// the choice's look the settings chose, as [`looks::button`] draws it.
fn button(s: &mut Sheet, [x0, y0, x1, y1]: [f32; 4], word: &str, lit: bool) {
    let ink = Ink::new(s.pen.theme, s.fade);
    let at = s.control_at(x0, (y0 + y1) / 2.0);
    let width = s.g(x1 - x0);
    let look = s.pen.controls.choice;
    looks::button(s.scene, s.pen, look, at, width, word, lit, ink);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::Zoned;
    use renderer::snapshot::Picture;

    use super::*;
    use crate::config::{Config, Controls};
    use crate::fonts::SHIPPED;
    use crate::looks::Look;
    use crate::testing::{with_pen, written_in};
    use crate::widgets::notifications::server::{Signal, sample, serve_as, stand_in, told};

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
    /// `controls` gives and the pointer at `pointer`, if anywhere.
    fn drawn(state: &State, controls: Controls, pointer: Option<Point>) -> Scene {
        with_pen(|pen| {
            pen.controls = controls;
            let mut scene = Scene::new();
            state.draw(&mut scene, rect(), 1.0, pointer, pen, SHIPPED);
            scene
        })
    }

    /// As [`drawn`], with the pointer off the panel, and rasterised.
    fn painted(state: &State, controls: Controls) -> Picture {
        let scene = drawn(state, controls, None);
        Picture::paint((WIDTH, TALLEST), 1.0, &scene.shapes)
    }

    fn soft() -> Controls {
        Controls {
            slider: Look::Soft,
            toggle: Look::Soft,
            choice: Look::Soft,
        }
    }

    /// How many times `scene` writes `text` whole in the sans-serif font
    /// at `size`.
    fn written(scene: &Scene, text: &str, size: f32) -> usize {
        written_in(scene, Family::Sans, text, size).map_or(0, |at| at.len())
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
        let says = || super::kept(&server::history(), Serving::Yes);
        assert_eq!(says(), "Nothing kept");
        kept(sample("Mail", "First"));
        assert_eq!(says(), "1 kept from 1 app");
        kept(sample("Chat", "Hello"));
        kept(sample("Mail", "Second"));
        assert_eq!(says(), "3 kept from 2 apps");
    }

    /// With nothing kept, in the panel's band, as the bell's hover says
    /// it, since the panel has no history to say it in.
    #[test]
    fn the_band_says_why_tonish_shows_none() {
        let states = [
            Serving::Yes,
            Serving::Off,
            Serving::Waiting,
            Serving::Unavailable,
        ];
        assert_eq!(
            states.map(|serving| super::kept(&[], serving)),
            [
                "Nothing kept",
                "Notifications are off",
                "Another program shows them",
                "Notifications unavailable",
            ]
        );
        serve_as(Serving::Waiting);
        let scene = scene(&state());
        let size = sheet::PAIR_SUBTITLE_SIZE;
        // On one line, or on two, as the band has room for.
        let says = |text: &str| {
            written(&scene, text, size) == 1
                || (text.match_indices(' ')).any(|(i, _)| {
                    let (first, rest) = (&text[..i], &text[i + 1..]);
                    written(&scene, first, size) == 1 && written(&scene, rest, size) == 1
                })
        };
        assert!(says("Another program shows them"));
        assert!(!says("Nothing kept"));
    }

    /// As one choice from the row's start, its segments touching and each
    /// as wide as the others, short of the row's end, where the rest of
    /// the row takes no press; a press starts it for as long as its
    /// segment says, and the tile keeps its height.
    #[test]
    fn off_the_tile_offers_three_lengths_and_a_press_starts_one() {
        let labels = offered().map(Quiet::label);
        assert_eq!(labels, ["For 1 hour", "Until 08:00", "Until I stop"]);
        let state = state();
        painted(&state, soft());
        let starts = offered().map(Hit::Start);
        assert_eq!(hits(&state), starts);
        let boxes = starts.map(|hit| hit_box(&state, hit));
        assert_eq!(boxes[0][0], ROW_X);
        assert!(boxes[2][2] < END, "{boxes:?}");
        for pair in boxes.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            assert!((b[0] - a[2]).abs() < 1e-3, "{a:?} {b:?}");
            assert!(((a[2] - a[0]) - (b[2] - b[0])).abs() < 1e-3, "{a:?} {b:?}");
        }
        let [.., y0, x1, y1] = boxes[2];
        let past = Point::new((x1 + END) / 2.0, (y0 + y1) / 2.0);
        assert_eq!(state.hit(past, rect()[0], SHIPPED), None);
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

    /// At the tile's right, as wide as a choice of its word, where +1 hour
    /// is beside it for the others, as wide as a button of its own: until
    /// you end it has no end to move.
    #[test]
    fn until_i_stop_has_end_alone() {
        let state = state();
        let mut d = Quiet::Stopped.from(&Zoned::now());
        d.extend();
        assert_eq!(d.until, None);
        set_dnd(Some(d));
        painted(&state, soft());
        assert_eq!(hits(&state), [Hit::End]);
        let end = hit_box(&state, Hit::End);
        let fits = with_pen(|pen| looks::choice_width(pen, &[END_WORD]));
        assert_eq!((end[0], end[2]), (END - fits, END));
        set_dnd(Some(Quiet::Hour.from(&Zoned::now())));
        assert_eq!(hits(&state), [Hit::Extend, Hit::End]);
        assert_eq!(hit_box(&state, Hit::End), end);
        let extend = hit_box(&state, Hit::Extend);
        let fits = with_pen(|pen| looks::button_width(pen, Look::Soft, EXTEND_WORD));
        assert_eq!(extend[2], end[0] - DND_APART);
        assert!((extend[2] - extend[0] - fits).abs() < 1e-3, "{extend:?}");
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

    /// Do not disturb's controls in the choices' look, off and on, each
    /// changing with it, and nothing else, the history's words among them;
    /// and the toggles' look changes nothing, with no switch on the panel.
    #[test]
    fn the_controls_take_the_looks_the_settings_chose() {
        let id = kept(with_a_button("Mail", "Hi"));
        let state = state();
        for quiet in [None, Some(Quiet::Hour)] {
            set_dnd(quiet.map(|q| q.from(&Zoned::now())));
            let plain = painted(&state, soft());
            let toggled = painted(
                &state,
                Controls {
                    toggle: Look::Brutal,
                    ..soft()
                },
            );
            assert!(differ(&plain, &toggled).is_empty(), "{quiet:?}");
            let chosen = painted(
                &state,
                Controls {
                    choice: Look::Brutal,
                    ..soft()
                },
            );
            let changed = differ(&plain, &chosen);
            let grown = |[x0, y0, x1, y1]: [f32; 4]| [x0 - 3.0, y0 - 3.0, x1 + 3.0, y1 + 3.0];
            let dnd = match quiet {
                None => offered().map(Hit::Start).to_vec(),
                Some(_) => vec![Hit::Extend, Hit::End],
            };
            let controls: Vec<[f32; 4]> = (dnd.into_iter())
                .map(|hit| grown(hit_box(&state, hit)))
                .collect();
            for control in &controls {
                let changes = changed.iter().any(|&p| within(p, *control));
                assert!(changes, "{quiet:?} {control:?}");
            }
            let inside = |p| controls.iter().any(|&c| within(p, c));
            assert!(changed.iter().all(|&p| inside(p)), "{quiet:?}");
            for word in [Hit::ClearAll, Hit::Clear(0), Hit::Action(id, 0)] {
                let at = hit_box(&state, word);
                assert!(!changed.iter().any(|&p| within(p, at)), "{word:?}");
            }
        }
    }

    /// Clear all, an app's Clear and an action: each lights up under the
    /// pointer, lighter in the built-in dark scheme than at rest, or than
    /// with the pointer elsewhere on its item, which lights the item too.
    #[test]
    fn the_history_s_controls_are_words_lit_under_the_pointer() {
        let mut n = sample("Mail", "Hi");
        n.actions = vec![("reply".into(), "Reply".into())];
        let id = kept(n);
        let state = state();
        painted(&state, soft());
        let at = |hit| middle(&state, hit);
        let on_item = at(Hit::Item(id));
        assert_eq!(state.hit(on_item, rect()[0], SHIPPED), Some(Hit::Item(id)));
        let light = |pointer: Option<Point>, [x0, y0, x1, y1]: [f32; 4]| {
            let scene = drawn(&state, soft(), pointer);
            let picture = Picture::paint((WIDTH, TALLEST), 1.0, &scene.shapes);
            let w = picture.w as usize;
            let (xs, ys) = (x0 as usize..x1 as usize, y0 as usize..y1 as usize);
            (ys.flat_map(|y| xs.clone().map(move |x| (y * w + x) * 4)))
                .map(|i| picture.px[i..i + 3].iter().map(|&c| c as u32).sum::<u32>())
                .sum::<u32>()
        };
        for (hit, elsewhere) in [
            (Hit::ClearAll, None),
            (Hit::Clear(0), None),
            (Hit::Action(id, 0), Some(on_item)),
        ] {
            let control = hit_box(&state, hit);
            let lit = light(Some(at(hit)), control);
            assert!(lit > light(elsewhere, control), "{hit:?}");
        }
    }

    /// In a monospaced font, as wide as the user's, and with the choices
    /// in Hardware's look, whose lamp takes a button's room: the history's
    /// words and the lengths take at least their words' widths, and less
    /// than the keys' fixed widths (78, 58, 120 and a third of the row),
    /// and every word on the panel is written whole, +1 hour's too.
    #[test]
    fn every_control_is_as_wide_as_its_word() {
        with_pen(|pen| {
            pen.fonts.choose(&crate::config::Font {
                family: "monospace".into(),
                size: SHIPPED,
                weight: 400,
            });
        });
        let mut n = sample("Mail", "Hi");
        n.actions = vec![("reply".into(), "Reply".into())];
        let id = kept(n);
        let state = state();
        let hardware = Controls {
            choice: Look::Hardware,
            ..soft()
        };
        let scene = drawn(&state, hardware, None);
        let width = |word: &str| with_pen(|pen| pen.width(word, looks::WORD));
        let words = [
            (Hit::ClearAll, CLEAR_ALL_WORD, 78.0),
            (Hit::Clear(0), CLEAR_WORD, 58.0),
            (Hit::Action(id, 0), "Reply", 120.0),
        ];
        for (hit, word, key) in words {
            let [x0, _, x1, _] = hit_box(&state, hit);
            assert!(x1 - x0 - 2.0 * REACH >= width(word), "{word}");
            assert!(x1 - x0 < key, "{word}");
            assert_eq!(written(&scene, word, looks::WORD), 1, "{word}");
        }
        let third = (END - ROW_X - 2.0 * DND_APART) / 3.0;
        for quiet in offered() {
            let [x0, _, x1, _] = hit_box(&state, Hit::Start(quiet));
            let word = quiet.label();
            assert!(x1 - x0 >= width(&word) && x1 - x0 < third, "{word}");
            assert_eq!(written(&scene, &word, looks::WORD), 1, "{word}");
        }
        set_dnd(Some(Quiet::Hour.from(&Zoned::now())));
        let scene = drawn(&state, hardware, None);
        for word in [EXTEND_WORD, END_WORD] {
            assert_eq!(written(&scene, word, looks::WORD), 1, "{word}");
        }
    }

    /// Off and on, the panel ends under Do not disturb's tile, with no
    /// History tile, nor Clear all; and once one is kept, it has them.
    #[test]
    fn with_nothing_kept_the_panel_has_no_history() {
        let state = state();
        for quiet in [None, Some(Quiet::Hour)] {
            set_dnd(quiet.map(|q| q.from(&Zoned::now())));
            let layout = laid(&state, &[]);
            assert!(layout.rows.is_empty(), "{quiet:?}");
            assert_eq!(layout.history, None, "{quiet:?}");
            assert!(!hits(&state).contains(&Hit::ClearAll), "{quiet:?}");
            let bottom = layout.dnd.1 + FOOT;
            assert_eq!(state.size(&[]), (WIDTH, bottom), "{quiet:?}");
            assert_eq!(written(&scene(&state), "History", 10.0), 0, "{quiet:?}");
        }
        kept(sample("Mail", "First"));
        assert!(laid(&state, &server::history()).history.is_some());
        assert!(hits(&state).contains(&Hit::ClearAll));
        assert_eq!(written(&scene(&state), "History", 10.0), 1);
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
