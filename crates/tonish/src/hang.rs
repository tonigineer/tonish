//! A rectangle that hangs from an edge, as the bar hangs from the monitor's
//! edge and a panel hangs from the bar: rounded at its free corners, and
//! curving out of the edge at the others, so that it reads as part of what
//! it hangs from. Shared, so that the bar and the panels end the same way.

use engine::Side;
use renderer::{Fillet, Gradient, Point, Rgba, RoundedRect, Scene, Shape};

use crate::config::{self, BorderGlow, BorderGradient, BorderPulse, Paint, Shadow};
use crate::theme::Theme;

/// Logical pixels. The radii are the fill's, which the line runs round
/// outside, as [`Edges::outside`] gives the whole shape's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    /// Top left, top right, bottom right, bottom left, as CSS orders them.
    pub radii: [f32; 4],
    /// Of the concave corners where the rectangle meets its edge.
    pub inverse_radius: f32,
    /// The width of the line around it, outside it.
    pub border: f32,
    /// The line's colour, as the settings give it, which
    /// [`Edges::line_color`] resolves in the colours it is drawn in.
    pub border_color: Paint,
    /// The glow round the line, which [`Edges::glow`] resolves.
    pub glow: BorderGlow,
    /// The line's second colour, which [`Edges::line`] lays across the
    /// monitor.
    pub gradient: BorderGradient,
    /// The pulse the line is lit by, which [`Edges::line`] and
    /// [`Edges::glow`] draw as far as it is lit.
    pub pulse: Pulse,
    /// How far past the line anything round it shows, in whole pixels, as
    /// [`Config::line_reach`](config::Config::line_reach) gives it, which
    /// [`Edges::band`] keeps room for.
    pub reach: u32,
}

impl Edges {
    /// Cut to what a rectangle `across` deep, from its edge to its far side,
    /// has room for, `side` being where it is from its edge. Its corners
    /// must not overlap. A concave corner has to end on the straight part of
    /// its side, before the far corner's rounding begins; past that, the
    /// two curves meet in a spike. The line lies outside the rectangle, so
    /// that the room inside is the rectangle's whatever the line's width.
    pub fn fit(self, across: f32, side: Side) -> Self {
        let radii = self.radii.map(|r| r.min(across / 2.0));
        let far = far(side).map(|i| radii[i]);
        let room = across - far[0].max(far[1]);
        Self {
            radii,
            inverse_radius: self.inverse_radius.min(room).max(0.0),
            ..self
        }
    }

    /// The edges of the whole shape, line and all, round a fill with these:
    /// its corners rounder by the line's width, as a line drawn outside a
    /// box rounds them, and its concave corners, which keep their centres,
    /// tighter by as much, so that the line keeps its width round both.
    /// What draws the whole shape and the fill a border in, as [`draw`] and
    /// [`Liquid`](renderer::Liquid) do, takes these.
    pub fn outside(self) -> Self {
        let b = self.border;
        Self {
            radii: self.radii.map(|r| r + b),
            inverse_radius: (self.inverse_radius - b).max(0.0),
            ..self
        }
    }

    /// The line's colour in `t`, the scheme's outline where the settings
    /// give it none of its own.
    pub fn line_color(&self, t: &Theme) -> Rgba {
        line_color(self.border_color, t)
    }

    /// What the line is painted with in `t`, on a surface at `place`: its
    /// colour, and with a gradient its second one, laid across the monitor.
    /// Without a place, as in a picture of the desktop, its colour alone.
    pub fn line(&self, t: &Theme, place: Option<Place>) -> Line {
        let line = Line::of(self.border_color, self.gradient, t, place);
        self.pulse.line(line, t)
    }

    /// Lit by its pulse as far as `lit`, from 0 to 1, as the shell has the
    /// pulse at the frame drawn.
    pub fn lit(self, lit: f32) -> Self {
        Self {
            pulse: Pulse { lit, ..self.pulse },
            ..self
        }
    }

    /// The glow round the line in `t`, on a surface at `place`, if the line
    /// has one.
    pub fn glow(&self, t: &Theme, place: Option<Place>) -> Option<Glow> {
        let own = Glow::of(self.border, self.glow, self.line(t, place), t);
        self.pulse.glow(self.border, own, t)
    }

    /// With the line's colours as `t` has them, for what draws it with
    /// colours of its own in the scheme's place, as a widget's card does:
    /// the line then keeps the colours of the line it runs on from. A glow
    /// in the line's colour stays so.
    pub fn resolved(self, t: &Theme) -> Self {
        let own = |paint: Paint, scheme: Rgba| Paint::Own(paint.resolve(t, scheme));
        Self {
            border_color: own(self.border_color, t.outline),
            glow: BorderGlow {
                color: match self.glow.color {
                    Paint::Scheme => Paint::Scheme,
                    color => own(color, t.outline),
                },
                ..self.glow
            },
            gradient: BorderGradient {
                to: own(self.gradient.to, t.primary),
                ..self.gradient
            },
            pulse: Pulse {
                color: own(self.pulse.color, t.alert),
                ..self.pulse
            },
            ..self
        }
    }

