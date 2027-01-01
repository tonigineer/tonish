//! What a badge on an icon's corner holds, where it is a symbol: tonish's
//! own drawing of it, solid and in one tone, on a 12-unit grid with a
//! unit of margin, drawn for the ten pixels or so a badge has. A set's
//! symbol is drawn for 18 pixels and more, and its thin lines and second
//! tone smudge at that size, so every set takes these.
//!
//! Each is an SVG path drawn with resvg, as the [symbols](super::symbols)
//! are, since the renderer fills no paths.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use renderer::{Bitmap, Pixmap, Point, Rgba, Scene};

use super::symbols::Symbol;
use crate::sync::lock;

/// A solid outline on the 12-unit grid, as an SVG path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Glyph(&'static str);

/// The exclamation mark of a battery that is low and of a sync's warning,
/// which is no [`Symbol`].
pub(crate) const BANG: Glyph = Glyph("M4.9 1h2.2v6.2H4.9zM4.9 8.8h2.2V11H4.9z");

const BOLT: Glyph = Glyph("M7 1 2.5 7H6l-1 4 4.5-6H6z");
const CHECK: Glyph = Glyph("M1.8 6.3 3.3 4.8 5 6.5 8.7 2.8l1.5 1.5L5 9.5z");
const PAUSE: Glyph = Glyph("M3 2h2.2v8H3zM6.8 2H9v8H6.8z");
const CROSS: Glyph = Glyph(
    "M2.2 3.6 3.6 2.2 6 4.6 8.4 2.2 9.8 3.6 7.4 6 9.8 8.4 8.4 9.8 6 7.4 3.6 9.8 2.2 8.4 4.6 6z",
);
/// The stroke alone that strikes a set's symbol out, since the symbol
/// under it would not show at this size.
const SLASH: Glyph = Glyph("M2.3 8.3 8.3 2.3 9.7 3.7 3.7 9.7z");
/// Two arrows that chase each other round the grid's middle, each a third
/// of a ring 1.5 units thick with a head, and 1.7 units from the other's
/// tail, which keeps them two shapes at ten pixels rather than a ring.
const ARROWS: Glyph = Glyph(
    "M1.95 6A4.05 4.05 0 0 1 8.03 2.49L8.45 1.76 9.38 4.14 6.85 4.53 7.28 3.79A2.55 2.55 0 0 0 3.45 6zM10.05 6A4.05 4.05 0 0 1 3.98 9.51L3.55 10.24 2.62 7.86 5.15 7.47 4.73 8.21A2.55 2.55 0 0 0 8.55 6z",
);
/// Its corners and its point lie about as far from the grid's middle as
/// each other, so that it stands in the middle of a round disc and not
/// toward its corners.
const SHIELD: Glyph = Glyph(
    "M3.7 2h4.6a1.2 1.2 0 0 1 1.2 1.2v2.9c0 2.1-1.4 3.6-3.5 4.3-2.1-.7-3.5-2.2-3.5-4.3V3.2A1.2 1.2 0 0 1 3.7 2z",
);
/// Tailscale's nine dots, as squares, which stay apart at a pixel each.
const TAILNET: Glyph = Glyph(
    "M2 2h2v2H2zM5 2h2v2H5zM8 2h2v2H8zM2 5h2v2H2zM5 5h2v2H5zM8 5h2v2H8zM2 8h2v2H2zM5 8h2v2H5zM8 8h2v2H8z",
);
/// The handle's inside runs against its outside, which leaves it open
/// under the non-zero rule.
const CUP: Glyph = Glyph(
    "M1.5 4.2H8v3.5a3.25 3.25 0 0 1-6.5 0zM8 4.9h.6a1.9 1.9 0 0 1 0 3.8H8zM8 6v1.6h.5a.8.8 0 0 0 0-1.6zM3.2 1h1.3v2H3.2zM5.6 1h1.3v2H5.6z",
);

