//! The pages under the disks' rule: which one shows, and the button back at
//! the top left of each but the drives', which one layout both draws and
//! finds a press on.

use renderer::{Point, RoundedRect};

use super::count::{self, Shown};
use super::programs;
use crate::icons::symbols::Symbol;
use crate::widgets::sheet::{INSET, PAIR_ROWS, Sheet};

/// The button back's side, at the shipped size.
const BACK: f32 = 22.0;

/// What the panel shows under its rule.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Page {
    Drives,
    /// The programs that read and wrote the most.
    Programs,
    /// What a drive holds.
    Chart(Shown),
}

impl Page {
    pub fn now() -> Self {
        if programs::shown() {
            return Page::Programs;
        }
        count::shown().map_or(Page::Drives, Page::Chart)
    }

    /// How far down from the drives it is, which a turn comes in from the
    /// right for, going down, and from the left for, going up.
    pub fn depth(&self) -> usize {
        match self {
            Page::Drives => 0,
            Page::Programs => 1,
            Page::Chart(s) => s.deep + 1,
        }
    }
}

/// Whether `x`, `y` across and down the panel at the shipped size is on the
/// button back.
pub(super) fn on_back(x: f32, y: f32) -> bool {
    let half = BACK / 2.0 + 2.0;
    (PAIR_ROWS - half..PAIR_ROWS + half).contains(&y)
        && (INSET - 6.0..INSET + BACK + 6.0).contains(&x)
}

/// The button back, round, in the page's top row, `lit` under the pointer.
/// Returns where the title after it starts across.
pub(super) fn back(s: &mut Sheet, lit: bool) -> f32 {
    let left = s.left();
    let middle = s.p0.y + s.g(PAIR_ROWS);
    let half = s.g(BACK) / 2.0;
    let shade = if lit { 0.12 } else { 0.06 };
    s.scene.push(RoundedRect {
        p0: Point::new(left, middle - half),
        p1: Point::new(left + 2.0 * half, middle + half),
        radii: [half; 4],
        color: s.ink(shade),
    });
    let ink = s.ink(0.75);
    let at = Point::new(left + half, middle);
    s.pen.icon(s.scene, Symbol::ChevronLeft, at, s.g(12.0), ink);
    left + 2.0 * half + s.g(8.0)
}
