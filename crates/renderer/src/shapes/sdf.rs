//! The one form of a shape that the GPU's shader knows, and the distances
//! it is made of, which the shapes' own distances share. `shape.frag` has
//! each of them again in GLSL, and the two copies change together.

use super::center_half;
use crate::scene::Point;

/// A box with rounded corners, which with every radius at half its size is
/// a circle, melted into an edge if `melt` is set, as for a [`Liquid`], with a
/// circle cut out of it if `cut_radius` is above 0, as for a [`Fillet`], and
/// folded into an outline if `outline` is above 0. One form for every shape
/// keeps the shader free of branches per shape, so the GPU draws all the
/// shapes between two texts with a single draw call.
///
/// [`Liquid`]: super::Liquid
/// [`Fillet`]: super::Fillet
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sdf {
    pub center: Point,
    /// Half the width and the height, rounded corners included.
    pub half: Point,
    /// In the order of [`RoundedRect::radii`](super::RoundedRect::radii).
    pub radii: [f32; 4],
    /// The width of the band centred on the edge, as
    /// [`Outline`](super::Outline) draws it.
    pub outline: f32,
    pub cut: Point,
    pub cut_radius: f32,
    pub melt: Option<Melt>,
}

impl Sdf {
    /// What `shape.frag` computes, written out again here so that the tests
    /// can hold every shape's [`Shape::sdf`] against its [`Shape::distance`]
    /// without a GPU. A change to one of the two needs the same change in
    /// the other.
    ///
    /// [`Shape::sdf`]: super::Shape::sdf
    /// [`Shape::distance`]: super::Shape::distance
    pub fn distance(&self, p: Point) -> f32 {
        let mut d = rounded_box(self.center, self.half, self.radii, p);
        if let Some(m) = self.melt {
            let edge = edge_distance(m.normal, m.offset, m.wave, m.bulge, m.extent, p);
            let room = room(m.normal, m.extent, p);
            d = round_union(edge, d, m.radius);
            d = clipped(with_neck(d, m.neck, m.normal, room, p), m.clip, p);
        }
        // Before the outline, so that an outline follows the cut too.
        if self.cut_radius > 0.0 {
            d = d.max(self.cut_radius - (p.x - self.cut.x).hypot(p.y - self.cut.y));
        }
        if self.outline > 0.0 {
            d.abs() - self.outline / 2.0
        } else {
            d
        }
    }
}

/// The edge a [`Liquid`](super::Liquid) melts into, its concave corners'
/// radius, and the box it is clipped to, which the GPU also draws it within.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Melt {
    pub normal: Point,
    pub offset: f32,
    pub radius: f32,
    pub clip: [Point; 2],
    pub wave: Option<Wave>,
    pub bulge: Option<Bulge>,
    pub neck: Option<Neck>,
    /// Where the edge runs, along it, as
    /// [`Liquid::extent`](super::Liquid::extent).
    pub extent: [f32; 2],
}

/// A neck of liquid melted into the box, as between a card pulled off a bar
/// and the bar: a tube of goo `radius` thick along a curve from `from` to
/// `to`, through its middle and its points `short` of the way from either
/// end, melted into the edge and the box with the round union they are
/// joined with. Its ends stopping short of both, as it thins it reaches them
/// only across the blend, and parts from both by itself, as a drop of goo
/// does, which then hangs free. The curve leaves `from` and
/// reaches `to` along the edge's normal, square to the edge and to the box's
/// side facing it, and bends in between where the two lie apart along the
/// edge, as a smoothstep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neck {
    pub from: Point,
    pub to: Point,
    /// Below 0, the tube shows only where the blend melts it into what is
    /// near, which keeps the fill a border in exactly the shape moved in,
    /// also where the tube is thinner than the border.
    pub radius: f32,
    /// The radius of the concave curves where the tube meets the edge and
    /// the box, which joins them across a gap of up to `2 - √2` times it.
    /// The fill a border in has it grown by the border, as the box's own
    /// curves do, so that the curves keep their centres and the line its
    /// width. 0 joins them sharply.
    pub blend: f32,
    /// As a share of the way, at most a half.
    pub short: f32,
}

impl Neck {
    /// The point `t` of the way up the curve.
    fn point(&self, normal: Point, t: f32) -> Point {
        let (dx, dy) = (self.to.x - self.from.x, self.to.y - self.from.y);
        let rise = dx * normal.x + dy * normal.y;
        let (wx, wy) = (dx - normal.x * rise, dy - normal.y * rise);
        let s = t * t * (3.0 - 2.0 * t);
        Point::new(
            self.from.x + normal.x * rise * t + wx * s,
            self.from.y + normal.y * rise * t + wy * s,
        )
    }

