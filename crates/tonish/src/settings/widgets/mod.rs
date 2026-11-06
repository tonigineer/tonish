//! The widgets of the bar's three parts on the Bar page: each part's
//! section shows its widgets as chips in a row. A click on a chip shows the
//! widget's settings below the chips, and another hides them; filling the
//! monitor, a chip can be dragged along its part, or into another, which
//! sets the parts as they then are.
//!
//! Each widget's settings are in a module of its own here.

pub(super) mod clock;
mod launcher;
mod net;
mod stats;
mod switch;

use renderer::{Point, RoundedRect};

use super::draw::Card;
use super::layout::{Hit, Placed, rect};
use super::pages::{Control, PAGES, Row};
use super::*;
use crate::widgets::Align;
use crate::widgets::title as widget_name;

/// Widget `name`'s settings, which a click on its chip shows.
pub(super) fn widget_rows(name: &str) -> &'static [Row] {
    match name {
        "clock" => clock::ROWS,
        "switch" => switch::ROWS,
        "net" => net::ROWS,
        "system" => stats::SYSTEM,
        "gpu" => stats::GPU,
        "launcher" => launcher::ROWS,
        _ => &[],
    }
}

/// Every widget's settings.
pub(super) fn all_rows() -> impl Iterator<Item = &'static Row> {
    (crate::widgets::KINDS.iter()).flat_map(|k| widget_rows(k.name))
}

/// A chip while it is dragged: the widget, where it was taken from, as a
/// part and a place in it, and where the pointer took it and is now, on
/// the card.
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
    /// it, which shows its settings as a click does.
    fn moved(&self) -> bool {
        let (dx, dy) = (self.now.0 - self.start.0, self.now.1 - self.start.1);
        dx.hypot(dy) > 4.0
    }
}

/// The setting each part of the bar is.
const PARTS: [&str; 3] = ["widgets.left", "widgets.center", "widgets.right"];

impl Settings {
    /// The part of the bar section `tab` of the page lists, if it is one
    /// of them.
    pub(super) fn part_of(&self, tab: usize) -> Option<usize> {
        let tab = PAGES[self.page].tabs.get(tab)?;
        (tab.groups.iter().flat_map(|g| g.rows)).find_map(|r| match r.control {
            Control::Widgets(part) => Some(part),
            _ => None,
        })
    }

    /// The widgets in each part of the bar as `config` has them, and the
    /// rest, on no part.
    pub(super) fn take_parts(&mut self, config: &Config) {
        let w = &config.widgets;
        let off = (crate::widgets::KINDS.map(|k| k.name).into_iter())
            .filter(|n| !w.parts().iter().any(|p| p.iter().any(|m| m == n)))
            .map(String::from)
            .collect();
        self.parts = [w.left.clone(), w.center.clone(), w.right.clone(), off];
    }

    /// The settings of the widget shown in section `tab`, by its name: the
    /// one clicked, where this section's part holds it.
    pub(super) fn widget_group(&self, tab: usize) -> Option<(&'static str, &'static [Row])> {
        let part = self.part_of(tab)?;
        let name = self.selected.as_deref()?;
        let rows = widget_rows(name);
        (self.parts[part].iter().any(|n| n == name) && !rows.is_empty())
            .then(|| (widget_name(name), rows))
    }

    /// Each chip of part `part`, in row `p`, from the row's start.
    pub(super) fn chips(&self, p: &Placed, part: usize) -> Vec<[Point; 2]> {
        let h = self.m.field_h() / 2.0;
        let mut x = p.group[0].x + self.m.lead();
        (self.parts[part].iter())
            .map(|name| {
                let name = widget_name(name);
                let text = (self.widths.get(name).copied())
                    .unwrap_or(name.chars().count() as f32 * self.m.tab_char());
                let w = text + 2.0 * self.m.chip_pad();
                let r = rect(x, p.middle - h, x + w, p.middle + h);
                x += w + self.m.chip_gap();
                r
            })
            .collect()
    }

    /// The chip at `local`, as a part and a place in it.
    pub(super) fn chip_at(&self, p: &Placed, local: (f32, f32)) -> Option<Hit> {
        let Control::Widgets(part) = p.row.control else {
            return None;
        };
        let (x, y) = local;
        (self.chips(p, part).into_iter())
            .position(|[a, b]| (a.x..b.x).contains(&x) && (a.y..b.y).contains(&y))
            .map(|i| Hit::Chip(part, i))
    }

    /// A press on chip `i` of part `part`: filling the monitor, the start of
    /// a drag, which shows the widget's settings unless it moves; as a
    /// panel, at once.
    pub(super) fn press_chip(
        &mut self,
        part: usize,
        i: usize,
        local: (f32, f32),
        size: (f32, f32),
    ) {
        let Some(name) = self.parts[part].get(i).cloned() else {
            return;
        };
        if self.full {
            self.dragging = Some(Drag {
                name,
                from: (part, i),
                start: local,
                now: local,
                size,
            });
        } else {
            self.show_widget(&name, size);
        }
    }

