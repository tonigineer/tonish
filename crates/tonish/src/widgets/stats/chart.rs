//! The page under the disks' rule that shows what a drive holds: a row with
//! the button back, the drive's model or the folder's path, and its size; a
//! pie at the left of the largest entries, then the rest, and for the whole
//! drive what was not counted and what is free, clockwise from twelve; and
//! beside it a line for each. One layout both draws the page and finds what
//! a press is on, so that the two can't drift apart.

use std::f32::consts::{FRAC_PI_2, TAU};

use renderer::shapes::{Slice, Sweep};
use renderer::{Circle, Point, Rgba, RoundedRect};

use super::count::{LARGEST, Shown};
use super::disks::Space;
use super::pages;
use crate::fonts::{self, Family};
use crate::icons::symbols::Symbol;
use crate::units::{binary, binary_of};
use crate::widgets::Align;
use crate::widgets::icon_badge::HUES;
use crate::widgets::sheet::{INSET, PAIR_FOOT, PAIR_ROWS, PAIR_WIDTH, ROW, Sheet};

/// At the shipped size: the pie's radius, how far down from the middle of
/// the top row its top is, and the room under it.
const PIE_R: f32 = 56.0;
const PIE_DOWN: f32 = 22.0;
const PIE_FOOT: f32 = 16.0;
/// At the shipped size: where the lines beside the pie start across, how
/// far down from the middle of the top row the first is, and how far apart
/// they are.
const LINES_X: f32 = INSET + 2.0 * PIE_R + 26.0;
const LINES_DOWN: f32 = 30.0;
const LINE_ROW: f32 = 19.0;
/// The gap between two slices, at the shipped size, and the furthest a
/// slice's corner moves out from the pie's middle to leave it, as a share of
/// the radius: a thin slice would need it far out, and one of nearly the
/// whole pie past its edge.
const GAP: f32 = 2.0;
const SHIFT_MOST: f32 = 0.2;
/// How far the lit slice stands out of the pie, at the shipped size.
const LIT_OUT: f32 = 3.0;
/// How much of their opacity the slices and dots keep beside a lit one.
const UNLIT: f32 = 0.45;
/// The hue of each of a folder's largest entries, by its slot, of
/// `icon_badge`'s: the six of the eight that full colour vision tells apart
/// best, in an order that puts the most different first, as the first
/// slots are the ones most often shown.
const SLOT_HUES: [usize; LARGEST] = [0, 3, 5, 2, 4, 7];

/// What a slice and its line stand for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Part {
    /// One of the folder's largest entries, with its slot, and whether it
    /// is a folder that may be gone into.
    Entry {
        name: String,
        slot: usize,
        enters: bool,
    },
    /// The rest of the folder.
    Other,
    /// The space used, as `df` counts it, less what was counted: the folders
    /// only root may read, snapshots, and deleted files still open.
    Uncounted,
    Free,
}

/// What a press on the page is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    Back,
    /// The slice or the line of this part.
    Part(usize),
}

/// The page at the shipped size, down the panel.
pub(super) struct Layout {
    /// Each part, in the order of its slice clockwise from twelve and of its
    /// line, with its size in bytes and its line's middle.
    pub parts: Vec<(Part, u64, f32)>,
    pub total: u64,
    pub center: (f32, f32),
    pub height: f32,
}

/// The page of `shown`, on a drive whose filesystems' space is `space`.
pub(super) fn layout(shown: &Shown, space: Option<Space>) -> Layout {
    let f = &shown.folder;
    let mut parts: Vec<(Part, u64)> = (f.largest.iter())
        .map(|e| {
            let part = Part::Entry {
                name: e.name.clone(),
                slot: e.slot,
                enters: e.folder.is_some(),
            };
            (part, e.size)
        })
        .collect();
    if f.other() > 0 {
        parts.push((Part::Other, f.other()));
    }
    // Where the count comes to more than what is used, as with btrfs's
    // shared extents, none was left out, and the whole is the count and
    // what is free.
    if let Some(space) = space.filter(|_| shown.deep == 0) {
        parts.push((Part::Uncounted, space.used.saturating_sub(f.size)));
        parts.push((Part::Free, space.available));
    }
    let total = parts.iter().map(|(_, size)| size).sum();
    let first = PAIR_ROWS + LINES_DOWN;
    let parts: Vec<(Part, u64, f32)> = (parts.into_iter().enumerate())
        .map(|(i, (part, size))| (part, size, first + i as f32 * LINE_ROW))
        .collect();
    let last = parts.last().map_or(first, |p| p.2);
    // Beside the lines' middle, where they are taller than the pie.
    let lines = (first + last) / 2.0;
    let cy = (PAIR_ROWS + PIE_DOWN + PIE_R).max(lines);
    let height = (cy + PIE_R + PIE_FOOT).max(last + PAIR_FOOT);
    Layout {
        parts,
        total,
        center: (INSET + PIE_R, cy),
        height,
    }
}

