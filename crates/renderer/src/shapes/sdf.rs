//! The one form of a shape that the GPU's shader knows, and the distances
//! it is made of, which the shapes' own distances share. `shape.frag` has
//! each of them again in GLSL, and the two copies change together.

use std::f32::consts::TAU;

use super::center_half;
use crate::scene::Point;

/// A box with rounded corners, which with every radius at half its size is
/// a circle, melted into an edge if `melt` is set, as for a [`Liquid`], with a
/// circle cut out of it if `cut_radius` is above 0, as for a [`Fillet`],
/// folded into an outline if `outline` is above 0, only part of it kept
/// if `sweep` is set, as for an [`Arc`] and a [`Slice`], and moved by
/// `shift` and faded across `soft`, as for a [`Shadow`]. One form for every
/// shape keeps the shader free of branches per shape, so the GPU draws all
/// the shapes between two texts with a single draw call.
///
/// [`Liquid`]: super::Liquid
/// [`Fillet`]: super::Fillet
/// [`Arc`]: super::Arc
/// [`Slice`]: super::Slice
/// [`Shadow`]: super::Shadow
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
    /// Applied after the outline's fold. With `outline` above 0, the part of
    /// the outline kept ends round, which needs every corner of the box round
    /// to `radii[0]`; without one, the part of the shape kept ends in straight
    /// sides from the pivot.
    pub sweep: Option<Sweep>,
    /// How far the whole shape is moved, as the point it is measured at is
    /// moved back by it.
    pub shift: Point,
    /// The width of the fade across its edge, in the scene's pixels, as
    /// [`Shape::soft`](super::Shape::soft) has it; 0 for the usual edge,
    /// one physical pixel wide.
    pub soft: f32,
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
        let p = Point::new(p.x - self.shift.x, p.y - self.shift.y);
        let mut d = match self.melt {
            Some(m) => melted(self.center, self.half, self.radii, &m, p),
            None => rounded_box(self.center, self.half, self.radii, p),
        };
        // Before the outline, so that an outline follows the cut too.
        if self.cut_radius > 0.0 {
            d = d.max(self.cut_radius - (p.x - self.cut.x).hypot(p.y - self.cut.y));
        }
        if self.outline > 0.0 {
            d = d.abs() - self.outline / 2.0;
        }
        match self.sweep {
            Some(s) if self.outline > 0.0 => swept(d, s, self.radii[0], self.outline, p),
            Some(s) => wedge(d, s, p),
            None => d,
        }
    }
}

/// What a shape `d` from its edge covers of a pixel, on an output at
/// `scale`: across one physical pixel centred on the edge, which
/// antialiases without supersampling, or with `soft` above 0, across that
/// width, as a smoothstep, so that a soft edge has no visible start or
/// end. `coverage` in `shape.frag` is the same function.
pub(crate) fn coverage(d: f32, soft: f32, scale: f32) -> f32 {
    if soft > 0.0 {
        let t = (d / soft + 0.5).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    } else {
        (0.5 - d * scale).clamp(0.0, 1.0)
    }
}

/// The part of an outline an [`Arc`](super::Arc) keeps, or of a circle a
/// [`Slice`](super::Slice) does: from the angle `from` about `pivot`, `turn`
/// radians clockwise. Angles are in radians, clockwise from three o'clock,
/// since y grows downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// Where a slice's sides meet, and an arc's the centre of the round end
    /// that both of its ends lie on.
    pub pivot: Point,
    pub from: f32,
    /// A whole turn or more keeps all of it.
    pub turn: f32,
}

impl Sweep {
    /// `p` in the frame of the sweep's middle, along it and to a side of it,
    /// folded across it so that only the nearer end is measured, as Inigo
    /// Quilez's arc does.
    fn folded(self, p: Point) -> (f32, f32) {
        let (sin, cos) = (self.from + self.turn / 2.0).sin_cos();
        let (x, y) = (p.x - self.pivot.x, p.y - self.pivot.y);
        (x * cos + y * sin, (y * cos - x * sin).abs())
    }
}

