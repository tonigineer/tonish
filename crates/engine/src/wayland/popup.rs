use std::time::Instant;

use renderer::InlayId;

use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
pub(super) use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use smithay_client_toolkit::reexports::protocols::xdg::shell::client::xdg_positioner::{
    Anchor as PopupAnchor, Gravity,
};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shell::xdg::XdgPositioner;
use smithay_client_toolkit::shell::xdg::popup::{Popup, PopupConfigure, PopupHandler};
use smithay_client_toolkit::{delegate_xdg_popup, delegate_xdg_shell};
use tracing::{debug, warn};
use wayland_client::protocol::wl_shm;
use wayland_client::{Connection, QueueHandle, delegate_noop};

use super::inlay::Inlay;
use super::surface::{Role, Surface, Target, name, namespace};
use super::{Engine, zoom};
use crate::app::{OutputId, PopupSpec, SurfaceId};

/// A popup open on a monitor.
pub(super) struct Shown {
    pub(super) output: OutputId,
    /// The inlays its frames cut out, before `surface`, so that each goes
    /// while the surface it hangs under is still there.
    pub(super) inlays: Vec<Inlay>,
    /// The ids its frames cut out that got no inlay: the app named no
    /// painter for them, or heard that they failed. Each is asked for once
    /// while the popup is open, where an inlay that goes as its cutout does
    /// comes again with it.
    pub(super) asked: Vec<InlayId>,
    pub(super) surface: Surface,
    /// From when it opened or changed whether it takes the keyboard, until
    /// the callback of a frame asked for since comes, by when the compositor
    /// has applied that change: its grab waits for that.
    ///
    /// The commit alone is not enough on Hyprland. It applies a commit whose
    /// buffer the GPU drew only once the GPU's fences signal
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/protocols/core/Compositor.cpp#L197-L219>),
    /// but starts a grab the moment it is asked for
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/protocols/XDGShell.cpp#L83-L86>),
    /// and a layer surface whose keyboard turns exclusive, or that maps
    /// taking the keyboard, ends a grab already there
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/desktop/view/LayerSurface.cpp#L419-L436>).
    /// A frame callback is sent only once its commit is applied, and the
    /// commits before it.
    pub(super) waits: Option<Instant>,
}

/// Whether the change a popup has waited for since `waits` is applied by
/// the time the frame callback asked for at `asked` comes, or the window's
/// map, which [`Open::maximize`](super::window::Open::maximize) waits for:
/// one asked for before the change may come with a commit before it.
pub(super) fn applied(waits: Option<Instant>, asked: Option<Instant>) -> bool {
    waits.is_none_or(|since| asked.is_some_and(|asked| asked >= since))
}

impl Engine {
    /// Called after every batch of events, after the app has heard of them
    /// all, so that a popup opened for a button press opens in the same
    /// batch as the press.
    pub(super) fn update_popups(&mut self) {
        let wanted: Vec<_> = (self.app.popups().into_iter())
            .map(|spec| {
                let zoom = self.out(spec.parent.0).map_or(1.0, |(_, o)| o.zoom);
                zoom::popup(spec, zoom)
            })
            .collect();
        if wanted != self.wanted {
            self.grab_failed = false;
            // Whether a press asked for the grab can be told only in the
            // batch the app asks for it in: the grab starts frames later,
            // after the keyboard's entry into the popup.
            let grab_on = |specs: &[PopupSpec]| specs.iter().find(|s| s.grab).map(|s| s.parent.0);
            if grab_on(&wanted).is_some() && grab_on(&wanted) != grab_on(&self.wanted) {
                self.grab_pressed = self.pressed_now;
            }
            let before = std::mem::replace(&mut self.wanted, wanted.clone());
            let gone: Vec<_> = (self.popups.iter())
                .map(|p| p.output)
                .filter(|&o| !wanted.iter().any(|s| s.parent.0 == o))
                .collect();
            // The app asked for this, so it is not told.
            for output in gone {
                self.close_popup(output);
            }
            for spec in wanted {
                let was = before.iter().find(|b| b.parent.0 == spec.parent.0);
                self.change_popup(was.cloned(), spec);
            }
        }
        self.take_grab();
    }

