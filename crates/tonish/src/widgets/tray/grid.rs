//! The panel of the apps under the chevron: their icons in rows of tiles,
//! as large as on the bar, each lit under the pointer, and a tile left
//! empty where an icon dragged would land.

use renderer::{Point, RoundedRect, Scene};

use super::sni::Item;
use super::{Pen, Tray};

impl Tray {
    /// A tile's side, in logical pixels: the icon, and its room round it.
    fn cell(&self) -> f32 {
        self.icon + 2.0 * self.overflow.tile
    }

    /// How many tiles a row holds, for `n` apps: no more than there are.
    fn columns(&self, n: usize) -> usize {
        (self.overflow.columns as usize).clamp(1, n.max(1))
    }

    /// The panel's size for `n` apps, a tile's room for none.
    pub(super) fn grid_size(&self, n: usize) -> (f32, f32) {
        let columns = self.columns(n);
        let rows = n.div_ceil(columns).max(1);
        let o = &self.overflow;
        let span = |k: usize| 2.0 * o.padding + k as f32 * self.cell() + (k - 1) as f32 * o.gap;
        (span(columns), span(rows))
    }

    /// The top left corner of tile `i` of `n`, on the panel whose top left
    /// is `p0`.
    fn tile(&self, i: usize, n: usize, p0: Point) -> Point {
        let columns = self.columns(n);
        let step = self.cell() + self.overflow.gap;
        let (column, row) = (i % columns, i / columns);
        let o = self.overflow.padding;
        Point::new(
            p0.x + o + column as f32 * step,
            p0.y + o + row as f32 * step,
        )
    }

    /// The middle of tile `i` of `n`, on the panel whose top left is `p0`.
    pub(super) fn cell_middle(&self, i: usize, n: usize, p0: Point) -> Point {
        let t = self.tile(i, n, p0);
        let half = self.cell() / 2.0;
        Point::new(t.x + half, t.y + half)
    }

    /// The tile of `n` under `at`, on the panel whose top left is `p0`.
    pub(super) fn cell_at(&self, at: Point, p0: Point, n: usize) -> Option<usize> {
        let cell = self.cell();
        (0..n).find(|&i| {
            let t = self.tile(i, n, p0);
            (t.x..t.x + cell).contains(&at.x) && (t.y..t.y + cell).contains(&at.y)
        })
    }

    /// `hidden`'s icons, on the panel whose top left is `p0`.
    pub(super) fn draw_grid(
        &self,
        scene: &mut Scene,
        hidden: &[Option<&Item>],
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let n = hidden.len();
        let cell = self.cell();
        let lit = pointer.and_then(|at| self.cell_at(at, p0, n));
        for (i, item) in hidden.iter().enumerate() {
            let Some(item) = item else {
                continue;
            };
            let t = self.tile(i, n, p0);
            if lit == Some(i) {
                scene.push(RoundedRect {
                    p0: t,
                    p1: Point::new(t.x + cell, t.y + cell),
                    radii: [(cell * 0.28).min(self.g(10.0)); 4],
                    color: pen.theme.on_surface.alpha(0.08 * fade),
                });
            }
            let c = self.cell_middle(i, n, p0);
            self.draw_item(scene, pen, item, c, self.icon, fade);
        }
    }
}
