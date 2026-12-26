//! The widgets' index, which the Widgets heading in the sidebar opens in
//! the page's room: every widget as a tile, with its icon and where its
//! settings are, those on the bar first, in the bar's order, each with the
//! badge of its part of the bar. A press on a tile opens the widget's part.
//! It holds no setting, so the search finds nothing of it, and it reads
//! nothing but the bar's lists the window keeps anyway.

use super::areas::{AREAS, part_of};
use super::draw::Card;
use super::layout::{Hit, rect};
use super::scroll::{Run, Scroll};
use super::*;
use crate::fonts::Family;
use crate::widgets::{Align, KINDS};

/// The corners of a tile, and of the tile its icon stands on.
const TILE_R: f32 = 10.0;
const ICON_R: f32 = 7.0;

/// A widget's tile in the index, by the widget's name, where it shows.
pub(super) struct Tile {
    pub(super) name: &'static str,
    pub(super) rect: [Point; 2],
}

impl Settings {
    /// Whether the widgets' index shows: opened, and not under what the
    /// search found, which takes the page's room first.
    pub(super) fn indexing(&self) -> bool {
        self.index && !self.searching()
    }

    /// A press on the Widgets heading: the index shows from its top, in
    /// place of the area's parts and of what the search found, without the
    /// sidebar over it, as an area picked does.
    pub(super) fn open_index(&mut self) -> Response {
        if self.indexing() {
            return Response::Nothing;
        }
        self.index = true;
        self.index_scroll = Scroll::default();
        self.clear_search();
        self.drawer = false;
        // The area left, its graphs and previews open as they first did
        // once it shows again.
        self.plots.reset();
        self.previews.reset();
        Response::Redraw
    }

    /// The widgets the index holds, those on the bar first, in the bar's
    /// order, then the others in the order of [`KINDS`]: every widget with
    /// a part of its own, which the spacers have none of.
    pub(super) fn indexed(&self) -> Vec<&'static str> {
        let on_bar = (self.lists.iter().flatten())
            .filter_map(|name| KINDS.iter().find(|k| k.name == name.as_str()));
        let mut names = Vec::new();
        for kind in on_bar.chain(KINDS.iter()) {
            if part_of(kind.name).is_some() && !names.contains(&kind.name) {
                names.push(kind.name);
            }
        }
        names
    }

    /// How many tiles stand in a line across the column of a window
    /// `size` large, and how wide each is.
    fn index_line(&self, size: (f32, f32)) -> (usize, f32) {
        let (x0, x1) = self.column(size);
        let gap = self.m.gap();
        let across = ((x1 - x0 + gap) / (self.m.index_across() + gap)).floor();
        let across = across.max(1.0);
        (across as usize, (x1 - x0 - gap * (across - 1.0)) / across)
    }

    /// How high the index is against the room it shows in, as the rows'
    /// own run is, which it scrolls by.
    pub(super) fn index_run(&self, size: (f32, f32)) -> Run {
        let (across, _) = self.index_line(size);
        let lines = self.indexed().len().div_ceil(across) as f32;
        let [v0, v1] = self.view(size);
        Run {
            height: (lines * (self.m.index_tile() + self.m.gap()) - self.m.gap()).max(0.0),
            view: (v1.y - v0.y).max(0.0),
        }
    }

    /// The tiles in a window `size` large, scrolled as far as the index
    /// is.
    pub(super) fn index_tiles(&self, size: (f32, f32)) -> Vec<Tile> {
        let (across, w) = self.index_line(size);
        let [v0, _] = self.view(size);
        let (h, gap) = (self.m.index_tile(), self.m.gap());
        let top = v0.y - self.scrolled().at.clamp(0.0, self.index_run(size).most());
        (self.indexed().into_iter().enumerate())
            .map(|(i, name)| {
                let x = v0.x + (i % across) as f32 * (w + gap);
                let y = top + (i / across) as f32 * (h + gap);
                Tile {
                    name,
                    rect: rect(x, y, x + w, y + h),
                }
            })
            .collect()
    }

    /// The index in a window `size` large: on each tile the widget's icon,
    /// its title over where its settings are, and for one on the bar, the
    /// badge of its part, as its chip in the bar's editor has it.
    pub(super) fn draw_index(&self, card: &mut Card, size: (f32, f32)) {
        let [v0, v1] = self.view(size);
        let (label, small) = (self.m.label(), self.m.small());
        for tile in self.index_tiles(size) {
            let r @ [a, b] = tile.rect;
            if b.y < v0.y || a.y > v1.y {
                continue;
            }
            let lit = self.lit(Hit::Tile(tile.name));
            card.fill(r, TILE_R, card.ink(if lit { 0.08 } else { 0.035 }));
            let middle = (a.y + b.y) / 2.0;
            let side = (b.y - a.y) - self.m.inset();
            let x = a.x + self.m.inset() / 2.0;
            let icon = rect(x, middle - side / 2.0, x + side, middle + side / 2.0);
            card.fill(icon, ICON_R, card.ink(0.06));
            let kind = KINDS.iter().find(|k| k.name == tile.name);
            if let Some(symbol) = kind.and_then(|k| k.symbol) {
                let at = card.at(x + side / 2.0, middle);
                card.icon(symbol, at, label + 4.0, card.ink(0.8));
            }
            let mut end = b.x - self.m.inset();
            if let Some(k) = self.bar_part(tile.name) {
                self.draw_part_badge(card, k, (end, middle));
                end -= arrange::BADGE.0 + self.m.gap();
            }
            let text = x + side + self.m.gap();
            let line = self.m.about_line();
            let title = crate::widgets::title(tile.name);
            let title = card.pen.fit_in(Family::Sans, title, end - text, label);
            let at = card.at(text, middle - line / 2.0);
            card.write(&title, at, Align::Start, label, card.ink(0.9));
            let place = part_of(tile.name).map(|(area, part)| {
                let area = &AREAS[area];
                search::place(area, &area.parts[part])
            });
            let place = place.unwrap_or_default();
            let place = card.pen.fit_in(Family::Sans, &place, end - text, small);
            let at = card.at(text, middle + line / 2.0);
            card.write(&place, at, Align::Start, small, card.ink(0.45));
        }
    }
}
