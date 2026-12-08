use super::{Sdf, Shape, Window};
use crate::scene::{Point, Rgba};

/// A shape's shadow: the shape moved by `offset`, in a colour of its own,
/// fading out across `softness` centred on its moved edge, half there and
/// whole from `softness / 2` inside. A fade by distance rather than a blur,
/// since both backends draw a shape from its distance at each pixel and
/// neither has a pass over the finished pixels that a blur needs. At a
/// `softness` of 0 its edge is any shape's, one physical pixel wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow<S> {
    shape: S,
    offset: Point,
    softness: f32,
    color: Rgba,
}

impl<S> Shadow<S> {
    pub(super) fn new(shape: S, offset: Point, softness: f32, color: Rgba) -> Self {
        Self {
            shape,
            offset,
            softness: softness.max(0.0),
            color,
        }
    }

    /// Of a point on the shadow, the point on the shape that casts it.
    fn cast(&self, p: Point) -> Point {
        Point::new(p.x - self.offset.x, p.y - self.offset.y)
    }

    fn moved(&self, stretch: Option<[f32; 2]>) -> Option<[f32; 2]> {
        stretch.map(|[a, b]| [a + self.offset.x, b + self.offset.x])
    }
}

impl<S: Shape> Shape for Shadow<S> {
    fn bounds(&self) -> [Point; 2] {
        let [p0, p1] = self.shape.bounds();
        let (o, s) = (self.offset, self.softness / 2.0);
        [
            Point::new(p0.x + o.x - s, p0.y + o.y - s),
            Point::new(p1.x + o.x + s, p1.y + o.y + s),
        ]
    }

    fn color(&self) -> Rgba {
        self.color
    }

    fn distance(&self, p: Point) -> f32 {
        self.shape.distance(self.cast(p))
    }

    /// Half the softness deeper than asked, where the fade is whole, so
    /// that the rasteriser fills the stretch with the bytes the fade gives.
    fn inside(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let s = self.softness / 2.0;
        self.moved(self.shape.inside(y - self.offset.y, depth + s))
    }

    fn hole(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let s = self.softness / 2.0;
        self.moved(self.shape.hole(y - self.offset.y, depth + s))
    }

    fn soft(&self) -> f32 {
        self.softness
    }

    /// The shader moves and fades a shape once, so the shadow of a shadow
    /// is left to the CPU, and so is one of an outline, which nothing
    /// casts.
    fn sdf(&self) -> Option<Sdf> {
        let sdf = (self.shape.sdf())
            .filter(|s| s.outline == 0.0 && s.soft == 0.0 && s.shift == Point::default())?;
        Some(Sdf {
            shift: self.offset,
            soft: self.softness,
            ..sdf
        })
    }

