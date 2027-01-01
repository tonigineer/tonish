//! What the widgets' panels share, so that they read as one family and a
//! new widget's panel needs nothing of its own for it: their width and the
//! room in from their sides at the shipped size, the sizes and shades of
//! their text, and the pieces they are built of: a heading or a band at
//! their top, rows, lists that scroll, fields to type in, tiles that group
//! what belongs together, and the shadow under a card.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::{Align, Pen, grown};
use crate::config::Shadow;
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::looks;
use crate::motion::ease;
use crate::typing::Typing;
use crate::units::Span;

/// At the shipped size: a panel's width, and the room in from its sides.
pub(crate) const WIDTH: f32 = 300.0;
pub(crate) const INSET: f32 = 20.0;
/// The size of a figure's name and what says more under it, and a row's
/// name and value, at the shipped size.
const NAME: f32 = 10.5;
const UNDER: f32 = 9.5;
/// How far in from a figure's left its name starts, past its dot, at the
/// shipped size.
const NAME_IN: f32 = 11.0;
pub(crate) const ROW: f32 = 11.0;
/// At the shipped size, where the heading with a badge ends.
pub(crate) const HEADER: f32 = 64.0;
/// At the shipped size: where every panel's heading has the button that
/// closes the panel, which shows the pin while the panel is pinned, its
/// middle in from the panel's right side and down from its top.
pub(crate) const BUTTON: (f32, f32) = (INSET + 6.0, 36.0);
/// At the shipped size: the room the heading's words keep from where they
/// may end for the button, and the button's side, so that the button is as
/// large as the room the words leave it. 18 is about the room that a × in
/// text of size 17 takes, or a pin 14 high.
const BUTTON_ROOM: f32 = 18.0;
/// At the shipped size: the room inside a tile, and between two tiles.
pub(crate) const PAD: f32 = 14.0;
pub(crate) const SPACE: f32 = 10.0;
/// At the shipped size, the middle of a tile's title line down from its
/// top, which a word at the line's end lines up with.
pub(crate) const TITLE_LINE: f32 = 17.0;

// ── Panels of two figures ────────────────────────────────────────────────────

/// At the shipped size, a panel of two figures, as the traffic's, the
/// system's and the sound's are: its width, and across the band at its
/// top, its title's column and each figure's, and the room after each. The
/// band holds the title beside the figures rather than a heading over them,
/// so that a panel over a graph stays wider than it is tall.
pub(crate) const PAIR_WIDTH: f32 = 440.0;
pub(crate) const PAIR_TITLE_W: f32 = 146.0;
const PAIR_FIGURE_W: f32 = 110.0;
const PAIR_APART: f32 = 10.0;
/// The title's picture, on a chip at the left of its column, and how far in
/// the title and what is under it start, past the chip: beside it rather
/// than under it, which the chip would reach into.
const PAIR_CHIP: f32 = 20.0;
pub(crate) const PAIR_TITLE_IN: f32 = 27.0;
/// The figures' size on the band, at the shipped size, as the traffic's
/// are at its font's shipped size.
pub(crate) const PAIR_BIG: f32 = 17.0;
/// How small a band's figure is written to fit its column, as a share of
/// its size; one longer still is cut.
const FIGURE_SMALLEST: f32 = 0.75;
/// The size of what is under the band's title, at the shipped size.
pub(crate) const PAIR_SUBTITLE_SIZE: f32 = 9.5;
/// At the shipped size, where what is under the band starts: the graph of
/// a panel of two figures, or the tiles of one without a graph, such as the
/// sound's, so that both start their body on one line.
pub(crate) const BAND: f32 = 74.0;
/// At the shipped size, how high a panel is that has its band alone, with
/// no figures, as where its service is missing: the title and two lines
/// under it, with as much room under them as over the chip.
pub(crate) const BAND_ALONE: f32 = 64.0;
/// Down a panel of two figures, the middles of its lines: the title's, the
/// first of what it is under the title, which takes two at most, `PAIR_LINE`
/// apart, a figure's name's, the figure's and what says more under it; the
/// graph's frame, which leaves the room under it for its times and its
/// readout; the rule under them; and the first row under the rule, each
/// line of rows `PAIR_ROW` after the one before, with `PAIR_FOOT` under the
/// last.
pub(crate) const PAIR_TITLE: f32 = 24.0;
pub(crate) const PAIR_SUBTITLE: f32 = 39.0;
const PAIR_LINE: f32 = 12.0;
pub(crate) const PAIR_NAME: f32 = 24.0;
const PAIR_FIGURE: f32 = 44.0;
pub(crate) const PAIR_UNDER: f32 = 61.0;
pub(crate) const PAIR_GRAPH: (f32, f32) = (BAND, 142.0);
pub(crate) const PAIR_RULE: f32 = 180.0;
pub(crate) const PAIR_ROWS: f32 = 200.0;
pub(crate) const PAIR_ROW: f32 = 24.0;
pub(crate) const PAIR_FOOT: f32 = 22.0;
/// Where a panel of two figures has its button, in from its right side and
/// down from its top: level with its title, as it has no heading.
pub(crate) const PAIR_BUTTON: (f32, f32) = (BUTTON.0, 23.0);
/// The room between the two columns its rows take.
const PAIR_COLUMNS_APART: f32 = 28.0;

/// The graph's frame on a panel of two figures whose top left corner is
/// `p0`, grown with the bar's text `size`.
pub(crate) fn pair_graph(p0: Point, size: f32) -> [Point; 2] {
    let g = |v| grown(size, v);
    [
        Point::new(p0.x + g(INSET), p0.y + g(PAIR_GRAPH.0)),
        Point::new(p0.x + g(PAIR_WIDTH - INSET), p0.y + g(PAIR_GRAPH.1)),
    ]
}

/// Where figure `i` on the band of a panel of two figures is across, from
/// where to where, at the shipped size.
pub(crate) fn pair_figure_across(i: usize) -> [f32; 2] {
    let x = INSET + PAIR_TITLE_W + PAIR_APART + (PAIR_FIGURE_W + PAIR_APART) * i as f32;
    [x, x + PAIR_FIGURE_W]
}

/// Whether `at` is on `rect`.
pub(crate) fn inside([p0, p1]: [Point; 2], at: Point) -> bool {
    (p0.x..p1.x).contains(&at.x) && (p0.y..p1.y).contains(&at.y)
}

/// A figure of a panel of two figures: its name, its figure, what says more
/// under it, and its colour.
pub(crate) type PairFigure<'a> = (&'a str, &'a str, &'a str, Rgba);

/// A figure of a band as [`Sheet::marked_band`] takes it, as a
/// [`PairFigure`] but for its value.
pub(crate) type MarkedFigure<'a> = (&'a str, PairValue<'a>, &'a str, Rgba);

