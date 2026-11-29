//! The widgets of the bar's three parts on the Bar page: each part's
//! section shows its widgets as chips in a row. A click on a chip shows the
//! widget's settings below the chips, and another hides them; filling the
//! monitor, a chip can be dragged along its part, or into another, which
//! sets the parts as they then are.
//!
//! Each widget's settings are in a module of its own here.

mod bluetooth;
mod brightness;
pub(super) mod clock;
mod launcher;
mod layout;
mod net;
mod network;
mod notifications;
mod os;
mod power;
mod sound;
mod spacer;
mod stats;
mod tray;
mod updates;
mod workspaces;

use renderer::{Point, RoundedRect};

use super::draw::Card;
use super::layout::{Hit, Placed, rect};
use super::pages::{Control, Row};
use super::*;
use crate::icons::symbols::{Symbol, Symbols};
use crate::widgets::title as widget_name;
use crate::widgets::{Align, SPACER};

/// Widget `name`'s settings, which a click on its chip shows.
pub(super) fn widget_rows(name: &str) -> &'static [Row] {
    match name {
        "clock" => clock::ROWS,
        "net" => net::ROWS,
        "system" => stats::SYSTEM,
        "gpu" => stats::GPU,
        "disks" => stats::DISKS,
        "launcher" => launcher::ROWS,
        "os" => os::ROWS,
        "sound" => sound::ROWS,
        "brightness" => brightness::ROWS,
        "tray" => tray::ROWS,
        "workspaces" => workspaces::ROWS,
        "layout" => layout::ROWS,
        "network" => network::ROWS,
        "bluetooth" => bluetooth::ROWS,
        "updates" => updates::ROWS,
        "notifications" => notifications::ROWS,
        "power" => power::ROWS,
        SPACER => spacer::ROWS,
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
/// The tray's place among the parts, of the widgets on none.
const OFF: usize = 3;
/// The size of a spacer's chip's mark, and the radius of the badge over
/// the one clicked that deletes it.
const SPACER_TEXT: f32 = 12.0;
const BADGE: f32 = 8.0;

/// A spacer's chip: its mark alone, as every spacer is as wide as the
/// others.
const SPACER_MARK: &str = "|";

fn is_spacer(name: &str) -> bool {
    name == SPACER
}

/// The strip's heights: the line of a name over the tray or over a part
/// of the bar, the bar, the room above the parts' names, and the tray,
/// which sits beside what the row says, with one line of chips, and each
/// line after it where they don't all fit across.
const STRIP_NAMES: f32 = 22.0;
const STRIP_BAR: f32 = 52.0;
const STRIP_GAP: f32 = 14.0;
const TRAY: f32 = 52.0;
const TRAY_LINE: f32 = 44.0;
/// The button that makes a spacer, at the end of the tray's first line,
/// and the room after it.
const ADD_W: f32 = 86.0;
const ADD_END: f32 = 12.0;
/// The room between two parts of the bar.
const PART_GAP: f32 = 8.0;

/// The room round a widget drawn in the strip, along the bar.
const WIDGET_PAD: f32 = 8.0;

/// The widgets in the strip as on the bar, as large as the strip's room
/// across lets them be, up to half as large again.
pub(super) fn strip_fit(config: &Config) -> crate::widgets::Fit {
    let t = config.bar.thickness.max(1.0);
    // As large as on the bar, but no larger than the strip's room.
    let zoom = ((STRIP_BAR - 8.0) / t).min(1.0);
    crate::widgets::Fit {
        orientation: crate::panel::Orientation::Horizontal,
        room: t * zoom,
        zoom,
    }
}

/// How high the strip's row is, with `about` the height of its line and
/// what it says, and the tray's `lines` of chips: the tray beside what it
/// says, as high as the higher of the two, and the bar's parts under them.
pub(super) fn strip_height(about: f32, lines: usize) -> f32 {
    about.max(STRIP_NAMES + tray_height(lines) + 8.0) + STRIP_GAP + STRIP_NAMES + STRIP_BAR
}

fn tray_height(lines: usize) -> f32 {
    TRAY + lines.saturating_sub(1) as f32 * TRAY_LINE
}

impl Settings {
    /// On the Bar page: how long each widget is in the strip, and the size of
    /// the panel of the one whose settings show, measured here because the
    /// layout, which hit-testing needs, has neither the settings nor the fonts.
    pub(super) fn measure_widgets(&mut self, config: &Config, fonts: &mut crate::fonts::Fonts) {
        self.widget_lengths.clear();
        self.preview_size = None;
        if !(0..self.tabs().len()).any(|t| self.strip_of(t)) {
            return;
        }
        let fit = strip_fit(config);
        for name in self.parts.iter().flatten() {
            // A spacer's chip is its mark, however wide the spacer is.
            if is_spacer(name) {
                let length =
                    fonts.measure(crate::fonts::Family::Sans, SPACER_MARK, SPACER_TEXT) + 8.0;
                self.widget_lengths.insert(name.clone(), length);
                continue;
            }
            if let Some(c) = strip_component(name, config, fit, fonts) {
                self.widget_lengths.insert(name.clone(), c.length());
            }
        }
        let normal =
            crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, config.bar.thickness);
        self.preview_size = (self.selected.as_deref())
            .and_then(|n| strip_component(n, config, normal, fonts))
            .filter(|c| !matches!(c, crate::panel::Component::Launcher(_)))
            .and_then(|c| c.widget().filter(|w| w.has_panel()).map(|w| w.panel_size()));
    }

    /// Whether section `tab` holds the strip of every part.
    pub(super) fn strip_of(&self, tab: usize) -> bool {
        (self.tabs().get(tab).into_iter())
            .flat_map(|t| t.groups)
            .flat_map(|g| g.rows)
            .any(|r| matches!(r.control, Control::Strip))
    }

    /// The part of the bar section `tab` of the page lists, if it is one
    /// of them.
    pub(super) fn part_of(&self, tab: usize) -> Option<usize> {
        let tab = self.tabs().get(tab)?;
        (tab.groups.iter().flat_map(|g| g.rows)).find_map(|r| match r.control {
            Control::Widgets(part) => Some(part),
            _ => None,
        })
    }

    /// The widgets in each part of the bar as `config` has them, and the
    /// rest, on no part, with the spacer always among them, since the bar
    /// takes as many as it is given.
    pub(super) fn take_parts(&mut self, config: &Config) {
        let w = &config.widgets;
        let off = (crate::widgets::KINDS.map(|k| k.name).into_iter())
            .filter(|n| *n != SPACER && !w.parts().iter().any(|p| p.iter().any(|m| m == n)))
            .map(String::from)
            .chain(std::iter::repeat_n(
                SPACER.to_owned(),
                config.spacer.unused as usize,
            ))
            .collect();
        self.parts = [w.left.clone(), w.center.clone(), w.right.clone(), off];
        self.bar_thickness = config.bar.thickness;
        self.marks = config.workspaces.marks.clone();
        self.net_custom = config.net.colors.custom;
        self.updates_custom = config.updates.colors.custom;
        self.palette = config.theme.palette.clone();
    }

    /// Widget `name`'s rows as the page shows them now.
    pub(super) fn rows_of(&self, name: &str) -> &'static [Row] {
        if name == crate::widgets::workspaces::NAME {
            workspaces::rows(&self.marks)
        } else if name == "net" {
            net::rows(self.net_custom)
        } else if name == crate::widgets::updates::NAME {
            updates::rows(self.updates_custom)
        } else {
            widget_rows(name)
        }
    }

    /// The settings of the widget shown in section `tab`, by its name: the
    /// one clicked, where this section's part holds it. Under the strip,
    /// whichever part holds it: whole beside its panel, or else in two
    /// halves, one for each column.
    pub(super) fn widget_group(&self, tab: usize) -> Vec<(&'static str, &'static [Row])> {
        let Some(name) = self.selected.as_deref() else {
            return Vec::new();
        };
        let rows = self.rows_of(name);
        if rows.is_empty() {
            return Vec::new();
        }
        if self.strip_of(tab) {
            if self.preview_size.is_some() {
                return vec![(widget_name(name), rows)];
            }
            // At the rule nearest the middle, where there is one, so that no
            // part of the group is cut in two.
            let middle = rows.len().div_ceil(2);
            let half = (rows.iter().enumerate())
                .filter(|(_, r)| matches!(r.control, Control::Rule))
                .map(|(i, _)| i)
                .min_by_key(|i| i.abs_diff(middle))
                .unwrap_or(middle);
            let (a, b) = rows.split_at(half);
            return [(widget_name(name), a), ("", b)]
                .into_iter()
                .filter(|(_, r)| !r.is_empty())
                .collect();
        }
        let Some(part) = self.part_of(tab) else {
            return Vec::new();
        };
        if self.parts[part].iter().any(|n| n == name) {
            vec![(widget_name(name), rows)]
        } else {
            Vec::new()
        }
    }

    /// The strip's boxes in row `p`: the bar's three parts side by side,
    /// and the tray of the widgets on none above them.
    pub(super) fn strip_boxes(&self, p: &Placed) -> ([[Point; 2]; 3], [Point; 2]) {
        let group = (p.group[0].x, p.group[1].x);
        let (x0, x1) = (group.0 + self.m.inset(), group.1 - self.m.inset());
        let about = self.m.row() + p.lines as f32 * self.m.about_line() + 6.0;
        let (tray_x, _) = self.tray_span(group);
        let tray_top = p.top() + STRIP_NAMES;
        let lines = self.tray_lines(group);
        let tray = rect(tray_x, tray_top, x1, tray_top + tray_height(lines));
        let bar = p.top() + strip_height(about, lines) - STRIP_BAR;
        // The start's part and the end's as long as their widgets, the
        // middle's the rest, as the bar lays them out, each long enough to
        // drop one into.
        let held = |k: usize| {
            let names = &self.parts[k];
            let widgets: f32 = (names.iter())
                .map(|n| self.widget_lengths.get(n).copied().unwrap_or(60.0) + 2.0 * WIDGET_PAD)
                .sum();
            widgets + self.m.chip_gap() * (names.len() as f32 + 2.0)
        };
        let least = 160.0;
        let room = x1 - x0 - 2.0 * PART_GAP;
        let (left, right) = (held(0).max(least), held(2).max(least));
        let middle = (room - left - right).max(least);
        let spans = [
            (x0, x0 + left),
            (x0 + left + PART_GAP, x0 + left + PART_GAP + middle),
            (x1 - right, x1),
        ];
        let part = |k: usize| rect(spans[k].0, bar, spans[k].1, bar + STRIP_BAR);
        ([part(0), part(1), part(2)], tray)
    }

    /// The box of part `part` of the strip in row `p`, the tray's for the
    /// fourth.
    fn strip_box(&self, p: &Placed, part: usize) -> [Point; 2] {
        let (parts, tray) = self.strip_boxes(p);
        parts.get(part).copied().unwrap_or(tray)
    }

    /// Where the tray runs across, in a strip whose group runs from `x0`
    /// to `x1`: beside what the row says, past the longest its lines run,
    /// but never so narrow that a chip or two won't fit.
    fn tray_span(&self, (x0, x1): (f32, f32)) -> (f32, f32) {
        let (x0, x1) = (x0 + self.m.inset(), x1 - self.m.inset());
        let beside = x0 + self.m.lead() + self.m.about() + self.m.about_gap();
        (beside.min(x1 - 240.0), x1)
    }

    /// The line of the tray each of its chips is on, and where across it
    /// starts, in a strip whose group runs from `x0` to `x1`: as many to a
    /// line as fit before the room each line keeps for the spacer's
    /// button. Every widget not on the bar is there, too many for one line
    /// beside what the row says, once the page stops at its width.
    fn tray_places(&self, group: (f32, f32)) -> Vec<(usize, f32)> {
        let (t0, t1) = self.tray_span(group);
        let start = t0 + self.m.chip_gap() * 1.5;
        let end = t1 - ADD_END - ADD_W - self.m.chip_gap();
        let (mut line, mut x) = (0, start);
        (self.parts[OFF].iter())
            .map(|name| {
                let w = self.chip_width(name, true);
                // A chip too long for any line has one of its own.
                if x + w > end && x > start {
                    (line, x) = (line + 1, start);
                }
                let place = (line, x);
                x += w + self.m.chip_gap();
                place
            })
            .collect()
    }

    /// How many lines of chips the tray has, in a strip whose group runs
    /// from `x0` to `x1`.
    pub(super) fn tray_lines(&self, group: (f32, f32)) -> usize {
        (self.tray_places(group).last()).map_or(1, |&(line, _)| line + 1)
    }

    /// How long chip `name` is: in the strip, its widget as the bar draws
    /// it, and elsewhere its name.
    fn chip_width(&self, name: &str, strip: bool) -> f32 {
        if strip && let Some(w) = self.widget_lengths.get(name) {
            return w + 2.0 * WIDGET_PAD;
        }
        let name = widget_name(name);
        (self.widths.get(name).copied()).unwrap_or(name.chars().count() as f32 * self.m.tab_char())
            + 2.0 * self.m.chip_pad()
    }

    /// Each chip of part `part`, in row `p`, from the row's start, or in
    /// the strip, where its part of the bar would hold it: the start's from
    /// its start, the middle's round its middle, the end's to its end, and
    /// the tray's in its lines.
    pub(super) fn chips(&self, p: &Placed, part: usize) -> Vec<[Point; 2]> {
        let strip = matches!(p.row.control, Control::Strip);
        // In the strip, as high as the bar is drawn.
        let h = if strip {
            self.strip_thick() / 2.0 - 3.0
        } else {
            self.m.field_h() / 2.0
        };
        if strip && part == OFF {
            let [a, _] = self.strip_box(p, OFF);
            let places = self.tray_places((p.group[0].x, p.group[1].x));
            return (places.into_iter().zip(&self.parts[OFF]))
                .map(|((line, x), name)| {
                    let middle = a.y + TRAY / 2.0 + line as f32 * TRAY_LINE;
                    rect(x, middle - h, x + self.chip_width(name, true), middle + h)
                })
                .collect();
        }
        let (mut x, middle) = if strip {
            let [a, b] = self.strip_box(p, part);
            let names = &self.parts[part];
            let all = names.iter().map(|n| self.chip_width(n, true)).sum::<f32>()
                + self.m.chip_gap() * names.len().saturating_sub(1) as f32;
            let pad = self.m.chip_gap() * 1.5;
            let x = match part {
                1 => (a.x + b.x - all) / 2.0,
                2 => b.x - pad - all,
                _ => a.x + pad,
            };
            (x, (a.y + b.y) / 2.0)
        } else {
            (p.group[0].x + self.m.lead(), p.middle)
        };
        (self.parts[part].iter())
            .map(|name| {
                let w = self.chip_width(name, strip);
                let r = rect(x, middle - h, x + w, middle + h);
                x += w + self.m.chip_gap();
                r
            })
            .collect()
    }

    /// The chip at `local`, as a part and a place in it.
    pub(super) fn chip_at(&self, p: &Placed, local: (f32, f32)) -> Option<Hit> {
        let parts = match p.row.control {
            Control::Widgets(part) => part..part + 1,
            Control::Strip => 0..4,
            _ => return None,
        };
        let (x, y) = local;
        if matches!(p.row.control, Control::Strip) {
            let add = self.add_button(p);
            let on = |[a, b]: [Point; 2]| (a.x..b.x).contains(&x) && (a.y..b.y).contains(&y);
            if on(add) {
                return Some(Hit::AddSpacer);
            }
            if let Some(c) = self.delete_badge(p) {
                // A little round it, for a hand that aims at its edge.
                if (x - c.x).hypot(y - c.y) <= BADGE + 3.0 {
                    return Some(Hit::RemoveSpacer);
                }
            }
        }
        parts.into_iter().find_map(|part| {
            (self.chips(p, part).into_iter())
                .position(|[a, b]| (a.x..b.x).contains(&x) && (a.y..b.y).contains(&y))
                .map(|i| Hit::Chip(part, i))
        })
    }

    /// A press on chip `i` of part `part`: the start of a drag, which shows
    /// the widget's settings unless it moves.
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
        self.chosen = Some((part, i));
        self.dragging = Some(Drag {
            name,
            from: (part, i),
            start: local,
            now: local,
            size,
        });
    }

    /// Shows widget `name`'s settings, or hides them where they show, with
    /// its part's section at the top, for the settings below its chips to
    /// be in sight, on a card `size` large.
    fn show_widget(&mut self, name: &str, size: (f32, f32)) {
        // Every spacer as one, which share their width.
        let name = if is_spacer(name) { SPACER } else { name };
        self.selected = match self.selected.as_deref() {
            Some(shown) if shown == name => None,
            _ => Some(name.to_owned()),
        };
        let part = (0..self.parts.len()).find(|&p| self.parts[p].iter().any(|n| n == name));
        let tab = part.and_then(|part| {
            (0..self.tabs().len()).find(|&t| self.part_of(t) == Some(part) || self.strip_of(t))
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
            let part = match p.row.control {
                Control::Widgets(part) => {
                    let [g0, g1] = p.group;
                    if !(g0.y..g1.y).contains(&y) {
                        return None;
                    }
                    part
                }
                // The part whose box holds the pointer, a little round it
                // too, for a hand that aims at its edge.
                Control::Strip => (0..4).find(|&part| {
                    let [a, b] = self.strip_box(&p, part);
                    let m = PART_GAP / 2.0;
                    (a.x - m..b.x + m).contains(&x) && (a.y - 10.0..b.y + 10.0).contains(&y)
                })?,
                _ => return None,
            };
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
        self.chosen = Some((to, at));
        self.change_parts(parts)
    }

    /// The strip in row `p`: the bar's three parts as one bar, each named
    /// over it, the one a chip is dragged over lit, and the tray above it,
    /// each with its chips.
    pub(super) fn draw_strip(&self, card: &mut Card, p: &Placed, config: &Config) {
        let (parts, tray) = self.strip_boxes(p);
        // One bar under the three parts, in the bar's own colour and
        // shape, so that the strip is the bar as it will be.
        let [first, _] = parts[0];
        let [_, last] = parts[2];
        // As thick as the bar, in the middle of the strip's room.
        let inset = (STRIP_BAR - self.strip_thick()) / 2.0;
        let bar = [
            Point::new(first.x, first.y + inset),
            Point::new(last.x, last.y - inset),
        ];
        let surface = card.pen.theme.surface.alpha(card.fade);
        let r = config.bar.radius[0].min(self.strip_thick() / 2.0);
        card.fill(bar, r, surface);
        card.ring(bar, [r; 4], 1.0, card.ink(0.12));
        let over = (self.dragging.as_ref())
            .filter(|d| d.moved())
            .and_then(|d| self.drop_at(d))
            .map(|(to, _)| to);
        let names = ["Left", "Center", "Right"];
        for (k, [a, b]) in parts.into_iter().enumerate() {
            let at = card.at(a.x + 4.0, a.y - STRIP_NAMES / 2.0);
            card.write(names[k], at, Align::Start, self.m.small(), card.ink(0.5));
            if over == Some(k) {
                card.fill([a, b], 8.0, card.accent(0.12));
                card.ring([a, b], [8.0; 4], 1.5, card.accent(1.0));
            }
            if k > 0 {
                let x = a.x - PART_GAP / 2.0;
                card.fill(
                    rect(x - 0.5, a.y + 10.0, x + 0.5, b.y - 10.0),
                    0.0,
                    card.ink(0.1),
                );
            }
            self.draw_strip_widgets(card, p, k, config, "Drop a widget here");
        }
        let [a, b] = tray;
        let at = card.at(a.x + 4.0, a.y - STRIP_NAMES / 2.0);
        card.write(
            "Not on the bar",
            at,
            Align::Start,
            self.m.small(),
            card.ink(0.5),
        );
        card.fill(
            [a, b],
            10.0,
            card.ink(if over == Some(3) { 0.08 } else { 0.03 }),
        );
        card.ring([a, b], [10.0; 4], 1.0, card.ink(0.08));
        self.draw_strip_widgets(card, p, 3, config, "Every widget is on the bar");

        // The spacers' buttons at the tray's end: one that adds one, and
        // while one on the bar is chosen, one that takes it off.
        let add = self.add_button(p);
        let lit = |hit| self.lit(hit);
        let small = self.m.small();
        let (accent, on) = (card.accent(0.9), card.pen.theme.surface.alpha(card.fade));
        let fill = if lit(Hit::AddSpacer) {
            accent.faded(1.4)
        } else {
            accent
        };
        card.fill(add, (add[1].y - add[0].y) / 2.0, fill);
        let [a, b] = add;
        let (side, word, space) = (small + 1.0, "Spacer", small * 0.25);
        let x = (a.x + b.x - side - space - card.pen.width(word, small)) / 2.0;
        let y = (a.y + b.y) / 2.0;
        card.icon(Symbol::Plus, card.at(x + side / 2.0, y), side, on);
        card.write(word, card.at(x + side + space, y), Align::Start, small, on);

        // Over the spacer clicked, at its top right corner, the badge that
        // deletes it, as the panels' button that closes them: a cross on
        // a round of the card's surface, ringed, in the accent under the
        // pointer.
        if let Some(c) = self.delete_badge(p) {
            let lit = self.lit(Hit::RemoveSpacer);
            let disc = rect(c.x - BADGE, c.y - BADGE, c.x + BADGE, c.y + BADGE);
            card.fill(disc, BADGE, card.pen.theme.surface.alpha(card.fade));
            let edge = if lit { card.accent(1.0) } else { card.ink(0.3) };
            card.ring(disc, [BADGE; 4], 1.0, edge);
            let ink = if lit {
                card.accent(1.0)
            } else {
                card.ink(0.85)
            };
            card.icon(Symbol::Close, card.at(c.x, c.y), 13.0, ink);
        }
    }

    /// Where the badge that deletes the spacer clicked is, its middle: at
    /// its chip's top right corner, while the spacers are selected.
    pub(super) fn delete_badge(&self, p: &Placed) -> Option<Point> {
        let (part, i) = self.chosen_spacer()?;
        let [_, b] = *self.chips(p, part).get(i)?;
        let [a, _] = self.chips(p, part)[i];
        Some(Point::new(b.x - 2.0, a.y + 2.0))
    }

    /// The strip's thickness as the bar's, within the room it has.
    fn strip_thick(&self) -> f32 {
        self.bar_thickness.clamp(20.0, STRIP_BAR)
    }

    /// Where the button that makes a spacer is in the strip of row `p`: at
    /// the end of the tray's first line.
    pub(super) fn add_button(&self, p: &Placed) -> [Point; 2] {
        let (_, [a, b]) = self.strip_boxes(p);
        let (h, y) = (26.0, a.y + TRAY / 2.0);
        let x1 = b.x - ADD_END;
        rect(x1 - ADD_W, y - h / 2.0, x1, y + h / 2.0)
    }

    /// Whether chip `name` is ringed as the one whose settings show: every
    /// spacer while one is.
    fn shows(&self, name: &str) -> bool {
        match self.selected.as_deref() {
            Some(shown) if is_spacer(shown) => is_spacer(name),
            shown => shown == Some(name),
        }
    }

    /// The chip last clicked, where it is a spacer, on the bar or in the
    /// tray, while the spacers are selected.
    fn chosen_spacer(&self) -> Option<(usize, usize)> {
        let (part, i) = self.chosen?;
        let name = self.parts.get(part)?.get(i)?;
        let selected = self.selected.as_deref().is_some_and(is_spacer);
        (is_spacer(name) && selected).then_some((part, i))
    }

    /// The bar's parts as `parts` has them, written as the settings, and
    /// the spacers in the tray as `spacer.unused`: the other widgets there
    /// are on no part by being in none of the parts.
    fn change_parts(&mut self, parts: [Vec<String>; 4]) -> Response {
        if parts == self.parts {
            return Response::Redraw;
        }
        let unused = |parts: &[Vec<String>; 4]| parts[OFF].iter().filter(|n| is_spacer(n)).count();
        // Only where the tray's spacers changed, as every other move would
        // write the count among the changes too.
        let spacers = (unused(&parts) != unused(&self.parts))
            .then(|| ("spacer.unused", Value::Number(unused(&parts) as f32)));
        self.parts = parts.clone();
        let change = (PARTS.into_iter().zip(parts))
            .map(|(path, names)| (path, Value::List(names)))
            .chain(spacers)
            .collect();
        Response::Change(change)
    }

    /// A new spacer in the tray, to be placed from there, which it chooses
    /// and selects with every other spacer.
    pub(super) fn add_spacer(&mut self) -> Response {
        let mut parts = self.parts.clone();
        parts[OFF].push(SPACER.to_owned());
        self.chosen = Some((OFF, parts[OFF].len() - 1));
        self.selected = Some(SPACER.to_owned());
        self.change_parts(parts)
    }

    /// The spacer last clicked, gone, from the bar or from the tray.
    pub(super) fn remove_spacer(&mut self) -> Response {
        let Some((part, i)) = self.chosen_spacer() else {
            return Response::Nothing;
        };
        let mut parts = self.parts.clone();
        parts[part].remove(i);
        self.chosen = None;
        self.selected = None;
        self.change_parts(parts)
    }

    /// Part `part`'s widgets in the strip, each drawn by itself as on the
    /// bar: the one whose settings show ringed in the accent, the one under
    /// the pointer lit, the one dragged left as a gap.
    fn draw_strip_widgets(
        &self,
        card: &mut Card,
        p: &Placed,
        part: usize,
        config: &Config,
        empty: &str,
    ) {
        let chips = self.chips(p, part);
        if chips.is_empty() {
            let [a, b] = self.strip_box(p, part);
            let at = card.at(a.x + self.m.chip_gap() * 1.5, (a.y + b.y) / 2.0);
            card.write(empty, at, Align::Start, self.m.small(), card.ink(0.4));
            return;
        }
        let fit = strip_fit(config);
        for (i, r) in chips.into_iter().enumerate() {
            let name = &self.parts[part][i];
            let dragged =
                (self.dragging.as_ref()).is_some_and(|d| d.from == (part, i) && d.moved());
            if dragged {
                card.ring(r, [8.0; 4], 1.0, card.ink(0.2));
                continue;
            }
            if self.lit(Hit::Chip(part, i)) {
                card.fill(r, 8.0, card.ink(0.08));
            }
            if self.shows(name) {
                card.ring(r, [8.0; 4], 1.5, card.accent(1.0));
            }
            let [a, b] = r;
            let center = card.at((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            draw_widget(card, name, center, config, fit);
        }
    }

    /// Row `p`, the widgets of part `part`, as chips: the one whose settings
    /// show ringed in the accent, the one dragged left as a gap.
    pub(super) fn draw_widgets(&self, card: &mut Card, p: &Placed, part: usize) {
        self.draw_chips(card, p, part, "None");
    }

    /// Part `part`'s chips in row `p`, or `empty` where it has none.
    fn draw_chips(&self, card: &mut Card, p: &Placed, part: usize, empty: &str) {
        let chips = self.chips(p, part);
        if chips.is_empty() {
            let at = card.at(p.group[0].x + self.m.lead(), p.middle);
            card.write(empty, at, Align::Start, self.m.small(), card.ink(0.4));
            return;
        }
        for (i, r) in chips.into_iter().enumerate() {
            let name = &self.parts[part][i];
            let dragged = self
                .dragging
                .as_ref()
                .is_some_and(|d| d.from == (part, i) && d.moved());
            let shown = self.shows(name);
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
            let at = card.at((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let label = if is_spacer(name) {
                SPACER_MARK
            } else {
                widget_name(name)
            };
            card.text(label, at, self.m.label(), card.ink(0.9));
        }
    }

    /// The chip dragged, under the pointer, and where it would go, over the
    /// rows.
    pub(super) fn draw_drag(&self, card: &mut Card, config: Option<&Config>) {
        let Some(d) = self.dragging.as_ref().filter(|d| d.moved()) else {
            return;
        };
        if let Some((to, at)) = self.drop_at(d)
            && let Some(p) = (self.rows(d.size).into_iter()).find(|p| match p.row.control {
                Control::Widgets(part) => part == to,
                Control::Strip => true,
                _ => false,
            })
        {
            let chips: Vec<_> = (self.chips(&p, to).into_iter().enumerate())
                .filter(|&(i, _)| (to, i) != d.from)
                .map(|(_, r)| r)
                .collect();
            let gap = self.m.chip_gap() / 2.0;
            let strip = matches!(p.row.control, Control::Strip);
            let start = if strip {
                let [a, b] = self.strip_box(&p, to);
                match to {
                    1 => (a.x + b.x) / 2.0,
                    2 => b.x - self.m.chip_gap() * 1.5,
                    _ => a.x + self.m.chip_gap() * 1.5,
                }
            } else {
                p.group[0].x + self.m.lead()
            };
            let x = match chips.get(at) {
                Some([a, _]) => a.x - gap,
                None => chips.last().map_or(start - gap, |[_, b]| b.x + gap),
            };
            let middle = if strip {
                let [a, b] = self.strip_box(&p, to);
                (a.y + b.y) / 2.0
            } else {
                p.middle
            };
            let h = self.m.field_h() / 2.0 + 3.0;
            card.fill(
                rect(x - 1.0, middle - h, x + 1.0, middle + h),
                1.0,
                card.accent(1.0),
            );
        }
        // In the strip, the widget itself under the pointer.
        if let Some(len) = self.widget_lengths.get(&d.name)
            && let Some(config) = config
        {
            let (w, h) = (len + 2.0 * WIDGET_PAD, STRIP_BAR - 6.0);
            let (x, y) = d.now;
            let r = rect(x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0);
            card.fill(r, 8.0, card.pen.theme.surface.alpha(card.fade));
            card.ring(r, [8.0; 4], 1.5, card.accent(1.0));
            draw_widget(card, &d.name, card.at(x, y), config, strip_fit(config));
            return;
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

impl Settings {
    /// The panel of the widget whose settings show, in `r` on the card, as
    /// it opens from the bar, its figures as they are now.
    pub(super) fn draw_preview(&self, card: &mut Card, r: [Point; 2], config: &Config) {
        let Some(name) = self.selected.as_deref() else {
            return;
        };
        let fit =
            crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, config.bar.thickness);
        let Some(c) = strip_component(name, config, fit, card.pen.fonts) else {
            return;
        };
        let Some(w) = c.widget() else {
            return;
        };
        let radius = config.panel.radius[0].min(24.0);
        card.fill(r, radius, card.pen.theme.surface.alpha(card.fade));
        card.ring(r, [radius; 4], 1.0, card.ink(0.12));
        let [a, b] = r;
        let rect = [card.at(a.x, a.y), card.at(b.x, b.y)];
        let theme = card.pen.theme.faded(card.fade);
        let mut pen = crate::widgets::Pen {
            fonts: &mut *card.pen.fonts,
            theme: &theme,
            scale: card.pen.scale,
            now: card.pen.now,
            controls: config.controls,
            icons: Symbols::from_config(config),
        };
        w.draw_panel(card.scene, rect, 1.0, None, &mut pen);
    }
}

/// Widget `name` as the bar has it, but for the launcher, whose chip shows
/// its icon even where the bar leaves it off, so that there is something
/// to click and drag.
pub(super) fn strip_component(
    name: &str,
    config: &Config,
    fit: crate::widgets::Fit,
    fonts: &mut crate::fonts::Fonts,
) -> Option<crate::panel::Component> {
    let symbols = Symbols::from_config(config);
    if name == crate::widgets::launcher::NAME && !config.launcher.icon {
        let mut launcher = config.launcher.clone();
        launcher.icon = true;
        let size = config.font.size;
        return Some(crate::panel::Component::Launcher(
            crate::widgets::launcher::Launcher::new(&launcher, &symbols, size, fit),
        ));
    }
    // The tray's panel is the menu of an icon clicked: the preview shows
    // the first one's.
    if name == crate::widgets::tray::NAME {
        let size = config.font.size;
        let mut tray = crate::widgets::tray::Tray::new(&config.tray, &symbols, size, fit);
        tray.preview();
        return Some(crate::panel::Component::Tray(tray));
    }
    // A widget no bar holds shows a made-up sample, since its reader rests
    // and looking at the strip should start none. The network and Bluetooth
    // show theirs outside NetworkManager's and BlueZ's reach too, and the
    // workspaces and the layout outside Hyprland, so that their look can be
    // chosen.
    use crate::panel::Component;
    let mut c = crate::panel::component(name, config, fit, fonts)?;
    match &mut c {
        Component::Sound(s) => s.stand_in(),
        Component::Brightness(b) => b.stand_in(),
        Component::Updates(u) => u.stand_in(),
        Component::Network(n) => n.stand_in(),
        Component::Bluetooth(b) => b.stand_in(),
        Component::Workspaces(w) => w.stand_in(),
        Component::Layout(l) => l.stand_in(),
        _ => {}
    }
    Some(c)
}

/// Widget `name` drawn by itself at `center`, as the bar draws it at `fit`.
fn draw_widget(
    card: &mut Card,
    name: &str,
    center: Point,
    config: &Config,
    fit: crate::widgets::Fit,
) {
    let Some(c) = strip_component(name, config, fit, card.pen.fonts) else {
        return;
    };
    // Room draws nothing on the bar, so its chip shows its mark, at one
    // size whatever its width.
    if is_spacer(name) {
        let ink = card.ink(0.75);
        card.pen
            .text(card.scene, SPACER_MARK, center, SPACER_TEXT, ink);
        return;
    }
    let _ = c;
    let theme = card.pen.theme.faded(card.fade);
    let mut pen = crate::widgets::Pen {
        fonts: &mut *card.pen.fonts,
        theme: &theme,
        scale: card.pen.scale,
        now: card.pen.now,
        controls: config.controls,
        icons: Symbols::from_config(config),
    };
    c.draw(card.scene, center, &mut pen);
}
