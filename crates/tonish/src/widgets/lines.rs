//! What the network's and the Bluetooth's panels are made of, in the sound
//! panel's look: rows of a thing each, its picture on a button, its name
//! over what says more of it, and a figure at the row's end; and a switch
//! on a tile's title.

use std::sync::Arc;

use renderer::{Bitmap, Pixmap, Point, Rgba, RoundedRect};

use super::Align;
use super::sheet::{PAD, Sheet};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;

/// A row at the shipped size, and its button.
pub(crate) const ROW: f32 = 44.0;
const BUTTON: f32 = 26.0;
/// How wide a badge's picture is in the button's place, at the shipped size.
pub(crate) const PICTURE_WIDTH: f32 = 22.0;

/// What a row shows.
pub(crate) struct Line<'a> {
    pub picture: Symbol,
    /// In the accent, as a thing in use is.
    pub on: bool,
    pub name: &'a str,
    pub detail: &'a str,
    pub figure: &'a str,
}

/// What stands on a row's button, or in its place.
pub(crate) enum Badge<'a> {
    /// The row's picture.
    None,
    /// A short text, such as a country's code.
    Text(&'a str),
    /// A picture of its own, such as a country's flag, drawn
    /// [`PICTURE_WIDTH`] across in the button's place.
    Picture(Arc<Pixmap>),
    /// A picture on its way, whose place stays empty: a text there would jump
    /// to the picture a moment later.
    Coming,
}

/// Row `line`, from `top` down at the shipped size, `h` high, lit under the
/// pointer, in `accent`.
pub(crate) fn draw(s: &mut Sheet, top: f32, h: f32, line: &Line, accent: Rgba, lit: bool) {
    draw_badged(s, top, h, line, accent, lit, Badge::None);
}

/// As [`draw`], with `badge` on the button.
pub(crate) fn draw_badged(
    s: &mut Sheet,
    top: f32,
    h: f32,
    line: &Line,
    accent: Rgba,
    lit: bool,
    badge: Badge,
) {
    let (left, right) = (s.left(), s.right());
    let y0 = s.p0.y + s.g(top);
    let middle = y0 + s.g(h) / 2.0;
    if lit {
        s.scene.push(RoundedRect {
            p0: Point::new(left + s.g(4.0), y0 + s.g(2.0)),
            p1: Point::new(right - s.g(4.0), y0 + s.g(h - 2.0)),
            radii: [s.g(9.0); 4],
            color: s.ink(0.05),
        });
    }
    let side = s.g(BUTTON);
    let x = left + s.g(PAD);
    let c = Point::new(x + side / 2.0, middle);
    // A flag has an edge of its own, which the tile would only frame, and a
    // tile in the place of one on its way would go as the flag comes.
    if !matches!(badge, Badge::Picture(_) | Badge::Coming) {
        s.scene.push(RoundedRect {
            p0: Point::new(c.x - side / 2.0, c.y - side / 2.0),
            p1: Point::new(c.x + side / 2.0, c.y + side / 2.0),
            radii: [s.g(8.0); 4],
            color: if line.on {
                accent.faded(0.16 * s.fade)
            } else {
                s.ink(0.05)
            },
        });
    }
    let ink = if line.on {
        s.faded(accent)
    } else {
        s.ink(0.55)
    };
    match badge {
        Badge::None => s.pen.icon(s.scene, line.picture, c, s.g(16.0), ink),
        Badge::Text(text) => {
            let size = s.g(9.5);
            let at = Point::new(c.x, c.y - s.pen.capitals(0.0, size));
            s.pen.write(s.scene, text, at, Align::Middle, size, ink);
        }
        Badge::Picture(pixmap) => {
            let (across, down) = pixmap.size();
            let half = |px: usize| px as f32 / s.pen.scale / 2.0;
            let at = Point::new(c.x - half(across), c.y - half(down));
            s.scene.push(Bitmap::new(pixmap, at, s.pen.scale, s.fade));
        }
        Badge::Coming => {}
    }
    let figure_size = s.g(11.0);
    let figure_w = s.pen.width(line.figure, figure_size);
    let tx = x + side + s.g(12.0);
    let room = right - s.g(PAD) - figure_w - s.g(10.0) - tx;
    let size = s.g(11.5);
    let name = s.pen.fit_in(Family::Sans, line.name, room, size);
    let at = Point::new(tx, middle - s.g(6.5));
    let ink = s.ink(0.92);
    s.pen.write(s.scene, &name, at, Align::Start, size, ink);
    let small = s.g(9.5);
    let detail = s.pen.fit_in(Family::Sans, line.detail, room, small);
    let at = Point::new(tx, middle + s.g(8.0));
    let ink = s.ink(0.45);
    s.pen.write(s.scene, &detail, at, Align::Start, small, ink);
    let lift = s.pen.capitals(0.0, figure_size);
    let at = Point::new(right - s.g(PAD), middle - lift);
    let ink = if line.on { s.faded(accent) } else { s.ink(0.6) };
    s.pen
        .write(s.scene, line.figure, at, Align::End, figure_size, ink);
}

/// A line of what is missing, such as no devices, in a row from `top`.
pub(crate) fn draw_empty(s: &mut Sheet, top: f32, text: &str) {
    let size = s.g(10.5);
    let middle = s.p0.y + s.g(top + ROW / 2.0);
    let at = Point::new(s.left() + s.g(PAD), middle - s.pen.capitals(0.0, size));
    let ink = s.ink(0.4);
    s.pen.write(s.scene, text, at, Align::Start, size, ink);
}