    pub(super) fn shown(&self, output: OutputId) -> Option<&Shown> {
        self.popups.iter().find(|p| p.output == output)
    }

    pub(super) fn shown_mut(&mut self, output: OutputId) -> Option<&mut Shown> {
        self.popups.iter_mut().find(|p| p.output == output)
    }

    /// What the app last asked for on this monitor.
    pub(super) fn spec(&self, output: OutputId) -> Option<PopupSpec> {
        self.wanted.iter().find(|s| s.parent.0 == output).cloned()
    }

    fn grabs(&self, output: OutputId) -> bool {
        self.grab.as_ref().is_some_and(|g| g.output == output)
    }

    pub(super) fn grab_parent(&self) -> Option<(OutputId, SurfaceId)> {
        let g = self.grab.as_ref()?;
        Some(self.spec(g.output)?.parent)
    }

    /// The grab, once the popup is on the screen and has the keyboard: a
    /// grab keeps the keyboard where it is as it starts, and sway lets no
    /// surface take it while the grab lasts, so a grab taken before the
    /// popup could take the keyboard leaves Escape with some window, and
    /// on Hyprland, the keyboard taken after the grab began ends the grab
    /// (see [`Shown::waits`]).
    ///
    /// It names the press the popup opened for, a few frames old by then,
    /// or for a popup opened without one, the keyboard's entry into it as it
    /// mapped. xdg-shell asks for a press or a key, and neither compositor
    /// reads the serial: Hyprland's grab request starts the grab
    /// (<https://github.com/hyprwm/Hyprland/blob/v0.57.2/src/protocols/XDGShell.cpp#L83-L86>),
    /// and wlroots refuses only a popup already mapped, another seat, or
    /// one not on top
    /// (<https://sources.debian.org/data/main/w/wlroots/0.20.2-1/types/xdg_shell/wlr_xdg_popup.c>).
    fn take_grab(&mut self) {
        let Some(spec) = self.wanted.iter().find(|s| s.grab).cloned() else {
            return;
        };
        if !self.app.popup_grab()
            || self.grab.is_some()
            || self.grab_failed
            || self.shown(spec.parent.0).is_none_or(|p| p.waits.is_some())
            || !self.drawn(spec.parent)
        {
            return;
        }
        if let Err(e) = self.open_grab(&spec) {
            warn!("the popup cannot hear of clicks outside it: {e}");
            self.grab_failed = true;
            return;
        }
        let on = if self.grab_pressed { "press" } else { "key" };
        debug!(on = %on, "popup grabbed");
        self.popup_input(&spec);
    }

    /// Whether the surface the popup hangs from has been on the screen: a
    /// grab hangs from a mapped surface only, and one made again as the
    /// settings change is not yet.
    fn drawn(&self, (output, SurfaceId(si)): (OutputId, SurfaceId)) -> bool {
        self.out(output)
            .and_then(|(_, o)| o.surfaces.get(si))
            .is_some_and(|s| s.drawn_at.is_some())
    }

    /// Lets go of the grab while its popup stays open, before the surface it
    /// hangs from goes, and gives the popup back its own input meanwhile.
    pub(super) fn drop_grab(&mut self) {
        let Some(g) = self.grab.take() else {
            return;
        };
        self.grab_failed = false;
        if let Some(spec) = self.spec(g.output) {
            self.popup_input(&spec);
        }
    }

