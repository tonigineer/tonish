pub(super) use smithay_client_toolkit::reexports::protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use smithay_client_toolkit::reexports::protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{
    self, WpFractionalScaleV1,
};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use tracing::debug;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop};

use super::Engine;
use super::surface::{Target, name, surface};

/// wp_fractional_scale_v1 sends its scales in 120ths.
const DENOMINATOR: u32 = 120;

/// How a frame's buffer covers its surface. It goes along with the frame to
/// the thread that commits it, because the two have to be committed together.
pub(crate) enum Scale {
    /// The output's own, as wl_surface.set_buffer_scale: without fractional
    /// scaling, a compositor at 1.5 asks for 2 and shrinks the buffer itself.
    Whole(i32),
    /// In 120ths, with the buffer at scale 1 and the viewport stretching it
    /// over the logical size, as wp_fractional_scale_v1 has clients do.
    Fraction(u32, WpViewport),
}

impl Scale {
    pub(crate) fn factor(&self) -> f32 {
        match self {
            Scale::Whole(s) => *s as f32,
            Scale::Fraction(n, _) => *n as f32 / DENOMINATOR as f32,
        }
    }

    /// Physical pixels for a size in logical ones.
    pub(crate) fn pixels(&self, (w, h): (u32, u32)) -> (i32, i32) {
        match self {
            Scale::Whole(s) => (w as i32 * s, h as i32 * s),
            Scale::Fraction(n, _) => (fraction(w, *n), fraction(h, *n)),
        }
    }

    /// For the commit that carries the buffer, before it. A viewport gets its
    /// destination with every frame, rather than once per configure, since
    /// the frame drawn for the old size may still be on its way.
    pub(crate) fn apply(&self, ws: &WlSurface, (w, h): (u32, u32)) {
        match self {
            Scale::Whole(s) => ws.set_buffer_scale(*s),
            Scale::Fraction(_, viewport) => viewport.set_destination(w as i32, h as i32),
        }
    }
}

/// Rounded half away from zero, as the protocol rounds a toplevel's size.
/// In whole numbers, because in a float a scale such as 17/12 is a little
/// short, and 6 × 17/12, which is 8.5, would round down. At least 1, because
/// a compositor may prefer a scale below a half, and an empty buffer is a
/// protocol error.
fn fraction(length: u32, n: u32) -> i32 {
    let px =
        (u64::from(length) * u64::from(n) + u64::from(DENOMINATOR / 2)) / u64::from(DENOMINATOR);
    i32::try_from(px).unwrap_or(i32::MAX).max(1)
}

/// A surface's side of fractional scaling, which every surface has where the
/// compositor offers both wp_fractional_scale_v1 and wp_viewporter.
pub(super) struct Fractional {
    viewport: WpViewport,
    fractional_scale: WpFractionalScaleV1,
    /// In 120ths, from [`Out::preferred`](super::surface::Out::preferred)
    /// until the compositor says. `None` leaves the output's whole scale.
    preferred: Option<u32>,
}

impl Fractional {
    pub(super) fn scale(&self, whole: i32) -> Scale {
        Scale::Fraction(self.n(whole), self.viewport.clone())
    }

    fn n(&self, whole: i32) -> u32 {
        self.preferred.unwrap_or(whole.unsigned_abs() * DENOMINATOR)
    }
}

impl Drop for Fractional {
    fn drop(&mut self) {
        self.fractional_scale.destroy();
        self.viewport.destroy();
    }
}

impl Engine {
    /// `None` unless the compositor offers both protocols, which leaves the
    /// surface at the output's whole scale.
    pub(super) fn fractional(&self, ws: &WlSurface, on: &WlOutput) -> Option<Fractional> {
        let (Some(manager), Some(viewporter)) = (&self.fractional_scales, &self.viewporter) else {
            return None;
        };
        Some(Fractional {
            viewport: viewporter.get_viewport(ws, &self.qh, ()),
            fractional_scale: manager.get_fractional_scale(ws, &self.qh, ws.clone()),
            preferred: self
                .outs
                .iter()
                .find(|o| &o.wl == on)
                .and_then(|o| o.preferred),
        })
    }

    /// Redraws only for a scale that differs from the one the surface was
    /// drawn at, which a monitor at a whole scale such as 2 repeats when the
    /// compositor first says.
    fn preferred_scale(&mut self, ws: &WlSurface, n: u32) {
        // A 0, which the protocol does not rule out, would make every buffer
        // one pixel.
        if n == 0 {
            return;
        }
        let Some(t) = self.target_of(ws) else {
            return;
        };
        let Some(oi) = self.output_of(t) else {
            return;
        };
        // The window may lie mostly on another monitor than the one it
        // entered last, whose scale its own then is not.
        if t != Target::Window {
            self.outs[oi].preferred = Some(n);
        }
        let whole = self.outs[oi].info.scale;
        let Some(f) = surface(&mut self.outs, &mut self.popups, &mut self.window, t)
            .and_then(|s| s.fractional.as_mut())
        else {
            return;
        };
        let before = f.n(whole);
        f.preferred = Some(n);
        if before == n {
            return;
        }
        debug!(
            monitor = %name(&self.outs[oi].info),
            surface = %t,
            scale = n as f32 / DENOMINATOR as f32,
            "scale changed"
        );
        self.draw(t);
    }
}

/// The surface is the user data, so that the event finds it as frames do,
/// whatever came and went meanwhile.
impl Dispatch<WpFractionalScaleV1, WlSurface> for Engine {
    fn event(
        engine: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        ws: &WlSurface,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            engine.preferred_scale(ws, scale);
        }
    }
}

delegate_noop!(Engine: ignore WpFractionalScaleManagerV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_rounds_half_away_from_zero() {
        // 1.5, 1.25 and 4/3.
        assert_eq!(fraction(44, 180), 66);
        assert_eq!(fraction(2560, 180), 3840);
        assert_eq!(fraction(45, 150), 56);
        assert_eq!(fraction(1440, 160), 1920);
        assert_eq!(fraction(3, 180), 5);
        assert_eq!(fraction(6, 170), 9);
        assert_eq!(fraction(5, 150), 6);
    }

    #[test]
    fn a_buffer_is_never_empty() {
        assert_eq!(fraction(1, 1), 1);
        assert_eq!(fraction(1, 59), 1);
    }
}