/// What a band's figure says: text, or a duration, which is drawn from its
/// pieces, its units faint, as [`Pen::write_span`] draws it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PairValue<'a> {
    Text(&'a str),
    Span(Span),
}

/// A panel as it is drawn: on the card whose top-left corner is `p0`,
/// grown with the bar's text `size`, faded in by `fade`.
pub(crate) struct Sheet<'s, 'p, 'f> {
    pub scene: &'s mut Scene,
    pub pen: &'p mut Pen<'f>,
    pub p0: Point,
    size: f32,
    pub fade: f32,
    /// Its width at the shipped size, [`WIDTH`] but for a wider panel.
    width: f32,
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
            width: WIDTH,
        }
    }

    /// As wide as `width` at the shipped size.
    pub fn wide(self, width: f32) -> Self {
        Self { width, ..self }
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
        self.p0.x + self.g(self.width - INSET)
    }

    /// `x` across, and `y` down from the top in the layout at the shipped
    /// size.
    pub fn at(&self, x: f32, y: f32) -> Point {
        Point::new(x, self.p0.y + self.g(y))
    }

    /// The top-left corner of a choice's or a button's box from `x` across
    /// and its middle `middle` down the layout at the shipped size: the
    /// controls keep their own height whatever the panel's size, as the
    /// switch does.
    pub fn control_at(&self, x: f32, middle: f32) -> Point {
        let y = self.p0.y + self.g(middle) - looks::CHOICE / 2.0;
        Point::new(self.p0.x + self.g(x), y)
    }

    /// The scheme's text at opacity `a`, faded in.
    pub fn ink(&self, a: f32) -> Rgba {
        self.pen.theme.on_surface.alpha(a * self.fade)
    }

    /// `color`, a setting's or the scheme's, faded in.
    pub fn faded(&self, color: Rgba) -> Rgba {
        color.faded(self.fade)
    }

    /// A figure's name at `x` on line `y` in `ink`, a dot in its `color`
    /// before it.
    fn named(&mut self, x: f32, y: f32, name: &str, color: Rgba, ink: Rgba) {
        let size = self.g(NAME);
        let middle = self.pen.capitals(self.p0.y + self.g(y), size);
        self.scene.push(Circle {
            center: Point::new(x + self.g(3.0), middle),
            r: self.g(3.0),
            color: self.faded(color),
        });
        let at = self.at(x + self.g(NAME_IN), y);
        self.pen
            .write(self.scene, name, at, Align::Start, size, ink);
    }

    /// A chevron after `name`, figure `i`'s on the band, which says that a
    /// press on the figure turns to a page of its own, as a drive's says on
    /// the disks' panel.
    pub fn figure_opens(&mut self, i: usize, name: &str) {
        let [x, _] = self.pair_figure(i);
        let size = self.g(NAME);
        let end = x + self.g(NAME_IN) + self.pen.width(name, size);
        let middle = self.pen.capitals(self.p0.y + self.g(PAIR_NAME), size);
        let (at, ink) = (Point::new(end + self.g(8.0), middle), self.ink(0.45));
        (self.pen).icon(self.scene, Symbol::ChevronRight, at, self.g(9.0), ink);
    }

    /// What says more under a figure, at `x` on line `y`, cut to `room`.
    pub fn under(&mut self, x: f32, y: f32, text: &str, room: f32) {
        let size = self.g(UNDER);
        let text = self.pen.fit_in(Family::Sans, text, room, size);
        let (at, ink) = (self.at(x, y), self.ink(0.4));
        self.pen
            .write(self.scene, &text, at, Align::Start, size, ink);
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

    /// The band at the top of a panel of two figures: `symbol` and `title`
    /// at the left, `subtitle` under the title on two lines at most, where
    /// there is one, and beside them each of `figures`, its name with a dot
    /// in its colour, the figure `big` in `face`, and what says more under
    /// it.
    pub fn band(
        &mut self,
        (symbol, title, subtitle): (Symbol, &str, Option<&str>),
        figures: &[PairFigure],
        face: crate::fonts::Face,
        big: f32,
    ) {
        // The picture on a chip in the accent, as the other panels' headings
        // have it on a badge, smaller.
        let primary = self.pen.theme.primary;
        let ink = self.faded(primary);
        let mark = |scene: &mut Scene, pen: &mut Pen, centre, side| {
            pen.icon(scene, symbol, centre, side, ink);
        };
        let figures: Vec<MarkedFigure> = (figures.iter())
            .map(|&(name, figure, under, color)| (name, PairValue::Text(figure), under, color))
            .collect();
        self.marked_band((mark, primary), (title, subtitle), &figures, face, big);
    }

    /// [`Sheet::band`] with a picture that is no symbol, such as the logo
    /// the icon theme gives the system: `mark` draws it from its middle and
    /// its side, on a chip in `chip_color`. A figure may be a duration.
    pub fn marked_band(
        &mut self,
        (mark, chip_color): (impl FnOnce(&mut Scene, &mut Pen, Point, f32), Rgba),
        (title, subtitle): (&str, Option<&str>),
        figures: &[MarkedFigure],
        face: crate::fonts::Face,
        big: f32,
    ) {
        let left = self.left();
        let room = self.g(PAIR_TITLE_W);
        let size = self.g(12.5);
        let middle = self.p0.y + self.g(PAIR_TITLE);
        let (chip, side) = (self.g(PAIR_CHIP), self.g(13.0));
        let centre = Point::new(left + chip / 2.0, self.pen.capitals(middle, size));
        self.scene.push(RoundedRect {
            p0: Point::new(centre.x - chip / 2.0, centre.y - chip / 2.0),
            p1: Point::new(centre.x + chip / 2.0, centre.y + chip / 2.0),
            radii: [self.g(6.0); 4],
            color: chip_color.faded(0.16 * self.fade),
        });
        mark(self.scene, self.pen, centre, side);
        let x = left + self.g(PAIR_TITLE_IN);
        let text = self.pen.fit_in(Family::Sans, title, left + room - x, size);
        let ink = self.ink(0.92);
        self.pen.write(
            self.scene,
            &text,
            Point::new(x, middle),
            Align::Start,
            size,
            ink,
        );
        if let Some(subtitle) = subtitle {
            let ink = self.ink(0.5);
            self.band_subtitle(subtitle, ink);
        }
        let wide = self.g(PAIR_FIGURE_W);
        for (i, &(name, figure, under, color)) in figures.iter().enumerate() {
            let [x, _] = self.pair_figure(i);
            self.named(x, PAIR_NAME, name, color, self.faded(color));
            // A figure a little too long for its column is written smaller
            // rather than cut, as an uptime past ten hours is: its end is
            // the part that changes.
            let (text, span) = match figure {
                PairValue::Text(text) => (text.to_owned(), None),
                PairValue::Span(span) => (span.to_string(), Some(span)),
            };
            let over = match &span {
                Some(span) => self.pen.span_width(face, span, big),
                None => self.pen.width_in(face, &text, big),
            } / wide;
            let big = big / over.clamp(1.0, 1.0 / FIGURE_SMALLEST);
            // Only past the smallest size is it cut: one shrunk to its
            // column is as wide as it to the rounding, which cuts it too.
            let cut = over * FIGURE_SMALLEST > 1.0;
            let at = self.at(x, PAIR_FIGURE);
            let ink = self.faded(color);
            match span {
                // A duration that would be cut is cut as its text is,
                // which an ellipsis can end.
                Some(span) if !cut => {
                    (self.pen).write_span(face, self.scene, &span, at, Align::Start, big, ink);
                }
                _ => {
                    let text = match cut {
                        true => self.pen.fit_in(face, &text, wide, big),
                        false => text,
                    };
                    self.pen
                        .write_in(face, self.scene, &text, at, Align::Start, big, ink);
                }
            }
            self.under(x, PAIR_UNDER, under, wide);
        }
    }

    /// The subtitle under a band's title, where [`Sheet::band`] writes it,
    /// in `ink`, as the NZXT panel says in the alert's colour why its modes'
    /// chips are locked: up to two lines beside the figures.
    pub fn band_subtitle(&mut self, subtitle: &str, ink: Rgba) {
        let x = self.left() + self.g(PAIR_TITLE_IN);
        let size = self.g(PAIR_SUBTITLE_SIZE);
        let room = self.left() + self.g(PAIR_TITLE_W) - x;
        let pen = &mut *self.pen;
        let mut lines = crate::fonts::wrap(subtitle, room, |l| pen.width(l, size));
        // A third line and past it go into the second, cut short.
        if lines.len() > 2 {
            let rest = lines[1..].join(" ");
            lines.truncate(1);
            lines.push(rest);
        }
        for (k, line) in lines.iter().enumerate() {
            let line = self.pen.fit_in(Family::Sans, line, room, size);
            let at = self.at(x, PAIR_SUBTITLE + k as f32 * PAIR_LINE);
            self.pen
                .write(self.scene, &line, at, Align::Start, size, ink);
        }
    }

    /// One line under the title of a band without figures, where
    /// [`Sheet::band`] writes its subtitle, but in `ink` and as wide as the
    /// panel, cut short where it is longer, as the power mode's says in the
    /// alert's colour why a switch didn't happen.
    pub fn band_line(&mut self, text: &str, ink: Rgba) {
        let x = self.left() + self.g(PAIR_TITLE_IN);
        let size = self.g(PAIR_SUBTITLE_SIZE);
        let text = self.pen.fit_in(Family::Sans, text, self.right() - x, size);
        let at = self.at(x, PAIR_SUBTITLE);
        self.pen
            .write(self.scene, &text, at, Align::Start, size, ink);
    }

    /// Where figure `i` on the band is across, from where to where.
    pub fn pair_figure(&self, i: usize) -> [f32; 2] {
        pair_figure_across(i).map(|x| self.p0.x + self.g(x))
    }

    /// Row cell `k` under the rule of a panel of two figures, from line
    /// `from` down: two to a line, the first at the left, line after line
    /// `PAIR_ROW` apart. Its left and right across, and its line's middle.
    pub fn pair_cell(&self, k: usize, from: f32) -> ([f32; 2], f32) {
        let (left, right) = (self.left(), self.right());
        let wide = (right - left - self.g(PAIR_COLUMNS_APART)) / 2.0;
        let x0 = left + (wide + self.g(PAIR_COLUMNS_APART)) * (k % 2) as f32;
        let y = from + (k / 2) as f32 * PAIR_ROW;
        ([x0, x0 + wide], y)
    }

    /// A row's name at `x` on line `y`. Returns how long it is.
    pub fn cell_name(&mut self, x: f32, y: f32, name: &str) -> f32 {
        let size = self.g(ROW);
        let (at, ink) = (self.at(x, y), self.ink(0.55));
        self.pen
            .write(self.scene, name, at, Align::Start, size, ink);
        self.pen.width(name, size)
    }

    /// A row in a cell from `x0` to `x1` on line `y`: its name at the left
    /// and `value` at the right, cut to the room the name leaves it, in
    /// `tone`, the colour of what it says, where it has one.
    pub fn cell(
        &mut self,
        [x0, x1]: [f32; 2],
        y: f32,
        name: &str,
        value: &str,
        tone: Option<Rgba>,
    ) {
        let w = self.cell_name(x0, y, name);
        let size = self.g(ROW);
        let room = x1 - x0 - w - self.g(8.0);
        let value = self.pen.fit_in(Family::Sans, value, room, size);
        let ink = tone.map_or_else(|| self.ink(0.92), |c| self.faded(c));
        let at = self.at(x1, y);
        self.pen
            .write(self.scene, &value, at, Align::End, size, ink);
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

    /// A tile tinted in `color`, a setting's or the scheme's, from `x0` to
    /// `x1` across and from `y0` to `y1` down the layout.
    pub fn tinted_tile(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, color: Rgba) {
        self.scene.push(RoundedRect {
            p0: self.at(x0, y0),
            p1: self.at(x1, y1),
            radii: [self.g(10.0); 4],
            color: color.faded(0.09 * self.fade),
        });
    }

    /// A line a panel takes typing on, `h` high from `top` down, across the
    /// panel: `icon` before `text`, which is what `typing` holds or a
    /// character that shows for each of its own, with its caret or its
    /// selection, or `hint`, faint, while nothing is typed. Lit under the
    /// pointer.
    pub(crate) fn field(
        &mut self,
        top: f32,
        h: f32,
        icon: Symbol,
        (text, typing): (&str, &Typing),
        hint: &str,
        lit: bool,
    ) {
        let (left, right) = (self.left(), self.right());
        let y0 = self.p0.y + self.g(top + 3.0);
        let y1 = self.p0.y + self.g(top + h - 5.0);
        let color = self.ink(if lit { 0.08 } else { 0.05 });
        self.scene.push(RoundedRect {
            p0: Point::new(left + self.g(PAD - 4.0), y0),
            p1: Point::new(right - self.g(PAD - 4.0), y1),
            radii: [self.g(9.0); 4],
            color,
        });
        let middle = (y0 + y1) / 2.0;
        let x = left + self.g(PAD + 6.0);
        let ink = self.ink(0.5);
        self.pen
            .icon(self.scene, icon, Point::new(x, middle), self.g(14.0), ink);
        let size = self.g(11.0);
        let tx = x + self.g(14.0);
        let at = Point::new(tx, middle - self.pen.capitals(0.0, size));
        if text.is_empty() {
            let ink = self.ink(0.35);
            self.pen
                .write(self.scene, hint, at, Align::Start, size, ink);
            return;
        }
        let primary = self.pen.theme.primary;
        // Under the text, in place of the caret.
        if typing.selected().is_some() {
            let w = self.pen.width(text, size);
            self.scene.push(RoundedRect {
                p0: Point::new(tx - self.g(1.0), middle - self.g(8.0)),
                p1: Point::new(tx + w + self.g(1.0), middle + self.g(8.0)),
                radii: [self.g(3.0); 4],
                color: self.faded(primary.alpha(0.3)),
            });
        }
        let ink = self.ink(0.92);
        self.pen
            .write(self.scene, text, at, Align::Start, size, ink);
        if typing.selected().is_some() {
            return;
        }
        let before: String = text.chars().take(typing.caret).collect();
        let x = tx + self.pen.width(&before, size);
        self.scene.push(RoundedRect {
            p0: Point::new(x + self.g(0.5), middle - self.g(7.0)),
            p1: Point::new(x + self.g(2.0), middle + self.g(7.0)),
            radii: [0.5; 4],
            color: self.faded(primary),
        });
    }

    /// A small title at the top left of a tile from `x0` to `x1` whose top
    /// is `y`, and `note` at its top right, faint, cut short of the title.
    pub fn tile_title(&mut self, x0: f32, x1: f32, y: f32, title: &str, note: &str) {
        let (pad, size) = (self.g(PAD), self.g(10.0));
        let (at, ink) = (self.at(x0 + pad, y + TITLE_LINE), self.ink(0.6));
        self.pen
            .write(self.scene, title, at, Align::Start, size, ink);
        let room = x1 - x0 - 3.0 * pad - self.pen.width(title, size);
        let at = self.at(x1 - pad, y + TITLE_LINE);
        let (size, ink) = (self.g(9.0), self.ink(0.35));
        let note = self.pen.fit_in(Family::Sans, note, room, size);
        self.pen.write(self.scene, &note, at, Align::End, size, ink);
    }
}

/// Clips what is pushed from now on to `rect` as well as to the window set
/// already, its edges fading over `fade` where they are the inner ones.
/// Returns the window before, to set again after.
pub(crate) fn clip(scene: &mut Scene, rect: [Point; 2], fade: [f32; 4]) -> Option<Window> {
    let outer = scene.set_window(None);
    let mut w = Window { rect, fade };
    if let Some(o) = outer {
        let ([a, b], [c, d]) = (rect, o.rect);
        if c.x > a.x {
            (w.rect[0].x, w.fade[0]) = (c.x, o.fade[0]);
        }
        if c.y > a.y {
            (w.rect[0].y, w.fade[1]) = (c.y, o.fade[1]);
        }
        if d.x < b.x {
            (w.rect[1].x, w.fade[2]) = (d.x, o.fade[2]);
        }
        if d.y < b.y {
            (w.rect[1].y, w.fade[3]) = (d.y, o.fade[3]);
        }
    }
    scene.set_window(Some(w));
    outer
}

/// How far a page slides as it turns, at the shipped size.
const TURN_SLIDE: f32 = 56.0;
/// How long a page takes to turn.
pub(crate) const TURN: Duration = Duration::from_millis(280);

/// The page a panel showed before, while the one turned to slides in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Turning<P>(RefCell<Option<(P, Instant)>>);

impl<P: Clone> Turning<P> {
    pub fn new() -> Self {
        Self(RefCell::new(None))
    }

    /// A page slides in from now, in place of `from`.
    pub fn start(&self, from: P) {
        self.0.replace(Some((from, Instant::now())));
    }

    /// The page it turns from while it does, and how far the turn has come,
    /// from 0 to 1, eased.
    pub fn now(&self) -> (Option<P>, f32) {
        let turned = self.0.borrow();
        let Some((from, at)) = &*turned else {
            return (None, 1.0);
        };
        let e = ease(at.elapsed().as_secs_f32() / TURN.as_secs_f32());
        ((e < 1.0).then(|| from.clone()), e)
    }

    /// Whether a page is on its way in.
    pub fn turns(&self) -> bool {
        (self.0.borrow().as_ref()).is_some_and(|(_, at)| at.elapsed() < TURN)
    }

    /// The page turned to is all there at once, as once the panel closed.
    pub fn end(&self) {
        self.0.replace(None);
    }

    /// The turn as though `by` had passed since it started, for the tests.
    #[cfg(test)]
    pub fn pass(&self, by: Duration) {
        if let Some((_, at)) = self.0.borrow_mut().as_mut() {
            *at -= by;
        }
    }
}

/// Pages turning in `window`, as under the updates' tabs and the network's
/// tiles, `e` of the way from 0 to 1: the page before, which `old` draws,
/// sliding out to one side, and the page turned to, which `new` draws,
/// sliding in from the other, `way` 1 for one that comes in from the right
/// and -1 for one from the left, both fading at the window's sides.
pub(crate) fn turn(
    s: &mut Sheet,
    window: [Point; 2],
    (way, e): (f32, f32),
    old: Option<impl FnOnce(&mut Sheet)>,
    new: impl FnOnce(&mut Sheet),
) {
    let before = clip(s.scene, window, [s.g(INSET), 0.0, s.g(INSET), 0.0]);
    let (x0, fade) = (s.p0.x, s.fade);
    let slide = s.g(TURN_SLIDE);
    if let Some(old) = old {
        s.p0.x = x0 - way * slide * e;
        // Gone well before the new one is all there, so that the two are
        // never both half seen for long.
        s.fade = fade * (1.0 - e).powi(2);
        old(s);
    }
    s.p0.x = x0 + way * slide * (1.0 - e);
    s.fade = fade * e;
    new(s);
    (s.p0.x, s.fade) = (x0, fade);
    s.scene.set_window(before);
}

/// How far a motion of [`TURN`]'s length begun at `since` has come, from 0
/// to 1, eased: 1 where none began.
pub(crate) fn progress(since: Option<Instant>) -> f32 {
    since.map_or(1.0, |s| {
        ease(s.elapsed().as_secs_f32() / TURN.as_secs_f32())
    })
}

/// How far a list is scrolled, at the shipped size, and where from it
/// glides there.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Scroll {
    /// Where it glides to, or rests.
    pub to: Cell<f32>,
    /// Where it glided from, and since when; none before its first glide.
    pub from: Cell<(f32, Option<Instant>)>,
}

