use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    self, KeyboardInteractivity, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::{delegate_layer, delegate_output};
use tracing::{debug, info};
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};

use super::surface::{Out, Role, Surface, Target, name, surface};
use super::{Engine, zoom};
use crate::app::{Layer, Output, OutputId, SurfaceId, SurfaceSpec};

impl Engine {
    fn add_output(&mut self, wl: wl_output::WlOutput) {
        let Some(info) = self.output_state.info(&wl) else {
            return;
        };
        let out = Output {
            id: OutputId(info.id),
            name: info.name.clone(),
            size: info
                .logical_size
                .map_or((1920.0, 1080.0), |(w, h)| (w as f32, h as f32)),
            // sctk starts at 1, but a compositor sending 0 would make every
            // buffer zero-sized, which is a protocol error.
            scale: info.scale_factor.max(1),
            mode: (info.modes.iter().find(|m| m.current)).map(|m| {
                let (w, h) = m.dimensions;
                // A mode is the panel's own way up, which a monitor turned
                // a quarter round lies across.
                let turned = matches!(
                    info.transform,
                    wl_output::Transform::_90
                        | wl_output::Transform::_270
                        | wl_output::Transform::Flipped90
                        | wl_output::Transform::Flipped270
                );
                (if turned { (h, w) } else { (w, h) }, m.refresh_rate)
            }),
        };
        let specs = self.app.surfaces(&out);
        let zoom = self.app_zoom(out.id);
        info!(
            monitor = %name(&out),
            size = ?out.size,
            scale = out.scale,
            zoom,
            surfaces = specs.len(),
            "monitor added"
        );
        let surfaces = specs
            .into_iter()
            .map(|spec| self.layer(&wl, zoom::surface(spec, zoom)))
            .collect();
        self.outs.push(Out {
            info: out,
            wl,
            surfaces,
            preferred: None,
            zoom,
        });
    }

    /// The popup goes before the surfaces, because its grab may hang from one
    /// of them.
    fn remove_output(&mut self, oi: usize) -> Out {
        self.lose_popup(self.outs[oi].info.id);
        self.outs.remove(oi)
    }

    /// Committed without a buffer, because wlr-layer-shell sends the first
    /// `configure`, which carries the size to draw at, only after such a
    /// commit.
    pub(super) fn layer(&self, wl: &wl_output::WlOutput, spec: SurfaceSpec) -> Surface {
        let level = match spec.layer {
            Layer::Background => wlr_layer::Layer::Background,
            Layer::Bottom => wlr_layer::Layer::Bottom,
            Layer::Top => wlr_layer::Layer::Top,
            Layer::Overlay => wlr_layer::Layer::Overlay,
        };
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layer_shell.create_layer_surface(
            &self.qh,
            surface,
            level,
            Some(format!("tonish-{}", spec.name)),
            Some(wl),
        );
        let fractional = self.fractional(layer.wl_surface(), wl);
        self.place(&layer, &spec);
        // Panels take no keys yet, and any other mode lets them take the
        // keyboard focus away from windows.
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        debug!(name = %spec.name, "surface made");
        Surface::new(Role::Layer { layer, spec }, fractional)
    }

    /// The input region is the whole surface, as by default, or nothing,
    /// which lets every click through.
    fn place(&self, layer: &LayerSurface, spec: &SurfaceSpec) {
        layer.set_anchor(spec.anchor);
        layer.set_size(spec.size.0, spec.size.1);
        layer.set_exclusive_zone(spec.exclusive);
        let m = spec.margin;
        layer.set_margin(m.0, m.1, m.2, m.3);
        let ws = layer.wl_surface();
        if spec.input {
            ws.set_input_region(None);
        } else if let Ok(empty) = Region::new(&self.compositor) {
            ws.set_input_region(Some(empty.wl_region()));
        }
    }

