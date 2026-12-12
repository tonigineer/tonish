//! A rectangle that hangs from an edge, as the bar hangs from the monitor's
//! edge and a panel hangs from the bar: rounded at its free corners, and
//! curving out of the edge at the others, so that it reads as part of what
//! it hangs from. Shared, so that the bar and the panels end the same way.

use engine::Side;
use renderer::{Fillet, Point, Rgba, RoundedRect, Scene, Shape};

use crate::config::{Paint, Shadow};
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
    line: Rgba,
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
    body(scene, [p0, p1], side, hangs, e.radii, cover, line);
    let (mut q0, mut q1) = (
        Point::new(p0.x + b, p0.y + b),
        Point::new(p1.x - b, p1.y - b),
    );
    let curved = hangs && e.inverse_radius > 0.0;
    if curved {
        fillets(scene, [p0, p1], side, e.inverse_radius, 0.0, line);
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
            radii: [radius; 4],
            inverse_radius,
            border,
            border_color: Paint::Scheme,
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
}
