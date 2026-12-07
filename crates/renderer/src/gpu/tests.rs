use super::headless::Headless;
use super::*;
use crate::cpu;
use crate::scene::Scene;
use crate::shapes::Shape;
use crate::shapes::fixtures::{Dice, circle, random_shape, rect, white};

/// A GPU that draws into a framebuffer, with no display.
struct Target {
    headless: Headless,
    gpu: Gpu,
    size: (u32, u32),
}

/// `None` without an EGL that offers Mesa's surfaceless platform. The
/// tests then pass without checking anything, and the desktop tests,
/// which CI runs with Mesa, check the GPU instead. Shaders that don't
/// compile are a failure, not a skip, or a broken shader would pass.
fn target(size: (u32, u32)) -> Option<Target> {
    let Some(headless) = Headless::new().filter(|h| h.framebuffer(size).is_ok()) else {
        eprintln!("skipped: no EGL with Mesa's surfaceless platform");
        return None;
    };
    // SAFETY: `Headless::new` made its context current, and the tests
    // that use it run on this thread only, each in a process of its own.
    let gpu = unsafe { Gpu::new(|name| headless.load(name)) }
        .unwrap_or_else(|e| panic!("the shaders do not compile: {e}"));
    Some(Target {
        headless,
        gpu,
        size,
    })
}

impl Target {
    fn draw(&mut self, scale: f32, shapes: &[Box<dyn Shape>]) -> Result<Vec<u8>, Unsupported> {
        self.draw_at(scale, (0, 0), shapes)
    }

    fn draw_at(
        &mut self,
        scale: f32,
        origin: (i32, i32),
        shapes: &[Box<dyn Shape>],
    ) -> Result<Vec<u8>, Unsupported> {
        let (w, h) = self.size;
        self.gpu.draw_at(w, h, scale, origin, shapes)?;
        Ok(self.read())
    }

    fn show(&mut self, px: &[u8]) -> Vec<u8> {
        let (w, h) = self.size;
        self.gpu.draw_image(w, h, px);
        self.read()
    }

    /// Draws `shapes` on both backends, which may differ by at most 2 per
    /// channel, and returns the largest difference, for the log.
    fn assert_close(&mut self, scale: f32, shapes: &[Box<dyn Shape>]) -> u8 {
        self.assert_close_at(scale, (0, 0), shapes)
    }

    /// As [`Target::assert_close`], with the scene's origin at `origin`.
    fn assert_close_at(&mut self, scale: f32, origin: (i32, i32), shapes: &[Box<dyn Shape>]) -> u8 {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let mut cpu = vec![0u8; w * h * 4];
        cpu::draw_at(&mut cpu, w, h, scale, origin, shapes);
        let gpu = self.draw_at(scale, origin, shapes).unwrap();
        let mut worst = 0;
        for (i, (a, b)) in cpu.iter().zip(&gpu).enumerate() {
            let off = a.abs_diff(*b);
            worst = worst.max(off);
            assert!(
                off <= 2,
                "scale {scale}, origin {origin:?}, pixel ({}, {}), channel {}: \
                 {a} on the CPU, {b} on the GPU",
                i / 4 % w,
                i / 4 / w,
                i % 4
            );
        }
        worst
    }

    /// In `cpu::draw`'s layout, premultiplied BGRA from the top row
    /// down, so that the two compare byte by byte.
    fn read(&self) -> Vec<u8> {
        let (w, h) = self.size;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // SAFETY: the context is current, and the buffer holds w × h
        // RGBA pixels.
        unsafe {
            self.headless.gl.read_pixels(
                0,
                0,
                w as i32,
                h as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut rgba)),
            );
        }
        // OpenGL's rows run bottom to top.
        let row = (w * 4) as usize;
        rgba.chunks_exact(row)
            .rev()
            .flat_map(|r| {
                r.as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| [p[2], p[1], p[0], p[3]])
            })
            .collect()
    }
}

