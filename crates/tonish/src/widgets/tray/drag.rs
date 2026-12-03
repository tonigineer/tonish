//! An icon dragged: along the bar, where it moves; onto the chevron, the
//! panel under it or the apps out of it on the bar, where it hides; and
//! from there onto the bar, where it shows. A press let go where it was is
//! a click instead, which is why a left press on an icon waits for the
//! release.

use tracing::debug;

use super::arrange::{self, Arranged};
use super::sni::Item;
use super::view::{Showing, Taken, View, Where, view};
use super::{DRAG, Tray, activate};
use crate::widgets::{Held, Pressed};

/// The app whose item is `key`, of those that show.
pub(super) fn item<'a>(a: &'a Arranged, key: &str) -> Option<&'a Item> {
    (a.bar.iter().chain(&a.hidden)).find(|i| i.key == key)
}

/// Whether the pointer at `held` is where the icon was taken, a press let
/// go there being a click.
fn still(taken: Taken, held: Held) -> bool {
    match (taken, held) {
        (Taken::Bar(from), Held::Bar(along)) => (along - from).abs() <= DRAG,
        (Taken::Grid(from), Held::Panel(at, _)) => (at.x - from.x).hypot(at.y - from.y) <= DRAG,
        _ => false,
    }
}

/// The place among `slots` nearest `x` along them, at `xs`: one of them,
/// where the room a dragged icon would land in is among them, or else the
/// place between two, before the first or after the last.
fn place(slots: &[Option<&Item>], xs: &[f32], x: f32) -> usize {
    if slots.contains(&None) {
        (0..xs.len())
            .min_by(|&i, &j| (xs[i] - x).abs().total_cmp(&(xs[j] - x).abs()))
            .unwrap_or(0)
    } else {
        xs.iter().filter(|&&c| c < x).count()
    }
}

impl Tray {
    /// Where the icon dragged would land, let go at `held`, against what
    /// shows now, which has its room where the last motion had it land.
    fn target(&self, held: Held, a: &Arranged, view: &View) -> Where {
        let shown = self.shown(a, view);
        match held {
            Held::Bar(along) => {
                let places = self.places(&shown, view);
                let x = along / self.k + places.length / 2.0;
                // Off the tray along the bar by more than an icon.
                if x < -self.icon || x > places.length + self.icon {
                    return Where::Away;
                }
                let hidden = (shown.hidden.iter()).filter(|i| i.is_some()).count();
                if let Some(c) = places.chevron
                    && x <= c + (self.icon + self.overflow.chevron_gap) / 2.0
                {
                    return Where::Hidden(hidden);
                }
                let out = (places.hidden.iter()).any(|&(_, out)| out >= 0.5);
                if out
                    && let Some(&(last, _)) = places.hidden.last()
                    && x <= last + (self.icon + self.gap) / 2.0
                {
                    let xs: Vec<f32> = places.hidden.iter().map(|&(x, _)| x).collect();
                    return Where::Hidden(place(&shown.hidden, &xs, x));
                }
                Where::Bar(place(&shown.bar, &places.bar, x))
            }
            Held::Panel(at, [p0, _]) if view.showing == Some(Showing::Grid) => {
                let n = shown.hidden.len();
                // The cells there are, and the one after the last, where
                // the icon would land after the others.
                let cells = if shown.hidden.contains(&None) {
                    n
                } else {
                    n + 1
                };
                let near = |i: usize| {
                    let c = self.cell_middle(i, n.max(1), p0);
                    (c.x - at.x).hypot(c.y - at.y)
                };
                let i = (0..cells).min_by(|&i, &j| near(i).total_cmp(&near(j)));
                Where::Hidden(i.unwrap_or(0))
            }
            Held::Panel(..) | Held::Away => Where::Away,
        }
    }

    /// The pointer went to `held` with an icon held. Returns whether what
    /// shows changed: once it has moved past [`DRAG`], or off what it was
    /// taken from, it is dragged.
    pub(super) fn hold_moved(&self, held: Held) -> bool {
        let a = self.arranged();
        let mut view = view();
        let Some(d) = view.drag.as_mut() else {
            return false;
        };
        if !d.moved && still(d.taken, held) {
            return false;
        }
        d.moved = true;
        let to = self.target(held, &a, &view);
        if let Some(d) = view.drag.as_mut() {
            (d.at, d.to) = (held, to);
        }
        true
    }

    /// The button went up at `held`: where it was taken, a click, which
    /// activates the app and folds a loose card; dragged, a drop, which
    /// sets where the app shows.
    pub(super) fn drop_at(&self, held: Held) -> Pressed {
        let a = self.arranged();
        let mut view = view();
        let Some(d) = view.drag.clone() else {
            return Pressed::Nothing;
        };
        let click = !d.moved && still(d.taken, held);
        let to = if click || held == Held::Away {
            Where::Away
        } else {
            if let Some(d) = view.drag.as_mut() {
                d.moved = true;
            }
            self.target(held, &a, &view)
        };
        view.drag = None;
        drop(view);
        let Some(item) = item(&a, &d.key) else {
            return Pressed::Nothing;
        };
        if click {
            activate(item);
            return Pressed::Close;
        }
        let change = arrange::dropped(&a, &self.rules, &item.title, to);
        if change.is_empty() {
            return Pressed::Nothing;
        }
        debug!(app = %item.title, to = ?to, "tray drop");
        Pressed::Change(change)
    }
}
