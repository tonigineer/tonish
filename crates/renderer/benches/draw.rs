//! The cases bracket what the shell actually draws. A bar is redrawn only
//! when something on it changes, so its cost is paid rarely. A full-screen
//! surface is what an animation redraws every frame, and at 160 Hz a frame
//! has 6.25 ms for everything, drawing included; the overlay, a translucent
//! layer over the whole screen with a card on it, is the heaviest such frame
//! a launcher or an overview would draw. Many small shapes measure the
//! per-shape overhead that large ones hide. Throughput is reported in pixels
//! so that cases of different sizes compare directly.
//!
//! The `gpu` group draws the same cases with OpenGL ES, into a framebuffer
//! without a display, and waits for each frame to be finished. The engine's
//! log cannot show that time: there, a GPU draw ends as soon as the driver
//! has the commands. Neither group includes showing the frame. The group is
//! skipped without an EGL that offers Mesa's surfaceless platform.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use glow::HasContext;
use renderer::cpu;
use renderer::gpu::Gpu;
use renderer::{Circle, Point, Rect, Rgba, RoundedRect, Scene, Shape};

#[path = "../src/gpu/headless.rs"]
mod headless;

/// Sized in logical pixels, as the shell lays it out, so that the same scene
/// can be measured at different output scales.
struct Case {
    /// Kept as `kind/WxH@scale`, which `just bench-compare` matches against
    /// the names a saved baseline has.
    name: String,
    size: (f32, f32),
    scale: f32,
    scene: Scene,
}

impl Case {
    fn new(kind: &str, size: (f32, f32), scale: f32, scene: fn(f32, f32) -> Scene) -> Self {
        Self {
            name: format!("{kind}/{}x{}@{scale}", size.0, size.1),
            size,
            scale,
            scene: scene(size.0, size.1),
        }
    }

    fn pixels(&self) -> (usize, usize) {
        (
            (self.size.0 * self.scale) as usize,
            (self.size.1 * self.scale) as usize,
        )
    }
}

fn background(width: f32, height: f32) -> Rect {
    Rect {
        p0: Point::new(0.0, 0.0),
        p1: Point::new(width, height),
        color: Rgba::from_hex(0x111318, 1.0),
    }
}

/// The shapes the shell draws today, so that this case tracks its real cost.
fn bar(width: f32, thickness: f32) -> Scene {
    let gold = Rgba::from_hex(0xc9a96e, 1.0);
    let logo = Circle {
        center: Point::new(24.0, thickness / 2.0),
        r: 8.0,
        color: gold.alpha(0.0),
    };
    let mut scene = Scene::new();
    scene.push(background(width, thickness));
    scene.push(logo.outline(2.2, gold));
    scene.push(Circle {
        r: 2.6,
        color: gold,
        ..logo
    });
    scene
}

/// How far the shipped shadow falls past the bar's far side, which its
/// surface grows by: half the softness of 14, and the 4 it falls.
const SHADOW_BAND: f32 = 11.0;

/// The bar along the top, `height` less the band deep, with the shadow the
/// shipped settings cast in the band below it, as `hang::shadow` casts it
/// from the bar's body before the body is drawn over it.
fn shaded_bar(width: f32, height: f32) -> Scene {
    let thickness = height - SHADOW_BAND;
    let body = RoundedRect {
        p0: Point::new(0.0, 0.0),
        p1: Point::new(width, thickness),
        radii: [0.0; 4],
        color: Rgba::from_hex(0x111318, 1.0),
    };
    let mut scene = Scene::new();
    scene.push(body.shadow(Point::new(0.0, 4.0), 14.0, Rgba::from_hex(0x000000, 0.35)));
    scene.shapes.extend(bar(width, thickness).shapes);
    scene
}

fn icons(width: f32, height: f32) -> Scene {
    let mut scene = Scene::new();
    scene.push(background(width, height));
    for i in 0..64 {
        let dot = Circle {
            center: Point::new(22.0 + i as f32 * 36.0, height / 2.0),
            r: 10.0,
            color: Rgba::from_hex(0x9fb4c7, 0.6),
        };
        scene.push(dot);
        scene.push(dot.outline(1.5, Rgba::from_hex(0xe8e3d8, 1.0)));
    }
    scene
}

fn fullscreen(width: f32, height: f32) -> Scene {
    let mut scene = Scene::new();
    scene.push(background(width, height));
    scene
}

fn overlay(width: f32, height: f32) -> Scene {
    let mut scene = fullscreen(width, height);
    scene.push(Rect {
        p0: Point::new(0.0, 0.0),
        p1: Point::new(width, height),
        color: Rgba::from_hex(0x000000, 0.5),
    });
    let card = Rect {
        p0: Point::new(width / 4.0, height / 4.0),
        p1: Point::new(width * 0.75, height * 0.75),
        color: Rgba::from_hex(0x1d1d22, 0.9),
    };
    scene.push(card);
    scene.push(card.outline(2.0, Rgba::from_hex(0xc9a96e, 1.0)));
    scene
}

fn cases() -> Vec<Case> {
    vec![
        Case::new("bar", (2560.0, 44.0), 1.0, bar),
        Case::new("bar", (1920.0, 44.0), 2.0, bar),
        Case::new("bar", (1920.0, 200.0), 2.0, bar),
        Case::new("bar-shadow", (1920.0, 22.0 + SHADOW_BAND), 1.25, shaded_bar),
        Case::new("icons", (2560.0, 44.0), 1.0, icons),
        Case::new("fullscreen", (1920.0, 1080.0), 2.0, fullscreen),
        Case::new("overlay", (1920.0, 1080.0), 2.0, overlay),
    ]
}

fn cpu(c: &mut Criterion) {
    let mut group = c.benchmark_group("cpu");
    for case in cases() {
        let (w, h) = case.pixels();
        let mut px = vec![0u8; w * h * 4];
        group.throughput(Throughput::Elements((w * h) as u64));
        group.bench_function(&case.name, |b| {
            b.iter(|| {
                cpu::draw(
                    black_box(px.as_mut_slice()),
                    w,
                    h,
                    case.scale,
                    &case.scene.shapes,
                )
            })
        });
    }
    group.finish();
}

fn gpu(c: &mut Criterion) {
    let Some(headless) = headless::Headless::new() else {
        eprintln!("gpu: skipped, no EGL with Mesa's surfaceless platform");
        return;
    };
    // SAFETY: `Headless::new` made its context current on this thread,
    // which criterion runs every benchmark on.
    let mut gpu = unsafe { Gpu::new(|name| headless.load(name)) }.expect("the shaders compile");
    eprintln!("gpu: on {}", gpu.device());
    let mut group = c.benchmark_group("gpu");
    for case in cases() {
        let (w, h) = case.pixels();
        headless
            .framebuffer((w as u32, h as u32))
            .expect("a framebuffer of the case's size");
        group.throughput(Throughput::Elements((w * h) as u64));
        group.bench_function(&case.name, |b| {
            b.iter(|| {
                gpu.draw(w as u32, h as u32, case.scale, &case.scene.shapes)
                    .expect("every shape in the cases has an sdf");
                // Without it, only handing the commands to the driver would
                // be timed, which ends long before the GPU has drawn.
                // SAFETY: the context is current.
                unsafe { headless.gl.finish() };
            })
        });
    }
    group.finish();
}

criterion_group!(benches, cpu, gpu);
criterion_main!(benches);
