//! A colour that may follow the scheme: on its row, the scheme's colour
//! first, which a press goes back to, and a button with the colour it has
//! instead, which opens a sheet of colours to pick one from: the scheme's,
//! which follow it, the same made stronger, hues that sit with it, and the
//! user's own, with the picker of any colour under them, in `mixer.rs`.
//!
//! A badge's colour is one too, on a row of its own: a tile with the badge
//! on its icon in that colour, and one button that names the colour and
//! opens the sheet, whose first section is tonish's colour for the badge.

use std::ops::Range;
use std::sync::LazyLock;

use renderer::{Circle, Point, Rgba, Shape};

use super::draw::Card;
use super::layout::{Hit, Placed, contains, picker_rect, rect, tile_rect};
use super::mixer::{self, Hsv, Picker};
use super::*;
use crate::changes::Value;
use crate::config::{BadgeColors, Config, Paint, Role, color_text, paint_text, parse_paint};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::panel::Orientation;
use crate::theme::Theme;
use crate::theme::schemes::{self, Scheme};
use crate::widgets::Align;
use crate::widgets::icon_badge::{self, Inside};

/// The colour a paint row whose scheme's colour is `role` shows while it
/// follows the scheme: the role's, or a colour of its own.
pub(super) fn scheme_colour(theme: &Theme, role: &str) -> Rgba {
    theme.role(role).unwrap_or(theme.on_surface)
}

/// Whether a paint row whose scheme's colour is `role` colours what lies
/// behind, as a tile or a track does. Only such a row is offered
/// [`BACKGROUNDS`]: a text or a mark set to the bar's own colour would not
/// show on it.
pub(super) fn behind(role: &str) -> bool {
    matches!(
        Role::named(role),
        Some(Role::Surface | Role::Raised | Role::Shadow)
    )
}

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
/// The icon on a badge's tile, as a share of the tile: as large as leaves
/// its badge inside the tile at the shipped settings. A badge set far out
/// reaches past the tile, as it reaches past its icon on the bar.
const TILE_ICON: f32 = 0.6;

/// Each badge's colour as the shipped file sets it, tonish's own, which a
/// badge's row names and its sheet offers first. The file runs in Luau, so
/// once, the first time a badge's row is drawn.
static SHIPPED: LazyLock<BadgeColors> = LazyLock::new(|| Config::default().icons.badge_colors);

/// tonish's colour for a badge of `kind`.
fn shipped(kind: icon_badge::Kind) -> Paint {
    icon_badge::paint(&SHIPPED, kind)
}

/// The icon a badge of `kind` sits on, and what it holds there, for its
/// row's tile: as its widget draws it, with headphones for a device and
/// three for the count.
fn on_icon(kind: icon_badge::Kind) -> (Symbol, Inside) {
    use icon_badge::Kind;
    match kind {
        Kind::Vpn => (Symbol::Wifi(3), Inside::Symbol(Symbol::Shield)),
        Kind::Tailnet => (Symbol::Wifi(3), Inside::Symbol(Symbol::Tailnet)),
        Kind::Device => (Symbol::Bluetooth, Inside::Symbol(Symbol::Headphones)),
        Kind::News => (Symbol::Package, Inside::Nothing),
        Kind::Unseen => (Symbol::Bell, Inside::Digits("3".into())),
        Kind::PowerUnder | Kind::PowerOver => (Symbol::Gpu, Inside::Symbol(Symbol::Bolt)),
        Kind::Awake => (Symbol::Power, Inside::Symbol(Symbol::Cup)),
        Kind::BatteryCharging => (Symbol::Battery, Inside::Symbol(Symbol::Bolt)),
        Kind::BatteryLow => (Symbol::Battery, Inside::Letter('!')),
        Kind::BatteryFull => (Symbol::Battery, Inside::Symbol(Symbol::Check)),
        Kind::BatteryHeld => (Symbol::Battery, Inside::Symbol(Symbol::Shield)),
    }
}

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

/// The scheme's colours the sheet offers a row that colours what lies
/// behind, the outline with them, which a tile's edge takes.
pub(super) const BACKGROUNDS: [Role; 4] =
    [Role::Surface, Role::Raised, Role::Shadow, Role::Outline];