impl Scroll {
    /// How far it is scrolled now, on the way to where it goes.
    pub fn now(&self) -> f32 {
        let (from, since) = self.from.get();
        from + (self.to.get() - from) * progress(since)
    }

    pub fn glide(&self, to: f32) {
        self.from.set((self.now(), Some(Instant::now())));
        self.to.set(to);
    }

    /// Whether it is on its way, for a frame at a time.
    pub fn glides(&self) -> bool {
        (self.from.get().1).is_some_and(|since| since.elapsed() < TURN)
    }

    pub fn reset(&self) {
        self.to.set(0.0);
        self.from.set((0.0, None));
    }
}

/// The share of the way along a slider's track that `at` is, if it is on
/// the track, which is given as its ends across and its middle down: within
/// half a slider's height of its middle and 2 more, and a knob's half past
/// either end, which a press there takes to the end.
pub(crate) fn along(([x0, x1], middle): ([f32; 2], f32), at: Point) -> Option<f32> {
    let reach = crate::looks::SLIDER / 2.0 + 2.0;
    let on = (at.y - middle).abs() <= reach && at.x >= x0 - 7.0 && at.x <= x1 + 7.0;
    on.then(|| ((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0))
}

/// The share of the way along the track that `at` is, wherever it is: a
/// held track follows the pointer anywhere, and stops at its ends.
pub(crate) fn along_held(([x0, x1], _): ([f32; 2], f32), at: Point) -> f32 {
    ((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0)
}

/// How far a wheel has turned since its last whole notch, for a wheel that
/// turns finely, over what moves a notch at a time.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Notches(Cell<f64>);

impl Notches {
    /// The whole notches of `notches`, with the fractions left over from
    /// before, which keeps what is left. A turn the other way starts again
    /// from none.
    pub fn whole(&self, notches: f64) -> f64 {
        let mut turned = self.0.get();
        if turned * notches < 0.0 {
            turned = 0.0;
        }
        turned += notches;
        // Short of a whole by a float's noise, as thirds of a notch add up
        // to, it is one.
        let whole = (turned.abs() + 1e-6).floor().copysign(turned);
        self.0.set(turned - whole);
        whole
    }

    pub fn reset(&self) {
        self.0.set(0.0);
    }
}

/// A list from `top` down the panel at the shipped size, `content` high in
/// a window `view` high, scrolled `scroll` down: what `rows` draws, clipped
/// to the window, its top and bottom edges fading over as much as `edge`
/// gives each, and a thumb at the window's side while the list is higher
/// than it.
pub(crate) fn draw_list(
    s: &mut Sheet,
    top: f32,
    (content, view): (f32, f32),
    scroll: f32,
    edge: (f32, f32),
    rows: impl FnOnce(&mut Sheet),
) {
    let most = (content - view).max(0.0);
    let window = [
        Point::new(s.p0.x - s.g(INSET), s.p0.y + s.g(top)),
        Point::new(s.p0.x + s.g(s.width + INSET), s.p0.y + s.g(top + view)),
    ];
    // Each edge fades only as far as the list goes on past it, so that the
    // first and the last rows stand clear at the ends, and the fade grows
    // in as the list glides away from an end rather than popping in.
    let fade = [
        0.0,
        s.g(scroll.clamp(0.0, edge.0)),
        0.0,
        s.g((most - scroll).clamp(0.0, edge.1)),
    ];
    let before = clip(s.scene, window, fade);
    rows(s);
    s.scene.set_window(before);
    if most > 0.0 {
        let track = s.g(view);
        let thumb = track * view / content;
        let along = (scroll / most).clamp(0.0, 1.0);
        let y0 = s.p0.y + s.g(top) + (track - thumb) * along;
        let x = s.right() + s.g(8.0);
        s.scene.push(RoundedRect {
            p0: Point::new(x - 1.5, y0),
            p1: Point::new(x + 1.5, y0 + thumb),
            radii: [1.5; 4],
            color: s.ink(0.25),
        });
    }
}

/// A card over a panel, such as a list or what the pointer rests on: `fill`
/// with `tint` over it and a hairline of `edge` round it.
pub(crate) fn card(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    r: f32,
    fill: Rgba,
    tint: Rgba,
    edge: Rgba,
) {
    let rounded = |color| RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color,
    };
    scene.push(rounded(fill));
    scene.push(rounded(tint));
    scene.push(rounded(Rgba::from_hex(0, 0.0)).outline(1.0, edge));
}

/// The rounds of a glow round a line, such as Glow's halo, since nothing
/// blurs here: how far each grows out of the line, in logical pixels, and
/// how strong it is.
pub(crate) const SHADOW_ROUNDS: [(f32, f32); 4] =
    [(1.0, 0.26), (3.0, 0.16), (6.0, 0.09), (10.0, 0.05)];

/// Under a card `[p0, p1]`, rounded `r`, over the panel `on`, such as the
/// sound's menu, `shadow`, the one the panel itself casts, as one light
/// would, which the caller fades with the card through [`Shadow::faded`].
/// Cut to the panel: a soft or far shadow reaches past its edge, where it
/// would hang in the air beside it. Drawn before the card, which covers
/// its middle.
pub(crate) fn shadow(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    r: f32,
    shadow: &Shadow,
    on: [Point; 2],
) {
    if !shadow.casts() {
        return;
    }
    let color = shadow.color();
    let card = RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color,
    };
    let cast = card.shadow(shadow.offset(), shadow.softness, color);
    scene.push(cast.clip(Window::new(on)));
}

