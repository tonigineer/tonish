use super::rounded::inside_box;
use super::sdf::rounded_box;
use super::{Sdf, Shape, center_half};
use crate::scene::{Point, Rgba};

/// A rounded box that clears what the scene drew under it, so that what
/// lies under the surface shows through, such as a video on a surface of
/// its own under a card. Its corners and its edge are a
/// [`RoundedRect`](super::RoundedRect)'s. Pushed with
/// [`Scene::cut_out`](crate::Scene::cut_out), which names what shows
/// through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cutout {
    pub p0: Point,
    pub p1: Point,
    /// In the order of [`RoundedRect::radii`](super::RoundedRect::radii).
    pub radii: [f32; 4],
}

impl Shape for Cutout {
    fn bounds(&self) -> [Point; 2] {
        [self.p0, self.p1]
    }

    /// Opaque, as the backends take its opacity for how much of what lies
    /// under it goes: a cutout that fades with its card clears less.
    fn color(&self) -> Rgba {
        Rgba::from_rgb(0, 0, 0, 1.0)
    }

    fn distance(&self, p: Point) -> f32 {
        let (c, h) = center_half([self.p0, self.p1]);
        rounded_box(c, h, self.radii, p)
    }

    fn inside(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        let (c, h) = center_half([self.p0, self.p1]);
        inside_box(c, h, self.radii, y, depth)
    }

    fn sdf(&self) -> Option<Sdf> {
        let (center, half) = center_half([self.p0, self.p1]);
        Some(Sdf {
            center,
            half,
            radii: self.radii,
            ..Sdf::default()
        })
    }

    fn clears(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu;
    use crate::scene::Scene;
    use crate::shapes::fixtures::{circle, cutout, orange, rect, rounded, white};
    use crate::shapes::{Circle, Window};

    const SIZE: (usize, usize) = (32, 22);

    /// The scene on the CPU at a scale of 1, over an orange that fills the
    /// buffer.
    fn drawn(push: impl FnOnce(&mut Scene)) -> Vec<[u8; 4]> {
        let (w, h) = SIZE;
        let mut s = Scene::new();
        s.push(rect(0.0, 0.0, w as f32, h as f32, orange()));
        push(&mut s);
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, 1.0, &s.shapes);
        px.as_chunks::<4>().0.to_vec()
    }

    fn at(px: &[[u8; 4]], (x, y): (usize, usize)) -> [u8; 4] {
        px[y * SIZE.0 + x]
    }

    /// Orange, as BGRA.
    const ORANGE: [u8; 4] = [0, 128, 255, 255];

    #[test]
    fn a_cutout_clears_what_lies_under_it() {
        let px = drawn(|s| s.push(cutout()));
        assert_eq!(at(&px, (15, 10)), [0; 4]);
        assert_eq!(at(&px, (29, 10)), [0; 4]);
        assert_eq!(at(&px, (30, 10)), ORANGE);
        // An edge through the middle of a pixel takes half of every
        // channel, premultiplied as they are.
        let half = Cutout {
            p0: Point::new(2.5, 0.0),
            ..cutout()
        };
        let px = drawn(|s| s.push(half));
        assert_eq!(at(&px, (2, 10)), [0, 64, 128, 128]);
    }

    #[test]
    fn a_cutout_leaves_what_lies_outside_its_corners() {
        let px = drawn(|s| s.push(cutout()));
        // The corner's pixel lies outside the arc of radius 4, and the one
        // beside it on the straight top edge inside.
        assert_eq!(at(&px, (0, 0)), ORANGE);
        assert_eq!(at(&px, (29, 19)), ORANGE);
        assert_eq!(at(&px, (5, 0)), [0; 4]);
    }

    #[test]
    fn a_shape_pushed_after_a_cutout_paints_over_it() {
        let px = drawn(|s| {
            s.push(cutout());
            s.push(Circle {
                color: white(),
                ..circle()
            });
        });
        assert_eq!(at(&px, (10, 10)), [255; 4]);
        assert_eq!(at(&px, (25, 10)), [0; 4]);
    }

    #[test]
    fn a_cutout_clears_through_a_window_and_a_fade() {
        let window = Window::new([Point::new(0.0, 0.0), Point::new(10.0, 10.0)]);
        assert!(cutout().clip(window).clears());
        assert!(cutout().faded(0.5).clears());
        let boxed: Box<dyn Shape> = Box::new(cutout());
        assert!(boxed.clears());
        assert!(!rounded().clears());
        // Faded to 128 of 255, it takes as much of what lies under it.
        let px = drawn(|s| s.push(cutout().faded(0.5)));
        assert_eq!(at(&px, (15, 10)), [0, 64, 127, 127]);
    }
}
