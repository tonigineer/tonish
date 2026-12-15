use std::fmt;
use std::time::Instant;

use calloop::RegistrationToken;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::LayerSurface;
use smithay_client_toolkit::shell::xdg::window::Window;
use wayland_client::protocol::{wl_output, wl_surface};

use super::Engine;
use super::popup::Shown;
use super::scale::{Fractional, Scale};
use super::window::Open;
use crate::app::{On, Output, OutputId, Redraw, SurfaceId, SurfaceSpec};
use crate::gles;

pub(super) struct Surface {
    /// Before `role`, so that it is dropped first: EGL draws into the
    /// wl_surface until its window is gone.
    pub(super) window: Option<gles::Window>,
    /// After `window`, so that it is dropped after it: until the window is
    /// gone, the GPU's thread sets the viewport for each frame it shows.
    pub(super) fractional: Option<Fractional>,
    pub(super) role: Role,
    /// Logical pixels: the buffer is this times [`Surface::scale`].
    pub(super) size: (u32, u32),
    pub(super) configured: bool,
    /// The number of the reshape whose sync it waits for: the latest reshape
    /// since one changed its size. sway configures every layer surface on a
    /// monitor whenever one of them commits a change, maps or goes, from the
    /// state each has committed by then, so a configure that comes before
    /// the compositor answers the sync may have left before the compositor
    /// took the new size, and only the last of them answers the reshape.
    pub(super) reshaped: Option<u64>,
    /// The size the last configure gave while [`Surface::reshaped`] waits.
    pub(super) held: Option<(u32, u32)>,
    /// When the next frame was asked for, from the compositor or from the
    /// loop's idle, while it is on its way: an animation asks for one per
    /// frame rather than one per draw, and a popup's grab waits for a frame
    /// callback asked for after its keyboard changed.
    pub(super) frame_asked: Option<Instant>,
    /// When its last frame was drawn, which
    /// [`App::max_fps`](crate::App::max_fps) counts from.
    pub(super) drawn_at: Option<Instant>,
    /// The timer that draws its next frame once
    /// [`App::max_fps`](crate::App::max_fps) allows it. Any draw cancels it,
    /// so that a surface drawn for another reason, such as the GPU taking
    /// over, goes on with one chain of frames and not two.
    pub(super) timer: Option<RegistrationToken>,
}

pub(super) enum Role {
    Layer {
        layer: LayerSurface,
        spec: SurfaceSpec,
    },
    Popup {
        layer: LayerSurface,
    },
    Window {
        window: Window,
    },
}

impl Surface {
    pub(super) fn new(role: Role, fractional: Option<Fractional>) -> Self {
        Self {
            window: None,
            fractional,
            role,
            size: (0, 0),
            configured: false,
            reshaped: None,
            held: None,
            frame_asked: None,
            drawn_at: None,
            timer: None,
        }
    }

    /// Whether the surface can take `spec` in place: a layer surface's
    /// namespace is fixed, and so is its layer at the protocol version the
    /// engine uses.
    pub(super) fn keeps(&self, spec: &SurfaceSpec) -> bool {
        match &self.role {
            // One that went to the GPU can't come back to the CPU, and one
            // kept off it would need a window: either is a new surface.
            Role::Layer { spec: old, .. } => {
                old.name == spec.name && old.layer == spec.layer && old.gpu == spec.gpu
            }
            Role::Popup { .. } | Role::Window { .. } => false,
        }
    }

    /// `whole` is the output's scale, which a surface without fractional
    /// scaling keeps.
    pub(super) fn scale(&self, whole: i32) -> Scale {
        match &self.fractional {
            Some(f) => f.scale(whole),
            None => Scale::Whole(whole),
        }
    }

    /// Through the window once there is one, so that the commit falls
    /// between the GPU's frames, as [`gles::Window::commit`] needs.
    pub(super) fn commit(&self) {
        let ws = self.role.wl_surface();
        match &self.window {
            Some(window) => window.commit(ws.clone()),
            None => ws.commit(),
        }
    }
}

impl Role {
    pub(super) fn wl_surface(&self) -> &wl_surface::WlSurface {
        match self {
            Role::Layer { layer, .. } => layer.wl_surface(),
            Role::Popup { layer, .. } => layer.wl_surface(),
            Role::Window { window } => window.wl_surface(),
        }
    }

    pub(super) fn wants_gpu(&self) -> bool {
        match self {
            Role::Layer { spec, .. } => spec.gpu,
            Role::Popup { .. } | Role::Window { .. } => true,
        }
    }

    /// The band round its box, in logical pixels, as
    /// [`SurfaceSpec::shade`] has it: top, right, bottom, left.
    pub(super) fn shade(&self) -> (u32, u32, u32, u32) {
        match self {
            Role::Layer { spec, .. } => spec.shade,
            Role::Popup { .. } | Role::Window { .. } => (0, 0, 0, 0),
        }
    }
}