    /// Exact: the nearer of two capsules that share the middle point.
    fn distance(&self, normal: Point, p: Point) -> f32 {
        let short = self.short.clamp(0.0, 0.5);
        let [a, b, c] = [short, 0.5, 1.0 - short].map(|t| self.point(normal, t));
        segment(p, a, b).min(segment(p, b, c)) - self.radius
    }
}

/// The distance from `p` to the segment from `a` to `b`.
fn segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

/// A swelling of an edge at `center` along it, `height` out of it, as a
/// bar's edge kicked as a neck breaks or joins: a bell some 60 pixels wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulge {
    pub center: f32,
    pub height: f32,
}

impl Bulge {
    pub const SPREAD: f32 = 20.0;

    fn height(&self, s: f32) -> (f32, f32) {
        let r = (s - self.center) / Self::SPREAD;
        let h = self.height * (-r * r).exp();
        (h, h * -2.0 * r / Self::SPREAD)
    }
}

/// The box, with the neck melted into it, with a round union rather than a
/// smooth minimum, whose distance flattens across a blend this wide and
/// would blur the line round the neck where it melts in. `normal` is the
/// edge's, and `room` caps the neck's blend.
pub(super) fn with_neck(d: f32, neck: Option<Neck>, normal: Point, room: f32, p: Point) -> f32 {
    match neck {
        Some(n) => round_union(d, n.distance(normal, p), n.blend.min(room)),
        None => d,
    }
}

/// How far `p` is from the nearer end of the edge, along it: the neck
/// blends no wider than that, so that near an end it never curves into edge
/// that isn't there, which the clip would cut into a spike. The box's own
/// join keeps its radius, exact, which the box's owner fits to the room it
/// has.
pub(super) fn room(normal: Point, [lo, hi]: [f32; 2], p: Point) -> f32 {
    let s = if normal.y.abs() > 0.5 { p.x } else { p.y };
    (s - lo).min(hi - s).max(0.0)
}

/// Waves on an edge, as on water after a drop falls in: two groups of
/// crests running apart from `center`, along the edge, `group` from it by
/// now, with crests `phase` from it, which run twice as fast as their group
/// on deep water, so that a crest rises at the back of its group and fades at
/// its front. Crests only rise out of the edge's side, never into it: a
/// surface drawn over the bar can add to the bar, not take from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// Along the edge: x for an edge along the x axis, y for one along the
    /// y axis.
    pub center: f32,
    /// The highest a crest rises, in logical pixels.
    pub amplitude: f32,
    pub group: f32,
    pub phase: f32,
}

impl Wave {
    /// Logical pixels from one crest to the next, and the width of a group,
    /// which together give it about three crests.
    pub const LENGTH: f32 = 20.0;
    pub const SPREAD: f32 = 24.0;

    /// Its height at `s` along the edge, and that height's slope.
    fn height(&self, s: f32) -> (f32, f32) {
        let r = s - self.center;
        // The phase within one wavelength, where a GPU's sine and cosine are
        // as precise as the CPU's: far from 0, NVIDIA's lose digits the CPU
        // keeps, which shows as a few levels of difference on steep crests.
        let u = r.abs() - self.group;
        let v = (r.abs() - self.phase).rem_euclid(Self::LENGTH);
        let envelope = (-(u / Self::SPREAD).powi(2)).exp();
        let k = std::f32::consts::PI * 2.0 / Self::LENGTH;
        let crest = 0.5 + 0.5 * (k * v).cos();
        let h = self.amplitude * envelope * crest;
        // d/d|r|, then the sign of r for d/ds.
        let slope = self.amplitude
            * (envelope * (-2.0 * u / (Self::SPREAD * Self::SPREAD)) * crest
                + envelope * -0.5 * k * (k * v).sin());
        // GLSL's sign, which is 0 at 0 where Rust's signum is 1: exactly at
        // the centre, where the two groups meet in a kink, the two backends
        // would otherwise tilt the edge differently.
        let side = if r == 0.0 { 0.0 } else { r.signum() };
        (h, slope * side)
    }
}

/// Within this of the edge's ends, waves and a bulge flatten to nothing,
/// so that they never rise out of the end of a bar.
const TAPER: f32 = 24.0;

/// 0 at either end of the extent, 1 from `TAPER` in, as smoothsteps, and
/// its slope.
fn taper(s: f32, [lo, hi]: [f32; 2]) -> (f32, f32) {
    let u = ((s - lo) / TAPER).clamp(0.0, 1.0);
    let v = ((hi - s) / TAPER).clamp(0.0, 1.0);
    let (su, sv) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let (du, dv) = (6.0 * u * (1.0 - u) / TAPER, 6.0 * v * (1.0 - v) / TAPER);
    (su * sv, du * sv - su * dv)
}

