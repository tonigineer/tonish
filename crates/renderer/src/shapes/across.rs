use super::{Coverage, Pixels, Sdf, Shape, Window};
use crate::scene::{Point, Rgba};

/// What a shape painted across two colours runs to: `to` at `p1`, from the
/// shape's own colour at `p0`, both in the scene's pixels. A pixel takes
/// the mix of the two by where it lies between them along the axis from
/// `p0` to `p1`, opacity too, and the colour of the nearer end past either.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    pub to: Rgba,
    pub p0: Point,
    pub p1: Point,
}

impl Gradient {
    /// The colour at `p` of a shape whose own is `from`. `shape.frag` mixes
    /// the same way, and the two change together. Without a length the axis
    /// gives no place along it, and the shape keeps its own colour.
    pub fn at(&self, from: Rgba, p: Point) -> Rgba {
        let (ax, ay) = (self.p1.x - self.p0.x, self.p1.y - self.p0.y);
        let length = ax * ax + ay * ay;
        if length <= 0.0 {
            return from;
        }
        let t = ((p.x - self.p0.x) * ax + (p.y - self.p0.y) * ay) / length;
        from.mix(self.to, t)
    }
}

/// A shape painted across two colours, as [`Gradient`] lays them. Its
/// geometry stays the shape's own, so that a line and its glow, on however
/// many surfaces, can run through one gradient and agree where they meet.
/// Pixels of their own colours, such as an icon's, keep them.
#[derive(Clone, Debug, PartialEq)]
pub struct Across<S> {
    shape: S,
    gradient: Gradient,
}

impl<S> Across<S> {
    pub(super) fn new(shape: S, gradient: Gradient) -> Self {
        Self { shape, gradient }
    }
}

impl<S: Shape> Shape for Across<S> {
    fn bounds(&self) -> [Point; 2] {
        self.shape.bounds()
    }

    fn color(&self) -> Rgba {
        self.shape.color()
    }

    fn gradient(&self) -> Option<Gradient> {
        Some(self.gradient)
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
        self.shape.pixels()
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
    use crate::scene::Scene;
    use crate::shapes::fixtures::{orange, rect, square, transparent, white};

    fn blue() -> Rgba {
        Rgba::from_hex(0x0040ff, 1.0)
    }

    /// From orange at the centre of the fifth pixel across to `to` at the
    /// centre of the fifteenth, over a rectangle that fills a buffer 20 by
    /// 10.
    fn band(to: Rgba) -> Across<crate::shapes::Rect> {
        rect(0.0, 0.0, 20.0, 10.0, orange()).across(to, Point::new(4.5, 2.0), Point::new(14.5, 2.0))
    }

    /// Row `y` of a buffer 20 by 10 at scale 1, each pixel as the
    /// rasteriser leaves it, premultiplied and blue first.
    fn row(shape: impl Shape + 'static, y: usize) -> Vec<[u8; 4]> {
        let (w, h) = (20, 10);
        let shapes: Vec<Box<dyn Shape>> = vec![Box::new(shape)];
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, 1.0, &shapes);
        px.as_chunks::<4>().0[y * w..][..w].to_vec()
    }

    /// Past either end it stays the nearer end's colour, and a place off
    /// the axis takes the colour of the place on it straight across.
    #[test]
    fn a_shape_painted_across_is_its_colour_at_one_end_and_the_other_at_the_other() {
        let (from, to) = ([0, 128, 255, 255], [255, 64, 0, 255]);
        // The middle row is a solid stretch, and the top one, on the
        // shape's edge, goes pixel by pixel.
        for y in [5, 0] {
            let a = row(band(blue()), y);
            assert_eq!(a[..5], [from; 5], "row {y}");
            assert_eq!(a[14..], [to; 6], "row {y}");
            assert!(a[5..14].iter().all(|p| *p != from && *p != to), "{a:?}");
        }
        let g = band(blue()).gradient().unwrap();
        assert_eq!(g.at(orange(), Point::new(4.5, 90.0)), orange());
        assert_eq!(g.at(orange(), Point::new(14.5, -90.0)), blue());
        assert_eq!(g.at(orange(), Point::new(-50.0, 2.0)), orange());
        assert_eq!(g.at(orange(), Point::new(50.0, 2.0)), blue());
    }

