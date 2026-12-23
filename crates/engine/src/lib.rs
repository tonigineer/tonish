//! Everything Wayland lives here, so that a shell only describes its
//! surfaces and draws scenes through [`App`], and can be tested without a
//! compositor. What a scene can't hold, such as a video, the shell draws
//! with OpenGL ES through a [`Painter`] into an inlay: a surface the engine
//! places under a popup, where the popup's frame cuts a hole for it with
//! [`Scene::cut_out`](renderer::Scene::cut_out).
//!
//! # Examples
//!
//! A bar along the top of every monitor, which a click ends:
//!
//! ```no_run
//! use engine::renderer::{Point, Rect, Rgba};
//! use engine::{
//!     Anchor, App, Button, Layer, On, Options, Output, OutputId, Paint, SurfaceId, SurfaceSpec,
//! };
//!
//! #[derive(Default)]
//! struct Bar {
//!     clicked: bool,
//! }
//!
//! impl App for Bar {
//!     fn surfaces(&mut self, _output: &Output) -> Vec<SurfaceSpec> {
//!         vec![SurfaceSpec {
//!             name: "bar",
//!             layer: Layer::Top,
//!             anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
//!             size: (0, 32),
//!             exclusive: 32,
//!             margin: (0, 0, 0, 0),
//!             shade: (0, 0, 0, 0),
//!             input: true,
//!             through: None,
//!             gpu: true,
//!             logical: false,
//!         }]
//!     }
//!
//!     fn draw(&mut self, _output: OutputId, _surface: SurfaceId, paint: &mut Paint) {
//!         paint.scene.push(Rect {
//!             p0: Point::new(0.0, 0.0),
//!             p1: Point::new(paint.size.0, paint.size.1),
//!             color: Rgba::from_hex(0x1e1e2e, 1.0),
//!         });
//!     }
//!
//!     fn pressed(&mut self, _on: On, _at: (f32, f32), _button: Button) {
//!         self.clicked = true;
//!     }
//!
//!     fn to_quit(&mut self) -> bool {
//!         self.clicked
//!     }
//! }
//!
//! let failed = match engine::run(Box::new(Bar::default()), Options::default()) {
//!     Ok(()) => false,
//!     Err(e) => {
//!         eprintln!("bar: {e}");
//!         true
//!     }
//! };
//! if engine::left_the_gpu_behind() {
//!     engine::leave(i32::from(failed));
//! }
//! std::process::exit(i32::from(failed));
//! ```

mod app;
mod gles;
mod inlay;
mod nudge;
mod socket;
mod vendor;
mod wayland;

pub use app::{
    App, Button, Cursor, Drawn, Gl, Key, Layer, On, Output, OutputId, Paint, Painter, PopupSpec,
    Redraw, Reply, Scroll, Side, SurfaceId, SurfaceSpec, Wake, WindowMode, WindowSpec,
};
pub use gles::{leave, left_the_gpu_behind};
pub use nudge::nudge;
// Re-exported, so that a shell builds its surfaces and scenes with exactly
// the versions the engine was built against.
pub use renderer;
pub use smithay_client_toolkit::shell::wlr_layer::Anchor;
pub use vendor::{choose_vendor, chosen_vendor, one_arena, trim};
pub use wayland::{Gpu, Landing, Options, lands, logical, run};
