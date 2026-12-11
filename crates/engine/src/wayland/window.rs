//! The app's window, an xdg_toplevel beside its layer surfaces: the
//! compositor places and sizes it, and may move it from monitor to monitor,
//! where a layer surface stays on the monitor it was made for. What follows
//! from that is worked out here apart from Wayland: the size a configure
//! comes to, and the monitor whose zoom and scale the window takes.

use std::num::NonZeroU32;
use std::time::Instant;

use smithay_client_toolkit::delegate_xdg_window;
use smithay_client_toolkit::reexports::protocols::xdg::foreign::zv2::client::zxdg_exported_v2::{
    self, ZxdgExportedV2,
};
pub(super) use smithay_client_toolkit::reexports::protocols::xdg::foreign::zv2::client::zxdg_exporter_v2::ZxdgExporterV2;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::xdg::window::{
    Window, WindowConfigure, WindowDecorations, WindowHandler,
};
use tracing::{debug, warn};
use wayland_client::protocol::{wl_output, wl_surface};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};

use super::surface::{Role, Surface, Target, namespace};
use super::{Engine, popup, zoom};
use crate::app::{On, OutputId, WindowMode, WindowSpec};

/// The window while it is open.
pub(super) struct Open {
    /// Before `surface`, so that the export ends before the window does.
    exported: Option<Exported>,
    pub(super) surface: Surface,
    /// What the app last asked for, in logical pixels at `zoom`, which the
    /// window's title, least size and mode were set from.
    spec: WindowSpec,
    /// The size the compositor last configured, 0 along an axis it leaves
    /// to the window, which the least size is held against again as the
    /// zoom changes.
    asked: (u32, u32),
    /// The monitors it is on, in the order it entered them.
    entered: Vec<OutputId>,
    /// The monitor the app was last told it is on.
    told: Option<OutputId>,
    /// The zoom it was last drawn at.
    zoom: f32,
    /// From when it asked to be maximized, until the callback of a frame
    /// asked for since comes, when it asks again. Hyprland drops a maximize
    /// asked before the window maps
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/protocols/XDGShell.cpp#L313-L327>),
    /// and a frame callback comes only once the commit that maps it is
    /// applied. It also swallows the first maximize after a fullscreen
    /// ends, as the echo it expects from clients
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/managers/fullscreen/FullscreenController.cpp#L459-L462>).
    /// Asked again where the first was taken, a window stays as it is.
    pub(super) maximize: Option<Instant>,
}

/// The window exported with xdg-foreign, for another client's dialog to
/// stack above it, as xdg-desktop-portal's file chooser does with the
/// handle as its `parent_window`. Unexported as it is dropped.
struct Exported(ZxdgExportedV2);

impl Drop for Exported {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

/// The size a configure of `asked` comes to, in logical pixels: the spec's
/// own along an axis the compositor leaves to the window, which it sends
/// as 0, and never under the spec's least, nor empty, which is a protocol
/// error.
fn size(asked: (u32, u32), spec: &WindowSpec) -> (u32, u32) {
    let along = |asked: u32, own: u32, least: u32| {
        let length = if asked > 0 { asked } else { own };
        length.max(least).max(1)
    };
    (
        along(asked.0, spec.size.0, spec.least.0),
        along(asked.1, spec.size.1, spec.least.1),
    )
}

/// The monitor a window is on that entered `entered`, in that order, among
/// the monitors `outputs`: the one it entered last that is still there, and
/// the first monitor until it has entered any. A window that spans two
/// monitors has entered both, and takes the later one's zoom whole rather
/// than each monitor's on its part, which no surface can.
fn output(entered: &[OutputId], outputs: &[OutputId]) -> Option<OutputId> {
    (entered.iter().rev())
        .find(|o| outputs.contains(o))
        .or(outputs.first())
        .copied()
}

/// Asks the compositor for `to` in place of `from`. The old state goes
/// first: xdg-shell keeps maximized and fullscreen apart, and a window
/// maximized under its fullscreen returns to maximized when that ends.
fn ask(window: &Window, from: WindowMode, to: WindowMode) {
    match from {
        WindowMode::Normal => {}
        WindowMode::Maximized => window.unset_maximized(),
        WindowMode::Fullscreen => window.unset_fullscreen(),
    }
    match to {
        WindowMode::Normal => {}
        WindowMode::Maximized => window.set_maximized(),
        WindowMode::Fullscreen => window.set_fullscreen(None),
    }
}

impl Engine {
    /// The monitor whose zoom and scale the window takes, as [`output`] has
    /// it, also before the window opens.
    pub(super) fn window_output(&self) -> Option<OutputId> {
        let outputs: Vec<_> = self.outs.iter().map(|o| o.info.id).collect();
        let entered = self.window.as_ref().map_or(&[][..], |w| &w.entered);
        output(entered, &outputs)
    }

