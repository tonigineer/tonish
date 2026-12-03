//! The editor drawn from its layout: each part under its heading, a widget
//! a row on its icon's tile and a spacer a dimension line, the palette's
//! chips, the marker where what is dragged would go, and what is dragged
//! under the pointer. Lighting is instant, as everywhere in the window:
//! only the marker moves.

use std::f32::consts::{FRAC_PI_2, PI};

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Shape};

use super::super::draw::Card;
use super::layout::Part;
use super::palette::{BADGE, Line, NOTE};
use super::*;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::widgets::Align;

/// The strength of what is dragged where it was taken from.
const LIFTED: f32 = 0.22;
/// The corners of a part's box, of an entry and of a chip.
const PART_R: f32 = 12.0;
const ENTRY_R: f32 = 9.0;
const CHIP_R: f32 = 8.0;

/// A sheet's ground, over the window, as the window's other sheets have,
/// and a ring, since the boxes of the parts and the palette it hangs over
/// are filled almost as it is.
pub(super) fn sheet(card: &mut Card, r: [Point; 2]) {
    card.fill(r, 10.0, card.pen.theme.surface.alpha(card.fade));
    card.fill(r, 10.0, card.ink(0.05));
    card.ring(r, [10.0; 4], 1.0, card.ink(0.1));
}

