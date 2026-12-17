//! The ruler of the spacers' widths over the bar's parts: a track from 0
//! to 40 pixels with a flag for each kind of spacer where its width is,
//! numbered and in the kind's colour, and beside the track, where there is
//! room, a legend of the kinds. A flag is dragged as a slider's handle is,
//! and sets its kind's width where it is let go, so that the bar is built
//! once rather than at every pixel. It stops at its neighbours, so that
//! Spacer 1 is never wider than Spacer 2, nor 2 than 3, and a drag never
//! renumbers a spacer. Kinds out of order, as a file or the search's
//! sliders may leave them, are numbered by width at the first press on a
//! flag, once.

use std::cmp::Ordering;

use super::super::draw::Card;
use super::super::widgets::spacer::WIDTHS;
use super::draw::{LINE, counted, in_words, kind_ink};
use super::palette::{CATEGORY_GAP, UNUSED};
use super::*;
use crate::config::Spacer;
use crate::widgets::{Align, sort_spacers};

/// The rows of the spacers' widths, which the ruler sets, and their part
/// leaves out: the search and the command line still find them.
pub(in crate::settings) const ROWS: [&str; 3] = [WIDTHS[0].path, WIDTHS[1].path, WIDTHS[2].path];

/// Under a flag, its stem down to the track; how far the held flag rises
/// over its stem; the room between the track's end and the legend; and how
/// far round a flag a press still takes it.
const STEM: f32 = 8.0;
const LIFT: f32 = 8.0;
const LEGEND_GAP: f32 = 26.0;
const GRASP: f32 = 3.0;

/// The ruler as laid out: its box; the track's start and end across, and
/// its line down; and each kind's stem along the track and its flag's box.
pub(in crate::settings) struct Ruler {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) track: (f32, f32),
    pub(in crate::settings) line: f32,
    pub(in crate::settings) stems: [f32; 3],
    pub(in crate::settings) flags: [[Point; 2]; 3],
}

impl Ruler {
    /// How far along the track a pixel of width takes a flag.
    fn step(&self) -> f32 {
        (self.track.1 - self.track.0) / Spacer::MOST
    }

    /// The kind whose flag is at `local`, its stem with it: the nearest,
    /// where flags stand side by side.
    pub(in crate::settings) fn at(&self, local: (f32, f32)) -> Option<usize> {
        let distance = |k: usize| {
            let [a, b] = self.flags[k];
            ((a.x + b.x) / 2.0 - local.0).abs()
        };
        (0..3)
            .filter(|&k| {
                let [a, b] = self.flags[k];
                let flag = rect(a.x - GRASP, a.y - GRASP, b.x + GRASP, b.y + GRASP);
                let stem = self.stems[k];
                let stem = rect(stem - GRASP, b.y, stem + GRASP, self.line + GRASP);
                contains(flag, local) || contains(stem, local)
            })
            .min_by(|&p, &q| distance(p).total_cmp(&distance(q)))
    }
}

/// A flag while it is held: the kind it holds, and the width under the
/// pointer; where across the pointer pressed it and the width it had then,
/// which the drag counts from, so that a press off a flag's middle moves
/// nothing; and where two or more kinds were as wide, the first and the
/// last of them, of which a drag to the left takes the first and one to
/// the right the last.
#[derive(Clone, Copy, Debug)]
pub(in crate::settings) struct Held {
    kind: usize,
    width: f32,
    from: (f32, f32),
    stack: Option<(usize, usize)>,
}

/// Where each flag stands across, by its left side, `f` wide, over its
/// stem at `stems`: flags that would overlap side by side, flush, the
/// lower number first, centred on their stems' middle; and the `held` one
/// over its own stem, its neighbours moved aside on their own sides, as
/// far as they must.
fn lefts(stems: [f32; 3], held: Option<usize>, f: f32) -> [f32; 3] {
    let mut free: Vec<usize> = (0..3).filter(|&k| Some(k) != held).collect();
    free.sort_by(|&p, &q| stems[p].total_cmp(&stems[q]).then(p.cmp(&q)));
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for k in free {
        match groups.last_mut() {
            Some(g) if g.last().is_some_and(|&l| stems[k] - stems[l] < f) => g.push(k),
            _ => groups.push(vec![k]),
        }
    }
    let mut left = [0.0; 3];
    for g in &groups {
        let middle = g.iter().map(|&k| stems[k]).sum::<f32>() / g.len() as f32;
        let start = middle - g.len() as f32 * f / 2.0;
        for (j, &k) in g.iter().enumerate() {
            left[k] = start + j as f32 * f;
        }
    }
    // A held flag's kinds are in order by width, as the press leaves them,
    // so that its neighbours by number are its neighbours on the track.
    if let Some(h) = held {
        left[h] = stems[h] - f / 2.0;
        for k in h + 1..3 {
            left[k] = left[k].max(left[k - 1] + f);
        }
        for k in (0..h).rev() {
            left[k] = left[k].min(left[k + 1] - f);
        }
    }
    left
}