/// `d`, the distance to an outline `width` wide of a box whose corners are
/// round to `radius`, kept only within the sweep and ended round there.
/// Exact only while both ends and the gap between them lie on the round
/// end about the pivot: the rays from its centre are normal to it, so a
/// point outside the sweep is nearest to one of the ends. The comparison is
/// strict so that a sweep of no turn is a dot rather than a line through
/// the pivot.
pub(super) fn swept(d: f32, s: Sweep, radius: f32, width: f32, p: Point) -> f32 {
    if s.turn >= TAU {
        return d;
    }
    let (along, side) = s.folded(p);
    let (sin, cos) = (s.turn / 2.0).sin_cos();
    if cos * side < sin * along {
        d
    } else {
        (along - radius * cos).hypot(side - radius * sin) - width / 2.0
    }
}

/// `d`, the distance to a shape, kept only within the sweep, between
/// straight sides from its pivot. Behind the pivot, the pivot itself is the
/// nearest of a side: measured to the side's line, which goes on past it, a
/// narrow sweep would show again across the shape.
pub(super) fn wedge(d: f32, s: Sweep, p: Point) -> f32 {
    if s.turn >= TAU {
        return d;
    }
    let (along, side) = s.folded(p);
    let (sin, cos) = (s.turn / 2.0).sin_cos();
    let out = side * cos - along * sin;
    if along * cos + side * sin < 0.0 {
        d.max(along.hypot(side).copysign(out))
    } else {
        d.max(out)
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
    /// In place of the corners of `radius`, which are for a box in its edge.
    pub meniscus: Option<Meniscus>,
    /// Where the edge runs, along it, as
    /// [`Liquid::extent`](super::Liquid::extent).
    pub extent: [f32; 2],
    pub give: Option<Give>,
}

/// How the box gives, as a soft body does that is pulled at: the point it is
/// measured at is moved, by nothing at the edge and more the nearer it is to
/// the box, so that the liquid between the two bends with the box and still
/// meets both without a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Give {
    pub form: Form,
    /// How far its side facing the edge is drawn toward it, which the rest
    /// of it follows as its form has it. Below 0, it is pressed in.
    pub drawn: f32,
    /// How far what trails the box's motion lags behind it, to the left for
    /// `swing` and upward for `sag`, as for a box moving right and down.
    /// Below 0, the other way.
    pub swing: f32,
    pub sag: f32,
    /// How far in from the whole box this one is, as the fill inside a
    /// border, so that both give alike.
    pub inset: f32,
}

/// The shape a box takes on as it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Its middle drawn out on both sides, its corners sinking: a cushion
    /// bent toward the edge.
    Arch,
    /// Pointed toward the edge, full and round away from it.
    Drop,
    /// Swollen on every side.
    Round,
    /// Narrow toward the edge, wide and flat away from it.
    Bell,
    /// Drawn long, and narrow in its middle.
    Waist,
}

impl Form {
    /// In the order the forms are declared in, which is the order of `FORMS`
    /// in `gpu/shape.frag`: the GPU is given a form as its discriminant.
    pub const ALL: [Form; 5] = [Form::Arch, Form::Drop, Form::Round, Form::Bell, Form::Waist];

    /// How far the box's outline moves for each pixel it is drawn out: its
    /// near and its far side toward the edge, each as a sum of `1 - a²`, that
    /// squared, that cubed and 1, from an `a` of -1 at one of its ends
    /// to 1 at the other; then its ends outward, at the near side, at the far
    /// one and in between; and last, how far its tail reaches for each pixel
    /// it trails its motion, 0 for a box that only leans.
    ///
    /// `FORMS` in `gpu/shape.frag` is the same table.
    const fn bends(self) -> [[f32; 4]; 3] {
        match self {
            Form::Arch => [
                [0.0, 1.3, 0.0, -0.3],
                [0.0, 0.39, 0.0, -0.09],
                [-0.35, 0.0, 0.0, 0.0],
            ],
            Form::Drop => [
                [0.0, 0.3, 1.0, -0.1],
                [-0.7, 0.0, 0.0, -0.2],
                [-0.25, 0.45, 0.15, 1.5],
            ],
            Form::Round => [
                [0.5, 0.0, 0.0, 0.35],
                [-0.5, 0.0, 0.0, -0.35],
                [0.9, 0.9, 0.1, 0.8],
            ],
            Form::Bell => [
                [0.0, 0.9, 0.3, -0.1],
                [-0.25, 0.0, 0.0, -0.1],
                [-0.35, 0.65, -0.1, 0.0],
            ],
            Form::Waist => [
                [0.0, 0.7, 0.3, 0.1],
                [-0.15, 0.0, 0.0, -0.4],
                [0.25, 0.25, -0.55, 0.0],
            ],
        }
    }