    /// Shows widget `name`'s settings, or hides them where they show, with
    /// its part's section at the top, for the settings below its chips to
    /// be in sight, on a card `size` large.
    fn show_widget(&mut self, name: &str, size: (f32, f32)) {
        self.selected = match self.selected.as_deref() {
            Some(shown) if shown == name => None,
            _ => Some(name.to_owned()),
        };
        let part = (0..self.parts.len()).find(|&p| self.parts[p].iter().any(|n| n == name));
        let tab = part.and_then(|part| {
            (0..PAGES[self.page].tabs.len()).find(|&t| self.part_of(t) == Some(part))
        });
        if let (Some(tab), Some(_)) = (tab, &self.selected) {
            self.show_section(tab, size);
        }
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

    /// Where a chip dragged to `local` goes: the part whose section holds
    /// the pointer, and the place in it before the first chip, the dragged
    /// one left out, whose middle lies past the pointer.
    fn drop_at(&self, d: &Drag) -> Option<(usize, usize)> {
        let (x, y) = d.now;
        self.rows(d.size).into_iter().find_map(|p| {
            let Control::Widgets(part) = p.row.control else {
                return None;
            };
            let [g0, g1] = p.group;
            if !(g0.y..g1.y).contains(&y) {
                return None;
            }
            let at = (self.chips(&p, part).into_iter().enumerate())
                .filter(|&(i, _)| (part, i) != d.from)
                .filter(|(_, [a, b])| (a.x + b.x) / 2.0 < x)
                .count();
            Some((part, at))
        })
    }

    /// The button went up while a chip was dragged: it goes where it was
    /// let go, and a chip that didn't move shows its widget's settings.
    pub(super) fn drop_chip(&mut self) -> Response {
        let Some(d) = self.dragging.take() else {
            return Response::Nothing;
        };
        if !d.moved() {
            self.show_widget(&d.name, d.size);
            return Response::Redraw;
        }
        let Some((to, at)) = self.drop_at(&d) else {
            return Response::Redraw;
        };
        let mut parts = self.parts.clone();
        let (from, i) = d.from;
        let name = parts[from].remove(i);
        let at = at.min(parts[to].len());
        parts[to].insert(at, name);
        if parts == self.parts {
            return Response::Redraw;
        }
        self.parts = parts.clone();
        // The fourth part, of the widgets on none, is no setting.
        let change = (PARTS.into_iter().zip(parts))
            .map(|(path, names)| (path, Value::List(names)))
            .collect();
        Response::Change(change)
    }

    /// Row `p`, the widgets of part `part`, as chips: the one whose settings
    /// show ringed in the accent, the one dragged left as a gap.
    pub(super) fn draw_widgets(&self, card: &mut Card, p: &Placed, part: usize) {
        let chips = self.chips(p, part);
        if chips.is_empty() {
            let empty = if self.full {
                "None yet: drag a widget here"
            } else {
                "None"
            };
            let at = card.at(p.group[0].x + self.m.lead(), p.middle);
            card.write(empty, at, Align::Start, self.m.small(), card.ink(0.45));
            return;
        }
        for (i, r) in chips.into_iter().enumerate() {
            let name = &self.parts[part][i];
            let dragged = self
                .dragging
                .as_ref()
                .is_some_and(|d| d.from == (part, i) && d.moved());
            let shown = self.selected.as_deref() == Some(name.as_str());
            let lit = self.lit(Hit::Chip(part, i));
            if dragged {
                card.ring(r, [8.0; 4], 1.0, card.ink(0.2));
                continue;
            }
            card.fill(r, 8.0, card.ink(if lit { 0.12 } else { 0.08 }));
            if shown {
                card.ring(r, [8.0; 4], 1.5, card.accent(1.0));
            }
            let [a, b] = r;
            let at = card.at((a.x + b.x) / 2.0, p.middle);
            card.text(widget_name(name), at, self.m.label(), card.ink(0.9));
        }
    }

    /// The chip dragged, under the pointer, and where it would go, over the
    /// rows.
    pub(super) fn draw_drag(&self, card: &mut Card) {
        let Some(d) = self.dragging.as_ref().filter(|d| d.moved()) else {
            return;
        };
        if let Some((to, at)) = self.drop_at(d)
            && let Some(p) = (self.rows(d.size).into_iter())
                .find(|p| matches!(p.row.control, Control::Widgets(part) if part == to))
        {
            let chips: Vec<_> = (self.chips(&p, to).into_iter().enumerate())
                .filter(|&(i, _)| (to, i) != d.from)
                .map(|(_, r)| r)
                .collect();
            let gap = self.m.chip_gap() / 2.0;
            let x = match chips.get(at) {
                Some([a, _]) => a.x - gap,
                None => chips
                    .last()
                    .map_or(p.group[0].x + self.m.lead() - gap, |[_, b]| b.x + gap),
            };
            let h = self.m.field_h() / 2.0 + 3.0;
            card.fill(
                rect(x - 1.0, p.middle - h, x + 1.0, p.middle + h),
                1.0,
                card.accent(1.0),
            );
        }
        let name = widget_name(&d.name);
        let text = (self.widths.get(name).copied())
            .unwrap_or(name.chars().count() as f32 * self.m.tab_char());
        let (w, h) = (text + 2.0 * self.m.chip_pad(), self.m.field_h());
        let (x, y) = d.now;
        let r = rect(x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0);
        let [a, b] = r;
        card.scene.push(RoundedRect {
            p0: card.at(a.x, a.y),
            p1: card.at(b.x, b.y),
            radii: [8.0; 4],
            color: card.pen.theme.surface.alpha(card.fade),
        });
        card.fill(r, 8.0, card.ink(0.14));
        card.ring(r, [8.0; 4], 1.5, card.accent(1.0));
        card.text(name, card.at(x, y), self.m.label(), card.ink(0.95));
    }
}
