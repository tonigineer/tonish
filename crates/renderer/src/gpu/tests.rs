use super::headless::Headless;
use super::*;
use crate::cpu;
use crate::scene::{Point, Rgba, Scene};
use crate::shapes::fixtures::{Dice, circle, fillet, liquid, random_shape, rect, slice, white};
use crate::shapes::{Bitmap, Circle, Cutout, Pixmap, RoundedRect, Shape, Window};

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

    /// Two frames of this target's size are the same byte for byte, or the
    /// first pixel that differs is named, with `case`.
    fn assert_same(&self, case: &str, a: &[u8], b: &[u8]) {
        let w = self.size.0 as usize;
        if let Some(i) = (0..a.len()).find(|&i| a[i] != b[i]) {
            panic!(
                "{case}: pixel ({}, {}), channel {}: {} against {}",
                i / 4 % w,
                i / 4 / w,
                i % 4,
                a[i],
                b[i]
            );
        }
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

/// Text's shader has one colour, so a scene with text across two goes to
/// the CPU whole, as one with a shape the GPU has no form for does.
#[test]
fn text_painted_across_two_colours_is_left_to_the_cpu() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (p0, p1) = (Point::new(0.0, 0.0), Point::new(32.0, 0.0));
    let across: Vec<Box<dyn Shape>> = vec![Box::new(text_at(1.0).across(white(), p0, p1))];
    assert!(gpu.draw(1.0, &across).is_err());
    let plain: Vec<Box<dyn Shape>> = vec![Box::new(text_at(1.0))];
    assert!(gpu.draw(1.0, &plain).is_ok());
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

/// A cutout between random shapes, rounded, in a soft window or faded,
/// over what was drawn before it and under what comes after: in a batch
/// of its own, with a blend of its own, which the shapes on either side
/// must not take.
#[test]
fn the_gpu_cuts_out_what_the_cpu_cuts_out() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (w, h) = (64.0, 48.0);
    let mut dice = Dice(0x3c6e_f372);
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for _ in 0..20 {
            let logical = (w / scale, h / scale);
            let mut scene = Scene::new();
            for _ in 0..1 + (dice.roll() * 3.0) as usize {
                scene.shapes.push(random_shape(&mut dice, logical));
            }
            let (x, y) = (dice.between(-4.0, w / scale), dice.between(-4.0, h / scale));
            let (dx, dy) = (dice.between(2.0, w / scale), dice.between(2.0, h / scale));
            let cutout = Cutout {
                p0: Point::new(x, y),
                p1: Point::new(x + dx, y + dy),
                radii: [(); 4].map(|()| dice.between(0.0, dx.min(dy) / 2.0)),
            };
            let window = Window {
                rect: [
                    Point::new(x + dx / 4.0, y - 2.0),
                    Point::new(x + dx, y + dy / 2.0),
                ],
                fade: [dice.between(0.0, 4.0), 0.0, dice.between(0.0, 4.0), 0.0],
            };
            match (dice.roll() * 3.0) as usize {
                0 => scene.push(cutout),
                1 => scene.push(cutout.clip(window)),
                _ => scene.push(cutout.faded(dice.roll())),
            }
            for _ in 0..(dice.roll() * 3.0) as usize {
                scene.shapes.push(random_shape(&mut dice, logical));
            }
            scene.shapes.retain(|s| s.sdf().is_some());
            gpu.assert_close(scale, &scene.shapes);
        }
    }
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

/// The framebuffer the GPU tests draw into, for [`covered`], which needs no
/// GPU.
fn frame(scale: f32, origin: (i32, i32)) -> Frame {
    Frame {
        size: (64, 48),
        scale,
        origin,
    }
}

/// Every pixel of the rectangle has its centre a physical pixel or more
/// inside `shape`, by the shape's own distance, so that its coverage is 1.
fn assert_whole(shape: &dyn Shape, f: &Frame, [x0, y0, x1, y1]: [f32; 4]) {
    let at = |v: i32, origin: i32| (v as f32 + 0.5 - origin as f32) / f.scale;
    for y in y0 as i32..y1 as i32 {
        for x in x0 as i32..x1 as i32 {
            let d = shape.distance(Point::new(at(x, f.origin.0), at(y, f.origin.1)));
            assert!(d * f.scale <= -1.0, "pixel ({x}, {y}) is {d} from the edge");
        }
    }
}