    /// Moved with the shape, so that a clipped shape casts the shadow of
    /// what shows of it. Left where it was, it would cut the shadow apart
    /// from the stretches and the bounds, which are the shape's, moved.
    fn window(&self) -> Option<Window> {
        let o = self.offset;
        self.shape.window().map(|w| Window {
            rect: w.rect.map(|p| Point::new(p.x + o.x, p.y + o.y)),
            ..w
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu;
    use crate::shapes::fixtures::{circle, rect, square, white};
    use crate::shapes::{Circle, Rect};

    fn black() -> Rgba {
        Rgba::from_hex(0x000000, 1.0)
    }

    /// The opacity of each pixel of row `y`, 30 wide, at scale 1.
    fn row(shape: impl Shape + 'static, y: usize) -> Vec<u8> {
        let (w, h) = (30, 20);
        let shapes: Vec<Box<dyn Shape>> = vec![Box::new(shape)];
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, 1.0, &shapes);
        (px.as_chunks::<4>().0[y * w..][..w].iter())
            .map(|p| p[3])
            .collect()
    }

    fn drawn(shape: impl Shape + 'static, scale: f32) -> Vec<u8> {
        let (w, h) = (40, 30);
        let shapes: Vec<Box<dyn Shape>> = vec![Box::new(shape)];
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, scale, &shapes);
        px
    }

    /// The square from 0 to 10, moved to 6..16 across and 3..13 down,
    /// fading out across 4 centred on its moved sides: half at each, whole
    /// 2 inside them, and nothing 2 past them.
    #[test]
    fn a_shadow_is_its_shape_moved_and_faded() {
        let shadow = square().shadow(Point::new(6.0, 3.0), 4.0, black());
        assert_eq!(shadow.distance(Point::new(11.0, 8.0)), -5.0);
        assert_eq!(shadow.distance(Point::new(16.0, 8.0)), 0.0);
        assert_eq!(
            shadow.bounds(),
            [Point::new(4.0, 1.0), Point::new(18.0, 15.0)]
        );
        assert_eq!((shadow.color(), shadow.soft()), (black(), 4.0));
        let a = row(shadow, 8);
        assert_eq!(a[..4], [0; 4]);
        assert_eq!(a[18..], [0; 12]);
        assert_eq!(a[8..14], [255; 6]);
        // A smoothstep: the pixels either side of a side add up to whole.
        for (inside, outside) in [(6, 5), (7, 4), (15, 16), (14, 17)] {
            let sum = a[inside] as i32 + a[outside] as i32;
            assert!((sum - 255).abs() <= 1, "{inside} {outside}: {a:?}");
        }
        assert!(a[14] > a[15] && a[15] > a[16] && a[16] > a[17], "{a:?}");
        // Moved, it is the moved square's shadow.
        let moved = rect(6.0, 3.0, 16.0, 13.0, square().color);
        let still = moved.shadow(Point::default(), 4.0, black());
        let shadow = square().shadow(Point::new(6.0, 3.0), 4.0, black());
        assert_eq!(drawn(shadow, 1.5), drawn(still, 1.5));
    }

    /// As the moved shape, drawn in the shadow's colour, antialiased
    /// across one physical pixel as any edge.
    #[test]
    fn a_shadow_without_softness_has_a_sharp_edge() {
        for scale in [1.0, 1.25, 2.0] {
            let shadow = circle().shadow(Point::new(-1.5, 2.25), 0.0, black());
            let moved = Circle {
                center: Point::new(8.5, 12.25),
                color: black(),
                ..circle()
            };
            assert_eq!(drawn(shadow, scale), drawn(moved, scale), "{scale}");
        }
        let negative = square().shadow(Point::default(), -3.0, black());
        assert_eq!(negative.soft(), 0.0);
    }

    /// Whole from half its softness inside its moved side, where the
    /// rasteriser fills it without asking its distance, and short of it
    /// where it fades.
    #[test]
    fn a_shadow_is_whole_from_half_its_softness_inside() {
        let shadow = square().shadow(Point::new(6.0, 3.0), 4.0, black());
        // Half a pixel deeper than the 2 where it is whole.
        assert_eq!(shadow.inside(8.5, 0.5), Some([8.5, 13.5]));
        assert_eq!(shadow.inside(4.0, 0.5), None);
        let a = row(shadow, 8);
        assert_eq!(a[8..14], [255; 6]);
        assert!(a[7] < 255 && a[14] < 255, "{a:?}");
        let ring = Rect {
            color: black(),
            ..square()
        }
        .outline(2.0, white())
        .shadow(Point::new(6.0, 3.0), 4.0, black());
        // The square's middle, 2.5 in from the band's inner sides at 1 and
        // 9, moved by 6.
        assert_eq!(ring.hole(8.5, 0.5), Some([9.5, 12.5]));
    }

    /// Its window moved with it, so that its stretches and bounds, the
    /// shape's moved, hold.
    #[test]
    fn a_clipped_shape_casts_the_shadow_of_what_shows() {
        let cut = Window::new([Point::new(0.0, 0.0), Point::new(5.0, 10.0)]);
        let shadow = square()
            .clip(cut)
            .shadow(Point::new(6.0, 3.0), 4.0, black());
        let moved = [Point::new(6.0, 3.0), Point::new(11.0, 13.0)];
        assert_eq!(shadow.window().map(|w| w.rect), Some(moved));
        // The left half's shadow, cut at 6 and 11 rather than fading.
        let a = row(shadow, 8);
        assert_eq!(a[..6], [0; 6]);
        assert_eq!(a[8..11], [255; 3]);
        assert_eq!(a[11..], [0; 19]);
    }

    /// The shader moves and fades a shape once, so the shadow of a shadow
    /// is left to the CPU, and so is the shadow of an outline, which
    /// nothing casts; a clipped shadow is still the GPU's.
    #[test]
    fn the_gpu_draws_a_shadow_but_of_an_outline_or_of_a_shadow() {
        let (offset, black) = (Point::new(2.0, 3.0), black());
        let sdf = square().shadow(offset, 4.0, black).sdf().unwrap();
        assert_eq!((sdf.shift, sdf.soft), (offset, 4.0));
        let ring = square().outline(2.0, white());
        assert!(ring.shadow(offset, 4.0, black).sdf().is_none());
        let twice = square().shadow(offset, 4.0, black);
        assert!(twice.shadow(offset, 4.0, black).sdf().is_none());
        let cut = Window::new([Point::new(0.0, 0.0), Point::new(5.0, 5.0)]);
        assert!(twice.clip(cut).sdf().is_some());
    }
}
