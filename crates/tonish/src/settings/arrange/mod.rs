//! The Bar area's editor of the bar's widgets, the row of
//! `Control::Arrange`: the bar's three parts as lists, a widget a row and
//! a spacer a thin line as long as its width, under the ruler of the
//! spacers' widths, in `ruler.rs`, and beside them the palette of every
//! widget, by the area its settings are in. A widget or a spacer is dragged
//! within a part, to another, or onto the palette, which takes it off the
//! bar; a part's + opens a picker of every widget; a click on a widget
//! opens its settings, and on a spacer lights its kind, on the ruler and on
//! the parts.
//!
//! Every change sets the bar's three lists together, as Part of the Bar,
//! which every widget's part starts with, does for one widget, so that the
//! two can't disagree on where a widget is.
//!
//! One layout, in `layout.rs` and `palette.rs`, both draws the editor, in
//! `draw.rs`, and finds what a press is on, as the window's own does.

mod draw;
mod layout;
mod palette;
mod ruler;

use std::time::Instant;

use super::layout::{Placed, contains, rect};
use super::scroll::ease;
use super::*;
use crate::widgets::{SPACERS, is_spacer, spacer_kind};

pub(super) use palette::BADGE;
pub(super) use ruler::{Held, ROWS};

/// The setting each part of the bar is, in the parts' order.
const LISTS: [&str; 3] = ["widgets.left", "widgets.center", "widgets.right"];
const NAMES: [&str; 3] = ["Left", "Center", "Right"];
/// What Part of the Bar offers, each segment by its word and the part it
/// stands for: none first, then the bar's parts by their names.
const PLACES: [(&str, Option<usize>); 4] = [
    ("Off", None),
    (NAMES[0], Some(0)),
    (NAMES[1], Some(1)),
    (NAMES[2], Some(2)),
];

/// The widgets in each of the bar's parts, by name, in order.
pub(super) type Lists = [Vec<String>; 3];

/// A widget or a spacer while it is dragged: its name, the entry it was
/// taken from, by its part and its place there, which a widget off the bar
/// and a new spacer have none of, whether it was taken from the palette,
/// whose chip then follows the pointer, where the pointer took it and is
/// now, in the window, where in what it took the pointer has it, from its
/// corner, the window's size, and whether the pointer has left where it
/// took it.
#[derive(Clone, Debug)]
pub(super) struct Drag {
    name: String,
    from: Option<(usize, usize)>,
    chip: bool,
    start: (f32, f32),
    now: (f32, f32),
    grab: (f32, f32),
    size: (f32, f32),
    left: bool,
}

impl Drag {
    /// Whether the pointer has moved it, rather than only pressed it, which
    /// is a click. Once moved, it stays a drag back where it was taken too,
    /// so that a hand that changes its mind lets go of it there rather than
    /// opening its settings.
    pub(super) fn moved(&self) -> bool {
        self.left
    }
}

/// Where what is dragged goes: a part, at a place among its entries, or
/// the palette, which takes it off the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drop {
    Part(usize, usize),
    Palette,
}

/// The line that marks where what is dragged would go, from its start to
/// its end across and down, from the editor's corner, so that a scroll
/// moves it with the parts: where it is, and the gap it eases to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Marker {
    pub(super) at: [f32; 3],
    pub(super) to: [f32; 3],
}

/// Part of the Bar's segments, as a choice's options are: each by its word
/// twice, since a segment sets no value of its row's.
pub(super) fn places() -> Vec<(&'static str, &'static str)> {
    PLACES.iter().map(|&(word, _)| (word, word)).collect()
}

/// The settings the editor sets, which the arrow beside it drops: the
/// spacers' widths with the lists, since numbering the spacers by width
/// sets them together, and either kept without the other would change the
/// spacers on the bar.
pub(super) fn list_paths() -> Vec<&'static str> {
    LISTS.into_iter().chain(ROWS).collect()
}

/// The widgets in each part of the bar as `config` has them. A widget in
/// none is off the bar.
fn lists(config: &Config) -> Lists {
    let w = &config.widgets;
    [w.left.clone(), w.center.clone(), w.right.clone()]
}

/// What the bar's parts set to `lists` changes: all three, since a move
/// between two changes both, and the third costs nothing.
fn list_changes(lists: Lists) -> Vec<(&'static str, Value)> {
    (LISTS.into_iter().zip(lists))
        .map(|(path, names)| (path, Value::List(names)))
        .collect()
}

