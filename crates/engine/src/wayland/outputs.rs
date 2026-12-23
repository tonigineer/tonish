use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::output::{OutputHandler, OutputInfo, OutputState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    self, Anchor, KeyboardInteractivity, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use smithay_client_toolkit::{delegate_layer, delegate_output};
use tracing::{debug, info};
use wayland_client::protocol::wl_callback::{self, WlCallback};
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, Dispatch, QueueHandle};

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
            .map(|spec| self.layer(&wl, zoom::centred(zoom::surface(spec, zoom), out.size)))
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

    fn place(&self, layer: &LayerSurface, spec: &SurfaceSpec) {
        let g = geometry(spec);
        layer.set_anchor(spec.anchor);
        layer.set_size(g.size.0, g.size.1);
        layer.set_exclusive_zone(g.exclusive);
        let m = g.margin;
        layer.set_margin(m.0, m.1, m.2, m.3);
        let ws = layer.wl_surface();
        match g.input {
            Clicks::Everywhere => ws.set_input_region(None),
            Clicks::Within(x, y, w, h) => {
                if let Ok(region) = Region::new(&self.compositor) {
                    region.add(x, y, w, h);
                    ws.set_input_region(Some(region.wl_region()));
                }
            }
            Clicks::Except((x, y, w, h), (hx, hy, hw, hh)) => {
                if let Ok(region) = Region::new(&self.compositor) {
                    region.add(x, y, w, h);
                    region.subtract(hx, hy, hw, hh);
                    ws.set_input_region(Some(region.wl_region()));
                }
            }
            Clicks::Nowhere => {
                if let Ok(empty) = Region::new(&self.compositor) {
                    ws.set_input_region(Some(empty.wl_region()));
                }
            }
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
        // from the state each has committed by then: the popups' surfaces go
        // after the kept ones have committed, so that the configures sway
        // sends as they go carry the new sizes.
        let closed = if settings {
            self.part_popups()
        } else {
            Vec::new()
        };
        let parent = self.grab_parent();
        self.reshapes += 1;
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
                let screen = self.outs[oi].info.size;
                let spec = zoom::centred(zoom::surface(spec, zoom), screen);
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
        self.conn.display().sync(&self.qh, Reshape(self.reshapes));
    }

    /// The compositor has answered the sync of reshape `n`, and with it every
    /// commit before it. sway configures a surface as it handles the
    /// surface's commit, so the last configure that came for a surface
    /// waiting for it is the answer. One whose configure is still to come
    /// takes the next, from a compositor that configures after it answers.
    pub(super) fn answered(&mut self, n: u64) {
        for oi in 0..self.outs.len() {
            for si in 0..self.outs[oi].surfaces.len() {
                let surf = &mut self.outs[oi].surfaces[si];
                if surf.reshaped.is_none_or(|r| r > n) {
                    continue;
                }
                surf.reshaped = None;
                if let Some(size) = surf.held.take() {
                    surf.size = size;
                    surf.configured = true;
                    self.draw(Target::Layer(oi, si));
                }
            }
        }
    }

    /// The new state applies with a commit, which the compositor answers with
    /// a configure, and a surface that changes size is drawn at its new size
    /// from that configure, which [`Engine::answered`] tells apart from the
    /// ones sent before the compositor took the new size.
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
        // ignores a configure that repeats a configured surface's size. One
        // still waiting for an earlier reshape waits for this one's sync
        // instead, whatever its size: an edit undone within a round trip puts
        // it back at the size it was drawn at, and the earlier sync's answer
        // would release it at the first edit's size. The configure it holds
        // stays held, since sway sends none for a commit that leaves its
        // layer state as it was.
        if surf.reshaped.is_some() || resized(surf.size, geometry(&spec).size) {
            surf.configured = false;
            surf.reshaped = Some(self.reshapes);
        }
        *old = spec;
        surf.commit();
        surf
    }
}

/// A layer surface's state as the compositor takes it, from the spec the app
/// gave, zoomed already, with the band [`SurfaceSpec::shade`] adds.
#[derive(Debug, PartialEq)]
pub(super) struct Geometry {
    pub(super) size: (u32, u32),
    pub(super) margin: (i32, i32, i32, i32),
    pub(super) exclusive: i32,
    pub(super) input: Clicks,
}

/// Where a surface takes the pointer, on the surface.
#[derive(Debug, PartialEq)]
pub(super) enum Clicks {
    Everywhere,
    /// x, y, width and height, as wl_region takes them.
    Within(i32, i32, i32, i32),
    /// Within the first box, but for the second, each as [`Clicks::Within`]
    /// gives its box.
    Except((i32, i32, i32, i32), (i32, i32, i32, i32)),
    Nowhere,
}