#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::RefCell<Option<Vec<Drawn>>> = const { std::cell::RefCell::new(None) };
}

/// A glyph [`Glyph::draw`] put on a scene, as a test of a widget sees it,
/// so that it can tell which glyph a badge holds without reading pixels.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub glyph: Glyph,
    pub center: Point,
    pub side: f32,
    pub color: Rgba,
}

/// What `f` returns, and every glyph it drew on this thread meanwhile.
#[cfg(test)]
pub(crate) fn drawn<R>(f: impl FnOnce() -> R) -> (R, Vec<Drawn>) {
    DRAWN.set(Some(Vec::new()));
    let r = f();
    (r, DRAWN.take().unwrap_or_default())
}

/// tonish's drawing of `symbol` for a badge, for those a badge holds
/// that have one.
pub(crate) fn glyph(symbol: Symbol) -> Option<Glyph> {
    match symbol {
        Symbol::Bolt => Some(BOLT),
        Symbol::Check => Some(CHECK),
        Symbol::Shield => Some(SHIELD),
        Symbol::Tailnet => Some(TAILNET),
        Symbol::Cup => Some(CUP),
        Symbol::Pause => Some(PAUSE),
        Symbol::Close => Some(CROSS),
        Symbol::Offline => Some(SLASH),
        Symbol::Refresh => Some(ARROWS),
        _ => None,
    }
}

/// `center` moved by half a physical pixel at most, to where a glyph in a
/// box `side` square round it lies on whole pixels. A badge seats its
/// disc there too, since a glyph drawn on whole pixels round another
/// middle than its disc's stands visibly off it at this size.
pub(crate) fn seat(center: Point, side: f32, scale: f32) -> Point {
    let half = (side * scale).round().max(4.0) / 2.0;
    let on = |v: f32| ((v * scale - half).round() + half) / scale;
    Point::new(on(center.x), on(center.y))
}

impl Glyph {
    /// It in its box `side` logical pixels square round `center`, in
    /// `color`, on a surface `scale` physical pixels to the logical.
    pub(crate) fn draw(self, scene: &mut Scene, center: Point, side: f32, scale: f32, color: Rgba) {
        #[cfg(test)]
        DRAWN.with_borrow_mut(|drawn| {
            if let Some(drawn) = drawn {
                drawn.push(Drawn {
                    glyph: self,
                    center,
                    side,
                    color,
                });
            }
        });
        let px = (side * scale).round().max(4.0) as u32;
        let box_side = px as f32 / scale;
        // `center` is seated by [`seat`], so this lies on whole pixels.
        let at = Point::new(center.x - box_side / 2.0, center.y - box_side / 2.0);
        // The alpha is the bitmap's opacity rather than the pixmap's, so
        // that a badge fading with its panel is one pixmap, and one texture
        // of the GPU's, on every frame of the fade, and its SVG is drawn once.
        if let Some(pixmap) = self.pixmap(px, color.alpha(1.0)) {
            let opacity = f32::from(color.a) / 255.0;
            scene.push(Bitmap::new(pixmap, at, scale, opacity));
        }
    }

    /// It `px` physical pixels square, in `color`.
    fn pixmap(self, px: u32, color: Rgba) -> Option<Arc<Pixmap>> {
        type Kept = HashMap<(Glyph, u32, Rgba), Arc<Pixmap>>;
        static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
        let key = (self, px, color);
        let mut kept = lock(&KEPT);
        let kept = kept.get_or_insert_with(HashMap::new);
        if let Some(found) = kept.get(&key) {
            return Some(found.clone());
        }
        // A bar shows a handful of badges, each in one colour at each
        // monitor's scale, and a scheme crossing over to another asks for
        // each in a new colour on every frame. Each is four bytes a pixel,
        // about 400 bytes at 10 px, and too small for a mask of it kept
        // apart from its colours, as the symbols keep theirs, to save much.
        if kept.len() > 256 {
            kept.clear();
        }
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12" viewBox="0 0 12 12"><path d="{}" fill="#fff"/></svg>"##,
            self.0
        );
        let mask = super::mask(svg.as_bytes(), px, px as f32, false)?;
        let side = px as usize;
        let pixmap = super::colour(&mask, (side, side), color);
        kept.insert(key, pixmap.clone());
        Some(pixmap)
    }
}

