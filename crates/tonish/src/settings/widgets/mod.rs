//! The bar's widgets in the settings: each widget's part of its area, a
//! module here, and the two controls that put a widget on the bar. The Bar
//! area's lists hold the widgets of the bar's three parts and those on
//! none, by name: a chip is dragged within its list or to another, which
//! sets the parts as they then are, and a click on its name opens its
//! widget's part. That part starts with Part of the Bar, which moves the
//! widget from where its settings are.

pub(super) mod bluetooth;
pub(super) mod brightness;
pub(super) mod clock;
pub(super) mod launcher;
pub(super) mod layout;
mod look;
pub(super) mod net;
pub(super) mod network;
pub(super) mod notifications;
pub(super) mod os;
pub(super) mod power;
pub(super) mod sound;
pub(super) mod spacer;
pub(super) mod stats;
pub(super) mod tray;
pub(super) mod updates;
pub(super) mod workspaces;

use renderer::Point;

use super::areas::Control;
use super::draw::Card;
use super::layout::{Hit, Placed, contains, rect};
use super::*;
use crate::icons::symbols::Symbol;
use crate::widgets::{Align, KINDS, SPACER};

/// A chip while it is dragged: the widget, where it was taken from, as a
/// list and a place in it, where the pointer took it and is now, in the
/// window, and the window's size.
#[derive(Clone, Debug)]
pub(super) struct Drag {
    name: String,
    from: (usize, usize),
    start: (f32, f32),
    now: (f32, f32),
    size: (f32, f32),
}

impl Drag {
    /// Whether the pointer has moved the chip yet, rather than only pressed
    /// it, which opens its widget's part as a click does.
    fn moved(&self) -> bool {
        let (dx, dy) = (self.now.0 - self.start.0, self.now.1 - self.start.1);
        dx.hypot(dy) > 4.0
    }
}

/// The setting each part of the bar is, in the lists' order, and the one
/// that counts the spacers on none.
const LISTS: [&str; 3] = ["widgets.left", "widgets.center", "widgets.right"];
const UNUSED: &str = "spacer.unused";
/// The fourth list's place, of the widgets on no part.
const OFF: usize = 3;
const NAMES: [&str; 4] = ["Left", "Center", "Right", "Not on the bar"];
/// What Part of the Bar offers, each segment by its word and the list it
/// stands for: no part first, then the bar's parts by their lists' names.
const PLACES: [(&str, usize); 4] = [("Off", OFF), (NAMES[0], 0), (NAMES[1], 1), (NAMES[2], 2)];

/// The narrowest a list is, which says how many stand side by side; the
/// room between two; the line of a list's name; and the room its chips
/// keep from its sides.
const LIST_W: f32 = 150.0;
const LIST_GAP: f32 = 8.0;
const LIST_NAME: f32 = 26.0;
const LIST_PAD: f32 = 6.0;

fn is_spacer(name: &str) -> bool {
    name == SPACER
}

/// What a chip says of its widget: its symbol, where it has one, and the
/// name the settings show it by.
fn chip_of(name: &str) -> (Option<Symbol>, &'static str) {
    (KINDS.iter().find(|k| k.name == name)).map_or((None, "Widget"), |k| (k.symbol, k.title))
}

/// Part of the Bar's segments, as a choice's options are: each by its word
/// twice, since a segment sets no value of its row's.
pub(super) fn places() -> Vec<(&'static str, &'static str)> {
    PLACES.iter().map(|&(word, _)| (word, word)).collect()
}

/// The settings the lists set, which the arrow before them drops.
pub(super) fn list_paths() -> Vec<&'static str> {
    LISTS.into_iter().chain([UNUSED]).collect()
}

/// The widgets in each part of the bar as `config` has them, and the rest,
/// on no part, with the spacers `spacer.unused` counts, since the bar takes
/// as many spacers as it is given.
fn lists(config: &Config) -> [Vec<String>; 4] {
    let w = &config.widgets;
    let off = (KINDS.iter().map(|k| k.name))
        .filter(|n| !is_spacer(n) && !w.parts().iter().any(|p| p.iter().any(|m| m == n)))
        .map(String::from)
        .chain(std::iter::repeat_n(
            SPACER.to_owned(),
            config.spacer.unused as usize,
        ))
        .collect();
    [w.left.clone(), w.center.clone(), w.right.clone(), off]
}

