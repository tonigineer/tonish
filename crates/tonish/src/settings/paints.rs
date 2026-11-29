//! A colour that may follow the scheme: on its row, the scheme's colour
//! first, which a press goes back to, and a button with the colour it has
//! instead, which opens a sheet of colours to pick one from: the scheme's,
//! which follow it, the same made stronger, hues that sit with it, and the
//! user's own, with the picker of any colour under them, in `mixer.rs`.

use std::ops::Range;

use renderer::{Circle, Point, Rgba, Shape};

use super::draw::Card;
use super::layout::{Hit, Placed, contains, rect};
use super::mixer::{self, Hsv, Picker};
use super::*;
use crate::changes::Value;
use crate::config::{Config, Paint, Role, paint_text, parse_paint};
use crate::icons::symbols::Symbol;
use crate::theme::Theme;
use crate::widgets::Align;

/// The button's width, beside the scheme's swatch.
pub(super) const BUTTON_W: f32 = 64.0;
const CELL: f32 = 26.0;
const COLUMNS: usize = 12;
const DOT: f32 = 9.0;
/// In from the sheet's sides: its cells, and its sections' titles.
const SIDE: (f32, f32) = (10.0, 14.0);
/// Over the first section; down from a section's start, the middle of its
/// title and its cells; and under the last section's cells.
const PAD: f32 = 2.0;
const TITLE: (f32, f32) = (14.0, 26.0);
const FOOT: f32 = 10.0;
/// The + beside Yours, and the room over the picker under Yours.
const PLUS: f32 = 7.0;
const GAP: f32 = 4.0;

/// A part of the sheet: its title, what it says of itself at the title
/// line's end, and the colours it offers, each as a press on it sets it.
struct Section {
    title: &'static str,
    note: &'static str,
    paints: Vec<Paint>,
}

/// The scheme's colours the sheet offers: those it colours things with,
/// not the text's, which every grey in the window already is.
const ROLES: [Role; 5] = [
    Role::Accent,
    Role::Second,
    Role::Alert,
    Role::Good,
    Role::Bad,
];

/// The sheet's sections, in order, made from the scheme `theme` as it is
/// drawn, so that a new scheme offers its own at once: its colours, which
/// follow it; the same made stronger, which a scheme of faint or alike
/// colours, as gta-vi's, needs; twelve hues at the accent's lightness and
/// twelve deeper, which sit with it; and the user's own, `palette`.
fn sections(theme: &Theme, palette: &[Rgba]) -> Vec<Section> {
    let stronger = ROLES.map(|r| {
        let (h, s, l) = Hsv::of(r.of(theme)).hsl();
        Paint::Own(Hsv::from_hsl(h, (s * 2.6 + 0.15).min(1.0), l).rgba())
    });
    // Kept off the ends, where the hues fade into white or black, so that
    // they show on any panel, whatever the accent.
    let (_, _, light) = Hsv::of(theme.primary).hsl();
    let light = light.clamp(0.35, 0.75);
    let hue = |i: usize, s: f32, l: f32| Paint::Own(Hsv::from_hsl(i as f32 * 30.0, s, l).rgba());
    let hues = move |s: f32, l: f32| (0..COLUMNS).map(move |i| hue(i, s, l));
    vec![
        Section {
            title: "Scheme",
            note: "follows it",
            paints: ROLES.map(Paint::Role).to_vec(),
        },
        Section {
            title: "Stronger",
            note: "",
            paints: stronger.to_vec(),
        },
        Section {
            title: "At the accent's lightness",
            note: "",
            paints: hues(0.5, light).chain(hues(0.55, light - 0.14)).collect(),
        },
        Section {
            title: "Yours",
            note: "",
            paints: palette.iter().copied().map(Paint::Own).collect(),
        },
    ]
}

/// The open sheet as laid out in its box: each section's title, its note
/// and the middle of their line, each colour's cell, in order, which of
/// them are the user's own, the + at the end of Yours's title line, the
/// picker under them while it is open, and how high it all is. Drawing and
/// finding what a press is on both read it, so that the two never drift
/// apart.
pub(super) struct Sheet {
    pub(super) titles: Vec<(&'static str, &'static str, Point)>,
    pub(super) cells: Vec<(Paint, [Point; 2])>,
    pub(super) yours: Range<usize>,
    pub(super) plus: [Point; 2],
    pub(super) picker: Option<Picker>,
    pub(super) height: f32,
}