    /// How far a surface draws past its box on each side for `shadow` and
    /// for what glows round the line, the further of the two, as
    /// [`Shadow::band`](config::Shadow::band) sizes a shadow's alone.
    pub fn band(
        &self,
        shadow: &Shadow,
        anchor: engine::Anchor,
        margin: (i32, i32, i32, i32),
    ) -> (u32, u32, u32, u32) {
        let glow = if self.border > 0.0 { self.reach } else { 0 };
        config::band(|side| shadow.reach(side).max(glow), anchor, margin)
    }
}

/// Where a surface lies on its monitor: its top-left corner there, and the
/// monitor's size, both in tonish's pixels. A gradient is laid across the
/// monitor, and every surface paints its own part of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub origin: Point,
    pub screen: (f32, f32),
}

impl Place {
    /// Of a surface that covers its monitor from its corner, as the popup
    /// does.
    pub fn whole(screen: (f32, f32)) -> Self {
        Self {
            origin: Point::default(),
            screen,
        }
    }
}

/// What a line is painted with: its colour, and with a gradient the second
/// one and where the two lie, in the pixels of the surface it is drawn on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub color: Rgba,
    pub across: Option<Gradient>,
}

impl Line {
    /// In one colour.
    pub fn plain(color: Rgba) -> Self {
        Self {
            color,
            across: None,
        }
    }

    /// The line in `paint`, as [`line_color`] resolves it in `t`, and with
    /// `gradient` on, running to its colour across the monitor `place` is
    /// on, the scheme's accent where it names none.
    pub fn of(paint: Paint, gradient: BorderGradient, t: &Theme, place: Option<Place>) -> Self {
        let across = place.filter(|_| gradient.on).map(|place| {
            let [p0, p1] = axis(gradient.angle, place.screen);
            let on = |p: Point| Point::new(p.x - place.origin.x, p.y - place.origin.y);
            Gradient {
                to: gradient.to.resolve(t, t.primary),
                p0: on(p0),
                p1: on(p1),
            }
        });
        Self {
            color: line_color(paint, t),
            across,
        }
    }

    /// `share` of the way to `to`, both colours alike.
    pub fn toward(self, to: Rgba, share: f32) -> Self {
        Self {
            color: self.color.mix(to, share),
            across: self.across.map(|g| Gradient {
                to: g.to.mix(to, share),
                ..g
            }),
        }
    }

    /// At `share` of its opacity, both colours alike.
    pub fn faded(self, share: f32) -> Self {
        Self {
            color: self.color.faded(share),
            across: self.across.map(|g| Gradient {
                to: g.to.faded(share),
                ..g
            }),
        }
    }

    /// `shape`, which is in the line's colour, across the gradient too
    /// where there is one.
    pub fn paint(&self, shape: impl Shape + 'static) -> Box<dyn Shape> {
        match self.across {
            Some(g) => Box::new(shape.across(g.to, g.p0, g.p1)),
            None => Box::new(shape),
        }
    }

    /// As [`Line::paint`], onto `scene`, within its window.
    pub fn push(&self, scene: &mut Scene, shape: impl Shape + 'static) {
        match self.across {
            Some(g) => scene.push(shape.across(g.to, g.p0, g.p1)),
            None => scene.push(shape),
        }
    }

    /// As [`Line::paint`], for every shape of `shapes` from `from` on, as
    /// what drew them in the line's colour left them.
    pub fn over(&self, shapes: &mut Vec<Box<dyn Shape>>, from: usize) {
        if self.across.is_none() || from >= shapes.len() {
            return;
        }
        let drawn = shapes.split_off(from);
        shapes.extend(drawn.into_iter().map(|shape| self.paint(shape)));
    }
}

/// The two ends of a gradient at `angle` degrees on a monitor `screen`
/// large: through its middle, from the corner behind to the corner ahead,
/// as CSS lays a linear gradient, so that both colours show whole at any
/// angle. 0 runs down the monitor and 90 to the right, as
/// [`Shadow::direction`](config::Shadow::direction) counts.
fn axis(angle: f32, (w, h): (f32, f32)) -> [Point; 2] {
    let (sin, cos) = angle.to_radians().sin_cos();
    let half = ((w * sin).abs() + (h * cos).abs()) / 2.0;
    let at = |by: f32| Point::new(w / 2.0 + sin * by, h / 2.0 + cos * by);
    [at(-half), at(half)]
}

/// The pulse of a line: its colour and how far its glow reaches at its
/// widest, as the settings give them, and how far it is lit at the frame
/// drawn, from 0 to 1. The line's colour and its glow both follow `lit`, so
/// that they swell and fade as one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulse {
    pub color: Paint,
    pub width: f32,
    pub lit: f32,
}

impl Pulse {
    /// The pulse the settings give, dark.
    pub fn of(pulse: &BorderPulse) -> Self {
        Self {
            color: pulse.color,
            width: pulse.width,
            lit: 0.0,
        }
    }