/// A surface by its indices into the outputs and their surfaces, the popup
/// on a monitor, or the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Target {
    Layer(usize, usize),
    Popup(OutputId),
    Window,
}

/// For the log, where the output is a field of its own.
impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Target::Layer(_, si) => write!(f, "{si}"),
            Target::Popup(_) => f.write_str("popup"),
            Target::Window => f.write_str("window"),
        }
    }
}

/// A free function rather than a method, so that it borrows only these
/// three fields and leaves the rest of the engine free.
pub(super) fn surface<'a>(
    outs: &'a mut [Out],
    popups: &'a mut [Shown],
    window: &'a mut Option<Open>,
    t: Target,
) -> Option<&'a mut Surface> {
    match t {
        Target::Layer(oi, si) => outs.get_mut(oi)?.surfaces.get_mut(si),
        Target::Popup(o) => popups
            .iter_mut()
            .find(|p| p.output == o)
            .map(|p| &mut p.surface),
        Target::Window => window.as_mut().map(|w| &mut w.surface),
    }
}

pub(super) struct Out {
    pub(super) info: Output,
    pub(super) wl: wl_output::WlOutput,
    pub(super) surfaces: Vec<Surface>,
    /// The scale the compositor last preferred for a surface on it, in
    /// 120ths, which a new surface starts at. sway tells a surface its scale
    /// before its first configure, but the protocol does not promise that,
    /// and a surface on the GPU that changes scale has its buffers allocated
    /// again.
    pub(super) preferred: Option<u32>,
    /// [`App::zoom`](crate::App::zoom)'s answer when the surfaces were last
    /// asked for, which they were placed at and are drawn at.
    pub(super) zoom: f32,
}

impl Engine {
    pub(super) fn find(&self, t: Target) -> Option<&Surface> {
        match t {
            Target::Layer(oi, si) => self.outs.get(oi)?.surfaces.get(si),
            Target::Popup(o) => self.shown(o).map(|p| &p.surface),
            Target::Window => self.window.as_ref().map(|w| &w.surface),
        }
    }

    pub(super) fn out(&self, id: OutputId) -> Option<(usize, &Out)> {
        self.outs.iter().enumerate().find(|(_, o)| o.info.id == id)
    }

    pub(super) fn target_of(&self, ws: &wl_surface::WlSurface) -> Option<Target> {
        if let Some(p) = self
            .popups
            .iter()
            .find(|p| p.surface.role.wl_surface() == ws)
        {
            return Some(Target::Popup(p.output));
        }
        if (self.window.as_ref()).is_some_and(|w| w.surface.role.wl_surface() == ws) {
            return Some(Target::Window);
        }
        self.outs.iter().enumerate().find_map(|(oi, o)| {
            let si = o.surfaces.iter().position(|s| s.role.wl_surface() == ws)?;
            Some(Target::Layer(oi, si))
        })
    }

    pub(super) fn on_of(&self, t: Target) -> On {
        match t {
            Target::Layer(oi, si) => On::Surface(self.outs[oi].info.id, SurfaceId(si)),
            Target::Popup(o) => On::Popup(o),
            Target::Window => On::Window,
        }
    }

    /// Where a point in logical pixels on the surface `on` is on its box,
    /// which the band of its shade lies round.
    pub(super) fn on_box(&self, on: On, (x, y): (f64, f64)) -> (f64, f64) {
        let shade = match on {
            On::Surface(output, SurfaceId(si)) => (self.out(output))
                .and_then(|(_, o)| o.surfaces.get(si))
                .map_or((0, 0, 0, 0), |s| s.role.shade()),
            On::Popup(_) | On::Window => (0, 0, 0, 0),
        };
        (x - f64::from(shade.3), y - f64::from(shade.0))
    }

    /// The output the surface is on, its size in logical pixels and its
    /// scale, if it can be drawn.
    pub(super) fn drawable(&self, t: Target) -> Option<(usize, (u32, u32), Scale)> {
        let surf = self.find(t)?;
        let oi = self.output_of(t)?;
        let size = surf.size;
        (surf.configured && size.0 > 0 && size.1 > 0)
            .then(|| (oi, size, surf.scale(self.outs[oi].info.scale)))
    }

    pub(super) fn output_of(&self, t: Target) -> Option<usize> {
        self.find(t)?;
        match t {
            Target::Layer(oi, _) => Some(oi),
            Target::Popup(o) => Some(self.out(o)?.0),
            Target::Window => Some(self.out(self.window_output()?)?.0),
        }
    }

