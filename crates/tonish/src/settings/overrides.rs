//! The overrides' rows show only the colours a side overrides, with Add
//! override on a line under them. Its sheet offers the scheme's colours the
//! side doesn't override yet, each in the side's own colour, and the one
//! picked opens the sheet of colours on its row. The row shows while that
//! sheet is open, and stays once a colour is picked there; an override
//! that follows the scheme again goes.

use renderer::{Circle, Point, Shape};

use super::areas::{Control, Row, rows};
use super::draw::Card;
use super::layout::{Hit, Placed, contains, label_x, rect};
use super::*;
use crate::config::Role;
use crate::icons::symbols::Symbol;
use crate::theme::schemes;
use crate::widgets::Align;

/// What the line says.
const ADD: &str = "Add override";
/// In the sheet: the middle of its title's line and where the colours
/// start, from its top; the room in from its sides and under its last
/// line; how many colours to a line; and a colour's dot.
const TITLE: f32 = 16.0;
const LIST: f32 = 30.0;
const SIDE: f32 = 10.0;
const FOOT: f32 = 8.0;
const COLUMNS: usize = 2;
const DOT: f32 = 6.0;

/// Add override's line on row `p`, across its group, which a press
/// anywhere on opens the sheet.
pub(super) fn add_rect(p: &Placed) -> [Point; 2] {
    let ([g0, g1], half) = (p.group, p.m.item() / 2.0);
    let (x0, x1) = (g0.x + p.m.inset() / 2.0, g1.x - p.m.inset() / 2.0);
    rect(x0, p.middle - half, x1, p.middle + half)
}

/// The row of side `light`'s override of `role`.
fn row_of(light: bool, role: Role) -> Option<&'static Row> {
    rows().find(
        |r| matches!(r.control, Control::Override { light: l, role: o } if l == light && o == role),
    )
}

/// The open sheet as laid out in its box: each colour it offers, by its
/// role, and how high it all is. Drawing and finding what a press is on
/// both read it, so that the two never drift apart.
pub(super) struct Offered {
    pub(super) cells: Vec<(Role, [Point; 2])>,
    pub(super) height: f32,
}

/// `roles` laid out in the box `[s0, s1]`, [`COLUMNS`] to a line, each
/// line `item` high.
fn offered(roles: Vec<Role>, item: f32, [s0, s1]: [Point; 2]) -> Offered {
    let w = (s1.x - s0.x - 2.0 * SIDE) / COLUMNS as f32;
    let lines = roles.len().div_ceil(COLUMNS);
    let cells = (roles.into_iter().enumerate())
        .map(|(i, role)| {
            let x = s0.x + SIDE + (i % COLUMNS) as f32 * w;
            let y = s0.y + LIST + (i / COLUMNS) as f32 * item;
            (role, rect(x, y, x + w, y + item))
        })
        .collect();
    Offered {
        cells,
        height: LIST + lines as f32 * item + FOOT,
    }
}

impl Settings {
    /// The colours side `light` can have an override added for: those
    /// whose rows the layout leaves out, which follow the scheme.
    fn not_overridden(&self, light: bool) -> Vec<Role> {
        (Role::ALL.into_iter())
            .filter(|&role| row_of(light, role).is_some_and(|r| self.left_out.contains(r.path)))
            .collect()
    }

    /// The open sheet for side `light`, laid out in its box `sheet`.
    pub(super) fn laid_overriding(&self, light: bool, sheet: [Point; 2]) -> Offered {
        offered(self.not_overridden(light), self.m.item(), sheet)
    }

    pub(super) fn overriding_height(&self, light: bool) -> f32 {
        self.laid_overriding(light, [Point::new(0.0, 0.0); 2])
            .height
    }

    /// What is at `local` in the open sheet `sheet` for side `light`.
    pub(super) fn overriding_hit(&self, light: bool, sheet: [Point; 2], local: (f32, f32)) -> Hit {
        (self.laid_overriding(light, sheet).cells.into_iter())
            .find(|&(_, r)| contains(r, local))
            .map_or(Hit::Sheet, |(role, _)| Hit::Override(role))
    }

    /// A press on `hit` while the sheet is open: a colour opens the sheet
    /// of colours on its row, which the layout shows from now on rather
    /// than from the next draw, which takes the settings again, since the
    /// sheet of colours hangs from the row. Any press but one between the
    /// colours closes the sheet.
    pub(super) fn press_overriding(&mut self, hit: Option<Hit>) -> Response {
        if hit == Some(Hit::Sheet) {
            return Response::Nothing;
        }
        if let (Some(light), Some(Hit::Override(role))) = (self.overriding.take(), hit)
            && let Some(row) = row_of(light, role)
        {
            self.left_out.remove(row.path);
            self.painting = Some(row.path);
        }
        Response::Redraw
    }

    /// Add override on row `p`, for side `light`: a + and its words where
    /// a label stands, on a line lit under the pointer and while its sheet
    /// is open, as the profiles' New is.
    pub(super) fn draw_add_override(&self, card: &mut Card, p: &Placed, light: bool) {
        if self.lit(Hit::AddOverride(light)) || self.overriding == Some(light) {
            card.fill(add_rect(p), 7.0, card.ink(0.06));
        }
        let x = label_x(p);
        let plus = card.at(x + 5.0, p.middle);
        let ink = card.ink(0.7);
        card.icon(Symbol::Plus, plus, self.m.small() + 1.0, ink);
        let at = card.at(x + 17.0, p.middle);
        card.write(ADD, at, Align::Start, self.m.label(), card.ink(0.75));
    }

    /// The open sheet, over the part, under the scheme's name and the
    /// side: each colour in the scheme's own of that side, which the
    /// override replaces, by its row's label.
    pub(super) fn draw_overriding(&self, card: &mut Card, size: (f32, f32)) {
        let Some(light) = self.overriding else {
            return;
        };
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let [s0, _] = s;
        let name = self.own.as_ref().map_or(schemes::TONISH, |s| &s.name);
        let side = if light { "light" } else { "dark" };
        let title = format!("{name}'s {side} colours");
        let at = card.at(s0.x + 14.0, s0.y + TITLE);
        card.write(&title, at, Align::Start, self.m.small(), card.ink(0.5));
        let own = self.own_side(light);
        for (role, r @ [r0, r1]) in self.laid_overriding(light, s).cells {
            let middle = (r0.y + r1.y) / 2.0;
            if self.lit(Hit::Override(role)) {
                card.fill(r, 7.0, card.ink(0.06));
            }
            let dot = Circle {
                center: card.at(r0.x + 12.0, middle),
                r: DOT,
                color: role.of(&own).alpha(card.fade),
            };
            card.scene.push(dot);
            card.scene.push(dot.outline(1.0, card.ink(0.22)));
            let label = row_of(light, role).map_or("", |r| r.label);
            let at = card.at(r0.x + 26.0, middle);
            card.write(label, at, Align::Start, self.m.label(), card.ink(0.85));
        }
    }
}