/// At scale 1.25 the box's sides lie at x 2.75 and 25 and at y 3.75 and 14,
/// in physical pixels, so the centres a pixel inside them run from 4.5 to
/// 23.5 across and from 5.5 to 12.5 down.
#[test]
fn an_opaque_box_covers_the_pixels_a_pixel_inside_its_sides() {
    let body = rect(2.2, 3.0, 20.0, 11.2, white());
    let f = frame(1.25, (0, 0));
    let c = covered(&body, &f);
    assert_eq!(c, Some([4.0, 5.0, 24.0, 13.0]));
    assert_whole(&body, &f, c.unwrap());
    let moved = covered(&body, &frame(1.25, (5, -3)));
    assert_eq!(moved, Some([9.0, 2.0, 29.0, 10.0]));
    // 4 and -2 physical pixels.
    let cast = body.shadow(Point::new(3.2, -1.6), 0.0, white());
    assert_eq!(covered(&cast, &f), Some([8.0, 3.0, 28.0, 11.0]));
}

/// Inset by its largest radius, 2.4, which is 3 physical pixels at 1.25, on
/// every side, whatever each corner's own.
#[test]
fn a_rounded_box_covers_only_what_its_corners_leave_straight() {
    let body = RoundedRect {
        p0: Point::new(2.2, 3.0),
        p1: Point::new(20.0, 11.2),
        radii: [0.0, 2.4, 0.0, 1.6],
        color: white(),
    };
    let f = frame(1.25, (0, 0));
    let c = covered(&body, &f);
    assert_eq!(c, Some([6.0, 7.0, 22.0, 11.0]));
    assert_whole(&body, &f, c.unwrap());
}

/// Each would be a box covering pixels whole but for the one thing named,
/// which lets what lies under it show, or gives it another edge.
#[test]
fn a_box_covers_nothing_unless_plain_opaque_and_unclipped() {
    let body = rect(2.2, 3.0, 20.0, 11.2, white());
    let around = Window::new([Point::new(-100.0, -100.0), Point::new(100.0, 100.0)]);
    let almost = Rgba { a: 254, ..white() };
    let shapes: [(&str, Box<dyn Shape>); 8] = [
        (
            "a box at an alpha of 254",
            Box::new(rect(2.2, 3.0, 20.0, 11.2, almost)),
        ),
        ("a box in a window", Box::new(body.clip(around))),
        ("a box's outline", Box::new(body.outline(4.0, white()))),
        ("a box melted into an edge", Box::new(liquid())),
        ("a box with a circle cut out", Box::new(fillet())),
        ("a slice of a circle", Box::new(slice())),
        (
            "a box's soft shadow",
            Box::new(body.shadow(Point::new(0.0, 4.0), 2.0, white())),
        ),
        (
            "a box smaller than a pixel",
            Box::new(rect(5.0, 5.0, 5.6, 5.6, white())),
        ),
    ];
    for (what, shape) in shapes {
        assert_eq!(
            covered(shape.as_ref(), &frame(1.25, (0, 0))),
            None,
            "{what}"
        );
    }
}

