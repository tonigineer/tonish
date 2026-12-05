use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Pixels, Shape};
use crate::scene::{Point, Rgba};

/// Pixmaps and reels take their ids from one counter, since a pixmap's id
/// and a reel's both key the GPU's one map of textures: with a counter
/// each, a pixmap and a reel could share a key, and a texture.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// Pixels of their own colours, such as an app's icon, drawn once at the
/// size they show at and shared by every frame that shows them. Each has an
/// id of its own, and the GPU keeps its texture, or its reel's, from frame
/// to frame rather than uploading it again.
#[derive(Debug, PartialEq)]
pub struct Pixmap {
    id: u64,
    /// The texture the GPU keeps it in: its own, or its [`Reel`]'s.
    reel: u64,
    size: (usize, usize),
    /// Straight RGBA, in rows from the top.
    rgba: Vec<u8>,
}

/// Pixmaps that show one at a time in one place, as a GIF's frames do,
/// which the GPU keeps in one texture, filled with each as it shows. With
/// a texture for each, its cache would keep up to 256 frames' textures,
/// and keep them, since no frame comes to let them go once the animation
/// has stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reel(u64);

impl Reel {
    // Each reel is a texture of its own, which a `Default` made in passing,
    // as by `..Default::default()`, would hide.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Pixmap {
    /// # Panics
    ///
    /// If `rgba` is not `size.0 * size.1 * 4` bytes long.
    pub fn new(size: (usize, usize), rgba: Vec<u8>) -> Arc<Self> {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        Self::made(id, id, size, rgba)
    }

    /// A pixmap of `reel`, which the GPU fills the reel's texture with.
    ///
    /// # Panics
    ///
    /// If `rgba` is not `size.0 * size.1 * 4` bytes long.
    pub fn in_reel(reel: Reel, size: (usize, usize), rgba: Vec<u8>) -> Arc<Self> {
        Self::made(NEXT.fetch_add(1, Ordering::Relaxed), reel.0, size, rgba)
    }

    fn made(id: u64, reel: u64, size: (usize, usize), rgba: Vec<u8>) -> Arc<Self> {
        assert_eq!(rgba.len(), size.0 * size.1 * 4, "a pixmap's bytes");
        Arc::new(Self {
            id,
            reel,
            size,
            rgba,
        })
    }

    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    /// Straight RGBA, in rows from the top.
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// A [`Pixmap`] on a surface, its first pixel on a whole physical pixel, so
/// that it maps onto the buffer one to one and is never resampled.
///
/// Its distance is only its edge, for what asks: the backends draw its
/// pixels, through [`Shape::pixels`], not its distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Bitmap {
    origin: (i32, i32),
    pixmap: Arc<Pixmap>,
    scale: f32,
    pub opacity: f32,
}

impl Bitmap {
    /// `pixmap`, its top-left corner at `at` on a surface `scale` physical
    /// pixels to the logical, rounded to the nearest physical pixel.
    pub fn new(pixmap: Arc<Pixmap>, at: Point, scale: f32, opacity: f32) -> Self {
        Self {
            origin: ((at.x * scale).round() as i32, (at.y * scale).round() as i32),
            pixmap,
            scale,
            opacity,
        }
    }
}

impl Shape for Bitmap {
    fn bounds(&self) -> [Point; 2] {
        let (x, y) = (self.origin.0 as f32, self.origin.1 as f32);
        let (w, h) = self.pixmap.size;
        [
            Point::new(x / self.scale, y / self.scale),
            Point::new((x + w as f32) / self.scale, (y + h as f32) / self.scale),
        ]
    }

    fn color(&self) -> Rgba {
        Rgba::from_rgb(255, 255, 255, self.opacity)
    }

    fn distance(&self, p: Point) -> f32 {
        let [a, b] = self.bounds();
        let dx = (a.x - p.x).max(p.x - b.x);
        let dy = (a.y - p.y).max(p.y - b.y);
        dx.max(dy)
    }

    fn pixels(&self) -> Option<Pixels<'_>> {
        Some(Pixels {
            id: self.pixmap.id,
            reel: self.pixmap.reel,
            origin: self.origin,
            size: self.pixmap.size,
            rgba: &self.pixmap.rgba,
            opacity: self.opacity,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::cpu;
    use crate::scene::Point;
    use crate::shapes::fixtures::{bitmap, rect, white};
    use crate::shapes::{Shape, Window};

    fn drawn(shapes: Vec<Box<dyn Shape>>) -> Vec<[u8; 4]> {
        let (w, h) = (8, 6);
        let mut px = vec![0u8; w * h * 4];
        cpu::draw(&mut px, w, h, 2.0, &shapes);
        px.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
    }

    #[test]
    fn the_rasteriser_draws_each_pixel_in_its_own_colour() {
        // The fixture starts at physical (2, 2): an opaque red, a half
        // transparent green and a transparent pixel on its first row.
        let px = drawn(vec![Box::new(bitmap())]);
        let at = |x: usize, y: usize| px[y * 8 + x];
        assert_eq!(at(2, 2), [0, 0, 255, 255], "BGRA, premultiplied");
        assert_eq!(at(3, 2), [0, 128, 0, 128]);
        assert_eq!(at(4, 2), [0, 0, 0, 0]);
        assert_eq!(at(0, 0), [0, 0, 0, 0], "outside it");
    }

    #[test]
    fn it_blends_over_what_is_under_it() {
        let under = rect(0.0, 0.0, 4.0, 3.0, white());
        let px = drawn(vec![Box::new(under), Box::new(bitmap())]);
        // Green at 128 of 255 over white, which shows through at 127.
        assert_eq!(px[2 * 8 + 3], [127, 255, 127, 255]);
    }

    #[test]
    fn a_window_cuts_it_as_it_cuts_any_shape() {
        let cut = Window::new([Point::new(0.0, 0.0), Point::new(1.5, 3.0)]);
        let px = drawn(vec![Box::new(bitmap().clip(cut))]);
        assert_eq!(px[2 * 8 + 2], [0, 0, 255, 255], "inside the window");
        assert_eq!(px[3 * 8 + 3], [0, 0, 0, 0], "past its edge at 1.5");
    }
}
