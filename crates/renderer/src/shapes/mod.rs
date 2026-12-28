//! Shapes are signed distances to their own edge rather than pixels or
//! paths. That one quantity gives antialiasing, outlines and independence
//! from the output scale, and it is what the GPU's fragment shader evaluates,
//! so both backends rasterise the same [`Scene`](crate::Scene) the same way.
//!
//! One file per shape, so that a shape's maths and the tests of that maths
//! stay together. The tests that every shape has to pass are in this file.

mod across;
mod arc;
mod bitmap;
mod circle;
mod clip;
mod cutout;
mod faded;
mod fillet;
#[cfg(test)]
pub(crate) mod fixtures;
mod liquid;
mod outline;
mod rect;
mod rim;
mod rounded;
mod sdf;
mod shadow;
mod slice;
mod streak;
mod text;

pub use across::{Across, Gradient};
pub use arc::Arc;
pub use bitmap::{Bitmap, Pixmap, Reel};
pub use circle::Circle;
pub use clip::{Clip, Window};
pub use cutout::Cutout;
pub use faded::Faded;
pub use fillet::Fillet;
pub use liquid::Liquid;
pub use outline::Outline;
pub use rect::Rect;
pub use rim::{Joined, Rim};
pub use rounded::RoundedRect;
pub(crate) use sdf::coverage;
pub use sdf::{Bulge, Form, Give, Melt, Meniscus, Sdf, Sweep, Wave};
pub use shadow::Shadow;
pub use slice::Slice;
pub use streak::Streak;
pub use text::Text;

use crate::scene::{Point, Rgba};

/// Backends only ever call these methods, so a new kind of shape needs no
/// backend changes. `Send`, because the engine hands each scene to the
/// GPU's thread.
///
/// # Examples
///
/// A box, a colour and a distance are enough to draw. Until the shape has
/// [`Shape::inside`], the CPU rasteriser asks for the distance at every
/// pixel in its box, and until it has [`Shape::sdf`], every frame with it is
/// drawn on the CPU:
///
/// ```
/// use renderer::snapshot::Picture;
/// use renderer::{Point, Rgba, Scene, Shape};
///
/// /// Across `width`, from `top` to `bottom`.
/// struct Band {
///     top: f32,
///     bottom: f32,
///     width: f32,
///     color: Rgba,
/// }
///
/// impl Shape for Band {
///     fn bounds(&self) -> [Point; 2] {
///         [Point::new(0.0, self.top), Point::new(self.width, self.bottom)]
///     }
///
///     fn color(&self) -> Rgba {
///         self.color
///     }
///
///     fn distance(&self, p: Point) -> f32 {
///         (self.top - p.y).max(p.y - self.bottom)
///     }
/// }
///
/// let mut scene = Scene::new();
/// let white = Rgba::from_hex(0xffffff, 1.0);
/// scene.push(Band { top: 1.0, bottom: 2.0, width: 4.0, color: white });
/// let picture = Picture::paint((4.0, 4.0), 1.0, &scene.shapes);
/// let alpha = |y: usize| picture.px[y * 4 * 4 + 3];
/// assert_eq!([alpha(0), alpha(1), alpha(2)], [0, 255, 0]);
/// ```
pub trait Shape: Send {
    /// Backends skip every pixel outside these corners, so the box may be
    /// larger than the shape, which only costs time, but never smaller,
    /// which clips it.
    fn bounds(&self) -> [Point; 2];

    /// Kept apart from the geometry so that wrappers such as [`Outline`] can
    /// draw a shape's geometry in a colour of their own.
    fn color(&self) -> Rgba;

    /// The second colour of a shape painted across two, and where each
    /// lies, as [`Across`] gives it: both backends then mix `color` and its
    /// `to` at every pixel. A wrapper that keeps the shape's own colour, as
    /// [`Clip`] and [`Faded`] do, has to pass it on, and one that draws in a
    /// colour of its own, as [`Outline`] and [`Shadow`] do, must not.
    fn gradient(&self) -> Option<Gradient> {
        None
    }