/// How many spacers of each kind the bar's parts hold.
fn spacer_counts(lists: &Lists) -> [usize; 3] {
    let mut counts = [0; 3];
    for kind in lists.iter().flatten().filter_map(|n| spacer_kind(n)) {
        counts[kind] += 1;
    }
    counts
}

/// The part of the bar that holds widget `name`, if any does.
fn list_of(lists: &Lists, name: &str) -> Option<usize> {
    lists.iter().position(|l| l.iter().any(|n| n == name))
}

/// `lists` with widget `name` out of every part, and at the end of part
/// `to`, where it is given one.
fn put(lists: &Lists, name: &str, to: Option<usize>) -> Lists {
    let mut lists = lists.clone();
    for list in &mut lists {
        list.retain(|n| n != name);
    }
    if let Some(to) = to {
        lists[to].push(name.to_owned());
    }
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
    list_changes(put(&before, name, to))
}

impl Settings {
    /// The bar's parts and the spacers' widths as `config` has them, since
    /// the layout lays the spacers out without the settings.
    pub(super) fn take_lists(&mut self, config: &Config) {
        self.lists = lists(config);
        self.spacers = config.spacers().map(|s| s.width);
    }

    /// The editor's row, where what shows has it.
    fn editor_row(&self, size: (f32, f32)) -> Option<Placed> {
        (self.rows(size).into_iter()).find(|p| matches!(p.row.control, Control::Arrange))
    }

    // ── Pressing and dragging ────────────────────────────────────────────────

    /// A press on entry `i` of part `part`: the start of a drag, which is
    /// a click unless it moves.
    pub(super) fn press_entry(
        &mut self,
        part: usize,
        i: usize,
        local: (f32, f32),
        size: (f32, f32),
    ) {
        let Some(name) = self.lists[part].get(i).cloned() else {
            return;
        };
        let r = self.editor_row(size).and_then(|p| {
            let editor = self.editor(&p);
            let part = &editor.parts[part];
            let [a, b] = *part.entries.get(i)?;
            // A spacer is dragged as a row of its own, the part's width,
            // from whichever stretch of its row it was taken.
            if !is_spacer(&name) {
                return Some([a, b]);
            }
            let pad = self.m.entry_pad();
            Some(rect(part.r[0].x + pad, a.y, part.r[1].x - pad, b.y))
        });
        self.start_drag(name, Some((part, i)), false, (local, r), size);
    }

    /// A press on widget `name`'s chip in the palette: dragged, it comes
    /// from wherever it is on the bar, or onto it.
    pub(super) fn press_chip(&mut self, name: &str, local: (f32, f32), size: (f32, f32)) {
        let from = list_of(&self.lists, name).and_then(|k| {
            let i = self.lists[k].iter().position(|n| n == name)?;
            Some((k, i))
        });
        let r = self.editor_row(size).and_then(|p| {
            let palette = self.editor(&p).palette;
            (palette.lines.iter())
                .flat_map(|line| &line.chips)
                .find(|&&(n, _)| n == name)
                .map(|&(_, r)| r)
        });
        self.start_drag(name.to_owned(), from, true, (local, r), size);
    }

    /// A press on the chip of spacer `kind` in the palette: a new spacer
    /// of that kind, dragged.
    pub(super) fn press_new_spacer(&mut self, kind: usize, local: (f32, f32), size: (f32, f32)) {
        let r = self
            .editor_row(size)
            .map(|p| self.editor(&p).palette.spacers.chips[kind]);
        self.start_drag(SPACERS[kind].to_owned(), None, true, (local, r), size);
    }

    /// The start of a drag of `name`, pressed at `local` in its box `r`,
    /// which it keeps the pointer in as it follows.
    fn start_drag(
        &mut self,
        name: String,
        from: Option<(usize, usize)>,
        chip: bool,
        (local, r): ((f32, f32), Option<[Point; 2]>),
        size: (f32, f32),
    ) {
        let grab = r.map_or((0.0, 0.0), |[a, _]| (local.0 - a.x, local.1 - a.y));
        self.dragging = Some(Drag {
            name,
            from,
            chip,
            start: local,
            now: local,
            grab,
            size,
            left: false,
        });
        self.marker = None;
    }