/// What is at `x`, `y` across and down the panel at the shipped size.
pub(super) fn hit(l: &Layout, x: f32, y: f32) -> Option<Hit> {
    if pages::on_back(x, y) {
        return Some(Hit::Back);
    }
    let room = |middle: f32, half: f32| (middle - half..middle + half).contains(&y);
    let (dx, dy) = (x - l.center.0, y - l.center.1);
    if dx.hypot(dy) <= PIE_R && l.total > 0 {
        let angle = (dy.atan2(dx) + FRAC_PI_2).rem_euclid(TAU);
        let mut from = 0.0;
        for (i, (_, size, _)) in l.parts.iter().enumerate() {
            let turn = TAU * *size as f32 / l.total as f32;
            if angle < from + turn {
                return Some(Hit::Part(i));
            }
            from += turn;
        }
        return None;
    }
    if !(LINES_X - 10.0..PAIR_WIDTH - INSET + 6.0).contains(&x) {
        return None;
    }
    (l.parts.iter())
        .position(|p| room(p.2, LINE_ROW / 2.0))
        .map(Hit::Part)
}

/// Whether a press on `hit` goes into a folder, which is the folder's name.
pub(super) fn enters(l: &Layout, hit: Hit) -> Option<&str> {
    match hit {
        Hit::Part(i) => match &l.parts.get(i)?.0 {
            Part::Entry {
                name, enters: true, ..
            } => Some(name),
            _ => None,
        },
        Hit::Back => None,
    }
}

/// The page of `shown` as `l` lays it out, on a drive named `model` whose
/// filesystems' space is `space`, the part or the button `lit` under the
/// pointer.
pub(super) fn draw(
    s: &mut Sheet,
    shown: &Shown,
    l: &Layout,
    (model, space): (&str, Option<Space>),
    lit: Option<Hit>,
) {
    let right = s.right();
    let x = pages::back(s, lit == Some(Hit::Back));
    let small = s.g(10.0);
    let size = match space.filter(|_| shown.deep == 0) {
        Some(Space { used, available }) => binary_of(used, used + available),
        None => binary(shown.folder.size),
    };
    let (at, ink) = (s.at(right, PAIR_ROWS), s.ink(0.55));
    s.pen.write(s.scene, &size, at, Align::End, small, ink);
    let room = right - s.pen.width(&size, small) - s.g(12.0) - x;
    let text = s.g(ROW);
    let title = match &shown.path {
        Some(path) => {
            let path = path.to_string_lossy();
            fonts::fit_start(&path, room, |line| s.pen.width(line, text))
        }
        None => s.pen.fit_in(Family::Sans, model, room, text),
    };
    let (at, ink) = (s.at(x, PAIR_ROWS), s.ink(0.92));
    s.pen.write(s.scene, &title, at, Align::Start, text, ink);

    let lit_part = match lit {
        Some(Hit::Part(i)) => Some(i),
        _ => None,
    };
    let dim = |i: usize| match lit_part {
        Some(k) if k != i => UNLIT,
        _ => 1.0,
    };
    pie(s, l, lit_part, dim);
    for (i, (part, size, y)) in l.parts.iter().enumerate() {
        if lit_part == Some(i) {
            s.scene.push(RoundedRect {
                p0: s.at(s.p0.x + s.g(LINES_X - 10.0), y - LINE_ROW / 2.0 + 1.0),
                p1: s.at(right + s.g(6.0), y + LINE_ROW / 2.0 - 1.0),
                radii: [s.g(6.0); 4],
                color: s.ink(0.06),
            });
        }
        let name_size = s.g(10.5);
        let cap = s.pen.capitals(s.p0.y + s.g(*y), name_size);
        let dot = Point::new(s.p0.x + s.g(LINES_X), cap);
        let color = color(s, part, dim(i));
        s.scene.push(Circle {
            center: dot,
            r: s.g(4.0),
            color,
        });
        let enters = matches!(part, Part::Entry { enters: true, .. });
        if enters {
            let ink = s.ink(0.45);
            let at = Point::new(right - s.g(4.0), cap);
            s.pen
                .icon(s.scene, Symbol::ChevronRight, at, s.g(10.0), ink);
        }
        let (value, ink) = match part {
            Part::Uncounted if !shown.done => ("counting…".to_owned(), s.ink(0.4)),
            Part::Uncounted if *size == 0 => ("none".to_owned(), s.ink(0.4)),
            _ => (binary(*size), s.ink(0.6)),
        };
        let end = right - s.g(16.0);
        let (at, small) = (s.at(end, *y), s.g(10.0));
        s.pen.write(s.scene, &value, at, Align::End, small, ink);
        let name = match part {
            Part::Entry { name, .. } => name.as_str(),
            Part::Other => "Other",
            Part::Uncounted => "Not counted",
            Part::Free => "Free",
        };
        let x = s.p0.x + s.g(LINES_X + 10.0);
        let room = end - s.pen.width(&value, small) - s.g(10.0) - x;
        let name = s.pen.fit_in(Family::Sans, name, room, name_size);
        let ink = s.ink(if lit_part == Some(i) { 0.98 } else { 0.85 });
        let at = s.at(x, *y);
        s.pen
            .write(s.scene, &name, at, Align::Start, name_size, ink);
    }
}

