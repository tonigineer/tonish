use super::{Coverage, Shape, Text};
use crate::scene::{Point, Rgba};

/// How strong the glow is where it meets the line, as a share of the
/// line's own opacity there.
const GLOW: f32 = 0.5;

/// A line through points whose opacity changes evenly along its length,
/// round at both ends, with a soft band round it for its glow: a light with
/// a fading tail.
///
/// It is pixels, as [`Text`] is, made for one output scale, and drawn by
/// both backends as text is. The shader has no distance along a line to
/// fade by, and a line of many faded shapes would paint a translucent
/// colour twice wherever two of them overlap, at every bend. Here every
/// pixel is painted once, with the most any stretch of the line gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Streak {
    pixels: Text,
}

impl Streak {
    /// Through `points`, from its head, `width` wide, at the `opacity` of
    /// its head and of its tail, from 0 to 1, and between them by how far
    /// along it is. Its glow fades to nothing `glow` out from its sides.
    /// Only what lies `within` that box is made, which keeps a long streak
    /// that crosses a small surface as small as the surface. All in the
    /// scene's pixels, for an output at `scale`. Fewer than two points draw
    /// nothing.
    pub fn new(
        points: &[Point],
        opacity: [f32; 2],
        width: f32,
        glow: f32,
        within: [Point; 2],
        scale: f32,
        color: Rgba,
    ) -> Self {
        let empty = Self {
            pixels: Text {
                origin: (0, 0),
                size: (0, 0),
                coverage: Vec::new(),
                scale,
                color,
            },
        };
        if points.len() < 2 {
            return empty;
        }
        let half = width / 2.0;
        let reach = half + glow.max(0.0);
        // The physical pixels a box in the scene's reaches, cut to those
        // `within`.
        let pixels = |low: Point, high: Point| {
            let from = |v: f32, least: f32| ((v - reach).max(least) * scale).floor() as i32;
            let to = |v: f32, most: f32| ((v + reach).min(most) * scale).ceil() as i32;
            let [w0, w1] = within;
            (
                (from(low.x, w0.x), from(low.y, w0.y)),
                (to(high.x, w1.x), to(high.y, w1.y)),
            )
        };
        let least = |a: Point, b: Point| Point::new(a.x.min(b.x), a.y.min(b.y));
        let most = |a: Point, b: Point| Point::new(a.x.max(b.x), a.y.max(b.y));
        let low = points.iter().copied().reduce(least).unwrap_or_default();
        let high = points.iter().copied().reduce(most).unwrap_or_default();
        let (origin, end) = pixels(low, high);
        if end.0 <= origin.0 || end.1 <= origin.1 {
            return empty;
        }
        let size = ((end.0 - origin.0) as usize, (end.1 - origin.1) as usize);
        let mut coverage = vec![0u8; size.0 * size.1];
        let lengths: Vec<f32> = (points.windows(2))
            .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
            .collect();
        let whole = lengths.iter().sum::<f32>().max(f32::EPSILON);
        let mut along = 0.0;
        for (ends, length) in points.windows(2).zip(lengths) {
            let (a, b) = (ends[0], ends[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let ((x0, y0), (x1, y1)) = pixels(least(a, b), most(a, b));
            for y in y0.max(origin.1)..y1.min(end.1) {
                for x in x0.max(origin.0)..x1.min(end.0) {
                    // The pixel's centre, which the rasteriser samples.
                    let (px, py) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
                    let t = if length > 0.0 {
                        (((px - a.x) * dx + (py - a.y) * dy) / (length * length)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let apart = (px - a.x - t * dx).hypot(py - a.y - t * dy);
                    // The line's own edge, antialiased across one physical
                    // pixel, and its glow past that.
                    let line = ((half - apart) * scale + 0.5).clamp(0.0, 1.0);
                    let lit = if glow > 0.0 {
                        let left = (1.0 - (apart - half).max(0.0) / glow).max(0.0);
                        GLOW * left * left
                    } else {
                        0.0
                    };
                    let share = (along + t * length) / whole;
                    let shown = opacity[0] + (opacity[1] - opacity[0]) * share;
                    let value = (line.max(lit) * shown.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let at = (y - origin.1) as usize * size.0 + (x - origin.0) as usize;
                    coverage[at] = coverage[at].max(value);
                }
            }
            along += length;
        }
        Self {
            pixels: Text {
                origin,
                size,
                coverage,
                scale,
                color,
            },
        }
    }
}

impl Shape for Streak {
    fn bounds(&self) -> [Point; 2] {
        self.pixels.bounds()
    }

    fn color(&self) -> Rgba {
        self.pixels.color()
    }

    fn distance(&self, p: Point) -> f32 {
        self.pixels.distance(p)
    }

    fn coverage(&self) -> Option<Coverage<'_>> {
        self.pixels.coverage()
    }
}

#[cfg(test)]
mod tests {
    use super::Streak;
    use crate::cpu;
    use crate::scene::Point;
    use crate::shapes::Shape;
    use crate::shapes::fixtures::white;

    const SIZE: (usize, usize) = (40, 24);

    /// A white streak through `points` at scale 1, on a picture [`SIZE`]
    /// large.
    fn streak(points: &[(f32, f32)], opacity: [f32; 2], width: f32, glow: f32) -> Streak {
        let points: Vec<Point> = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
        let within = [
            Point::new(0.0, 0.0),
            Point::new(SIZE.0 as f32, SIZE.1 as f32),
        ];
        Streak::new(&points, opacity, width, glow, within, 1.0, white())
    }

    /// How opaque the rasteriser draws each pixel of a picture with
    /// `streak` alone.
    fn drawn(streak: Streak) -> impl Fn(usize, usize) -> u8 {
        let shapes: Vec<Box<dyn Shape>> = vec![Box::new(streak)];
        let (w, h) = SIZE;
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, 1.0, &shapes);
        move |x, y| px[(y * w + x) * 4 + 3]
    }

    /// From its head at 34 to its tail at 6, along the row whose centres
    /// lie half a pixel from its middle, within its width of 2.
    #[test]
    fn a_streak_is_whole_at_its_head_and_nothing_at_its_tail() {
        let alpha = drawn(streak(&[(34.0, 12.0), (6.0, 12.0)], [1.0, 0.0], 2.0, 0.0));
        assert!(alpha(33, 12) >= 245, "{}", alpha(33, 12));
        assert!(alpha(6, 12) <= 8, "{}", alpha(6, 12));
        assert!((120..=135).contains(&alpha(19, 12)), "{}", alpha(19, 12));
        for x in 7..=33 {
            assert!(alpha(x, 12) > alpha(x - 1, 12), "at {x}");
        }
        assert_eq!(alpha(20, 2), 0, "off the line");
    }

    /// Both stretches cover the pixels inside the bend, each at half: a
    /// pixel painted by each in turn would show three quarters.
    #[test]
    fn round_a_corner_it_paints_no_pixel_twice() {
        let points = [(30.0, 6.0), (10.0, 6.0), (10.0, 20.0)];
        let alpha = drawn(streak(&points, [0.5, 0.5], 6.0, 0.0));
        assert_eq!(alpha(11, 8), 128, "within both stretches");
        assert_eq!(alpha(20, 6), 128, "within one");
        let (w, h) = SIZE;
        let most = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        assert_eq!(most.map(|(x, y)| alpha(x, y)).max(), Some(128));
    }

    /// A line 2 wide whose glow reaches 4 past its sides, down column 20
    /// from the line's own row.
    #[test]
    fn its_glow_fades_out_across_its_width() {
        let ends = [(34.0, 12.0), (6.0, 12.0)];
        let alpha = drawn(streak(&ends, [1.0, 1.0], 2.0, 4.0));
        assert_eq!(alpha(20, 12), 255, "the line itself");
        assert!(
            alpha(20, 13) > 0 && alpha(20, 13) < 128,
            "{}",
            alpha(20, 13)
        );
        for y in 13..=16 {
            assert!(alpha(20, y + 1) < alpha(20, y), "row {y}");
        }
        assert_eq!(alpha(20, 17), 0, "past its glow");
        assert_eq!(alpha(20, 10), alpha(20, 13), "the same on either side");
        let bare = drawn(streak(&ends, [1.0, 1.0], 2.0, 0.0));
        assert_eq!(bare(20, 13), 0, "without a glow");
    }

    #[test]
    fn a_streak_of_one_point_draws_nothing() {
        for points in [&[(10.0, 10.0)][..], &[]] {
            let streak = streak(points, [1.0, 0.0], 4.0, 4.0);
            assert!(streak.coverage().is_some_and(|c| c.data.is_empty()));
            let alpha = drawn(streak);
            let (w, h) = SIZE;
            assert!((0..h).all(|y| (0..w).all(|x| alpha(x, y) == 0)));
        }
    }
}