    /// The popup on `spec`'s monitor as `spec` has it, where `before` is what
    /// the app asked for there before.
    fn change_popup(&mut self, before: Option<PopupSpec>, spec: PopupSpec) {
        let output = spec.parent.0;
        let had_grab = self.grabs(output);
        // The popup is a surface of its own over the monitor: it opens again
        // only for another place or size. The surface it hangs from, which
        // moves as the settings change the bar, holds only the grab, which
        // is taken again from there, so that the popup never blinks.
        let moved = (before.as_ref()).is_none_or(|b| (b.at, b.size) != (spec.at, spec.size));
        let rehung = (before.as_ref())
            .is_some_and(|b| (b.parent, b.parent_at) != (spec.parent, spec.parent_at));
        if rehung && !moved && had_grab {
            self.grab = None;
            self.grab_failed = false;
        }
        let opened = self.shown(output).is_none() || moved;
        if opened {
            if self.grabs(output) {
                self.grab = None;
            }
            self.popups.retain(|p| p.output != output);
            if let Err(e) = self.open_popup(&spec) {
                warn!("cannot open a popup: {e}");
                self.app.popup_closed(output);
                return;
            }
        }
        if !spec.grab && self.grabs(output) {
            self.grab = None;
        }
        let keyboard_changed =
            (before.as_ref()).is_none_or(|b| (b.grab, b.on_demand) != (spec.grab, spec.on_demand));
        if !opened
            && keyboard_changed
            && let Some(p) = self.shown_mut(output)
            && let Role::Popup { layer, .. } = &p.surface.role
        {
            // Applied with the commit in popup_input; the grab waits for the
            // callback of a frame after it.
            layer.set_keyboard_interactivity(keyboard(&spec));
            p.waits = Some(Instant::now());
        }
        // Only when it changed: a card that comes to rest changes the spec
        // at every frame, but its input region only as it moves, and each
        // change commits two surfaces.
        let input = before.as_ref().is_none_or(|b| b.input != spec.input);
        if opened || input || keyboard_changed || had_grab != self.grabs(output) {
            self.popup_input(&spec);
        }
        if !opened && keyboard_changed && spec.grab {
            // A frame for the grab to wait for, which a card at rest
            // wouldn't draw.
            self.draw(Target::Popup(output));
        }
    }

    fn open_popup(&mut self, spec: &PopupSpec) -> Result<(), String> {
        let (_, out) = self.out(spec.parent.0).ok_or("its monitor is gone")?;
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layer_shell.create_layer_surface(
            &self.qh,
            surface,
            Layer::Overlay,
            Some(namespace("popup")),
            Some(&out.wl),
        );
        // From the monitor's own corner, past the room other surfaces keep.
        layer.set_anchor(Anchor::TOP | Anchor::LEFT);
        layer.set_exclusive_zone(-1);
        layer.set_margin(spec.at.1, 0, 0, spec.at.0);
        layer.set_size(spec.size.0, spec.size.1);
        layer.set_keyboard_interactivity(keyboard(spec));
        let fractional = self.fractional(layer.wl_surface(), &out.wl);
        layer.commit();
        debug!(
            monitor = %name(&out.info),
            at = ?spec.at,
            size = ?spec.size,
            "popup opened"
        );
        let surface = Surface::new(Role::Popup { layer }, fractional);
        self.popups.push(Shown {
            output: spec.parent.0,
            inlays: Vec::new(),
            asked: Vec::new(),
            surface,
            waits: Some(Instant::now()),
        });
        Ok(())
    }

    /// A transparent xdg_popup exactly over the popup, which holds the
    /// compositor's grab, which a click outside ends. The popup the app
    /// draws can't hold it, because a layer surface can't take a grab. It
    /// takes the pointer for the popup too, where the popup does, since
    /// Hyprland lets only the grab's own surface have it during the grab, a
    /// layer surface's popup having no parent there. As large as the popup,
    /// so that a drag whose input is the whole popup never leaves it: sway
    /// ends a drag that leaves the grab's surface, holding on to no surface
    /// during a grab.
    fn open_grab(&mut self, spec: &PopupSpec) -> Result<(), String> {
        let (w, h) = (spec.size.0 as i32, spec.size.1 as i32);
        let pressed = self.grab_pressed;
        let named = if pressed {
            self.pressed.clone()
        } else {
            self.keyed.clone().or_else(|| self.pressed.clone())
        };
        let (seat, serial) = named.ok_or("no press or key to take it from")?;
        let xdg = self
            .xdg_shell
            .as_ref()
            .ok_or("the compositor has no xdg-shell")?;
        let (output, si) = (spec.parent.0, spec.parent.1.0);
        let (_, out) = self.out(output).ok_or("its monitor is gone")?;
        let Some(Role::Layer {
            layer,
            spec: parent,
        }) = out.surfaces.get(si).map(|s| &s.role)
        else {
            return Err("the surface it hangs from is gone".into());
        };
        // Exactly there, without sliding or flipping it, so that the
        // pointer's place on it maps back onto the popup. From the corner of
        // the parent's surface, which its shade lies past its box.
        let (top, _, _, left) = parent.shade;
        let positioner = XdgPositioner::new(xdg).map_err(|e| e.to_string())?;
        positioner.set_size(w.max(1), h.max(1));
        positioner.set_anchor_rect(
            spec.at.0 - spec.parent_at.0 + left as i32,
            spec.at.1 - spec.parent_at.1 + top as i32,
            1,
            1,
        );
        positioner.set_anchor(PopupAnchor::TopLeft);
        positioner.set_gravity(Gravity::BottomRight);
        let surface = self.compositor.create_surface(&self.qh);
        let popup = Popup::from_surface(None, &positioner, &self.qh, surface, xdg)
            .map_err(|e| e.to_string())?;
        layer.get_popup(popup.xdg_popup());
        let viewport = self
            .viewporter
            .as_ref()
            .map(|v| v.get_viewport(popup.wl_surface(), &self.qh, ()));
        // Before the first commit, which the protocol requires of a grab.
        popup.xdg_popup().grab(&seat, serial);
        popup.wl_surface().commit();
        self.grab = Some(Grab {
            output,
            viewport,
            popup,
            size: (w.max(1), h.max(1)),
            mapped: false,
            pressed,
        });
        Ok(())
    }