    /// Negative inside, positive outside. It has to be the true Euclidean
    /// distance near the edge: antialiasing and [`Outline`] rely on it, and
    /// an approximation makes edges and outlines uneven in width. It runs
    /// for every pixel along a shape's edges, and for every pixel of a shape
    /// without [`Shape::inside`], so keep it cheap.
    fn distance(&self, p: Point) -> f32;

    /// The stretch of the row at height `y` that lies at least `depth`
    /// inside the shape, as the `x` of its two ends. The CPU rasteriser fills
    /// it with the colour directly instead of asking [`Shape::distance`]
    /// pixel by pixel, which is what makes large shapes cheap. It may be
    /// shorter than the true stretch, which only costs time, but never
    /// longer, which would paint over antialiased edges. `None` sends the
    /// whole row through `distance`, so a new shape draws correctly before
    /// it implements this.
    fn inside(&self, _y: f32, _depth: f32) -> Option<[f32; 2]> {
        None
    }

    /// The stretch of the row at height `y` that lies at least `depth`
    /// outside the shape, although within its bounds, such as the middle of
    /// an [`Outline`]. The CPU rasteriser skips it. Shorter is allowed and
    /// longer is not, as with [`Shape::inside`].
    fn hole(&self, _y: f32, _depth: f32) -> Option<[f32; 2]> {
        None
    }

    /// The width of the fade across its edge, in the scene's pixels, which
    /// both backends draw as a smoothstep, half at the edge, rather than
    /// across one physical pixel, as a [`Shadow`] fades. 0 for the usual
    /// edge. A wrapper has to pass on that of the shape it wraps, as it does
    /// its window.
    fn soft(&self) -> f32 {
        0.0
    }

    /// The shape in the one form the GPU's shader knows, because a shader
    /// cannot call [`Shape::distance`]. Its [`Sdf::distance`] has to match
    /// `distance`, which the every-shape tests check. `None` makes the GPU
    /// hand any frame with this shape to the CPU rasteriser, so a new shape
    /// draws correctly before it has this.
    fn sdf(&self) -> Option<Sdf> {
        None
    }

    /// A shape that is already pixels, such as text, which no distance
    /// function describes, as the coverage of each physical pixel, which
    /// the GPU draws as it is. `distance` has to give the rasteriser the
    /// same coverage.
    fn coverage(&self) -> Option<Coverage<'_>> {
        None
    }

    /// A shape that is pixels of their own colours, such as an icon, which
    /// both backends draw one to one rather than by its distance. A wrapper
    /// has to pass on the pixels of the shape it wraps, as it does its
    /// coverage.
    fn pixels(&self) -> Option<Pixels<'_>> {
        None
    }

    /// The box the shape shows in, which the backends apply over its
    /// coverage, a [`Clip`]'s, or that of the shape a wrapper draws. A
    /// wrapper has to pass on the window of the shape it wraps.
    fn window(&self) -> Option<Window> {
        None
    }

    /// Whether it takes away what lies under it rather than painting over
    /// it, as a [`Cutout`] does: both backends multiply every channel of
    /// the pixels under it by one less its alpha there, its coverage times
    /// its opacity, so that what lies under the surface shows through. A
    /// wrapper that keeps the shape's own colour, as [`Clip`] and [`Faded`]
    /// do, has to pass it on.
    fn clears(&self) -> bool {
        false
    }

    /// Wrapping a shape, as [`Shape::outline`] does, so that every shape,
    /// text too, can be cut to a box.
    fn clip(self, window: Window) -> Clip<Self>
    where
        Self: Sized,
    {
        Clip::new(self, window)
    }

    /// Wrapping a shape, rather than giving every shape a stroke of its own,
    /// gives every current and future shape an outline at no cost.
    /// `Self: Sized` keeps the trait usable as `dyn Shape`.
    fn outline(self, width: f32, color: Rgba) -> Outline<Self>
    where
        Self: Sized,
    {
        Outline::new(self, width, color)
    }

    /// Wrapping a shape, as [`Shape::outline`] does, so that what draws in
    /// colours of its own, and icons, which keep their opacity in their
    /// pixels, fade alike, to `share` of their opacity, from 0 to 1.
    fn faded(self, share: f32) -> Faded<Self>
    where
        Self: Sized,
    {
        Faded::new(self, share)
    }

    /// Wrapping a shape, as [`Shape::outline`] does, so that every shape
    /// that has a distance casts a shadow: moved by `offset`, fading out
    /// across `softness`, in the scene's pixels, in `color`.
    fn shadow(self, offset: Point, softness: f32, color: Rgba) -> Shadow<Self>
    where
        Self: Sized,
    {
        Shadow::new(self, offset, softness, color)
    }

    /// Wrapping a shape, as [`Shape::outline`] does, so that every shape
    /// can be painted across two colours: its own at `p0` and `to` at `p1`,
    /// in the scene's pixels, as [`Gradient`] mixes them between.
    fn across(self, to: Rgba, p0: Point, p1: Point) -> Across<Self>
    where
        Self: Sized,
    {
        Across::new(self, Gradient { to, p0, p1 })
    }
}

