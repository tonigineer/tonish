//! What the widgets' panels share, so that they read as one family and a
//! new widget's panel needs nothing of its own for it: their width and the
//! room in from their sides at the shipped size, the sizes and shades of
//! their text, and the pieces they are built of: a heading, rows, tiles
//! that group what belongs together, and the shadow under a card.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape, Window};

use super::{Align, Pen, grown};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::looks;

/// At the shipped size: a panel's width, and the room in from its sides.
pub(crate) const WIDTH: f32 = 300.0;
pub(crate) const INSET: f32 = 20.0;
/// The size of a figure's name and what says more under it, and a row's
/// name and value, at the shipped size.
const NAME: f32 = 10.5;
const UNDER: f32 = 9.5;
pub(crate) const ROW: f32 = 11.0;
/// At the shipped size: where the heading with a badge ends, how high a
/// fact's tile is, the room inside a tile, and between two tiles.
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

    /// The heading, as [`heading`] draws every panel's: `symbol` on a badge
    /// in `color`, the panel's `title` beside it, and `subtitle` under the
    /// title, if there is one. What follows starts at [`HEADER`].
    pub fn header(&mut self, symbol: Symbol, title: &str, subtitle: &str, color: Rgba) {
        let size = self.size;
        let across = (self.left(), self.right());
        let words = (title, subtitle);
        let g = |v| grown(size, v);
        heading(
            self.scene, self.pen, self.p0, g, across, symbol, words, color, self.fade,
        );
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

    /// A line a panel takes typing on, `h` high from `top` down, across the
    /// panel: `icon` before `text`, with a caret after it, or `hint`, faint,
    /// while nothing is typed. Lit under the pointer.
    pub fn field(&mut self, top: f32, h: f32, icon: Symbol, text: &str, hint: &str, lit: bool) {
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
        let ink = self.ink(0.92);
        self.pen
            .write(self.scene, text, at, Align::Start, size, ink);
        let w = self.pen.width(text, size);
        let caret = self.faded(self.pen.theme.primary);
        self.scene.push(RoundedRect {
            p0: Point::new(tx + w + self.g(2.0), middle - self.g(7.0)),
            p1: Point::new(tx + w + self.g(3.5), middle + self.g(7.0)),
            radii: [0.5; 4],
            color: caret,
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
        xs: [f32; 2],
        y: f32,
        name: &str,
        value: &str,
        meter: Option<(f32, Rgba)>,
    ) {
        self.tile(xs[0], xs[1], y, y + FACT);
        let ink = self.ink(0.5);
        self.fact_on_tile(xs, y, (name, ink), value, meter);
    }

    /// As [`Sheet::fact`], on a tile tinted in `color`, its name in it and
    /// a note beside the name at the tile's right, faint.
    pub fn colored_fact(
        &mut self,
        xs: [f32; 2],
        y: f32,
        (name, note): (&str, &str),
        value: &str,
        color: Rgba,
    ) {
        self.scene.push(RoundedRect {
            p0: self.at(xs[0], y),
            p1: self.at(xs[1], y + FACT),
            radii: [self.g(10.0); 4],
            color: color.faded(0.09 * self.fade),
        });
        let ink = color.faded(0.95 * self.fade);
        self.fact_on_tile(xs, y, (name, ink), value, None);
        // The note in the room the name leaves it, cut short, or left out
        // where not even a few letters of it would fit.
        let pad = self.g(PAD);
        let name_w = self.pen.width(name, self.g(9.5));
        let room = xs[1] - xs[0] - 2.0 * pad - name_w - self.g(8.0);
        let size = self.g(8.5);
        let note = self.pen.fit_in(Family::Sans, note, room, size);
        if note.chars().count() > 3 {
            let (at, ink) = (self.at(xs[1] - pad, y + 15.0), self.ink(0.4));
            self.pen.write(self.scene, &note, at, Align::End, size, ink);
        }
    }

    fn fact_on_tile(
        &mut self,
        [x0, x1]: [f32; 2],
        y: f32,
        (name, ink): (&str, Rgba),
        value: &str,
        meter: Option<(f32, Rgba)>,
    ) {
        let pad = self.g(PAD);
        let (at, size) = (self.at(x0 + pad, y + 15.0), self.g(9.5));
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

/// The rounds of a soft shadow, each how far it grows out of its card and
/// how dark it is, and how far down the monitor all of them drop, in
/// logical pixels: [`shadow`]'s, and an outlined hover's badge's, which
/// grows its own shape by them to follow its concave corners.
pub(crate) const SHADOW_ROUNDS: [(f32, f32); 4] =
    [(1.0, 0.26), (3.0, 0.16), (6.0, 0.09), (10.0, 0.05)];
pub(crate) const SHADOW_DROP: f32 = 3.0;

/// Under a card `[p0, p1]`, rounded `r`, such as the sound's menu, a soft
/// shadow as dark as `strength`: rounds growing out of it, fainter the
/// further out, dropped a little, as nothing blurs here. Drawn before the
/// card, which covers its middle.
pub(crate) fn shadow(scene: &mut Scene, [p0, p1]: [Point; 2], r: f32, strength: f32) {
    for (grow, a) in SHADOW_ROUNDS {
        scene.push(RoundedRect {
            p0: Point::new(p0.x - grow, p0.y - grow + SHADOW_DROP),
            p1: Point::new(p1.x + grow, p1.y + grow + SHADOW_DROP),
            radii: [r + grow; 4],
            color: Rgba::from_rgb(0, 0, 0, a * strength),
        });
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

/// The heading every panel starts with, the settings' too, so that they
/// read as one family: `symbol` on a badge in `color` at the top left of
/// the panel whose top left corner is `p0`, from `across.0`, the panel's
/// title beside it, and its subtitle under the title, both cut to end well
/// before `across.1`, where the panel's button is, or the title alone, in
/// the badge's middle. `g` grows a length at the shipped size to the
/// panel's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn heading(
    scene: &mut Scene,
    pen: &mut Pen,
    p0: Point,
    g: impl Fn(f32) -> f32,
    across: (f32, f32),
    symbol: Symbol,
    words: (&str, &str),
    color: Rgba,
    fade: f32,
) {
    let mark = |scene: &mut Scene, pen: &Pen, middle: Point, side: f32| {
        pen.icon(scene, symbol, middle, side, color.faded(fade));
    };
    marked_heading(scene, pen, p0, g, across, mark, words, color, fade);
}

/// As [`heading`], with `mark` drawing what the badge shows, its middle
/// and its size given, in place of a symbol.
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

/// The button on a panel's heading, its middle `at` on the monitor, grown
/// as far as its panel's heading, which has it [`BUTTON`]'s second down at
/// the shipped size: a cross, which closes the panel, turning into the pin
/// as the panel is `pinned`, from 0 to 1 and past as it pops, which closes
/// it too. `lit` while the pointer is on it.
pub(crate) fn button(
    scene: &mut Scene,
    pen: &mut Pen,
    at: Point,
    down: f32,
    pinned: f32,
    lit: bool,
    fade: f32,
) {
    let side = BUTTON_ROOM * down / BUTTON.1;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::sets::IconSet;
    use crate::icons::symbols::drawn;
    use crate::testing::with_pen;

    /// Every panel's heading, which each draws through [`heading`]: its
    /// widget's symbol on the badge, in the set and in the badge's colour.
    #[test]
    fn every_heading_draws_its_widget_s_symbol_in_the_set() {
        let accent = Rgba::from_hex(0x3080c0, 1.0);
        let ((), icons) = with_pen(|pen| {
            pen.icons.set = IconSet::FluentEmoji;
            drawn(|| {
                let mut scene = Scene::new();
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                s.header(Symbol::Package, "Updates", "3 waiting", accent);
            })
        });
        assert_eq!(icons.len(), 1);
        let badge = icons[0];
        assert_eq!(
            (badge.set, badge.symbol),
            (IconSet::FluentEmoji, Symbol::Package)
        );
        assert_eq!((badge.side, badge.color), (20.0, accent));
    }

    #[test]
    fn the_close_button_fills_the_room_the_heading_keeps_for_it() {
        let ((), icons) = with_pen(|pen| {
            drawn(|| {
                let mut scene = Scene::new();
                let at = Point::new(WIDTH - BUTTON.0, BUTTON.1);
                button(&mut scene, pen, at, BUTTON.1, 0.0, false, 1.0);
                button(&mut scene, pen, at, BUTTON.1, 1.0, false, 1.0);
            })
        });
        let sides: Vec<_> = icons.iter().map(|i| (i.symbol, i.side)).collect();
        assert_eq!(
            sides,
            [(Symbol::Close, BUTTON_ROOM), (Symbol::Pin, BUTTON_ROOM)]
        );
    }

    /// A note too long for the room its name leaves is cut short, or left
    /// out where nothing of it fits, and never reaches the name.
    #[test]
    fn a_fact_s_note_keeps_clear_of_its_name() {
        let color = Rgba::from_hex(0x1793d1, 1.0);
        let xs = [20.0, 180.0];
        // The shapes on the name's line, by their bounds.
        let line = |note: &str| {
            with_pen(|pen| {
                let mut scene = Scene::new();
                let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
                s.colored_fact(xs, 0.0, ("Session type", note), "Wayland", color);
                (scene.shapes.iter())
                    .map(|s| s.bounds())
                    .filter(|[a, b]| (8.0..22.0).contains(&((a.y + b.y) / 2.0)))
                    .collect::<Vec<_>>()
            })
        };
        let name = line("");
        let name_end = name.iter().map(|[_, b]| b.x).fold(f32::MIN, f32::max);
        for note in ["+ XWayland", "+ XWayland and a great deal more than fits"] {
            let with = line(note);
            let notes = with.iter().filter(|r| !name.contains(r));
            for [a, b] in notes {
                assert!(
                    a.x > name_end,
                    "{note:?}: {a:?} reaches the name's end {name_end}"
                );
                assert!(b.x <= xs[1], "{note:?}: {b:?} past the tile");
            }
        }
    }
}