/// The surface grown by the band on each side: its size along each axis the
/// spec gives a length on, and its margin shrunk by as much on each edge it
/// is anchored to, the only edges a margin moves it from. The protocol
/// measures a positive exclusive zone from the anchored
/// edge in surface-local coordinates, and adds the margin to it
/// (wlr-layer-shell's `set_exclusive_zone` and `set_margin`), so the zone
/// grows by the band on that edge, and the room windows keep ends where it
/// did. The surface takes the pointer only on its box, and not on the part
/// of it [`SurfaceSpec::through`] lets clicks through.
pub(super) fn geometry(spec: &SurfaceSpec) -> Geometry {
    let (st, sr, sb, sl) = spec.shade;
    let a = spec.anchor;
    let grown = |length: u32, near: u32, far: u32| match length {
        0 => 0,
        n => n + near + far,
    };
    let size = (grown(spec.size.0, sl, sr), grown(spec.size.1, st, sb));
    let (mt, mr, mb, ml) = spec.margin;
    let less = |m: i32, edge: Anchor, s: u32| if a.contains(edge) { m - s as i32 } else { m };
    let margin = (
        less(mt, Anchor::TOP, st),
        less(mr, Anchor::RIGHT, sr),
        less(mb, Anchor::BOTTOM, sb),
        less(ml, Anchor::LEFT, sl),
    );
    let zone_band = zone_side(a).map_or(0, |i| [st, sr, sb, sl][i]);
    let exclusive = match spec.exclusive {
        e if e > 0 => e + zone_band as i32,
        e => e,
    };
    // A length the compositor gives is not known yet: the region runs on
    // past the surface's end, which the compositor cuts it to.
    let unknown = i32::MAX / 4;
    let length = |n: u32| if n == 0 { unknown } else { n as i32 };
    let (bl, bt) = (sl as i32, st as i32);
    let within = (bl, bt, length(spec.size.0), length(spec.size.1));
    let input = match (spec.input, spec.shade, spec.through) {
        (false, _, _) => Clicks::Nowhere,
        (true, _, Some((x, y, w, h))) => Clicks::Except(within, (x + bl, y + bt, w, h)),
        (true, (0, 0, 0, 0), None) => Clicks::Everywhere,
        (true, _, None) => Clicks::Within(within.0, within.1, within.2, within.3),
    };
    Geometry {
        size,
        margin,
        exclusive,
        input,
    }
}

/// The side of a layer surface the compositor keeps its exclusive zone
/// along, in the protocol's order, from 0 for the top to 3 for the left:
/// the one of an axis the surface is anchored to alone, while it spans the
/// other axis or keeps off both its edges. None for one anchored otherwise,
/// which keeps no zone.
pub(super) fn zone_side(a: Anchor) -> Option<usize> {
    let spans = |start: Anchor, end: Anchor| a.contains(start) == a.contains(end);
    let alone = |start: Anchor, end: Anchor, (i, j): (usize, usize)| match (
        a.contains(start),
        a.contains(end),
    ) {
        (true, false) => Some(i),
        (false, true) => Some(j),
        _ => None,
    };
    match (
        alone(Anchor::TOP, Anchor::BOTTOM, (0, 2)),
        alone(Anchor::LEFT, Anchor::RIGHT, (3, 1)),
    ) {
        (Some(i), _) if spans(Anchor::LEFT, Anchor::RIGHT) => Some(i),
        (_, Some(i)) if spans(Anchor::TOP, Anchor::BOTTOM) => Some(i),
        _ => None,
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
            Role::Layer { spec, .. } => {
                let asked = geometry(spec).size;
                (
                    if c.new_size.0 > 0 {
                        c.new_size.0
                    } else {
                        asked.0
                    },
                    if c.new_size.1 > 0 {
                        c.new_size.1
                    } else {
                        asked.1
                    },
                )
            }
            Role::Popup { .. } | Role::Window { .. } => c.new_size,
        };
        if surf.reshaped.is_some() {
            surf.held = Some(size);
            return;
        }
        if surf.configured && surf.size == size {
            return;
        }
        surf.size = size;
        surf.configured = true;
        self.draw(t);
    }
}

/// The number of the reshape whose sync it is.
pub(super) struct Reshape(u64);

impl Dispatch<WlCallback, Reshape> for Engine {
    fn event(
        engine: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        reshape: &Reshape,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            engine.answered(reshape.0);
        }
    }
}

