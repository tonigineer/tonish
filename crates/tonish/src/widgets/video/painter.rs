//! What draws the video into its inlay: mpv's render context, made, used
//! and freed on the inlay's thread, the only one that calls into it, as
//! libmpv asks (render.h). It never waits on the player's thread, nor that
//! on it: the render context's own calls and mpv's asynchronous ones are
//! all it makes.

use std::sync::{Arc, Mutex};

use engine::renderer::InlayId;
use engine::{Gl, Wake};
use tracing::warn;

use super::mpv::{Core, Render};
use crate::sync::lock;

pub(super) struct Painter {
    core: Arc<Core>,
    id: InlayId,
    drawing: Mutex<Drawing>,
}

#[derive(Default)]
struct Drawing {
    /// Between `start` and `stop`.
    render: Option<Render>,
    /// What it drew at last, none before the first.
    size: Option<(u32, u32)>,
}

impl Painter {
    pub fn new(core: Arc<Core>, id: InlayId) -> Self {
        Self {
            core,
            id,
            drawing: Mutex::default(),
        }
    }
}

impl engine::Painter for Painter {
    fn start(&self, gl: Gl, wake: Wake) {
        // SAFETY: the engine calls `start`, `paint` and `stop` on the
        // inlay's thread with its context current, the one `gl` looks up,
        // and `stop` drops the render context there.
        match unsafe { Render::new(&self.core, gl, wake) } {
            Ok(render) => {
                lock(&self.drawing).render = Some(render);
                // Its reply has the player load a link it holds back, with
                // the video on: loaded while it was off, a file without
                // sound would have nothing to play.
                self.core.set_async("vid", "auto", super::player::VIDEO_ON);
            }
            Err(e) => {
                warn!("the video could not draw: {e}");
                super::player::sound_only(self.id);
            }
        }
    }

    /// Draws when mpv has a frame due, and at a new size, at which mpv
    /// draws the last frame again, or black before the first.
    fn paint(&self, size: (u32, u32)) -> bool {
        let mut d = lock(&self.drawing);
        let Some(render) = &d.render else {
            return false;
        };
        if !render.frame_due() && d.size == Some(size) {
            return false;
        }
        match render.draw(size) {
            Ok(()) => {
                d.size = Some(size);
                true
            }
            Err(e) => {
                warn!("the video could not draw: {e}");
                false
            }
        }
    }

    fn stop(&self) {
        let mut d = lock(&self.drawing);
        if let Some(render) = d.render.take() {
            // The video goes off before its render context is freed: freed
            // with the video on, libmpv counts the video as failed (`do_kill`
            // in client.c), and a file with no sound to play on then ends as
            // one that could not play. client.h promises no order between
            // asynchronous calls, but libmpv 0.42.0 puts this request and the
            // one the free makes (`kill_video_async`) on the core's one
            // dispatch queue, in the order they are made.
            self.core.set_async("vid", "no", 0);
            drop(render);
        }
        d.size = None;
    }
}

impl Drop for Painter {
    /// A render context `stop` didn't free, as where the inlay's thread
    /// panicked, may be freed only on that thread, and the core must
    /// outlive it (render.h): both are kept for good.
    fn drop(&mut self) {
        if let Some(render) = lock(&self.drawing).render.take() {
            std::mem::forget(render);
        }
    }
}