/// A meter in `room`, filled to `share` in `color` over a track in `track`,
/// its ends round. Without a share, the track alone.
pub(crate) fn draw_meter(
    scene: &mut Scene,
    room: [Point; 2],
    share: Option<f32>,
    track: Rgba,
    color: Rgba,
) {
    draw_meter_span(scene, room, share.map(|s| (0.0, s)), track, color);
}

/// As [`draw_meter`], filled from one share of its length to another, as a
/// notification's time drains toward its end or its middle.
pub(crate) fn draw_meter_span(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    span: Option<(f32, f32)>,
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
    let Some((from, to)) = span
        .map(|(a, b)| (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0)))
        .filter(|(a, b)| b > a)
    else {
        return;
    };
    let w = p1.x - p0.x;
    let (mut x0, mut x1) = (p0.x + w * from, p0.x + w * to);
    // Never shorter than its own round ends, so that a little shows as a
    // dot rather than as a sliver: grown away from an end of the meter it
    // keeps to, or round its middle.
    if x1 - x0 < 2.0 * r {
        if from == 0.0 {
            x1 = x0 + 2.0 * r;
        } else if to == 1.0 {
            x0 = x1 - 2.0 * r;
        } else {
            let middle = (x0 + x1) / 2.0;
            (x0, x1) = (middle - r, middle + r);
        }
    }
    scene.push(RoundedRect {
        p0: Point::new(x0.max(p0.x), p0.y),
        p1: Point::new(x1.min(p1.x), p1.y),
        radii: [r; 4],
        color,
    });
}

