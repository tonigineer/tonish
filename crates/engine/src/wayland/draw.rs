use std::time::{Duration, Instant};

use calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::delegate_compositor;
use tracing::{debug, error, warn};
use wayland_client::protocol::{wl_output, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use super::gpu::GlesState;
use super::surface::{Surface, Target, name, surface};
use super::{Engine, Gpu};
use crate::app::{Drawn, On, Paint};
use crate::gles;

impl Engine {
    pub(super) fn draw(&mut self, t: Target) {
        let Some((oi, size, scale)) = self.drawable(t) else {
            return;
        };
        let (id, zoom) = (self.outs[oi].info.id, self.outs[oi].zoom);
        // The scene is in the app's pixels, which the zoom makes logical.
        let factor = scale.factor() * zoom;
        let on = self.on_of(t);
        let started = Instant::now();
        self.scene.clear();
        let mut paint = Paint {
            scene: &mut self.scene,
            size: (size.0 as f32 / zoom, size.1 as f32 / zoom),
            scale: factor,
            time: started,
        };
        match on {
            On::Surface(_, si) => self.app.draw(id, si, &mut paint),
            On::Popup(output) => self.app.draw_popup(output, &mut paint),
        }
        let animating = self.draw_always || self.app.animating(on);
        let unpaced = self.draw_always && self.app.max_fps(on).is_none();
        let px = scale.pixels(size);
        let monitor = name(&self.outs[oi].info).to_owned();
        let Some(surf) = surface(&mut self.outs, &mut self.popups, t) else {
            return;
        };
        surf.drawn_at = Some(started);
        if let Some(token) = surf.timer.take() {
            self.handle.remove(token);
        }
        // Before the commit that shows this frame, which takes the request
        // along, whichever thread makes it: requests leave in the order they
        // are made.
        if animating && !surf.frame_pending {
            let ws = surf.role.wl_surface().clone();
            if unpaced {
                // Once the loop has handled what is pending, rather than at
                // the compositor's next frame. The flush sends a frame the
                // CPU drew, since the loop may never go to sleep, which is
                // where it flushes otherwise.
                self.handle.insert_idle(move |e| {
                    if e.draw_again(&ws, |surf| surf.frame_pending = false) {
                        let _ = e.conn.flush();
                    }
                });
            } else {
                ws.frame(&self.qh, ws.clone());
            }
            surf.frame_pending = true;
        }
        if surf.role.wants_gpu()
            && let GlesState::Running(thread) = &mut self.gles
        {
            let built = started.elapsed();
            let frame = gles::Frame {
                surface: surf.role.wl_surface().clone(),
                size: px,
                logical: size,
                scale,
                factor,
                scene: std::mem::take(&mut self.scene),
                monitor,
                target: t,
                on,
                built,
                sent: Instant::now(),
            };
            // The GPU's thread logs the draw.
            surf.window
                .get_or_insert_with(|| thread.window())
                .draw(frame);
            return;
        }
        scale.apply(surf.role.wl_surface(), size);
        self.draw_cpu(t, &monitor, px, factor);
        if let On::Popup(output) = on
            && let Some(p) = self.shown_mut(output)
        {
            p.waits = None;
        }
        let took = started.elapsed();
        debug!(
            monitor = %monitor,
            surface = %t,
            size = ?px,
            on = %"cpu",
            took = ?took,
            "drew"
        );
        self.app.drew(
            on,
            Drawn {
                took,
                waited: Duration::ZERO,
                gpu: false,
            },
        );
        // After the first frame, so that it doesn't wait even for the
        // thread to be made.
        if self.gpu == Gpu::Enabled && matches!(self.gles, GlesState::NotStarted) {
            self.start_gpu();
        }
    }

    fn draw_cpu(&mut self, t: Target, monitor: &str, (w, h): (i32, i32), scale: f32) {
        let (buffer, px) = match self
            .pool
            .create_buffer(w, h, w * 4, wl_shm::Format::Argb8888)
        {
            Ok(buffer) => buffer,
            Err(e) => {
                error!(monitor = %monitor, "no buffer to draw into: {e}");
                return;
            }
        };
        renderer::cpu::draw(px, w as usize, h as usize, scale, &self.scene.shapes);
        let Some(surf) = surface(&mut self.outs, &mut self.popups, t) else {
            return;
        };
        let ws = surf.role.wl_surface();
        if buffer.attach_to(ws).is_ok() {
            ws.damage_buffer(0, 0, w, h);
        }
        ws.commit();
    }

    /// For a draw the loop makes later: the surface is found by its
    /// wl_surface, because outputs and surfaces that come and go meanwhile
    /// change its [`Target`]. `false` once the surface is gone.
    fn draw_again(
        &mut self,
        ws: &wl_surface::WlSurface,
        forget: impl FnOnce(&mut Surface),
    ) -> bool {
        let Some(t) = self.target_of(ws) else {
            return false;
        };
        if let Some(surf) = surface(&mut self.outs, &mut self.popups, t) {
            forget(surf);
        }
        self.draw(t);
        true
    }
}

impl CompositorHandler for Engine {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    /// The compositor's time stamp is left out: animations step to the time
    /// the engine starts each frame, the same clock for every surface.
    ///
    /// A frame that comes sooner than [`App::max_fps`](crate::App::max_fps)
    /// allows is drawn when it is due, on a timer: the compositor offers
    /// frames only at the monitor's refresh, so skipping one would wait a
    /// whole refresh more.
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, ws: &wl_surface::WlSurface, _: u32) {
        let Some(t) = self.target_of(ws) else {
            return;
        };
        let on = self.on_of(t);
        let Some(surf) = surface(&mut self.outs, &mut self.popups, t) else {
            return;
        };
        surf.frame_pending = false;
        let due = self
            .app
            .max_fps(on)
            .filter(|fps| *fps > 0.0)
            .zip(surf.drawn_at)
            .map(|(fps, at)| at + Duration::from_secs_f32(1.0 / fps));
        match due {
            Some(due) if due > Instant::now() + Duration::from_millis(1) => {
                let ws = ws.clone();
                let timer = self
                    .handle
                    .insert_source(Timer::from_deadline(due), move |_, _, e| {
                        // The token goes before the draw, which would
                        // otherwise remove this very timer while it runs.
                        e.draw_again(&ws, |surf| surf.timer = None);
                        TimeoutAction::Drop
                    });
                match timer {
                    Ok(token) => {
                        if let Some(surf) = surface(&mut self.outs, &mut self.popups, t) {
                            surf.timer = Some(token);
                        }
                    }
                    Err(e) => {
                        warn!("cannot wait for the next frame, so it is drawn at once: {e}");
                        self.draw(t);
                    }
                }
            }
            _ => self.draw(t),
        }
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

delegate_compositor!(Engine);