    /// How far the middle of its near side and that of its far one move toward
    /// the edge for each pixel it gives.
    pub fn lifts(self) -> (f32, f32) {
        let [near, far, _] = self.bends();
        (near.iter().sum(), far.iter().sum())
    }

    /// How much rounder its corners get for each pixel it gives, at the near
    /// and the far side.
    pub fn rounds(self) -> (f32, f32) {
        match self {
            Form::Drop => (0.0, 2.2),
            Form::Round => (2.9, 2.9),
            _ => (0.0, 0.0),
        }
    }
}

impl Give {
    /// How far out of the edge a point moves by all the box gives, at the
    /// least: from the box's near side, less how far it is drawn, or from
    /// this far out where that is nearer. Nearer the edge it moves by less,
    /// and at the edge by nothing. `shape.frag` has it as a bare 30.
    const ROOT: f32 = 30.0;

    /// A point is measured no nearer the edge than this share of how far out
    /// of it it is. Trailing its motion toward the edge by most of
    /// [`Give::ROOT`], a box would else have the points a little out of the
    /// edge measured in its side, a stripe of the edge beside the box.
    const CLEAR: f32 = 0.1;

    /// Half the size of the smallest box that gives.
    const LEAST: f32 = 1e-3;

    /// Where `p` was before the box of `half` round `center` gave, out of the
    /// edge `offset` along `normal`.
    fn before(
        &self,
        center: Point,
        half: Point,
        (normal, offset): (Point, f32),
        p: Point,
    ) -> Point {
        let level = normal.y.abs() > 0.5;
        // A box of no size has no ends or sides to tell a point's place by:
        // on its middle, 0 by 0 would be no number.
        let half = Point::new(
            (half.x + self.inset).max(Self::LEAST),
            (half.y + self.inset).max(Self::LEAST),
        );
        let c = Point::new(p.x - center.x, p.y - center.y);
        let (along, across) = if level {
            (c.x, c.y * normal.y)
        } else {
            (c.y, c.x * normal.x)
        };
        let (ha, hc) = if level {
            (half.x, half.y)
        } else {
            (half.y, half.x)
        };
        let middle = center.x * normal.x + center.y * normal.y - offset - self.inset;
        let root = (middle - hc - self.drawn.abs()).max(Self::ROOT);
        let gives = smooth((middle + across) / root);
        let a = (along / ha).clamp(-1.0, 1.0);
        let q = 1.0 - a * a;
        let side = |by: [f32; 4]| ((by[2] * q * q + by[1]) * q + by[0]) * q + by[3];
        let w = (across / hc * 0.5 + 0.5).clamp(0.0, 1.0);
        let near = 1.0 - smooth(w);
        let [by_near, by_far, ends] = self.form.bends();
        let out = self.drawn * (side(by_near) * near + side(by_far) * (1.0 - near));
        let ends_out = ends[0] * near + ends[1] * (1.0 - near) + ends[2] * 4.0 * w * (1.0 - w);
        let wide = -a * (1.5 - 0.5 * a * a) * self.drawn * ends_out;
        let (x, y) = self.trails(ends[3], c.x / half.x, c.y / half.y);
        let (dx, dy) = if level {
            (wide, out * normal.y)
        } else {
            (out * normal.x, wide)
        };
        let (mx, my) = (gives * (x + dx), gives * (y + dy));
        let toward = -(mx * normal.x + my * normal.y);
        let back = (toward - (1.0 - Self::CLEAR) * (middle + across).max(0.0)).max(0.0);
        Point::new(p.x + mx + back * normal.x, p.y + my + back * normal.y)
    }