    /// Called after every batch of events, after the app has heard of them
    /// all, so that a window opened for a button press opens in the same
    /// batch as the press.
    pub(super) fn update_window(&mut self) {
        let Some(spec) = self.app.window() else {
            if let Some(open) = self.window.take() {
                debug!("window closed");
                self.unexported(open);
            }
            return;
        };
        if self.window.is_none() {
            // The app is told, as of a popup that cannot open, so that it
            // stops asking, and this is logged once for each try.
            if let Err(e) = self.open_window(spec) {
                warn!("the window cannot open: {e}");
                self.app.window_closed();
            }
            return;
        }
        let output = self.window_output();
        let zoom = self.zoom(On::Window);
        let spec = zoom::window(spec, zoom);
        let Some(open) = &mut self.window else {
            return;
        };
        let mut redraw = open.zoom != zoom;
        open.zoom = zoom;
        if open.spec != spec {
            if let Role::Window { window } = &open.surface.role {
                window.set_title(spec.title.clone());
                window.set_min_size(Some(spec.least));
                // Asked only as it changes: each ask is answered with a
                // configure, which draws the window again.
                if spec.mode != open.spec.mode {
                    ask(window, open.spec.mode, spec.mode);
                    open.maximize = None;
                    if spec.mode == WindowMode::Maximized {
                        open.maximize = Some(Instant::now());
                        // For the frame callback it waits for, which a
                        // configure that changes nothing never brings.
                        redraw = true;
                    }
                }
            }
            let sized = size(open.asked, &spec);
            redraw |= open.surface.size != sized;
            open.surface.size = sized;
            open.spec = spec;
            // The least size applies with a commit, which a draw makes too.
            if !redraw {
                open.surface.commit();
            }
        }
        if open.told != output {
            open.told = output;
            // Without fractional scaling, the window takes the whole scale
            // of the monitor it is on, which no event of its own tells.
            redraw = true;
            if let Some(output) = output {
                self.app.window_entered(output);
            }
        }
        if redraw {
            self.draw(Target::Window);
        }
    }

    /// Committed without a buffer, because xdg-shell sends the first
    /// `configure`, which carries the size to draw at, only after such a
    /// commit.
    fn open_window(&mut self, spec: WindowSpec) -> Result<(), &'static str> {
        let xdg = (self.xdg_shell.as_ref()).ok_or("the compositor has no xdg-shell")?;
        // A window is drawn at a monitor's zoom and scale, and the first
        // one's until the compositor says which it is on.
        let out = self.outs.first().ok_or("there is no monitor")?;
        let (first, zoom) = (out.info.id, out.zoom);
        let spec = zoom::window(spec, zoom);
        let surface = self.compositor.create_surface(&self.qh);
        let window = xdg.create_window(surface, WindowDecorations::RequestServer, &self.qh);
        window.set_app_id(namespace(spec.name));
        window.set_title(spec.title.clone());
        window.set_min_size(Some(spec.least));
        ask(&window, WindowMode::Normal, spec.mode);
        let fractional = self.fractional(window.wl_surface(), &out.wl);
        let exported = (self.exporter.as_ref())
            .map(|e| Exported(e.export_toplevel(window.wl_surface(), &self.qh, ())));
        window.commit();
        debug!(
            name = %spec.name,
            mode = ?spec.mode,
            exported = exported.is_some(),
            "window opened"
        );
        let maximize = (spec.mode == WindowMode::Maximized).then(Instant::now);
        self.window = Some(Open {
            exported,
            surface: Surface::new(Role::Window { window }, fractional),
            spec,
            asked: (0, 0),
            entered: Vec::new(),
            told: Some(first),
            zoom,
            maximize,
        });
        self.app.window_entered(first);
        Ok(())
    }

    /// The window came onto the monitor `output`, or with `!entered` left
    /// it. The app hears of the monitor it is on now after the batch, in
    /// [`Engine::update_window`], once for however many it crossed.
    pub(super) fn window_crossed(
        &mut self,
        ws: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
        entered: bool,
    ) {
        let Some(id) = (self.outs.iter().find(|o| &o.wl == output)).map(|o| o.info.id) else {
            return;
        };
        let Some(open) = (self.window.as_mut()).filter(|w| w.surface.role.wl_surface() == ws)
        else {
            return;
        };
        open.entered.retain(|o| *o != id);
        if entered {
            open.entered.push(id);
        }
    }

    /// The callback of a frame of the window's, asked for at `asked`, which
    /// asks to be maximized again once it is the one [`Open::maximize`]
    /// waits for.
    pub(super) fn window_frame(&mut self, asked: Option<Instant>) {
        let Some(open) = &mut self.window else {
            return;
        };
        if open.maximize.is_none() || !popup::applied(open.maximize, asked) {
            return;
        }
        open.maximize = None;
        if let Role::Window { window } = &open.surface.role {
            window.set_maximized();
            debug!("window asks to be maximized");
        }
    }

    /// The monitor `output` went away, which the window is on no longer.
    pub(super) fn window_lost(&mut self, output: OutputId) {
        if let Some(open) = &mut self.window {
            open.entered.retain(|o| *o != output);
        }
    }

