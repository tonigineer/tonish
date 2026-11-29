//! Everything Wayland lives here, so that a shell only describes its
//! surfaces and draws scenes through [`App`], and can be tested without a
//! compositor.

mod app;
mod gles;
mod nudge;
mod socket;
mod vendor;
mod wayland;

pub use app::{
    App, Button, Cursor, Drawn, Key, Layer, On, Output, OutputId, Paint, PopupSpec, Redraw, Reply,
    Scroll, Side, SurfaceId, SurfaceSpec, WindowSpec,
};
pub use gles::{leave, left_the_gpu_behind};
// Re-exported, so that a shell builds its surfaces and scenes with exactly
// the versions the engine was built against.
pub use nudge::nudge;
pub use renderer;
pub use smithay_client_toolkit::shell::wlr_layer::Anchor;
pub use vendor::{choose_vendor, chosen_vendor, trim};
pub use wayland::{Gpu, Options, run};