/// What the lists going from `before` to `after` change: the bar's parts as
/// `after` has them, and the spacers on no part as `spacer.unused`, only
/// where their count changed, as every other move would write it among the
/// changes too. The other widgets on no part are there by being in none of
/// the parts.
fn list_changes(before: &[Vec<String>; 4], after: [Vec<String>; 4]) -> Vec<(&'static str, Value)> {
    let unused = |lists: &[Vec<String>; 4]| lists[OFF].iter().filter(|n| is_spacer(n)).count();
    let spacers =
        (unused(&after) != unused(before)).then(|| (UNUSED, Value::Number(unused(&after) as f32)));
    (LISTS.into_iter().zip(after))
        .map(|(path, names)| (path, Value::List(names)))
        .chain(spacers)
        .collect()
}

/// The list of `lists` that holds widget `name`: a part of the bar, or the
/// one of those on none.
fn list_of(lists: &[Vec<String>; 4], name: &str) -> usize {
    (lists[..OFF].iter())
        .position(|l| l.iter().any(|n| n == name))
        .unwrap_or(OFF)
}

/// `lists` with widget `name` at the end of list `to`, out of every other.
fn put(lists: &[Vec<String>; 4], name: &str, to: usize) -> [Vec<String>; 4] {
    let mut lists = lists.clone();
    for list in &mut lists {
        list.retain(|n| n != name);
    }
    lists[to].push(name.to_owned());
    lists
}

/// What Part of the Bar set to `part` changes for widget `name`, with the
/// bar as `config` has it: the widget at the end of that part, or off the
/// bar. `part` is one of its words, in any case. Nothing where the widget
/// is there already, or for a word it doesn't offer.
pub(crate) fn place(name: &str, part: &str, config: &Config) -> Vec<(&'static str, Value)> {
    let Some(&(_, to)) = (PLACES.iter()).find(|(word, _)| word.eq_ignore_ascii_case(part)) else {
        return Vec::new();
    };
    let before = lists(config);
    if list_of(&before, name) == to {
        return Vec::new();
    }
    let after = put(&before, name, to);
    list_changes(&before, after)
}

impl Settings {
    pub(super) fn take_lists(&mut self, config: &Config) {
        self.lists = lists(config);
    }

    // ── The lists ────────────────────────────────────────────────────────────

    /// How many of the four lists stand side by side in a group that runs
    /// `across`: all four, two, or one under the other.
    fn lists_side_by_side(&self, (x0, x1): (f32, f32)) -> usize {
        let room = x1 - x0 - 2.0 * self.m.inset();
        match ((room + LIST_GAP) / (LIST_W + LIST_GAP)) as usize {
            0 | 1 => 1,
            2 | 3 => 2,
            _ => 4,
        }
    }

    /// From one chip's top to the next's.
    fn chip_step(&self) -> f32 {
        self.m.field_h() + self.m.chip_gap()
    }

    /// How many chips list `k` keeps room for: its own, and one's where it
    /// has none, to drop one into.
    fn chip_room(&self, k: usize) -> usize {
        self.lists[k].len().max(1)
    }

    /// How high list `k` is: its name, its chips, and for a part of the
    /// bar, the button that adds a spacer to it.
    fn list_height(&self, k: usize) -> f32 {
        let button = if k == OFF { 0 } else { 1 };
        LIST_NAME + (self.chip_room(k) + button) as f32 * self.chip_step() + LIST_PAD
    }

    /// The lists' boxes in a group that runs `across`, from `top` down:
    /// those side by side as high as the highest of them.
    fn list_boxes(&self, across: (f32, f32), top: f32) -> [[Point; 2]; 4] {
        let per = self.lists_side_by_side(across);
        let (x0, x1) = (across.0 + self.m.inset(), across.1 - self.m.inset());
        let w = (x1 - x0 - LIST_GAP * (per - 1) as f32) / per as f32;
        let mut boxes = [rect(0.0, 0.0, 0.0, 0.0); 4];
        let mut y = top;
        for line in [0, 1, 2, 3].chunks(per) {
            let h = (line.iter().map(|&k| self.list_height(k))).fold(0.0, f32::max);
            for (column, &k) in line.iter().enumerate() {
                let x = x0 + column as f32 * (w + LIST_GAP);
                boxes[k] = rect(x, y, x + w, y + h);
            }
            y += h + LIST_GAP;
        }
        boxes
    }