delegate_output!(Engine);
delegate_layer!(Engine);

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface keeping a room of 44, as a bar does, with `shade` round
    /// it.
    fn shaded(
        anchor: Anchor,
        size: (u32, u32),
        margin: (i32, i32, i32, i32),
        shade: (u32, u32, u32, u32),
    ) -> SurfaceSpec {
        SurfaceSpec {
            name: "panel",
            layer: Layer::Top,
            anchor,
            size,
            exclusive: 44,
            margin,
            shade,
            input: true,
            through: None,
            gpu: true,
            logical: false,
        }
    }

    /// A bar 600 long and 44 thick, a gap of 10 off the middle of the top,
    /// its shadow 7 past it above and at each end, and 11 below.
    #[test]
    fn a_shade_grows_the_surface_and_keeps_clicks_to_its_box() {
        let bar = shaded(Anchor::TOP, (600, 44), (10, 0, 0, 0), (7, 7, 11, 7));
        let g = geometry(&bar);
        assert_eq!((g.size, g.margin.0), ((614, 62), 3));
        assert_eq!(g.input, Clicks::Within(7, 7, 600, 44));
        // Along the axis the compositor gives its length, the clicks run
        // on to wherever the surface ends.
        let across = Anchor::TOP | Anchor::LEFT | Anchor::RIGHT;
        let g = geometry(&shaded(across, (0, 44), (0, 0, 0, 0), (0, 0, 11, 0)));
        assert_eq!(g.size, (0, 55));
        assert!(matches!(g.input, Clicks::Within(0, 0, w, 44) if w > 100_000));
        let figures = SurfaceSpec {
            input: false,
            ..bar
        };
        assert_eq!(geometry(&figures).input, Clicks::Nowhere);
    }

    /// Cut out of the box, where the box takes the clicks, and shifted by
    /// the band as the box is; without clicks, there is nothing to cut.
    #[test]
    fn a_part_let_through_is_cut_out_of_the_clicks() {
        let strip = Some((0, 0, 600, 10));
        let bar = SurfaceSpec {
            through: strip,
            ..shaded(Anchor::TOP, (600, 44), (10, 0, 0, 0), (0, 0, 0, 0))
        };
        let want = Clicks::Except((0, 0, 600, 44), (0, 0, 600, 10));
        assert_eq!(geometry(&bar).input, want);
        let banded = SurfaceSpec {
            shade: (7, 7, 11, 7),
            ..bar.clone()
        };
        let want = Clicks::Except((7, 7, 600, 44), (7, 7, 600, 10));
        assert_eq!(geometry(&banded).input, want);
        let figures = SurfaceSpec {
            input: false,
            ..bar
        };
        assert_eq!(geometry(&figures).input, Clicks::Nowhere);
    }

    /// The protocol measures a zone from the surface's anchored edge, and
    /// adds the margin there to it, so the zone grows by as much as that
    /// margin shrinks, and windows keep the room they kept.
    #[test]
    fn a_shade_on_the_anchored_edge_moves_the_margin_and_keeps_the_room() {
        let across = Anchor::TOP | Anchor::LEFT | Anchor::RIGHT;
        let top = shaded(across, (0, 44), (10, 0, 0, 0), (7, 0, 11, 0));
        let g = geometry(&top);
        assert_eq!((g.margin.0, g.exclusive), (3, 51));
        let down = Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM;
        let g = geometry(&shaded(down, (44, 0), (0, 0, 0, 10), (0, 11, 0, 7)));
        assert_eq!((g.size, g.margin.3, g.exclusive), ((62, 0), 3, 51));
        // A band on the far side leaves the zone as it was, and so does a
        // surface that keeps no room.
        let bottom = Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT;
        let g = geometry(&shaded(bottom, (0, 44), (0, 0, 0, 0), (7, 0, 0, 0)));
        assert_eq!((g.margin.2, g.exclusive), (0, 44));
        let floating = SurfaceSpec {
            exclusive: -1,
            ..top
        };
        assert_eq!(geometry(&floating).exclusive, -1);
    }

    #[test]
    fn without_a_shade_the_geometry_is_as_before() {
        let surfaces = [
            (
                Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
                (0, 44),
                (4, 0, 0, 0),
            ),
            (Anchor::TOP, (600, 44), (10, 0, 0, 0)),
            (Anchor::LEFT, (44, 300), (0, 0, 0, 6)),
            (Anchor::empty(), (84, 32), (0, 0, 0, 0)),
        ];
        for (anchor, size, margin) in surfaces {
            let spec = shaded(anchor, size, margin, (0, 0, 0, 0));
            let want = Geometry {
                size,
                margin,
                exclusive: 44,
                input: Clicks::Everywhere,
            };
            assert_eq!(geometry(&spec), want, "{anchor:?}");
            let figures = SurfaceSpec {
                input: false,
                ..spec
            };
            assert_eq!(geometry(&figures).input, Clicks::Nowhere);
        }
    }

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