#[cfg(test)]
mod tests {
    use renderer::Shape;

    use super::*;

    const ALL: [(&str, Glyph); 10] = [
        ("the bang", BANG),
        ("the bolt", BOLT),
        ("the tick", CHECK),
        ("the shield", SHIELD),
        ("Tailscale's dots", TAILNET),
        ("the cup", CUP),
        ("the pause sign", PAUSE),
        ("the cross", CROSS),
        ("the slash", SLASH),
        ("the arrows", ARROWS),
    ];

    /// Ten pixels to the grid's unit.
    const PX: u32 = 120;

    fn white() -> Rgba {
        Rgba::from_hex(0xffffff, 1.0)
    }

    /// How opaque `glyph` is at `(x, y)` on its grid, drawn at [`PX`].
    fn ink(glyph: Glyph, x: f32, y: f32) -> u8 {
        let pixmap = glyph.pixmap(PX, white()).unwrap();
        let k = PX as f32 / 12.0;
        let i = (y * k) as usize * PX as usize + (x * k) as usize;
        pixmap.rgba()[i * 4 + 3]
    }

    /// The unit of margin round the grid is what [`BOLD`] counts on for a
    /// glyph's ink to stay inside its disc.
    ///
    /// [`BOLD`]: crate::widgets::icon_badge
    #[test]
    fn every_glyph_stays_inside_its_grid() {
        let k = PX as usize / 12;
        for (name, glyph) in ALL {
            let pixmap = glyph.pixmap(PX, white()).expect(name);
            let side = PX as usize;
            assert_eq!(pixmap.size(), (side, side), "{name}");
            let mut inked = 0;
            for (i, p) in pixmap.rgba().as_chunks::<4>().0.iter().enumerate() {
                if p[3] == 0 {
                    continue;
                }
                inked += 1;
                let (x, y) = (i % side, i / side);
                let inside = |v: usize| (k..side - k).contains(&v);
                assert!(inside(x) && inside(y), "{name}: ink at {x}, {y}");
            }
            assert!(inked > side * side / 20, "{name}: {inked} pixels of ink");
        }
    }

    #[test]
    fn a_glyph_is_in_one_tone() {
        let lilac = Rgba::from_hex(0xb39ddb, 1.0);
        for (name, glyph) in ALL {
            let pixmap = glyph.pixmap(10, lilac).expect(name);
            let pixels = pixmap.rgba().as_chunks::<4>().0;
            assert!(
                pixels.iter().all(|p| p[..3] == [lilac.r, lilac.g, lilac.b]),
                "{name}"
            );
            assert!(pixels.iter().any(|p| p[3] == 255), "{name}: solid");
        }
    }

    /// Only the symbols drawn for a badge's size; the rest are the set's.
    #[test]
    fn the_symbols_a_badge_holds_have_glyphs_and_a_device_s_kind_has_none() {
        let glyphs = [
            (Symbol::Bolt, BOLT),
            (Symbol::Check, CHECK),
            (Symbol::Shield, SHIELD),
            (Symbol::Tailnet, TAILNET),
            (Symbol::Cup, CUP),
            (Symbol::Pause, PAUSE),
            (Symbol::Close, CROSS),
            (Symbol::Offline, SLASH),
            (Symbol::Refresh, ARROWS),
        ];
        for (symbol, want) in glyphs {
            assert_eq!(glyph(symbol), Some(want), "{symbol:?}");
        }
        for symbol in [Symbol::Headphones, Symbol::Keyboard, Symbol::Battery] {
            assert_eq!(glyph(symbol), None, "{symbol:?}");
        }
    }