    /// How far what is at `u` and `v`, from -1 at one side of the box to 1 at
    /// the other, trails its motion. A box that leans hangs from its top: the
    /// bottom trails that, and its ends its middle. One with a `tail` is round
    /// in front, and the middle of its back trails the most.
    fn trails(&self, tail: f32, u: f32, v: f32) -> (f32, f32) {
        if tail <= 0.0 {
            let low = (v * 0.5 + 0.5).clamp(0.0, 1.2);
            let end = u.clamp(-1.2, 1.2);
            return (self.swing * low * low, self.sag * end * end);
        }
        let (u, v) = (u.clamp(-1.0, 1.0), v.clamp(-1.0, 1.0));
        let trail = |by: f32, on: f32, aside: f32| {
            let front = smooth(on * by.signum() * 0.5 + 0.5);
            let q = 1.0 - aside * aside;
            by * (tail * q * q * (1.0 - front) + aside * aside * front)
        };
        (trail(self.swing, u, v), trail(self.sag, v, u))
    }

    /// How far out of its box it may reach at the most.
    pub fn most(&self) -> f32 {
        let [near, far, ends] = self.form.bends();
        let sum = |by: &[f32]| {
            let (out, back) = (by.iter()).fold((0.0, 0.0), |(out, back), v: &f32| {
                (out + v.max(0.0), back - v.min(0.0))
            });
            f32::max(out, back)
        };
        let drawn = sum(&near).max(sum(&far)).max(sum(&ends[..3]));
        // 1.2², since `trails` lets a box that leans trail by up to that for
        // each pixel of `swing` and `sag`.
        self.drawn.abs() * drawn + (self.swing.abs() + self.sag.abs()) * ends[3].max(1.44)
    }
}

/// From 0 to 1 as `t` goes there, level at both ends.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The liquid between an edge and a box that has come away from it, as
/// between a bar and a panel pulled off it: a bridge between the two, or,
/// parted, a drop on either of them, reaching for the other.
///
/// Liquid that wets two sides meets both without a corner, and a free
/// surface at rest bends alike all along, so each side of the bridge is one
/// arc of a circle that touches the edge and the box. The two circles, one
/// either side of its middle, are all there is to it: rolled round the box's
/// corners, they are the concave corners of a box in its edge, rolled in
/// between the box and the edge, they pinch the bridge, and where they meet,
/// it parts. The drops are what they leave on either side there, whose tips
/// round off as the drops draw back. Over a gap wider than the box is long,
/// no two circles fit, and they stretch into ellipses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meniscus {
    /// Along the edge, its middle at the edge and at the box.
    pub foot: f32,
    pub head: f32,
    /// How much further along the edge its middle is for each pixel out of
    /// it, so that it trails a box that moves along the edge. Leaning, the
    /// circles touch the edge and the box's straight side, but not its
    /// corners.
    pub lean: f32,
    /// How far out of the edge the box's side is, above 0.
    pub rise: f32,
    /// How far from its middle, along the edge, the circles' centres are.
    pub spread: f32,
    /// The circles' radii along the edge and out of it. Touching the edge,
    /// their centres are as far out of it as the latter.
    pub radii: Point,
    /// How steeply out of the edge the circles face what they touch across
    /// from it, from -1 for the edge itself to 1 for the box's side: past
    /// there, the surface is what they touch, not the circle.
    pub turn: f32,
    /// For the two drops of a parted bridge, how far either side of its
    /// middle a drop's tip is rounded off: 0 for the point it parts at. A
    /// drop is the two circles' sides with the distance from its middle, `x`,
    /// taken as `hypot(x, tip)`, which is all but `x` far from it and flat
    /// over it. An arc of its own for the tip would touch the sides, but bend
    /// the other way from there on, and the eye takes that for a corner.
    pub tip: Option<f32>,
}

impl Meniscus {
    /// How far out of the edge a drop's tip is, for `tip` as
    /// [`Meniscus::tip`] has it.
    fn height(&self, tip: f32) -> f32 {
        let across = ((self.spread - tip) / self.radii.x).clamp(0.0, 1.0);
        self.radii.y * (1.0 - (1.0 - across * across).sqrt())
    }

    /// The fill a border `by` wide in, with the edge and the box moved in by
    /// as much: the circles keep their centres and grow by it, and a drop is
    /// as much lower at its tip.
    pub fn inset(self, by: f32) -> Self {
        let deep = self.radii.y + by;
        let tip = self.tip.map(|tip| {
            let under = (deep - self.height(tip)) / deep;
            let across = (1.0 - under * under).max(0.0).sqrt();
            (self.spread - (self.radii.x + by) * across).max(0.0)
        });
        Self {
            foot: self.foot - self.lean * by,
            head: self.head + self.lean * by,
            rise: self.rise + 2.0 * by,
            radii: Point::new(self.radii.x + by, self.radii.y + by),
            tip,
            ..self
        }
    }