    /// How high the lists are together in a group that runs `across`.
    pub(super) fn lists_height(&self, across: (f32, f32)) -> f32 {
        (self.list_boxes(across, 0.0).iter().map(|b| b[1].y)).fold(0.0, f32::max)
    }

    /// The lists' boxes in row `p`, under the line of what the row says.
    pub(super) fn boxes(&self, p: &Placed) -> [[Point; 2]; 4] {
        let said = p.lines as f32 * self.m.about_line() + if p.lines > 0 { 6.0 } else { 0.0 };
        self.list_boxes((p.group[0].x, p.group[1].x), p.top() + said)
    }

    /// Slot `i` of the list in the box `[a, b]`: a chip's place, or the
    /// button's after the chips.
    fn slot(&self, [a, b]: [Point; 2], i: usize) -> [Point; 2] {
        let y = a.y + LIST_NAME + i as f32 * self.chip_step();
        rect(a.x + LIST_PAD, y, b.x - LIST_PAD, y + self.m.field_h())
    }

    /// Each chip of list `k` in row `p`, one under the other.
    pub(super) fn chips(&self, p: &Placed, k: usize) -> Vec<[Point; 2]> {
        let list = self.boxes(p)[k];
        (0..self.lists[k].len())
            .map(|i| self.slot(list, i))
            .collect()
    }

    /// The button under list `k`'s chips that adds a spacer to it, which
    /// the widgets on no part have none of.
    pub(super) fn add_button(&self, p: &Placed, k: usize) -> Option<[Point; 2]> {
        (k != OFF).then(|| self.slot(self.boxes(p)[k], self.chip_room(k)))
    }

    /// The cross at the end of a spacer's chip `[a, b]`, which removes it.
    pub(super) fn cross([a, b]: [Point; 2]) -> [Point; 2] {
        rect(b.x - (b.y - a.y), a.y, b.x, b.y)
    }

    /// What of the lists in row `p` is at `local`.
    pub(super) fn chip_at(&self, p: &Placed, local: (f32, f32)) -> Option<Hit> {
        if !matches!(p.row.control, Control::Arrange) {
            return None;
        }
        (0..self.lists.len()).find_map(|k| {
            if self.add_button(p, k).is_some_and(|r| contains(r, local)) {
                return Some(Hit::AddSpacer(k));
            }
            let i = (self.chips(p, k).iter()).position(|r| contains(*r, local))?;
            let chip = self.chips(p, k)[i];
            if is_spacer(&self.lists[k][i]) && contains(Self::cross(chip), local) {
                return Some(Hit::RemoveSpacer(k, i));
            }
            Some(Hit::Chip(k, i))
        })
    }

    /// A press on chip `i` of list `list`: the start of a drag, which opens
    /// the widget's part unless it moves.
    pub(super) fn press_chip(
        &mut self,
        list: usize,
        i: usize,
        local: (f32, f32),
        size: (f32, f32),
    ) {
        let Some(name) = self.lists[list].get(i).cloned() else {
            return;
        };
        self.dragging = Some(Drag {
            name,
            from: (list, i),
            start: local,
            now: local,
            size,
        });
    }

    /// The pointer at `local` while a chip is dragged.
    pub(super) fn drag_chip(&mut self, local: (f32, f32), size: (f32, f32)) -> bool {
        let Some(d) = &mut self.dragging else {
            return false;
        };
        d.now = local;
        d.size = size;
        true
    }

    /// Where a chip dragged to where `d` has it goes: the list whose box
    /// holds the pointer, a little round it too, for a hand that aims at
    /// its edge, and the place in it before the first chip, the dragged one
    /// left out, whose middle lies below the pointer.
    fn drop_at(&self, d: &Drag) -> Option<(usize, usize)> {
        let (x, y) = d.now;
        let p =
            (self.rows(d.size).into_iter()).find(|p| matches!(p.row.control, Control::Arrange))?;
        let near = LIST_GAP / 2.0;
        let list = (self.boxes(&p).iter())
            .position(|[a, b]| {
                contains(rect(a.x - near, a.y - near, b.x + near, b.y + near), d.now)
            })
            .filter(|_| x.is_finite())?;
        let at = (self.chips(&p, list).into_iter().enumerate())
            .filter(|&(i, _)| (list, i) != d.from)
            .filter(|(_, [a, b])| (a.y + b.y) / 2.0 < y)
            .count();
        Some((list, at))
    }

