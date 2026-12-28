use super::{Coverage, Sdf, Shape, stretch};
use crate::scene::{Point, Rgba};

/// The box a shape shows in, each of its edges, from the left round to the
/// bottom, fading in over a length of its own in logical pixels. Where
/// rows scroll under a fixed header, or tabs run past the end of their
/// strip, a fade says that there is more beyond. An edge without one is
/// cut as a shape's own edges are, across one physical pixel centred on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub rect: [Point; 2],
    pub fade: [f32; 4],
}

impl Window {
    pub fn new(rect: [Point; 2]) -> Self {
        Self {
            rect,
            fade: [0.0; 4],
        }
    }

    /// From 0 to 1, the share of a shape's coverage at `p` that shows, on
    /// an output at `scale`. `window_coverage` in `shape.frag` and
    /// `text.frag` is the same function, and the copies change together.
    pub fn coverage(&self, p: Point, scale: f32) -> f32 {
        let [p0, p1] = self.rect;
        let [left, top, right, bottom] = self.fade;
        edge(p.x - p0.x, left, scale)
            * edge(p.y - p0.y, top, scale)
            * edge(p1.x - p.x, right, scale)
            * edge(p1.y - p.y, bottom, scale)
    }

    /// The stretch of the row at `y` that shows whole, at least `depth` in
    /// from the edges without a fade, as [`Shape::inside`] has it.
    pub fn whole(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let [p0, p1] = self.rect;
        let [left, top, right, bottom] = self.fade.map(|f| f.max(depth));
        if y < p0.y + top || y > p1.y - bottom {
            return None;
        }
        stretch(p0.x + left, p1.x - right)
    }

    /// What shows through both: on each side the inner of the two edges,
    /// with its own fade.
    pub fn within(self, other: Window) -> Window {
        let ([a0, a1], [b0, b1]) = (self.rect, other.rect);
        let ([fl, ft, fr, fb], [gl, gt, gr, gb]) = (self.fade, other.fade);
        let (left, fade_left) = if a0.x >= b0.x { (a0.x, fl) } else { (b0.x, gl) };
        let (top, fade_top) = if a0.y >= b0.y { (a0.y, ft) } else { (b0.y, gt) };
        let (right, fade_right) = if a1.x <= b1.x { (a1.x, fr) } else { (b1.x, gr) };
        let (bottom, fade_bottom) = if a1.y <= b1.y { (a1.y, fb) } else { (b1.y, gb) };
        Window {
            rect: [Point::new(left, top), Point::new(right, bottom)],
            fade: [fade_left, fade_top, fade_right, fade_bottom],
        }
    }
}

/// From 0 at the edge to 1 at `fade` in, eased so that the fade has no
/// visible start or end; without a fade, the antialiased cut.
fn edge(d: f32, fade: f32, scale: f32) -> f32 {
    if fade > 0.0 {
        let t = (d / fade).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        (0.5 + d * scale).clamp(0.0, 1.0)
    }
}

/// A shape that shows only in a [`Window`]. Its distance stays the shape's
/// own, and the backends apply the window over it, so that any shape can be
/// clipped, text too, which has no distance to cut, and an outline of a
/// clipped shape follows the shape rather than the cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip<S> {
    shape: S,
    window: Window,
}

impl<S> Clip<S> {
    pub(super) fn new(shape: S, window: Window) -> Self {
        Self { shape, window }
    }
}

impl<S: Shape> Clip<S> {
    /// This window within the shape's own, if it is clipped already.
    fn shown(&self) -> Window {
        self.shape
            .window()
            .map_or(self.window, |inner| self.window.within(inner))
    }
}

impl<S: Shape> Shape for Clip<S> {
    /// Inverted where the shape lies wholly outside the window, which the
    /// backends take as nothing to draw.
    fn bounds(&self) -> [Point; 2] {
        let [p0, p1] = self.shape.bounds();
        let [w0, w1] = self.shown().rect;
        [
            Point::new(p0.x.max(w0.x), p0.y.max(w0.y)),
            Point::new(p1.x.min(w1.x), p1.y.min(w1.y)),
        ]
    }

