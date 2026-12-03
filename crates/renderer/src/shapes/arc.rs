use std::f32::consts::{FRAC_PI_2, TAU};

use super::rounded::inside_box;
use super::sdf::{rounded_box, swept};
use super::{Sdf, Shape, Sweep, center_half};
use crate::scene::{Point, Rgba};

/// Part of the outline of a pill or a circle, centred on its edge as an
/// [`Outline`](super::Outline) is, with round ends, as a gauge's reading or
/// a line that stops short of closing. One shape rather than an outline cut
/// by windows, which would end it square and paint a translucent colour
/// twice where the pieces overlap.
///
/// Its distance is exact only while the sweep's ends, and the gap between
/// them, lie on the round end about its pivot, which `new` checks in debug
/// builds. A partial outline of any box would need the distance along its
/// perimeter, in the shader too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    p0: Point,
    p1: Point,
    width: f32,
    sweep: Sweep,
    color: Rgba,
}

impl Arc {
    /// `p0` and `p1` are the box's top-left and bottom-right corners, as
    /// for a [`RoundedRect`](super::RoundedRect), and its corners are
    /// round to half its shorter side.
    pub fn new([p0, p1]: [Point; 2], width: f32, sweep: Sweep, color: Rgba) -> Self {
        let arc = Self {
            p0,
            p1,
            width,
            sweep,
            color,
        };
        debug_assert!(sweep.turn >= 0.0, "an arc turns clockwise: {sweep:?}");
        debug_assert!(
            arc.gap_on_its_round_end(),
            "the gap of {sweep:?} leaves the round end of {p0:?}..{p1:?}"
        );
        arc
    }

    fn radius(&self) -> f32 {
        (self.p1.x - self.p0.x).min(self.p1.y - self.p0.y) / 2.0
    }

    /// Whether the pivot is the centre of a round end, and the part the
    /// sweep leaves out lies within that round end's half of the plane.
    fn gap_on_its_round_end(&self) -> bool {
        let (c, h) = center_half([self.p0, self.p1]);
        let r = self.radius();
        let (ox, oy) = (self.sweep.pivot.x - c.x, self.sweep.pivot.y - c.y);
        let (reach, out) = (ox.hypot(oy), (h.x - r).max(h.y - r));
        if (reach - out).abs() > 1e-3 || (ox.abs() > 1e-3 && oy.abs() > 1e-3) {
            return false;
        }
        let gap = TAU - self.sweep.turn;
        // A circle's round end is all of it.
        if gap <= 0.0 || reach <= 1e-3 {
            return true;
        }
        let middle = self.sweep.from + self.sweep.turn + gap / 2.0;
        let off = ((middle.cos() * ox + middle.sin() * oy) / reach).clamp(-1.0, 1.0);
        off.acos() + gap / 2.0 <= FRAC_PI_2 + 1e-3
    }
}

impl Shape for Arc {
    fn bounds(&self) -> [Point; 2] {
        let w = self.width / 2.0;
        [
            Point::new(self.p0.x - w, self.p0.y - w),
            Point::new(self.p1.x + w, self.p1.y + w),
        ]
    }

    fn color(&self) -> Rgba {
        self.color
    }

    fn distance(&self, p: Point) -> f32 {
        let (c, h) = center_half([self.p0, self.p1]);
        let r = self.radius();
        let band = rounded_box(c, h, [r; 4], p).abs() - self.width / 2.0;
        swept(band, self.sweep, r, self.width, p)
    }

    /// An outline's: leaving part of the band out only takes the shape
    /// further from the middle.
    fn hole(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let (c, h) = center_half([self.p0, self.p1]);
        inside_box(c, h, [self.radius(); 4], y, self.width / 2.0 + depth)
    }

