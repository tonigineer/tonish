use std::f32::consts::{PI, TAU};

use super::sdf::wedge;
use super::{Circle, Sdf, Shape, Sweep, stretch};
use crate::scene::{Point, Rgba};

/// A slice of a pie: a circle kept between two straight sides, which meet at
/// the sweep's pivot. With the pivot a little out from the circle's centre
/// along the slice's middle, its sides run beside its neighbours' at one
/// distance, as a gap of one width. Its turn is above 0: a slice of none
/// would still show as a faint line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub center: Point,
    pub r: f32,
    pub sweep: Sweep,
    pub color: Rgba,
}

impl Slice {
    fn circle(&self) -> Circle {
        Circle {
            center: self.center,
            r: self.r,
            color: self.color,
        }
    }
}

impl Shape for Slice {
    fn bounds(&self) -> [Point; 2] {
        self.circle().bounds()
    }

    fn color(&self) -> Rgba {
        self.color
    }

    fn distance(&self, p: Point) -> f32 {
        wedge(self.circle().distance(p), self.sweep, p)
    }

    /// Past half a turn, what lies between the sides may be two stretches of
    /// a row.
    fn inside(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let Sweep { pivot, from, turn } = self.sweep;
        let [mut lo, mut hi] = self.circle().inside(y, depth)?;
        if turn >= TAU {
            return Some([lo, hi]);
        }
        if turn > PI {
            return None;
        }
        let down = y - pivot.y;
        let ((sin, cos), (end_sin, end_cos)) = (from.sin_cos(), (from + turn).sin_cos());
        // How far in from each side the row's point `x` across from the pivot
        // is: `a * x + b`.
        for (a, b) in [(-sin, cos * down), (end_sin, -end_cos * down)] {
            let x = pivot.x + (depth - b) / a;
            if a > 0.0 {
                lo = lo.max(x);
            } else if a < 0.0 {
                hi = hi.min(x);
            } else if b < depth {
                return None;
            }
        }
        stretch(lo, hi)
    }

    fn sdf(&self) -> Option<Sdf> {
        Some(Sdf {
            sweep: Some(self.sweep),
            ..self.circle().sdf()?
        })
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, TAU};

    use super::*;
    use crate::shapes::fixtures::{circle, orange, slice, wide_slice};

    /// Points round `shape`'s bounds and over them, a quarter of a pixel
    /// apart.
    fn around(shape: &Slice) -> impl Iterator<Item = Point> {
        let [p0, p1] = shape.bounds();
        let (w, h) = (p1.x - p0.x + 6.0, p1.y - p0.y + 6.0);
        let (nx, ny) = ((w * 4.0) as usize, (h * 4.0) as usize);
        (0..=ny).flat_map(move |j| {
            (0..=nx)
                .map(move |i| Point::new(p0.x - 3.0 + i as f32 / 4.0, p0.y - 3.0 + j as f32 / 4.0))
        })
    }

    fn from(a: Point, b: Point) -> f32 {
        (a.x - b.x).hypot(a.y - b.y)
    }

    /// Whether `p`'s angle about the pivot is within the sweep.
    fn swept_over(s: Sweep, p: Point) -> bool {
        let angle = (p.y - s.pivot.y).atan2(p.x - s.pivot.x);
        (angle - s.from).rem_euclid(TAU) <= s.turn
    }

    /// Covered where it is both in the circle and between the sides, and
    /// along its middle as far in as the nearer of the circle's edge and
    /// its sides.
    #[test]
    fn a_slice_is_the_circle_between_its_sides() {
        for shape in [slice(), wide_slice()] {
            let (mut kept, mut cut) = (0, 0);
            for p in around(&shape) {
                let d = shape.distance(p);
                if d.abs() < 1e-3 {
                    continue;
                }
                let in_circle = from(p, shape.center) < shape.r;
                let between = swept_over(shape.sweep, p);
                assert_eq!(d < 0.0, in_circle && between, "at {p:?}: {d}");
                kept += usize::from(d < 0.0);
                cut += usize::from(in_circle && !between);
            }
            assert!(kept > 0 && cut > 0);
        }
        let s = slice();
        let half = s.sweep.turn / 2.0;
        let (sin, cos) = (s.sweep.from + half).sin_cos();
        for k in [0.5, 2.0, 4.0, 7.0, 9.0] {
            let p = Point::new(s.sweep.pivot.x + k * cos, s.sweep.pivot.y + k * sin);
            let near = (from(p, s.center) - s.r).max(-k * half.sin());
            assert!(
                (s.distance(p) - near).abs() < 1e-4,
                "{k} out: {}",
                s.distance(p)
            );
        }
    }

    /// Behind the pivot, where a side's line goes on across the circle, the
    /// pivot is the nearest of the slice, so that a narrow one leaves no
    /// faint line through the rest of the pie.
    #[test]
    fn no_side_shows_across_the_circle() {
        let s = slice();
        let Sweep {
            pivot,
            from: a,
            turn,
        } = s.sweep;
        for side in [a, a + turn] {
            let (sin, cos) = side.sin_cos();
            for k in [0.5, 1.0, 3.0, 6.0, 12.0] {
                let p = Point::new(pivot.x - k * cos, pivot.y - k * sin);
                let d = s.distance(p);
                assert!((d - k).abs() < 1e-4, "{k} behind the side at {side}: {d}");
            }
        }
        // Anywhere behind both sides.
        let behind = |p: Point, side: f32| {
            let (sin, cos) = side.sin_cos();
            (p.x - pivot.x) * cos + (p.y - pivot.y) * sin < 0.0
        };
        let mut seen = 0;
        for p in around(&s).filter(|&p| behind(p, a) && behind(p, a + turn)) {
            let d = s.distance(p);
            assert!(d >= from(p, pivot) - 1e-4, "at {p:?}: {d}");
            seen += 1;
        }
        assert!(seen > 0);
    }

    /// Slices that meet with no gap, from twelve o'clock round, one past
    /// half the circle among them: away from the pivot and the edge, where
    /// a pie's slices have gaps and the circle fades out, what each covers
    /// adds up to all, so that neither a seam nor a doubled colour shows.
    #[test]
    fn slices_of_a_whole_turn_cover_the_circle_once() {
        let c = circle();
        for turns in [[0.6, 1.3, 2.5, TAU - 4.4], [0.8, 3.9, 0.7, TAU - 5.4]] {
            let mut at = -FRAC_PI_2;
            let slices: Vec<Slice> = (turns.iter())
                .map(|&turn| {
                    let sweep = Sweep {
                        pivot: c.center,
                        from: at,
                        turn,
                    };
                    at += turn;
                    Slice {
                        center: c.center,
                        r: c.r,
                        sweep,
                        color: orange(),
                    }
                })
                .collect();
            for p in around(&slices[0]) {
                let out = from(p, c.center);
                if !(2.0..c.r - 0.5).contains(&out) {
                    continue;
                }
                let covered: f32 = (slices.iter())
                    .map(|s| (0.5 - s.distance(p)).clamp(0.0, 1.0))
                    .sum();
                assert!(
                    (covered - 1.0).abs() < 1e-4,
                    "{turns:?} at {p:?}: {covered}"
                );
            }
        }
    }
}
