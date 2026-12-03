use crate::shapes::{Shape, Window};

/// 8-bit channels, because that is the precision of the buffers a colour
/// ends up in. Fractional work such as antialiasing coverage happens per
/// pixel in the backends, and animations derive a colour from their own
/// `f32` progress every frame rather than stepping a stored one, so rounding
/// never accumulates.
///
/// Constructors take the opacity as a fraction, because that is how designs
/// and animations express it. They clamp it, since eased animations
/// overshoot both ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

fn opacity(a: f32) -> u8 {
    (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Rgba {
    pub fn from_rgb(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r,
            g,
            b,
            a: opacity(a),
        }
    }

    /// Takes the opacity separately so that a `0xRRGGBB` literal copied from
    /// a design tool is never mistaken for `0xAARRGGBB`.
    pub fn from_hex(hex: u32, a: f32) -> Self {
        let c = |s: u32| ((hex >> s) & 0xff) as u8;
        Self::from_rgb(c(16), c(8), c(0), a)
    }

    /// Replaces the opacity instead of scaling it, so the result does not
    /// depend on the opacity the colour was defined with. To fade a colour
    /// that is already translucent, use [`Rgba::faded`].
    pub fn alpha(mut self, a: f32) -> Self {
        self.a = opacity(a);
        self
    }

    /// Its own opacity scaled by `f`, for a colour that may be translucent
    /// already, such as one the settings give, as it fades in or out.
    ///
    /// # Examples
    ///
    /// ```
    /// use renderer::Rgba;
    ///
    /// let glass = Rgba::from_hex(0x7fa7d9, 0.5);
    /// assert_eq!(glass.faded(0.5).a, 64);
    /// // Where `alpha` would show it as opaque as before.
    /// assert_eq!(glass.alpha(0.5).a, 128);
    /// ```
    pub fn faded(self, f: f32) -> Self {
        self.alpha(self.a as f32 / 255.0 * f)
    }

    /// `t` of the way from `self` to `to`, opacity too, `t` from 0 to 1.
    pub fn mix(self, to: Rgba, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Self {
            r: m(self.r, to.r),
            g: m(self.g, to.g),
            b: m(self.b, to.b),
            a: m(self.a, to.a),
        }
    }
}

/// In logical pixels, so that layout never depends on the output's scale.
/// `f32`, because edges fall between physical pixels, scales can be
/// fractional, and animated positions move by fractions of a pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Back to front. Clear and refill a surface's scene every frame instead of
/// replacing it, so that its allocation is reused.
#[derive(Default)]
pub struct Scene {
    pub shapes: Vec<Box<dyn Shape>>,
    /// The window every shape pushed is clipped to, so that what draws a
    /// part of a surface needs no window of its own.
    window: Option<Window>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.shapes.clear();
        self.window = None;
    }

    /// Invisible shapes are dropped here, once, so that backends never spend
    /// per-pixel work on them and animations can fade a shape to zero, or
    /// past it, without special cases.
    pub fn push(&mut self, shape: impl Shape + 'static) {
        if shape.color().a == 0 {
            return;
        }
        match self.window {
            Some(window) => self.shapes.push(Box::new(shape.clip(window))),
            None => self.shapes.push(Box::new(shape)),
        }
    }

    /// Clips the shapes pushed from now on to `window`, or with `None` to
    /// nothing, and returns the window before, for the caller to put back.
    ///
    /// # Examples
    ///
    /// A part drawn in a window of its own, inside whatever window its
    /// caller set:
    ///
    /// ```
    /// use renderer::{Point, Rect, Rgba, Scene, Shape, Window};
    ///
    /// fn rows(scene: &mut Scene, list: Window) {
    ///     let outer = scene.set_window(None);
    ///     scene.set_window(Some(outer.map_or(list, |o| list.within(o))));
    ///     scene.push(Rect {
    ///         p0: Point::new(0.0, 0.0),
    ///         p1: Point::new(100.0, 400.0),
    ///         color: Rgba::from_hex(0xcdd6f4, 1.0),
    ///     });
    ///     scene.set_window(outer);
    /// }
    ///
    /// let mut scene = Scene::new();
    /// let panel = Window::new([Point::new(0.0, 0.0), Point::new(100.0, 200.0)]);
    /// scene.set_window(Some(panel));
    /// rows(&mut scene, Window::new([Point::new(0.0, 40.0), Point::new(100.0, 300.0)]));
    /// let shown = Window::new([Point::new(0.0, 40.0), Point::new(100.0, 200.0)]);
    /// assert_eq!(scene.shapes[0].window(), Some(shown));
    /// assert_eq!(scene.set_window(None), Some(panel));
    /// ```
    pub fn set_window(&mut self, window: Option<Window>) -> Option<Window> {
        std::mem::replace(&mut self.window, window)
    }

    /// Fades to `share` of their opacity the shapes pushed since
    /// `shapes.len()` gave `from`, so that whatever drew them fades as a
    /// whole without knowing it. Those it fades to nothing go, as
    /// [`Scene::push`] drops them, and a share of 1 or more wraps nothing,
    /// so that what never fades costs nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use renderer::{Circle, Point, Rect, Rgba, Scene, Shape};
    ///
    /// let mut scene = Scene::new();
    /// scene.push(Rect {
    ///     p0: Point::new(0.0, 0.0),
    ///     p1: Point::new(40.0, 20.0),
    ///     color: Rgba::from_hex(0x1e1e2e, 1.0),
    /// });
    /// let from = scene.shapes.len();
    /// scene.push(Circle {
    ///     center: Point::new(10.0, 10.0),
    ///     r: 6.0,
    ///     color: Rgba::from_hex(0xf5c2e7, 1.0),
    /// });
    /// scene.fade(from, 0.5);
    /// let opacities: Vec<u8> = scene.shapes.iter().map(|s| s.color().a).collect();
    /// assert_eq!(opacities, [255, 128]);
    /// ```
    pub fn fade(&mut self, from: usize, share: f32) {
        if share >= 1.0 || from >= self.shapes.len() {
            return;
        }
        let shapes = self.shapes.split_off(from);
        self.shapes.extend(
            (shapes.into_iter())
                .map(|shape| Box::new(shape.faded(share)) as Box<dyn Shape>)
                .filter(|shape| shape.color().a > 0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::fixtures::{circle, orange, square, transparent, white};
    use crate::shapes::{Circle, Rect};

    #[test]
    fn from_hex_reads_rrggbb() {
        assert_eq!(
            Rgba::from_hex(0xff8000, 0.5),
            Rgba::from_rgb(255, 128, 0, 0.5)
        );
    }

    #[test]
    fn from_hex_cannot_set_the_opacity() {
        assert_eq!(Rgba::from_hex(0x80ff8000, 1.0), orange());
    }

    #[test]
    fn alpha_replaces_the_opacity_and_keeps_the_colour() {
        let c = Rgba::from_hex(0xff8000, 0.2).alpha(0.5);
        assert_eq!(c, Rgba::from_rgb(255, 128, 0, 0.5));
    }

    #[test]
    fn a_translucent_colour_keeps_its_own_opacity_as_it_fades() {
        let c = Rgba::from_hex(0x7fa7d9, 0.5);
        assert_eq!(c.faded(0.5).a, Rgba::from_hex(0, 0.25).a);
        assert_eq!(c.faded(0.5).r, c.r);
    }

    #[test]
    fn mixing_runs_from_one_colour_to_the_other_opacity_too() {
        let (a, b) = (
            Rgba::from_rgb(0, 100, 200, 0.0),
            Rgba::from_rgb(200, 100, 0, 1.0),
        );
        assert_eq!(a.mix(b, 0.0), a);
        assert_eq!(a.mix(b, 1.0), b);
        assert_eq!(
            a.mix(b, 0.5),
            Rgba {
                r: 100,
                g: 100,
                b: 100,
                a: 128
            }
        );
        assert_eq!(a.mix(b, 1.5), b, "eased animations overshoot");
    }

    #[test]
    fn opacity_rounds_to_the_nearest_byte() {
        assert_eq!(white().a, 255);
        assert_eq!(transparent().a, 0);
        // 127.5 rounds up, so half opacity sits a hair above half.
        assert_eq!(white().alpha(0.5).a, 128);
    }

    #[test]
    fn opacity_outside_zero_to_one_is_clamped() {
        // Animations with easing overshoot both ends.
        assert_eq!(white().alpha(1.25).a, 255);
        assert_eq!(white().alpha(-0.25).a, 0);
        assert_eq!(Rgba::from_rgb(1, 2, 3, 2.0), Rgba::from_rgb(1, 2, 3, 1.0));
    }

    #[test]
    fn a_scene_keeps_shapes_of_any_kind_in_push_order() {
        let mut s = Scene::new();
        s.push(square());
        s.push(circle());
        s.push(square().outline(2.0, white()));
        let corners: Vec<Point> = s.shapes.iter().map(|shape| shape.bounds()[0]).collect();
        assert_eq!(
            corners,
            [
                Point::new(0.0, 0.0),
                Point::new(2.0, 2.0),
                Point::new(-1.0, -1.0)
            ]
        );
    }

    #[test]
    fn a_scene_drops_what_cannot_be_seen() {
        let mut s = Scene::new();
        s.push(Rect {
            color: transparent(),
            ..square()
        });
        // A fade that overshoots below zero.
        s.push(Circle {
            color: orange().alpha(-0.25),
            ..circle()
        });
        s.push(square().outline(2.0, transparent()));
        assert!(s.shapes.is_empty());
    }

    #[test]
    fn a_scene_clips_what_is_pushed_while_it_has_a_window() {
        let mut s = Scene::new();
        let window = Window::new([Point::new(1.0, 1.0), Point::new(5.0, 5.0)]);
        s.push(square());
        assert_eq!(s.set_window(Some(window)), None);
        s.push(square());
        assert_eq!(s.set_window(None), Some(window));
        s.push(square());
        let windows: Vec<_> = s.shapes.iter().map(|shape| shape.window()).collect();
        assert_eq!(windows, [None, Some(window), None]);
    }

    #[test]
    fn fading_from_a_point_leaves_what_came_before() {
        let mut s = Scene::new();
        s.push(square());
        let from = s.shapes.len();
        s.push(circle());
        s.push(square().outline(2.0, white()));
        s.fade(from, 0.5);
        let alphas: Vec<u8> = s.shapes.iter().map(|shape| shape.color().a).collect();
        assert_eq!(alphas, [255, 128, 128]);
        let corners: Vec<Point> = s.shapes.iter().map(|shape| shape.bounds()[0]).collect();
        assert_eq!(
            corners,
            [
                Point::new(0.0, 0.0),
                Point::new(2.0, 2.0),
                Point::new(-1.0, -1.0)
            ]
        );
    }

    /// The boxes the shapes were pushed in, which a wrapper would replace.
    #[test]
    fn a_share_of_1_wraps_nothing() {
        let mut s = Scene::new();
        s.push(square());
        s.push(circle());
        let boxes = |s: &Scene| -> Vec<*const ()> {
            (s.shapes.iter())
                .map(|shape| (&**shape as *const dyn Shape).cast())
                .collect()
        };
        let pushed = boxes(&s);
        s.fade(0, 1.0);
        assert_eq!(boxes(&s), pushed);
        s.fade(0, 0.5);
        assert_ne!(boxes(&s), pushed);
    }

    #[test]
    fn what_fades_to_nothing_goes() {
        let mut s = Scene::new();
        s.push(square());
        s.push(circle());
        s.fade(1, 0.001);
        assert_eq!(s.shapes.len(), 1);
        s.fade(0, 0.0);
        assert!(s.shapes.is_empty());
    }

    #[test]
    fn clearing_a_scene_keeps_its_allocation() {
        let mut s = Scene::new();
        s.push(square());
        s.push(circle());
        let capacity = s.shapes.capacity();
        s.clear();
        assert!(s.shapes.is_empty());
        assert_eq!(s.shapes.capacity(), capacity);
    }
}