    /// The pointer at `local` while something is dragged: the marker
    /// shows where it would go, at once where it first shows, and eases
    /// from gap to gap after.
    pub(super) fn drag_widget(&mut self, local: (f32, f32), size: (f32, f32)) -> bool {
        let Some(d) = &mut self.dragging else {
            return false;
        };
        let (dx, dy) = (local.0 - d.start.0, local.1 - d.start.1);
        d.left |= dx.hypot(dy) > 4.0;
        d.now = local;
        d.size = size;
        let to = self.marker_place();
        match (to, &mut self.marker) {
            (None, marker) => *marker = None,
            (Some(to), None) => self.marker = Some(Marker { at: to, to }),
            (Some(to), Some(marker)) if marker.to != to => {
                // Its first step counts from now rather than from the last
                // frame, which may lie long before, at a pointer at rest.
                if marker.at == marker.to {
                    self.stepped = Some(Instant::now());
                }
                marker.to = to;
            }
            (Some(_), Some(_)) => {}
        }
        true
    }

    /// Where what `d` drags goes: the part whose box, down to the foot of
    /// the tallest beside it, holds the pointer, a little round it too, for
    /// a hand that aims at its edge, at the place before the first entry,
    /// the dragged one left out, whose middle lies below the pointer; or
    /// the palette, for what is on the bar.
    fn drop_at(&self, d: &Drag) -> Option<Drop> {
        let p = self.editor_row(d.size)?;
        let editor = self.editor(&p);
        let near = self.m.gap() / 2.0;
        let around = |[a, b]: [Point; 2]| rect(a.x - near, a.y - near, b.x + near, b.y + near);
        let part = (0..LISTS.len()).find(|&k| contains(around(editor.parts[k].zone), d.now));
        if let Some(k) = part {
            let at = (editor.parts[k].entries.iter().enumerate())
                .filter(|&(i, _)| d.from != Some((k, i)))
                .filter(|(_, [a, b])| (a.y + b.y) / 2.0 < d.now.1)
                .count();
            return Some(Drop::Part(k, at));
        }
        (d.from.is_some() && contains(around(editor.palette.r), d.now)).then_some(Drop::Palette)
    }

    /// Where the marker goes while something is dragged over a part: in the
    /// gap it would go into, across the part, from the editor's corner.
    fn marker_place(&self) -> Option<[f32; 3]> {
        let d = self.dragging.as_ref().filter(|d| d.moved())?;
        let Drop::Part(k, at) = self.drop_at(d)? else {
            return None;
        };
        let p = self.editor_row(d.size)?;
        let editor = self.editor(&p);
        let part = &editor.parts[k];
        let rest: Vec<_> = (part.entries.iter().enumerate())
            .filter(|&(i, _)| d.from != Some((k, i)))
            .map(|(_, r)| *r)
            .collect();
        let half = self.m.entry_gap() / 2.0;
        let [a, b] = part.r;
        let y = match rest.get(at) {
            Some([e, _]) => e.y - half,
            None => rest
                .last()
                .map_or(a.y + self.m.part_head(), |[_, e]| e.y + half),
        };
        let o = editor.origin;
        let inset = 2.0 * self.m.entry_pad();
        Some([a.x + inset - o.x, b.x - inset - o.x, y - o.y])
    }

    /// `dt` seconds on: the marker eases toward its gap, as a wheel's
    /// notch scrolls.
    pub(super) fn glide(&mut self, dt: f32) {
        if let Some(m) = &mut self.marker {
            for (at, to) in m.at.iter_mut().zip(m.to) {
                *at = ease(*at, to, dt);
            }
        }
    }

    /// Whether the marker is on its way to a gap, which takes frames.
    pub(super) fn gliding(&self) -> bool {
        self.marker.is_some_and(|m| m.at != m.to)
    }

    /// The button went up while something was dragged: it goes where it
    /// was let go, and what didn't move was clicked.
    pub(super) fn drop_widget(&mut self) -> Response {
        let Some(d) = self.dragging.take() else {
            return Response::Nothing;
        };
        self.marker = None;
        if !d.moved() {
            return self.click(&d);
        }
        let Some(to) = self.drop_at(&d) else {
            return Response::Redraw;
        };
        let mut lists = self.lists.clone();
        if let Some((k, i)) = d.from {
            lists[k].remove(i);
        }
        // On the palette a widget leaves the bar, and a spacer, which is
        // nothing off it, is gone.
        if let Drop::Part(k, at) = to {
            let at = at.min(lists[k].len());
            lists[k].insert(at, d.name);
        }
        self.change_lists(lists)
    }