/// The sheet in `theme` with the user's `palette`, laid out in the box
/// `[s0, s1]`, with the picker of any colour where `mixing`.
pub(super) fn sheet_cells(
    theme: &Theme,
    palette: &[Rgba],
    mixing: bool,
    [s0, s1]: [Point; 2],
) -> Sheet {
    let mut laid = Sheet {
        titles: Vec::new(),
        cells: Vec::new(),
        yours: 0..0,
        plus: [s0; 2],
        picker: None,
        height: 0.0,
    };
    let mut y = s0.y + PAD;
    for section in sections(theme, palette) {
        let middle = y + TITLE.0;
        laid.titles.push((
            section.title,
            section.note,
            Point::new(s0.x + SIDE.1, middle),
        ));
        let top = y + TITLE.1;
        let rows = section.paints.len().div_ceil(COLUMNS);
        for (i, paint) in section.paints.into_iter().enumerate() {
            let x = s0.x + SIDE.0 + (i % COLUMNS) as f32 * CELL;
            let y = top + (i / COLUMNS) as f32 * CELL;
            laid.cells.push((paint, rect(x, y, x + CELL, y + CELL)));
        }
        y = top + rows as f32 * CELL;
    }
    // Yours, the last section.
    laid.yours = laid.cells.len() - palette.len()..laid.cells.len();
    // Over the last column, where the user's colours end once there are
    // as many as are kept.
    if let Some(&(_, _, at)) = laid.titles.last() {
        let x = s0.x.max(s1.x - SIDE.0 - CELL);
        laid.plus = rect(x, at.y - CELL / 2.0, x + CELL, at.y + CELL / 2.0);
    }
    if mixing {
        // In line with the dots and the titles rather than the cells.
        let (picker, bottom) = mixer::lay(s0.x + SIDE.1, s1.x - SIDE.1, y + GAP);
        laid.picker = Some(picker);
        y = bottom;
    }
    laid.height = y + FOOT - s0.y;
    laid
}

