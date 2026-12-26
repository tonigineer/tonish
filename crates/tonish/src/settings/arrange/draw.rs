//! The editor drawn from its layout: the ruler, each part under its
//! heading, a widget a row on its icon's tile and a spacer a thin line in
//! its kind's colour, the palette's chips, the marker where what is dragged
//! would go, and what is dragged under the pointer. Lighting is instant, as
//! everywhere in the window: only the marker moves.

use std::f32::consts::{FRAC_PI_2, PI};

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, Shape};

use super::super::draw::Card;
use super::super::widgets::spacer::WIDTHS;
use super::layout::{Laid, Part};
use super::palette::{BADGE, CHIP_SEP, COUNT_GAP, Line, NOTE, SpacerLine, UNUSED};
use super::*;
use crate::config::Spacer;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::widgets::{Align, spacer_kind};

/// The strength of what is dragged where it was taken from.
const LIFTED: f32 = 0.22;
/// The corners of a part's box, of an entry, of a row of spacers and of a
/// chip.
const PART_R: f32 = 12.0;
const ENTRY_R: f32 = 9.0;
const ROW_R: f32 = 4.5;
const CHIP_R: f32 = 8.0;
/// A spacer's line: how thick it is, and how far its kind's halo reaches
/// round it while its kind is lit.
pub(super) const LINE: f32 = 3.0;
const HALO: f32 = 2.0;
/// How strongly a spacer's line and number show while another kind is
/// lit, and the other lines of a row while one of them is under the
/// pointer.
const UNLIT: f32 = 0.35;
const BESIDE: f32 = 0.45;
/// How high the ticks at the ends of the Spacers line's mark are.
const BRACKET: f32 = 8.0;

/// A sheet's ground, over the window, as the window's other sheets have,
/// and a ring, since the boxes of the parts and the palette it hangs over
/// are filled almost as it is.
pub(super) fn sheet(card: &mut Card, r: [Point; 2]) {
    card.fill(r, 10.0, card.pen.theme.surface.alpha(card.fade));
    card.fill(r, 10.0, card.ink(0.05));
    card.ring(r, [10.0; 4], 1.0, card.ink(0.1));
}

/// What a part's heading says it holds: its widgets and its spacers, or
/// without `spacers` its widgets alone, for a heading too narrow for both,
/// since the spacers show plainly as lines.
fn count(names: &[String], spacers: bool) -> String {
    let n = names.iter().filter(|n| is_spacer(n)).count();
    let widgets = names.len() - n;
    let some = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    match (widgets, n) {
        (0, 0) => "empty".into(),
        (_, 0) => some(widgets, "widget"),
        _ if !spacers => some(widgets, "widget"),
        _ => format!("{} · {}", some(widgets, "widget"), some(n, "spacer")),
    }
}

impl Settings {
    /// The editor in row `p`.
    pub(in crate::settings) fn draw_editor(&self, card: &mut Card, p: &Placed) {
        let editor = self.editor(p);
        let moved = self.dragging.as_ref().filter(|d| d.moved());
        let over = moved.and_then(|d| self.drop_at(d));
        self.draw_ruler(card, &editor.ruler);
        for (k, part) in editor.parts.iter().enumerate() {
            let into = matches!(over, Some(Drop::Part(to, _)) if to == k);
            self.draw_part(card, k, part, into);
        }
        self.draw_palette(card, &editor, over == Some(Drop::Palette));
    }

