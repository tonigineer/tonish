//! The badges on the corners of the bar's icons: an app that plays on the
//! speaker, a device on Bluetooth's rune, the VPN and Tailscale on the
//! network's picture, a power limit on the GPU's chip, unread news on the
//! updates' box, the count of unseen notifications on the bell and a cup on
//! the power symbol while tonish keeps the machine awake. Each is
//! a disc in the colour of what it means, what it holds cut out of it in
//! the bar's colour, ringed by the bar's colour, so that the icon's lines
//! stop short of it rather than run into it.
//!
//! One function draws them all, so that they always match, and a change of
//! their look reaches every widget at once. "Icon badge" rather than
//! "badge", which is the hovers' in the code and the book.

use std::sync::Arc;

use renderer::{Bitmap, Pixmap, Point, Rgba, RoundedRect, Scene};

use super::Pen;
use crate::config::Role;
use crate::icons::symbols::{self, Symbol, Symbols};

/// What a disc holds, as a share of it across: a symbol's box, and the
/// size of a letter or of digits, to the em, whose capitals then stand
/// about as high as a symbol's ink.
const SYMBOL: f32 = 0.72;
const TEXT: f32 = 0.8;
/// A dot, which holds nothing, as a share of a badge.
const DOT: f32 = 0.6;
/// How far toward the bar's colour a faint badge goes, as the bell's
/// count under Do not disturb: mixed rather than translucent, so that the
/// icon's lines don't show through it where there is no ring.
const FAINT: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Corner {
    BottomRight,
    TopRight,
}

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
}

/// What a badge holds.
pub(crate) enum Inside {
    /// Cut out of the disc in the bar's colour.
    Symbol(Symbol),
    Letter(char),
    /// An app's own icon, in its own colours, drawn as large as the disc:
    /// painted the badge's colour, it would no longer tell which app it is.
    Bitmap(Arc<Pixmap>),
    /// A count, which widens the disc into a pill.
    Digits(String),
    /// Nothing: a dot, smaller than a badge.
    Nothing,
}

/// The middle of a badge on `corner` of an icon in a box `side` square
/// round `c`, by the ink's height, which every set and style spans alike.
pub(crate) fn corner(c: Point, side: f32, corner: Corner) -> Point {
    let high = side * symbols::INK;
    let (x, y) = match corner {
        Corner::BottomRight => (0.44, 0.32),
        Corner::TopRight => (0.44, -0.38),
    };
    Point::new(c.x + high * x, c.y + high * y)
}

/// A badge's disc across on an icon in a box `side` square, as drawn.
pub(crate) fn size(icons: &Symbols, side: f32) -> f32 {
    icons.badge_size * side
}

/// The ring round a badge on an icon in a box `side` square, as drawn:
/// the setting's pixels are at the icons' size, and grow with the icon as
/// a widget is scaled to fit its bar or zoomed on the settings.
pub(crate) fn border(icons: &Symbols, side: f32) -> f32 {
    icons.badge_border * side / icons.side
}

/// How far past its icon's box, `side` across, a badge on its right corner
/// reaches, ring and all, with a tenth of the ink's height for room after
/// it: what a widget leaves after the icon.
pub(crate) fn overhang(icons: &Symbols, side: f32) -> f32 {
    let at = corner(Point::new(0.0, 0.0), side, Corner::BottomRight);
    let room = 0.1 * side * symbols::INK;
    (at.x + size(icons, side) / 2.0 + border(icons, side) + room - side / 2.0).max(0.0)
}

/// The colour of a badge of `kind`, as `icons.badge_colors` has it.
pub(crate) fn color(pen: &Pen, kind: Kind) -> Rgba {
    let colors = &pen.icons.badge_colors;
    let (paint, role) = match kind {
        Kind::Vpn => (colors.vpn, Role::Good),
        Kind::Tailnet => (colors.tailnet, Role::Second),
        Kind::Device => (colors.device, Role::Accent),
        Kind::News => (colors.news, Role::Alert),
        Kind::Unseen => (colors.unseen, Role::Bad),
        Kind::PowerUnder => (colors.power_under, Role::Alert),
        Kind::PowerOver => (colors.power_over, Role::Bad),
        Kind::Awake => (colors.awake, Role::Alert),
    };
    paint.resolve(pen.theme, role.of(pen.theme))
}

/// `color` as a faint badge shows it, such as the bell's count under Do not
/// disturb.
pub(crate) fn faint(pen: &Pen, color: Rgba) -> Rgba {
    color.mix(pen.theme.surface, FAINT)
}

/// A colour of its own for an app, from its name, for its letter's tile
/// in the launcher and its badge on the speaker where its theme has no
/// icon.
pub(crate) fn hue(name: &str) -> Rgba {
    const HUES: [u32; 8] = [
        0xd98c7a, 0xc9a96e, 0x86bf94, 0x8fb4c9, 0xb49ad9, 0xd9b45a, 0x7fc9c0, 0xd97fa8,
    ];
    let h = (name.bytes()).fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    Rgba::from_hex(HUES[h as usize % HUES.len()], 1.0)
}