/// `card` at `alpha` of its strength, for what is drawn faint.
fn faint<'a, 'b>(card: &'a mut Card<'_, 'b>, alpha: f32) -> Card<'a, 'b> {
    Card {
        scene: &mut *card.scene,
        pen: &mut *card.pen,
        p0: card.p0,
        fade: card.fade * alpha,
        m: card.m,
    }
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
    /// The editor in row `p`, with the spacers' width as `config` has it.
    pub(in crate::settings) fn draw_editor(&self, card: &mut Card, p: &Placed, config: &Config) {
        let editor = self.editor(p);
        let moved = self.dragging.as_ref().filter(|d| d.moved());
        let over = moved.and_then(|d| self.drop_at(d));
        let width = spacer_width(config);
        for (k, part) in editor.parts.iter().enumerate() {
            let into = matches!(over, Some(Drop::Part(to, _)) if to == k);
            self.draw_part(card, k, part, into, &width);
        }
        self.draw_palette(card, &editor, over == Some(Drop::Palette));
    }

    /// Part `k`, laid out as `part`, lit while what is dragged is `over`
    /// it: its heading, its entries, and an empty part's slot.
    fn draw_part(&self, card: &mut Card, k: usize, part: &Part, over: bool, width: &str) {
        card.fill(part.r, PART_R, card.ink(if over { 0.06 } else { 0.03 }));
        let edge = if over {
            card.accent(0.55)
        } else {
            card.ink(0.06)
        };
        card.ring(part.r, [PART_R; 4], 1.0, edge);
        self.draw_heading(card, k, part);
        for (i, &r) in part.entries.iter().enumerate() {
            let name = &self.lists[k][i];
            let lifted =
                (self.dragging.as_ref()).is_some_and(|d| d.moved() && d.from == Some((k, i)));
            let card = &mut faint(card, if lifted { LIFTED } else { 1.0 });
            let lit = self.still()
                && (self.lit(Hit::Entry(k, i))
                    || self.lit(Hit::RemoveSpacer(k, i))
                    || self.pointed() == Some(name.as_str()));
            if is_spacer(name) {
                let open = self.spacer_sheet == Some((k, i));
                let crossed = self.lit(Hit::RemoveSpacer(k, i));
                self.draw_spacer(card, r, width, (lit, open, crossed));
            } else {
                self.draw_widget(card, r, name, lit);
            }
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
            draw_handle(card, a.x + 3.0, middle, self.m.handle());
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

    /// A spacer's entry in `r`: two lines with ticks at their outer ends
    /// and its `width` between them, in the accent while it is `lit` or its
    /// sheet is `open`; lit, its handle and the cross that removes it,
    /// `crossed` while the pointer is on that.
    fn draw_spacer(
        &self,
        card: &mut Card,
        r: [Point; 2],
        width: &str,
        (lit, open, crossed): (bool, bool, bool),
    ) {
        let [a, b] = r;
        let middle = (a.y + b.y) / 2.0;
        if lit {
            draw_handle(card, a.x + 3.0, middle, self.m.handle());
        }
        let [c0, c1] = Self::cross(r);
        let (start, end) = (a.x + 3.0 + self.m.handle() + 8.0, c0.x - 8.0);
        let size = self.m.small() - 0.5;
        let w = card.pen.width(width, size);
        let mid = (start + end) / 2.0;
        let (t0, t1) = (mid - w / 2.0 - 8.0, mid + w / 2.0 + 8.0);
        let accent = lit || open;
        let ink = if accent {
            card.accent(1.0)
        } else {
            card.ink(0.28)
        };
        for [x0, x1] in [[start, t0], [t1, end]]
            .into_iter()
            .filter(|[x0, x1]| x1 > x0)
        {
            card.fill(rect(x0, middle - 0.5, x1, middle + 0.5), 0.0, ink);
        }
        for x in [start, end] {
            card.fill(rect(x - 0.5, middle - 4.5, x + 0.5, middle + 4.5), 0.0, ink);
        }
        let text = if accent {
            card.accent(1.0)
        } else {
            card.ink(0.55)
        };
        card.write(width, card.at(mid, middle), Align::Middle, size, text);
        if lit {
            let ink = if crossed {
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
        let lit = self.still() && self.lit(Hit::PaletteSpacer);
        self.draw_source(card, palette.spacer, lit);
        let (top, n) = palette.note;
        let small = self.m.small();
        let lines = wrap(card, NOTE, b.x - a.x - 2.0 * self.m.inset(), small);
        for (i, line) in lines.iter().take(n).enumerate() {
            let at = card.at(x, top + (i as f32 + 0.5) * self.m.about_line());
            card.write_light(line, at, Align::Start, small, card.ink(0.4));
        }
        let across = (a.x + self.m.inset(), b.x - self.m.inset());
        self.draw_lines(card, &palette.lines, across, Hit::Palette);
    }

    /// The palette's `lines` between `x0` and `x1`, in the palette or the
    /// picker, whose chips are hit as `hit` names them.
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
            card.fill(rect(x0, line.top, x1, line.top + 1.0), 0.0, card.ink(0.06));
            let area = &AREAS[line.area];
            let side = small + 3.0;
            let ink = card.ink(0.4);
            card.icon(area.symbol, card.at(x0 + side / 2.0, line.first), side, ink);
            let name = card.pen.fit_in(
                Family::Sans,
                area.name,
                self.m.category() - side - 7.0,
                small,
            );
            let at = card.at(x0 + side + 7.0, line.first);
            card.write(&name, at, Align::Start, small, card.ink(0.55));
            for &(name, r) in &line.chips {
                let up = lifted == Some(name);
                let card = &mut faint(card, if up { LIFTED } else { 1.0 });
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
            let (w, h) = BADGE;
            let end = b.x - 10.0;
            let badge = rect(end - w, middle - h / 2.0, end, middle + h / 2.0);
            card.fill(badge, 4.0, card.accent(0.14));
            let letter = &NAMES[k][..1];
            let at = card.at(end - w / 2.0, middle);
            card.write(letter, at, Align::Middle, small - 1.0, card.accent(1.0));
        }
    }

    /// The Spacer chip in `r`, a source a new spacer is dragged from: ringed
    /// rather than filled, as nothing on the bar.
    fn draw_source(&self, card: &mut Card, r: [Point; 2], lit: bool) {
        let [a, b] = r;
        let middle = (a.y + b.y) / 2.0;
        card.ring(r, [CHIP_R; 4], 1.0, card.ink(if lit { 0.3 } else { 0.15 }));
        let tile = self.m.chip_tile();
        let tx = a.x + 4.0;
        card.fill(
            rect(tx, middle - tile / 2.0, tx + tile, middle + tile / 2.0),
            6.0,
            card.ink(0.06),
        );
        // The dimension line a spacer is drawn as, in small: no icon set
        // draws one, and a symbol of tonish's would need a drawing in each.
        let ink = card.ink(if lit { 0.85 } else { 0.6 });
        let (c, half) = (tx + tile / 2.0, 5.5);
        card.fill(
            rect(c - half, middle - 0.6, c + half, middle + 0.6),
            0.0,
            ink,
        );
        for x in [c - half, c + half] {
            card.fill(rect(x - 0.6, middle - 4.0, x + 0.6, middle + 4.0), 0.0, ink);
        }
        let ink = card.ink(if lit { 0.9 } else { 0.6 });
        let title = crate::widgets::title(SPACER);
        let small = self.m.small();
        card.write(
            title,
            card.at(tx + tile + 7.0, middle),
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
    pub(in crate::settings) fn draw_drag(&self, card: &mut Card, config: &Config) {
        let Some(d) = self.dragging.as_ref().filter(|d| d.moved()) else {
            return;
        };
        let Some(p) = self.editor_row(d.size) else {
            return;
        };
        let editor = self.editor(&p);
        let (w, h, radius) = if d.chip {
            let w = if d.from.is_none() && is_spacer(&d.name) {
                editor.palette.spacer[1].x - editor.palette.spacer[0].x
            } else {
                self.chip_w(&d.name)
            };
            (w, self.m.chip(), CHIP_R)
        } else {
            let Some([a, b]) = d
                .from
                .and_then(|(k, i)| editor.parts[k].entries.get(i).copied())
            else {
                return;
            };
            (b.x - a.x, b.y - a.y, ENTRY_R)
        };
        let (x, y) = (d.now.0 - d.grab.0, d.now.1 - d.grab.1);
        let r = rect(x, y, x + w, y + h);
        card.fill(r, radius, card.pen.theme.surface.alpha(card.fade));
        match (d.chip, is_spacer(&d.name)) {
            (true, true) => self.draw_source(card, r, true),
            (true, false) => self.draw_chip(card, r, &d.name, true),
            (false, true) => {
                card.fill(r, radius, card.ink(0.1));
                self.draw_spacer(card, r, &spacer_width(config), (true, false, false));
            }
            (false, false) => self.draw_widget(card, r, &d.name, true),
        }
        card.ring(r, [radius; 4], 1.5, card.accent(1.0));
        if let Some(m) = self.marker {
            let o = editor.origin;
            self.draw_marker(card, (o.x + m.at[0], o.x + m.at[1]), o.y + m.at[2]);
        }
    }

    /// The open picker, over the window: its heading, Spacer, and every
    /// widget's chip, by area, as the palette has them.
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
        self.draw_source(card, laid.spacer, self.lit(Hit::PickSpacer));
        self.draw_lines(card, &laid.lines, (x, b.x - self.m.inset()), Hit::Pick);
    }
}

/// The spacers' width as `config` has it, as Spacer Width's slider writes
/// it beside the slider.
fn spacer_width(config: &Config) -> String {
    match super::super::widgets::spacer::WIDTH.control {
        Control::Slider(s) => s.show(config.spacer.width),
        _ => format!("{} px", config.spacer.width),
    }
}

/// `text` in lines no wider than `width` at `size`, as a row's words are
/// broken.
fn wrap(card: &mut Card, text: &str, width: f32, size: f32) -> Vec<String> {
    super::super::draw::wrap(card.pen, text, width, size)
}

/// The handle an entry is dragged by, six dots in two columns, `w` wide,
/// from `x` across, its middle at `middle`.
fn draw_handle(card: &mut Card, x: f32, middle: f32, w: f32) {
    let ink = card.ink(0.4);
    for (dx, dy) in [
        (0.29, -5.0),
        (0.71, -5.0),
        (0.29, 0.0),
        (0.71, 0.0),
        (0.29, 5.0),
        (0.71, 5.0),
    ] {
        let center = card.at(x + dx * w, middle + dy);
        card.scene.push(Circle {
            center,
            r: 1.4,
            color: ink,
        });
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