#[test]
fn the_gpu_draws_what_the_cpu_draws() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (w, h) = (64.0, 48.0);
    let mut dice = Dice(0x51ed_270b);
    let mut worst = 0;
    for scale in [1.0, 1.25, 1.5, 2.0, 3.0] {
        for _ in 0..40 {
            let mut scene = Scene::new();
            let logical = (w / scale, h / scale);
            for _ in 0..1 + (dice.roll() * 6.0) as usize {
                scene.shapes.push(random_shape(&mut dice, logical));
            }
            // Without the shapes the GPU has no form for: a scene with
            // one goes to the CPU, as the engine sends it.
            scene.shapes.retain(|s| s.sdf().is_some());
            worst = worst.max(gpu.assert_close(scale, &scene.shapes));
        }
    }
    eprintln!("largest difference: {worst}, on {}", gpu.gpu.device());
}

/// A block of text-like coverage, every value from 0 to 255 somewhere
/// in it, in a translucent colour.
fn text_at(scale: f32) -> crate::shapes::Text {
    let size = (24, 16);
    crate::shapes::Text {
        origin: (11, 7),
        size,
        coverage: (0..size.0 * size.1).map(|i| (i * 37 % 256) as u8).collect(),
        scale,
        color: crate::scene::Rgba::from_rgb(230, 120, 40, 0.8),
    }
}

#[test]
fn the_gpu_draws_text_where_the_cpu_does_between_other_shapes() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (w, h) = (64.0, 48.0);
    let mut dice = Dice(0x7a3c_19e5);
    for scale in [1.0, 2.0] {
        let logical = (w / scale, h / scale);
        let mut scene = Scene::new();
        // A shape under the text, the text, and one over part of it.
        scene.shapes.push(random_shape(&mut dice, logical));
        scene.shapes.push(Box::new(text_at(scale)));
        scene.shapes.push(random_shape(&mut dice, logical));
        scene
            .shapes
            .retain(|s| s.sdf().is_some() || s.coverage().is_some());
        gpu.assert_close(scale, &scene.shapes);
    }
}

#[test]
fn an_image_from_the_cpu_shows_unchanged() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let mut dice = Dice(0x2545_f491);
    let mut scene = Scene::new();
    for _ in 0..8 {
        scene.shapes.push(random_shape(&mut dice, (32.0, 24.0)));
    }
    let mut px = vec![0u8; 64 * 48 * 4];
    cpu::draw(&mut px, 64, 48, 2.0, &scene.shapes);
    assert_eq!(gpu.show(&px), px);
}

#[test]
fn a_shape_without_an_sdf_leaves_the_frame_to_the_cpu() {
    let Some(mut gpu) = target((16, 16)) else {
        return;
    };
    let nested: Box<dyn Shape> = Box::new(circle().outline(2.0, white()).outline(1.0, white()));
    let plain: Box<dyn Shape> = Box::new(rect(0.0, 0.0, 8.0, 8.0, white()));
    assert_eq!(gpu.draw(1.0, &[plain, nested]), Err(Unsupported));
}

#[test]
fn the_gpu_cuts_and_fades_text_as_the_cpu_does() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    for scale in [1.0, 1.5, 2.0] {
        let window = crate::shapes::Window {
            rect: [
                crate::scene::Point::new(8.0 / scale, 9.5 / scale),
                crate::scene::Point::new(30.0 / scale, 40.0 / scale),
            ],
            fade: [6.0 / scale, 0.0, 0.0, 9.0 / scale],
        };
        let text: Box<dyn Shape> = Box::new(text_at(scale).clip(window));
        gpu.assert_close(scale, &[text]);
    }
}