/// A badge round `at` on an icon in a box `side` square, as drawn, its
/// disc in `color`, holding `inside`.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    at: Point,
    side: f32,
    inside: Inside,
    color: Rgba,
) {
    let surface = pen.theme.surface;
    let border = border(&pen.icons, side);
    let mut d = size(&pen.icons, side);
    if matches!(inside, Inside::Nothing) {
        d *= DOT;
    }
    let text = d * TEXT;
    // A pill as wide as the digits, with half its height for room, and
    // round for one, as every other badge is.
    let w = match &inside {
        Inside::Digits(n) => (pen.width(n, text) + d * 0.5).max(d),
        _ => d,
    };
    let disc = |out: f32, color: Rgba| RoundedRect {
        p0: Point::new(at.x - w / 2.0 - out, at.y - d / 2.0 - out),
        p1: Point::new(at.x + w / 2.0 + out, at.y + d / 2.0 + out),
        radii: [d / 2.0 + out; 4],
        color,
    };
    if border > 0.0 {
        scene.push(disc(border, surface));
    }
    scene.push(disc(0.0, color));
    let mut write = |scene: &mut Scene, line: &str| {
        let mid = Point::new(at.x, at.y - pen.capitals(0.0, text));
        pen.text(scene, line, mid, text, surface);
    };
    match inside {
        Inside::Letter(letter) => write(scene, &letter.to_uppercase().collect::<String>()),
        Inside::Digits(n) => write(scene, &n),
        Inside::Symbol(symbol) => pen.icon(scene, symbol, at, d * SYMBOL, surface),
        Inside::Bitmap(pixmap) => {
            let (w, h) = pixmap.size();
            let p0 = Point::new(
                at.x - w as f32 / pen.scale / 2.0,
                at.y - h as f32 / pen.scale / 2.0,
            );
            scene.push(Bitmap::new(pixmap, p0, pen.scale, 1.0));
        }
        Inside::Nothing => {}
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::*;
    use crate::config::{BadgeColors, Paint};
    use crate::icons::symbols::{Drawn, drawn};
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

    #[test]
    fn a_badge_is_a_disc_in_its_colour_ringed_by_the_bar_s() {
        let (scene, p, _) = badge(|_| {}, Inside::Symbol(Symbol::Shield), lilac());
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
        let (scene, _, icons) = badge(|_| {}, Inside::Symbol(Symbol::Bolt), lilac());
        let bolt: Vec<_> = (icons.iter())
            .map(|i| (i.symbol, i.center, i.side, i.color))
            .collect();
        assert_eq!(bolt, [(Symbol::Bolt, at(), d * SYMBOL, surface())]);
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
        let (d, ring) = shipped();
        let red = [0xd0, 0x30, 0x30, 0xff];
        let n = d as usize;
        let icon = Pixmap::new((n, n), red.repeat(n * n));
        let (scene, p, icons) = badge(|_| {}, Inside::Bitmap(icon), surface());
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
        assert!(near(corner(c, side, Corner::BottomRight), (0.42, 0.3)));
        for was in [(0.42, -0.38), (0.42, -0.34), (0.38, -0.3)] {
            assert!(near(corner(c, side, Corner::TopRight), was), "{was:?}");
        }
    }

    #[test]
    fn the_size_is_its_share_of_the_icon() {
        for share in [0.3, 0.5, 0.7] {
            let set = |icons: &mut Symbols| icons.badge_size = share;
            let (scene, _, _) = badge(set, Inside::Symbol(Symbol::Shield), lilac());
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
        for inside in [Inside::Symbol(Symbol::Shield), Inside::Nothing] {
            let (scene, p, _) = badge(set, inside, lilac());
            assert_eq!(scene.shapes[0].color(), lilac(), "the disc first");
            let (d, _) = shipped();
            let out = scene.shapes[0].bounds()[1].x - at().x;
            assert!(out <= d / 2.0);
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
        }
    }

    #[test]
    fn each_kind_takes_its_colour() {
        let own = |i: u8| Rgba::from_rgb(i * 30, 40, 50, 1.0);
        let colors = BadgeColors {
            vpn: Paint::Own(own(1)),
            tailnet: Paint::Own(own(2)),
            device: Paint::Own(own(3)),
            news: Paint::Own(own(4)),
            unseen: Paint::Own(own(5)),
            power_under: Paint::Own(own(6)),
            power_over: Paint::Own(own(7)),
            awake: Paint::Own(own(8)),
        };
        assert_eq!(kinds(colors), (1..=8).map(own).collect::<Vec<_>>());
        let text = Theme::builtin().on_surface;
        assert_eq!(kinds(every(Paint::Role(Role::Text))), [text; 8]);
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
        ];
        let want: Vec<Rgba> = roles.iter().map(|r| r.of(&t)).collect();
        assert_eq!(kinds(every(Paint::Scheme)), want);
    }
}