    fn sdf(&self) -> Option<Sdf> {
        let (center, half) = center_half([self.p0, self.p1]);
        Some(Sdf {
            center,
            half,
            radii: [self.radius(); 4],
            outline: self.width,
            sweep: Some(self.sweep),
            ..Sdf::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};

    use super::*;
    use crate::shapes::RoundedRect;
    use crate::shapes::fixtures::{arc, broken, circle, orange, white};

    /// The whole pill [`broken`] is part of.
    fn pill() -> RoundedRect {
        RoundedRect {
            p0: Point::new(0.0, 0.0),
            p1: Point::new(30.0, 10.0),
            radii: [5.0; 4],
            color: orange(),
        }
    }

    /// Points round `shape`'s bounds and over them, a quarter of a pixel
    /// apart.
    fn around(shape: &Arc) -> impl Iterator<Item = Point> {
        let [p0, p1] = shape.bounds();
        let (w, h) = (p1.x - p0.x + 6.0, p1.y - p0.y + 6.0);
        let (nx, ny) = ((w * 4.0) as usize, (h * 4.0) as usize);
        (0..=ny).flat_map(move |j| {
            (0..=nx)
                .map(move |i| Point::new(p0.x - 3.0 + i as f32 / 4.0, p0.y - 3.0 + j as f32 / 4.0))
        })
    }

    /// Whether `a` and `b` agree but for rounding, which differs where a
    /// circle's distance is measured as a box's.
    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// Whether `p`'s angle about the pivot is within the sweep.
    fn swept_over(s: Sweep, p: Point) -> bool {
        let angle = (p.y - s.pivot.y).atan2(p.x - s.pivot.x);
        (angle - s.from).rem_euclid(TAU) <= s.turn
    }

    /// The middle of the band: the edge of the box, its corners round to
    /// half its shorter side, in points a hundredth of a pixel apart,
    /// those the sweep keeps, and its two ends.
    fn middle_kept(shape: &Arc) -> Vec<Point> {
        let (c, h) = center_half([shape.p0, shape.p1]);
        let r = shape.radius();
        let (ix, iy) = (h.x - r, h.y - r);
        let step = 0.01;
        let mut edge = Vec::new();
        let corners = (TAU * r / step) as usize;
        for k in 0..corners {
            let (sin, cos) = (k as f32 / corners as f32 * TAU).sin_cos();
            let corner = Point::new(c.x + ix * cos.signum(), c.y + iy * sin.signum());
            edge.push(Point::new(corner.x + r * cos, corner.y + r * sin));
        }
        let along = |n: f32| 0..=((2.0 * n / step) as usize);
        for k in along(ix) {
            let x = c.x - ix + k as f32 * step;
            edge.extend([Point::new(x, c.y - h.y), Point::new(x, c.y + h.y)]);
        }
        for k in along(iy) {
            let y = c.y - iy + k as f32 * step;
            edge.extend([Point::new(c.x - h.x, y), Point::new(c.x + h.x, y)]);
        }
        let s = shape.sweep;
        edge.retain(|&p| swept_over(s, p));
        let end = |a: f32| Point::new(s.pivot.x + r * a.cos(), s.pivot.y + r * a.sin());
        edge.extend([end(s.from), end(s.from + s.turn)]);
        edge
    }

    /// Exact, as an outline's band is, by the nearest of many points along
    /// the part kept: within it, the box's own outline is nearest, and past
    /// its ends, the nearer end.
    #[test]
    fn an_arc_is_the_outline_between_its_angles() {
        for shape in [arc(), broken()] {
            let kept = middle_kept(&shape);
            for p in around(&shape) {
                let nearest = (kept.iter())
                    .map(|q| (p.x - q.x).hypot(p.y - q.y))
                    .fold(f32::INFINITY, f32::min);
                let d = shape.distance(p);
                let near = nearest - shape.width / 2.0;
                // Half the samples' spacing, the furthest a point on the
                // line can be from the nearest of them.
                assert!((d - near).abs() < 6e-3, "at {p:?}: {d}, not {near}");
            }
        }
    }

    /// [`arc`] runs from three o'clock to six on a circle of 8 round
    /// (10, 10), 2 wide.
    #[test]
    fn an_arc_ends_round_where_its_turn_ends() {
        let a = arc();
        for (p, d) in [
            // The ends' middles, and a round cap past each.
            ((18.0, 10.0), -1.0),
            ((10.0, 18.0), -1.0),
            ((18.0, 9.0), 0.0),
            ((9.0, 18.0), 0.0),
            ((19.0, 9.0), 2f32.sqrt() - 1.0),
            ((18.0, 7.0), 2.0),
            ((7.0, 18.0), 2.0),
            // Half way, as the circle's outline.
            (
                (10.0 + 8.0 * 0.5f32.sqrt(), 10.0 + 8.0 * 0.5f32.sqrt()),
                -1.0,
            ),
        ] {
            let p = Point::new(p.0, p.1);
            assert!(close(a.distance(p), d), "at {p:?}: {}", a.distance(p));
        }
        // Where the whole outline goes on, past the end at three o'clock.
        let whole = circle().outline(2.0, white());
        assert!(whole.distance(Point::new(18.0, 7.0)) < 0.0);
    }

    #[test]
    fn an_arc_of_a_whole_turn_is_the_whole_outline() {
        let whole = |shape: Arc, turn: f32| Arc {
            sweep: Sweep {
                turn,
                ..shape.sweep
            },
            ..shape
        };
        let ring = circle().outline(2.0, white());
        let band = pill().outline(1.5, white());
        for turn in [TAU, 3.0 * PI] {
            let (circle, pill) = (whole(arc(), turn), whole(broken(), turn));
            for p in around(&circle) {
                assert!(close(circle.distance(p), ring.distance(p)), "at {p:?}");
            }
            for p in around(&pill) {
                assert!(close(pill.distance(p), band.distance(p)), "at {p:?}");
            }
        }
    }

    /// [`broken`] is broken at its right end, round (25, 5): wherever its
    /// sweep reaches, its sides and its left end among it, it is the whole
    /// pill's outline, and in the gap it leaves the outline's middle out.
    #[test]
    fn a_gap_in_a_pill_s_round_end_leaves_its_sides_whole() {
        let (b, band) = (broken(), pill().outline(1.5, white()));
        let (mut sides, mut left) = (0, 0);
        for p in around(&b).filter(|&p| swept_over(b.sweep, p)) {
            assert!(close(b.distance(p), band.distance(p)), "at {p:?}");
            sides += usize::from((5.0..=25.0).contains(&p.x) && band.distance(p) < 0.0);
            left += usize::from(p.x < 5.0 && band.distance(p) < 0.0);
        }
        assert!(sides > 0 && left > 0);
        // The gap's ends, a radian short of six o'clock and at six, and its
        // middle, as far from either as the chord between them.
        let on = |a: f32| Point::new(25.0 + 5.0 * a.cos(), 5.0 + 5.0 * a.sin());
        for a in [FRAC_PI_2 - 1.0, FRAC_PI_2] {
            assert!(close(b.distance(on(a)), -0.75), "the end at {a}");
        }
        let gap = b.distance(on(FRAC_PI_2 - 0.5));
        assert!(close(gap, 2.0 * 5.0 * 0.25f32.sin() - 0.75), "{gap}");
        assert!(gap > 0.0 && band.distance(on(FRAC_PI_2 - 0.5)) < 0.0);
    }

    #[test]
    fn an_arc_s_hole_is_its_outline_s_middle() {
        let ring = circle().outline(2.0, white());
        assert_eq!(arc().hole(10.0, 0.5), Some([3.5, 16.5]));
        assert_eq!(arc().hole(10.0, 0.5), ring.hole(10.0, 0.5));
        let band = pill().outline(1.5, white());
        for y in [1.0, 2.5, 5.0, 8.0] {
            assert_eq!(broken().hole(y, 0.5), band.hole(y, 0.5), "row {y}");
        }
        assert_eq!(arc().inside(10.0, 0.5), None);
    }

    /// The distance is exact only for a gap within a round end, which a
    /// debug build asserts as an arc is made.
    #[test]
    fn a_gap_off_its_round_end_is_caught() {
        assert!(arc().gap_on_its_round_end() && broken().gap_on_its_round_end());
        let b = broken();
        let off = |pivot: Point, from: f32| Arc {
            sweep: Sweep {
                pivot,
                from,
                ..b.sweep
            },
            ..b
        };
        // Round the right end, but with the gap's middle past three
        // o'clock, across the bottom side.
        assert!(!off(b.sweep.pivot, FRAC_PI_2 + 0.5).gap_on_its_round_end());
        // Round the pill's middle, and round the left end, its gap
        // facing right.
        assert!(!off(Point::new(15.0, 5.0), FRAC_PI_2).gap_on_its_round_end());
        assert!(!off(Point::new(5.0, 5.0), FRAC_PI_2).gap_on_its_round_end());
        // A circle's round end is all of it, so any gap is on it.
        let a = arc();
        assert!(
            Arc {
                sweep: Sweep {
                    from: 2.0,
                    ..a.sweep
                },
                ..a
            }
            .gap_on_its_round_end()
        );
    }
}