/// The slices of `l`, clockwise from twelve, a gap between each two, the
/// one `lit` standing out of the pie, each faded to `dim` of its opacity.
fn pie(s: &mut Sheet, l: &Layout, lit: Option<usize>, dim: impl Fn(usize) -> f32) {
    let center = s.at(s.p0.x + s.g(l.center.0), l.center.1);
    let r = s.g(PIE_R);
    if l.total == 0 {
        s.scene.push(Circle {
            center,
            r,
            color: s.ink(0.06),
        });
        return;
    }
    let gap = s.g(GAP);
    let mut from = -FRAC_PI_2;
    for (i, (part, size, _)) in l.parts.iter().enumerate() {
        let turn = TAU * *size as f32 / l.total as f32;
        let start = from;
        from += turn;
        // Thinner than its gaps, it would show as nothing but a sliver.
        if turn * r <= gap {
            continue;
        }
        let color = color(s, part, dim(i));
        let middle = start + turn / 2.0;
        let (sin, cos) = middle.sin_cos();
        let out = if lit == Some(i) { s.g(LIT_OUT) } else { 0.0 };
        let center = Point::new(center.x + out * cos, center.y + out * sin);
        if turn >= TAU - 1e-4 {
            s.scene.push(Circle { center, r, color });
            continue;
        }
        // Its sides, moved out along its middle, run half a gap from where
        // it meets its neighbours.
        let shift = (gap / 2.0 / (turn / 2.0).sin()).min(SHIFT_MOST * r);
        let pivot = Point::new(center.x + shift * cos, center.y + shift * sin);
        let sweep = Sweep {
            pivot,
            from: start,
            turn,
        };
        s.scene.push(Slice {
            center,
            r,
            sweep,
            color,
        });
    }
}

/// The colour of `part`'s slice and dot, faded in, at `dim` of its opacity.
/// What is no entry is in the text's colour, faint, as it marks no folder.
fn color(s: &Sheet, part: &Part, dim: f32) -> Rgba {
    match part {
        Part::Entry { slot, .. } => Rgba::from_hex(HUES[SLOT_HUES[*slot]], 1.0).faded(dim * s.fade),
        Part::Other => s.ink(0.4 * dim),
        Part::Uncounted => s.ink(0.22 * dim),
        Part::Free => s.ink(0.09 * dim),
    }
}
