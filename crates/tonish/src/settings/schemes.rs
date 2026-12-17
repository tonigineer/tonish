//! The colour scheme's picker, laid out as pleama's: every scheme a card
//! drawn in its own colours with the overrides over them, as picking it
//! gives, on the side the window is on, light or dark, with the user's own
//! palettes and skwd-wall's scheme in a section of their own first.

use renderer::{Circle, Point, Rgba};

use super::draw::Card;
use super::layout::{Hit, Placed, contains, picker_rect, rect};
use super::*;
use crate::changes::Value;
use crate::config::Config;
use crate::icons::symbols::Symbol;
use crate::theme::overrides;
use crate::theme::schemes::{self, Scheme, Source};
use crate::widgets::Align;

const GAP: f32 = 6.0;
const HEADING: f32 = 18.0;

/// Each card, with the index of its scheme in [`schemes::all`].
type Cards = Vec<(usize, [Point; 2])>;
/// Each section's title, with the y it is centred on.
type Headings = Vec<(&'static str, f32)>;

/// The cards in the open picker's box, and the sections' headings. The
/// cards shrink to fit rather than scroll, down to a least height.
pub(super) fn cards([s0, s1]: [Point; 2], all: &[Scheme]) -> (Cards, Headings) {
    let (x0, y0, x1, y1) = (s0.x + 10.0, s0.y + 30.0, s1.x - 10.0, s1.y - 10.0);
    let yours: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].source == Source::Yours)
        .collect();
    let others: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].source != Source::Yours)
        .collect();
    let sections: Vec<(&str, Vec<usize>)> = [("Yours", yours), ("Schemes", others)]
        .into_iter()
        .filter(|(_, s)| !s.is_empty())
        .collect();
    let height = |cols: usize| {
        let rows: usize = sections.iter().map(|(_, s)| s.len().div_ceil(cols)).sum();
        let gaps = rows.saturating_sub(1) as f32 * GAP;
        let room = y1 - y0 - sections.len() as f32 * HEADING - gaps;
        room / rows.max(1) as f32
    };
    let cols = if height(2) >= 44.0 { 2 } else { 3 };
    let h = height(cols).clamp(28.0, 56.0);
    let w = (x1 - x0 - (cols - 1) as f32 * GAP) / cols as f32;
    let (mut placed, mut headings, mut y) = (Vec::new(), Vec::new(), y0);
    for (title, section) in sections {
        headings.push((title, y + HEADING / 2.0));
        y += HEADING;
        for (k, &i) in section.iter().enumerate() {
            let x = x0 + (k % cols) as f32 * (w + GAP);
            let top = y + (k / cols) as f32 * (h + GAP);
            placed.push((i, rect(x, top, x + w, top + h)));
        }
        y += section.len().div_ceil(cols) as f32 * (h + GAP);
    }
    (placed, headings)
}

/// The index of the scheme whose card is at `local`, in the open picker's
/// box `sheet`.
pub(super) fn card_at(sheet: [Point; 2], local: (f32, f32)) -> Option<usize> {
    let all = schemes::all();
    let (placed, _) = cards(sheet, &all);
    (placed.into_iter())
        .find(|&(_, r)| contains(r, local))
        .map(|(i, _)| i)
}

impl Settings {
    /// A press on `hit` while the schemes are open.
    pub(super) fn press_schemes(&mut self, hit: Option<Hit>) -> Response {
        match hit {
            Some(Hit::Scheme(i)) => {
                self.schemes = false;
                match schemes::all().get(i) {
                    Some(s) => {
                        Response::Change(vec![("theme.scheme", Value::Text(s.name.clone()))])
                    }
                    None => Response::Redraw,
                }
            }
            Some(Hit::Sheet) => Response::Nothing,
            _ => {
                self.schemes = false;
                Response::Redraw
            }
        }
    }