    /// The button went up while a chip was dragged: it goes where it was
    /// let go, and a chip that didn't move opens its widget's part.
    pub(super) fn drop_chip(&mut self) -> Response {
        let Some(d) = self.dragging.take() else {
            return Response::Nothing;
        };
        if !d.moved() {
            self.open_widget(&d.name);
            return Response::Redraw;
        }
        let Some((to, at)) = self.drop_at(&d) else {
            return Response::Redraw;
        };
        let mut lists = self.lists.clone();
        let (from, i) = d.from;
        let name = lists[from].remove(i);
        let at = at.min(lists[to].len());
        lists[to].insert(at, name);
        self.change_lists(lists)
    }

    /// Shows the part of widget `name`, in its area. A spacer has none: its
    /// one setting is under the lists.
    fn open_widget(&mut self, name: &str) {
        if let Some((area, part)) = areas::part_of(name) {
            self.area = area;
            self.part[area] = part;
            self.refocus();
        }
    }

    /// The bar's parts as `lists` has them, kept here as well, since the
    /// window reads them back from the settings only at its next draw.
    fn change_lists(&mut self, lists: [Vec<String>; 4]) -> Response {
        if lists == self.lists {
            return Response::Redraw;
        }
        let change = list_changes(&self.lists, lists.clone());
        self.lists = lists;
        Response::Change(change)
    }

    /// A new spacer at the end of list `list`.
    pub(super) fn add_spacer(&mut self, list: usize) -> Response {
        let mut lists = self.lists.clone();
        lists[list].push(SPACER.to_owned());
        self.change_lists(lists)
    }

    /// The spacer at place `i` of list `list`, gone.
    pub(super) fn remove_spacer(&mut self, list: usize, i: usize) -> Response {
        let mut lists = self.lists.clone();
        if !lists[list].get(i).is_some_and(|n| is_spacer(n)) {
            return Response::Nothing;
        }
        lists[list].remove(i);
        self.change_lists(lists)
    }

    // ── Part of the Bar ──────────────────────────────────────────────────────

    /// Which of Part of the Bar's segments is lit for widget `name`: the
    /// part of the bar that holds it, or the one for none.
    pub(super) fn place_of(&self, name: &str) -> usize {
        let list = list_of(&self.lists, name);
        (PLACES.iter()).position(|&(_, l)| l == list).unwrap_or(0)
    }

    /// Segment `i` of Part of the Bar pressed for widget `name`: the widget
    /// goes to the end of that part, or off the bar, which sets the bar's
    /// three lists together.
    pub(super) fn set_place(&mut self, name: &str, i: usize) -> Response {
        let Some(&(_, to)) = PLACES.get(i).filter(|_| i != self.place_of(name)) else {
            return Response::Nothing;
        };
        let lists = put(&self.lists, name, to);
        self.change_lists(lists)
    }

    // ── Drawing ──────────────────────────────────────────────────────────────

    /// A chip in `r`: its widget's symbol and name, or for a spacer its
    /// name and the cross that removes it.
    fn draw_chip(&self, card: &mut Card, r: [Point; 2], name: &str, at: Option<(usize, usize)>) {
        let [a, b] = r;
        let middle = (a.y + b.y) / 2.0;
        let lit = at.is_some_and(|(k, i)| self.lit(Hit::Chip(k, i)));
        card.fill(r, 7.0, card.ink(if lit { 0.13 } else { 0.08 }));
        let (symbol, title) = chip_of(name);
        let size = self.m.label();
        let mut x = a.x + self.m.chip_pad();
        if let Some(symbol) = symbol {
            let side = size + 3.0;
            let ink = card.ink(0.7);
            card.icon(symbol, card.at(x + side / 2.0, middle), side, ink);
            x += side + 7.0;
        }
        if !is_spacer(name) {
            card.write(title, card.at(x, middle), Align::Start, size, card.ink(0.9));
            return;
        }
        card.write(
            title,
            card.at(x, middle),
            Align::Start,
            size,
            card.ink(0.55),
        );
        let [c0, c1] = Self::cross(r);
        let over = at.is_some_and(|(k, i)| self.lit(Hit::RemoveSpacer(k, i)));
        let ink = if over {
            card.accent(1.0)
        } else {
            card.ink(0.5)
        };
        let center = card.at((c0.x + c1.x) / 2.0, (c0.y + c1.y) / 2.0);
        card.icon(Symbol::Close, center, size + 1.0, ink);
    }