    /// How many logical pixels one of the app's takes on the surface `on`,
    /// for where the pointer is on it and for the window's lengths: its
    /// monitor's zoom, and the window's that of the monitor
    /// [`Engine::window_output`] names.
    pub(super) fn zoom(&self, on: On) -> f32 {
        let output = match on {
            On::Surface(output, _) | On::Popup(output) => Some(output),
            On::Window => self.window_output(),
        };
        (output.and_then(|o| self.out(o))).map_or(1.0, |(_, o)| o.zoom)
    }

    /// A zoom of 0, below it or not a number would leave every surface
    /// empty, which is a protocol error.
    pub(super) fn app_zoom(&self, output: OutputId) -> f32 {
        let zoom = self.app.zoom(output);
        if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            1.0
        }
    }

    pub(super) fn targets(&self, redraw: Redraw) -> Vec<Target> {
        let outs: Vec<_> = self
            .outs
            .iter()
            .map(|o| (o.info.id, o.surfaces.len()))
            .collect();
        let popups: Vec<_> = self.popups.iter().map(|p| p.output).collect();
        targets(&outs, &popups, self.window.is_some(), redraw)
    }
}

/// Indices into the outputs and their surfaces, each once, so that a surface
/// asked for twice in one batch is drawn once, the popups on monitors that
/// have one, and the window while there is one. Outputs and surfaces that
/// are gone are left out, because the event that removed them may have come
/// in the same batch, after the app asked.
fn targets(
    outs: &[(OutputId, usize)],
    popups: &[OutputId],
    window: bool,
    redraw: Redraw,
) -> Vec<Target> {
    let mut targets: Vec<_> = match redraw {
        Redraw::Nothing => Vec::new(),
        Redraw::Everything => outs
            .iter()
            .enumerate()
            .flat_map(|(oi, &(_, n))| (0..n).map(move |si| Target::Layer(oi, si)))
            .chain(popups.iter().map(|&o| Target::Popup(o)))
            .chain(window.then_some(Target::Window))
            .collect(),
        Redraw::Surfaces(surfaces) => surfaces
            .into_iter()
            .filter_map(|on| match on {
                On::Surface(id, SurfaceId(si)) => {
                    let oi = outs.iter().position(|&(o, _)| o == id)?;
                    (si < outs[oi].1).then_some(Target::Layer(oi, si))
                }
                On::Popup(o) => popups.contains(&o).then_some(Target::Popup(o)),
                On::Window => window.then_some(Target::Window),
            })
            .collect(),
    };
    targets.sort_unstable();
    targets.dedup();
    targets
}

/// The namespace of the app's surface `name`, or its window's class: every
/// one behind the same prefix, which compositors' rules match with it.
pub(super) fn namespace(name: &str) -> String {
    format!("tonish-{name}")
}

pub(super) fn name(out: &Output) -> &str {
    out.name.as_deref().unwrap_or("unnamed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_every_surface_of_every_output_every_popup_and_the_window() {
        let outs = [(OutputId(7), 2), (OutputId(9), 1)];
        let everything = [
            Target::Layer(0, 0),
            Target::Layer(0, 1),
            Target::Layer(1, 0),
            Target::Popup(OutputId(9)),
            Target::Window,
        ];
        let popups = [OutputId(9)];
        assert_eq!(
            targets(&outs, &popups, true, Redraw::Everything),
            everything
        );
        assert_eq!(
            targets(&outs, &popups, false, Redraw::Everything),
            everything[..4]
        );
        assert_eq!(targets(&outs, &popups, true, Redraw::Nothing), []);
    }

    #[test]
    fn a_surface_asked_for_twice_is_drawn_once() {
        let outs = [(OutputId(7), 2), (OutputId(9), 1)];
        let twice = Redraw::Surfaces(vec![
            On::Surface(OutputId(9), SurfaceId(0)),
            On::Window,
            On::Popup(OutputId(7)),
            On::Surface(OutputId(7), SurfaceId(1)),
            On::Surface(OutputId(9), SurfaceId(0)),
            On::Popup(OutputId(7)),
            On::Window,
        ]);
        let once = [
            Target::Layer(0, 1),
            Target::Layer(1, 0),
            Target::Popup(OutputId(7)),
            Target::Window,
        ];
        assert_eq!(targets(&outs, &[OutputId(7)], true, twice), once);
    }

    #[test]
    fn surfaces_that_are_gone_are_left_out() {
        let outs = [(OutputId(7), 1)];
        let gone = Redraw::Surfaces(vec![
            On::Surface(OutputId(8), SurfaceId(0)),
            On::Surface(OutputId(7), SurfaceId(1)),
            On::Surface(OutputId(7), SurfaceId(0)),
            On::Popup(OutputId(7)),
            On::Window,
        ]);
        assert_eq!(targets(&outs, &[], false, gone), [Target::Layer(0, 0)]);
    }
}