impl Settings {
    /// The spacers' widths as the window shows them: as the settings were
    /// last taken, with the held flag's width for its kind's, which the
    /// settings get only once it is let go.
    pub(in crate::settings) fn spacer_widths(&self) -> [f32; 3] {
        let mut widths = self.spacers;
        if let Some(held) = self.flag_held {
            widths[held.kind] = held.width;
        }
        widths
    }

    /// The kind of spacer that lights on the ruler, on the parts and in the
    /// palette: the held flag's, or else the one under the pointer, or else
    /// the one a click on a spacer or a press on a flag lit.
    pub(in crate::settings) fn lit_kind(&self) -> Option<usize> {
        match (self.flag_held, self.hovered) {
            (Some(held), _) => Some(held.kind),
            (None, Some(Hit::Ruler(kind))) => Some(kind),
            _ => self.spacer_lit,
        }
    }

    /// The ruler from `x0` to `x1`, from `top` down: its name's column,
    /// then the track, as long as [`Metrics::ruler_track`] or the room
    /// left, whichever is shorter, a flag at each kind's width.
    pub(super) fn ruler_in(&self, (x0, x1): (f32, f32), top: f32) -> Ruler {
        let m = self.m;
        let f = m.flag();
        let start = x0 + m.category() + CATEGORY_GAP;
        let length = m.ruler_track().min(x1 - f / 2.0 - start).max(0.0);
        let line = top + m.ruler_line();
        let step = length / Spacer::MOST;
        let stems = self.spacer_widths().map(|w| start + w * step);
        let held = self.flag_held.map(|h| h.kind);
        let lefts = lefts(stems, held, f);
        let flags = std::array::from_fn(|k| {
            let lift = if held == Some(k) { LIFT } else { 0.0 };
            let foot = line - STEM - lift;
            rect(lefts[k], foot - f, lefts[k] + f, foot)
        });
        Ruler {
            r: rect(x0, top, x1, top + m.ruler()),
            track: (start, start + length),
            line,
            stems,
            flags,
        }
    }

    // ── Holding a flag ───────────────────────────────────────────────────────

    /// A press at `local` on the flag of spacer `kind`: it is held, and its
    /// kind lit. Kinds out of order are numbered by width first, here at
    /// once and in one change of the bar's lists and the three widths, so
    /// that every spacer keeps its width on the bar; the flag is then held
    /// under its kind's new number.
    pub(in crate::settings) fn press_flag(&mut self, kind: usize, local: (f32, f32)) -> Response {
        let (kind, response) = match sort_spacers(&self.lists, self.spacers) {
            Some(sorted) => {
                let mut change = list_changes(sorted.lists.clone());
                change.extend(
                    (WIDTHS.iter().zip(sorted.widths))
                        .map(|(row, width)| (row.path, Value::Number(width))),
                );
                self.lists = sorted.lists;
                self.spacers = sorted.widths;
                // The pointer stays on the flag it pressed, under its new
                // number, until it next moves.
                if let Some(Hit::Ruler(k)) = self.hovered {
                    self.hovered = Some(Hit::Ruler(sorted.renumbered[k]));
                }
                (sorted.renumbered[kind], Response::Change(change))
            }
            None => (kind, Response::Redraw),
        };
        let width = self.spacers[kind];
        let same: Vec<usize> = (0..3).filter(|&k| self.spacers[k] == width).collect();
        let stack = match (same.first(), same.last()) {
            (Some(&first), Some(&last)) if first != last => Some((first, last)),
            _ => None,
        };
        self.flag_held = Some(Held {
            kind,
            width,
            from: (local.0, width),
            stack,
        });
        self.spacer_lit = Some(kind);
        response
    }