/// Of a soft, translucent shadow, so that a pixel drawn twice or not at all
/// shows. Its quad reaches from 15.5 to 55 across and from 3.4 to 42.9
/// down, in physical pixels, and the pixels hidden from it lie inside it,
/// across its corner past the framebuffer's, across its side, past it,
/// round it whole, or nowhere.
#[test]
fn a_quad_leaves_out_its_hidden_pixels_and_draws_the_rest_once() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (scale, origin) = (1.25, (3, -2));
    let f = Frame {
        size: gpu.size,
        scale,
        origin,
    };
    let disc = Circle {
        center: Point::new(24.3, 17.6),
        r: 9.0,
        color: white(),
    };
    let cast = disc.shadow(Point::new(1.5, 2.5), 12.0, Rgba::from_rgb(20, 40, 90, 0.7));
    let whole = gpu.draw_at(scale, origin, &[Box::new(cast)]).unwrap();
    for hidden in [
        [25.0, 15.0, 45.0, 32.0],
        [-5.0, -9.0, 30.0, 20.0],
        [48.0, 10.0, 70.0, 30.0],
        [58.0, 0.0, 64.0, 48.0],
        [-10.0, -10.0, 80.0, 60.0],
        [0.0; 4],
    ] {
        // Clears the framebuffer and sets the blend up, as every frame.
        gpu.gpu.draw_at(64, 48, scale, origin, &[]).unwrap();
        let sdf = cast.sdf().unwrap();
        (gpu.gpu.instances).push(instance(&sdf, cast.color(), NO_WINDOW, hidden));
        gpu.gpu.shapes(&f);
        let ringed = gpu.read();
        let [x0, y0, x1, y1] = hidden;
        for (i, (a, b)) in whole.iter().zip(&ringed).enumerate() {
            let (x, y) = ((i / 4 % 64) as f32, (i / 4 / 64) as f32);
            let left_out = (x0..x1).contains(&x) && (y0..y1).contains(&y);
            assert_eq!(
                *b,
                if left_out { 0 } else { *a },
                "hidden {hidden:?}, pixel ({x}, {y}), channel {}",
                i % 4
            );
        }
    }
}

/// Larger than any framebuffer the tests draw into, with no fade: a shape
/// clipped to it draws the bytes it draws without, and hides nothing.
fn everything() -> Window {
    Window::new([Point::new(-1e4, -1e4), Point::new(1e4, 1e4)])
}

/// The scene drawn with nothing left out: every shape the GPU draws from
/// its distance clipped to [`everything`], so that no box hides anything.
fn hiding_nothing(shapes: Vec<Box<dyn Shape>>) -> Vec<Box<dyn Shape>> {
    (shapes.into_iter())
        .map(|s| -> Box<dyn Shape> {
            if s.sdf().is_some() && s.window().is_none() {
                Box::new(s.clip(everything()))
            } else {
                s
            }
        })
        .collect()
}

/// An opaque box in a frame `w` × `h` logical pixels, with square corners
/// or round ones, as a bar's or a panel's body.
fn body(dice: &mut Dice, (w, h): (f32, f32)) -> RoundedRect {
    let (x, y) = (dice.coordinate(0.0, w), dice.coordinate(0.0, h));
    let (dx, dy) = (dice.coordinate(1.0, w / 2.0), dice.coordinate(1.0, h / 2.0));
    let round = dice.roll() < 0.5;
    let radii = [(); 4].map(|()| {
        if round {
            dice.between(0.0, dx.min(dy))
        } else {
            0.0
        }
    });
    let channel = |dice: &mut Dice| (dice.roll() * 255.0) as u8;
    RoundedRect {
        p0: Point::new(x - dx, y - dy),
        p1: Point::new(x + dx, y + dy),
        radii,
        color: Rgba::from_rgb(channel(dice), channel(dice), channel(dice), 1.0),
    }
}

