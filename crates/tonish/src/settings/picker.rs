use renderer::Point;

use super::draw::Card;
use super::layout::{Hit, rect};
use super::pages::Kind;
use super::*;
use crate::config::Config;
use crate::looks::{self, Look};
use crate::widgets::Align;

/// The box of each look in an open picker's box `sheet`, two in a row, in
/// the families' order.
pub(super) fn look_rect([s0, s1]: [Point; 2], i: usize) -> [Point; 2] {
    let (x0, y0, x1, y1) = (s0.x + 10.0, s0.y + 30.0, s1.x - 10.0, s1.y - 10.0);
    let (w, h) = ((x1 - x0 - 8.0) / 2.0, (y1 - y0 - 4.0 * 6.0) / 5.0);
    let (x, y) = (
        x0 + (i % 2) as f32 * (w + 8.0),
        y0 + (i / 2) as f32 * (h + 6.0),
    );
    rect(x, y, x + w, y + h)
}

impl Settings {
    /// A press on `hit` while the picker for `kind` is open.
    pub(super) fn press_picker(&mut self, kind: Kind, hit: Option<Hit>) -> Response {
        match hit {
            Some(Hit::Close) => Response::Close,
            Some(Hit::Look(i)) => {
                self.picking = None;
                Response::Change(kind.changes(Look::ALL[i]))
            }
            Some(Hit::Sheet) => Response::Nothing,
            // A press beside the picker closes it.
            _ => {
                self.picking = None;
                Response::Redraw
            }
        }
    }

    /// The open picker, over the page: every look drawn as it is, the
    /// chosen one ringed in the accent.
    pub(super) fn draw_picker(
        &self,
        card: &mut Card,
        size: (f32, f32),
        kind: Kind,
        config: &Config,
    ) {
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let [s0, _] = s;
        let title = card.at(s0.x + 14.0, s0.y + 16.0);
        card.write(
            kind.name(),
            title,
            Align::Start,
            self.m.small(),
            card.ink(0.5),
        );
        let chosen = kind.look(config);
        for (i, look) in Look::ALL.into_iter().enumerate() {
            let r = look_rect(s, i);
            let a = if self.lit(Hit::Look(i)) { 0.09 } else { 0.05 };
            card.fill(r, 8.0, card.ink(a));
            let [r0, r1] = r;
            if chosen == Some(look) {
                card.ring(r, [8.0; 4], 1.5, card.accent(1.0));
            }
            let label = format!("{} {}", i + 1, look.name());
            let top = card.at(r0.x + 10.0, r0.y + 13.0);
            card.write(&label, top, Align::Start, self.m.small(), card.ink(0.8));
            let bottom = card.at(r0.x + 10.0, r1.y - 15.0);
            preview(card, kind, look, bottom, r1.x - r0.x - 20.0, Align::Start);
        }
    }
}

/// What `look` makes of the controls `kind` picks for, as a picker shows
/// it: `width` wide from `at`, its middle across, aligned at its start or
/// its end.
pub(super) fn preview(
    card: &mut Card,
    kind: Kind,
    look: Look,
    at: Point,
    width: f32,
    align: Align,
) {
    let c = card.looks();
    let (scene, pen) = (&mut *card.scene, &mut *card.pen);
    let x = |w: f32| if align == Align::End { at.x - w } else { at.x };
    match kind {
        Kind::Slider => {
            let w = width.min(150.0);
            let origin = Point::new(x(w), at.y - looks::SLIDER / 2.0);
            looks::slider(scene, look, origin, w, 0.6, false, false, c);
        }
        Kind::Toggle => {
            let (w, h) = looks::TOGGLE;
            let both = 2.0 * w + 8.0;
            let start = x(both);
            looks::toggle(
                scene,
                pen,
                look,
                Point::new(start, at.y - h / 2.0),
                true,
                false,
                c,
            );
            let off = Point::new(start + w + 8.0, at.y - h / 2.0);
            looks::toggle(scene, pen, look, off, false, false, c);
        }
        Kind::Choice => {
            let w = width.min(140.0);
            let origin = Point::new(x(w), at.y - looks::CHOICE / 2.0);
            looks::choice(
                scene,
                pen,
                look,
                origin,
                w,
                &["One", "Two"],
                Some(0),
                None,
                c,
            );
        }
        Kind::Family => {
            let (tw, th) = looks::TOGGLE;
            let w = (width - tw - 10.0).clamp(0.0, 110.0);
            let start = x(tw + 10.0 + w);
            looks::toggle(
                scene,
                pen,
                look,
                Point::new(start, at.y - th / 2.0),
                true,
                false,
                c,
            );
            let origin = Point::new(start + tw + 10.0, at.y - looks::SLIDER / 2.0);
            looks::slider(scene, look, origin, w, 0.6, false, false, c);
        }
    }
}
