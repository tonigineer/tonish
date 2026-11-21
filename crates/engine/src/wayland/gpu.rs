use calloop::channel::{self, Event};
use tracing::{info, warn};

use super::surface::Role;
use super::{Engine, Gpu};
use crate::app::{On, Redraw};
use crate::gles;

pub(super) enum GlesState {
    NotStarted,
    /// While the CPU goes on drawing every surface.
    Starting(gles::Thread),
    /// Draws every surface that wants the GPU.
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

    fn gpu_reported(&mut self, report: gles::Report) {
        match report {
            gles::Report::Started(device) => {
                self.gles = match std::mem::replace(&mut self.gles, GlesState::Failed) {
                    GlesState::Starting(thread) => GlesState::Running(thread),
                    other => other,
                };
                self.app.gpu_started(&device);
                // A panel may not be drawn again for a long time, so every
                // surface moves to the GPU now rather than at its next draw.
                // Those that stay on the CPU have nothing to move.
                for t in self.targets(Redraw::Everything) {
                    if self.find(t).is_some_and(|s| s.role.wants_gpu()) {
                        self.draw(t);
                    }
                }
            }
            gles::Report::Drew(on, drawn, sent) => {
                if let On::Popup(output) = on
                    && let Some(p) = self.shown_mut(output)
                    && p.waits.is_some_and(|since| sent >= since)
                {
                    p.waits = None;
                }
                self.app.drew(on, drawn);
            }
            gles::Report::Failed(e) if matches!(self.gles, GlesState::Starting(_)) => {
                self.gpu_unusable(&e);
            }
            gles::Report::Failed(e) => self.stop_gpu(&e),
        }
    }

    /// Follows [`App::draw_always`](crate::app::App::draw_always) and
    /// [`App::cpu_only`](crate::app::App::cpu_only), which the app may turn
    /// after any batch of events.
    pub(super) fn follow_app(&mut self) {
        if let Some(always) = self.app.draw_always()
            && always != self.draw_always
        {
            info!(always, "drawing always");
            self.draw_always = always;
            // A surface draws again only once a draw of its own is done, so
            // each needs one to start.
            if always {
                for t in self.targets(Redraw::Everything) {
                    self.draw(t);
                }
            }
        }
        let Some(cpu) = self.app.cpu_only() else {
            return;
        };
        let gpu = if cpu { Gpu::Disabled } else { Gpu::Enabled };
        if gpu == self.gpu {
            return;
        }
        self.gpu = gpu;
        if cpu {
            self.drop_gpu();
        } else if matches!(self.gles, GlesState::NotStarted) {
            info!("the GPU starts again, as asked");
            // The GPU starts after the next frame the CPU draws, as it does
            // at startup.
            for t in self.targets(Redraw::Everything) {
                self.draw(t);
            }
        }
    }

    /// Stops the GPU as the app asked, as [`Engine::stop_gpu`] does for one
    /// that failed, but so that it may start again. The popups close without
    /// the app being told, so that their cards stay open, and open again on
    /// the CPU after the next batch of events, as the app still asks for
    /// them.
    fn drop_gpu(&mut self) {
        if !matches!(self.gles, GlesState::Running(_) | GlesState::Starting(_)) {
            return;
        }
        info!("the GPU stops, as asked, and the CPU draws every surface");
        let outputs: Vec<_> = self.popups.iter().map(|p| p.output).collect();
        for output in outputs {
            self.close_popup(output);
        }
        self.wanted.clear();
        self.replace_gpu_surfaces();
        // The thread must still run while the old surfaces go, as it
        // destroys each one's EGL window before its wl_surface goes.
        self.gles = GlesState::NotStarted;
        // Replacing the state joined its thread, which freed the driver's
        // memory, but glibc keeps that in tonish's resident memory until it
        // is trimmed.
        let before = resident();
        crate::trim();
        info!(
            before_kib = before,
            after_kib = resident(),
            "the GPU's memory is given back"
        );
        self.app.gpu_stopped();
    }

    /// Replaces every surface with an EGL window by a new one, which the CPU
    /// draws once the compositor configures it: a compositor with explicit
    /// sync ends the connection for a shared-memory buffer on a surface EGL
    /// has drawn into.
    fn replace_gpu_surfaces(&mut self) {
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

    fn stop_gpu(&mut self, e: &str) {
        warn!("the GPU failed, so every surface is drawn on the CPU: {e}");
        self.gles = GlesState::Failed;
        // The popups go before the layer surfaces, as those are their
        // parents.
        self.lose_popups();
        self.replace_gpu_surfaces();
    }
}

/// tonish's resident memory in KiB, as /proc gives it, for the log.
fn resident() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    (status.lines())
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}
