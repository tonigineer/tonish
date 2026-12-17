//! A spacer's sheet, which a click on a spacer opens under it: Spacer
//! Width, which every spacer shares, and Remove, for that spacer. Spacer
//! Width is the row it is in the Widgets group, laid out in the sheet, so
//! that its slider, its value and its arrow work as in any part, and the
//! search and the command line, which read the rows, still find it.

use super::super::draw::Card;
use super::super::layout::{arrow_rect, targets};
use super::super::widgets::spacer::WIDTH;
use super::*;
use crate::widgets::Align;

/// The rows a sheet of the editor's shows, which their part leaves out.
pub(in crate::settings) const IN_SHEETS: [&str; 1] = [WIDTH.path];

/// What the sheet says under the row, which is why it holds no spacer's
/// width of its own.
const SAID: &str = "Every spacer is this wide.";

/// In the sheet: the room over its row, and under its last line; and
/// Remove.
const PAD: f32 = 6.0;
const FOOT: f32 = 10.0;
const REMOVE: (f32, f32) = (74.0, 26.0);

/// The sheet as laid out in its box: Spacer Width as a row, the middle of
/// the line under it, and Remove at that line's end.
pub(in crate::settings) struct SpacerSheet {
    pub(in crate::settings) row: Placed,
    pub(in crate::settings) said: f32,
    pub(in crate::settings) remove: [Point; 2],
}

impl Settings {
    /// The sheet laid out in the box `[s0, s1]`.
    pub(in crate::settings) fn laid_spacer_sheet(
        &self,
        [s0, s1]: [Point; 2],
    ) -> Option<SpacerSheet> {
        let row = row_of(WIDTH.path)?;
        let row = self.placed_in(row, [s0, s1], s0.y + PAD);
        let said = row.top() + row.height + REMOVE.1 / 2.0;
        let end = s1.x - self.m.inset();
        let remove = rect(
            end - REMOVE.0,
            said - REMOVE.1 / 2.0,
            end,
            said + REMOVE.1 / 2.0,
        );
        Some(SpacerSheet { row, said, remove })
    }

    fn spacer_sheet_height(&self) -> f32 {
        PAD + self.m.row() + REMOVE.1 + FOOT
    }

    /// The open sheet's box, in a window `size` large: under its spacer, or
    /// over it where there is more room there.
    pub(in crate::settings) fn spacer_sheet_rect(&self, size: (f32, f32)) -> Option<[Point; 2]> {
        let (k, i) = self.spacer_sheet?;
        let p = self.editor_row(size)?;
        let entry @ [e0, e1] = *self.editor(&p).parts[k].entries.get(i)?;
        let (x0, x1) = self.column(size);
        let w = self.m.column().min(x1 - x0);
        let left = ((e0.x + e1.x - w) / 2.0).clamp(x0, x1 - w);
        Some(self.hang(size, entry, left, (w, self.spacer_sheet_height())))
    }

    /// The box of the editor's sheet that is open, the picker or a spacer's,
    /// in a window `size` large.
    pub(in crate::settings) fn arrange_sheet(&self, size: (f32, f32)) -> Option<[Point; 2]> {
        self.adding_rect(size)
            .or_else(|| self.spacer_sheet_rect(size))
    }

    /// Spacer Width, laid out in the open sheet, in a window `size` large.
    pub(in crate::settings) fn sheet_row(&self, size: (f32, f32)) -> Option<Placed> {
        let sheet = self.spacer_sheet_rect(size)?;
        Some(self.laid_spacer_sheet(sheet)?.row)
    }

    /// What is at `local` in the editor's open sheet, with the window's
    /// `changes`, in a window `size` large.
    pub(in crate::settings) fn arrange_hit(
        &self,
        size: (f32, f32),
        local: (f32, f32),
        changes: &Changes,
    ) -> Hit {
        let sheet = self.sheet(size);
        if self.adding.is_some() {
            return self.adding_hit(sheet, local);
        }
        let (Some((k, i)), Some(laid)) = (self.spacer_sheet, self.laid_spacer_sheet(sheet)) else {
            return Hit::Sheet;
        };
        let p = &laid.row;
        if contains(laid.remove, local) {
            return Hit::RemoveSpacer(k, i);
        }
        if p.row.set_here(changes) && contains(arrow_rect(p), local) {
            return Hit::Unset(p.row.path);
        }
        if let Some((hit, _)) = targets(p).into_iter().find(|&(_, r)| contains(r, local)) {
            return hit;
        }
        if self.label_rect(p).is_some_and(|r| contains(r, local)) {
            return Hit::Label(p.row.path);
        }
        Hit::Sheet
    }

    /// A press on `hit` while a spacer's sheet is open: Remove removes the
    /// spacer and closes it, and a press beside it closes it. None for the
    /// slider and its arrow, which a press works as in any part.
    pub(in crate::settings) fn press_spacer_sheet(&mut self, hit: Option<Hit>) -> Option<Response> {
        match hit {
            None => {
                self.spacer_sheet = None;
                Some(Response::Redraw)
            }
            Some(Hit::RemoveSpacer(k, i)) => {
                self.spacer_sheet = None;
                Some(self.remove_spacer(k, i))
            }
            Some(Hit::Slider(_) | Hit::Unset(_)) => None,
            Some(_) => Some(Response::Nothing),
        }
    }

    /// The open sheet, over the window: Spacer Width as its row is drawn
    /// anywhere, what the sheet says, and Remove.
    pub(in crate::settings) fn draw_spacer_sheet(
        &mut self,
        card: &mut Card,
        size: (f32, f32),
        (config, screen, changes): (&Config, (f32, f32), &Changes),
        now: Instant,
    ) {
        let Some(sheet) = self.spacer_sheet_rect(size) else {
            return;
        };
        let Some(laid) = self.laid_spacer_sheet(sheet) else {
            return;
        };
        draw::sheet(card, sheet);
        self.draw_row(card, &laid.row, false, false, changes);
        self.draw_control(card, &laid.row, config, screen, now);
        let small = self.m.small();
        let at = card.at(sheet[0].x + self.m.inset(), laid.said);
        card.write_light(SAID, at, Align::Start, small, card.ink(0.45));
        let r @ [r0, r1] = laid.remove;
        let lit = (self.hovered).is_some_and(|h| matches!(h, Hit::RemoveSpacer(..)));
        card.fill(r, 7.0, card.ink(if lit { 0.12 } else { 0.06 }));
        let middle = card.at((r0.x + r1.x) / 2.0, (r0.y + r1.y) / 2.0);
        card.write("Remove", middle, Align::Middle, small, card.ink(0.85));
    }
}