/// How far `p` is out of the edge's side, along `normal`, its waves and
/// bulge included: the height over the edge divided by the length of the
/// slope's normal, which is exact on a straight edge, and near a wave close
/// enough for the edge's antialiasing and a border's width. The side ends at
/// the extent's ends, square, as a box does.
pub(super) fn edge_distance(
    normal: Point,
    offset: f32,
    wave: Option<Wave>,
    bulge: Option<Bulge>,
    extent: [f32; 2],
    p: Point,
) -> f32 {
    let e = p.x * normal.x + p.y * normal.y - offset;
    let s = if normal.y.abs() > 0.5 { p.x } else { p.y };
    let across = if wave.is_none() && bulge.is_none() {
        e
    } else {
        let (hw, sw) = wave.map_or((0.0, 0.0), |w| w.height(s));
        let (hb, sb) = bulge.map_or((0.0, 0.0), |b| b.height(s));
        let (t, st) = taper(s, extent);
        let h = (hw + hb) * t;
        let slope = (sw + sb) * t + (hw + hb) * st;
        (e - h) / (1.0 + slope * slope).sqrt()
    };
    let along = (extent[0] - s).max(s - extent[1]);
    if along > 0.0 && across > 0.0 {
        along.hypot(across)
    } else {
        along.max(across)
    }
}

/// The distance to a box with a radius of its own at each corner: each
/// quarter of the plane is as far as the box rounded by its corner's
/// radius, which is exact as long as no radius exceeds half the shorter
/// side.
pub(super) fn rounded_box(center: Point, half: Point, radii: [f32; 4], p: Point) -> f32 {
    let (dx, dy) = (p.x - center.x, p.y - center.y);
    // y grows downwards, so a positive dy is the bottom half.
    let r = match (dx > 0.0, dy > 0.0) {
        (false, false) => radii[0],
        (true, false) => radii[1],
        (true, true) => radii[2],
        (false, true) => radii[3],
    };
    let (qx, qy) = (dx.abs() - half.x + r, dy.abs() - half.y + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Two shapes joined by concave corners of radius `r`, which are exact
/// circular arcs where their edges meet at a right angle, as hg_sdf's round
/// union has them. At 0 the corner is sharp, and still exact inside it,
/// where `min` is not: there, the nearest edge is the corner itself.
pub(super) fn round_union(a: f32, b: f32, r: f32) -> f32 {
    r.max(a.min(b)) - (r - a).max(0.0).hypot((r - b).max(0.0))
}

/// `d` cut off at the edges of `clip`, a box without rounded corners. The
/// cut is exact only where it crosses a straight part of the shape, which
/// is where a [`Liquid`](super::Liquid) is cut.
pub(super) fn clipped(d: f32, clip: [Point; 2], p: Point) -> f32 {
    let (center, half) = center_half(clip);
    d.max(rounded_box(center, half, [0.0; 4], p))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However far apart its ends lie along the edge, a neck runs through
    /// points on a curve that leaves the edge and reaches the box square to
    /// the edge: up its normal by their share of the way, and along it by
    /// that share's smoothstep.
    #[test]
    fn a_neck_runs_on_a_curve_square_to_its_edge() {
        let neck = Neck {
            from: Point::new(0.0, 0.0),
            to: Point::new(40.0, 32.0),
            radius: 3.0,
            blend: 0.0,
            short: 0.25,
        };
        let down = Point::new(0.0, 1.0);
        for (x, y) in [(6.25, 8.0), (20.0, 16.0), (33.75, 24.0)] {
            let got = neck.distance(down, Point::new(x, y));
            assert!((got + 3.0).abs() < 1e-4, "at ({x}, {y}): {got}");
        }
    }

    /// However thin, a neck is one tube between its points short of its
    /// ends, round at its ends there, which is where it parts from what it
    /// joins.
    #[test]
    fn a_neck_is_one_tube_between_its_points_short_of_its_ends() {
        let neck = Neck {
            from: Point::new(0.0, 0.0),
            to: Point::new(0.0, 40.0),
            radius: 1.0,
            blend: 0.0,
            short: 0.25,
        };
        let down = Point::new(0.0, 1.0);
        for y in [10.0, 15.0, 25.0, 30.0] {
            assert!(
                (neck.distance(down, Point::new(0.0, y)) + 1.0).abs() < 1e-4,
                "{y}"
            );
        }
        assert!((neck.distance(down, Point::new(3.0, 20.0)) - 2.0).abs() < 1e-4);
        assert!((neck.distance(down, Point::new(0.0, 4.0)) - 5.0).abs() < 1e-4);
    }
}