    /// The parts of the popup that take the pointer go to the grab's
    /// surface while it holds the grab, and the popup's own lets every click
    /// through to it; an empty region lets them through to what is under it.
    pub(super) fn popup_input(&mut self, spec: &PopupSpec) {
        let output = spec.parent.0;
        let Some(shown) = self.shown(output) else {
            return;
        };
        let (Ok(part), Ok(none)) = (Region::new(&self.compositor), Region::new(&self.compositor))
        else {
            return;
        };
        for &(x, y, w, h) in &spec.input {
            part.add(x, y, w, h);
        }
        let region = match self.grab.as_ref().filter(|g| g.output == output) {
            Some(g) => {
                let ws = g.popup.wl_surface();
                ws.set_input_region(Some(part.wl_region()));
                ws.commit();
                // Until its first buffer maps it, the grab's surface takes
                // nothing, and a click let through would land on what is
                // under the popup, which ends the grab as a click outside.
                if g.mapped { &none } else { &part }
            }
            None => &part,
        };
        let surf = &shown.surface;
        surf.role
            .wl_surface()
            .set_input_region(Some(region.wl_region()));
        surf.commit();
    }

    /// Whether there was a popup on this monitor to close.
    pub(super) fn close_popup(&mut self, output: OutputId) -> bool {
        if self.grabs(output) {
            self.grab = None;
        }
        let before = self.popups.len();
        self.popups.retain(|p| p.output != output);
        let closed = self.popups.len() < before;
        if closed {
            debug!("popup closed");
        }
        closed
    }

    /// Closes the popup on this monitor without the app asking, as when its
    /// parent goes away, and tells the app.
    pub(super) fn lose_popup(&mut self, output: OutputId) {
        if self.close_popup(output) {
            self.app.popup_closed(output);
        }
    }

    /// As [`Engine::lose_popup`], every popup.
    pub(super) fn lose_popups(&mut self) {
        drop(self.part_popups());
    }

    /// As [`Engine::lose_popups`], but the popups' surfaces go only as the
    /// caller drops what this returns. The grab goes at once: the surface it
    /// hangs from may go before them, and sway rearranges nothing as an
    /// xdg_popup goes.
    pub(super) fn part_popups(&mut self) -> Vec<Shown> {
        let popups = std::mem::take(&mut self.popups);
        for p in &popups {
            if self.grabs(p.output) {
                self.grab = None;
            }
            debug!("popup closed");
            self.app.popup_closed(p.output);
        }
        popups
    }
}

/// The popup's own layer surface takes the keyboard while it holds the
/// grab. The grab doesn't give it: it keeps keys going to the surface that
/// had them, and on sway that is never the bar, a layer surface that takes
/// no keyboard, so Escape would reach some window instead.
fn keyboard(spec: &PopupSpec) -> KeyboardInteractivity {
    if spec.grab {
        KeyboardInteractivity::Exclusive
    } else if spec.on_demand {
        KeyboardInteractivity::OnDemand
    } else {
        KeyboardInteractivity::None
    }
}