/// So that a shape in a [`Scene`](crate::Scene), of whatever kind, can be
/// wrapped again, as [`Scene::fade`](crate::Scene::fade) wraps it.
impl Shape for Box<dyn Shape> {
    fn bounds(&self) -> [Point; 2] {
        (**self).bounds()
    }

    fn color(&self) -> Rgba {
        (**self).color()
    }

    fn gradient(&self) -> Option<Gradient> {
        (**self).gradient()
    }

    fn distance(&self, p: Point) -> f32 {
        (**self).distance(p)
    }

    fn inside(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        (**self).inside(y, depth)
    }

    fn hole(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        (**self).hole(y, depth)
    }

    fn soft(&self) -> f32 {
        (**self).soft()
    }

    fn sdf(&self) -> Option<Sdf> {
        (**self).sdf()
    }

    fn coverage(&self) -> Option<Coverage<'_>> {
        (**self).coverage()
    }

    fn pixels(&self) -> Option<Pixels<'_>> {
        (**self).pixels()
    }

    fn window(&self) -> Option<Window> {
        (**self).window()
    }

    fn clears(&self) -> bool {
        (**self).clears()
    }
}

/// What [`Shape::coverage`] gives: from 0 to 255 for each physical pixel,
/// in rows from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coverage<'a> {
    /// The physical pixel the first one is.
    pub origin: (i32, i32),
    pub size: (usize, usize),
    pub data: &'a [u8],
}

/// What [`Shape::pixels`] gives: straight RGBA for each physical pixel, in
/// rows from the top, at an opacity over them all, the id of the
/// [`Pixmap`] they are, and that of the texture the GPU keeps them in, the
/// pixmap's own or its [`Reel`]'s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pixels<'a> {
    pub id: u64,
    pub reel: u64,
    pub origin: (i32, i32),
    pub size: (usize, usize),
    pub rgba: &'a [u8],
    pub opacity: f32,
}

/// Shapes keep a box as its corners, which is how callers place it, while
/// the distance to a box takes its centre and half size.
fn center_half([p0, p1]: [Point; 2]) -> (Point, Point) {
    (
        Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0),
        Point::new((p1.x - p0.x) / 2.0, (p1.y - p0.y) / 2.0),
    )
}

fn stretch(a: f32, b: f32) -> Option<[f32; 2]> {
    (a <= b).then_some([a, b])
}

/// A row takes a single stretch, so of two that lie apart the longer
/// spares the most pixels the trip through `distance`.
fn longer(a: Option<[f32; 2]>, b: Option<[f32; 2]>) -> Option<[f32; 2]> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if a[1] - a[0] >= b[1] - b[0] { a } else { b }),
        (a, b) => a.or(b),
    }
}

