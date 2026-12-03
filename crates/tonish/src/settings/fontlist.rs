//! The list of every font family fontconfig has that tonish can draw,
//! which a family's row opens, the font's or a widget's own: the families
//! by name, scrolled by the wheel or by their scrollbar, under a line of
//! text set in the one under the pointer, or else in the one set. A
//! widget's look's list has the shell's family first, which the look takes
//! while its own is blank.

use engine::Scroll as Wheel;
use renderer::{Point, Window};

use super::draw::Card;
use super::layout::{Bar, Hit, Placed, picker_rect, rect};
use super::scroll;
use super::*;
use crate::config::Config;
use crate::fonts::{self, Face, families};
use crate::icons::symbols::Symbol;
use crate::widgets::Align;

/// What the list sets a family's line in.
const SAMPLE: &str = "The quick brown fox jumps over the lazy dog 0123";

/// The family's row of the shell's font, the list's until another row
/// opens it.
const SHELL_ROW: &str = "font.family";

/// Where the families scroll in an open sheet, and how high each line is.
#[derive(Clone, Copy, Debug)]
pub(super) struct List {
    pub(super) rect: [Point; 2],
    pub(super) item: f32,
    /// How many families it holds.
    pub(super) count: usize,
}

impl List {
    /// How far the list scrolls.
    pub(super) fn most(self) -> f32 {
        let [l0, l1] = self.rect;
        (self.count as f32 * self.item - (l1.y - l0.y)).max(0.0)
    }

    /// Family `i`'s line, the list scrolled `top`.
    pub(super) fn item_rect(self, i: usize, top: f32) -> [Point; 2] {
        let [l0, l1] = self.rect;
        let y = l0.y + i as f32 * self.item - top;
        rect(l0.x, y, l1.x, y + self.item - 2.0)
    }

    /// The family at `local` in the window, the list scrolled `top`.
    pub(super) fn item_at(self, (x, y): (f32, f32), top: f32) -> Option<usize> {
        let [l0, l1] = self.rect;
        if !(l0.x..l1.x).contains(&x) || !(l0.y..l1.y).contains(&y) {
            return None;
        }
        let i = ((y - l0.y + top) / self.item) as usize;
        (i < self.count).then_some(i)
    }

    /// The list scrolled from `top` by the wheel or a touchpad: three lines
    /// a notch.
    pub(super) fn scrolled(self, top: f32, by: Wheel) -> f32 {
        let dy = match by {
            Wheel::Steps(n) => n * 3.0 * self.item,
            Wheel::Pixels(dy) => dy,
        };
        (top + dy).clamp(0.0, self.most())
    }

    /// The scrollbar's room, at the list's right, wider than it is drawn,
    /// for a hand to find.
    pub(super) fn bar_rect(self) -> [Point; 2] {
        let [l0, l1] = self.rect;
        rect(l1.x - 10.0, l0.y, l1.x + 6.0, l1.y)
    }

    /// The scrollbar's thumb, scrolled `top`.
    fn thumb(self, top: f32) -> Option<(f32, f32)> {
        let [l0, l1] = self.rect;
        let length = self.count as f32 * self.item;
        scroll::thumb((l0.y, l1.y), l1.y - l0.y, length, top, self.most())
    }

    /// Where the list scrolls for its thumb's middle at `y`.
    pub(super) fn dragged(self, top: f32, y: f32) -> f32 {
        let [l0, l1] = self.rect;
        let Some((a, b)) = self.thumb(top) else {
            return top;
        };
        scroll::dragged((l0.y, l1.y), b - a, y, self.most())
    }
}

impl Settings {
    /// The list in its sheet, in a window `size` large.
    pub(super) fn list(&self, size: (f32, f32)) -> List {
        let [s0, s1] = self.sheet(size);
        List {
            rect: rect(s0.x + 8.0, s0.y + self.m.list_top(), s1.x - 8.0, s1.y - 8.0),
            item: self.m.list_item(),
            count: families().len() + usize::from(self.offers_shell()),
        }
    }