/// The sheet's sections, in order, made from the scheme `theme` as it is
/// drawn, so that a new scheme offers its own at once: for a badge,
/// tonish's colour for it, `shipped`; the scheme's colours, which follow
/// it; its backgrounds, which follow it too, for a row that colours what
/// lies `behind`; the same colours made stronger, which a scheme of faint
/// or alike colours, as gta-vi's, needs; twelve hues at the accent's
/// lightness and twelve deeper, which sit with it; and the user's own,
/// `palette`.
fn sections(theme: &Theme, palette: &[Rgba], shipped: Option<Paint>, behind: bool) -> Vec<Section> {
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
    let tonish = shipped.map(|paint| Section {
        title: "tonish's",
        note: "as it ships",
        paints: vec![paint],
    });
    let scheme = Section {
        title: "Scheme",
        note: "follows it",
        paints: ROLES.map(Paint::Role).to_vec(),
    };
    let backgrounds = behind.then(|| Section {
        title: "Backgrounds",
        note: "follows it",
        paints: BACKGROUNDS.map(Paint::Role).to_vec(),
    });
    tonish
        .into_iter()
        .chain([scheme])
        .chain(backgrounds)
        .chain([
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
        ])
        .collect()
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

/// The sheet in `theme` with the user's `palette`, tonish's colour first
/// for a badge, `shipped`, and the scheme's backgrounds for a row that
/// colours what lies `behind`, laid out in the box `[s0, s1]`, with the
/// picker of any colour where `mixing`.
pub(super) fn sheet_cells(
    theme: &Theme,
    palette: &[Rgba],
    shipped: Option<Paint>,
    behind: bool,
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
    for section in sections(theme, palette, shipped, behind) {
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
    /// The colours the window was last drawn in, for a press, which has no
    /// pen: those every sheet of colours but an override's is made from.
    pub(super) fn scheme(&self) -> Theme {
        self.theme.clone().unwrap_or_else(Theme::builtin)
    }

    /// The scheme's `light` side as its palette has it, which the
    /// overrides of that side are read from.
    pub(super) fn own_side(&self, light: bool) -> Theme {
        let side = |s: &Scheme| s.side(light).theme.clone();
        (self.own.as_ref()).map_or_else(|| side(&schemes::named(schemes::TONISH)), side)
    }

    /// The colours a row with `control` shows its paint in, and its sheet
    /// offers: an override's side of the scheme as its palette has it, and
    /// for any other row the window's.
    pub(super) fn colours_of(&self, control: Control) -> Theme {
        match control {
            Control::Override { light, .. } => self.own_side(light),
            _ => self.scheme(),
        }
    }

    /// The colours the open sheet offers.
    fn sheet_colours(&self) -> Theme {
        match self.painting.and_then(row_of) {
            Some(row) => self.colours_of(row.control),
            None => self.scheme(),
        }
    }

    /// The open sheet laid out in its box `sheet`.
    pub(super) fn laid_sheet(&self, sheet: [Point; 2]) -> Sheet {
        let mixing = self.mixing.is_some();
        sheet_cells(
            &self.sheet_colours(),
            &self.palette,
            self.badge_open().map(shipped),
            self.behind_open(),
            mixing,
            sheet,
        )
    }

    /// The badge whose row's sheet is open; none for any other row's.
    fn badge_open(&self) -> Option<icon_badge::Kind> {
        match row_of(self.painting?)?.control {
            Control::Badge(kind) => Some(kind),
            _ => None,
        }
    }

    /// Whether the row whose sheet is open colours what lies [`behind`].
    fn behind_open(&self) -> bool {
        (self.painting.and_then(row_of)).is_some_and(|r| match r.control {
            Control::Paint(role) => behind(role),
            Control::Override { role, .. } => behind(role.word()),
            _ => false,
        })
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

    /// Row `p`'s control: the scheme's colour by `role` in `theme`, ringed
    /// while the setting follows it; then the button in the colour it has
    /// instead, one of the scheme's others in `theme` or its own, ringed
    /// while it has one.
    pub(super) fn draw_paint(
        &self,
        card: &mut Card,
        p: &Placed,
        theme: &Theme,
        role: &str,
        value: &Value,
    ) {
        let scheme = scheme_colour(theme, role);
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

    /// Badge row `p`'s tile and button. The tile holds the badge of `kind`
    /// on its icon, in the colour `value` gives it and the look the icons'
    /// settings give, drawn by `icon_badge` as the bar draws it, so that
    /// the row can't show a badge the bar draws otherwise. The button names
    /// the colour beside a swatch of it.
    pub(super) fn draw_badge(
        &self,
        card: &mut Card,
        p: &Placed,
        kind: icon_badge::Kind,
        value: &Value,
    ) {
        let theme = card.pen.theme;
        let paint = parse_paint(value.text()).unwrap_or_default();
        // As the picker moves, before it is let go and sets it.
        let mixed = (self.mixing)
            .filter(|_| self.painting == Some(p.row.path))
            .map(|hsv| hsv.rgba());
        let color = mixed.unwrap_or_else(|| paint.resolve(theme, icon_badge::role(kind).of(theme)));
        let tile @ [t0, t1] = tile_rect(p);
        card.fill(tile, 8.0, theme.surface.alpha(card.fade));
        card.ring(tile, [8.0; 4], 1.0, card.ink(0.08));
        let c = card.at((t0.x + t1.x) / 2.0, (t0.y + t1.y) / 2.0);
        let (symbol, inside) = on_icon(kind);
        let side = self.m.badge_tile() * TILE_ICON;
        let from = card.scene.shapes.len();
        let rest = card.pen.icons.rest(theme);
        card.icon(symbol, c, side, rest);
        // The tile is no bar; one badge sits the same on either.
        let badges = vec![(inside, color)];
        icon_badge::stack(
            card.scene,
            card.pen,
            c,
            side,
            Orientation::Horizontal,
            badges,
        );
        card.scene.fade(from, card.fade);
        let button @ [b0, b1] = picker_rect(p);
        let lit = self.lit(Hit::PaintButton(p.row.path)) || self.painting == Some(p.row.path);
        card.fill(button, 8.0, card.ink(if lit { 0.1 } else { 0.06 }));
        let dot = Circle {
            center: card.at(b0.x + 16.0, p.middle),
            r: 6.0,
            color: color.alpha(card.fade),
        };
        card.scene.push(dot);
        card.scene.push(dot.outline(1.0, card.ink(0.22)));
        let words = mixed.map_or_else(|| self.named(paint, kind), color_text);
        let (start, size) = (b0.x + 30.0, self.m.small());
        // Short of the chevron: "Second, the scheme's" is wider than the
        // room in a monospace font.
        let words = (card.pen).fit_in(Family::Sans, &words, b1.x - 24.0 - start, size);
        let at = card.at(start, p.middle);
        card.write(&words, at, Align::Start, size, card.ink(0.85));
        let arrow = card.at(b1.x - 12.0, p.middle);
        let ink = card.ink(0.5);
        card.icon(Symbol::ChevronDown, arrow, self.m.small() + 1.0, ink);
    }

    /// A badge of `kind`'s colour `paint`, in words: tonish's, where it is
    /// the colour the badge ships in, whether set to it or never changed;
    /// one of the scheme's by its role; one of the user's own colours; or
    /// else its hex.
    fn named(&self, paint: Paint, kind: icon_badge::Kind) -> String {
        let scheme = |role: Role| {
            let word = role.word();
            format!("{}{}, the scheme's", word[..1].to_uppercase(), &word[1..])
        };
        match paint {
            _ if paint == shipped(kind) => "tonish's".into(),
            Paint::Scheme => scheme(icon_badge::role(kind)),
            Paint::Role(role) => scheme(role),
            Paint::Own(c) if self.palette.contains(&c) => "Yours".into(),
            Paint::Own(c) => color_text(c),
        }
    }

    /// The open sheet of colours, over the part, the one set ringed.
    pub(super) fn draw_paints(&mut self, card: &mut Card, size: (f32, f32), config: &Config) {
        let Some(path) = self.painting else {
            return;
        };
        let s = self.sheet(size);
        card.fill(s, 10.0, card.pen.theme.surface.alpha(card.fade));
        card.fill(s, 10.0, card.ink(0.05));
        let theme = &self.sheet_colours();
        let badge = self.badge_open();
        let mixing = self.mixing.is_some();
        let (shipped, behind) = (badge.map(shipped), self.behind_open());
        let laid = sheet_cells(theme, &self.palette, shipped, behind, mixing, s);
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
        // A badge at "scheme" takes the scheme's colour by what it means,
        // which the scheme's section offers by its role.
        let set = match (set, badge) {
            (Some(Paint::Scheme), Some(kind)) => Some(Paint::Role(icon_badge::role(kind))),
            _ => set,
        };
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
