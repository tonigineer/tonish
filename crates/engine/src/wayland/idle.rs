use smithay_client_toolkit::reexports::protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};
use tracing::{debug, warn};
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{QueueHandle, delegate_noop};

use super::Engine;

/// The idle inhibitors on the app's layer surfaces while [`App::awake`]
/// answers `true`.
///
/// [`App::awake`]: crate::App::awake
pub(super) struct Idle {
    /// `None` on a compositor without idle-inhibit-unstable-v1.
    manager: Option<ZwpIdleInhibitManagerV1>,
    held: Vec<Inhibitor>,
    /// Whether the missing manager has been logged, which happens once.
    warned: bool,
}

/// Destroyed as it is dropped, which ends its hold on the monitor.
struct Inhibitor {
    surface: WlSurface,
    inhibitor: ZwpIdleInhibitorV1,
}

impl Drop for Inhibitor {
    fn drop(&mut self) {
        self.inhibitor.destroy();
    }
}

impl Idle {
    pub(super) fn bind(globals: &GlobalList, qh: &QueueHandle<Engine>) -> Self {
        Self {
            manager: globals.bind(qh, 1..=1, ()).ok(),
            held: Vec::new(),
            warned: false,
        }
    }

    /// The manager, where the compositor offers one, for an app that asks
    /// to stay awake. Without it, the first ask is logged, rather than
    /// every batch of events.
    fn manager(&mut self) -> Option<ZwpIdleInhibitManagerV1> {
        if self.manager.is_none() && !self.warned {
            warn!("the compositor offers no idle inhibitor, so it may still idle");
            self.warned = true;
        }
        self.manager.clone()
    }
}

impl Engine {
    /// Every layer surface rather than one per monitor: the compositor
    /// honours an inhibitor only while its surface is visible, and a window
    /// may cover the bar but not the frame's edges.
    pub(super) fn follow_awake(&mut self) {
        let awake = self.app.awake();
        if !awake && self.idle.held.is_empty() {
            return;
        }
        let Some(manager) = self.idle.manager() else {
            return;
        };
        let surfaces: Vec<&WlSurface> = (self.outs.iter())
            .flat_map(|o| &o.surfaces)
            .map(|s| s.role.wl_surface())
            .collect();
        let held: Vec<&WlSurface> = self.idle.held.iter().map(|i| &i.surface).collect();
        let (gain, lose) = changes(awake, &surfaces, &held);
        if gain.is_empty() && lose.is_empty() {
            return;
        }
        let gained: Vec<Inhibitor> = (gain.into_iter())
            .map(|i| Inhibitor {
                surface: surfaces[i].clone(),
                inhibitor: manager.create_inhibitor(surfaces[i], &self.qh, ()),
            })
            .collect();
        let kept = (std::mem::take(&mut self.idle.held).into_iter().enumerate())
            .filter(|(i, _)| !lose.contains(i))
            .map(|(_, held)| held);
        self.idle.held = kept.chain(gained).collect();
        debug!(count = self.idle.held.len(), "idle inhibitors");
    }
}

/// The surfaces that gain an inhibitor, as indices into `surfaces`, and
/// those that lose theirs, as indices into `held`, the surfaces that have
/// one. A surface that is gone loses its inhibitor whatever `awake` says,
/// since its wl_surface is destroyed with it.
fn changes<K: PartialEq>(awake: bool, surfaces: &[K], held: &[K]) -> (Vec<usize>, Vec<usize>) {
    let gain = (0..surfaces.len())
        .filter(|&i| awake && !held.contains(&surfaces[i]))
        .collect();
    let lose = (0..held.len())
        .filter(|&i| !awake || !surfaces.contains(&held[i]))
        .collect();
    (gain, lose)
}

delegate_noop!(Engine: ignore ZwpIdleInhibitManagerV1);
delegate_noop!(Engine: ignore ZwpIdleInhibitorV1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_has_an_inhibitor_while_the_app_stays_awake() {
        assert_eq!(changes(true, &[1, 2, 3], &[]), (vec![0, 1, 2], vec![]));
        assert_eq!(changes(true, &[1, 2, 3], &[3, 1, 2]), (vec![], vec![]));
    }

    #[test]
    fn a_surface_that_comes_while_awake_gets_one_and_one_that_goes_drops_it() {
        // 2 went, and 4 came.
        assert_eq!(changes(true, &[1, 3, 4], &[1, 2, 3]), (vec![2], vec![1]));
    }

    #[test]
    fn none_is_kept_once_the_app_stops() {
        assert_eq!(changes(false, &[1, 2], &[1, 2]), (vec![], vec![0, 1]));
        assert_eq!(changes(false, &[1, 2], &[]), (vec![], vec![]));
    }

    #[test]
    fn without_the_manager_it_says_so_once() {
        let mut idle = Idle {
            manager: None,
            held: Vec::new(),
            warned: false,
        };
        assert_eq!(idle.manager(), None);
        assert!(idle.warned, "logged");
    }
}