/// As [`draw_meter`], upright, filled from its bottom. Returns the fill,
/// for a part of it to be drawn again in another colour.
pub(crate) fn draw_upright_meter(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    share: Option<f32>,
    track: Rgba,
    color: Rgba,
) -> Option<RoundedRect> {
    let r = (p1.x - p0.x) / 2.0;
    scene.push(RoundedRect {
        p0,
        p1,
        radii: [r; 4],
        color: track,
    });
    let s = share.map(|s| s.clamp(0.0, 1.0)).filter(|s| *s > 0.0)?;
    // Never lower than its own round ends, as across.
    let top = (p1.y - (p1.y - p0.y) * s).min(p1.y - 2.0 * r);
    let fill = RoundedRect {
        p0: Point::new(p0.x, top),
        p1,
        radii: [r; 4],
        color,
    };
    scene.push(fill);
    Some(fill)
}

/// The heading of a panel that has no band: what `mark` draws, its middle
/// and its size given, on a badge in `color` at the top left of the panel
/// whose top left corner is `p0`, from `across.0`, the panel's title beside
/// it, and its subtitle under the title, both cut to end well before
/// `across.1`, where the panel's button is, or the title alone, in the
/// badge's middle. `g` grows a length at the shipped size to the panel's.
/// What follows starts at [`HEADER`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn marked_heading(
    scene: &mut Scene,
    pen: &mut Pen,
    p0: Point,
    g: impl Fn(f32) -> f32,
    across: (f32, f32),
    mark: impl FnOnce(&mut Scene, &Pen, Point, f32),
    (title, subtitle): (&str, &str),
    color: Rgba,
    fade: f32,
) {
    let (x, side) = (across.0, g(36.0));
    let top = p0.y + g(18.0);
    scene.push(RoundedRect {
        p0: Point::new(x, top),
        p1: Point::new(x + side, top + side),
        radii: [g(10.0); 4],
        color: color.faded(0.16 * fade),
    });
    let middle = Point::new(x + side / 2.0, top + side / 2.0);
    mark(scene, pen, middle, g(20.0));
    let x = x + side + g(12.0);
    let room = across.1 - g(BUTTON_ROOM) - x;
    let on = pen.theme.on_surface;
    let size = g(13.5);
    let title = pen.fit_in(Family::Sans, title, room, size);
    let line = if subtitle.is_empty() { 36.0 } else { 29.0 };
    let at = Point::new(x, p0.y + g(line));
    pen.write(scene, &title, at, Align::Start, size, on.alpha(0.92 * fade));
    if !subtitle.is_empty() {
        let size = g(10.0);
        let subtitle = pen.fit_in(Family::Sans, subtitle, room, size);
        let at = Point::new(x, p0.y + g(46.0));
        pen.write(
            scene,
            &subtitle,
            at,
            Align::Start,
            size,
            on.alpha(0.5 * fade),
        );
    }
}