    /// The family's row the list is open for, or was last.
    pub(super) fn font_row(&self) -> &'static str {
        self.font_row.unwrap_or(SHELL_ROW)
    }

    /// Whether the list is a widget's look's, with the shell's family
    /// first. Another family of a widget's, as its terminal's, is never
    /// blank.
    fn offers_shell(&self) -> bool {
        self.font_row().ends_with(".look.font.family")
    }

    /// The family entry `i` of the list sets: blank for the shell's.
    fn entry(&self, i: usize) -> &'static str {
        match (self.offers_shell(), i) {
            (true, 0) => "",
            (true, i) => &families()[i - 1],
            (false, i) => &families()[i],
        }
    }

    /// The family and the weight of the row at `path`, a family's. The
    /// weight is its sibling's, `weight` for `family`, as every font in the
    /// settings names them, so that a family's row needs to know no more. A
    /// widget's blank family and weight of 0 are the shell's.
    fn font_of(path: &str, config: &Config) -> (String, u16) {
        let family = row_of(path).map_or(String::new(), |r| (r.get)(config).text().to_owned());
        let weight = row_of(&path.replace("family", "weight"))
            .map_or(config.font.weight, |r| (r.get)(config).number() as u16);
        let weight = if weight == 0 {
            config.font.weight
        } else {
            weight
        };
        (family, weight)
    }

    /// The family `family` is drawn in, the shell's for blank, and its name
    /// as the list and the row show it.
    fn shown_as<'a>(family: &'a str, config: &'a Config) -> (&'a str, &'a str) {
        if family.is_empty() {
            (&config.font.family, super::areas::SHELLS)
        } else {
            (family, family)
        }
    }

    /// Opens the list for the family's row at `path`, scrolled for the
    /// family set to show in its middle.
    pub(super) fn open_fonts(&mut self, size: (f32, f32), config: &Config, path: &'static str) {
        // Open first, for the sheet to open from the row's button.
        self.font_list = Some(0.0);
        self.font_row = Some(path);
        let list = self.list(size);
        let [l0, l1] = list.rect;
        let (family, _) = Self::font_of(path, config);
        let count = list.count;
        let i = (0..count).position(|i| self.entry(i) == family);
        let top = i.map_or(0.0, |i| {
            i as f32 * list.item - (l1.y - l0.y - list.item) / 2.0
        });
        self.font_list = Some(top.clamp(0.0, list.most()));
    }

    /// A press on `hit` while the list is open: a family sets it, and a
    /// press beside the list closes it.
    pub(super) fn press_fonts(&mut self, hit: Option<Hit>) -> Response {
        match hit {
            Some(Hit::FontItem(i)) => {
                self.font_list = None;
                let family = self.entry(i).to_owned();
                Response::Change(vec![(self.font_row(), Value::Text(family))])
            }
            Some(Hit::Sheet) => Response::Nothing,
            _ => {
                self.font_list = None;
                Response::Redraw
            }
        }
    }

    /// A family's row: a button with the family's name, in it.
    pub(super) fn draw_font_button(&self, card: &mut Card, p: &Placed, config: &Config) {
        let r = picker_rect(p);
        let open = self.font_list.is_some() && self.font_row() == p.row.path;
        let a = if self.lit(Hit::FontButton(p.row.path)) || open {
            0.1
        } else {
            0.06
        };
        card.fill(r, 8.0, card.ink(a));
        let [b0, b1] = r;
        let (family, weight) = Self::font_of(p.row.path, config);
        let (drawn, name) = Self::shown_as(&family, config);
        let pattern = fonts::pattern(drawn, weight);
        let at = card.at(b0.x + 10.0, p.middle);
        let ink = card.ink(0.85);
        let size = self.m.small() + 1.0;
        // Short of the chevron: a family's name, as "JetBrainsMono Nerd
        // Font Propo", is often wider than the button.
        let room = (b1.x - 24.0) - (b0.x + 10.0);
        let name = (card.pen).fit_in(Face::Named(&pattern), name, room, size);
        (card.pen).write_in(
            Face::Named(&pattern),
            card.scene,
            &name,
            at,
            Align::Start,
            size,
            ink,
        );
        let arrow = card.at(b1.x - 12.0, p.middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::ChevronDown, arrow, self.m.small() + 1.0, ink);
    }

    /// The open list, over the part: a line in the family under the
    /// pointer, or else the one set, and the families, the one set marked.
    /// The line's face loads on a thread, and until it has, the line stays
    /// in the family it showed before.
    pub(super) fn draw_fonts(&self, card: &mut Card, size: (f32, f32), top: f32, config: &Config) {
        let s @ [s0, s1] = self.sheet(size);
        let list = self.list(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let title = format!("Font, {} families", families().len());
        let at = card.at(s0.x + 14.0, s0.y + self.m.list_title());
        card.write(&title, at, Align::Start, self.m.small(), card.ink(0.5));
        let (set, weight) = Self::font_of(self.font_row(), config);
        let wanted = match self.hovered {
            Some(Hit::FontItem(i)) => self.entry(i),
            _ => &set,
        };
        let (wanted, _) = Self::shown_as(wanted, config);
        let shown = card.pen.fonts.preview(wanted, weight).map(str::to_owned);
        let window = Window {
            rect: [card.at(s0.x + 14.0, s0.y), card.at(s1.x - 14.0, s1.y)],
            fade: [0.0, 0.0, 24.0, 0.0],
        };
        let before = card.scene.set_window(Some(window));
        if let Some(shown) = shown {
            let at = card.at(s0.x + 14.0, s0.y + self.m.list_name());
            (card.pen).write_in(
                Face::Preview,
                card.scene,
                &shown,
                at,
                Align::Start,
                self.m.name_size(),
                card.ink(0.95),
            );
            let at = card.at(s0.x + 14.0, s0.y + self.m.list_sample());
            (card.pen).write_in(
                Face::Preview,
                card.scene,
                SAMPLE,
                at,
                Align::Start,
                self.m.sample_size(),
                card.ink(0.7),
            );
        }
        card.scene.set_window(before);
        let [l0, l1] = list.rect;
        let window = Window {
            rect: [card.at(l0.x, l0.y), card.at(l1.x, l1.y)],
            fade: [
                0.0,
                top.min(ROWS_FADE),
                0.0,
                (list.most() - top).min(ROWS_FADE),
            ],
        };
        let before = card.scene.set_window(Some(window));
        let first = (top / list.item) as usize;
        let count = ((l1.y - l0.y) / list.item).ceil() as usize + 1;
        for i in (first..list.count).take(count) {
            let family = self.entry(i);
            let r @ [r0, r1] = list.item_rect(i, top);
            let chosen = family == set;
            if self.lit(Hit::FontItem(i)) {
                card.fill(r, 6.0, card.ink(0.07));
            }
            let middle = (r0.y + r1.y) / 2.0;
            if chosen {
                let mark = rect(r0.x + 4.0, middle - 6.0, r0.x + 7.0, middle + 6.0);
                card.fill(mark, 1.5, card.accent(1.0));
            }
            let ink = card.ink(if chosen { 0.95 } else { 0.75 });
            let at = card.at(r0.x + 14.0, middle);
            let (_, name) = Self::shown_as(family, config);
            card.write(name, at, Align::Start, self.m.label(), ink);
        }
        card.scene.set_window(before);
        if let Some((a, b)) = list.thumb(top) {
            let lit = self.lit(Hit::Bar(Bar::Fonts)) || self.bar == Some(Bar::Fonts);
            let x = l1.x - 3.0;
            let alpha = if lit { 0.5 } else { 0.28 };
            card.fill(rect(x - 1.5, a, x + 1.5, b), 1.5, card.ink(alpha));
        }
    }
}