    /// The pointer at `local` in a window `size` large while a flag is
    /// held: its width moves by as many pixels as the pointer has moved
    /// steps since the press, within its neighbours' widths, so that it
    /// stops at them and may meet them. Returns whether it moved.
    pub(in crate::settings) fn drag_flag(&mut self, local: (f32, f32), size: (f32, f32)) -> bool {
        let Some(step) = (self.editor_row(size)).map(|p| self.editor(&p).ruler.step()) else {
            return false;
        };
        let spacers = self.spacers;
        let Some(held) = &mut self.flag_held else {
            return false;
        };
        if step <= 0.0 {
            return false;
        }
        let (x, at) = held.from;
        let width = (at + (local.0 - x) / step).round();
        let was = (held.kind, held.width);
        if let Some((first, last)) = held.stack {
            match width.total_cmp(&at) {
                Ordering::Less => held.kind = first,
                Ordering::Greater => held.kind = last,
                Ordering::Equal => {}
            }
        }
        let kind = held.kind;
        let low = kind.checked_sub(1).map_or(1.0, |k| spacers[k]);
        let high = spacers.get(kind + 1).copied().unwrap_or(Spacer::MOST);
        held.width = width.clamp(low, high.max(low));
        (held.kind, held.width) != was
    }

    /// The button went up while a flag was held: its kind's width is set
    /// where it was let go, as a slider's setting is. None while no flag
    /// is held.
    pub(in crate::settings) fn release_flag(&mut self, config: &Config) -> Option<Response> {
        let held = self.flag_held.take()?;
        // Of flags pressed together, the one the drag took stays lit.
        self.spacer_lit = Some(held.kind);
        if held.width == self.spacers[held.kind] {
            return Some(Response::Redraw);
        }
        // Kept here as well, as the lists are, until the window's next draw
        // reads the settings again.
        self.spacers[held.kind] = held.width;
        let row = &WIDTHS[held.kind];
        Some(Response::Change(change::of(
            row,
            Value::Number(held.width),
            config,
        )))
    }

    // ── Drawing ──────────────────────────────────────────────────────────────

    /// The ruler laid out as `ruler`: its name and whether the kinds are in
    /// order, the track, the flags, and the legend where it has room.
    pub(super) fn draw_ruler(&self, card: &mut Card, ruler: &Ruler) {
        let m = self.m;
        let [a, _] = ruler.r;
        let widths = self.spacer_widths();
        let (label, small) = (m.label(), m.small());
        let at = card.at(a.x, a.y + m.ruler_name());
        card.write("Spacers", at, Align::Start, label, card.ink(0.92));
        let said = a.y + m.ruler_said();
        if widths.is_sorted() {
            let at = card.at(a.x, said);
            card.write_light("narrowest first", at, Align::Start, small, card.ink(0.4));
        } else {
            // Stronger than a note, so that it is read before the press
            // that renames the spacers.
            for (i, words) in ["out of order", "a press sorts them"].iter().enumerate() {
                let at = card.at(a.x, said + i as f32 * m.legend_line());
                card.write(words, at, Align::Start, small, card.ink(0.75));
            }
        }
        self.draw_track(card, ruler);
        self.draw_flags(card, ruler, widths);
        self.draw_legend(card, ruler, widths);
    }

    /// The track's line, a tick at every pixel of width, larger at every
    /// fifth and tenth, and every tenth's number under it.
    fn draw_track(&self, card: &mut Card, ruler: &Ruler) {
        let ((x0, x1), line) = (ruler.track, ruler.line);
        card.fill(rect(x0, line - 0.5, x1, line + 0.5), 0.0, card.ink(0.25));
        let size = self.m.small() - 1.5;
        for px in 0..=Spacer::MOST as u32 {
            let x = x0 + px as f32 * ruler.step();
            let (h, alpha) = match px {
                p if p % 10 == 0 => (6.0, 0.4),
                p if p % 5 == 0 => (4.0, 0.24),
                _ => (2.0, 0.13),
            };
            card.fill(rect(x - 0.5, line, x + 0.5, line + h), 0.0, card.ink(alpha));
            if px % 10 == 0 {
                let at = card.at(x, line + self.m.label());
                card.write(&px.to_string(), at, Align::Middle, size, card.ink(0.42));
            }
        }
    }