    /// None: for a line that nothing lights.
    pub fn none() -> Self {
        Self {
            color: Paint::Scheme,
            width: 0.0,
            lit: 0.0,
        }
    }

    /// Its colour in `t`, the scheme's alert where the settings name none.
    fn color(&self, t: &Theme) -> Rgba {
        self.color.resolve(t, t.alert)
    }

    /// `line` as far toward the pulse's colour as it is lit.
    pub fn line(&self, line: Line, t: &Theme) -> Line {
        if self.lit <= 0.0 {
            return line;
        }
        line.toward(self.color(t), self.lit)
    }

    /// The glow round a line `border` wide whose own glow is `own`, as
    /// far toward the pulse's as it is lit: in the pulse's colour, and
    /// grown to the pulse's width where that is the wider. One glow rather
    /// than the pulse's over the line's own, which would show twice as
    /// strong where both lie.
    pub fn glow(&self, border: f32, own: Option<Glow>, t: &Theme) -> Option<Glow> {
        let lit = self.lit.clamp(0.0, 1.0);
        if lit <= 0.0 || border <= 0.0 {
            return own;
        }
        let color = self.color(t);
        match own {
            Some(own) => Some(Glow {
                line: own.line.toward(color, lit),
                width: own.width + (self.width - own.width).max(0.0) * lit,
            }),
            None => (self.width * lit > 0.0).then(|| Glow {
                line: Line::plain(color.faded(lit)),
                width: self.width * lit,
            }),
        }
    }
}

/// The glow round a line: what it is painted with, at its strength, and how
/// far out from the line it fades to nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub line: Line,
    pub width: f32,
}

impl Glow {
    /// The glow the settings give a line `border` wide that is painted
    /// with `line`, in `t`: none without a line, a width or a strength.
    pub fn of(border: f32, glow: BorderGlow, line: Line, t: &Theme) -> Option<Self> {
        if border <= 0.0 || !glow.shows() {
            return None;
        }
        let line = match glow.color {
            Paint::Scheme => line,
            color => Line::plain(color.resolve(t, t.outline)),
        };
        Some(Self {
            line: line.faded(glow.strength),
            width: glow.width,
        })
    }

    /// As strong as `share` of it, for one that fades with what it is
    /// round.
    pub fn faded(self, share: f32) -> Self {
        Self {
            line: self.line.faded(share.clamp(0.0, 1.0)),
            ..self
        }
    }

    /// The glow round `shape`, the whole shape its line is the outside of:
    /// a band along its edge, whole on the edge and fading to nothing its
    /// width away on either side, so that it shows no further through a
    /// translucent fill than past the line. Drawn under the line and the
    /// fill.
    pub fn round(&self, shape: impl Shape + 'static) -> Box<dyn Shape> {
        self.line.paint(self.band(shape))
    }

    /// As [`Glow::round`], onto `scene`, within its window.
    pub fn push(&self, scene: &mut Scene, shape: impl Shape + 'static) {
        self.line.push(scene, self.band(shape));
    }

