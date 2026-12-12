use std::time::{Duration, Instant};

use calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::delegate_compositor;
use tracing::{debug, error, warn};
use wayland_client::protocol::{wl_output, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use super::gpu::GlesState;
use super::surface::{Surface, Target, name, surface};
use super::{Engine, Gpu, popup};
use crate::app::{Drawn, On, Output, Paint};
use crate::gles;

impl Engine {
    pub(super) fn draw(&mut self, t: Target) {
        let Some((oi, size, scale)) = self.drawable(t) else {
            return;
        };
        let (id, zoom) = (self.outs[oi].info.id, self.outs[oi].zoom);
        // The scene is in the app's pixels, which the zoom makes logical.
        let factor = scale.factor() * zoom;
        // The app draws its box, with the band round it, which the scene
        // reaches into from the box's corner. In whole physical pixels, as
        // `cpu::draw_at` takes it: a band in logical pixels at a fractional
        // scale may end inside one.
        let (st, sr, sb, sl) = self.find(t).map_or((0, 0, 0, 0), |s| s.role.shade());
        let inner = (
            size.0.saturating_sub(sl + sr),
            size.1.saturating_sub(st + sb),
        );
        let origin = (
            (sl as f32 * scale.factor()).round() as i32,
            (st as f32 * scale.factor()).round() as i32,
        );
        let on = self.on_of(t);
        let started = Instant::now();
        self.scene.clear();
        let mut paint = Paint {
            scene: &mut self.scene,
            size: (inner.0 as f32 / zoom, inner.1 as f32 / zoom),
            scale: factor,
            time: started,
        };
        match on {
            On::Surface(_, si) => self.app.draw(id, si, &mut paint),
            On::Popup(output) => self.app.draw_popup(output, &mut paint),
            On::Window => self.app.draw_window(&mut paint),
        }
        let waits = match on {
            On::Popup(output) => self.shown(output).and_then(|p| p.waits),
            On::Window => self.window.as_ref().and_then(|w| w.maximize),
            On::Surface(..) => None,
        };
        let animating = self.draw_always || self.app.animating(on);
        // The loop's idle says nothing of what the compositor has applied,
        // which a popup's grab and the window's maximize wait for.
        let unpaced = self.draw_always && self.app.max_fps(on).is_none() && waits.is_none();
        let px = scale.pixels(size);
        let monitor = name(&self.outs[oi].info).to_owned();
        // From this frame's own cutouts, before its scene goes to the GPU's
        // thread, which places the inlays with the commit that shows it.
        let inlays = match on {
            On::Popup(output) => {
                let (cut, screen) = (
                    std::mem::take(&mut self.scene.inlays),
                    self.outs[oi].info.size,
                );
                let places = self.follow_inlays(output, &cut, zoom, &scale, screen);
                self.scene.inlays = cut;
                places
            }
            On::Surface(..) | On::Window => Vec::new(),
        };
        let Some(surf) = surface(&mut self.outs, &mut self.popups, &mut self.window, t) else {
            return;
        };
        surf.drawn_at = Some(started);
        if let Some(token) = surf.timer.take() {
            self.handle.remove(token);
        }
        // Before the commit that shows this frame, which takes the request
        // along, whichever thread makes it: requests leave in the order they
        // are made. A popup whose grab waits asks for one at rest too, as
        // its keyboard's change is applied by the time it comes, and so does
        // a window that is to ask to be maximized again once it has mapped.
        if (animating || waits.is_some()) && surf.frame_asked.is_none() {
            let ws = surf.role.wl_surface().clone();
            if unpaced {
                // Once the loop has handled what is pending, rather than at
                // the compositor's next frame. The flush sends a frame the
                // CPU drew, since the loop may never go to sleep, which is
                // where it flushes otherwise.
                self.handle.insert_idle(move |e| {
                    if e.draw_again(&ws, |surf| surf.frame_asked = None) {
                        let _ = e.conn.flush();
                    }
                });
            } else {
                ws.frame(&self.qh, ws.clone());
            }
            surf.frame_asked = Some(started);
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
                origin,
                scene: std::mem::take(&mut self.scene),
                inlays,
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
        self.draw_cpu(t, &monitor, px, factor, origin);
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
        if self.pool_cold() {
            // Once the loop has drawn what is pending, so that no surface's
            // first frame waits for it.
            self.handle.insert_idle(Engine::warm_pool);
        }
    }

    /// Whether the CPU draws the popups, and the pool holds less memory
    /// warm than [`FRAMES`] of the largest monitor. With the GPU, EGL draws
    /// them into buffers of its own, which it allocates after a surface's
    /// first frame, so that warming the pool would only hold memory.
    fn pool_cold(&self) -> bool {
        let cpu = self.gpu == Gpu::Disabled || matches!(self.gles, GlesState::Failed);
        cpu && warm_bytes(self.outs.iter().map(|o| &o.info)) > self.warmed
    }

    /// Writes once to all the memory the CPU's first frames of a popup
    /// over the monitor will take. Each frame takes a new buffer from the
    /// pool while the compositor holds the ones before, and the kernel
    /// gives fresh memory page by page as the rasteriser first writes to
    /// it: the settings' first opening at 3840×2160 faulted in 95 MB, and
    /// its first three frames took 11 ms each rather than 4. The pool never
    /// shrinks and reuses freed slots first, so memory written once stays
    /// warm for every later buffer.
    fn warm_pool(&mut self) {
        // Two draws in one batch may each have asked for it.
        if !self.pool_cold() {
            return;
        }
        let bytes = warm_bytes(self.outs.iter().map(|o| &o.info));
        self.warmed = bytes;
        let started = Instant::now();
        // Every slot before any is written, since the pool grows by mapping
        // its memory again, which leaves the pages written before cold.
        let slots: Result<Vec<_>, _> = (0..FRAMES)
            .map(|_| self.pool.new_slot(bytes / FRAMES))
            .collect();
        match slots {
            Ok(slots) => {
                for slot in &slots {
                    self.pool.raw_data_mut(slot).fill(0);
                }
                debug!(bytes, took = ?started.elapsed(), "pool warmed");
            }
            Err(e) => warn!(bytes, "cannot warm the pool for the CPU's frames: {e}"),
        }
    }

    fn draw_cpu(
        &mut self,
        t: Target,
        monitor: &str,
        (w, h): (i32, i32),
        scale: f32,
        origin: (i32, i32),
    ) {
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
        let shapes = &self.scene.shapes;
        renderer::cpu::draw_at(px, w as usize, h as usize, scale, origin, shapes);
        let Some(surf) = surface(&mut self.outs, &mut self.popups, &mut self.window, t) else {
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
        if let Some(surf) = surface(&mut self.outs, &mut self.popups, &mut self.window, t) {
            forget(surf);
        }
        self.draw(t);
        true
    }
}

/// How many buffers a popup animating on the CPU takes before the
/// compositor gives the first back: the settings' first opening faulted in
/// three frames' worth, on sway.
const FRAMES: usize = 3;

/// [`FRAMES`] of the largest monitor, in bytes.
fn warm_bytes<'a>(outputs: impl IntoIterator<Item = &'a Output>) -> usize {
    let frame = |o: &Output| {
        let (w, h) = match o.mode {
            Some(((w, h), _)) => (w as f32, h as f32),
            None => (o.size.0 * o.scale as f32, o.size.1 * o.scale as f32),
        };
        w as usize * h as usize * 4
    };
    outputs.into_iter().map(frame).max().unwrap_or(0) * FRAMES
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
        let Some(surf) = surface(&mut self.outs, &mut self.popups, &mut self.window, t) else {
            return;
        };
        let asked = surf.frame_asked.take();
        let drawn_at = surf.drawn_at;
        // Before the draw, so that a popup or the window at rest asks for no
        // more frames.
        if let On::Popup(output) = on
            && let Some(p) = self.shown_mut(output)
            && popup::applied(p.waits, asked)
        {
            p.waits = None;
        }
        if on == On::Window {
            self.window_frame(asked);
        }
        let due = self
            .app
            .max_fps(on)
            .filter(|fps| *fps > 0.0)
            .zip(drawn_at)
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
                        if let Some(surf) =
                            surface(&mut self.outs, &mut self.popups, &mut self.window, t)
                        {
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
    /// Only the window's matter: a layer surface stays on the monitor it
    /// was made for.
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        ws: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
    ) {
        self.window_crossed(ws, output, true);
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        ws: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
    ) {
        self.window_crossed(ws, output, false);
    }
}

delegate_compositor!(Engine);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::OutputId;

    fn monitor(size: (f32, f32), scale: i32, mode: Option<(i32, i32)>) -> Output {
        Output {
            id: OutputId(1),
            name: None,
            size,
            scale,
            mode: mode.map(|m| (m, 60_000)),
        }
    }

    /// By its mode where it has one, as a turned monitor's lies across, and
    /// otherwise by its logical size at its scale.
    #[test]
    fn the_pool_is_warmed_for_three_frames_of_the_largest_monitor() {
        let upright = monitor((1920.0, 1080.0), 2, Some((3840, 2160)));
        let turned = monitor((1080.0, 1920.0), 1, Some((1080, 1920)));
        let modeless = monitor((1280.0, 720.0), 3, None);
        assert_eq!(warm_bytes([&upright, &turned]), 3 * 3840 * 2160 * 4);
        assert_eq!(warm_bytes([&turned]), 3 * 1080 * 1920 * 4);
        assert_eq!(warm_bytes([&turned, &modeless]), 3 * 3840 * 2160 * 4);
        assert_eq!(warm_bytes([]), 0);
    }
}