    /// The lists in row `p`: each under its name, the one a chip is dragged
    /// over lit, with its chips, the one dragged left as a gap, and under
    /// those of a part of the bar the button that adds a spacer.
    pub(super) fn draw_lists(&self, card: &mut Card, p: &Placed) {
        let over = (self.dragging.as_ref())
            .filter(|d| d.moved())
            .and_then(|d| self.drop_at(d));
        let small = self.m.small();
        for (k, list @ [a, _]) in self.boxes(p).into_iter().enumerate() {
            let into = over.is_some_and(|(to, _)| to == k);
            card.fill(list, 10.0, card.ink(if into { 0.07 } else { 0.03 }));
            let edge = if into {
                card.accent(1.0)
            } else {
                card.ink(0.08)
            };
            card.ring(list, [10.0; 4], 1.0, edge);
            let name = card.at(a.x + LIST_PAD + 4.0, a.y + LIST_NAME / 2.0 + 1.0);
            card.write(NAMES[k], name, Align::Start, small, card.ink(0.5));
            let chips = self.chips(p, k);
            if chips.is_empty() {
                let [s0, s1] = self.slot(list, 0);
                let at = card.at(s0.x + 4.0, (s0.y + s1.y) / 2.0);
                let none = if k == OFF {
                    "Every widget is on the bar"
                } else {
                    "Drop a widget here"
                };
                card.write(none, at, Align::Start, small, card.ink(0.35));
            }
            for (i, r) in chips.iter().enumerate() {
                let dragged =
                    (self.dragging.as_ref()).is_some_and(|d| d.from == (k, i) && d.moved());
                if dragged {
                    card.ring(*r, [7.0; 4], 1.0, card.ink(0.2));
                } else {
                    self.draw_chip(card, *r, &self.lists[k][i], Some((k, i)));
                }
            }
            // Where the chip dragged would go: a line before the chip it
            // would come before, or after the last.
            if let Some((_, at)) = over.filter(|_| into) {
                let rest: Vec<_> = (chips.iter().enumerate())
                    .filter(|&(i, _)| self.dragging.as_ref().is_none_or(|d| d.from != (k, i)))
                    .map(|(_, r)| *r)
                    .collect();
                let gap = self.m.chip_gap() / 2.0;
                let [s0, s1] = self.slot(list, 0);
                let y = match rest.get(at) {
                    Some([c0, _]) => c0.y - gap,
                    None => rest.last().map_or(s0.y - gap, |[_, c1]| c1.y + gap),
                };
                card.fill(rect(s0.x, y - 1.0, s1.x, y + 1.0), 1.0, card.accent(1.0));
            }
            if let Some(r @ [b0, b1]) = self.add_button(p, k) {
                let lit = self.lit(Hit::AddSpacer(k));
                card.ring(r, [7.0; 4], 1.0, card.ink(if lit { 0.3 } else { 0.12 }));
                let ink = card.ink(if lit { 0.9 } else { 0.55 });
                let middle = (b0.y + b1.y) / 2.0;
                let plus = card.at(b0.x + self.m.chip_pad() + small / 2.0, middle);
                card.icon(Symbol::Plus, plus, small + 1.0, ink);
                let at = card.at(b0.x + self.m.chip_pad() + small + 7.0, middle);
                card.write("Spacer", at, Align::Start, small, ink);
            }
        }
    }

    /// The chip dragged, under the pointer, over everything else.
    pub(super) fn draw_drag(&self, card: &mut Card) {
        let Some(d) = self.dragging.as_ref().filter(|d| d.moved()) else {
            return;
        };
        let Some(p) =
            (self.rows(d.size).into_iter()).find(|p| matches!(p.row.control, Control::Arrange))
        else {
            return;
        };
        let (from, i) = d.from;
        let Some([a, b]) = self.chips(&p, from).get(i).copied() else {
            return;
        };
        let (w, h) = (b.x - a.x, b.y - a.y);
        let (x, y) = d.now;
        let r = rect(x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0);
        card.fill(r, 7.0, card.pen.theme.surface.alpha(card.fade));
        self.draw_chip(card, r, &d.name, None);
        card.ring(r, [7.0; 4], 1.5, card.accent(1.0));
    }
}
