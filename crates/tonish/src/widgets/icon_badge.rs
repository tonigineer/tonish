//! The badges on the corners of the bar's icons: an app that plays on the
//! speaker, a device on Bluetooth's rune, the VPN and Tailscale on the
//! network's picture, a power limit on the GPU's chip, unread news on the
//! updates' box, the count of unseen notifications on the bell, an app in
//! the tray that asks for attention, a cup on the power symbol while
//! tonish keeps the machine awake, on the battery a bolt while it
//! charges, an exclamation mark while it is low, a tick when it is full
//! and a shield while the charge limit holds it, and on Nextcloud's logo
//! in the tray a tick when it is synced, two arrows while it syncs, a
//! pause sign while its sync is paused, a slash while it is offline, an
//! exclamation mark at a warning and a cross at an error. Each is in the
//! colour of what it means, in the style `icons.badge_style` gives: a disc
//! in the colour, what it holds cut out of it in the bar's colour; a line
//! in the colour round the bar's, what it holds in the colour; or what it
//! holds alone, in the colour. In every style it is ringed by the bar's
//! colour, so that the icon's lines stop short of it rather than run into
//! it.
//!
//! A symbol in a badge is tonish's own bold drawing of it for that size
//! ([`badge::glyph`]), the same in every icon set. A symbol without one,
//! as the kinds of Bluetooth's devices, is the set's, filled, so that it
//! is in one tone too.
//!
//! Every badge sits on the one corner `icons.badge_corner` gives, and
//! several on one icon stack there, each peeking out from under the one
//! before, away from the icon along its bar: to the side on a bar along
//! the top or the bottom, and down or up on a bar down a side, where the
//! bar has no room to the side. [`stack`] places and draws them all, and
//! [`reach`] says how far they run past the icon, so that no widget places
//! a badge itself, they always match, and a change of their look reaches
//! every widget at once. "Icon badge" rather than "badge", which is the
//! hovers' in the code and the book.

use std::sync::Arc;

use renderer::{Bitmap, Pixmap, Point, Rgba, RoundedRect, Scene, Shape};

use super::Pen;
use crate::config::{BadgeColors, BadgeCorner, BadgeStyle, Paint, Role};
use crate::icons::badge;
use crate::icons::symbols::{self, Symbol, Symbols};
use crate::panel::Orientation;

/// What a disc holds, as a share of it across: the box of a set's symbol,
/// that of one of tonish's glyphs, whose ink then spans 0.72 of the disc,
/// and the size of a letter or of digits, to the em, whose capitals then
/// stand about as high as a symbol's ink.
const SYMBOL: f32 = 0.72;
const BOLD: f32 = 0.86;
const TEXT: f32 = 0.8;
/// A dot, which holds nothing, as a share of a badge.
const DOT: f32 = 0.6;
/// How far toward the bar's colour a faint badge goes, as the bell's
/// count under Do not disturb: mixed rather than translucent, so that the
/// icon's lines don't show through it where there is no ring.
const FAINT: f32 = 0.6;
/// How far each badge after the first in a stack peeks out from under the
/// one before, as a share of one across. One share for every stack, so
/// that the apps on the speaker, the devices on Bluetooth's rune and the
/// network's two fan out alike.
const PEEK: f32 = 0.75;

/// What a badge means, which gives it its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A VPN carrying the traffic, or Tailscale's exit node.
    Vpn,
    /// Tailscale up.
    Tailnet,
    /// A device connected over Bluetooth.
    Device,
    /// Unread news.
    News,
    /// Notifications unseen.
    Unseen,
    /// The GPU's power limit set under its default.
    PowerUnder,
    /// The GPU's power limit set over its default.
    PowerOver,
    /// tonish keeping the machine awake.
    Awake,
    /// The battery charging.
    BatteryCharging,
    /// The battery low, away from the mains.
    BatteryLow,
    /// The battery full on the mains.
    BatteryFull,
    /// The battery held at its charge limit.
    BatteryHeld,
    /// An app's files all synced.
    Synced,
    /// An app syncing its files.
    Syncing,
    /// An app's sync paused or offline: not syncing, with nothing wrong.
    SyncHeld,
    /// An app's sync with a warning.
    SyncWarning,
    /// An app's sync failed.
    SyncError,
}

/// What a badge holds.
pub(crate) enum Inside {
    Symbol(Symbol),
    /// An exclamation mark, drawn as the symbols are rather than written,
    /// so that it is as bold as they are.
    Bang,
    Letter(char),
    /// An app's own icon, in its own colours, drawn as large as the disc:
    /// painted the badge's colour, it would no longer tell which app it is.
    Bitmap(Arc<Pixmap>),
    /// A count, which widens the disc into a pill.
    Digits(String),
    /// Nothing: a dot, smaller than a badge.
    Nothing,
    /// An app's icon still being drawn: nothing for the moment, but its
    /// place in the stack, so that the badges after it don't move when it
    /// comes.
    Coming,
}

/// The middle of a badge on `corner` of an icon in a box `side` square
/// round `c`, by the ink's height, which every set and style spans alike.
pub(crate) fn corner(c: Point, side: f32, corner: BadgeCorner) -> Point {
    let high = side * symbols::INK;
    let y = match corner {
        BadgeCorner::TopLeft | BadgeCorner::TopRight => -0.38,
        BadgeCorner::BottomLeft | BadgeCorner::BottomRight => 0.32,
    };
    Point::new(c.x + high * 0.44 * across(corner), c.y + high * y)
}

/// Which way to the side `corner` lies from the icon's middle: 1 to the
/// right, −1 to the left.
fn across(corner: BadgeCorner) -> f32 {
    match corner {
        BadgeCorner::TopLeft | BadgeCorner::BottomLeft => -1.0,
        BadgeCorner::TopRight | BadgeCorner::BottomRight => 1.0,
    }
}

/// Which way up or down `corner` lies from the icon's middle: 1 down, −1
/// up.
fn down(corner: BadgeCorner) -> f32 {
    match corner {
        BadgeCorner::TopLeft | BadgeCorner::TopRight => -1.0,
        BadgeCorner::BottomLeft | BadgeCorner::BottomRight => 1.0,
    }
}

/// Which way a stack on `corner` fans out, one long: away from the icon
/// along its bar, since a bar has room for more than one badge only along
/// itself.
fn fan(corner: BadgeCorner, orientation: Orientation) -> Point {
    match orientation {
        Orientation::Horizontal => Point::new(across(corner), 0.0),
        Orientation::Vertical => Point::new(0.0, down(corner)),
    }
}

/// The middle of the first badge of a stack on `corner` of an icon in a
/// box `side` square round `c`: the corner's, moved toward it by the
/// offset, along the bar and across it alike.
fn first(icons: &Symbols, c: Point, side: f32, corner: BadgeCorner) -> Point {
    let at = self::corner(c, side, corner);
    let out = scaled(icons, side, icons.badge_offset);
    Point::new(at.x + out * across(corner), at.y + out * down(corner))
}

/// A badge's disc across on an icon in a box `side` square, as drawn.
pub(crate) fn size(icons: &Symbols, side: f32) -> f32 {
    icons.badge_size * side
}

/// The ring round a badge on an icon in a box `side` square, as drawn.
pub(crate) fn border(icons: &Symbols, side: f32) -> f32 {
    scaled(icons, side, icons.badge_border)
}

/// `px` of a setting's pixels on an icon in a box `side` square, as drawn:
/// the settings' pixels are at the icons' size, and grow with the icon as a
/// widget is scaled to fit its bar or zoomed, so that a badge keeps its
/// look.
fn scaled(icons: &Symbols, side: f32, px: f32) -> f32 {
    px * side / icons.side
}