/// Random scenes with an opaque box among them, as a bar's or a panel's
/// body, and its shadow somewhere under it, as the shell casts a bar's. In
/// one scene of three, text and a picture lie under the box, and in
/// another over it, each flushing the shapes before it, as the box's clear
/// does. Each is drawn on one GPU as it is, and then with nothing left out,
/// so that a frame follows one that left pixels out.
#[test]
fn the_gpu_leaves_out_only_what_an_opaque_box_hides() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    let (w, h) = (64.0, 48.0);
    let mut dice = Dice(0x1f83_d9ab);
    let pick = |dice: &mut Dice, lo: usize, hi: usize| {
        lo + (dice.roll() * (hi - lo + 1) as f32) as usize % (hi - lo + 1)
    };
    let (mut scenes, mut hiding) = (0, 0);
    for scale in [0.75, 1.0, 1.25, 1.75, 2.0, 3.0] {
        let logical = (w / scale, h / scale);
        for origin in [(0, 0), (5, 3), (-4, -7)] {
            for n in 0..9 {
                // Fewer than the other random scenes hold, since the box,
                // its shadow, the text and the picture add four layers, and
                // each translucent one can round a step apart on the two
                // backends: on llvmpipe, ten of them came to 3 apart.
                let mut shapes: Vec<Box<dyn Shape>> = (0..1 + (dice.roll() * 3.0) as usize)
                    .map(|_| random_shape(&mut dice, logical))
                    .collect();
                shapes.retain(|s| s.sdf().is_some());
                let body = body(&mut dice, logical);
                let offset = Point::new(dice.between(-8.0, 8.0), dice.between(-8.0, 8.0));
                let shade = Rgba::from_rgb(0, 0, 0, dice.between(0.05, 1.0));
                let cast = body.shadow(offset, dice.between(0.0, 16.0), shade);
                let under = pick(&mut dice, 0, shapes.len());
                shapes.insert(under, Box::new(cast));
                let mut at = pick(&mut dice, under + 1, shapes.len());
                shapes.insert(at, Box::new(body));
                let pixmap = Pixmap::new((4, 3), (0..48).map(|i| i * 5).collect());
                let corner = Point::new(dice.between(0.0, w / scale), dice.between(0.0, h / scale));
                let picture = Bitmap::new(pixmap, corner, scale, 0.9);
                let extras: [Box<dyn Shape>; 2] = [Box::new(text_at(scale)), Box::new(picture)];
                for extra in extras {
                    match n % 3 {
                        1 => {
                            shapes.insert(pick(&mut dice, 0, at), extra);
                            at += 1;
                        }
                        2 => shapes.insert(pick(&mut dice, at + 1, shapes.len()), extra),
                        _ => {}
                    }
                }
                let left_out = gpu.draw_at(scale, origin, &shapes).unwrap();
                let shapes = hiding_nothing(shapes);
                let drawn = gpu.draw_at(scale, origin, &shapes).unwrap();
                let case = format!("scale {scale}, origin {origin:?}, scene {n}");
                gpu.assert_same(&case, &left_out, &drawn);
                gpu.assert_close_at(scale, origin, &shapes);
                scenes += 1;
                let f = Frame {
                    size: gpu.size,
                    scale,
                    origin,
                };
                hiding += usize::from(covered(&body, &f).is_some());
            }
        }
    }
    assert!(
        hiding > scenes / 2,
        "the box hid pixels in {hiding} of {scenes} scenes"
    );
}

/// Partly off each side of the framebuffer in turn, and at an origin left
/// of and above it, over a translucent box that it covers part of and
/// under a translucent circle that reaches past it: the clear writes none
/// but the box's whole pixels, and leaves no scissor behind, so that the
/// frame after it draws as one before any box did.
#[test]
fn a_box_s_clear_reaches_no_pixel_outside_it() {
    let Some(mut gpu) = target((64, 48)) else {
        return;
    };
    // The framebuffer is 51.2 by 38.4 logical pixels.
    let scale = 1.25;
    let opaque = Rgba::from_rgb(200, 60, 30, 1.0);
    let bodies = [
        rect(-8.0, 10.0, 20.0, 30.0, opaque),
        rect(10.0, -8.0, 40.0, 20.0, opaque),
        rect(30.0, 10.0, 60.0, 30.0, opaque),
        rect(10.0, 20.0, 40.0, 45.0, opaque),
    ];
    let under = || -> Box<dyn Shape> {
        Box::new(rect(
            -2.0,
            -2.0,
            60.0,
            45.0,
            Rgba::from_rgb(40, 90, 200, 0.5),
        ))
    };
    let over = Circle {
        center: Point::new(25.6, 19.2),
        r: 10.0,
        color: Rgba::from_rgb(230, 200, 40, 0.6),
    };
    let origins = [(0, 0), (-4, -7)];
    let before = origins.map(|origin| gpu.draw_at(scale, origin, &[under()]).unwrap());
    for (origin, before) in origins.into_iter().zip(before) {
        for body in bodies {
            gpu.assert_close_at(scale, origin, &[under(), Box::new(body), Box::new(over)]);
            let after = gpu.draw_at(scale, origin, &[under()]).unwrap();
            let case = format!("origin {origin:?}, after {body:?}");
            gpu.assert_same(&case, &before, &after);
        }
    }
}