    /// Part `k`, laid out as `part`, lit while what is dragged is `over`
    /// it: its heading, its widgets, its rows of spacers, and an empty
    /// part's slot.
    fn draw_part(&self, card: &mut Card, k: usize, part: &Part, over: bool) {
        card.fill(part.r, PART_R, card.ink(if over { 0.06 } else { 0.03 }));
        let edge = if over {
            card.accent(0.55)
        } else {
            card.ink(0.06)
        };
        card.ring(part.r, [PART_R; 4], 1.0, edge);
        self.draw_heading(card, k, part);
        for (i, &r) in part.entries.iter().enumerate() {
            if let Some(laid) = part.spacers[i] {
                if laid.row.0 == i {
                    self.draw_spacers_row(card, k, part, laid.row);
                }
                continue;
            }
            let name = &self.lists[k][i];
            let card = &mut card.faint(if self.lifted(k, i) { LIFTED } else { 1.0 });
            let lit = self.still()
                && (self.lit(Hit::Entry(k, i)) || self.pointed() == Some(name.as_str()));
            self.draw_widget(card, r, name, lit);
        }
        if let Some(r) = part.empty {
            draw_slot(card, r, self.m.small());
        }
    }

    /// A part's heading: the small bar with the part lit, its name, what it
    /// holds, and the + that opens the picker.
    fn draw_heading(&self, card: &mut Card, k: usize, part: &Part) {
        let [g0, g1] = part.glyph;
        let bar = card.pen.theme.surface.alpha(card.fade);
        card.fill(part.glyph, 3.5, bar);
        card.ring(part.glyph, [3.5; 4], 1.0, card.ink(0.22));
        // Each of the three parts a segment, as the parts stand on a
        // horizontal bar, whatever the bar's orientation, since the parts
        // keep their names Left, Center and Right on a vertical one.
        let seg = (g1.x - g0.x - 10.0) / 3.0;
        for i in 0..3 {
            let x = g0.x + 3.0 + i as f32 * (seg + 2.0);
            let r = rect(x, g0.y + 3.0, x + seg, g1.y - 3.0);
            let ink = if i == k {
                card.accent(1.0)
            } else {
                card.ink(0.18)
            };
            card.fill(r, 1.5, ink);
        }
        let label = self.m.label();
        let x = g1.x + 10.0;
        let name = NAMES[k];
        card.write(
            name,
            card.at(x, part.head),
            Align::Start,
            label,
            card.ink(0.92),
        );
        let x = x + card.pen.width(name, label) + 10.0;
        let [a0, a1] = part.add;
        let small = self.m.small();
        let room = a0.x - 8.0 - x;
        let mut said = count(&self.lists[k], true);
        if card.pen.width(&said, small) > room {
            said = count(&self.lists[k], false);
        }
        let said = card.pen.fit_in(Family::Sans, &said, room, small);
        card.write(
            &said,
            card.at(x, part.head),
            Align::Start,
            small,
            card.ink(0.4),
        );
        let lit = (self.still() && self.lit(Hit::Add(k))) || self.adding == Some(k);
        card.fill(part.add, 7.0, card.ink(if lit { 0.11 } else { 0.06 }));
        let ink = if lit {
            card.accent(1.0)
        } else {
            card.ink(0.75)
        };
        let middle = card.at((a0.x + a1.x) / 2.0, (a0.y + a1.y) / 2.0);
        card.icon(Symbol::Plus, middle, 14.0, ink);
    }

    /// A widget's row in `r`: lit, its handle and the arrow to its settings
    /// show; its icon on a tile, and its title, cut where the part is
    /// narrow.
    fn draw_widget(&self, card: &mut Card, r: [Point; 2], name: &str, lit: bool) {
        let [a, b] = r;
        let middle = (a.y + b.y) / 2.0;
        card.fill(r, ENTRY_R, card.ink(if lit { 0.1 } else { 0.06 }));
        if lit {
            draw_handle(card, a.x + 3.0, middle, self.m.handle(), 3);
        }
        let tile = self.m.tile();
        let tx = a.x + 3.0 + self.m.handle() + 9.0;
        let t = rect(tx, middle - tile / 2.0, tx + tile, middle + tile / 2.0);
        card.fill(t, 8.0, card.ink(0.06));
        let kind = (crate::widgets::KINDS.iter()).find(|k| k.name == name);
        if let Some(symbol) = kind.and_then(|k| k.symbol) {
            let center = card.at(tx + tile / 2.0, middle);
            let ink = card.ink(0.8);
            card.icon(symbol, center, 16.0, ink);
        }
        let x = tx + tile + 9.0;
        let arrow = b.x - 8.0 - 7.0;
        let label = self.m.label();
        let title = crate::widgets::title(name);
        let title = card
            .pen
            .fit_in(Family::Sans, title, arrow - 7.0 - 9.0 - x, label);
        card.write(
            &title,
            card.at(x, middle),
            Align::Start,
            label,
            card.ink(0.9),
        );
        if lit {
            let ink = card.ink(0.45);
            card.icon(Symbol::ChevronRight, card.at(arrow, middle), 14.0, ink);
        }
    }

