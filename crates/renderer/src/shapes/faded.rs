use super::{Coverage, Gradient, Pixels, Sdf, Shape, Window};
use crate::scene::{Point, Rgba};

/// A shape at a share of its own opacity, so that whatever drew it, in
/// whatever colours, fades as a whole: a widget's own colours, text, and
/// icons, which carry their opacity in their pixels rather than in their
/// colour. Each shape fades on its own, so where two shapes of a group
/// overlap, the lower one shows through the upper as the group fades.
#[derive(Clone, Debug, PartialEq)]
pub struct Faded<S> {
    shape: S,
    share: f32,
}

impl<S> Faded<S> {
    pub(super) fn new(shape: S, share: f32) -> Self {
        Self { shape, share }
    }
}

impl<S: Shape> Shape for Faded<S> {
    fn bounds(&self) -> [Point; 2] {
        self.shape.bounds()
    }

    fn color(&self) -> Rgba {
        self.shape.color().faded(self.share)
    }

    fn gradient(&self) -> Option<Gradient> {
        let gradient = self.shape.gradient()?;
        Some(Gradient {
            to: gradient.to.faded(self.share),
            ..gradient
        })
    }

    fn distance(&self, p: Point) -> f32 {
        self.shape.distance(p)
    }

    fn inside(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        self.shape.inside(y, depth)
    }

    fn hole(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        self.shape.hole(y, depth)
    }

    fn soft(&self) -> f32 {
        self.shape.soft()
    }

    fn sdf(&self) -> Option<Sdf> {
        self.shape.sdf()
    }

    fn coverage(&self) -> Option<Coverage<'_>> {
        self.shape.coverage()
    }

    fn pixels(&self) -> Option<Pixels<'_>> {
        let pixels = self.shape.pixels()?;
        Some(Pixels {
            opacity: pixels.opacity * self.share.clamp(0.0, 1.0),
            ..pixels
        })
    }

    fn window(&self) -> Option<Window> {
        self.shape.window()
    }

    fn clears(&self) -> bool {
        self.shape.clears()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu;
    use crate::shapes::fixtures::{bitmap, circle, orange, square, text};
    use crate::shapes::{Circle, Rect};

    fn drawn(shape: impl Shape + 'static) -> Vec<u8> {
        let (w, h) = (20, 20);
        let shapes: Vec<Box<dyn Shape>> = vec![Box::new(shape)];
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, 2.0, &shapes);
        px
    }

    #[test]
    fn a_faded_shape_is_its_shape_at_a_share_of_its_opacity() {
        let half = Circle {
            color: orange().faded(0.5),
            ..circle()
        };
        assert_eq!(drawn(circle().faded(0.5)), drawn(half));
        let mut faint = text();
        faint.color = faint.color.faded(0.3);
        assert_eq!(drawn(text().faded(0.3)), drawn(faint));
    }

    /// Its pixels keep their own colours, which its colour doesn't hold.
    #[test]
    fn a_faded_bitmap_scales_its_opacity() {
        let mut half = bitmap();
        half.opacity = 0.5;
        let faded = bitmap().faded(0.5);
        assert_eq!(faded.pixels().map(|p| p.opacity), Some(0.5));
        assert_eq!(drawn(faded), drawn(half));
    }

    #[test]
    fn a_faded_clip_keeps_its_window() {
        let window = Window::new([Point::new(2.0, 3.0), Point::new(7.0, 8.0)]);
        let faded = square().clip(window).faded(0.5);
        assert_eq!(faded.window(), Some(window));
        let half = Rect {
            color: orange().faded(0.5),
            ..square()
        };
        assert_eq!(drawn(faded), drawn(half.clip(window)));
    }
}