/// How far a stack of `n` badges on the icons' corner reaches past its
/// icon's box, `side` across, before it and after it along a bar of
/// `orientation`, ring and all, with a tenth of the ink's height for room
/// past it: what a widget leaves round the icon. Along the top or the
/// bottom, a stack on a right corner reaches only after it, and on a left
/// one only before it; down a side, one on a bottom corner only after it,
/// and on a top one only before it.
pub(crate) fn reach(icons: &Symbols, side: f32, orientation: Orientation, n: usize) -> (f32, f32) {
    if n == 0 {
        return (0.0, 0.0);
    }
    let corner = icons.badge_corner;
    let fan = fan(corner, orientation);
    let at = first(icons, Point::new(0.0, 0.0), side, corner);
    // How far out the first lies the way the stack fans.
    let out = at.x * fan.x + at.y * fan.y;
    let room = 0.1 * side * symbols::INK;
    let d = size(icons, side);
    let first = out + d / 2.0 + border(icons, side) + room - side / 2.0;
    let reach = (first + (n - 1) as f32 * d * PEEK).max(0.0);
    if fan.x + fan.y < 0.0 {
        (reach, 0.0)
    } else {
        (0.0, reach)
    }
}

/// The colour of a badge of `kind`, as `icons.badge_colors` has it.
pub(crate) fn color(pen: &Pen, kind: Kind) -> Rgba {
    let paint = paint(&pen.icons.badge_colors, kind);
    paint.resolve(pen.theme, role(kind).of(pen.theme))
}

/// What `colors` sets a badge of `kind` to.
pub(crate) fn paint(colors: &BadgeColors, kind: Kind) -> Paint {
    match kind {
        Kind::Vpn => colors.vpn,
        Kind::Tailnet => colors.tailnet,
        Kind::Device => colors.device,
        Kind::News => colors.news,
        Kind::Unseen => colors.unseen,
        Kind::PowerUnder => colors.power_under,
        Kind::PowerOver => colors.power_over,
        Kind::Awake => colors.awake,
        Kind::BatteryCharging => colors.battery_charging,
        Kind::BatteryLow => colors.battery_low,
        Kind::BatteryFull => colors.battery_full,
        Kind::BatteryHeld => colors.battery_held,
        Kind::Synced => colors.synced,
        Kind::Syncing => colors.syncing,
        Kind::SyncHeld => colors.sync_held,
        Kind::SyncWarning => colors.sync_warning,
        Kind::SyncError => colors.sync_error,
    }
}

/// The scheme's colour a badge of `kind` takes at "scheme", by what it
/// means.
pub(crate) fn role(kind: Kind) -> Role {
    match kind {
        Kind::Vpn | Kind::BatteryFull | Kind::Synced => Role::Good,
        Kind::Tailnet | Kind::BatteryHeld | Kind::SyncHeld => Role::Second,
        Kind::Device | Kind::BatteryCharging | Kind::Syncing => Role::Accent,
        Kind::News | Kind::PowerUnder | Kind::Awake | Kind::SyncWarning => Role::Alert,
        Kind::Unseen | Kind::PowerOver | Kind::BatteryLow | Kind::SyncError => Role::Bad,
    }
}

/// `color` as a faint badge shows it, such as the bell's count under Do not
/// disturb.
pub(crate) fn faint(pen: &Pen, color: Rgba) -> Rgba {
    color.mix(pen.theme.surface, FAINT)
}

/// Soft colours for things without one of their own, which say nothing of
/// what they mark, as the scheme's good, bad and alert colours would.
pub(crate) const HUES: [u32; 8] = [
    0xd98c7a, 0xc9a96e, 0x86bf94, 0x8fb4c9, 0xb49ad9, 0xd9b45a, 0x7fc9c0, 0xd97fa8,
];

/// A colour of its own for an app, from its name, for its letter's tile
/// in the launcher and its badge on the speaker where its theme has no
/// icon.
pub(crate) fn hue(name: &str) -> Rgba {
    let h = (name.bytes()).fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    Rgba::from_hex(HUES[h as usize % HUES.len()], 1.0)
}

/// The badges of an icon in a box `side` square round `c`, each holding
/// what it holds in its colour, on the icons' corner, on a bar of
/// `orientation`.
pub(crate) fn stack(
    scene: &mut Scene,
    pen: &mut Pen,
    c: Point,
    side: f32,
    orientation: Orientation,
    badges: Vec<(Inside, Rgba)>,
) {
    let corner = pen.icons.badge_corner;
    stack_on(scene, pen, c, side, corner, orientation, badges);
}

/// [`stack`] on `corner` rather than the icons' corner, for a badge that
/// gives way to something else of the widget's that holds that corner, as
/// the updates' news dot gives way to their count.
///
/// The first lies on top in the corner, and each after it under the one
/// before, peeking out from under it away from the icon along the bar, as
/// a hand of cards fans out.
pub(crate) fn stack_on(
    scene: &mut Scene,
    pen: &mut Pen,
    c: Point,
    side: f32,
    corner: BadgeCorner,
    orientation: Orientation,
    badges: Vec<(Inside, Rgba)>,
) {
    let start = first(&pen.icons, c, side, corner);
    let step = size(&pen.icons, side) * PEEK;
    let fan = fan(corner, orientation);
    for (i, (inside, color)) in badges.into_iter().enumerate().rev() {
        let out = i as f32 * step;
        let at = Point::new(start.x + out * fan.x, start.y + out * fan.y);
        draw(scene, pen, at, side, inside, color);
    }
}