    /// What `d` pressed and let go where it was: a widget opens its
    /// settings, and a spacer on the bar lights its kind, or puts it out
    /// where it is lit. A spacer's chip in the palette does nothing: it is
    /// dragged, and every part's + offers it.
    fn click(&mut self, d: &Drag) -> Response {
        match (d.from, spacer_kind(&d.name)) {
            (Some(_), Some(kind)) => {
                self.spacer_lit = (self.spacer_lit != Some(kind)).then_some(kind);
                Response::Redraw
            }
            (None, Some(_)) => Response::Nothing,
            (_, None) => {
                self.open_widget(&d.name, d.size);
                Response::Redraw
            }
        }
    }

    /// Before a press on `hit`: the lit kind of spacer goes out, unless the
    /// press is on a spacer or a flag of the ruler, which light their own.
    /// Returns whether it went out.
    pub(super) fn put_out(&mut self, hit: Option<Hit>) -> bool {
        let on_spacers = match hit {
            Some(Hit::Ruler(_) | Hit::RemoveSpacer(..)) => true,
            Some(Hit::Entry(k, i)) => self.lists[k].get(i).is_some_and(|n| is_spacer(n)),
            _ => false,
        };
        !on_spacers && self.spacer_lit.take().is_some()
    }

    /// Shows the part of widget `name`, in its area, from its heading, in
    /// a window `size` large. The page jumps there rather than glides, since
    /// the area changes under it anyway.
    pub(in crate::settings) fn open_widget(&mut self, name: &str, size: (f32, f32)) {
        if let Some((area, part)) = areas::part_of(name) {
            self.index = false;
            if area != self.area {
                self.previews.reset();
            }
            self.area = area;
            self.part[area] = part;
            let start = self.lay(size).start(part);
            let s = self.scrolled_mut();
            s.jump(start);
            s.picked = true;
            self.refocus();
        }
    }

    /// The bar's parts as `lists` has them, kept here as well, since the
    /// window reads them back from the settings only at its next draw.
    fn change_lists(&mut self, lists: Lists) -> Response {
        if lists == self.lists {
            return Response::Redraw;
        }
        self.lists = lists.clone();
        Response::Change(list_changes(lists))
    }

    /// A new spacer of `kind` at the end of part `part`.
    fn add_spacer(&mut self, part: usize, kind: usize) -> Response {
        let mut lists = self.lists.clone();
        lists[part].push(SPACERS[kind].to_owned());
        self.change_lists(lists)
    }

    /// The spacer at place `i` of part `part`, gone.
    pub(super) fn remove_spacer(&mut self, part: usize, i: usize) -> Response {
        let mut lists = self.lists.clone();
        if !lists[part].get(i).is_some_and(|n| is_spacer(n)) {
            return Response::Nothing;
        }
        lists[part].remove(i);
        self.change_lists(lists)
    }

    /// Whether nothing is dragged, the only time what is under the pointer
    /// lights: while something is, it is under the pointer itself.
    fn still(&self) -> bool {
        !self.dragging.as_ref().is_some_and(Drag::moved)
    }

    /// The widget the pointer is on, in a part or in the palette, which
    /// lights in both.
    fn pointed(&self) -> Option<&str> {
        if !self.still() {
            return None;
        }
        match self.hovered? {
            Hit::Entry(k, i) => (self.lists[k].get(i))
                .filter(|n| !is_spacer(n))
                .map(|n| n.as_str()),
            Hit::Palette(name) => Some(name),
            _ => None,
        }
    }

    // ── Part of the Bar ──────────────────────────────────────────────────────

    /// Which of Part of the Bar's segments is lit for widget `name`: the
    /// part of the bar that holds it, or the one for none.
    pub(super) fn place_of(&self, name: &str) -> usize {
        let part = list_of(&self.lists, name);
        (PLACES.iter()).position(|&(_, p)| p == part).unwrap_or(0)
    }

    /// The part of the bar that holds widget `name`, by its place among
    /// the three; none for a widget off the bar.
    pub(super) fn bar_part(&self, name: &str) -> Option<usize> {
        list_of(&self.lists, name)
    }

    /// Where the bar holds widget `name`, in the words its part's heading
    /// says it in.
    pub(super) fn whereabouts(&self, name: &str) -> String {
        match list_of(&self.lists, name) {
            Some(k) => format!("On the bar, {}", NAMES[k].to_lowercase()),
            None => "Not on the bar".to_owned(),
        }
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
}