    #[test]
    fn halfway_along_it_is_both_colours_mixed_opacity_too() {
        let gone = blue().alpha(0.0);
        let g = band(gone).gradient().unwrap();
        let mixed = g.at(orange(), Point::new(9.5, 5.0));
        assert_eq!(mixed, Rgba::from_rgb(128, 96, 128, 0.5));
        for y in [5, 0] {
            let plain = row(rect(0.0, 0.0, 20.0, 10.0, mixed), y);
            let a = row(band(gone), y);
            assert_eq!(a[9], plain[9], "row {y}");
            assert_eq!(a[9][3], 128, "row {y}");
            // Fading from whole to nothing along it.
            assert!(a.windows(2).all(|p| p[0][3] >= p[1][3]), "{a:?}");
            assert_eq!((a[4][3], a[14][3]), (255, 0), "row {y}");
        }
    }

    #[test]
    fn an_axis_without_a_length_leaves_the_shape_its_own_colour() {
        let at = Point::new(7.0, 3.0);
        let still = rect(0.0, 0.0, 20.0, 10.0, orange()).across(blue(), at, at);
        assert_eq!(row(still, 5), row(rect(0.0, 0.0, 20.0, 10.0, orange()), 5));
    }

    /// What keeps the shape's colour keeps its gradient, at its own share
    /// of opacity where it fades, and what draws in a colour of its own
    /// has none.
    #[test]
    fn a_wrapper_passes_on_the_gradient_of_the_shape_it_wraps() {
        let (p0, p1) = (Point::new(1.0, 2.0), Point::new(8.0, 9.0));
        let across = || square().across(blue(), p0, p1);
        let g = Gradient { to: blue(), p0, p1 };
        assert_eq!(across().gradient(), Some(g));
        assert_eq!(square().gradient(), None);
        let window = Window::new([Point::new(2.0, 2.0), Point::new(6.0, 6.0)]);
        assert_eq!(across().clip(window).gradient(), Some(g));
        let boxed: Box<dyn Shape> = Box::new(across());
        assert_eq!(boxed.gradient(), Some(g));
        let faded = Gradient {
            to: blue().faded(0.25),
            ..g
        };
        assert_eq!(across().faded(0.25).gradient(), Some(faded));
        assert_eq!(across().outline(2.0, white()).gradient(), None);
        let shadow = across().shadow(Point::default(), 2.0, white());
        assert_eq!(shadow.gradient(), None);
        // Its geometry is the shape's own, whatever that is.
        let soft = square().shadow(Point::default(), 2.0, white());
        let wrapped = soft.across(blue(), p0, p1);
        assert_eq!(wrapped.soft(), 2.0);
        assert_eq!(wrapped.bounds(), soft.bounds());
        assert_eq!(wrapped.sdf(), soft.sdf());
    }

    #[test]
    fn a_scene_keeps_a_shape_while_either_of_its_colours_shows() {
        let (p0, p1) = (Point::new(0.0, 0.0), Point::new(10.0, 0.0));
        let clear = || rect(0.0, 0.0, 10.0, 10.0, transparent());
        let mut scene = Scene::new();
        scene.push(clear());
        scene.push(clear().across(transparent(), p0, p1));
        assert!(scene.shapes.is_empty());
        scene.push(clear().across(blue(), p0, p1));
        assert_eq!(scene.shapes.len(), 1);
        // Faded, the one whose other colour shows stays, and goes once
        // that colour fades to nothing.
        scene.fade(0, 0.5);
        assert_eq!(scene.shapes.len(), 1);
        scene.fade(0, 0.0);
        assert!(scene.shapes.is_empty());
    }
}