    /// Closes a window that EGL has drawn into without the app being told,
    /// so that it opens again after the batch, as the app still asks for
    /// it: its surface can never take a buffer of shared memory again.
    pub(super) fn replace_gpu_window(&mut self) {
        if (self.window.as_ref()).is_some_and(|w| w.surface.window.is_some())
            && let Some(open) = self.window.take()
        {
            self.unexported(open);
        }
    }

    /// The window `open` has gone: the app forgets its handle, which no
    /// longer names it.
    fn unexported(&mut self, open: Open) {
        if open.exported.is_some() {
            self.app.window_exported(None);
        }
    }
}

impl Dispatch<ZxdgExportedV2, ()> for Engine {
    fn event(
        engine: &mut Self,
        exported: &ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let zxdg_exported_v2::Event::Handle { handle } = event else {
            return;
        };
        let ours = (engine.window.as_ref())
            .and_then(|w| w.exported.as_ref())
            .is_some_and(|e| &e.0 == exported);
        if ours {
            debug!(handle = %handle, "window exported");
            engine.app.window_exported(Some(&handle));
        }
    }
}

delegate_noop!(Engine: ignore ZxdgExporterV2);

impl WindowHandler for Engine {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window) {
        let ours =
            |w: &Open| matches!(&w.surface.role, Role::Window { window: own } if own == window);
        if self.window.as_ref().is_some_and(ours) {
            debug!("window asked to close");
            self.app.window_closed();
        }
    }

    /// sctk has acknowledged the configure already. A configure may repeat
    /// the size the window already has, as one that only tells it has the
    /// focus does, which is not worth a redraw.
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        window: &Window,
        c: WindowConfigure,
        _: u32,
    ) {
        let ours = |w: &&mut Open| matches!(&w.surface.role, Role::Window { window: own } if own == window);
        let Some(open) = self.window.as_mut().filter(ours) else {
            return;
        };
        let asked = (
            c.new_size.0.map_or(0, NonZeroU32::get),
            c.new_size.1.map_or(0, NonZeroU32::get),
        );
        open.asked = asked;
        let size = size(asked, &open.spec);
        let surf = &mut open.surface;
        if surf.configured && surf.size == size {
            // xdg_surface applies an acknowledgement with the next commit,
            // and the compositor may hold what the configure changes until
            // then.
            surf.commit();
            return;
        }
        surf.size = size;
        surf.configured = true;
        let scale = (self.drawable(Target::Window)).map_or(1.0, |(_, _, scale)| scale.factor());
        debug!(size = ?size, scale, "window configured");
        self.draw(Target::Window);
    }
}

delegate_xdg_window!(Engine);

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> WindowSpec {
        WindowSpec {
            name: "settings",
            title: "settings".into(),
            size: (980, 700),
            least: (420, 360),
            mode: WindowMode::Normal,
        }
    }

    #[test]
    fn a_configure_of_nothing_takes_the_spec_s_size() {
        assert_eq!(size((0, 0), &spec()), (980, 700));
        // Each axis by itself, as a window tiled in a column is given its
        // width alone.
        assert_eq!(size((1200, 0), &spec()), (1200, 700));
        assert_eq!(size((0, 900), &spec()), (980, 900));
        assert_eq!(size((1200, 900), &spec()), (1200, 900));
    }

    #[test]
    fn no_size_goes_under_the_least() {
        assert_eq!(size((300, 200), &spec()), (420, 360));
        assert_eq!(size((300, 900), &spec()), (420, 900));
        // A spec whose own size is under its least, and one with no least,
        // which must still not come to an empty surface.
        let small = WindowSpec {
            size: (100, 100),
            ..spec()
        };
        assert_eq!(size((0, 0), &small), (420, 360));
        let none = WindowSpec {
            size: (0, 0),
            least: (0, 0),
            ..spec()
        };
        assert_eq!(size((0, 0), &none), (1, 1));
    }

    #[test]
    fn the_window_takes_the_zoom_of_the_monitor_it_entered_last() {
        let outputs = [OutputId(1), OutputId(2), OutputId(3)];
        assert_eq!(output(&[OutputId(2)], &outputs), Some(OutputId(2)));
        // Across two, the later.
        assert_eq!(
            output(&[OutputId(2), OutputId(3)], &outputs),
            Some(OutputId(3))
        );
        // The later one unplugged, the one it is still on.
        assert_eq!(
            output(&[OutputId(2), OutputId(3)], &outputs[..2]),
            Some(OutputId(2))
        );
    }

    #[test]
    fn before_it_enters_any_it_takes_the_first_monitor_s() {
        let outputs = [OutputId(4), OutputId(2)];
        assert_eq!(output(&[], &outputs), Some(OutputId(4)));
        // On none that is left, as after the only one it was on went.
        assert_eq!(output(&[OutputId(9)], &outputs), Some(OutputId(4)));
        assert_eq!(output(&[], &[]), None);
    }
}