/// The button on a panel's heading, its middle `at` on the monitor,
/// `from_right` in from the panel's right side: a cross, which closes the
/// panel, turning into the pin as the panel is `pinned`, from 0 to 1 and
/// past as it pops, which closes it too. `lit` while the pointer is on it.
///
/// Every panel keeps it [`BUTTON`]'s first in from its right side at the
/// shipped size, a panel of two figures too, which has it higher, level
/// with its title: so how far in it is tells how far the panel has grown,
/// wherever it is down. Grown by how far down it is, a panel of two
/// figures' cross would be two thirds the size of the others'.
pub(crate) fn button(
    scene: &mut Scene,
    pen: &mut Pen,
    at: Point,
    from_right: f32,
    pinned: f32,
    lit: bool,
    fade: f32,
) {
    let side = BUTTON_ROOM * from_right / BUTTON.0;
    let cross = (1.0 - pinned).clamp(0.0, 1.0) * fade;
    if cross > 0.01 {
        let a = if lit { 0.95 } else { 0.6 };
        let color = pen.theme.on_surface.alpha(a * cross);
        pen.icon(scene, Symbol::Close, at, side, color);
    }
    if pinned > 0.05 {
        let color = pen.theme.primary.faded(fade);
        pen.icon(scene, Symbol::Pin, at, side * pinned, color);
    }
}

/// The lines a band wrote under its title in `scene`, on a card whose top
/// left corner is the origin, at the shipped size: each line's middle down
/// and how wide it is, from the top. A line is drawn as the coverage of its
/// letters, which keeps no text, so a test tells one by its width.
#[cfg(test)]
pub(crate) fn subtitle(scene: &Scene) -> Vec<(f32, f32)> {
    let column = (INSET + PAIR_TITLE_IN - 1.0)..(INSET + PAIR_TITLE_W + 1.0);
    let mut lines: Vec<(f32, f32)> = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .map(|s| s.bounds())
        .filter(|[a, b]| column.contains(&a.x) && column.contains(&b.x))
        .map(|[a, b]| ((a.y + b.y) / 2.0, b.x - a.x))
        .filter(|&(middle, _)| middle > PAIR_TITLE + 6.0 && middle < BAND)
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}

/// Whether the band in `scene`, on a card whose top left corner is the
/// origin, at the shipped size, says `text` under its title, line for line
/// as a band of its own would.
#[cfg(test)]
pub(crate) fn says(scene: &Scene, pen: &mut Pen, text: &str) -> bool {
    let mut alone = Scene::new();
    let size = crate::fonts::SHIPPED;
    let mut s = Sheet::new(&mut alone, pen, Point::new(0.0, 0.0), size, 1.0).wide(PAIR_WIDTH);
    s.band(
        (Symbol::Cpu, "", Some(text)),
        &[],
        Family::Sans.into(),
        PAIR_BIG,
    );
    let (seen, meant) = (subtitle(scene), subtitle(&alone));
    let near = |a: f32, b: f32| (a - b).abs() < 0.5;
    seen.len() == meant.len()
        && (seen.iter().zip(&meant)).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1))
}