/// A switch at the end of a tile's title line, from `top` down, `on` or
/// not, in the toggle's look the settings chose, as theirs are.
pub(crate) fn draw_switch(s: &mut Sheet, top: f32, on: bool, lit: bool) {
    let [a, _] = switch_rect(s, top);
    let ink = crate::looks::Ink::new(s.pen.theme, s.fade);
    let look = s.pen.controls.toggle;
    crate::looks::toggle(s.scene, s.pen, look, a, on, lit, ink);
}

/// The switch on the title line of a tile from `top` down.
pub(crate) fn switch_rect(s: &Sheet, top: f32) -> [Point; 2] {
    let (w, h) = crate::looks::TOGGLE;
    let x1 = s.right() - s.g(PAD);
    let y = s.p0.y + s.g(top + 15.0);
    [Point::new(x1 - w, y - h / 2.0), Point::new(x1, y + h / 2.0)]
}

#[cfg(test)]
mod tests {
    use renderer::Scene;

    use super::*;
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::{Drawn, drawn};
    use crate::testing::with_pen;

    /// The network's, the VPN's and Bluetooth's rows: the picture is the
    /// set's, on its button, in the accent while its thing is in use, and a
    /// badge in its place where there is one.
    #[test]
    fn every_row_s_picture_is_a_symbol_in_the_set() {
        let accent = Rgba::from_hex(0x3080c0, 1.0);
        let row = |on: bool, badge: Badge| {
            with_pen(|pen| {
                pen.icons.set = IconSet::GameIcons;
                drawn(|| {
                    let mut scene = Scene::new();
                    let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                    let line = Line {
                        picture: Symbol::Headphones,
                        on,
                        name: "Headphones",
                        detail: "connected",
                        figure: "80%",
                    };
                    draw_badged(&mut s, 0.0, ROW, &line, accent, false, badge);
                    s.ink(0.55)
                })
            })
        };
        for on in [true, false] {
            let (ink, icons) = row(on, Badge::None);
            assert_eq!(icons.len(), 1);
            let icon = icons[0];
            assert_eq!(
                (icon.set, icon.symbol),
                (IconSet::GameIcons, Symbol::Headphones)
            );
            assert_eq!(icon.color, if on { accent } else { ink });
            assert_eq!(icon.center.y, ROW / 2.0);
        }
        assert!(row(true, Badge::Text("DE")).1.is_empty());
    }

    /// A country's row with `badge`, on a surface `scale` physical pixels
    /// to the logical: what it drew, the icons among it, and the button's
    /// middle.
    fn badged(badge: Badge, scale: f32) -> (Scene, Vec<Drawn>, Point) {
        let ((scene, middle), icons) = with_pen(|pen| {
            pen.scale = scale;
            drawn(|| {
                let mut scene = Scene::new();
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                let middle = Point::new(s.left() + PAD + BUTTON / 2.0, ROW / 2.0);
                let line = Line {
                    picture: Symbol::Shield,
                    on: true,
                    name: "Germany",
                    detail: "DE#775 · Frankfurt · 1120 servers",
                    figure: "41%",
                };
                let accent = Rgba::from_hex(0x3080c0, 1.0);
                draw_badged(&mut s, 0.0, ROW, &line, accent, false, badge);
                (scene, middle)
            })
        });
        (scene, icons, middle)
    }

    /// The button's tiles among the shapes in `scene`, round `middle`.
    fn tiles(scene: &Scene, middle: Point) -> usize {
        let half = BUTTON / 2.0;
        let tile = [
            Point::new(middle.x - half, middle.y - half),
            Point::new(middle.x + half, middle.y + half),
        ];
        scene.shapes.iter().filter(|s| s.bounds() == tile).count()
    }

    /// The flag centred where the button would be, in place of the country's
    /// code and the code's tile.
    #[test]
    fn a_flag_stands_in_the_button_s_place_without_its_tile() {
        // Drawn for two physical pixels to the logical, as `icons::icon`
        // draws it for such a surface.
        let side = (2.0 * PICTURE_WIDTH) as usize;
        let flag = Pixmap::new((side, side), vec![255; side * side * 4]);
        let (scene, icons, middle) = badged(Badge::Picture(flag), 2.0);
        assert!(icons.is_empty(), "no picture of the row's own");
        let pictures: Vec<[Point; 2]> = (scene.shapes.iter())
            .filter(|s| s.pixels().is_some())
            .map(|s| s.bounds())
            .collect();
        let half = PICTURE_WIDTH / 2.0;
        let around = [
            Point::new(middle.x - half, middle.y - half),
            Point::new(middle.x + half, middle.y + half),
        ];
        assert_eq!(pictures, [around], "{PICTURE_WIDTH} logical pixels across");
        assert_eq!(tiles(&scene, middle), 0);
    }

    /// Without the tile or the code, either of which would jump to the flag a
    /// moment later, as the launcher leaves the place of an app's icon on its
    /// way.
    #[test]
    fn a_flag_on_its_way_leaves_its_place_empty() {
        let (scene, icons, middle) = badged(Badge::Coming, 1.0);
        assert!(icons.is_empty());
        assert!(!scene.shapes.iter().any(|s| s.pixels().is_some()));
        assert_eq!(tiles(&scene, middle), 0);
        let code = |scene: &Scene| {
            let at = crate::testing::written_in(scene, Family::Sans, "DE", 9.5).unwrap();
            at.len()
        };
        assert_eq!(code(&scene), 0);
        let (scene, _, middle) = badged(Badge::Text("DE"), 1.0);
        assert_eq!(code(&scene), 1, "where no flag is");
        assert_eq!(tiles(&scene, middle), 1, "where no flag is");
    }
}