pub(super) fn sheet_width() -> f32 {
    COLUMNS as f32 * CELL + 2.0 * SIDE.0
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
    /// The colours the window was last drawn in, which most of the sheet's
    /// are made from, for a press, which has no pen.
    pub(super) fn scheme(&self) -> Theme {
        self.theme.clone().unwrap_or_else(Theme::builtin)
    }

    /// The open sheet laid out in its box `sheet`.
    pub(super) fn laid_sheet(&self, sheet: [Point; 2]) -> Sheet {
        let mixing = self.mixing.is_some();
        sheet_cells(&self.scheme(), &self.palette, mixing, sheet)
    }

    pub(super) fn sheet_height(&self) -> f32 {
        self.laid_sheet([Point::new(0.0, 0.0); 2]).height
    }

    /// What is at `local` in the open sheet `sheet`.
    pub(super) fn paint_hit(&self, sheet: [Point; 2], local: (f32, f32)) -> Hit {
        let laid = self.laid_sheet(sheet);
        if contains(laid.plus, local) {
            return Hit::AnyColour;
        }
        if let Some(hit) = laid.picker.and_then(|p| p.hit(local)) {
            return hit;
        }
        (laid.cells.iter())
            .position(|&(_, r)| contains(r, local))
            .map_or(Hit::Sheet, Hit::Paint)
    }

    /// Closes the sheet, and the picker in it.
    pub(super) fn close_paints(&mut self) {
        self.painting = None;
        self.close_mixer();
    }

    /// A press on `hit` at `local`, in a window `size` large, while the
    /// sheet for row `path` is open.
    pub(super) fn press_paint(
        &mut self,
        path: &'static str,
        hit: Option<Hit>,
        local: (f32, f32),
        size: (f32, f32),
        config: &Config,
    ) -> Response {
        let sheet = self.sheet(size);
        let laid = self.laid_sheet(sheet);
        match hit {
            // One of the user's own while the picker is open goes into it,
            // and the sheet stays open, where Keep among yours then reads
            // Remove from yours.
            Some(Hit::Paint(i)) if self.mixing.is_some() && laid.yours.contains(&i) => {
                let (paint, _) = laid.cells[i];
                if let Paint::Own(c) = paint {
                    self.mixing = Some(Hsv::of(c));
                }
                Response::Change(vec![(path, Value::Text(paint_text(paint)))])
            }
            Some(Hit::Paint(i)) => {
                self.close_paints();
                match laid.cells.get(i) {
                    Some(&(paint, _)) => {
                        Response::Change(vec![(path, Value::Text(paint_text(paint)))])
                    }
                    None => Response::Redraw,
                }
            }
            Some(Hit::AnyColour) => self.toggle_mixer(path, config),
            Some(Hit::Mix(part)) => self.press_mix(part, local, sheet),
            Some(Hit::HexField) => self.press_hex(path, local, sheet),
            Some(Hit::Keep) => self.keep(config),
            Some(Hit::Sheet) => Response::Nothing,
            _ => {
                self.close_paints();
                Response::Redraw
            }
        }
    }

    /// Row `p`'s control: the scheme's colour by `role`, ringed while the
    /// setting follows it; then the button in the colour it has instead,
    /// one of the scheme's others or its own, ringed while it has one.
    pub(super) fn draw_paint(&self, card: &mut Card, p: &Placed, role: &str, value: &Value) {
        let theme = card.pen.theme;
        let scheme = theme.role(role).unwrap_or(theme.on_surface);
        let own = match parse_paint(value.text()).unwrap_or_default() {
            Paint::Scheme => None,
            Paint::Role(role) => Some(role.of(theme)),
            Paint::Own(c) => Some(c),
        };
        // As the picker moves, before it is let go and sets it.
        let mixed = self.mixing.filter(|_| self.painting == Some(p.row.path));
        let own = mixed.map(|hsv| hsv.rgba()).or(own);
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
        let c = card.at(b1.x - 12.0, (b0.y + b1.y) / 2.0);
        let ink = card.ink(0.6);
        card.icon(Symbol::ChevronsUpDown, c, 14.0, ink);
    }

    /// The open sheet of colours, over the part, the one set ringed.
    pub(super) fn draw_paints(&mut self, card: &mut Card, size: (f32, f32), config: &Config) {
        let Some(path) = self.painting else {
            return;
        };
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let theme = card.pen.theme;
        let laid = sheet_cells(theme, &self.palette, self.mixing.is_some(), s);
        let [_, s1] = s;
        for (title, note, at) in laid.titles {
            let (start, end) = (card.at(at.x, at.y), card.at(s1.x - SIDE.1, at.y));
            card.write(title, start, Align::Start, self.m.small(), card.ink(0.5));
            let small = self.m.small() * 0.95;
            card.write(note, end, Align::End, small, card.ink(0.35));
        }
        self.draw_plus(card, laid.plus);
        if let Some(picker) = laid.picker {
            self.draw_mixer(card, picker, config);
        }
        let set = row_of(path).and_then(|r| parse_paint((r.get)(config).text()));
        for (i, (paint, r)) in laid.cells.into_iter().enumerate() {
            let c = paint.resolve(theme, theme.on_surface);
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
            let ring = if set == Some(paint) {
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

    /// The + beside Yours, which opens the picker of any colour, ringed in
    /// the accent while it is open.
    fn draw_plus(&self, card: &mut Card, [a, b]: [Point; 2]) {
        let c = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let ring = Circle {
            center: card.at(c.x, c.y),
            r: PLUS,
            color: Rgba::from_hex(0, 0.0),
        };
        let edge = if self.mixing.is_some() {
            card.accent(1.0)
        } else if self.lit(Hit::AnyColour) {
            card.ink(0.6)
        } else {
            card.ink(0.35)
        };
        card.scene.push(ring.outline(1.0, edge));
        let (arm, half) = (PLUS * 0.5, 0.6);
        let ink = card.ink(0.7);
        card.fill(
            rect(c.x - arm, c.y - half, c.x + arm, c.y + half),
            half,
            ink,
        );
        card.fill(
            rect(c.x - half, c.y - arm, c.x + half, c.y + arm),
            half,
            ink,
        );
    }
}