    pub(super) fn draw_scheme_button(&self, card: &mut Card, p: &Placed, config: &Config) {
        let r = picker_rect(p);
        let a = if self.lit(Hit::SchemeButton) || self.schemes {
            0.1
        } else {
            0.06
        };
        card.fill(r, 8.0, card.ink(a));
        let [b0, b1] = r;
        let overrides = &config.theme.overrides;
        let scheme = overrides::apply(schemes::named(&config.theme.scheme), overrides);
        let at = card.at(b0.x + 10.0, p.middle);
        card.write(
            &scheme.name,
            at,
            Align::Start,
            self.m.small(),
            card.ink(0.85),
        );
        let arrow = card.at(b1.x - 12.0, p.middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::ChevronDown, arrow, self.m.small() + 1.0, ink);
        let side = scheme.side(card.pen.theme.light);
        let page = rect(b1.x - 92.0, p.middle - 8.0, b1.x - 26.0, p.middle + 8.0);
        let fade = card.fade;
        card.fill(page, 5.0, side.theme.surface.alpha(fade));
        card.ring(
            page,
            [5.0; 4],
            1.0,
            side.theme.on_surface.alpha(0.15 * fade),
        );
        let pill = rect(b1.x - 86.0, p.middle - 3.5, b1.x - 68.0, p.middle + 3.5);
        card.fill(pill, 3.5, side.theme.primary.alpha(fade));
        for (k, c) in side.marks.iter().enumerate() {
            let center = card.at(b1.x - 56.0 + 9.0 * k as f32, p.middle);
            dot(card, center, 3.0, c.alpha(fade));
        }
    }

    /// The open picker, over the part.
    pub(super) fn draw_schemes(&self, card: &mut Card, size: (f32, f32), config: &Config) {
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let [s0, _] = s;
        let title = card.at(s0.x + 14.0, s0.y + 16.0);
        card.write(
            "Colour Scheme",
            title,
            Align::Start,
            self.m.small(),
            card.ink(0.5),
        );
        let all = schemes::all();
        let (placed, headings) = cards(s, &all);
        for (title, y) in headings {
            let at = card.at(s0.x + 12.0, y);
            card.write(
                title,
                at,
                Align::Start,
                self.m.small() - 1.5,
                card.ink(0.45),
            );
        }
        let light = card.pen.theme.light;
        let fade = card.fade;
        for (i, r) in placed {
            let scheme = &overrides::apply(all[i].clone(), &config.theme.overrides);
            let side = scheme.side(light);
            let t = &side.theme;
            let [r0, r1] = r;
            card.fill(r, 9.0, t.surface.alpha(fade));
            let lit = self.lit(Hit::Scheme(i));
            let edge = if lit { 0.35 } else { 0.14 };
            card.ring(r, [9.0; 4], 1.0, t.on_surface.alpha(edge * fade));
            if scheme.name == config.theme.scheme {
                card.ring(r, [9.0; 4], 2.0, card.accent(1.0));
            }
            let h = r1.y - r0.y;
            let name = card.at(r0.x + 10.0, r0.y + 12.0);
            let size = self.m.small() - 0.5;
            card.write(
                &scheme.name,
                name,
                Align::Start,
                size,
                t.on_surface.alpha(fade),
            );
            let w = r1.x - r0.x;
            if h >= 48.0 {
                let line =
                    |y: f32, share: f32| rect(r0.x + 10.0, y, r0.x + 10.0 + w * share, y + 3.0);
                card.fill(line(r0.y + 23.0, 0.46), 1.5, t.on_surface.alpha(0.7 * fade));
                card.fill(line(r0.y + 30.0, 0.3), 1.5, t.on_surface.alpha(0.4 * fade));
            }
            let y = r1.y - 10.0;
            let pill = rect(r0.x + 10.0, y - 4.5, r0.x + 36.0, y + 4.5);
            card.fill(pill, 4.5, t.primary.alpha(fade));
            for (k, c) in side.marks.iter().enumerate() {
                let center = card.at(r1.x - 14.0 - 11.0 * (2 - k) as f32, y);
                dot(card, center, 3.6, c.alpha(fade));
            }
        }
    }
}

fn dot(card: &mut Card, center: Point, r: f32, color: Rgba) {
    card.scene.push(Circle { center, r, color });
}