    /// A panel that fades in asks for its badges at a new alpha on every
    /// frame, and a pixmap for each would be the SVG drawn again and a
    /// texture for the GPU to upload on each.
    #[test]
    fn a_badge_that_fades_keeps_its_pixmap() {
        let drawn = |alpha: f32| {
            let mut scene = Scene::new();
            let color = white().alpha(alpha);
            BOLT.draw(&mut scene, Point::new(20.0, 20.0), 10.0, 1.0, color);
            let pixels = scene.shapes[0].pixels().unwrap();
            (pixels.id, pixels.opacity)
        };
        let (full, half) = (drawn(1.0), drawn(0.5));
        assert_eq!(full.0, half.0, "one pixmap at every alpha");
        assert_eq!(full.1, 1.0);
        assert!((half.1 - 0.5).abs() < 0.01, "{}", half.1);
    }

    /// The corners of its box are empty and its top edge and its sides are
    /// inked just past them, as far round as its radius of 1.2 units.
    #[test]
    fn the_shield_s_top_corners_are_round() {
        for x in [2.65, 9.35] {
            assert_eq!(ink(SHIELD, x, 2.15), 0, "the corner at {x}");
            assert_eq!(ink(SHIELD, x, 3.4), 255, "its side at {x}");
        }
        for x in [3.9, 8.1] {
            assert_eq!(ink(SHIELD, x, 2.15), 255, "its top at {x}");
        }
        assert_eq!(ink(SHIELD, 6.0, 10.0), 255, "its point");
    }

    /// Between each one's head and the other's tail, half the grid across
    /// is clear, so that they don't close up into a ring.
    #[test]
    fn the_arrows_are_two_shapes() {
        for i in 0..60 {
            let x = i as f32 / 10.0 + 0.05;
            assert_eq!(ink(ARROWS, x + 6.0, 5.1), 0, "right of the middle, {x}");
            assert_eq!(ink(ARROWS, x, 6.9), 0, "left of the middle, {x}");
        }
        for (x, y) in [(2.7, 5.1), (9.3, 6.9)] {
            assert_eq!(ink(ARROWS, x, y), 255, "an arrow at {x}, {y}");
        }
    }

    /// At every scale, for a box of an odd and of an even number of
    /// pixels, wherever the badge's corner falls.
    #[test]
    fn a_seat_is_within_half_a_pixel_and_puts_the_glyph_on_whole_pixels() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for side in [2.0, 6.93, 8.0, 9.4, 42.66] {
                for (x, y) in [(60.0, 60.0), (17.3, 4.75), (-3.2, 0.49), (101.5, 33.01)] {
                    let of = format!("{side} round ({x}, {y}) at {scale}");
                    let at = Point::new(x, y);
                    let seated = seat(at, side, scale);
                    let off = (seated.x - x).abs().max((seated.y - y).abs());
                    assert!(off * scale <= 0.5 + 1e-3, "{of}: moved by {off}");
                    assert_eq!(seat(seated, side, scale), seated, "{of}: seated twice");
                    let mut scene = Scene::new();
                    let ((), glyphs) =
                        drawn(|| BOLT.draw(&mut scene, seated, side, scale, white()));
                    assert_eq!(glyphs.len(), 1, "{of}");
                    let [p0, p1] = scene.shapes[0].bounds();
                    for edge in [p0.x, p0.y, p1.x, p1.y] {
                        let px = edge * scale;
                        assert!((px - px.round()).abs() < 1e-3, "{of}: an edge at {px}");
                    }
                    let (mx, my) = ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
                    assert!(
                        (mx - seated.x).abs() < 1e-3 && (my - seated.y).abs() < 1e-3,
                        "{of}: round its seat"
                    );
                    let across = (p1.x - p0.x) * scale;
                    let want = (side * scale).round().max(4.0);
                    assert!((across - want).abs() < 1e-3, "{of}: {across} pixels across");
                }
            }
        }
    }
}