    /// A shadow that isn't moved gives the edge its fade, and the outline
    /// of it folds that fade round the edge: both backends draw the two
    /// together as they are.
    fn band(&self, shape: impl Shape + 'static) -> impl Shape + 'static {
        let (w, color) = (self.width, self.line.color);
        shape.shadow(Point::default(), w, color).outline(w, color)
    }
}

/// The colour of the line `border` draws round the bar, the frame and
/// everything that hangs from them, as `paint` gives it, in `t`: one rule
/// for all of them, so that the line keeps one colour where they join.
pub fn line_color(paint: Paint, t: &Theme) -> Rgba {
    paint.resolve(t, t.outline)
}

/// The whole shape, line and all, round a fill whose top-left and
/// bottom-right corners are `[p0, p1]`, `side` being where it is from its
/// edge: grown by the line's width `by` on every side, but on its edge where
/// it `hangs`, which its concave corners curve out of.
pub fn grown([p0, p1]: [Point; 2], side: Side, hangs: bool, by: f32) -> [Point; 2] {
    let [mut q0, mut q1] = around([p0, p1], by);
    if hangs {
        match side {
            Side::Below => q0.y = p0.y,
            Side::Above => q1.y = p1.y,
            Side::Right => q0.x = p0.x,
            Side::Left => q1.x = p1.x,
        }
    }
    [q0, q1]
}

/// As [`grown`], for a shape that hangs from nothing: `[p0, p1]` grown by
/// `by` on every side.
pub fn around([p0, p1]: [Point; 2], by: f32) -> [Point; 2] {
    [
        Point::new(p0.x - by, p0.y - by),
        Point::new(p1.x + by, p1.y + by),
    ]
}

/// Which of a rectangle's corners, in the order of [`Edges::radii`], lie on
/// its edge, `side` being where it is from its edge: in the order along the
/// edge, as the monitor counts along it.
pub fn near(side: Side) -> [usize; 2] {
    match side {
        Side::Below => [0, 1],
        Side::Above => [3, 2],
        Side::Right => [0, 3],
        Side::Left => [1, 2],
    }
}

/// As [`near`], the corners on its far side, away from its edge.
pub fn far(side: Side) -> [usize; 2] {
    match side {
        Side::Below => [3, 2],
        Side::Above => [0, 1],
        Side::Right => [1, 2],
        Side::Left => [0, 3],
    }
}

/// `p0` and `p1` are the top-left and bottom-right corners of the whole
/// shape, line and all, as [`grown`] gives them, `e` its edges, as
/// [`Edges::outside`] gives them, and `side` is where it is from its edge.
/// If it `hangs`, two of its corners lie on the edge and curve out into it,
/// which takes `inverse_radius` beside the rectangle along the edge, and the
/// fill's a border more, which the surface has to have room for; at 0 they
/// meet the edge square. If it doesn't hang, all four corners are rounded.
/// The fill reaches `cover` past the edge, over the line of what the
/// rectangle hangs from, where the surface reaches there too.
pub fn draw(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    e: Edges,
    cover: f32,
    fill: Rgba,
    line: Line,
) {
    let b = e.border;
    if b <= 0.0 {
        body(scene, [p0, p1], side, hangs, e.radii, cover, fill);
        if hangs && e.inverse_radius > 0.0 {
            fillets(scene, [p0, p1], side, e.inverse_radius, 0.0, fill);
        }
        return;
    }
    // The line is the whole shape in its colour, with the fill drawn over
    // it a border's width in from the free sides.
    line.push(
        scene,
        boxed([p0, p1], side, hangs, e.radii, cover, line.color),
    );
    let (mut q0, mut q1) = (
        Point::new(p0.x + b, p0.y + b),
        Point::new(p1.x - b, p1.y - b),
    );
    let curved = hangs && e.inverse_radius > 0.0;
    if curved {
        let from = scene.shapes.len();
        fillets(scene, [p0, p1], side, e.inverse_radius, 0.0, line.color);
        line.over(&mut scene.shapes, from);
    }
    if hangs {
        match side {
            Side::Below => q0.y = p0.y,
            Side::Above => q1.y = p1.y,
            Side::Right => q0.x = p0.x,
            Side::Left => q1.x = p1.x,
        }
    }
    body(
        scene,
        [q0, q1],
        side,
        hangs,
        e.radii.map(|r| (r - b).max(0.0)),
        cover,
        fill,
    );
    if curved {
        fillets(scene, [p0, p1], side, e.inverse_radius, b, fill);
    }
}

/// The shadow of the whole shape that [`draw`] draws with the same
/// arguments, cast from its body alone: the shadows of its concave corners
/// would lie over the body's, a shadow deeper where they meet.
pub fn shadow(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    e: Edges,
    cover: f32,
    shadow: &Shadow,
) {
    let whole = boxed([p0, p1], side, hangs, e.radii, cover, shadow.color());
    scene.push(whole.shadow(shadow.offset(), shadow.softness, shadow.color()));
}

/// The glow round the whole shape that [`draw`] draws with the same
/// arguments, under it, and as its [`shadow`] is, round its body alone.
pub fn glow(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    e: Edges,
    cover: f32,
    glow: &Glow,
) {
    let whole = boxed([p0, p1], side, hangs, e.radii, cover, glow.line.color);
    glow.push(scene, whole);
}

/// The whole shape that [`draw`] draws with the same arguments, as the
/// shapes it is made of, for what follows its outline rather than draws
/// it.
pub fn outline(
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    e: Edges,
    cover: f32,
) -> Vec<Box<dyn Shape>> {
    let mut scene = Scene::new();
    let color = Rgba::from_hex(0, 1.0);
    body(&mut scene, [p0, p1], side, hangs, e.radii, cover, color);
    if hangs && e.inverse_radius > 0.0 {
        fillets(&mut scene, [p0, p1], side, e.inverse_radius, 0.0, color);
    }
    scene.shapes
}

fn body(
    scene: &mut Scene,
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    radii: [f32; 4],
    cover: f32,
    color: Rgba,
) {
    scene.push(boxed([p0, p1], side, hangs, radii, cover, color));
}

fn boxed(
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    radii: [f32; 4],
    cover: f32,
    color: Rgba,
) -> RoundedRect {
    // Past the edge, so that only the free corners show rounded.
    let (mut p0, mut p1) = (p0, p1);
    if hangs {
        let past = radii.iter().fold(0.0f32, |a, &r| a.max(r)) + cover;
        match side {
            Side::Below => p0.y -= past,
            Side::Above => p1.y += past,
            Side::Right => p0.x -= past,
            Side::Left => p1.x += past,
        }
    }
    RoundedRect {
        p0,
        p1,
        radii,
        color,
    }
}

/// The concave corners where the rectangle's ends meet its edge, tangent to
/// it. For the fill over a border, `grow` is the border's width: the curve
/// keeps its centre and grows by that much, which makes it tangent to the
/// fill's edge of what the rectangle hangs from, a border's width past the
/// edge. The line between the two curves then keeps its width round them,
/// and runs on into the line of what the rectangle hangs from.
fn fillets(scene: &mut Scene, [p0, p1]: [Point; 2], side: Side, r: f32, grow: f32, color: Rgba) {
    // Along the edge and across it, away from it, so that one piece of
    // geometry serves every side.
    let (edge, start, end) = match side {
        Side::Below => (p0.y, p0.x, p1.x),
        Side::Above => (p1.y, p0.x, p1.x),
        Side::Right => (p0.x, p0.y, p1.y),
        Side::Left => (p1.x, p0.y, p1.y),
    };
    let at = |along: f32, across: f32| match side {
        Side::Below => Point::new(along, edge + across),
        Side::Above => Point::new(along, edge - across),
        Side::Right => Point::new(edge + across, along),
        Side::Left => Point::new(edge - across, along),
    };
    for (from, to, centre) in [
        (start - r, start + grow, start - r),
        (end - grow, end + r, end + r),
    ] {
        let (a, b) = (at(from, -grow), at(to, r));
        scene.push(Fillet {
            p0: Point::new(a.x.min(b.x), a.y.min(b.y)),
            p1: Point::new(a.x.max(b.x), a.y.max(b.y)),
            center: at(centre, r),
            r: r + grow,
            color,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edges(radius: f32, inverse_radius: f32, border: f32) -> Edges {
        Edges {
            pulse: Pulse::none(),
            reach: 0,
            radii: [radius; 4],
            inverse_radius,
            border,
            border_color: Paint::Scheme,
            glow: BorderGlow {
                width: 0.0,
                strength: 0.6,
                color: Paint::Scheme,
            },
            gradient: BorderGradient {
                on: false,
                to: Paint::Scheme,
                angle: 0.0,
            },
        }
    }

    fn fit(e: Edges) -> Edges {
        e.fit(44.0, Side::Below)
    }

    #[test]
    fn a_concave_corner_ends_where_the_free_corner_begins() {
        assert_eq!(fit(edges(12.0, 50.0, 0.0)), edges(12.0, 32.0, 0.0));
        assert_eq!(fit(edges(0.0, 50.0, 0.0)), edges(0.0, 44.0, 0.0));
    }

    /// The line lies outside the rectangle, and takes none of its room.
    #[test]
    fn with_a_border_the_concave_corner_still_ends_where_the_free_corner_begins() {
        assert_eq!(fit(edges(12.0, 50.0, 2.0)), edges(12.0, 32.0, 2.0));
        assert_eq!(fit(edges(1.0, 50.0, 2.0)), edges(1.0, 43.0, 2.0));
    }

    #[test]
    fn only_the_far_corners_limit_the_concave_ones() {
        // Hanging below its edge, its top corners are on the edge.
        let mut top_round = edges(0.0, 50.0, 0.0);
        top_round.radii = [20.0, 20.0, 4.0, 2.0];
        assert_eq!(fit(top_round).inverse_radius, 40.0);
    }

    #[test]
    fn the_near_corners_lie_on_the_edge_in_order_along_it_and_the_far_ones_across() {
        // On a unit square, in the order of the radii, along and across from
        // the edge on `side`.
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let local = |side: Side, (x, y): (f32, f32)| match side {
            Side::Below => (x, y),
            Side::Above => (x, 1.0 - y),
            Side::Right => (y, x),
            Side::Left => (y, 1.0 - x),
        };
        for side in [Side::Below, Side::Above, Side::Right, Side::Left] {
            let at = |c: [usize; 2]| c.map(|i| local(side, corners[i]));
            assert_eq!(at(near(side)), [(0.0, 0.0), (1.0, 0.0)], "{side:?}");
            assert_eq!(at(far(side)), [(0.0, 1.0), (1.0, 1.0)], "{side:?}");
        }
    }

    #[test]
    fn corners_take_at_most_half_the_depth_and_the_line_outside_any_width() {
        assert_eq!(fit(edges(100.0, 0.0, 100.0)), edges(22.0, 0.0, 100.0));
    }

    /// As a line drawn outside a box rounds its corners, and so that the
    /// line keeps its width round a concave corner, whose centre stays.
    #[test]
    fn outside_the_corners_are_rounder_and_the_concave_ones_tighter_by_the_line() {
        let mut e = edges(12.0, 14.0, 4.0);
        e.radii[1] = 0.0;
        let out = e.outside();
        assert_eq!(out.radii, [16.0, 4.0, 16.0, 16.0]);
        assert_eq!(out.inverse_radius, 10.0);
        assert_eq!(edges(12.0, 3.0, 4.0).outside().inverse_radius, 0.0);
    }

    #[test]
    fn the_whole_shape_grows_by_the_line_but_on_the_edge_it_hangs_from() {
        let fill = [Point::new(10.0, 0.0), Point::new(50.0, 20.0)];
        let (p, q) = (Point::new(6.0, -4.0), Point::new(54.0, 24.0));
        assert_eq!(grown(fill, Side::Below, false, 4.0), [p, q]);
        let hung = [Point::new(6.0, 0.0), q];
        assert_eq!(grown(fill, Side::Below, true, 4.0), hung);
        let above = [p, Point::new(54.0, 20.0)];
        assert_eq!(grown(fill, Side::Above, true, 4.0), above);
    }

    fn gold() -> Rgba {
        Rgba::from_hex(0xffc40b, 1.0)
    }

    /// Even steps from [`gold`] in every channel, so that halfway between
    /// them is a whole colour.
    fn blue() -> Rgba {
        Rgba::from_rgb(1, 64, 255, 1.0)
    }

    const SCREEN: (f32, f32) = (1920.0, 1080.0);

    /// A line 2 wide in gold with a glow `width` wide at `strength`, in
    /// the line's colour, and the room for it that the settings give
    /// where nothing else shows round the line.
    fn glowing(width: f32, strength: f32) -> Edges {
        let glow = BorderGlow {
            width,
            strength,
            color: Paint::Scheme,
        };
        Edges {
            border_color: Paint::Own(gold()),
            glow,
            reach: glow.reach(),
            ..edges(0.0, 0.0, 2.0)
        }
    }

    /// A line 2 wide that runs from gold to blue at `angle`.
    fn running(angle: f32) -> Edges {
        Edges {
            border_color: Paint::Own(gold()),
            gradient: BorderGradient {
                on: true,
                to: Paint::Own(blue()),
                angle,
            },
            ..edges(0.0, 0.0, 2.0)
        }
    }

    /// The colour of the line of `e` at `x`, `y` on the monitor, as a
    /// surface whose corner is at `origin` there paints it.
    fn painted(e: Edges, origin: Point, (x, y): (f32, f32)) -> Rgba {
        let place = Place {
            origin,
            screen: SCREEN,
        };
        let line = e.line(&Theme::builtin(), Some(place));
        let own = Point::new(x - origin.x, y - origin.y);
        line.across.unwrap().at(line.color, own)
    }

    /// Half as strong as the line on the shape's sides, where the line's
    /// outside is, and fading to nothing 8 away, out from the shape and
    /// into it alike.
    #[test]
    fn a_glow_is_whole_at_the_line_and_gone_its_width_out() {
        let t = Theme::builtin();
        let e = glowing(8.0, 0.5);
        let glow = e.glow(&t, None).unwrap();
        assert_eq!(glow.line, Line::plain(gold().faded(0.5)));
        assert_eq!(glow.width, 8.0);
        let mut scene = Scene::new();
        let whole = [Point::new(20.0, 20.0), Point::new(80.0, 60.0)];
        super::glow(&mut scene, whole, Side::Below, false, e, 0.0, &glow);
        let (w, h) = (100, 80);
        let mut px = vec![0u8; w * h * 4];
        renderer::cpu::draw(&mut px, w, h, 1.0, &scene.shapes);
        let a: Vec<u8> = (px.as_chunks::<4>().0[40 * w..][..w].iter())
            .map(|p| p[3])
            .collect();
        for beside in [19, 20, 79, 80] {
            assert!((120..=128).contains(&a[beside]), "{beside}: {a:?}");
        }
        assert!(a[19] > a[17] && a[17] > a[15] && a[15] > a[13], "{a:?}");
        assert!(a[20] > a[22] && a[22] > a[24] && a[24] > a[26], "{a:?}");
        assert!(a[13] > 0 && a[26] > 0, "{a:?}");
        assert_eq!(a[..12], [0; 12]);
        assert_eq!(a[28..72], [0; 44]);
        assert_eq!(a[88..], [0; 12]);
    }

    #[test]
    fn without_a_width_a_strength_or_a_line_nothing_glows() {
        let t = Theme::builtin();
        assert!(glowing(8.0, 0.5).glow(&t, None).is_some());
        assert_eq!(glowing(0.0, 0.5).glow(&t, None), None);
        assert_eq!(glowing(8.0, 0.0).glow(&t, None), None);
        let unlined = Edges {
            border: 0.0,
            ..glowing(8.0, 0.5)
        };
        assert_eq!(unlined.glow(&t, None), None);
    }

    /// The shipped shadow reaches 7 up and to the sides and 11 down, and a
    /// glow as far as it is wide on every side, in whole pixels.
    #[test]
    fn a_surface_has_room_for_the_wider_of_its_shadow_and_its_glow() {
        use engine::Anchor;
        let shadow = crate::config::Config::default().shadow;
        let (anchor, margin) = (Anchor::TOP | Anchor::LEFT, (44, 0, 0, 300));
        let alone = shadow.band(anchor, margin);
        assert_eq!(alone, (7, 7, 11, 7));
        let band = |e: Edges| e.band(&shadow, anchor, margin);
        assert_eq!(band(glowing(0.0, 0.5)), alone);
        assert_eq!(band(glowing(8.0, 0.0)), alone);
        assert_eq!(band(glowing(9.5, 0.5)), (10, 10, 11, 10));
        assert_eq!(band(glowing(20.0, 0.5)), (20, 20, 20, 20));
        // As far as the furthest of what shows round the line, a pulse's
        // glow or a light's past its own.
        let lit = Edges {
            reach: 24,
            ..glowing(8.0, 0.5)
        };
        assert_eq!(band(lit), (24, 24, 24, 24));
        let unlined = Edges {
            border: 0.0,
            ..glowing(20.0, 0.5)
        };
        assert_eq!(band(unlined), alone);
        // Toward an edge it is anchored to, no further than its margin.
        let spanning = Anchor::TOP | Anchor::LEFT | Anchor::RIGHT;
        let room = glowing(20.0, 0.5).band(&shadow, spanning, (0, 0, 0, 0));
        assert_eq!(room, (0, 0, 20, 0));
    }

    #[test]
    fn a_glow_in_the_line_s_colour_takes_its_gradient_and_one_of_its_own_none() {
        let t = Theme::builtin();
        let place = Some(Place::whole(SCREEN));
        let mut e = Edges {
            glow: glowing(8.0, 0.5).glow,
            ..running(30.0)
        };
        let line = e.line(&t, place);
        let glow = e.glow(&t, place).unwrap();
        assert_eq!(glow.line.color, gold().faded(0.5));
        assert_eq!(glow.line.across.unwrap().to, blue().faded(0.5));
        assert_eq!(glow.line, line.faded(0.5));
        e.glow.color = Paint::Role(crate::config::Role::Accent);
        let own = e.glow(&t, place).unwrap();
        assert_eq!(own.line, Line::plain(t.primary.faded(0.5)));
    }

    /// 0 runs down the monitor and 90 to the right, as a shadow's
    /// direction is counted, and at a slant each colour is whole in a
    /// corner, with the two mixed evenly at the monitor's middle.
    #[test]
    fn a_gradient_s_axis_runs_from_the_monitor_s_corner_behind_to_the_one_ahead() {
        let (w, h) = SCREEN;
        let at = |angle: f32, p: (f32, f32)| painted(running(angle), Point::default(), p);
        for (angle, from, to) in [
            (0.0, (7.0, 0.0), (1900.0, h)),
            (90.0, (0.0, 9.0), (w, 1000.0)),
            (180.0, (7.0, h), (1900.0, 0.0)),
            (-90.0, (w, 9.0), (0.0, 1000.0)),
            (30.0, (0.0, 0.0), (w, h)),
            (150.0, (0.0, h), (w, 0.0)),
            (-30.0, (w, 0.0), (0.0, h)),
            (-150.0, (w, h), (0.0, 0.0)),
        ] {
            assert_eq!(at(angle, from), gold(), "{angle} at {from:?}");
            assert_eq!(at(angle, to), blue(), "{angle} at {to:?}");
            let middle = at(angle, (w / 2.0, h / 2.0));
            assert_eq!(middle, gold().mix(blue(), 0.5), "{angle}");
        }
        // At a slant, neither is whole anywhere but past its corner.
        for corner in [(w, 0.0), (0.0, h)] {
            let c = at(30.0, corner);
            assert!(c != gold() && c != blue(), "{corner:?}: {c:?}");
        }
    }

    /// Wherever its corner lies, and off the monitor's too, as a surface's
    /// with room round its box does.
    #[test]
    fn two_surfaces_paint_one_place_on_the_monitor_in_one_colour() {
        let e = running(30.0);
        let channels = |c: Rgba| [c.r, c.g, c.b, c.a];
        let places = [(0.0, 0.0), (400.0, 44.0), (960.0, 540.0), (1500.0, 900.0)];
        for p in places {
            let whole = channels(painted(e, Point::default(), p));
            for (x, y) in [(300.0, 44.0), (-12.0, 700.0), (1912.5, 0.0)] {
                let own = channels(painted(e, Point::new(x, y), p));
                // The same place by another sum, a rounding apart at most.
                let apart = (0..4).map(|i| whole[i].abs_diff(own[i])).max();
                assert!(
                    apart <= Some(1),
                    "{p:?} from ({x}, {y}): {own:?}, {whole:?}"
                );
            }
        }
        let [near, .., far] = places.map(|p| painted(e, Point::default(), p));
        assert_ne!(near, far);
    }

    #[test]
    fn without_a_gradient_or_off_a_monitor_the_line_is_one_colour() {
        let t = Theme::builtin();
        let place = Some(Place::whole(SCREEN));
        let mut off = running(30.0);
        off.gradient.on = false;
        assert_eq!(off.line(&t, place), Line::plain(gold()));
        assert_eq!(running(30.0).line(&t, None), Line::plain(gold()));
        let square = || {
            boxed(
                [Point::default(), Point::new(10.0, 10.0)],
                Side::Below,
                false,
                [0.0; 4],
                0.0,
                gold(),
            )
        };
        assert_eq!(Line::plain(gold()).paint(square()).gradient(), None);
        let across = running(30.0).line(&t, place);
        assert!(across.across.is_some());
        assert_eq!(across.paint(square()).gradient(), across.across);
        let mut scene = Scene::new();
        across.push(&mut scene, square());
        Line::plain(gold()).push(&mut scene, square());
        let drawn: Vec<_> = scene.shapes.iter().map(|s| s.gradient()).collect();
        assert_eq!(drawn, [across.across, None]);
        // Shapes drawn in the line's colour before, from the second on.
        across.over(&mut scene.shapes, 1);
        let drawn: Vec<_> = scene.shapes.iter().map(|s| s.gradient()).collect();
        assert_eq!(drawn, [across.across; 2]);
    }

    #[test]
    fn a_gradient_that_names_no_colour_runs_to_the_scheme_s_accent() {
        let t = Theme::builtin();
        let mut e = running(30.0);
        e.gradient.to = Paint::Scheme;
        let line = e.line(&t, Some(Place::whole(SCREEN)));
        assert_eq!(line.across.unwrap().to, t.primary);
    }

    /// As on a widget's card, where the widget's own colour stands in the
    /// accent's place: the line that runs on from the bar's keeps the
    /// bar's colours, both of them, and its glow's.
    #[test]
    fn resolved_a_line_keeps_its_colours_where_the_scheme_s_are_others() {
        let t = Theme::builtin();
        let green = Rgba::from_hex(0x00ff00, 1.0);
        let mut card = Theme::builtin();
        (card.primary, card.outline) = (green, green);
        let place = Some(Place::whole(SCREEN));
        let e = Edges {
            glow: BorderGlow {
                width: 8.0,
                strength: 1.0,
                color: Paint::Role(crate::config::Role::Accent),
            },
            gradient: BorderGradient {
                on: true,
                to: Paint::Scheme,
                angle: 0.0,
            },
            ..edges(0.0, 0.0, 2.0)
        };
        assert_ne!(e.line(&card, place), e.line(&t, place));
        let resolved = e.resolved(&t);
        assert_eq!(resolved.line(&card, place), e.line(&t, place));
        assert_eq!(resolved.glow(&card, place), e.glow(&t, place));
        // A glow in the line's colour stays so, and takes its gradient.
        let mut own = e;
        own.glow.color = Paint::Scheme;
        assert_eq!(own.resolved(&t).glow.color, Paint::Scheme);
        assert_eq!(own.resolved(&t).glow(&card, place), own.glow(&t, place));
    }

    #[test]
    fn the_line_is_the_scheme_s_outline_unless_the_settings_colour_it() {
        let t = Theme::builtin();
        let mut e = edges(0.0, 0.0, 4.0);
        assert_eq!(e.line_color(&t), t.outline);
        e.border_color = Paint::Role(crate::config::Role::Accent);
        assert_eq!(e.line_color(&t), t.primary);
        let own = Rgba::from_hex(0xffc40b, 1.0);
        e.border_color = Paint::Own(own);
        assert_eq!(e.line_color(&t), own);
    }

    /// A line in the scheme's outline under a pulse 12 wide in the
    /// scheme's alert: half lit, the line is half way to the alert and the
    /// glow half as wide and half as strong.
    #[test]
    fn the_lines_colour_and_its_glow_come_from_one_level() {
        let t = Theme::builtin();
        let line = Line::plain(t.outline);
        let pulse = |lit: f32| Pulse {
            color: Paint::Scheme,
            width: 12.0,
            lit,
        };
        assert_eq!(pulse(0.0).line(line, &t), line);
        assert_eq!(pulse(0.0).glow(2.0, None, &t), None);
        assert_eq!(pulse(0.5).line(line, &t).color, t.outline.mix(t.alert, 0.5));
        let glow = pulse(0.5).glow(2.0, None, &t).unwrap();
        assert_eq!((glow.width, glow.line.color), (6.0, t.alert.faded(0.5)));
        assert_eq!(pulse(1.0).line(line, &t).color, t.alert);
        let glow = pulse(1.0).glow(2.0, None, &t).unwrap();
        assert_eq!((glow.width, glow.line.color), (12.0, t.alert));
        assert_eq!(pulse(1.0).glow(0.0, None, &t), None, "without a line");
    }

    /// One glow, the line's own on its way to the pulse's: never narrower
    /// than its own, and as wide as the pulse's only where that is wider.
    #[test]
    fn a_line_with_a_glow_of_its_own_pulses_in_that_glow() {
        let t = Theme::builtin();
        let own = |width: f32| Glow {
            line: Line::plain(t.outline.faded(0.6)),
            width,
        };
        let pulse = |lit: f32| Pulse {
            color: Paint::Scheme,
            width: 12.0,
            lit,
        };
        let glow = pulse(0.5).glow(2.0, Some(own(4.0)), &t).unwrap();
        assert_eq!(glow.width, 8.0);
        assert_eq!(glow.line.color, t.outline.faded(0.6).mix(t.alert, 0.5));
        let glow = pulse(1.0).glow(2.0, Some(own(20.0)), &t).unwrap();
        assert_eq!((glow.width, glow.line.color), (20.0, t.alert));
        assert_eq!(pulse(0.0).glow(2.0, Some(own(4.0)), &t), Some(own(4.0)));
    }
}