    /// Whether entry `i` of part `k` is dragged, and shows faint where it
    /// was taken from.
    fn lifted(&self, k: usize, i: usize) -> bool {
        (self.dragging.as_ref()).is_some_and(|d| d.moved() && d.from == Some((k, i)))
    }

    /// The row of part `k`'s spacers from entry `first` to `last`: each
    /// spacer's line at its width to scale and its number, in its kind's
    /// colour, at full for the lit kind, with a halo, and faint for the
    /// others. Under the pointer the row lights, with its handle, the other
    /// lines of the row fainter, the spacer's number and width in words
    /// after the row's lines where the room holds them, and for the row's
    /// last spacer the cross that removes it.
    fn draw_spacers_row(
        &self,
        card: &mut Card,
        k: usize,
        part: &Part,
        (first, last): (usize, usize),
    ) {
        let laid = |i: usize| part.spacers[i];
        let Some(end) = laid(last) else {
            return;
        };
        let m = self.m;
        let pad = m.entry_pad();
        let (a, b) = (part.r[0].x + pad, part.r[1].x - pad);
        let middle = end.middle;
        let pointed = (first..=last).find(|&i| {
            self.still() && (self.lit(Hit::Entry(k, i)) || self.lit(Hit::RemoveSpacer(k, i)))
        });
        if pointed.is_some() {
            let h = m.spacer() / 2.0 + 1.0;
            card.fill(rect(a, middle - h, b, middle + h), ROW_R, card.ink(0.05));
            draw_handle(card, a + 3.0, middle, m.handle(), 2);
        }
        let lit = self.lit_kind();
        for i in first..=last {
            let (Some(s), Some(kind)) = (laid(i), spacer_kind(&self.lists[k][i])) else {
                continue;
            };
            let card = &mut card.faint(if self.lifted(k, i) { LIFTED } else { 1.0 });
            let alpha = match (lit, pointed) {
                (Some(lit), _) if lit != kind => UNLIT,
                (None, Some(p)) if p != i => BESIDE,
                _ => 1.0,
            };
            let number = if lit.is_some_and(|l| l != kind) {
                UNLIT
            } else {
                1.0
            };
            draw_kind_number(card, (s.number, middle), kind, number, m.small() - 1.0);
            draw_line(card, s, kind, (alpha, lit == Some(kind)));
        }
        let Some(i) = pointed else {
            return;
        };
        let Some(kind) = spacer_kind(&self.lists[k][i]) else {
            return;
        };
        let [c0, c1] = Self::cross(part.entries[last]);
        let small = m.small();
        let width = self.spacer_widths()[kind];
        let words = format!("{} · {}", kind + 1, in_words(kind, width));
        let x = end.line.1 + 6.0;
        // Up to the cross where it shows, or else the row's end.
        let room = if i == last { c0.x - 4.0 } else { b - 8.0 };
        if x + card.pen.width(&words, small) < room {
            let ink = kind_ink(card, kind, 1.0);
            card.write(&words, card.at(x, middle), Align::Start, small, ink);
        }
        if i == last {
            let ink = if self.lit(Hit::RemoveSpacer(k, i)) {
                card.accent(1.0)
            } else {
                card.ink(0.55)
            };
            let center = card.at((c0.x + c1.x) / 2.0, (c0.y + c1.y) / 2.0);
            card.icon(Symbol::Close, center, 12.0, ink);
        }
    }