/// A badge round `at` on an icon in a box `side` square, as drawn, in
/// `color`, holding `inside`.
fn draw(scene: &mut Scene, pen: &mut Pen, at: Point, side: f32, inside: Inside, color: Rgba) {
    if matches!(inside, Inside::Coming) {
        return;
    }
    let surface = pen.theme.surface;
    let icons = &pen.icons;
    let border = border(icons, side);
    let mut d = size(icons, side);
    // A dot holds nothing to show the colour by, and an app's icon is in
    // its own colours, so both stay as they are filled.
    let style = match inside {
        Inside::Nothing | Inside::Bitmap(_) => BadgeStyle::Filled,
        _ => icons.badge_style,
    };
    if matches!(inside, Inside::Nothing) {
        d *= DOT;
    }
    // With no disc round it, a symbol takes the disc's room.
    let (symbol_box, glyph_box) = if style == BadgeStyle::Symbol {
        (d, d)
    } else {
        (d * SYMBOL, d * BOLD)
    };
    let scale = pen.scale;
    let glyph = match inside {
        Inside::Symbol(symbol) => badge::glyph(symbol),
        Inside::Bang => Some(badge::BANG),
        _ => None,
    };
    let at = match glyph {
        Some(_) => badge::seat(at, glyph_box, scale),
        None => at,
    };
    let text = d * TEXT;
    // At most half the badge, where the line would close up its middle.
    let line = scaled(icons, side, icons.badge_outline).min(d / 2.0);
    let r = icons.badge_roundness * d / 2.0;
    // A pill as wide as the digits, with half its height for room, and as
    // wide as high for one, as every other badge is, whose room a digit
    // takes in a font with wide figures, such as DejaVu Sans.
    let w = match &inside {
        Inside::Digits(n) if n.chars().count() > 1 => (pen.width(n, text) + d * 0.5).max(d),
        _ => d,
    };
    let disc = |out: f32, color: Rgba| RoundedRect {
        p0: Point::new(at.x - w / 2.0 - out, at.y - d / 2.0 - out),
        p1: Point::new(at.x + w / 2.0 + out, at.y + d / 2.0 + out),
        radii: [(r + out).max(0.0); 4],
        color,
    };
    // The ring, and the bar's colour inside a badge that isn't filled, so
    // that the icon's lines don't show through it.
    if border > 0.0 || style != BadgeStyle::Filled {
        scene.push(disc(border, surface));
    }
    let ink = match style {
        BadgeStyle::Filled => {
            scene.push(disc(0.0, color));
            surface
        }
        // Inside the badge's edge rather than centred on it, so that it is
        // as large in every style.
        BadgeStyle::Outlined => {
            scene.push(disc(-line / 2.0, color).outline(line, color));
            color
        }
        BadgeStyle::Symbol => color,
    };
    let mut write = |scene: &mut Scene, line: &str| {
        let mid = Point::new(at.x, at.y - pen.capitals(0.0, text));
        pen.text(scene, line, mid, text, ink);
    };
    match inside {
        Inside::Letter(letter) => write(scene, &letter.to_uppercase().collect::<String>()),
        Inside::Digits(n) => write(scene, &n),
        Inside::Symbol(symbol) => match glyph {
            Some(glyph) => glyph.draw(scene, at, glyph_box, scale, ink),
            None => pen.filled_icon(scene, symbol, at, symbol_box, ink),
        },
        Inside::Bang => badge::BANG.draw(scene, at, glyph_box, scale, ink),
        Inside::Bitmap(pixmap) => {
            let (w, h) = pixmap.size();
            let p0 = Point::new(
                at.x - w as f32 / pen.scale / 2.0,
                at.y - h as f32 / pen.scale / 2.0,
            );
            scene.push(Bitmap::new(pixmap, p0, pen.scale, 1.0));
        }
        Inside::Nothing | Inside::Coming => {}
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::*;
    use crate::config::{BadgeColors, Paint};
    use crate::icons::badge::Glyph;
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::{Drawn, IconStyle, drawn};
    use crate::testing::with_pen;
    use crate::theme::Theme;

    /// An icon's box large enough that the ring is pixels across, round the
    /// middle of a picture with room for its badge.
    const SIDE: f32 = 80.0;
    const PICTURE: (f32, f32) = (120.0, 120.0);

    fn at() -> Point {
        Point::new(60.0, 60.0)
    }

    fn lilac() -> Rgba {
        Rgba::from_hex(0xb39ddb, 1.0)
    }

    fn surface() -> Rgba {
        Theme::builtin().surface
    }

    /// A badge holding `inside`, its disc in `color`, with the pen's icons
    /// as `set` leaves them: its shapes, what the CPU draws of them, and the
    /// icons among them.
    fn badge(
        set: impl FnOnce(&mut Symbols),
        inside: Inside,
        color: Rgba,
    ) -> (Scene, Picture, Vec<Drawn>) {
        with_pen(|pen| {
            set(&mut pen.icons);
            let mut scene = Scene::new();
            let ((), icons) = drawn(|| draw(&mut scene, pen, at(), SIDE, inside, color));
            let picture = Picture::paint(PICTURE, 1.0, &scene.shapes);
            (scene, picture, icons)
        })
    }

    /// The shipped disc across and its ring, round an icon `SIDE` square.
    fn shipped() -> (f32, f32) {
        with_pen(|pen| (size(&pen.icons, SIDE), border(&pen.icons, SIDE)))
    }

    /// The pixel `(dx, dy)` from the badge's middle, premultiplied.
    fn pixel(p: &Picture, dx: f32, dy: f32) -> [u8; 4] {
        let (x, y) = ((at().x + dx) as usize, (at().y + dy) as usize);
        let i = (y * p.w as usize + x) * 4;
        p.px[i..i + 4].try_into().unwrap()
    }

    fn opaque(c: Rgba) -> [u8; 4] {
        [c.r, c.g, c.b, 255]
    }

    /// A box `w` by `h` round the badge's middle.
    fn around(w: f32, h: f32) -> [Point; 2] {
        let c = at();
        [
            Point::new(c.x - w / 2.0, c.y - h / 2.0),
            Point::new(c.x + w / 2.0, c.y + h / 2.0),
        ]
    }

    /// Whether two boxes are the same but for rounding.
    fn same([a, b]: [Point; 2], [c, d]: [Point; 2]) -> bool {
        [a.x - c.x, a.y - c.y, b.x - d.x, b.y - d.y]
            .iter()
            .all(|e| e.abs() < 1e-3)
    }

    fn across(scene: &Scene, i: usize) -> f32 {
        let [p0, p1] = scene.shapes[i].bounds();
        p1.x - p0.x
    }

    fn middle_of(scene: &Scene, i: usize) -> Point {
        let [p0, p1] = scene.shapes[i].bounds();
        Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
    }

    /// Whether two points are the same but for rounding.
    fn near(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
    }

    const CORNERS: [BadgeCorner; 4] = [
        BadgeCorner::TopLeft,
        BadgeCorner::TopRight,
        BadgeCorner::BottomLeft,
        BadgeCorner::BottomRight,
    ];

    const STYLES: [BadgeStyle; 3] = [BadgeStyle::Filled, BadgeStyle::Outlined, BadgeStyle::Symbol];

    fn left(corner: BadgeCorner) -> bool {
        matches!(corner, BadgeCorner::TopLeft | BadgeCorner::BottomLeft)
    }

    fn top(corner: BadgeCorner) -> bool {
        matches!(corner, BadgeCorner::TopLeft | BadgeCorner::TopRight)
    }

    /// The stack of `badges` on an icon `SIDE` square round `at` on a bar
    /// along the top, with the pen's icons as `set` leaves them: its
    /// shapes, and the icons among them.
    fn stacked(set: impl FnOnce(&mut Symbols), badges: Vec<(Inside, Rgba)>) -> (Scene, Vec<Drawn>) {
        stacked_along(Orientation::Horizontal, set, badges)
    }

    /// As [`stacked`], on a bar of `orientation`.
    fn stacked_along(
        orientation: Orientation,
        set: impl FnOnce(&mut Symbols),
        badges: Vec<(Inside, Rgba)>,
    ) -> (Scene, Vec<Drawn>) {
        with_pen(|pen| {
            set(&mut pen.icons);
            let mut scene = Scene::new();
            let ((), icons) = drawn(|| stack(&mut scene, pen, at(), SIDE, orientation, badges));
            (scene, icons)
        })
    }

    /// The middles of the discs of three badges stacked on `c` on a bar
    /// down a side, in the badges' order, the first drawn last so that it
    /// lies on top.
    fn fanned_down_a_side(c: BadgeCorner) -> [Point; 3] {
        let colors = [
            lilac(),
            Rgba::from_hex(0xd06060, 1.0),
            Rgba::from_hex(0x60a060, 1.0),
        ];
        let badges = Vec::from(colors.map(|color| (Inside::Symbol(Symbol::Headphones), color)));
        let set = |icons: &mut Symbols| icons.badge_corner = c;
        let (scene, _) = stacked_along(Orientation::Vertical, set, badges);
        let discs = colors.map(|color| {
            let disc = scene.shapes.iter().position(|s| s.color() == color);
            disc.unwrap()
        });
        assert!(
            discs[0] > discs[1] && discs[1] > discs[2],
            "{c:?}: {discs:?}"
        );
        discs.map(|disc| middle_of(&scene, disc))
    }

    /// An app's icon, a red square as large as the shipped disc.
    fn app() -> Inside {
        let (d, _) = shipped();
        let n = d as usize;
        Inside::Bitmap(Pixmap::new((n, n), [0xd0, 0x30, 0x30, 0xff].repeat(n * n)))
    }

    /// A badge holding each of what one can hold, a set's symbol and two of
    /// tonish's glyphs among them, but an app's icon still coming, which
    /// draws nothing.
    fn every_inside() -> Vec<Inside> {
        vec![
            Inside::Symbol(Symbol::Headphones),
            Inside::Symbol(Symbol::Shield),
            Inside::Bang,
            Inside::Letter('f'),
            Inside::Digits("9+".into()),
            app(),
            Inside::Nothing,
        ]
    }

    #[test]
    fn a_badge_is_a_disc_in_its_colour_ringed_by_the_bar_s() {
        let (scene, p, _) = badge(|_| {}, Inside::Symbol(Symbol::Headphones), lilac());
        let (d, ring) = shipped();
        assert!(ring > 2.0, "a ring {ring} pixels across");
        assert_eq!(scene.shapes[0].color(), surface());
        assert!(same(
            scene.shapes[0].bounds(),
            around(d + 2.0 * ring, d + 2.0 * ring)
        ));
        assert_eq!(scene.shapes[1].color(), lilac());
        assert!(same(scene.shapes[1].bounds(), around(d, d)));
        let r = d / 2.0;
        // Along the axes, outside the symbol's box.
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let at = |out: f32| pixel(&p, x * out, y * out);
            assert_eq!(at(r - 2.0), opaque(lilac()), "the disc");
            assert_eq!(at(r + ring / 2.0), opaque(surface()), "the ring");
            assert_eq!(at(r + ring + 2.0), [0; 4], "past the ring");
        }
        // Round: the corners of their boxes are the ring's and nothing.
        assert_eq!(pixel(&p, r - 2.0, r - 2.0), opaque(surface()));
        assert_eq!(pixel(&p, r + ring - 1.0, r + ring - 1.0), [0; 4]);
    }

    #[test]
    fn the_symbol_is_cut_out_in_the_bar_s_colour() {
        let (d, _) = shipped();
        let (scene, _, icons) = badge(|_| {}, Inside::Symbol(Symbol::Headphones), lilac());
        let bolt: Vec<_> = (icons.iter())
            .map(|i| (i.symbol, i.center, i.side, i.color))
            .collect();
        assert_eq!(bolt, [(Symbol::Headphones, at(), d * SYMBOL, surface())]);
        assert!(scene.shapes.len() > 2);
        // A letter too, in capitals, in the middle of the disc.
        let letter = |c: char| {
            let (scene, p, _) = badge(|_| {}, Inside::Letter(c), lilac());
            assert!(scene.shapes[2..].iter().all(|s| s.color() == surface()));
            let [a, b] = scene.shapes[2].bounds();
            assert!(((a.x + b.x) / 2.0 - at().x).abs() <= 1.0, "{c}");
            p.px
        };
        let f = letter('f');
        assert_eq!(f, letter('F'));
        let surface = opaque(surface());
        assert!(f.as_chunks::<4>().0.contains(&surface), "cut out");
    }

    #[test]
    fn an_app_keeps_its_own_icon_inside_the_ring() {
        let (_, ring) = shipped();
        // A disc a whole number of pixels across, which an app's icon is.
        let whole = |icons: &mut Symbols| icons.badge_size = 0.5;
        let d = 0.5 * SIDE;
        let red = [0xd0, 0x30, 0x30, 0xff];
        let n = d as usize;
        let icon = Pixmap::new((n, n), red.repeat(n * n));
        let (scene, p, icons) = badge(whole, Inside::Bitmap(icon), surface());
        assert_eq!(icons, [], "no symbol");
        let colors: Vec<Rgba> = scene.shapes[..2].iter().map(|s| s.color()).collect();
        assert_eq!(
            colors,
            [surface(); 2],
            "the ring and a disc of the bar's colour"
        );
        assert!(same(
            scene.shapes[0].bounds(),
            around(d + 2.0 * ring, d + 2.0 * ring)
        ));
        assert_eq!(scene.shapes.len(), 3);
        assert!(
            same(scene.shapes[2].bounds(), around(d, d)),
            "as large as the disc"
        );
        assert_eq!(pixel(&p, 0.0, 0.0), red, "in its own colours");
        assert_eq!(pixel(&p, d / 2.0 - 1.0, 0.0), red);
        assert_eq!(pixel(&p, d / 2.0 + ring / 2.0, 0.0), opaque(surface()));
    }

    #[test]
    fn digits_widen_the_disc_into_a_pill() {
        let (d, ring) = shipped();
        let pill = |n: &str| {
            let (scene, p, _) = badge(|_| {}, Inside::Digits(n.into()), lilac());
            assert!(scene.shapes[2..].iter().all(|s| s.color() == surface()));
            (scene, p)
        };
        let (one, _) = pill("3");
        assert!(same(one.shapes[1].bounds(), around(d, d)), "round for one");
        let (two, p) = pill("9+");
        let [p0, p1] = two.shapes[1].bounds();
        let w = p1.x - p0.x;
        assert!(w > d * 1.2, "{w} across");
        assert!((p1.y - p0.y - d).abs() < 1e-3, "as high");
        assert!(same(
            two.shapes[0].bounds(),
            around(w + 2.0 * ring, d + 2.0 * ring)
        ));
        // Past where a disc would end, and round at its ends.
        assert_eq!(pixel(&p, w / 2.0 - 2.0, 0.0), opaque(lilac()));
        assert_ne!(pixel(&p, w / 2.0 - 1.0, d / 2.0 - 1.0), opaque(lilac()));
    }

    #[test]
    fn a_dot_holds_nothing() {
        let (d, _) = shipped();
        let (scene, _, icons) = badge(|_| {}, Inside::Nothing, lilac());
        assert_eq!(icons, []);
        let colors: Vec<Rgba> = scene.shapes.iter().map(|s| s.color()).collect();
        assert_eq!(colors, [surface(), lilac()], "the ring and the disc alone");
        assert!(same(scene.shapes[1].bounds(), around(d * DOT, d * DOT)));
    }

    /// Within a pixel, at the shipped size, of where Bluetooth's devices, the
    /// updates' dot, the network's shield and the bell's count sat while
    /// each widget placed its own, so that the shared corners kept their
    /// look. The sound's apps and the GPU's bolt sat further off.
    #[test]
    fn the_corners_sit_where_they_did() {
        let side = crate::fonts::SHIPPED;
        let high = side * symbols::INK;
        let c = Point::new(0.0, 0.0);
        let near = |p: Point, (x, y): (f32, f32)| {
            (p.x - x * high).abs() <= 1.0 && (p.y - y * high).abs() <= 1.0
        };
        assert!(near(corner(c, side, BadgeCorner::BottomRight), (0.42, 0.3)));
        for was in [(0.42, -0.38), (0.42, -0.34), (0.38, -0.3)] {
            assert!(near(corner(c, side, BadgeCorner::TopRight), was), "{was:?}");
        }
    }

    #[test]
    fn the_size_is_its_share_of_the_icon() {
        for share in [0.3, 0.5, 0.7] {
            let set = |icons: &mut Symbols| icons.badge_size = share;
            let (scene, _, _) = badge(set, Inside::Symbol(Symbol::Headphones), lilac());
            assert!((across(&scene, 1) - share * SIDE).abs() < 1e-3, "{share}");
            let (dot, _, _) = badge(set, Inside::Nothing, lilac());
            assert!(
                (across(&dot, 1) - share * SIDE * DOT).abs() < 1e-3,
                "{share}"
            );
        }
    }

    #[test]
    fn a_border_of_0_draws_no_ring() {
        let set = |icons: &mut Symbols| icons.badge_border = 0.0;
        for inside in [Inside::Symbol(Symbol::Headphones), Inside::Nothing] {
            let (scene, p, _) = badge(set, inside, lilac());
            assert_eq!(scene.shapes[0].color(), lilac(), "the disc first");
            let (d, _) = shipped();
            let out = scene.shapes[0].bounds()[1].x - at().x;
            assert!(out <= d / 2.0 + 1e-3);
            assert_eq!(pixel(&p, out + 1.0, 0.0), [0; 4]);
        }
    }

    /// The ring's pixels are at the icons' size, and grow with a widget
    /// scaled to its bar or zoomed, so that its look keeps.
    #[test]
    fn the_ring_is_its_pixels_at_the_icons_size_and_grows_with_the_icon() {
        with_pen(|pen| {
            pen.icons.badge_border = 2.0;
            let side = pen.icons.side;
            assert_eq!(border(&pen.icons, side), 2.0);
            assert_eq!(border(&pen.icons, side * 3.0), 6.0);
        });
    }

    // ── The stack ────────────────────────────────────────────────────────────

    /// Left and right of the icon's middle alike, at every offset, so that a
    /// stack looks the same on either side: the top corners above the
    /// middle, and the bottom ones below it.
    #[test]
    fn each_corner_is_its_mirror_across_the_icon_s_middle() {
        let c = at();
        for offset in [-3.0, 0.0, 6.0] {
            for (l, r) in [
                (BadgeCorner::TopLeft, BadgeCorner::TopRight),
                (BadgeCorner::BottomLeft, BadgeCorner::BottomRight),
            ] {
                let on = |which| {
                    let set = |icons: &mut Symbols| {
                        icons.badge_corner = which;
                        icons.badge_offset = offset;
                    };
                    let dots = (0..2).map(|_| (Inside::Nothing, lilac())).collect();
                    stacked(set, dots).0
                };
                let (left, right) = (on(l), on(r));
                assert_eq!(left.shapes.len(), right.shapes.len());
                for (a, b) in left.shapes.iter().zip(&right.shapes) {
                    let ([a0, a1], [b0, b1]) = (a.bounds(), b.bounds());
                    let mirrored = [
                        Point::new(2.0 * c.x - a1.x, a0.y),
                        Point::new(2.0 * c.x - a0.x, a1.y),
                    ];
                    assert!(same(mirrored, [b0, b1]), "{r:?} at {offset}");
                }
            }
        }
        let on = |which| corner(c, SIDE, which);
        assert!(on(BadgeCorner::TopLeft).x < c.x && c.x < on(BadgeCorner::TopRight).x);
        assert!(on(BadgeCorner::TopRight).y < c.y && c.y < on(BadgeCorner::BottomRight).y);
    }

    /// The first in the corner, drawn last so that it lies on top, and each
    /// after it under the one before and a peek further from the icon: to
    /// the right on a right corner, to the left on a left one, and neither
    /// up nor down.
    #[test]
    fn a_stack_lies_first_on_top_and_peeks_out_away_from_the_icon() {
        let (d, _) = shipped();
        let colors = [
            lilac(),
            Rgba::from_hex(0xd06060, 1.0),
            Rgba::from_hex(0x60a060, 1.0),
        ];
        for c in CORNERS {
            let badges = Vec::from(colors.map(|color| (Inside::Symbol(Symbol::Headphones), color)));
            let (scene, icons) = stacked(|icons| icons.badge_corner = c, badges);
            let discs = colors.map(|color| {
                let disc = scene.shapes.iter().position(|s| s.color() == color);
                disc.unwrap()
            });
            assert!(
                discs[0] > discs[1] && discs[1] > discs[2],
                "{c:?}: {discs:?}"
            );
            let away = if left(c) { -1.0 } else { 1.0 };
            let first = corner(at(), SIDE, c);
            for (i, disc) in discs.into_iter().enumerate() {
                let want = Point::new(first.x + away * i as f32 * d * PEEK, first.y);
                assert!(near(middle_of(&scene, disc), want), "{c:?}: {i}");
                assert!(near(icons[2 - i].center, want), "{c:?}: its symbol");
            }
        }
    }

    /// So that the badges after an app's icon stay where they will be once
    /// it comes.
    #[test]
    fn an_icon_still_coming_draws_nothing_and_keeps_its_place() {
        let (d, _) = shipped();
        let badges = vec![
            (Inside::Coming, surface()),
            (Inside::Symbol(Symbol::Headphones), lilac()),
        ];
        let right = |icons: &mut Symbols| icons.badge_corner = BadgeCorner::BottomRight;
        let (scene, icons) = stacked(right, badges);
        let colors: Vec<Rgba> = scene.shapes[..2].iter().map(|s| s.color()).collect();
        assert_eq!(colors, [surface(), lilac()], "the second's alone");
        assert_eq!(icons.len(), 1);
        let first = corner(at(), SIDE, BadgeCorner::BottomRight);
        let second = Point::new(first.x + d * PEEK, first.y);
        assert!(near(middle_of(&scene, 1), second));
        let (alone, _) = stacked(right, vec![(Inside::Coming, surface())]);
        assert!(alone.shapes.is_empty());
    }

    /// For a stack of one, two or three: after the icon on a right corner,
    /// before it on a left one, from the icon's box to the last badge's
    /// ring and a tenth of the ink's height past it, at every offset.
    #[test]
    fn reach_is_how_far_a_stack_runs_past_the_icon_on_the_corner_s_side() {
        let room = 0.1 * SIDE * symbols::INK;
        for c in CORNERS {
            for offset in [-3.0, 0.0, 6.0] {
                let set = |icons: &mut Symbols| {
                    icons.badge_corner = c;
                    icons.badge_offset = offset;
                };
                let reach_of = |n| {
                    with_pen(|pen| {
                        set(&mut pen.icons);
                        reach(&pen.icons, SIDE, Orientation::Horizontal, n)
                    })
                };
                assert_eq!(reach_of(0), (0.0, 0.0), "none");
                for n in 1..=3 {
                    let badges = (0..n)
                        .map(|_| (Inside::Symbol(Symbol::Headphones), lilac()))
                        .collect();
                    let (scene, _) = stacked(set, badges);
                    let bounds = scene.shapes.iter().map(|s| s.bounds());
                    let start = (bounds.clone()).map(|[a, _]| a.x).fold(f32::MAX, f32::min);
                    let end = bounds.map(|[_, b]| b.x).fold(f32::MIN, f32::max);
                    let want = if left(c) {
                        ((at().x - SIDE / 2.0 - start + room).max(0.0), 0.0)
                    } else {
                        (0.0, (end - at().x - SIDE / 2.0 + room).max(0.0))
                    };
                    let (before, after) = reach_of(n);
                    assert!(
                        (before - want.0).abs() < 1e-3 && (after - want.1).abs() < 1e-3,
                        "{c:?} at {offset}, {n}: {:?} for {want:?}",
                        (before, after)
                    );
                }
            }
        }
    }

    // ── On a bar down a side ─────────────────────────────────────────────────

    /// Each a peek further down the bar than the one before, and none to
    /// the side, where a bar down a side has no room.
    #[test]
    fn on_a_side_bar_a_stack_fans_down_from_a_bottom_corner() {
        let (d, _) = shipped();
        for c in [BadgeCorner::BottomLeft, BadgeCorner::BottomRight] {
            let first = corner(at(), SIDE, c);
            for (i, middle) in fanned_down_a_side(c).into_iter().enumerate() {
                let want = Point::new(first.x, first.y + i as f32 * d * PEEK);
                assert!(near(middle, want), "{c:?}: {i}");
            }
        }
    }

    /// Away from the icon along the bar, as a stack on a left corner fans
    /// to the left on a bar along the top.
    #[test]
    fn on_a_side_bar_a_stack_fans_up_from_a_top_corner() {
        let (d, _) = shipped();
        for c in [BadgeCorner::TopLeft, BadgeCorner::TopRight] {
            let first = corner(at(), SIDE, c);
            for (i, middle) in fanned_down_a_side(c).into_iter().enumerate() {
                let want = Point::new(first.x, first.y - i as f32 * d * PEEK);
                assert!(near(middle, want), "{c:?}: {i}");
            }
        }
    }

    /// One badge alone on every corner and at every offset, and the first
    /// of three, which is drawn last: only those after it lie elsewhere.
    #[test]
    fn on_a_side_bar_the_first_badge_sits_where_it_does_on_a_bar_along_the_top() {
        for c in CORNERS {
            for offset in [-3.0, 0.0, 6.0] {
                let set = |icons: &mut Symbols| {
                    icons.badge_corner = c;
                    icons.badge_offset = offset;
                };
                let boxes = |orientation, n: usize| -> Vec<[Point; 2]> {
                    let badges = (0..n)
                        .map(|_| (Inside::Symbol(Symbol::Headphones), lilac()))
                        .collect();
                    let (scene, _) = stacked_along(orientation, set, badges);
                    scene.shapes.iter().map(|s| s.bounds()).collect()
                };
                let along = boxes(Orientation::Horizontal, 1);
                assert!(!along.is_empty());
                for n in [1, 3] {
                    let down = boxes(Orientation::Vertical, n);
                    let first = &down[down.len() - along.len()..];
                    assert!(
                        first.iter().zip(&along).all(|(a, b)| same(*a, *b)),
                        "{c:?} at {offset}, {n}"
                    );
                }
            }
        }
    }

    /// For a stack of one, two or three: after the icon on a bottom corner,
    /// before it on a top one, from the icon's box to the last badge's
    /// ring and a tenth of the ink's height past it, at every offset.
    #[test]
    fn on_a_side_bar_a_stack_reaches_along_the_bar_on_its_corner_s_side() {
        let room = 0.1 * SIDE * symbols::INK;
        for c in CORNERS {
            for offset in [-3.0, 0.0, 6.0] {
                let set = |icons: &mut Symbols| {
                    icons.badge_corner = c;
                    icons.badge_offset = offset;
                };
                let reach_of = |n| {
                    with_pen(|pen| {
                        set(&mut pen.icons);
                        reach(&pen.icons, SIDE, Orientation::Vertical, n)
                    })
                };
                assert_eq!(reach_of(0), (0.0, 0.0), "none");
                for n in 1..=3 {
                    let badges = (0..n)
                        .map(|_| (Inside::Symbol(Symbol::Headphones), lilac()))
                        .collect();
                    let (scene, _) = stacked_along(Orientation::Vertical, set, badges);
                    let bounds = scene.shapes.iter().map(|s| s.bounds());
                    let start = (bounds.clone()).map(|[a, _]| a.y).fold(f32::MAX, f32::min);
                    let end = bounds.map(|[_, b]| b.y).fold(f32::MIN, f32::max);
                    let want = if top(c) {
                        ((at().y - SIDE / 2.0 - start + room).max(0.0), 0.0)
                    } else {
                        (0.0, (end - at().y - SIDE / 2.0 + room).max(0.0))
                    };
                    let (before, after) = reach_of(n);
                    assert!(
                        (before - want.0).abs() < 1e-3 && (after - want.1).abs() < 1e-3,
                        "{c:?} at {offset}, {n}: {:?} for {want:?}",
                        (before, after)
                    );
                }
            }
        }
    }

    // ── The look ─────────────────────────────────────────────────────────────

    /// What every badge holds in every style, square or round: the ring of
    /// the bar's colour first, as large as a filled badge's, and nothing of
    /// it past the ring.
    #[test]
    fn every_badge_is_as_large_and_ringed_alike_in_every_style() {
        for roundness in [0.0, 1.0] {
            let rings: Vec<[Point; 2]> = (every_inside().into_iter())
                .map(|inside| {
                    let set = |icons: &mut Symbols| icons.badge_roundness = roundness;
                    badge(set, inside, lilac()).0.shapes[0].bounds()
                })
                .collect();
            for style in STYLES {
                let set = |icons: &mut Symbols| {
                    icons.badge_style = style;
                    icons.badge_roundness = roundness;
                };
                for (i, (inside, ring)) in every_inside().into_iter().zip(rings.clone()).enumerate()
                {
                    let (scene, _, _) = badge(set, inside, lilac());
                    let of = format!("{style:?} at {roundness}, badge {i}");
                    assert_eq!(scene.shapes[0].color(), surface(), "{of}");
                    // A glyph is seated by its box, which is larger with no
                    // disc round it, so its ring may lie half a pixel off.
                    let [r0, r1] = scene.shapes[0].bounds();
                    let moved = [r0.x - ring[0].x, r0.y - ring[0].y];
                    assert!(moved.iter().all(|m| m.abs() <= 0.5 + 1e-3), "{of}");
                    let as_large = [
                        Point::new(ring[0].x + moved[0], ring[0].y + moved[1]),
                        Point::new(ring[1].x + moved[0], ring[1].y + moved[1]),
                    ];
                    assert!(same([r0, r1], as_large), "{of}");
                    for shape in &scene.shapes[1..] {
                        let [a, b] = shape.bounds();
                        let within = a.x >= r0.x && a.y >= r0.y && b.x <= r1.x && b.y <= r1.y;
                        assert!(within, "{of}: {a:?} {b:?} past the ring");
                    }
                }
            }
        }
    }

    /// The bar's colour inside it, so that the icon's lines don't show
    /// through; round that, a line in its colour inside its edge, so that
    /// it is as large as a filled one; and what it holds in its colour.
    #[test]
    fn an_outlined_badge_is_its_colour_round_the_bar_s_with_what_it_holds_in_its_colour() {
        let (d, ring) = shipped();
        let outlined = |icons: &mut Symbols| icons.badge_style = BadgeStyle::Outlined;
        let (scene, p, icons) = badge(outlined, Inside::Symbol(Symbol::Headphones), lilac());
        let line = with_pen(|pen| scaled(&pen.icons, SIDE, pen.icons.badge_outline));
        assert!(line > 2.0, "a line {line} pixels across");
        let whole = d + 2.0 * ring;
        assert_eq!(scene.shapes[0].color(), surface());
        assert!(same(scene.shapes[0].bounds(), around(whole, whole)));
        assert!(
            scene.shapes[0].distance(at()) < 0.0,
            "the bar's colour inside"
        );
        assert_eq!(scene.shapes[1].color(), lilac());
        assert!(same(scene.shapes[1].bounds(), around(d, d)), "as large");
        let r = d / 2.0;
        let clear = scene.shapes[1].distance(at());
        assert!(
            (clear - (r - line)).abs() < 1e-3,
            "{clear}: a line, no disc"
        );
        for (x, y) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let at = |out: f32| pixel(&p, x * out, y * out);
            assert_eq!(at(r - line / 2.0), opaque(lilac()), "the line");
            assert_eq!(at(r + ring / 2.0), opaque(surface()), "the ring");
        }
        let bolt: Vec<_> = (icons.iter())
            .map(|i| (i.symbol, i.center, i.side, i.color))
            .collect();
        assert_eq!(bolt, [(Symbol::Headphones, at(), d * SYMBOL, lilac())]);
        for inside in [Inside::Letter('f'), Inside::Digits("9+".into())] {
            let (scene, _, _) = badge(outlined, inside, lilac());
            assert!(scene.shapes.len() > 2);
            assert!(scene.shapes[2..].iter().all(|s| s.color() == lilac()));
        }
    }

    /// Neither a disc nor a line: what it holds alone, in its colour, on the
    /// bar's colour that the ring lays under it, a symbol as large as the
    /// disc would be.
    #[test]
    fn a_symbol_badge_is_its_symbol_in_its_colour_on_the_bar_s() {
        let (d, ring) = shipped();
        let alone = |icons: &mut Symbols| icons.badge_style = BadgeStyle::Symbol;
        let (scene, _, icons) = badge(alone, Inside::Symbol(Symbol::Headphones), lilac());
        let whole = d + 2.0 * ring;
        assert_eq!(scene.shapes[0].color(), surface());
        assert!(same(scene.shapes[0].bounds(), around(whole, whole)));
        let bolt: Vec<_> = (icons.iter())
            .map(|i| (i.symbol, i.center, i.side, i.color))
            .collect();
        assert_eq!(bolt, [(Symbol::Headphones, at(), d, lilac())]);
        for text in ["f", "9+"] {
            let inside = || match text {
                "f" => Inside::Letter('f'),
                n => Inside::Digits(n.into()),
            };
            let (filled, _, _) = badge(|_| {}, inside(), lilac());
            let (scene, _, _) = badge(alone, inside(), lilac());
            assert_eq!(
                scene.shapes.len(),
                filled.shapes.len() - 1,
                "{text}: no disc"
            );
            assert!(
                scene.shapes[1..].iter().all(|s| s.color() == lilac()),
                "{text}"
            );
        }
    }

    /// As a filled one in every style, ringed or not: a dot holds nothing to
    /// show its colour by.
    #[test]
    fn a_dot_is_a_dot_in_every_style() {
        for border in [1.3, 0.0] {
            let set = |style: BadgeStyle| {
                move |icons: &mut Symbols| {
                    icons.badge_style = style;
                    icons.badge_border = border;
                }
            };
            let (_, filled, _) = badge(set(BadgeStyle::Filled), Inside::Nothing, lilac());
            for style in STYLES {
                let (_, p, _) = badge(set(style), Inside::Nothing, lilac());
                assert_eq!(p.px, filled.px, "{style:?} at {border}");
            }
        }
    }

    /// As a filled one in every style, in its own colours, inside the ring,
    /// which takes the roundness as every badge's does.
    #[test]
    fn an_app_keeps_its_own_icon_in_every_style() {
        let (d, ring) = shipped();
        let red = [0xd0, 0x30, 0x30, 0xff];
        for roundness in [0.0, 1.0] {
            let set = |style: BadgeStyle| {
                move |icons: &mut Symbols| {
                    icons.badge_style = style;
                    icons.badge_roundness = roundness;
                }
            };
            let (_, filled, _) = badge(set(BadgeStyle::Filled), app(), surface());
            assert_eq!(pixel(&filled, 0.0, 0.0), red);
            let out = d / 2.0 + ring / 2.0;
            let ring_corner = if roundness == 0.0 {
                opaque(surface())
            } else {
                [0; 4]
            };
            assert_eq!(pixel(&filled, out, out), ring_corner, "at {roundness}");
            for style in STYLES {
                let (_, p, _) = badge(set(style), app(), surface());
                assert_eq!(p.px, filled.px, "{style:?} at {roundness}");
            }
        }
    }

    /// Each corner's radius is the roundness's share of half the badge's
    /// height, and the ring's that and the ring further out, so that the
    /// ring keeps its width round the corner; the count's pill keeps the
    /// same corners as it widens.
    #[test]
    fn roundness_0_is_square_and_1_round_and_the_count_s_pill_follows_it() {
        let (d, ring) = shipped();
        // From a box's corner in to a rounded box's edge, along the diagonal.
        let gap = |radius: f32| radius * (std::f32::consts::SQRT_2 - 1.0);
        for roundness in [0.0, 0.5, 1.0] {
            let set = |icons: &mut Symbols| icons.badge_roundness = roundness;
            for inside in [
                Inside::Symbol(Symbol::Headphones),
                Inside::Digits("9+".into()),
            ] {
                let (scene, p, _) = badge(set, inside, lilac());
                let radius = roundness * d / 2.0;
                let [_, b] = scene.shapes[1].bounds();
                let disc = scene.shapes[1].distance(b);
                assert!((disc - gap(radius)).abs() < 1e-3, "{roundness}: {disc}");
                let [_, rb] = scene.shapes[0].bounds();
                let outer = scene.shapes[0].distance(rb);
                assert!(
                    (outer - gap(radius + ring)).abs() < 1e-3,
                    "{roundness}: {outer}"
                );
                let corner = pixel(&p, b.x - at().x - 1.5, b.y - at().y - 1.5);
                if roundness == 0.0 {
                    assert_eq!(corner, opaque(lilac()), "square");
                } else if roundness == 1.0 {
                    assert_ne!(corner, opaque(lilac()), "round");
                }
            }
        }
    }

    /// Their pixels are at the icons' size, as the ring's are, and grow with
    /// a widget scaled to its bar or zoomed, so that a badge keeps its look.
    #[test]
    fn the_outline_and_the_offset_grow_with_the_icon_as_the_ring_does() {
        with_pen(|pen| {
            pen.icons.badge_corner = BadgeCorner::BottomRight;
            pen.icons.badge_style = BadgeStyle::Outlined;
            (pen.icons.badge_outline, pen.icons.badge_offset) = (1.5, 2.0);
            let side = pen.icons.side;
            let c = Point::new(0.0, 0.0);
            for k in [1.0, 3.0] {
                let mut scene = Scene::new();
                let badges = vec![(Inside::Symbol(Symbol::Headphones), lilac())];
                stack(
                    &mut scene,
                    pen,
                    c,
                    side * k,
                    Orientation::Horizontal,
                    badges,
                );
                let line = &scene.shapes[1];
                let [a, b] = line.bounds();
                let m = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                let width = size(&pen.icons, side * k) / 2.0 - line.distance(m);
                assert!((width - 1.5 * k).abs() < 1e-3, "{k}: a line {width} across");
                let at = corner(c, side * k, BadgeCorner::BottomRight);
                let out = Point::new(at.x + 2.0 * k, at.y + 2.0 * k);
                assert!(near(m, out), "{k}: {m:?} for {out:?}");
            }
        });
    }

    /// Along the bar and across it alike, away from the icon's middle on
    /// every corner, and toward it below 0.
    #[test]
    fn the_offset_moves_the_badge_toward_its_corner_and_below_0_onto_the_icon() {
        let k = with_pen(|pen| SIDE / pen.icons.side);
        for c in CORNERS {
            let disc = |offset: f32| {
                let set = |icons: &mut Symbols| {
                    icons.badge_corner = c;
                    icons.badge_offset = offset;
                };
                let badges = vec![(Inside::Symbol(Symbol::Headphones), lilac())];
                middle_of(&stacked(set, badges).0, 1)
            };
            let none = disc(0.0);
            assert!(near(none, corner(at(), SIDE, c)), "{c:?}");
            let (x, y) = (
                if left(c) { -1.0 } else { 1.0 },
                if top(c) { -1.0 } else { 1.0 },
            );
            for offset in [-3.0, 4.0] {
                let want = Point::new(none.x + x * offset * k, none.y + y * offset * k);
                assert!(near(disc(offset), want), "{c:?} at {offset}");
            }
            let from_middle = |p: Point| ((p.x - at().x).abs(), (p.y - at().y).abs());
            let (onto, out) = (from_middle(disc(-3.0)), from_middle(none));
            assert!(onto.0 < out.0 && onto.1 < out.1, "{c:?}: onto the icon");
        }
    }

    /// Each kind's colour, as `icons.badge_colors` has it in turn.
    fn kinds(colors: BadgeColors) -> Vec<Rgba> {
        with_pen(|pen| {
            pen.icons.badge_colors = colors;
            [
                Kind::Vpn,
                Kind::Tailnet,
                Kind::Device,
                Kind::News,
                Kind::Unseen,
                Kind::PowerUnder,
                Kind::PowerOver,
                Kind::Awake,
                Kind::BatteryCharging,
                Kind::BatteryLow,
                Kind::BatteryFull,
                Kind::BatteryHeld,
                Kind::Synced,
                Kind::Syncing,
                Kind::SyncHeld,
                Kind::SyncWarning,
                Kind::SyncError,
            ]
            .map(|kind| color(pen, kind))
            .to_vec()
        })
    }

    /// Every colour `paint`.
    fn every(paint: Paint) -> BadgeColors {
        BadgeColors {
            vpn: paint,
            tailnet: paint,
            device: paint,
            news: paint,
            unseen: paint,
            power_under: paint,
            power_over: paint,
            awake: paint,
            battery_charging: paint,
            battery_low: paint,
            battery_full: paint,
            battery_held: paint,
            synced: paint,
            syncing: paint,
            sync_held: paint,
            sync_warning: paint,
            sync_error: paint,
        }
    }

    #[test]
    fn each_kind_takes_its_colour() {
        let own = |i: u8| Rgba::from_rgb(i * 15, 40, 50, 1.0);
        let colors = BadgeColors {
            vpn: Paint::Own(own(1)),
            tailnet: Paint::Own(own(2)),
            device: Paint::Own(own(3)),
            news: Paint::Own(own(4)),
            unseen: Paint::Own(own(5)),
            power_under: Paint::Own(own(6)),
            power_over: Paint::Own(own(7)),
            awake: Paint::Own(own(8)),
            battery_charging: Paint::Own(own(9)),
            battery_low: Paint::Own(own(10)),
            battery_full: Paint::Own(own(11)),
            battery_held: Paint::Own(own(12)),
            synced: Paint::Own(own(13)),
            syncing: Paint::Own(own(14)),
            sync_held: Paint::Own(own(15)),
            sync_warning: Paint::Own(own(16)),
            sync_error: Paint::Own(own(17)),
        };
        assert_eq!(kinds(colors), (1..=17).map(own).collect::<Vec<_>>());
        let text = Theme::builtin().on_surface;
        assert_eq!(kinds(every(Paint::Role(Role::Text))), [text; 17]);
    }

    #[test]
    fn scheme_gives_each_kind_its_role() {
        let t = Theme::builtin();
        let roles = [
            Role::Good,
            Role::Second,
            Role::Accent,
            Role::Alert,
            Role::Bad,
            Role::Alert,
            Role::Bad,
            Role::Alert,
            Role::Accent,
            Role::Bad,
            Role::Good,
            Role::Second,
            Role::Good,
            Role::Accent,
            Role::Second,
            Role::Alert,
            Role::Bad,
        ];
        let want: Vec<Rgba> = roles.iter().map(|r| r.of(&t)).collect();
        assert_eq!(kinds(every(Paint::Scheme)), want);
    }

    // ── The glyphs ───────────────────────────────────────────────────────────

    /// What a badge with a glyph holds, by the symbols and by the bang.
    fn glyphs() -> [(Glyph, fn() -> Inside); 10] {
        let of = |symbol| badge::glyph(symbol).unwrap();
        [
            (of(Symbol::Bolt), || Inside::Symbol(Symbol::Bolt)),
            (of(Symbol::Check), || Inside::Symbol(Symbol::Check)),
            (of(Symbol::Shield), || Inside::Symbol(Symbol::Shield)),
            (of(Symbol::Tailnet), || Inside::Symbol(Symbol::Tailnet)),
            (of(Symbol::Cup), || Inside::Symbol(Symbol::Cup)),
            (of(Symbol::Pause), || Inside::Symbol(Symbol::Pause)),
            (of(Symbol::Close), || Inside::Symbol(Symbol::Close)),
            (of(Symbol::Offline), || Inside::Symbol(Symbol::Offline)),
            (of(Symbol::Refresh), || Inside::Symbol(Symbol::Refresh)),
            (badge::BANG, || Inside::Bang),
        ]
    }

    /// As [`badge`], with the glyphs among its shapes too.
    fn glyph_badge(
        set: impl FnOnce(&mut Symbols),
        inside: Inside,
    ) -> (Scene, Picture, Vec<Drawn>, Vec<badge::Drawn>) {
        let ((scene, picture, icons), glyphs) = badge::drawn(|| badge(set, inside, lilac()));
        (scene, picture, icons, glyphs)
    }

    /// In each style, every glyph and the low battery's bang: no symbol of
    /// the set's, and the glyph alone in the one colour the style gives
    /// what a badge holds, cut out of a filled disc in the bar's.
    #[test]
    fn a_badge_draws_its_glyph_in_one_tone() {
        let (d, _) = shipped();
        for style in STYLES {
            let (side, ink) = match style {
                BadgeStyle::Filled => (d * BOLD, surface()),
                BadgeStyle::Outlined => (d * BOLD, lilac()),
                BadgeStyle::Symbol => (d, lilac()),
            };
            for (i, (glyph, inside)) in glyphs().into_iter().enumerate() {
                let of = format!("{style:?}, glyph {i}");
                let set = |icons: &mut Symbols| icons.badge_style = style;
                let (scene, p, icons, drawn) = glyph_badge(set, inside());
                assert_eq!(icons, [], "{of}: none of the set's");
                let want = badge::Drawn {
                    glyph,
                    center: badge::seat(at(), side, 1.0),
                    side,
                    color: ink,
                };
                assert_eq!(drawn, [want], "{of}");
                let last = scene.shapes.last().unwrap().bounds();
                let across = (side).round();
                let c = want.center;
                let boxed = [
                    Point::new(c.x - across / 2.0, c.y - across / 2.0),
                    Point::new(c.x + across / 2.0, c.y + across / 2.0),
                ];
                assert!(same(last, boxed), "{of}: drawn last, over its disc");
                let inked = (p.px.as_chunks::<4>().0.iter()).any(|px| *px == opaque(ink));
                assert!(inked, "{of}: solid in its colour");
            }
        }
    }

    /// Its box is 0.86 of the disc where a set's symbol has 0.72, and it
    /// still lies inside the disc.
    #[test]
    fn a_glyph_fills_more_of_its_disc_than_a_set_s_symbol() {
        let (d, _) = shipped();
        let (_, _, icons, none) = glyph_badge(|_| {}, Inside::Symbol(Symbol::Headphones));
        assert_eq!(none, []);
        let [symbol] = icons[..] else {
            panic!("{icons:?}");
        };
        for (i, (_, inside)) in glyphs().into_iter().enumerate() {
            let (scene, _, _, drawn) = glyph_badge(|_| {}, inside());
            assert!(drawn[0].side > symbol.side * 1.15, "glyph {i}");
            assert!(drawn[0].side < d, "glyph {i}");
            let [d0, d1] = scene.shapes[1].bounds();
            let [g0, g1] = scene.shapes.last().unwrap().bounds();
            assert!(
                d0.x < g0.x && d0.y < g0.y && g1.x < d1.x && g1.y < d1.y,
                "glyph {i}: inside its disc"
            );
        }
    }

    /// Pixel for pixel, in each of the icons' styles too, since no set's
    /// symbol is drawn for this size.
    #[test]
    fn a_glyph_is_the_same_in_every_icon_set() {
        for (i, (_, inside)) in glyphs().into_iter().enumerate() {
            let (_, tonish, _, _) = glyph_badge(|_| {}, inside());
            for set in IconSet::ALL {
                for style in [IconStyle::Thin, IconStyle::Duotone, IconStyle::Filled] {
                    let with = |icons: &mut Symbols| (icons.set, icons.style) = (set, style);
                    let (_, p, icons, drawn) = glyph_badge(with, inside());
                    assert_eq!(icons, [], "glyph {i} in {set:?}");
                    assert_eq!(drawn.len(), 1, "glyph {i} in {set:?}");
                    assert!(p.px == tonish.px, "glyph {i} in {set:?}, {style:?}");
                }
            }
        }
    }

    /// The kind of a Bluetooth device: the set's own symbol, filled
    /// whatever the icons' style, so that it is in one tone as a glyph is,
    /// in the smaller box, and where the badge is, unseated.
    #[test]
    fn a_symbol_without_a_glyph_draws_filled_from_the_set() {
        let (d, _) = shipped();
        for set in IconSet::ALL {
            for style in [IconStyle::Line, IconStyle::Duotone, IconStyle::Filled] {
                let with = |icons: &mut Symbols| (icons.set, icons.style) = (set, style);
                let (scene, _, icons, glyphs) =
                    glyph_badge(with, Inside::Symbol(Symbol::Headphones));
                assert_eq!(glyphs, [], "{set:?}, {style:?}");
                let want = Drawn {
                    set,
                    style: IconStyle::Filled,
                    symbol: Symbol::Headphones,
                    center: at(),
                    side: d * SYMBOL,
                    color: surface(),
                };
                assert_eq!(icons, [want], "{set:?}, {style:?}");
                assert!(same(scene.shapes[1].bounds(), around(d, d)));
            }
        }
    }

    /// Wherever the badge's corner falls and at every scale, in each
    /// style: the glyph's box lies on whole pixels, at most half a pixel
    /// from the corner, and the ring, the disc and the line are round the
    /// glyph's middle rather than the corner, so that the glyph stands in
    /// the middle of its disc.
    #[test]
    fn a_glyph_s_badge_is_seated_on_whole_pixels_with_its_disc_round_the_glyph() {
        for style in STYLES {
            for scale in [1.0, 1.5, 2.0] {
                for (x, y) in [(60.0, 60.0), (41.3, 22.75), (17.49, 30.01)] {
                    for (i, (_, inside)) in glyphs().into_iter().enumerate() {
                        let of = format!("{style:?} at {scale}, ({x}, {y}), glyph {i}");
                        let corner = Point::new(x, y);
                        let (scene, drawn) = with_pen(|pen| {
                            pen.scale = scale;
                            pen.icons.badge_style = style;
                            let mut scene = Scene::new();
                            let side = pen.icons.side;
                            let draw = || draw(&mut scene, pen, corner, side, inside(), lilac());
                            let ((), drawn) = badge::drawn(draw);
                            (scene, drawn)
                        });
                        let [glyph] = drawn[..] else {
                            panic!("{of}: {drawn:?}");
                        };
                        let c = glyph.center;
                        assert_eq!(c, badge::seat(corner, glyph.side, scale), "{of}");
                        let off = (c.x - x).abs().max((c.y - y).abs());
                        assert!(off * scale <= 0.5 + 1e-3, "{of}: moved by {off}");
                        let [g0, _] = scene.shapes.last().unwrap().bounds();
                        for edge in [g0.x * scale, g0.y * scale] {
                            assert!((edge - edge.round()).abs() < 1e-3, "{of}: at {edge}");
                        }
                        for (n, shape) in scene.shapes.iter().enumerate() {
                            assert!(near(middle_of(&scene, n), c), "{of}: shape {n}");
                            assert!(shape.bounds()[0].x <= g0.x, "{of}: shape {n}");
                        }
                    }
                }
            }
        }
    }

    /// What isn't a glyph is drawn round the corner itself.
    #[test]
    fn a_badge_without_a_glyph_stays_where_its_corner_is() {
        let corner = Point::new(41.3, 22.75);
        for inside in every_inside() {
            if matches!(inside, Inside::Symbol(Symbol::Shield) | Inside::Bang) {
                continue;
            }
            let scene = with_pen(|pen| {
                let mut scene = Scene::new();
                let side = pen.icons.side;
                draw(&mut scene, pen, corner, side, inside, lilac());
                scene
            });
            assert!(near(middle_of(&scene, 0), corner));
            assert!(near(middle_of(&scene, 1), corner));
        }
    }
}