/// Past a band round the scene, as a surface with a shade draws it, every
/// program of the GPU's where the CPU draws: shapes, text and a bitmap.
#[test]
fn the_gpu_draws_a_scene_at_an_origin_where_the_cpu_does() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (w, h) = (64.0, 48.0);
    let mut dice = Dice(0x6c07_8965);
    for (scale, origin) in [(1.0, (5, 3)), (1.5, (0, 9)), (2.0, (7, 0)), (1.25, (4, 4))] {
        let logical = (w / scale, h / scale);
        let mut shapes: Vec<Box<dyn Shape>> =
            (0..6).map(|_| random_shape(&mut dice, logical)).collect();
        shapes.retain(|s| s.sdf().is_some());
        // Cut through both, so that the window is drawn at the origin too.
        let window = crate::shapes::Window {
            rect: [
                crate::scene::Point::new(14.0 / scale, 0.0),
                crate::scene::Point::new(22.0 / scale, 20.0 / scale),
            ],
            fade: [3.0 / scale, 0.0, 0.0, 2.0 / scale],
        };
        shapes.push(Box::new(text_at(scale).clip(window)));
        let pixmap = crate::shapes::Pixmap::new((4, 3), (0..48).map(|i| i * 5).collect());
        let at = crate::scene::Point::new(20.0 / scale, 9.0 / scale);
        let bitmap = crate::shapes::Bitmap::new(pixmap, at, scale, 0.9);
        shapes.push(Box::new(bitmap.clip(window)));
        gpu.assert_close_at(scale, origin, &shapes);
    }
}

/// Text and pictures, which the random scenes hold none of, since the GPU
/// draws them from their coverage and their pixels rather than from a
/// distance. A widget the launcher's field covers fades both.
#[test]
fn the_gpu_fades_text_and_bitmaps_as_the_cpu_does() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    for scale in [1.0, 2.0] {
        let size = (20, 14);
        let rgba = (0..size.0 * size.1 * 4)
            .map(|i| (i * 53 % 256) as u8)
            .collect();
        let pixmap = crate::shapes::Pixmap::new(size, rgba);
        let at = crate::scene::Point::new(30.0 / scale, 20.0 / scale);
        let bitmap = crate::shapes::Bitmap::new(pixmap, at, scale, 0.8);
        for share in [0.0, 0.3, 0.7] {
            let shapes: [Box<dyn Shape>; 2] = [
                Box::new(text_at(scale).faded(share)),
                Box::new(bitmap.clone().faded(share)),
            ];
            gpu.assert_close(scale, &shapes);
        }
    }
}

#[test]
fn the_gpu_draws_bitmaps_where_the_cpu_does_between_other_shapes() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (w, h) = (64.0, 48.0);
    let mut dice = Dice(0x3b8e_41c7);
    for scale in [1.0, 2.0] {
        let logical = (w / scale, h / scale);
        let size = (20, 14);
        let rgba = (0..size.0 * size.1 * 4)
            .map(|i| (i * 53 % 256) as u8)
            .collect();
        let pixmap = crate::shapes::Pixmap::new(size, rgba);
        let at = crate::scene::Point::new(5.0 / scale, 4.0 / scale);
        let mut scene = Scene::new();
        scene.shapes.push(random_shape(&mut dice, logical));
        scene.shapes.push(Box::new(crate::shapes::Bitmap::new(
            pixmap.clone(),
            at,
            scale,
            0.8,
        )));
        scene.shapes.push(random_shape(&mut dice, logical));
        // As in the random scenes, where a shape the GPU has no form for
        // sends the scene to the CPU.
        scene
            .shapes
            .retain(|s| s.sdf().is_some() || s.pixels().is_some());
        gpu.assert_close(scale, &scene.shapes);
        // Again, from the texture the first frame left.
        gpu.assert_close(scale, &scene.shapes);
    }
}

/// Each shows its own pixels rather than the one before's, as an
/// animation's frames, from one texture rather than one each, which the
/// cache would keep long after the animation stopped.
#[test]
fn a_reel_s_pixmaps_take_turns_in_one_texture() {
    let Some(mut gpu) = target((32, 24)) else {
        return;
    };
    let reel = crate::shapes::Reel::new();
    let at = crate::scene::Point::new(4.0, 4.0);
    for colour in [[200, 40, 40, 255], [40, 80, 200, 255], [40, 200, 40, 128]] {
        let pixmap = crate::shapes::Pixmap::in_reel(reel, (10, 6), colour.repeat(60));
        let bitmap = crate::shapes::Bitmap::new(pixmap, at, 1.0, 1.0);
        gpu.assert_close(1.0, &[Box::new(bitmap) as Box<dyn Shape>]);
    }
    assert_eq!(gpu.gpu.pixmaps.len(), 1);
}