    /// Each kind's flag on its stem, numbered, the lit kind's over its
    /// neighbours and the held one over all, raised, with a shadow and its
    /// width in words beside it, as `widths` has them.
    fn draw_flags(&self, card: &mut Card, ruler: &Ruler, widths: [f32; 3]) {
        let held = self.flag_held.map(|h| h.kind);
        let lit = self.lit_kind();
        let mut order = [0, 1, 2];
        order.sort_by_key(|&k| (Some(k) == held, Some(k) == lit));
        for k in order {
            let [p, q] = ruler.flags[k];
            let stem = ruler.stems[k];
            let ink = kind_ink(card, k, 1.0);
            card.fill(rect(stem - 0.5, q.y, stem + 0.5, ruler.line), 0.0, ink);
            // A flag beside its stem, in a group of flags, reaches it by
            // a bar under it.
            let middle = (p.x + q.x) / 2.0;
            if (middle - stem).abs() > 0.5 {
                let (from, to) = (middle.min(stem), middle.max(stem));
                card.fill(rect(from - 0.5, q.y - 0.5, to + 0.5, q.y + 0.5), 0.0, ink);
            }
            if held == Some(k) {
                let shadow = card.pen.theme.shadow.alpha(0.4 * card.fade);
                card.fill(
                    rect(p.x - 1.0, p.y + 1.5, q.x + 1.0, q.y + 3.5),
                    4.5,
                    shadow,
                );
            }
            card.fill(rect(p.x + 0.5, p.y, q.x - 0.5, q.y), 4.0, ink);
            let on = card.pen.theme.surface.alpha(card.fade);
            let at = card.at(middle, (p.y + q.y) / 2.0);
            let number = (k + 1).to_string();
            card.write(&number, at, Align::Middle, self.m.small() - 2.0, on);
            let pointed = held.is_none() && self.lit(Hit::Ruler(k));
            if held == Some(k) || pointed || self.spacer_lit == Some(k) {
                let r = rect(p.x - 1.5, p.y - 2.0, q.x + 1.5, q.y + 2.0);
                card.ring(r, [5.5; 4], 1.2, kind_ink(card, k, 0.6));
            }
            if held == Some(k) {
                self.draw_held_width(card, ruler, k, widths[k]);
            }
        }
    }

    /// The held flag's `width` in words beside it: after it, or before it
    /// where a neighbour's flag or the ruler's end stands in the way.
    fn draw_held_width(&self, card: &mut Card, ruler: &Ruler, kind: usize, width: f32) {
        let small = self.m.small();
        let words = in_words(kind, width);
        let w = card.pen.width(&words, small);
        let [p, q] = ruler.flags[kind];
        let (from, to) = (q.x + 6.0, q.x + 6.0 + w + 4.0);
        let after = to <= ruler.r[1].x
            && (0..3).filter(|&o| o != kind).all(|o| {
                let [a, b] = ruler.flags[o];
                b.x <= from || a.x >= to
            });
        let y = (p.y + q.y) / 2.0;
        let (at, align) = if after {
            (card.at(from, y), Align::Start)
        } else {
            (card.at(p.x - 6.0, y), Align::End)
        };
        card.write(&words, at, align, small, card.ink(0.92));
    }

    /// The legend beside a track at its full length, where the room holds
    /// it: a line for each kind, by number, with its width in words, how
    /// many the bar holds and its width drawn to scale, as `widths` has
    /// them.
    fn draw_legend(&self, card: &mut Card, ruler: &Ruler, widths: [f32; 3]) {
        let m = self.m;
        // Within half a pixel, since the track's ends, a start and a start
        // plus its length, give back its length a little short.
        if ruler.track.1 - ruler.track.0 < m.ruler_track() - 0.5 {
            return;
        }
        let small = m.small();
        let square = m.legend_line() * 0.75;
        let x = ruler.track.1 + LEGEND_GAP;
        let said = x + square + 6.0;
        let count = said + card.pen.width(&in_words(0, Spacer::MOST), small) + 10.0;
        let line = count + card.pen.width(UNUSED, small) + 12.0;
        if line + m.to_scale(Spacer::MOST) > ruler.r[1].x {
            return;
        }
        let counts = spacer_counts(&self.lists);
        let lit = self.lit_kind();
        let on = card.pen.theme.surface.alpha(card.fade);
        for (k, &width) in widths.iter().enumerate() {
            let y = ruler.r[0].y + m.legend_top() + k as f32 * m.legend_line();
            let r = rect(x, y - square / 2.0, x + square, y + square / 2.0);
            card.fill(r, 3.5, kind_ink(card, k, 1.0));
            let number = (k + 1).to_string();
            let at = card.at(x + square / 2.0, y);
            card.write(&number, at, Align::Middle, small - 2.5, on);
            let at = card.at(said, y);
            card.write(&in_words(k, width), at, Align::Start, small, card.ink(0.85));
            let ink = card.ink(if counts[k] > 0 { 0.55 } else { 0.3 });
            card.write(
                &counted(counts[k]),
                card.at(count, y),
                Align::Start,
                small,
                ink,
            );
            let alpha = if lit.is_some_and(|l| l != k) {
                0.35
            } else {
                1.0
            };
            let r = rect(
                line,
                y - LINE / 2.0,
                line + m.to_scale(width),
                y + LINE / 2.0,
            );
            card.fill(r, LINE / 2.0, kind_ink(card, k, alpha));
        }
    }
}
