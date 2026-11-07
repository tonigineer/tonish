//! What the widgets' panels share, so that they read as one family and a
//! new widget's panel needs nothing of its own for it: their width and the
//! room in from their sides at the shipped size, the sizes and shades of
//! their text, and the pieces they are built of: a heading, rows, and
//! tiles that group what belongs together.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::glyphs::Glyph;
use super::{Align, Pen, grown};
use crate::fonts::Family;

/// At the shipped size: a panel's width, and the room in from its sides.
pub(crate) const WIDTH: f32 = 300.0;
pub(crate) const INSET: f32 = 20.0;
/// The size of a heading's title, a figure's name and what says more under
/// it, and a row's name and value, at the shipped size.
const TITLE: f32 = 10.0;
const NAME: f32 = 10.5;
const UNDER: f32 = 9.5;
pub(crate) const ROW: f32 = 11.0;
/// At the shipped size: where the heading with a badge ends, how high a
/// fact's tile is, the room inside a tile, and between two tiles.
pub(crate) const HEADER: f32 = 64.0;
pub(crate) const FACT: f32 = 50.0;
pub(crate) const PAD: f32 = 14.0;
pub(crate) const SPACE: f32 = 10.0;

/// A panel as it is drawn: on the card whose top-left corner is `p0`,
/// grown with the bar's text `size`, faded in by `fade`.
pub(crate) struct Sheet<'s, 'p, 'f> {
    pub scene: &'s mut Scene,
    pub pen: &'p mut Pen<'f>,
    pub p0: Point,
    size: f32,
    pub fade: f32,
}

impl<'s, 'p, 'f> Sheet<'s, 'p, 'f> {
    pub fn new(
        scene: &'s mut Scene,
        pen: &'p mut Pen<'f>,
        p0: Point,
        size: f32,
        fade: f32,
    ) -> Self {
        Self {
            scene,
            pen,
            p0,
            size,
            fade,
        }
    }

    /// `v` of the layout at the shipped size, at the panel's.
    pub fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// Where its lines start and end across.
    pub fn left(&self) -> f32 {
        self.p0.x + self.g(INSET)
    }

    pub fn right(&self) -> f32 {
        self.p0.x + self.g(WIDTH - INSET)
    }

    /// `x` across, and `y` down from the top in the layout at the shipped
    /// size.
    pub fn at(&self, x: f32, y: f32) -> Point {
        Point::new(x, self.p0.y + self.g(y))
    }

    /// The scheme's text at opacity `a`, faded in.
    pub fn ink(&self, a: f32) -> Rgba {
        self.pen.theme.on_surface.alpha(a * self.fade)
    }

    /// `color`, a setting's or the scheme's, faded in.
    pub fn faded(&self, color: Rgba) -> Rgba {
        color.faded(self.fade)
    }

    /// The heading's title, in capitals, at the left of line `y`.
    pub fn title(&mut self, y: f32, text: &str) {
        let at = self.at(self.left(), y);
        let (size, ink) = (self.g(TITLE), self.ink(0.5));
        self.pen
            .write(self.scene, text, at, Align::Start, size, ink);
    }

    /// A figure's name at `x` on line `y`, a dot in its `color` before it.
    pub fn named(&mut self, x: f32, y: f32, name: &str, color: Rgba) {
        let size = self.g(NAME);
        let middle = self.pen.capitals(self.p0.y + self.g(y), size);
        self.scene.push(Circle {
            center: Point::new(x + self.g(3.0), middle),
            r: self.g(3.0),
            color: self.faded(color),
        });
        let (at, ink) = (self.at(x + self.g(11.0), y), self.ink(0.55));
        self.pen
            .write(self.scene, name, at, Align::Start, size, ink);
    }

    /// What says more under a figure, at `x` on line `y`, cut to `room`.
    pub fn under(&mut self, x: f32, y: f32, text: &str, room: f32) {
        let size = self.g(UNDER);
        let text = self.pen.fit_in(Family::Sans, text, room, size);
        let (at, ink) = (self.at(x, y), self.ink(0.4));
        self.pen
            .write(self.scene, &text, at, Align::Start, size, ink);
    }

    /// A row's name at the left of line `y`. Returns how long it is.
    pub fn row_name(&mut self, y: f32, name: &str) -> f32 {
        let size = self.g(ROW);
        let (at, ink) = (self.at(self.left(), y), self.ink(0.55));
        self.pen
            .write(self.scene, name, at, Align::Start, size, ink);
        self.pen.width(name, size)
    }

    /// The faint rule across the panel at `y`, between its parts.
    pub fn rule(&mut self, y: f32) {
        let top = self.p0.y + self.g(y);
        let color = self.ink(0.08);
        self.scene.push(RoundedRect {
            p0: Point::new(self.left(), top),
            p1: Point::new(self.right(), top + 1.0),
            radii: [0.0; 4],
            color,
        });
    }