/// The grab's surface, the monitor of the popup it is over, and its size in
/// logical pixels, the popup's.
pub(super) struct Grab {
    pub(super) output: OutputId,
    /// Before `popup`, so that it goes first, before its surface.
    viewport: Option<WpViewport>,
    pub(super) popup: Popup,
    size: (i32, i32),
    /// It has a buffer, so that it takes the pointer.
    pub(super) mapped: bool,
    /// A press took it, rather than the keyboard.
    pub(super) pressed: bool,
}

impl Drop for Grab {
    fn drop(&mut self) {
        if let Some(v) = &self.viewport {
            v.destroy();
        }
    }
}

impl PopupHandler for Engine {
    /// Transparent, in a buffer of shared memory: it never changes, and the
    /// GPU need not know of it.
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        popup: &Popup,
        _: PopupConfigure,
    ) {
        let Some(g) = self.grab.as_mut().filter(|g| &g.popup == popup) else {
            return;
        };
        // One pixel stretched over it, where the compositor can stretch it,
        // rather than a buffer as large as the monitor.
        let (w, h) = g.size;
        let (bw, bh) = match &g.viewport {
            Some(v) => {
                v.set_destination(w, h);
                (1, 1)
            }
            None => (w, h),
        };
        let Ok((buffer, px)) = self
            .pool
            .create_buffer(bw, bh, bw * 4, wl_shm::Format::Argb8888)
        else {
            return;
        };
        px.fill(0);
        let ws = popup.wl_surface();
        if buffer.attach_to(ws).is_ok() {
            ws.damage_buffer(0, 0, bw, bh);
        }
        ws.commit();
        // Its clicks move over to it in the commits after the one that
        // maps it, which the compositor applies in order.
        let first = !std::mem::replace(&mut g.mapped, true);
        let output = g.output;
        if first && let Some(spec) = self.spec(output) {
            self.popup_input(&spec);
        }
    }

    /// The compositor ends the grab on a click outside the app's surfaces.
    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        if let Some(g) = self.grab.take_if(|g| &g.popup == popup) {
            debug!("popup dismissed");
            self.app.popup_dismissed();
            // The popup takes the pointer itself again.
            if let Some(spec) = self.spec(g.output) {
                self.popup_input(&spec);
            }
        }
    }
}

delegate_xdg_shell!(Engine);
delegate_xdg_popup!(Engine);
delegate_noop!(Engine: ignore WpViewporter);
delegate_noop!(Engine: ignore WpViewport);

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_popup_takes_the_keyboard_while_it_grabs_and_when_clicked_while_it_stays() {
        let spec = |grab, on_demand| PopupSpec {
            parent: (OutputId(1), SurfaceId(0)),
            at: (0, 0),
            size: (560, 400),
            grab,
            on_demand,
            input: vec![(0, 0, 560, 400)],
            parent_at: (0, 0),
        };
        assert_eq!(
            keyboard(&spec(true, false)),
            KeyboardInteractivity::Exclusive
        );
        assert_eq!(
            keyboard(&spec(false, true)),
            KeyboardInteractivity::OnDemand
        );
        assert_eq!(keyboard(&spec(false, false)), KeyboardInteractivity::None);
    }

    #[test]
    fn a_popup_s_keyboard_counts_as_applied_at_a_frame_asked_for_after_it() {
        let changed = Instant::now();
        assert!(applied(Some(changed), Some(changed)));
        assert!(applied(
            Some(changed),
            Some(changed + Duration::from_millis(7))
        ));
    }

    /// Its commit, and so its callback, may come before the keyboard's
    /// change reached the compositor.
    #[test]
    fn a_frame_asked_for_before_the_keyboard_changed_does_not_end_the_wait() {
        let asked = Instant::now();
        let changed = asked + Duration::from_millis(3);
        assert!(!applied(Some(changed), Some(asked)));
        assert!(
            !applied(Some(changed), None),
            "nor a frame asked for by no one"
        );
    }

    #[test]
    fn a_popup_that_waits_for_nothing_is_applied() {
        assert!(applied(None, None));
        assert!(applied(None, Some(Instant::now())));
    }
}