/// The stretches of two parts of a shape that takes in both whole: where
/// they overlap, the shape holds the two together.
fn merged(a: Option<[f32; 2]>, b: Option<[f32; 2]>) -> Option<[f32; 2]> {
    match (a, b) {
        (Some([a, b]), Some([e, f])) if a <= f && e <= b => Some([a.min(e), b.max(f)]),
        (s, t) => longer(s, t),
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::{
        arc, bitmap, broken, circle, cutout, fillet, giving, liquid, parted, pulled, rim, rim_line,
        rim_part, rounded, slice, square, streak, text, uneven, waves, white, wide_slice,
    };
    use super::*;

    /// Every shape, including new ones, belongs in this list, which the
    /// tests below hold to the rules that the backends rely on.
    fn every_shape() -> Vec<(&'static str, Box<dyn Shape>)> {
        vec![
            ("square", Box::new(square())),
            ("circle", Box::new(circle())),
            ("outlined square", Box::new(square().outline(3.0, white()))),
            ("outlined circle", Box::new(circle().outline(3.0, white()))),
            (
                "outlined outline",
                Box::new(circle().outline(2.0, white()).outline(1.0, white())),
            ),
            ("rounded", Box::new(rounded())),
            ("uneven", Box::new(uneven())),
            (
                "outlined rounded",
                Box::new(rounded().outline(2.0, white())),
            ),
            ("fillet", Box::new(fillet())),
            ("outlined fillet", Box::new(fillet().outline(1.5, white()))),
            ("liquid", Box::new(liquid())),
            ("outlined liquid", Box::new(liquid().outline(1.5, white()))),
            ("text", Box::new(text())),
            ("bitmap", Box::new(bitmap())),
            ("rim", Box::new(rim())),
            ("rim part", Box::new(rim_part())),
            ("rim line", Box::new(rim_line())),
            ("waves", Box::new(waves())),
            ("pulled", Box::new(pulled())),
            ("parted", Box::new(parted())),
            ("giving", Box::new(giving())),
            ("arc", Box::new(arc())),
            ("broken pill", Box::new(broken())),
            ("slice", Box::new(slice())),
            ("wide slice", Box::new(wide_slice())),
            ("cutout", Box::new(cutout())),
            ("clipped cutout", Box::new(cutout().clip(soft()))),
            ("faded cutout", Box::new(cutout().faded(0.5))),
            ("outlined slice", Box::new(slice().outline(1.0, white()))),
            ("clipped square", Box::new(square().clip(cut()))),
            ("clipped text", Box::new(text().clip(cut()))),
            ("clipped bitmap", Box::new(bitmap().clip(cut()))),
            ("softly clipped rounded", Box::new(rounded().clip(soft()))),
            (
                "outlined clipped circle",
                Box::new(circle().clip(cut()).outline(2.0, white())),
            ),
            (
                "clipped clipped liquid",
                Box::new(liquid().clip(soft()).clip(cut())),
            ),
            ("faded circle", Box::new(circle().faded(0.5))),
            ("faded text", Box::new(text().faded(0.5))),
            ("faded bitmap", Box::new(bitmap().faded(0.5))),
            (
                "faded clipped square",
                Box::new(square().clip(cut()).faded(0.5)),
            ),
            (
                "outlined faded rounded",
                Box::new(rounded().faded(0.5).outline(2.0, white())),
            ),
            ("shadow", Box::new(rounded().shadow(fall(), 4.0, shade()))),
            (
                "sharp shadow",
                Box::new(circle().shadow(fall(), 0.0, shade())),
            ),
            (
                "shadow of a liquid",
                Box::new(liquid().shadow(fall(), 6.0, shade())),
            ),
            (
                "clipped shadow",
                Box::new(uneven().shadow(fall(), 4.0, shade()).clip(cut())),
            ),
            (
                "shadow of an outline",
                Box::new(circle().outline(2.0, white()).shadow(fall(), 3.0, shade())),
            ),
            (
                "faded shadow",
                Box::new(square().shadow(fall(), 2.5, shade()).faded(0.5)),
            ),
            (
                "shadow of a clipped square",
                Box::new(square().clip(cut()).shadow(fall(), 4.0, shade())),
            ),
            (
                "shadow of a softly clipped rounded",
                Box::new(rounded().clip(soft()).shadow(fall(), 2.0, shade())),
            ),
            (
                "square across",
                Box::new(square().across(white(), a0(), a1())),
            ),
            (
                "clipped rounded across",
                Box::new(rounded().across(white(), a0(), a1()).clip(cut())),
            ),
            ("streak", Box::new(streak())),
            ("glow", Box::new(glow())),
            ("glow across", Box::new(glow().across(white(), a0(), a1()))),
            ("soft rim", Box::new(Rim { soft: 3.0, ..rim() })),
            (
                "soft rim line",
                Box::new(Rim {
                    soft: 1.5,
                    ..rim_line()
                }),
            ),
        ]
    }

    /// The ends of the gradients in [`every_shape`], on neither axis.
    fn a0() -> Point {
        Point::new(2.0, 1.0)
    }

    fn a1() -> Point {
        Point::new(9.0, 7.0)
    }

    /// A band that fades out on either side of an edge: a shadow that isn't
    /// moved, outlined as wide as it is soft.
    fn glow() -> impl Shape + 'static {
        rounded()
            .shadow(Point::default(), 4.0, shade())
            .outline(4.0, shade())
    }

    /// How far the shadows in [`every_shape`] fall, across and down.
    fn fall() -> Point {
        Point::new(1.5, 3.0)
    }

    fn shade() -> Rgba {
        Rgba::from_hex(0x000000, 0.4)
    }

    /// A box through the middle of the fixtures, with hard edges.
    fn cut() -> Window {
        Window::new([Point::new(3.0, 2.5), Point::new(14.0, 8.0)])
    }

    /// One that fades in from two of its edges, and is cut at the others.
    fn soft() -> Window {
        Window {
            rect: [Point::new(1.0, -2.0), Point::new(12.5, 9.0)],
            fade: [4.0, 0.0, 2.5, 0.0],
        }
    }

    /// Whether the shape covers `p` and its window shows it: within half
    /// its fade past its edge, for a shape with a soft one.
    fn covers(shape: &dyn Shape, p: Point) -> bool {
        let shown = shape.window().is_none_or(|w| {
            let [w0, w1] = w.rect;
            (w0.x..=w1.x).contains(&p.x) && (w0.y..=w1.y).contains(&p.y)
        });
        shown && shape.distance(p) < shape.soft() / 2.0
    }

    /// Backends skip every pixel outside `bounds`, so a covered point
    /// outside them would be clipped without any other test noticing.
    fn assert_bounds_enclose(name: &str, shape: &dyn Shape) {
        fn around(lo: f32, hi: f32) -> impl Iterator<Item = f32> {
            let n = ((hi - lo + 10.0) * 4.0) as usize;
            (0..=n).map(move |i| lo - 5.0 + i as f32 * 0.25)
        }
        let [p0, p1] = shape.bounds();
        for y in around(p0.y, p1.y) {
            for x in around(p0.x, p1.x) {
                if covers(shape, Point::new(x, y)) {
                    assert!(
                        (p0.x..=p1.x).contains(&x) && (p0.y..=p1.y).contains(&y),
                        "{name}: ({x}, {y}) is covered but outside the bounds {p0:?}..{p1:?}"
                    );
                }
            }
        }
    }

    /// The rasteriser trusts `inside` and `hole` without checking a pixel,
    /// so a stretch that reaches too far would change pixels that only these
    /// tests notice. A soft edge is whole, or gone, only half its fade
    /// further in, or out.
    fn assert_stretches_hold(name: &str, shape: &dyn Shape) {
        let fade = shape.soft() / 2.0;
        let [p0, p1] = shape.bounds();
        let steps = |lo: f32, hi: f32| {
            let n = (((hi - lo) * 8.0) as usize).max(1);
            (0..=n).map(move |i| lo + (hi - lo) * i as f32 / n as f32)
        };
        for depth in [0.25, 0.5, 1.0] {
            // The scale the rasteriser asks at this depth for.
            let scale = (0.5 + 1.0 / 64.0) / depth;
            for y in steps(p0.y - 1.0, p1.y + 1.0) {
                if let Some([a, b]) = shape.inside(y, depth) {
                    for x in steps(a, b) {
                        let p = Point::new(x, y);
                        let d = shape.distance(p);
                        assert!(
                            d <= -depth - fade + 1e-4,
                            "{name}: ({x}, {y}) is {d}, not {depth} + {fade} inside"
                        );
                        let shown = shape.window().map_or(1.0, |w| w.coverage(p, scale));
                        assert_eq!(shown, 1.0, "{name}: ({x}, {y}) is not shown whole");
                    }
                }
                if let Some([a, b]) = shape.hole(y, depth) {
                    for x in steps(a, b) {
                        let d = shape.distance(Point::new(x, y));
                        assert!(
                            d >= depth + fade - 1e-4,
                            "{name}: ({x}, {y}) is {d}, not {depth} + {fade} outside"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn bounds_enclose_every_shape() {
        for (name, shape) in every_shape() {
            assert_bounds_enclose(name, &*shape);
        }
    }

    /// The GPU evaluates `sdf` where the CPU evaluates `distance`, so any
    /// difference between the two is a difference between the backends.
    fn assert_sdf_matches(name: &str, shape: &dyn Shape) {
        let Some(sdf) = shape.sdf() else {
            return;
        };
        let [p0, p1] = shape.bounds();
        for i in 0..=40 {
            for j in 0..=40 {
                let p = Point::new(
                    p0.x - 3.0 + (p1.x - p0.x + 6.0) * i as f32 / 40.0,
                    p0.y - 3.0 + (p1.y - p0.y + 6.0) * j as f32 / 40.0,
                );
                let (gpu, cpu) = (sdf.distance(p), shape.distance(p));
                assert!(
                    (gpu - cpu).abs() < 1e-4,
                    "{name} at {p:?}: {gpu} on the GPU, {cpu}"
                );
            }
        }
    }

    #[test]
    fn stretches_hold_for_every_shape() {
        for (name, shape) in every_shape() {
            assert_stretches_hold(name, &*shape);
        }
    }

    #[test]
    fn sdf_matches_distance_for_every_shape() {
        for (name, shape) in every_shape() {
            assert_sdf_matches(name, &*shape);
        }
    }

    #[test]
    fn the_gpu_draws_every_shape_but_a_rim_and_an_outline_of_an_outline_or_a_slice() {
        assert!(square().sdf().is_some());
        assert!(circle().sdf().is_some());
        assert!(square().outline(3.0, white()).sdf().is_some());
        assert!(circle().outline(3.0, white()).sdf().is_some());
        assert!(rounded().sdf().is_some());
        assert!(uneven().sdf().is_some());
        assert!(rounded().outline(2.0, white()).sdf().is_some());
        assert!(fillet().sdf().is_some());
        assert!(liquid().sdf().is_some());
        assert!(arc().sdf().is_some() && broken().sdf().is_some());
        assert!(slice().sdf().is_some() && wide_slice().sdf().is_some());
        assert!(cutout().sdf().is_some());
        assert!(
            circle()
                .outline(2.0, white())
                .outline(1.0, white())
                .sdf()
                .is_none()
        );
        // Whose sweep the shader would keep with round ends, as an arc's.
        assert!(slice().outline(1.0, white()).sdf().is_none());
        // As its coverage, which no distance function describes.
        assert!(text().sdf().is_none() && text().coverage().is_some());
        // As its pixels, each of its own colour, through a window too.
        assert!(bitmap().sdf().is_none() && bitmap().pixels().is_some());
        assert!(bitmap().clip(cut()).pixels().is_some());
        // Across two colours and as a glow, in the form of what they wrap.
        assert!(square().across(white(), a0(), a1()).sdf().is_some());
        assert!(glow().sdf().is_some());
        // Faded as they are, each in its own form.
        assert!(rounded().faded(0.5).sdf().is_some());
        assert!(text().faded(0.5).coverage().is_some());
        assert!(bitmap().faded(0.5).pixels().is_some());
        // Drawn on surfaces that are drawn once, for which the CPU is the
        // cheaper.
        assert!(rim().sdf().is_none());
    }
}
