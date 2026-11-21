//! What the network's and the Bluetooth's panels are made of, in the sound
//! panel's look: rows of a thing each, its picture on a button, its name
//! over what says more of it, and a figure at the row's end; and a switch
//! on a tile's title.

use renderer::{Bitmap, Point, Rgba, RoundedRect};

use super::Align;
use super::sheet::{PAD, Sheet};
use super::sound::pictures::{self, Picture};
use crate::fonts::Family;

/// A row at the shipped size, and its button.
pub(crate) const ROW: f32 = 44.0;
const BUTTON: f32 = 26.0;

/// What a row shows.
pub(crate) struct Line<'a> {
    pub picture: Picture,
    /// In the accent, as a thing in use is.
    pub on: bool,
    pub name: &'a str,
    pub detail: &'a str,
    pub figure: &'a str,
}

/// `p` in `color`, `side` long, its middle at `c`.
pub(crate) fn picture(s: &mut Sheet, p: Picture, c: Point, side: f32, color: Rgba) {
    let px = (side * s.pen.scale).round() as usize;
    let pixmap = pictures::pixmap(p, px, color);
    let at = Point::new(c.x - side / 2.0, c.y - side / 2.0);
    s.scene.push(Bitmap::new(pixmap, at, s.pen.scale, 1.0));
}

/// Row `line`, from `top` down at the shipped size, `h` high, lit under the
/// pointer, in `accent`.
pub(crate) fn draw(s: &mut Sheet, top: f32, h: f32, line: &Line, accent: Rgba, lit: bool) {
    draw_badged(s, top, h, line, accent, lit, None);
}

/// As [`draw`], with `badge`, such as a country's code, on the button in
/// place of the picture, where there is one.
pub(crate) fn draw_badged(
    s: &mut Sheet,
    top: f32,
    h: f32,
    line: &Line,
    accent: Rgba,
    lit: bool,
    badge: Option<&str>,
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
    let ink = if line.on {
        s.faded(accent)
    } else {
        s.ink(0.55)
    };
    match badge {
        Some(text) => {
            let size = s.g(9.5);
            let at = Point::new(c.x, c.y - s.pen.capitals(0.0, size));
            s.pen.write(s.scene, text, at, Align::Middle, size, ink);
        }
        None => picture(s, line.picture, c, s.g(16.0), ink),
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
