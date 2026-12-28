//! Kept free of Wayland, so that everything deciding what a frame looks like
//! can be built and tested without a display. What a frame shows without
//! drawing it, such as a video, it cuts a hole for with [`Scene::cut_out`],
//! for the engine to place under the hole.
//!
//! # Examples
//!
//! A scene is laid out in logical pixels and drawn at a scale, here 2, into
//! physical ones:
//!
//! ```
//! use renderer::snapshot::Picture;
//! use renderer::{Circle, Point, Rect, Rgba, Scene, Shape};
//!
//! let mut scene = Scene::new();
//! scene.push(Rect {
//!     p0: Point::new(0.0, 0.0),
//!     p1: Point::new(40.0, 20.0),
//!     color: Rgba::from_hex(0x1e1e2e, 1.0),
//! });
//! let dot = Circle {
//!     center: Point::new(10.0, 10.0),
//!     r: 6.0,
//!     color: Rgba::from_hex(0xf5c2e7, 1.0),
//! };
//! scene.push(dot.outline(1.0, Rgba::from_hex(0xffffff, 1.0)));
//!
//! let picture = Picture::paint((40.0, 20.0), 2.0, &scene.shapes);
//! assert_eq!((picture.w, picture.h), (80, 40));
//! // RGBA, at the physical pixel under the logical (30, 10).
//! let i = (20 * 80 + 60) * 4;
//! assert_eq!(picture.px[i..i + 4], [0x1e, 0x1e, 0x2e, 0xff]);
//! ```

pub mod cpu;
pub mod gpu;
pub mod scene;
pub mod shapes;
pub mod snapshot;
pub mod text;

pub use scene::{Inlay, InlayId, Point, Rgba, Scene};
pub use shapes::{
    Across, Bitmap, Circle, Clip, Cutout, Fillet, Gradient, Liquid, Pixmap, Rect, Reel, Rim,
    RoundedRect, Shape, Streak, Text, Window,
};
pub use text::Font;