    /// Matches the app's new surfaces to the old ones by their place in the
    /// list, as [`SurfaceId`] does. Surfaces that are gone are destroyed as
    /// they are dropped, and new ones are drawn once the compositor
    /// configures them, as on a first start. The popups go along when
    /// `settings` say the settings changed, since their places come from the
    /// old shape of what they opened from, and otherwise only the grab goes,
    /// when the surface it hangs from is replaced.
    pub(super) fn reshape(&mut self, settings: bool) {
        if settings {
            self.lose_popups();
        }
        let parent = self.grab_parent();
        for oi in 0..self.outs.len() {
            let wl = self.outs[oi].wl.clone();
            let id = self.outs[oi].info.id;
            let specs = self.app.surfaces(&self.outs[oi].info);
            let zoom = self.app_zoom(id);
            self.outs[oi].zoom = zoom;
            let kept = specs.len();
            let mut old = std::mem::take(&mut self.outs[oi].surfaces).into_iter();
            let mut surfaces = Vec::with_capacity(specs.len());
            // The popup is a surface of its own and outlives the one it hangs
            // from, which holds only the grab: the grab goes before that
            // surface does, and is taken again from where the app hangs the
            // popup now. A surface moves among the others as the frame's
            // tiles before it change in number, and comes back as a new one.
            for (si, spec) in specs.into_iter().enumerate() {
                let spec = zoom::surface(spec, zoom);
                let surf = match old.next() {
                    Some(surf) if surf.keeps(&spec) => self.reshape_one(surf, spec),
                    _ => {
                        if parent == Some((id, SurfaceId(si))) {
                            self.drop_grab();
                        }
                        self.layer(&wl, spec)
                    }
                };
                surfaces.push(surf);
            }
            if parent.is_some_and(|(o, SurfaceId(si))| o == id && si >= kept) {
                self.drop_grab();
            }
            self.outs[oi].surfaces = surfaces;
        }
    }

    /// The new state applies with a commit, which the compositor answers with
    /// a configure, and the configure draws the surface at its new size.
    fn reshape_one(&self, mut surf: Surface, spec: SurfaceSpec) -> Surface {
        let Role::Layer { layer, spec: old } = &mut surf.role else {
            return surf;
        };
        if *old == spec {
            return surf;
        }
        self.place(layer, &spec);
        debug!(name = %spec.name, "surface reshaped");
        // A surface that changes size waits for the configure with its new
        // size: the app's redraw, which comes first, would draw the new shape
        // cut to the old size, for a frame and for nothing. One that keeps its
        // size is drawn with the redraw, since compositors such as sway send
        // no configure for a size that stays.
        if resized(surf.size, spec.size) {
            surf.configured = false;
        }
        *old = spec;
        surf.commit();
        surf
    }
}

/// Whether a surface of `size` changes size with the spec's size. Along an
/// axis the spec leaves to the compositor, it counts as staying: the
/// compositor may still change it, as for new margins, and the surface is
/// then drawn twice, but a surface that waited for a configure that never
/// comes would not be drawn at all.
fn resized(size: (u32, u32), spec: (u32, u32)) -> bool {
    (spec.0 > 0 && spec.0 != size.0) || (spec.1 > 0 && spec.1 != size.1)
}

impl OutputHandler for Engine {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.add_output(output);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        let Some(oi) = self.outs.iter().position(|o| o.wl == output) else {
            return;
        };
        info!(monitor = %name(&self.outs[oi].info), "monitor removed");
        self.remove_output(oi);
    }
}

impl LayerShellHandler for Engine {
    /// The compositor closes a layer surface mainly when its output goes
    /// away, so the whole output is dropped instead of a single surface.
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        match self.target_of(layer.wl_surface()) {
            Some(Target::Popup(output)) => self.lose_popup(output),
            Some(Target::Layer(oi, _)) => {
                let out = self.remove_output(oi);
                info!(monitor = %name(&out.info), "surface closed, monitor dropped");
            }
            None => {}
        }
    }

    /// The compositor sends 0 along an axis it leaves to the client, so the
    /// spec's own size stands there. A configure may repeat the size the
    /// surface already has, which is not worth a redraw. sctk has
    /// acknowledged the configure already.
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        let Some(t) = self.target_of(layer.wl_surface()) else {
            return;
        };
        let Some(surf) = surface(&mut self.outs, &mut self.popups, t) else {
            return;
        };
        let size = match &surf.role {
            Role::Layer { spec, .. } => (
                if c.new_size.0 > 0 {
                    c.new_size.0
                } else {
                    spec.size.0
                },
                if c.new_size.1 > 0 {
                    c.new_size.1
                } else {
                    spec.size.1
                },
            ),
            Role::Popup { .. } => c.new_size,
        };
        if surf.configured && surf.size == size {
            return;
        }
        surf.size = size;
        surf.configured = true;
        self.draw(t);
    }
}

delegate_output!(Engine);
delegate_layer!(Engine);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_left_to_the_compositor_counts_as_staying() {
        assert!(resized((1920, 44), (0, 60)));
        assert!(resized((600, 44), (800, 44)));
        assert!(!resized((1920, 44), (0, 44)));
        assert!(!resized((600, 44), (600, 44)));
        // From down the left to along the top: the thickness changes axis.
        assert!(resized((44, 1080), (0, 44)));
    }
}