    /// `base`, the distance to the edge's side and the box, with the liquid
    /// added. `s` is along the edge and `v` out of it, `height` how high the
    /// edge's waves stand there, and `middle` how far out of the edge the
    /// box's middle is, past which the box is all there is.
    fn join(&self, base: f32, (s, v): (f32, f32), height: f32, middle: f32) -> f32 {
        let past = v - middle;
        let parted = self.tip.is_some();
        let far = parted && v > self.rise / 2.0;
        let (from, lean, v) = match far {
            true => (self.head, -self.lean, self.rise - v),
            false => (self.foot, self.lean, v),
        };
        let at = from + lean * v.clamp(0.0, self.rise);
        // The waves are the edge's: they fade on the way to the box.
        let reach = if parted { self.rise / 2.0 } else { self.rise };
        let v = match far {
            true => v,
            false => v - height * (1.0 - (v / reach).clamp(0.0, 1.0)),
        };
        let lean = if s < at { -lean } else { lean };
        let (a, b) = (self.radii.x, self.radii.y);
        let x = (s - at).abs();
        // How far from its middle, and how fast that grows along the edge.
        let (off, runs) = self.tip.map_or((x, 1.0), |tip| {
            let off = x.hypot(tip);
            (off, if off > 1e-6 { x / off } else { 1.0 })
        });
        let (u, w) = (off - self.spread, v - b);
        let (gu, gw) = (u / (a * a), w / (b * b));
        let mut d = 1e9;
        if u <= 0.0 && gw <= (self.turn + 1e-4) * gu.hypot(gw) {
            d = -ellipse((u, w), (a, b), lean, runs);
        }
        if let Some(tip) = self.tip {
            // Over the tip nothing of the sides is near, and the tip itself
            // is what a shadow falls from.
            d = d.min(x.hypot(v - self.height(tip)));
        }
        base.min(d.max(past))
    }
}

/// How far `p` is outside an ellipse of `radii` round the origin, to first
/// order, and for a circle exactly. `lean` is how fast the origin moves
/// along the first axis with the second, which shears the field, and `runs`
/// how fast the first axis itself runs, which stretches it.
fn ellipse(p: (f32, f32), radii: (f32, f32), lean: f32, runs: f32) -> f32 {
    let (x, y) = (p.0 / radii.0, p.1 / radii.1);
    let r = x.hypot(y).max(1e-6);
    let (gx, gy) = (x / (r * radii.0) * runs, y / (r * radii.1));
    (r - 1.0) / gx.hypot(gy - gx * lean).max(1e-6)
}

/// A swelling of an edge at `center` along it, `height` out of it, as a
/// bar's edge kicked as a bridge parts or joins: a bell some 60 pixels wide.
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

/// The distance to the box of `half` round `center`, its corners `radii`,
/// melted into its edge as `m` has it: their round union, or with liquid
/// between them, their plain one and that. The clip is measured at `at`
/// itself, not where a box that gives moves it, so that it cuts the box
/// where it ends up.
pub(super) fn melted(center: Point, half: Point, radii: [f32; 4], m: &Melt, at: Point) -> f32 {
    let p = (m.give).map_or(at, |g| g.before(center, half, (m.normal, m.offset), at));
    let d = rounded_box(center, half, radii, p);
    let edge = edge_distance(m.normal, m.offset, m.wave, m.bulge, m.extent, p);
    let d = match m.meniscus {
        None => round_union(edge, d, m.radius),
        Some(liquid) => {
            let out = |q: Point| q.x * m.normal.x + q.y * m.normal.y - m.offset;
            let s = if m.normal.y.abs() > 0.5 { p.x } else { p.y };
            let (height, _) = surface(m.wave, m.bulge, m.extent, s);
            let base = round_union(edge, d, 0.0);
            liquid.join(base, (s, out(p)), height, out(center))
        }
    };
    clipped(d, m.clip, at)
}