    fn color(&self) -> Rgba {
        self.shape.color()
    }

    fn gradient(&self) -> Option<super::Gradient> {
        self.shape.gradient()
    }

    fn distance(&self, p: Point) -> f32 {
        self.shape.distance(p)
    }

    /// Only where the window shows the shape whole, since the rasteriser
    /// fills a solid stretch without asking the window.
    fn inside(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let [a, b] = self.shape.inside(y, depth)?;
        let [c, d] = self.shown().whole(y, depth)?;
        stretch(a.max(c), b.min(d))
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

    fn pixels(&self) -> Option<super::Pixels<'_>> {
        self.shape.pixels()
    }

    fn window(&self) -> Option<Window> {
        Some(self.shown())
    }

    fn clears(&self) -> bool {
        self.shape.clears()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu;
    use crate::shapes::fixtures::{rect, square, white};

    fn window(x0: f32, y0: f32, x1: f32, y1: f32) -> Window {
        Window::new([Point::new(x0, y0), Point::new(x1, y1)])
    }

    fn alpha(shape: impl Shape + 'static, (w, h): (usize, usize), scale: f32) -> Vec<u8> {
        let shapes: Vec<Box<dyn Shape>> = vec![Box::new(shape)];
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, scale, &shapes);
        px.as_chunks::<4>().0.iter().map(|p| p[3]).collect()
    }

    #[test]
    fn a_clipped_shape_shows_only_in_its_window() {
        let clipped = rect(0.0, 0.0, 10.0, 10.0, white()).clip(window(2.0, 3.0, 6.0, 8.0));
        let a = alpha(clipped, (10, 10), 1.0);
        for y in 0..10 {
            for x in 0..10 {
                let inside = (2..6).contains(&x) && (3..8).contains(&y);
                assert_eq!(a[y * 10 + x], if inside { 255 } else { 0 }, "({x}, {y})");
            }
        }
    }

    #[test]
    fn a_hard_edge_through_a_pixel_cuts_it_in_half_as_a_shape_s_edge_does() {
        let clipped = rect(0.0, 0.0, 10.0, 10.0, white()).clip(window(2.5, 0.0, 10.0, 10.0));
        assert_eq!(alpha(clipped, (10, 10), 1.0)[5 * 10 + 2], 128);
    }

    #[test]
    fn a_fade_eases_in_from_its_edge() {
        let w = Window {
            fade: [0.0, 8.0, 0.0, 0.0],
            ..window(0.0, 0.0, 10.0, 20.0)
        };
        let at = |y: f32| w.coverage(Point::new(5.0, y), 1.0);
        assert_eq!(at(0.0), 0.0);
        assert!((at(4.0) - 0.5).abs() < 1e-6);
        assert!(at(1.0) < 0.1 && at(7.0) > 0.9);
        assert_eq!(at(8.0), 1.0);
        assert_eq!(at(19.0), 1.0);
    }

    #[test]
    fn a_shape_wholly_outside_its_window_draws_nothing() {
        let clipped = square().clip(window(20.0, 20.0, 30.0, 30.0));
        assert!(alpha(clipped, (12, 12), 1.0).iter().all(|&a| a == 0));
    }

    #[test]
    fn windows_of_windows_show_what_both_show_with_the_inner_edges_fades() {
        let outer = Window {
            fade: [1.0, 2.0, 3.0, 4.0],
            ..window(0.0, 0.0, 10.0, 10.0)
        };
        let inner = Window {
            fade: [5.0, 6.0, 7.0, 8.0],
            ..window(2.0, -1.0, 8.0, 12.0)
        };
        let both = square().clip(inner).clip(outer).window().unwrap();
        assert_eq!(
            both,
            Window {
                rect: [Point::new(2.0, 0.0), Point::new(8.0, 10.0)],
                fade: [5.0, 2.0, 7.0, 4.0],
            }
        );
    }
}