    /// The palette of every widget, lit while a widget on the bar is
    /// dragged `over` it, to take it off.
    fn draw_palette(&self, card: &mut Card, editor: &layout::Editor, over: bool) {
        let palette = &editor.palette;
        let r @ [a, b] = palette.r;
        card.fill(r, PART_R, card.ink(if over { 0.06 } else { 0.03 }));
        let edge = if over {
            card.accent(0.55)
        } else {
            card.ink(0.06)
        };
        card.ring(r, [PART_R; 4], 1.0, edge);
        let x = a.x + self.m.inset();
        let label = self.m.label();
        let title = "Add a widget";
        card.write(
            title,
            card.at(x, palette.head),
            Align::Start,
            label,
            card.ink(0.92),
        );
        let (top, n) = palette.note;
        let small = self.m.small();
        let lines = wrap(card, NOTE, b.x - a.x - 2.0 * self.m.inset(), small);
        for (i, line) in lines.iter().take(n).enumerate() {
            let at = card.at(x, top + (i as f32 + 0.5) * self.m.about_line());
            card.write_light(line, at, Align::Start, small, card.ink(0.4));
        }
        let across = (a.x + self.m.inset(), b.x - self.m.inset());
        let hit = Hit::PaletteSpacer;
        self.draw_spacers(card, &palette.spacers, across, hit);
        self.draw_lines(card, &palette.lines, across, Hit::Palette);
    }

    /// A line's rule from `x0` to `x1` at `top`, and its `name` in the
    /// column of the areas' names, its middle at `first`, after the room
    /// its symbol takes, `side` wide.
    fn draw_line_head(
        &self,
        card: &mut Card,
        (x0, x1): (f32, f32),
        (top, first): (f32, f32),
        name: &str,
        side: f32,
    ) {
        let small = self.m.small();
        card.fill(rect(x0, top, x1, top + 1.0), 0.0, card.ink(0.06));
        let name = (card.pen).fit_in(Family::Sans, name, self.m.category() - side - 7.0, small);
        let at = card.at(x0 + side + 7.0, first);
        card.write(&name, at, Align::Start, small, card.ink(0.55));
    }

    /// The spacers' line between `x0` and `x1`, in the palette or the
    /// picker, whose chips are hit as `hit` names them.
    fn draw_spacers(
        &self,
        card: &mut Card,
        spacers: &SpacerLine,
        (x0, x1): (f32, f32),
        hit: impl Fn(usize) -> Hit,
    ) {
        let side = self.m.small() + 3.0;
        let at = (spacers.top, spacers.first);
        self.draw_line_head(card, (x0, x1), at, "Spacers", side);
        let ink = card.ink(0.4);
        draw_bracket(card, (x0 + side / 2.0, spacers.first), (11.0, BRACKET), ink);
        let counts = spacer_counts(&self.lists);
        for (kind, &r) in spacers.chips.iter().enumerate() {
            let pointed = self.still() && self.lit(hit(kind));
            self.draw_source(card, r, (kind, counts[kind]), pointed);
        }
    }