    /// The heading: `glyph` on a badge in `color` at the top left, the
    /// panel's `title` beside it, and `subtitle` under the title, cut to
    /// the room there is. What follows starts at [`HEADER`].
    pub fn header(&mut self, glyph: Glyph, title: &str, subtitle: &str, color: Rgba) {
        let (x, side) = (self.left(), self.g(36.0));
        let top = self.p0.y + self.g(18.0);
        self.scene.push(RoundedRect {
            p0: Point::new(x, top),
            p1: Point::new(x + side, top + side),
            radii: [self.g(10.0); 4],
            color: color.faded(0.16 * self.fade),
        });
        let middle = Point::new(x + side / 2.0, top + side / 2.0);
        glyph.draw(self.scene, middle, self.g(20.0), self.faded(color));
        let x = x + side + self.g(12.0);
        let (size, ink) = (self.g(13.5), self.ink(0.92));
        let at = self.at(x, 29.0);
        self.pen
            .write(self.scene, title, at, Align::Start, size, ink);
        let size = self.g(10.0);
        let subtitle = self
            .pen
            .fit_in(Family::Sans, subtitle, self.right() - x, size);
        let (at, ink) = (self.at(x, 46.0), self.ink(0.5));
        self.pen
            .write(self.scene, &subtitle, at, Align::Start, size, ink);
    }

    /// A tile, a faint rounded box that groups what is drawn on it, from
    /// `x0` to `x1` across and from `y0` to `y1` down the layout.
    pub fn tile(&mut self, x0: f32, x1: f32, y0: f32, y1: f32) {
        let color = self.ink(0.045);
        self.scene.push(RoundedRect {
            p0: self.at(x0, y0),
            p1: self.at(x1, y1),
            radii: [self.g(10.0); 4],
            color,
        });
    }

    /// A small title at the top left of a tile from `x0` to `x1` whose top
    /// is `y`, and `note` at its top right, faint.
    pub fn tile_title(&mut self, x0: f32, x1: f32, y: f32, title: &str, note: &str) {
        let (pad, size) = (self.g(PAD), self.g(10.0));
        let (at, ink) = (self.at(x0 + pad, y + 17.0), self.ink(0.6));
        self.pen
            .write(self.scene, title, at, Align::Start, size, ink);
        let (at, size, ink) = (self.at(x1 - pad, y + 17.0), self.g(9.0), self.ink(0.35));
        self.pen.write(self.scene, note, at, Align::End, size, ink);
    }

    /// A fact on a tile of its own from `x0` to `x1` whose top is `y`: its
    /// name, small, its value under it, and under that a meter at a share
    /// in a colour, where it has one.
    pub fn fact(
        &mut self,
        [x0, x1]: [f32; 2],
        y: f32,
        name: &str,
        value: &str,
        meter: Option<(f32, Rgba)>,
    ) {
        self.tile(x0, x1, y, y + FACT);
        let pad = self.g(PAD);
        let (at, size, ink) = (self.at(x0 + pad, y + 15.0), self.g(9.5), self.ink(0.5));
        self.pen
            .write(self.scene, name, at, Align::Start, size, ink);
        let size = self.g(12.5);
        let value = self
            .pen
            .fit_in(Family::Sans, value, x1 - x0 - 2.0 * pad, size);
        let (at, ink) = (self.at(x0 + pad, y + 31.0), self.ink(0.92));
        self.pen
            .write(self.scene, &value, at, Align::Start, size, ink);
        if let Some((share, color)) = meter {
            let top = self.p0.y + self.g(y + 41.0);
            let room = [
                Point::new(x0 + pad, top),
                Point::new(x1 - pad, top + self.g(3.0)),
            ];
            let track = self.ink(0.08);
            draw_meter(self.scene, room, Some(share), track, self.faded(color));
        }
    }
}

/// A meter in `room`, filled to `share` in `color` over a track in `track`,
/// its ends round. Without a share, the track alone.
pub(crate) fn draw_meter(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    share: Option<f32>,
    track: Rgba,
    color: Rgba,
) {
    let r = (p1.y - p0.y) / 2.0;
    scene.push(RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color: track,
    });
    if let Some(s) = share.map(|s| s.clamp(0.0, 1.0)).filter(|s| *s > 0.0) {
        // Never shorter than its own round ends, so that a little shows as
        // a dot rather than as a sliver.
        let x = p0.x + ((p1.x - p0.x) * s).max(2.0 * r);
        scene.push(RoundedRect {
            p0,
            p1: Point::new(x.min(p1.x), p1.y),
            radii: [r; 4],
            color,
        });
    }
}
