use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::output::{OutputHandler, OutputInfo, OutputState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    self, KeyboardInteractivity, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::{delegate_layer, delegate_output};
use tracing::{debug, info};
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};

use super::surface::{Out, Role, Surface, Target, name, namespace, surface};
use super::{Engine, zoom};
use crate::app::{Layer, Output, OutputId, SurfaceId, SurfaceSpec};

impl Engine {
    fn add_output(&mut self, wl: wl_output::WlOutput) {
        let Some(info) = self.output_state.info(&wl) else {
            return;
        };
        let out = describe(&info);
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
        let id = self.outs[oi].info.id;
        self.lose_popup(id);
        self.window_lost(id);
        let out = self.outs.remove(oi);
        self.app.output_removed(id);
        out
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
            Some(namespace(spec.name)),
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
    /// when the surface it hangs from is replaced. The popups' surfaces go
    /// once the kept surfaces have committed.
    pub(super) fn reshape(&mut self, settings: bool) {
        // sway rearranges a monitor's layer surfaces as one of them goes,
        // from the state each has committed by then, and a bar told its old
        // size before its reshape's commit would take that for the answer to
        // the reshape, and draw its new look cut to it.
        let closed = if settings {
            self.part_popups()
        } else {
            Vec::new()
        };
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
            let mut fresh = Vec::new();
            // The popup is a surface of its own and outlives the one it hangs
            // from, which holds only the grab: the grab goes before that
            // surface does, and is taken again from where the app hangs the
            // popup now. A surface moves among the others as the frame's
            // tiles before it change in number, and comes back as a new one.
            for (si, spec) in specs.into_iter().enumerate() {
                let spec = zoom::surface(spec, zoom);
                let surf = match old.next() {
                    Some(surf) if stays(surf.keeps(&spec), spec.layer, &mut fresh) => {
                        self.reshape_one(surf, spec)
                    }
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
        drop(closed);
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
        // size is drawn with the redraw: sway configures every layer surface
        // on a monitor whenever it rearranges the monitor, but `configure`
        // ignores a configure that repeats a configured surface's size.
        if resized(surf.size, spec.size) {
            surf.configured = false;
        }
        *old = spec;
        surf.commit();
        surf
    }
}

/// Whether a surface stays at its place in the list, where it `keeps` to
/// its new spec, `fresh` holding the layers a surface before it was made
/// anew on. Surfaces on one layer stack in the order they were made, so
/// once one is made anew, those after it on its layer are too: the list's
/// order stays the stacking order, which keeps the monitor's corners over a
/// bar whose surface a failed GPU replaced.
fn stays(keeps: bool, layer: Layer, fresh: &mut Vec<Layer>) -> bool {
    let stays = keeps && !fresh.contains(&layer);
    if !stays {
        fresh.push(layer);
    }
    stays
}

/// The monitor as the app sees it, from what sctk has gathered of it.
fn describe(info: &OutputInfo) -> Output {
    Output {
        id: OutputId(info.id),
        name: info.name.clone(),
        size: info
            .logical_size
            .map_or((1920.0, 1080.0), |(w, h)| (w as f32, h as f32)),
        // sctk starts at 1, but a compositor sending 0 would make every
        // buffer zero-sized, which is a protocol error.
        scale: info.scale_factor.max(1),
        mode: (info.modes.iter().find(|m| m.current))
            .map(|m| (mode(m.dimensions, info.transform), m.refresh_rate)),
    }
}

/// A mode is the panel's own way up, which a monitor turned a quarter round
/// lies across.
fn mode((w, h): (i32, i32), transform: wl_output::Transform) -> (i32, i32) {
    let turned = matches!(
        transform,
        wl_output::Transform::_90
            | wl_output::Transform::_270
            | wl_output::Transform::Flipped90
            | wl_output::Transform::Flipped270
    );
    if turned { (h, w) } else { (w, h) }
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

    /// The app is asked for every monitor's surfaces again, rather than
    /// for this one's alone: the others come back as they were and keep
    /// their surfaces without a commit, and one way of reshaping is simpler
    /// than two.
    fn update_output(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        let Some(oi) = self.outs.iter().position(|o| o.wl == output) else {
            return;
        };
        let Some(info) = self.output_state.info(&output) else {
            return;
        };
        let out = describe(&info);
        // sway sends `done` for changes the app never hears of too, such as
        // of the monitor's position.
        if out == self.outs[oi].info {
            return;
        }
        info!(
            monitor = %name(&out),
            size = ?out.size,
            scale = out.scale,
            "monitor changed"
        );
        self.outs[oi].info = out;
        self.reshape(false);
    }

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
            Some(Target::Window) | None => {}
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
        let Some(surf) = surface(&mut self.outs, &mut self.popups, &mut self.window, t) else {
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
            Role::Popup { .. } | Role::Window { .. } => c.new_size,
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
    fn a_surface_made_anew_makes_those_after_it_on_its_layer_anew_too() {
        let mut fresh = Vec::new();
        let places = [
            (true, Layer::Top),
            (false, Layer::Top),
            (true, Layer::Overlay),
            (true, Layer::Top),
        ];
        let kept = places.map(|(keeps, layer)| stays(keeps, layer, &mut fresh));
        assert_eq!(kept, [true, false, true, false]);
    }

    #[test]
    fn a_length_left_to_the_compositor_counts_as_staying() {
        assert!(resized((1920, 44), (0, 60)));
        assert!(resized((600, 44), (800, 44)));
        assert!(!resized((1920, 44), (0, 44)));
        assert!(!resized((600, 44), (600, 44)));
        // From down the left to along the top: the thickness changes axis.
        assert!(resized((44, 1080), (0, 44)));
    }

    #[test]
    fn a_mode_turned_a_quarter_round_lies_across() {
        use wl_output::Transform;
        for t in [
            Transform::_90,
            Transform::_270,
            Transform::Flipped90,
            Transform::Flipped270,
        ] {
            assert_eq!(mode((3840, 2160), t), (2160, 3840), "{t:?}");
        }
    }

    #[test]
    fn a_mode_upright_keeps_its_way_up() {
        use wl_output::Transform;
        for t in [
            Transform::Normal,
            Transform::_180,
            Transform::Flipped,
            Transform::Flipped180,
        ] {
            assert_eq!(mode((3840, 2160), t), (3840, 2160), "{t:?}");
        }
    }
}