    /// The palette's areas' `lines` between `x0` and `x1`, in the palette
    /// or the picker, whose chips are hit as `hit` names them.
    fn draw_lines(
        &self,
        card: &mut Card,
        lines: &[Line],
        (x0, x1): (f32, f32),
        hit: impl Fn(&'static str) -> Hit,
    ) {
        let small = self.m.small();
        let lifted = self
            .dragging
            .as_ref()
            .filter(|d| d.moved())
            .map(|d| d.name.as_str());
        for line in lines {
            let area = &AREAS[line.area];
            let side = small + 3.0;
            self.draw_line_head(card, (x0, x1), (line.top, line.first), area.name, side);
            let ink = card.ink(0.4);
            card.icon(area.symbol, card.at(x0 + side / 2.0, line.first), side, ink);
            for &(name, r) in &line.chips {
                let up = lifted == Some(name);
                let card = &mut card.faint(if up { LIFTED } else { 1.0 });
                let lit = self.still() && (self.lit(hit(name)) || self.pointed() == Some(name));
                self.draw_chip(card, r, name, lit);
            }
        }
    }

    /// Widget `name`'s chip in `r`: its icon on a tile and its title, and
    /// while it is on the bar, dimmed, with the badge of its part.
    fn draw_chip(&self, card: &mut Card, r: [Point; 2], name: &str, lit: bool) {
        let [a, b] = r;
        let middle = (a.y + b.y) / 2.0;
        let part = list_of(&self.lists, name);
        let on = part.is_some();
        match (on, lit) {
            (false, lit) => card.fill(r, CHIP_R, card.ink(if lit { 0.1 } else { 0.06 })),
            (true, true) => card.fill(r, CHIP_R, card.ink(0.06)),
            (true, false) => card.ring(r, [CHIP_R; 4], 1.0, card.ink(0.08)),
        }
        let dim = on && !lit;
        let tile = self.m.chip_tile();
        let tx = a.x + 4.0;
        card.fill(
            rect(tx, middle - tile / 2.0, tx + tile, middle + tile / 2.0),
            6.0,
            card.ink(0.06),
        );
        let kind = (crate::widgets::KINDS.iter()).find(|k| k.name == name);
        if let Some(symbol) = kind.and_then(|k| k.symbol) {
            let ink = card.ink(if dim { 0.45 } else { 0.8 });
            card.icon(symbol, card.at(tx + tile / 2.0, middle), 13.0, ink);
        }
        let small = self.m.small();
        let ink = card.ink(if dim { 0.55 } else { 0.9 });
        let title = crate::widgets::title(name);
        card.write(
            title,
            card.at(tx + tile + 7.0, middle),
            Align::Start,
            small,
            ink,
        );
        if let Some(k) = part {
            self.draw_part_badge(card, k, (b.x - 10.0, middle));
        }
    }

    /// The badge of part `k` of the bar, by its first letter, which marks
    /// a widget the bar holds there: ending at `end` across, on `middle`.
    pub(in crate::settings) fn draw_part_badge(
        &self,
        card: &mut Card,
        k: usize,
        (end, middle): (f32, f32),
    ) {
        let (w, h) = BADGE;
        let badge = rect(end - w, middle - h / 2.0, end, middle + h / 2.0);
        card.fill(badge, 4.0, card.accent(0.14));
        let letter = &NAMES[k][..1];
        let at = card.at(end - w / 2.0, middle);
        let size = self.m.small() - 1.0;
        card.write(letter, at, Align::Middle, size, card.accent(1.0));
    }

    /// The chip of spacer `kind` in `r`, a source a new spacer of that kind
    /// is dragged from: ringed in its kind's colour rather than filled, as
    /// nothing on the bar, faint but while the pointer is on it or its kind
    /// is lit; its number on a tile tinted with that colour; its width drawn
    /// to scale as the window shows it, in room for the widest; and how
    /// many of it the bar holds, `count`.
    fn draw_source(
        &self,
        card: &mut Card,
        r: [Point; 2],
        (kind, count): (usize, usize),
        pointed: bool,
    ) {
        let [a, b] = r;
        let middle = (a.y + b.y) / 2.0;
        let lit = pointed || self.lit_kind() == Some(kind);
        let edge = kind_ink(card, kind, if lit { 1.0 } else { UNLIT });
        card.ring(r, [CHIP_R; 4], 1.0, edge);
        let (tile, small) = (self.m.chip_tile(), self.m.small());
        let tx = a.x + 4.0;
        let t = rect(tx, middle - tile / 2.0, tx + tile, middle + tile / 2.0);
        card.fill(t, 6.0, kind_ink(card, kind, 0.16));
        let number = (kind + 1).to_string();
        let at = card.at(tx + tile / 2.0, middle);
        card.write(&number, at, Align::Middle, small, kind_ink(card, kind, 1.0));
        let x = tx + tile + CHIP_SEP;
        let w = self.m.to_scale(self.spacer_widths()[kind]);
        let line = rect(x, middle - LINE / 2.0, x + w, middle + LINE / 2.0);
        card.fill(line, LINE / 2.0, kind_ink(card, kind, 1.0));
        let x = x + self.m.to_scale(Spacer::MOST) + COUNT_GAP;
        let ink = card.ink(if count > 0 { 0.6 } else { 0.3 });
        card.write(
            &counted(count),
            card.at(x, middle),
            Align::Start,
            small,
            ink,
        );
    }

    /// The marker from `x0` to `x1` at `y`: a line with a ring at each end.
    fn draw_marker(&self, card: &mut Card, (x0, x1): (f32, f32), y: f32) {
        card.fill(rect(x0, y - 1.0, x1, y + 1.0), 1.0, card.accent(1.0));
        for x in [x0, x1] {
            let center = card.at(x, y);
            let ground = card.pen.theme.surface.alpha(card.fade);
            card.scene.push(Circle {
                center,
                r: 4.0,
                color: ground,
            });
            let ring = Circle {
                center,
                r: 4.0,
                color: card.accent(1.0),
            };
            card.scene.push(ring.outline(2.0, card.accent(1.0)));
        }
    }

    /// What is dragged, under the pointer, over everything else: the entry
    /// or the chip as drawn, ringed in the accent, where the pointer took
    /// it; and over it the marker of where it would go, which it would
    /// hide, held as it is over that gap.
    pub(in crate::settings) fn draw_drag(&self, card: &mut Card) {
        let Some(d) = self.dragging.as_ref().filter(|d| d.moved()) else {
            return;
        };
        let Some(p) = self.editor_row(d.size) else {
            return;
        };
        let editor = self.editor(&p);
        let kind = spacer_kind(&d.name);
        let (w, h, radius) = if d.chip {
            let w = match kind {
                Some(_) if d.from.is_none() => self.source_w(),
                _ => self.chip_w(&d.name),
            };
            (w, self.m.chip(), CHIP_R)
        } else {
            let Some((part, [a, b])) = (d.from)
                .and_then(|(k, i)| Some((&editor.parts[k], *editor.parts[k].entries.get(i)?)))
            else {
                return;
            };
            match kind {
                // A row of its own, the part's width, whichever stretch of
                // its row it was taken from.
                Some(_) => {
                    let w = part.r[1].x - part.r[0].x - 2.0 * self.m.entry_pad();
                    (w, b.y - a.y, ROW_R)
                }
                None => (b.x - a.x, b.y - a.y, ENTRY_R),
            }
        };
        let (x, y) = (d.now.0 - d.grab.0, d.now.1 - d.grab.1);
        let r = rect(x, y, x + w, y + h);
        card.fill(r, radius, card.pen.theme.surface.alpha(card.fade));
        match (d.chip, kind) {
            (true, Some(kind)) => {
                let count = spacer_counts(&self.lists)[kind];
                self.draw_source(card, r, (kind, count), true);
            }
            (true, None) => self.draw_chip(card, r, &d.name, true),
            (false, Some(kind)) => {
                card.fill(r, radius, card.ink(0.1));
                let [a, b] = r;
                let middle = (a.y + b.y) / 2.0;
                draw_handle(card, a.x + 3.0, middle, self.m.handle(), 2);
                let (number, start) = self.columns(a.x);
                let length = self.m.to_scale(self.spacer_widths()[kind]);
                let laid = Laid {
                    line: (start, start + length),
                    middle,
                    number,
                    row: (0, 0),
                };
                draw_kind_number(card, (number, middle), kind, 1.0, self.m.small() - 1.0);
                draw_line(card, laid, kind, (1.0, false));
            }
            (false, None) => self.draw_widget(card, r, &d.name, true),
        }
        card.ring(r, [radius; 4], 1.5, card.accent(1.0));
        if let Some(m) = self.marker {
            let o = editor.origin;
            self.draw_marker(card, (o.x + m.at[0], o.x + m.at[1]), o.y + m.at[2]);
        }
    }

    /// The open picker, over the window: its heading, the spacers' chips,
    /// and every widget's chip, by area, as the palette has them.
    pub(in crate::settings) fn draw_adding(&self, card: &mut Card, size: (f32, f32)) {
        let (Some(k), Some(s)) = (self.adding, self.adding_rect(size)) else {
            return;
        };
        let laid = self.laid_adding(s);
        sheet(card, s);
        let [a, b] = s;
        let x = a.x + self.m.inset();
        let title = format!("Add to {}", NAMES[k]);
        let label = self.m.label();
        card.write(
            &title,
            card.at(x, laid.head),
            Align::Start,
            label,
            card.ink(0.92),
        );
        let across = (x, b.x - self.m.inset());
        self.draw_spacers(card, &laid.spacers, across, Hit::PickSpacer);
        self.draw_lines(card, &laid.lines, across, Hit::Pick);
    }
}

/// A `width` of spacer `kind`'s in words, as its slider writes it beside
/// the slider, such as `16 px`.
pub(super) fn in_words(kind: usize, width: f32) -> String {
    match WIDTHS[kind].control {
        Control::Slider(s) => s.show(width),
        _ => format!("{width} px"),
    }
}

/// How many spacers of a kind the bar holds, in words: `×9`, or
/// [`UNUSED`] for none.
pub(super) fn counted(n: usize) -> String {
    if n == 0 {
        UNUSED.to_owned()
    } else {
        format!("×{n}")
    }
}

/// Spacer `kind`'s colour, at `alpha`: Spacer 1 the accent, Spacer 2 the
/// second accent and Spacer 3 the alert colour, of the window's own theme,
/// with the user's overrides. A kind keeps its colour by its number, so
/// that the ruler, the legend, the parts and the chips agree on a kind
/// before its spacers are numbered by width too.
pub(super) fn kind_ink(card: &Card, kind: usize, alpha: f32) -> Rgba {
    let theme = &card.pen.theme;
    let colour = [theme.primary, theme.secondary, theme.alert][kind];
    colour.alpha(alpha * card.fade)
}

/// Spacer `kind`'s number, from 1, its middle at `(x, middle)`, in its
/// kind's colour at `alpha`, at text `size`.
fn draw_kind_number(card: &mut Card, (x, middle): (f32, f32), kind: usize, alpha: f32, size: f32) {
    let number = (kind + 1).to_string();
    let ink = kind_ink(card, kind, alpha);
    card.write(&number, card.at(x, middle), Align::Middle, size, ink);
}

/// Spacer `kind`'s line as laid out as `s`, in its kind's colour at
/// `alpha`, with a halo round it where its kind is `lit`.
fn draw_line(card: &mut Card, s: Laid, kind: usize, (alpha, lit): (f32, bool)) {
    let ((x0, x1), middle) = (s.line, s.middle);
    if lit {
        let h = LINE / 2.0 + HALO;
        let halo = rect(x0 - HALO, middle - h, x1 + HALO, middle + h);
        card.fill(halo, h, kind_ink(card, kind, 0.18));
    }
    let r = rect(x0, middle - LINE / 2.0, x1, middle + LINE / 2.0);
    card.fill(r, LINE / 2.0, kind_ink(card, kind, alpha));
}

/// A dimension line `w` long, its ticks `tick` high, its middle at
/// `(c, middle)`, which marks the Spacers line as an area's symbol marks
/// its line: no icon set draws one, and a symbol of tonish's would need a
/// drawing in each.
fn draw_bracket(card: &mut Card, (c, middle): (f32, f32), (w, tick): (f32, f32), ink: Rgba) {
    let (x0, x1) = (c - w / 2.0, c + w / 2.0);
    card.fill(rect(x0, middle - 0.5, x1, middle + 0.5), 0.0, ink);
    for x in [x0, x1] {
        let r = rect(x - 0.5, middle - tick / 2.0, x + 0.5, middle + tick / 2.0);
        card.fill(r, 0.0, ink);
    }
}

/// `text` in lines no wider than `width` at `size`, as a row's words are
/// broken.
fn wrap(card: &mut Card, text: &str, width: f32, size: f32) -> Vec<String> {
    super::super::draw::wrap(card.pen, text, width, size)
}

/// The handle an entry is dragged by, dots in two columns, `w` wide, from
/// `x` across, in `rows` rows round `middle`: a widget's three, and the two
/// of a row of spacers, closer and smaller for its thin row.
fn draw_handle(card: &mut Card, x: f32, middle: f32, w: f32, rows: usize) {
    let ink = card.ink(0.4);
    let (apart, r) = if rows > 2 { (5.0, 1.4) } else { (4.4, 1.1) };
    for row in 0..rows {
        let dy = (row as f32 - (rows - 1) as f32 / 2.0) * apart;
        for dx in [0.29, 0.71] {
            let center = card.at(x + dx * w, middle + dy);
            card.scene.push(Circle {
                center,
                r,
                color: ink,
            });
        }
    }
}

/// An empty part's slot in `r`: a dashed box, its dashes short rectangles
/// along its sides and quarter arcs at its corners, round "Drop a widget
/// here" with a +, at text `size`.
fn draw_slot(card: &mut Card, r: [Point; 2], size: f32) {
    let [a, b] = r;
    let ink = card.ink(0.2);
    let radius = ENTRY_R;
    let (dash, gap) = (4.0, 3.0);
    // Dashes along a side from `from` to `to`, with no dash cut short.
    let along = |from: f32, to: f32, line: &mut dyn FnMut(f32, f32)| {
        let room = to - from;
        let n = ((room + gap) / (dash + gap)).floor().max(1.0);
        let spare = room - (n * dash + (n - 1.0) * gap);
        let mut x = from + spare / 2.0;
        for _ in 0..n as usize {
            line(x, x + dash);
            x += dash + gap;
        }
    };
    let mut dashes = Vec::new();
    along(a.x + radius, b.x - radius, &mut |x0, x1| {
        dashes.push(rect(x0, a.y, x1, a.y + 1.0));
        dashes.push(rect(x0, b.y - 1.0, x1, b.y));
    });
    along(a.y + radius, b.y - radius, &mut |y0, y1| {
        dashes.push(rect(a.x, y0, a.x + 1.0, y1));
        dashes.push(rect(b.x - 1.0, y0, b.x, y1));
    });
    for d in dashes {
        card.fill(d, 0.0, ink);
    }
    let d = 2.0 * radius;
    let corners = [
        (a.x, a.y, PI),
        (b.x - d, a.y, 1.5 * PI),
        (b.x - d, b.y - d, 0.0),
        (a.x, b.y - d, FRAC_PI_2),
    ];
    for (x, y, from) in corners {
        let (p0, p1) = (card.at(x + 0.5, y + 0.5), card.at(x + d - 0.5, y + d - 0.5));
        let pivot = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        let sweep = Sweep {
            pivot,
            from,
            turn: FRAC_PI_2,
        };
        card.scene.push(Arc::new([p0, p1], 1.0, sweep, ink));
    }
    let middle = (a.y + b.y) / 2.0;
    let text = "Drop a widget here";
    let w = card.pen.width(text, size);
    let c = (a.x + b.x) / 2.0;
    let ink = card.ink(0.35);
    card.icon(Symbol::Plus, card.at(c - w / 2.0 - 6.0, middle), 12.0, ink);
    card.write(text, card.at(c + 7.0, middle), Align::Middle, size, ink);
}