/// Waves on an edge, as on water after a drop falls in, and as Vitreus has
/// them: two round crests running apart from `center` along the edge,
/// `reach` from it by now. A train of crests, as on deep water, reads as a
/// saw at the height Vitreus's rise to. Crests only rise out of the edge's
/// side, never into it: a surface drawn over the bar can add to the bar, not
/// take from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// Along the edge: x for an edge along the x axis, y for one along the
    /// y axis.
    pub center: f32,
    /// How high the crests rise, in logical pixels.
    pub amplitude: f32,
    pub reach: f32,
}

impl Wave {
    /// How round a crest is along the edge: wide enough for the height they
    /// rise to that they read as a swell rather than as teeth.
    pub const WIDTH: f32 = 22.0;

    /// Its height at `s` along the edge, and that height's slope. The two
    /// crests add up, so that near the centre they are one round mound, which
    /// splits without a kink as they run apart.
    fn height(&self, s: f32) -> (f32, f32) {
        let crest = |middle: f32| {
            let u = (s - middle) / Self::WIDTH;
            let h = self.amplitude * (-u * u).exp();
            (h, h * -2.0 * u / Self::WIDTH)
        };
        let (h0, s0) = crest(self.center - self.reach);
        let (h1, s1) = crest(self.center + self.reach);
        (h0 + h1, s0 + s1)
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

/// How high the edge's waves and its bulge stand at `s` along it, and the
/// slope there.
fn surface(wave: Option<Wave>, bulge: Option<Bulge>, extent: [f32; 2], s: f32) -> (f32, f32) {
    if wave.is_none() && bulge.is_none() {
        return (0.0, 0.0);
    }
    let (hw, sw) = wave.map_or((0.0, 0.0), |w| w.height(s));
    let (hb, sb) = bulge.map_or((0.0, 0.0), |b| b.height(s));
    let (t, st) = taper(s, extent);
    ((hw + hb) * t, (sw + sb) * t + (hw + hb) * st)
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
    let (h, slope) = surface(wave, bulge, extent, s);
    let across = (e - h) / (1.0 + slope * slope).sqrt();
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

    /// A box from 16 out of an edge along the x axis at y = 0, 100 long with
    /// corners of 8, joined to it by circles of 12 round (58, 12) and
    /// (-58, 12), which roll round the box's corners.
    fn bridged() -> Melt {
        // Touching the corner of radius 8 round (42, 24).
        let spread = 42.0 + (20f32.powi(2) - 12f32.powi(2)).sqrt();
        Melt {
            normal: Point::new(0.0, 1.0),
            offset: 0.0,
            radius: 0.0,
            clip: [Point::new(-500.0, -50.0), Point::new(500.0, 500.0)],
            wave: None,
            bulge: None,
            meniscus: Some(Meniscus {
                foot: 0.0,
                head: 0.0,
                lean: 0.0,
                rise: 16.0,
                spread,
                radii: Point::new(12.0, 12.0),
                turn: 12.0 / 20.0,
                tip: None,
            }),
            extent: [-1e9, 1e9],
            give: None,
        }
    }

    fn at(m: &Melt, x: f32, y: f32) -> f32 {
        let (center, half) = (Point::new(0.0, 66.0), Point::new(50.0, 50.0));
        let p = Point::new(x, y);
        melted(center, half, [8.0; 4], m, p)
    }

    /// Solid from the edge to the box between the circles, empty inside them,
    /// and touching both without a step: across either end of an arc, the
    /// distance runs on from the arc's to the edge's and to the corner's.
    #[test]
    fn a_meniscus_is_an_arc_that_touches_the_edge_and_the_box() {
        let m = bridged();
        let spread = m.meniscus.unwrap().spread;
        for x in [0.0, 20.0, 40.0, -40.0] {
            assert!(at(&m, x, 8.0) < -1.0, "{x}");
        }
        assert!((at(&m, spread, 12.0) - 12.0).abs() < 1e-4);
        assert!((at(&m, spread - 12.0, 12.0)).abs() < 1e-4);
        // Where the circle touches the edge, and where the corner.
        let (dx, dy) = ((42.0 - spread) / 20.0, 12.0 / 20.0);
        let touch = (spread + 12.0 * dx, 12.0 + 12.0 * dy);
        for (x, y) in [(spread, 0.0), touch] {
            for (ox, oy) in [(0.3, 0.0), (-0.3, 0.0), (0.0, 0.3), (0.0, -0.3)] {
                let d = at(&m, x + ox, y + oy);
                assert!(d.abs() < 0.31, "({x}, {y}) + ({ox}, {oy}): {d}");
            }
        }
        // Past its far side the box ends, however wide the bridge.
        assert!((at(&m, 0.0, 118.0) - 2.0).abs() < 1e-4);
        assert!(at(&m, 49.5, 115.5) > 0.0);
    }

    /// With the circles' centres over the edge and under the box's straight
    /// side, they are as wide as the gap, and as they meet, the bridge has no
    /// width left: what two drops of half the gap are, with sharp tips.
    #[test]
    fn a_bridge_parts_into_the_two_drops_it_is_made_of() {
        let with = |liquid: Meniscus| Melt {
            meniscus: Some(liquid),
            ..bridged()
        };
        let pinched = Meniscus {
            spread: 8.0,
            radii: Point::new(8.0, 8.0),
            turn: 1.0,
            ..bridged().meniscus.unwrap()
        };
        let drops = Meniscus {
            turn: 0.0,
            tip: Some(0.0),
            ..pinched
        };
        let (a, b) = (with(pinched), with(drops));
        for i in 0..=80 {
            for j in 0..=32 {
                let (x, y) = (i as f32 * 0.5 - 20.0, j as f32 * 0.5);
                let (d, e) = (at(&a, x, y), at(&b, x, y));
                assert!(
                    (d - e).abs() < 0.02 || (d < -1.0 && e < -1.0),
                    "({x}, {y}): {d} {e}"
                );
            }
        }
    }

    /// A border in, it is the same shape 3 further in, all the way round:
    /// the arcs exactly, and leaning, or a drop, whose sides bend over into
    /// its tip, to a sixth of it.
    #[test]
    fn moved_in_it_is_the_inside_of_a_border() {
        let leaning = Meniscus {
            foot: -4.0,
            lean: 0.25,
            spread: 25.0,
            radii: Point::new(8.0, 8.0),
            turn: 1.0,
            ..bridged().meniscus.unwrap()
        };
        let drops = Meniscus {
            spread: 16.0,
            radii: Point::new(13.5, 13.5),
            turn: 0.0,
            tip: Some(5.0),
            rise: 40.0,
            ..bridged().meniscus.unwrap()
        };
        for (liquid, rise, off) in [(leaning, 16.0, 0.5), (drops, 40.0, 0.5)] {
            let center = Point::new(0.0, rise + 50.0);
            let d = |by: f32, p: Point| {
                let half = Point::new(50.0 - by, 50.0 - by);
                let m = Melt {
                    offset: -by,
                    meniscus: Some(liquid.inset(by)),
                    ..bridged()
                };
                melted(center, half, [8.0 - by; 4], &m, p)
            };
            for i in 0..=280 {
                for j in 0..=80 {
                    let p = Point::new(i as f32 * 0.5 - 70.0, j as f32 * 0.5 + 0.25);
                    let (line, fill) = (d(0.0, p), d(3.0, p));
                    // On the outline, where a distance is exact.
                    if line.abs() < 0.25 {
                        assert!((fill - line - 3.0).abs() < off, "{p:?}: {line} {fill}");
                    }
                }
            }
        }
    }

    /// Whether a box 200 by 100 round the origin, free below an edge and given
    /// as `give`, covers `p`.
    fn covers(give: Give, p: (f32, f32)) -> bool {
        let m = Melt {
            offset: -1e6,
            clip: [Point::new(-500.0, -500.0), Point::new(500.0, 500.0)],
            meniscus: None,
            give: Some(give),
            ..bridged()
        };
        let half = Point::new(100.0, 50.0);
        melted(
            Point::new(0.0, 0.0),
            half,
            [8.0; 4],
            &m,
            Point::new(p.0, p.1),
        ) < 0.0
    }

    /// How far out from `from` along `way` the box is covered.
    fn out(give: Give, from: (f32, f32), way: (f32, f32)) -> f32 {
        (0..1500)
            .map(|i| i as f32 * 0.1)
            .take_while(|d| covers(give, (from.0 + way.0 * d, from.1 + way.1 * d)))
            .last()
            .unwrap_or(0.0)
    }

    #[test]
    fn each_form_gives_into_its_own_shape() {
        let give = |form| Give {
            form,
            drawn: 16.0,
            swing: 0.0,
            sag: 0.0,
            inset: 0.0,
        };
        let top = |f| out(give(f), (0.0, 0.0), (0.0, -1.0));
        let bottom = |f| out(give(f), (0.0, 0.0), (0.0, 1.0));
        let side = |f, y| out(give(f), (0.0, y), (1.0, 0.0));
        for form in Form::ALL {
            assert!(top(form) > 58.0, "{form:?} is drawn out by its edge");
        }
        // Only the arch bends its far side toward the edge.
        assert!(bottom(Form::Arch) < 49.0);
        for form in [Form::Drop, Form::Round, Form::Bell, Form::Waist] {
            assert!(bottom(form) > 53.0, "{form:?}: {}", bottom(form));
        }
        assert!(side(Form::Round, 0.0) > 110.0);
        assert!(side(Form::Drop, 10.0) > side(Form::Drop, -35.0) + 5.0);
        assert!(side(Form::Bell, 35.0) > side(Form::Bell, -35.0) + 10.0);
        let (middle, ends) = (side(Form::Waist, 0.0), side(Form::Waist, 35.0));
        assert!(middle < 97.0 && ends > middle + 3.0, "{middle} {ends}");
    }

    /// A box 28 out of its edge that trails its motion toward it by as much
    /// has the points between the two measured nearer the edge, but never in
    /// its side: nothing of the edge shows beside the box, out of the edge.
    #[test]
    fn trailing_toward_its_edge_a_box_leaves_the_edge_where_it_is() {
        for form in Form::ALL {
            for (swing, sag) in [(0.0, -28.0), (20.0, -40.0), (-30.0, -34.0)] {
                let give = Give {
                    form,
                    drawn: 6.0,
                    swing,
                    sag,
                    inset: 0.0,
                };
                let m = Melt {
                    meniscus: None,
                    give: Some(give),
                    ..bridged()
                };
                let (center, half) = (Point::new(0.0, 78.0), Point::new(50.0, 50.0));
                for x in [-400.0, -140.0, 140.0, 400.0] {
                    for j in 1..=120 {
                        let p = Point::new(x, j as f32 * 0.25);
                        let d = melted(center, half, [8.0; 4], &m, p);
                        assert!(d > 0.0, "{give:?} covers {p:?}: {d}");
                    }
                }
                // In its side, nothing has moved.
                let d = melted(center, half, [8.0; 4], &m, Point::new(140.0, -3.0));
                assert_eq!(d, -3.0);
            }
        }
    }

    #[test]
    fn a_box_of_no_size_still_gives_a_place_to_every_point() {
        let (center, edge) = (Point::new(0.0, 40.0), (Point::new(0.0, 1.0), 0.0));
        for form in Form::ALL {
            let give = Give {
                form,
                drawn: 6.0,
                swing: 4.0,
                sag: 3.0,
                inset: 0.0,
            };
            for p in [center, Point::new(0.0, 20.0), Point::new(30.0, 40.0)] {
                let q = give.before(center, Point::new(0.0, 0.0), edge, p);
                assert!(
                    q.x.is_finite() && q.y.is_finite(),
                    "{form:?} at {p:?}: {q:?}"
                );
            }
        }
    }

    /// The bounds the rasterisers skip everything outside of are a box's own
    /// and as much more as it says it reaches.
    #[test]
    fn no_form_reaches_further_than_it_says() {
        for form in Form::ALL {
            for (drawn, swing, sag) in [
                (20.0, 0.0, 0.0),
                (-20.0, 0.0, 0.0),
                (0.0, 14.0, -10.0),
                (12.0, -14.0, 10.0),
            ] {
                let give = Give {
                    form,
                    drawn,
                    swing,
                    sag,
                    inset: 0.0,
                };
                let (w, h) = (101.0 + give.most(), 51.0 + give.most());
                for i in 0..=100 {
                    let t = i as f32 / 50.0 - 1.0;
                    for p in [(w * t, h), (w * t, -h), (w, h * t), (-w, h * t)] {
                        assert!(!covers(give, p), "{give:?} at {p:?}");
                    }
                }
            }
        }
    }
}
