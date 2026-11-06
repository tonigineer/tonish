//! What the widgets' panels share, so that they read as one family and a
//! new widget's panel needs nothing of its own for it: their width and the
//! room in from their sides at the shipped size, the sizes and shades of
//! their text, and the pieces they are built of. The traffic's panel set
//! these; the others follow it.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::{Align, Pen, grown};
use crate::fonts::{Face, Family};

/// At the shipped size: a panel's width, and the room in from its sides.
pub(crate) const WIDTH: f32 = 300.0;
pub(crate) const INSET: f32 = 20.0;
/// The size of a heading's title, a figure's name and what says more under
/// it, and a row's name and value, at the shipped size.
const TITLE: f32 = 10.0;
const NAME: f32 = 10.5;
const UNDER: f32 = 9.5;
pub(crate) const ROW: f32 = 11.0;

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

    /// What the heading says at its right, cut to `room`.
    pub fn title_right(&mut self, y: f32, text: &str, room: f32) {
        let size = self.g(TITLE);
        let text = self.pen.fit_in(Family::Sans, text, room, size);
        let (at, ink) = (self.at(self.right(), y), self.ink(0.5));
        self.pen.write(self.scene, &text, at, Align::End, size, ink);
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

    /// A row: its name at the left of line `y`, and its value at the right
    /// in `face`, in `color` or else the text's, cut to the room left.
    pub fn row(&mut self, y: f32, name: &str, value: &str, face: Face, color: Option<Rgba>) {
        let named = self.row_name(y, name);
        let size = self.g(ROW);
        let room = self.right() - self.left() - named - self.g(12.0);
        let value = self.pen.fit_in(face, value, room, size);
        let color = color.map_or_else(|| self.ink(0.85), |c| self.faded(c));
        let at = self.at(self.right(), y);
        self.pen
            .write_in(face, self.scene, &value, at, Align::End, size, color);
    }

    /// A title over the rows after it, at the left of line `y`.
    pub fn rows_title(&mut self, y: f32, text: &str) {
        let (at, size, ink) = (self.at(self.left(), y), self.g(9.0), self.ink(0.45));
        self.pen
            .write(self.scene, text, at, Align::Start, size, ink);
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
}