/// Checks that `w`'s panel, at the shipped size, is its band alone, `wide`
/// across and with nothing under it, saying `why` under its title, as
/// where the widget's service is missing.
#[cfg(test)]
pub(crate) fn assert_band_alone(w: &dyn super::Widget, wide: f32, why: &str) {
    let (width, height) = w.panel_size();
    assert_eq!((width, height), (wide, BAND_ALONE), "{why}");
    let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
    crate::testing::with_pen(|pen| {
        let mut scene = Scene::new();
        w.draw_panel(&mut scene, rect, 1.0, None, pen);
        let lowest = (scene.shapes.iter()).fold(0.0f32, |y, s| y.max(s.bounds()[1].y));
        assert!(lowest <= height, "{why}: {lowest} under {height}");
        assert!(says(&scene, pen, why), "{why}");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::drawn;
    use crate::panel::Orientation;
    use crate::testing::with_pen;
    use crate::widgets::Fit;

    /// Shorter than its round ends, a fill is a dot rather than a sliver,
    /// at the end of the meter it keeps to, or round its middle; longer,
    /// it runs from share to share.
    #[test]
    fn a_short_fill_is_a_dot_at_the_end_it_keeps_to_or_round_its_middle() {
        let room = [Point::new(0.0, 0.0), Point::new(100.0, 4.0)];
        let fill = |span: (f32, f32)| {
            let mut scene = Scene::new();
            let (track, color) = (Rgba::from_hex(0, 0.2), Rgba::from_hex(0xffffff, 1.0));
            draw_meter_span(&mut scene, room, Some(span), track, color);
            assert_eq!(scene.shapes.len(), 2);
            let [p0, p1] = scene.shapes[1].bounds();
            (p0.x, p1.x)
        };
        for (span, want) in [
            ((0.0, 0.01), (0.0, 4.0)),
            ((0.99, 1.0), (96.0, 100.0)),
            ((0.495, 0.505), (48.0, 52.0)),
            ((0.2, 0.6), (20.0, 60.0)),
        ] {
            let (a, b) = fill(span);
            assert!(
                (a - want.0).abs() < 0.01 && (b - want.1).abs() < 0.01,
                "{span:?}: {a} to {b}"
            );
        }
    }

    /// Under a card over a panel, the shadow the pen has, which the bar and
    /// the panels cast: thrown to the right, past the card's right side and
    /// not its left, over which the card lies opaque; none where the pen's
    /// casts none.
    #[test]
    fn a_menu_over_a_panel_casts_the_shared_shadow() {
        let rect = [Point::new(30.0, 20.0), Point::new(90.0, 60.0)];
        let fill = Rgba::from_hex(0x203040, 1.0);
        let drawn = |shadow: &dyn Fn(&mut Pen)| {
            let mut scene = Scene::new();
            with_pen(|pen| {
                shadow(pen);
                let clear = Rgba::from_hex(0, 0.0);
                let on = [Point::new(0.0, 0.0), Point::new(120.0, 80.0)];
                super::shadow(&mut scene, rect, 6.0, &pen.shadow, on);
                card(&mut scene, rect, 6.0, fill, clear, clear);
            });
            renderer::snapshot::Picture::paint((120.0, 80.0), 1.0, &scene.shapes)
        };
        let thrown = drawn(&|pen| {
            pen.shadow.direction = 90.0;
            pen.shadow.distance = 6.0;
        });
        let px = |p: &renderer::snapshot::Picture, x| crate::testing::at(&p.px, 120, (x, 40));
        assert!(
            crate::testing::shaded(px(&thrown, 94)),
            "{:?}",
            px(&thrown, 94)
        );
        assert_eq!(px(&thrown, 24), [0; 4]);
        assert_eq!(px(&thrown, 60), [0x20, 0x30, 0x40, 255]);
        let none = drawn(&|pen| pen.shadow.strength = 0.0);
        assert_eq!(px(&none, 94), [0; 4]);
    }

    /// Every panel with a band, as wide as the others at every size, with
    /// its button where they have it, level with its title.
    #[test]
    fn every_panel_with_a_band_is_as_wide_with_its_button_level_with_its_title() {
        let banded = [
            "net",
            "system",
            "gpu",
            "disks",
            "updates",
            "sound",
            "bluetooth",
            "network",
            "clock",
            "notifications",
            "os",
        ];
        for size in [crate::fonts::SHIPPED, 1.5 * crate::fonts::SHIPPED] {
            let mut config = Config::default();
            config.font.size = size;
            let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
            let g = |v| grown(size, v);
            for name in banded {
                let c = with_pen(|pen| crate::panel::component(name, &config, fit, pen.fonts));
                let c = c.unwrap_or_else(|| panic!("no {name}"));
                let w = c.widget().unwrap();
                assert_eq!(w.panel_size().0, g(PAIR_WIDTH), "{name} at {size}");
                let button = (g(PAIR_BUTTON.0), g(PAIR_BUTTON.1));
                assert_eq!(w.panel_button(), button, "{name} at {size}");
            }
        }
    }

    /// Past two lines, the rest goes on the second, cut short, and never
    /// past the title's column, which the figures start after.
    #[test]
    fn a_band_s_subtitle_takes_two_lines_at_most() {
        let lines = |under: &str| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s =
                    Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0).wide(PAIR_WIDTH);
                let title = (Symbol::Cpu, "System", Some(under));
                s.band(title, &[], Family::Sans.into(), PAIR_BIG);
                subtitle(&scene)
            })
        };
        assert_eq!(lines("AMD Ryzen 7").len(), 1);
        let long = "AMD Ryzen 9 7950X3D 16-Core Processor with a great deal more past it";
        let two = lines(long);
        assert_eq!(two.len(), 2, "{two:?}");
        for (k, (middle, _)) in two.iter().enumerate() {
            let line = PAIR_SUBTITLE + k as f32 * PAIR_LINE;
            assert!((middle - line).abs() < 2.0, "{k}: {middle} for {line}");
        }
    }

    /// A figure a little wider than its column at the figures' size, as an
    /// uptime past ten hours is in a wide font, is written whole and
    /// smaller, within the column; only one far too long is cut.
    #[test]
    fn a_figure_a_little_too_long_is_written_smaller_and_whole() {
        let face = Family::Sans;
        let band = |figure: &str| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s =
                    Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0).wide(PAIR_WIDTH);
                let figures = [("Uptime", figure, "", s.pen.theme.primary)];
                s.band(
                    (Symbol::Cpu, "System", None),
                    &figures,
                    face.into(),
                    PAIR_BIG,
                );
                scene
            })
        };
        let over =
            |figure: &str| with_pen(|pen| pen.width_in(face, figure, PAIR_BIG)) / PAIR_FIGURE_W;
        let (short, long, longest) = (
            "4 h 58 min",
            "23 h 21 min 40 s",
            "23 h 21 min 40 s and a great deal more",
        );
        assert!(over(short) <= 1.0, "{}", over(short));
        assert!(crate::testing::written_in(&band(short), face, short, PAIR_BIG).is_some());

        let by = over(long);
        assert!(by > 1.0 && by < 1.0 / FIGURE_SMALLEST, "{by}");
        let scene = band(long);
        let written = crate::testing::written_in(&scene, face, long, PAIR_BIG / by);
        let [from, to] = written.expect("the figure whole, at the smaller size")[0];
        let [x0, x1] = pair_figure_across(0);
        assert!(from.x >= x0 - 1.0 && to.x <= x1 + 1.0, "{from:?} to {to:?}");

        let smallest = PAIR_BIG * FIGURE_SMALLEST;
        let whole = crate::testing::written_in(&band(longest), face, longest, smallest);
        assert!(whole.is_none_or(|lines| lines.is_empty()));
    }

    /// A duration a little wider than its column is written smaller from
    /// its pieces, its units faint still, within the column; only one far
    /// too long is cut, as its text, which has no faint units.
    #[test]
    fn a_duration_a_little_too_long_keeps_its_faint_units_and_one_cut_is_its_text() {
        use crate::widgets::{UNIT_INK, UNIT_SIZE};
        let face = Family::Sans;
        let span = Span::of(23 * 3600 + 21 * 60);
        let over = |big: f32| with_pen(|pen| pen.span_width(face, &span, big)) / PAIR_FIGURE_W;
        let band = |big: f32| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s =
                    Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0).wide(PAIR_WIDTH);
                let color = s.pen.theme.primary;
                let figures = [("Uptime", PairValue::Span(span), "", color)];
                let mark = |_: &mut Scene, _: &mut Pen, _: Point, _: f32| {};
                s.marked_band((mark, color), ("System", None), &figures, face.into(), big);
                scene
            })
        };
        let unit = with_pen(|pen| pen.theme.primary).faded(UNIT_INK);
        let units = |scene: &Scene| -> Vec<[Point; 2]> {
            (scene.shapes.iter())
                .filter(|s| s.coverage().is_some() && s.color() == unit)
                .map(|s| s.bounds())
                .collect()
        };
        assert!(over(PAIR_BIG) <= 1.0, "{}", over(PAIR_BIG));
        let scene = band(PAIR_BIG);
        assert_eq!(units(&scene).len(), 2);
        let whole = UNIT_SIZE * PAIR_BIG;
        assert!(
            crate::testing::written_in(&scene, face, "min", whole).is_some_and(|l| l.len() == 1)
        );

        // A text's width is in proportion to its size.
        let little = PAIR_BIG * 1.2 / over(PAIR_BIG);
        let by = over(little);
        assert!(by > 1.0 && by < 1.0 / FIGURE_SMALLEST, "{by}");
        let scene = band(little);
        let [_, min] = units(&scene)[..] else {
            panic!("h and min, fainter");
        };
        let [x0, x1] = pair_figure_across(0);
        assert!(min[0].x >= x0 && min[1].x <= x1 + 1.0, "{min:?}");
        let smaller = UNIT_SIZE * (little / by);
        let written = crate::testing::written_in(&scene, face, "min", smaller);
        assert_eq!(written.expect("a font"), [min]);

        let far = PAIR_BIG * 2.0 / over(PAIR_BIG);
        assert!(over(far) * FIGURE_SMALLEST > 1.0);
        assert!(units(&band(far)).is_empty());
    }

    /// A note too long for the room beside the title, such as a VPN's
    /// refusal, is cut short of the title rather than written over it.
    #[test]
    fn a_tile_title_s_long_note_is_cut_short_of_the_title() {
        let long = "a refusal far too long for the room beside the title ".repeat(4);
        for note in ["4 up", &long] {
            let (scene, end) = with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                let (left, right) = (s.left(), s.right());
                s.tile_title(left, right, 0.0, "Title", note);
                let end = right - s.g(PAD);
                (scene, end)
            });
            let title = crate::testing::written_in(&scene, Family::Sans, "Title", 10.0).unwrap();
            let lines: Vec<[Point; 2]> = (scene.shapes.iter())
                .filter(|s| s.coverage().is_some())
                .map(|s| s.bounds())
                .collect();
            assert_eq!(lines.len(), 2, "the title and the note");
            let [a, b] = lines.into_iter().find(|l| *l != title[0]).unwrap();
            assert!(a.x > title[0][1].x, "{note}: {a:?} on the title");
            // A glyph's coverage reaches past its advance by its whole
            // pixels and its overhang, a pixel or two as the font has it.
            assert!(b.x < end + 2.0, "{note}: {b:?} past {end}");
        }
    }

    /// Every heading of a panel without a band, which each draws through
    /// [`marked_heading`]: its widget's symbol in the middle of the badge,
    /// in the set, drawn with the pen the mark is given.
    #[test]
    fn every_heading_draws_its_widget_s_symbol_in_the_set() {
        let accent = Rgba::from_hex(0x3080c0, 1.0);
        let ((), icons) = with_pen(|pen| {
            pen.icons.set = IconSet::GlyphsPoly;
            drawn(|| {
                let mut scene = Scene::new();
                let mark = |scene: &mut Scene, pen: &Pen, middle: Point, side: f32| {
                    pen.icon(scene, Symbol::Layers, middle, side, accent);
                };
                let (at, across) = (Point::new(0.0, 0.0), (INSET, WIDTH - INSET));
                let words = ("Workspaces", "3 workspaces");
                marked_heading(&mut scene, pen, at, |v| v, across, mark, words, accent, 1.0);
            })
        });
        assert_eq!(icons.len(), 1);
        let badge = icons[0];
        assert_eq!(
            (badge.set, badge.symbol),
            (IconSet::GlyphsPoly, Symbol::Layers)
        );
        assert_eq!(badge.center, Point::new(INSET + 18.0, 36.0));
        assert_eq!((badge.side, badge.color), (20.0, accent));
    }

    /// The page it turns from is drawn, and frames asked for, until the
    /// turn's time is up, and then neither, without the panel ending it.
    #[test]
    fn a_page_s_turn_ends_once_it_is_all_there() {
        let turning = Turning::new();
        assert_eq!(turning.now(), (None, 1.0));
        assert!(!turning.turns());
        turning.start("drives");
        assert!(turning.turns());
        let (from, e) = turning.now();
        assert_eq!(from, Some("drives"));
        assert!(e < 0.1, "{e}");
        turning.pass(TURN / 2);
        let (from, e) = turning.now();
        assert_eq!(from, Some("drives"));
        assert!(e > 0.5 && e < 1.0, "eased: {e}");
        turning.pass(TURN / 2);
        assert_eq!(turning.now(), (None, 1.0));
        assert!(!turning.turns());
        turning.start("programs");
        turning.end();
        assert_eq!(turning.now(), (None, 1.0), "ended as the panel closes");
    }

    /// On a panel with a heading and on one of two figures alike, though
    /// the latter has it higher, level with its title.
    #[test]
    fn the_close_button_fills_the_room_the_heading_keeps_for_it_on_every_panel() {
        for (from_right, down) in [BUTTON, PAIR_BUTTON] {
            let ((), icons) = with_pen(|pen| {
                drawn(|| {
                    let mut scene = Scene::new();
                    let at = Point::new(WIDTH - from_right, down);
                    button(&mut scene, pen, at, from_right, 0.0, false, 1.0);
                    button(&mut scene, pen, at, from_right, 1.0, false, 1.0);
                })
            });
            let sides: Vec<_> = icons.iter().map(|i| (i.symbol, i.side)).collect();
            assert_eq!(
                sides,
                [(Symbol::Close, BUTTON_ROOM), (Symbol::Pin, BUTTON_ROOM)],
                "{down} down"
            );
        }
    }
}
