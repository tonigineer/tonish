use calloop::channel::{self, Event};
use tracing::warn;

use super::Engine;
use super::surface::Role;
use crate::app::{On, Redraw};
use crate::gles;

pub(super) enum GlesState {
    NotStarted,
    /// While the CPU goes on drawing every surface.
    Starting(gles::Thread),
    /// Draws every surface.
    Running(gles::Thread),
    /// It failed to start or to draw, and is not tried again: a driver
    /// that failed once is likely to fail again.
    Failed,
}

impl Engine {
    pub(super) fn start_gpu(&mut self) {
        let (report, reports) = channel::channel();
        let started = self
            .handle
            .insert_source(reports, |event, _, engine| {
                if let Event::Msg(report) = event {
                    engine.gpu_reported(report);
                }
            })
            .map_err(|e| e.error.to_string())
            .and_then(|_| gles::Thread::start(self.conn.clone(), report));
        match started {
            Ok(thread) => self.gles = GlesState::Starting(thread),
            Err(e) => self.gpu_unusable(&e),
        }
    }

    fn gpu_unusable(&mut self, e: &str) {
        warn!("cannot use the GPU, so every surface is drawn on the CPU: {e}");
        self.gles = GlesState::Failed;
    }

    /// Once the GPU has started, every surface is drawn at once, which
    /// moves it, rather than at its next draw: a panel may not be drawn
    /// again for a long time.
    fn gpu_reported(&mut self, report: gles::Report) {
        match report {
            gles::Report::Started(device) => {
                self.gles = match std::mem::replace(&mut self.gles, GlesState::Failed) {
                    GlesState::Starting(thread) => GlesState::Running(thread),
                    other => other,
                };
                self.app.gpu_started(&device);
                // What stays on the CPU has nothing to move.
                for t in self.targets(Redraw::Everything) {
                    if self.find(t).is_some_and(|s| s.role.wants_gpu()) {
                        self.draw(t);
                    }
                }
            }
            gles::Report::Drew(on, drawn, sent) => {
                if on == On::Popup && self.popup_waits.is_some_and(|since| sent >= since) {
                    self.popup_waits = None;
                }
                self.app.drew(on, drawn);
            }
            gles::Report::Failed(e) if matches!(self.gles, GlesState::Starting(_)) => {
                self.gpu_unusable(&e);
            }
            gles::Report::Failed(e) => self.stop_gpu(&e),
        }
    }

    /// Replaces every surface on the GPU with a new one, which the CPU draws
    /// once the compositor configures it. The CPU cannot draw into the old
    /// ones: a compositor with explicit sync rejects a shared-memory buffer
    /// on a surface EGL has drawn into. Surfaces without a window stay as
    /// they are.
    fn stop_gpu(&mut self, e: &str) {
        warn!("the GPU failed, so every surface is drawn on the CPU: {e}");
        self.gles = GlesState::Failed;
        // Before the layer surfaces, one of which is its parent.
        self.lose_popup();
        for oi in 0..self.outs.len() {
            for si in 0..self.outs[oi].surfaces.len() {
                let surf = &self.outs[oi].surfaces[si];
                let Role::Layer { spec, .. } = &surf.role else {
                    continue;
                };
                if surf.window.is_none() {
                    continue;
                }
                let (wl, spec) = (self.outs[oi].wl.clone(), spec.clone());
                self.outs[oi].surfaces[si] = self.layer(&wl, spec);
            }
        }
    }
}
