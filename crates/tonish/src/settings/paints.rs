//! A colour that may follow the scheme: on its row, the scheme's colour
//! first, which a press goes back to, and a button with the colour of its
//! own, which opens a sheet of colours to pick one from.

use renderer::{Circle, Point, Rgba, Shape};

use super::draw::Card;
use super::layout::{Hit, Placed, contains, rect};
use super::*;
use crate::changes::Value;
use crate::config::Config;
use crate::widgets::Align;

/// The button's width, beside the scheme's swatch.
pub(super) const BUTTON_W: f32 = 64.0;
const CELL: f32 = 26.0;
const COLUMNS: usize = 12;
const DOT: f32 = 9.0;

/// tonish's own colours and greys first, then twelve hues from light to
/// deep.
fn palette() -> Vec<Rgba> {
    let mut out: Vec<Rgba> = [
        0xc9a96e, 0x7fa7d9, 0x8fbf7f, 0xd9b45a, 0xd9665a, 0xb39ddb, 0xe8e3d8, 0xffffff, 0xbdbdbd,
        0x8a8a8a, 0x5a5a5a, 0x2a2a2a,
    ]
    .into_iter()
    .map(|hex| Rgba::from_hex(hex, 1.0))
    .collect();
    for light in [0.8, 0.68, 0.56, 0.42] {
        for i in 0..COLUMNS {
            out.push(hsl(i as f32 * 30.0, 0.6, light));
        }
    }
    out
}

fn hsl(h: f32, s: f32, l: f32) -> Rgba {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let byte = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    Rgba::from_hex(byte(r) << 16 | byte(g) << 8 | byte(b), 1.0)
}

pub(super) fn sheet_height() -> f32 {
    let rows = palette().len().div_ceil(COLUMNS) as f32;
    30.0 + rows * CELL + 10.0
}

pub(super) fn sheet_width() -> f32 {
    COLUMNS as f32 * CELL + 20.0
}

/// Each colour's place in the open sheet.
pub(super) fn cells([s0, _]: [Point; 2]) -> Vec<(Rgba, [Point; 2])> {
    (palette().into_iter().enumerate())
        .map(|(i, c)| {
            let (x, y) = (
                s0.x + 10.0 + (i % COLUMNS) as f32 * CELL,
                s0.y + 30.0 + (i / COLUMNS) as f32 * CELL,
            );
            (c, rect(x, y, x + CELL, y + CELL))
        })
        .collect()
}

/// The colour at `local` in the open sheet, by its place.
pub(super) fn paint_at(sheet: [Point; 2], local: (f32, f32)) -> Option<usize> {
    cells(sheet).iter().position(|&(_, r)| contains(r, local))
}

/// On row `p`: the scheme's swatch and the button, from the row's end.
pub(super) fn paint_rects(p: &Placed) -> ([Point; 2], [Point; 2]) {
    let x1 = p.group[1].x - p.m.inset();
    let button = rect(x1 - BUTTON_W, p.middle - 11.0, x1, p.middle + 11.0);
    let x = x1 - BUTTON_W - 8.0 - SWATCH / 2.0;
    let half = SWATCH / 2.0;
    let swatch = rect(x - half, p.middle - 11.0, x + half, p.middle + 11.0);
    (swatch, button)
}

impl Settings {
    /// A press on `hit` while the sheet for row `path` is open.
    pub(super) fn press_paint(&mut self, path: &'static str, hit: Option<Hit>) -> Response {
        match hit {
            Some(Hit::Paint(i)) => {
                self.painting = None;
                match palette().get(i) {
                    Some(&c) => {
                        Response::Change(vec![(path, Value::Text(crate::config::color_text(c)))])
                    }
                    None => Response::Redraw,
                }
            }
            Some(Hit::Sheet) => Response::Nothing,
            _ => {
                self.painting = None;
                Response::Redraw
            }
        }
    }

    /// Row `p`'s control: the scheme's colour by `role`, ringed while the
    /// setting follows it; then the button in the colour of its own, ringed
    /// while it has one.
    pub(super) fn draw_paint(&self, card: &mut Card, p: &Placed, role: &str, value: &Value) {
        let theme = card.pen.theme;
        let scheme = theme.role(role).unwrap_or(theme.on_surface);
        let own = crate::config::parse_color(value.text());
        let (swatch, button) = paint_rects(p);
        let center = |[a, b]: [Point; 2]| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let c = center(swatch);
        let dot = Circle {
            center: card.at(c.x, c.y),
            r: SWATCH_R,
            color: scheme.alpha(card.fade),
        };
        card.scene.push(dot);
        card.scene
            .push(Circle { r: SWATCH_R, ..dot }.outline(1.0, card.ink(0.22)));
        let ring = match (own.is_none(), self.lit(Hit::Segment(p.row.path, 0))) {
            (true, _) => Some(card.accent(1.0)),
            (false, true) => Some(card.ink(0.5)),
            _ => None,
        };
        if let Some(ring) = ring {
            let r = SWATCH_R + 3.0;
            card.scene.push(Circle { r, ..dot }.outline(1.5, ring));
        }
        // Without a colour of its own, an empty well rather than the
        // scheme's, which the swatch before it shows already.
        let lit = self.lit(Hit::PaintButton(p.row.path)) || self.painting == Some(p.row.path);
        card.fill(button, 11.0, card.ink(if lit { 0.1 } else { 0.06 }));
        let [b0, b1] = button;
        let well = rect(b0.x + 4.0, b0.y + 4.0, b1.x - 22.0, b1.y - 4.0);
        match own {
            Some(c) => card.fill(well, 7.0, c.alpha(card.fade)),
            None => card.ring(well, [7.0; 4], 1.0, card.ink(0.3)),
        }
        if own.is_some() {
            card.ring(button, [11.0; 4], 1.5, card.accent(1.0));
        }
        // The sound's lists of devices have the same, and open alike.
        let side = 14.0;
        let c = card.at(b1.x - 12.0, (b0.y + b1.y) / 2.0);
        let px = (side * card.pen.scale).round() as usize;
        let pixmap = crate::widgets::sound::pictures::pixmap(
            crate::widgets::sound::pictures::Picture::Updown,
            px,
            card.ink(0.6),
        );
        let at = Point::new(c.x - side / 2.0, c.y - side / 2.0);
        card.scene
            .push(renderer::Bitmap::new(pixmap, at, card.pen.scale, 1.0));
    }

    /// The open sheet of colours, over the page, the one set ringed.
    pub(super) fn draw_paints(&self, card: &mut Card, size: (f32, f32), config: &Config) {
        let Some(path) = self.painting else {
            return;
        };
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let [s0, _] = s;
        let title = card.at(s0.x + 14.0, s0.y + 16.0);
        card.write("Colour", title, Align::Start, self.m.small(), card.ink(0.5));
        let set = row_of(path).and_then(|r| crate::config::parse_color((r.get)(config).text()));
        for (i, (c, r)) in cells(s).into_iter().enumerate() {
            let [a, b] = r;
            let center = card.at((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let dot = Circle {
                center,
                r: DOT,
                color: c.alpha(card.fade),
            };
            card.scene.push(dot);
            card.scene
                .push(Circle { r: DOT, ..dot }.outline(1.0, card.ink(0.18)));
            let ring = if set == Some(c) {
                Some(card.accent(1.0))
            } else if self.lit(Hit::Paint(i)) {
                Some(card.ink(0.55))
            } else {
                None
            };
            if let Some(ring) = ring {
                card.scene.push(
                    Circle {
                        r: DOT + 3.0,
                        ..dot
                    }
                    .outline(1.5, ring),
                );
            }
        }
    }
}
