//! A popup's inlays: a desynchronised subsurface of the popup's surface,
//! under it, for each inlay its frames cut out, at the cutout's box, which
//! an [`inlay::Thread`] draws into with the app's painter. Which ids gain
//! and lose an inlay, and where each goes, are worked out apart from
//! Wayland, in [`changes`] and [`place`], so that they are tested without a
//! compositor, as `idle.rs` does.
//!
//! An inlay's place is set on the thread that commits the popup's frame,
//! just before the commit, as the viewport's size is: a subsurface's
//! position is the parent's state and applies with its commit, so the
//! inlay moves in the same frame as its card. Its size and its view apply
//! with the inlay's own commits, a frame later at most.

use std::sync::Arc;

use renderer::InlayId;
use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::delegate_subcompositor;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use tracing::{debug, warn};
use wayland_client::protocol::{wl_subsurface::WlSubsurface, wl_surface::WlSurface};

use super::Engine;
use super::gpu::GlesState;
use super::scale::Scale;
use crate::app::OutputId;
use crate::gles::Display;
use crate::inlay::{self, Shape, View};
use crate::wayland::Gpu;

/// One of a popup's inlays, as the engine holds it.
pub(super) struct Inlay {
    pub(super) id: InlayId,
    /// Before the surfaces, which it draws into until it has ended.
    thread: inlay::Thread,
    viewport: Option<WpViewport>,
    subsurface: WlSubsurface,
    surface: WlSurface,
    place: Place,
}

impl Drop for Inlay {
    /// The thread first, which stops the painter and lets go of its EGL
    /// window, and only then the surfaces, which a window must not outlive.
    fn drop(&mut self) {
        if !self.thread.end() {
            return;
        }
        if let Some(v) = &self.viewport {
            v.destroy();
        }
        self.subsurface.destroy();
        self.surface.destroy();
        debug!(id = ?self.id, "inlay gone");
    }
}

/// How an inlay's pixels lie on the monitor's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pixels {
    /// Through a viewport, at a scale in 120ths, as wp_fractional_scale_v1
    /// gives it, or a whole one times 120.
    Fraction(u32),
    /// At the output's whole scale, on a compositor without wp_viewporter.
    Whole(i32),
}

/// wp_fractional_scale_v1's denominator.
const DENOMINATOR: u32 = 120;

impl Pixels {
    /// The logical pixels from one edge on whole physical pixels to the
    /// next: 2 at 1.5, 4 at 1.25, 1 at a whole scale.
    fn step(self) -> i32 {
        match self {
            Pixels::Fraction(n) => (DENOMINATOR / gcd(n.max(1), DENOMINATOR)) as i32,
            Pixels::Whole(_) => 1,
        }
    }

    /// Physical pixels for a length in logical ones that is a whole number
    /// of [`Pixels::step`]s, which makes it exact.
    fn physical(self, length: i32) -> i32 {
        match self {
            Pixels::Fraction(n) => length * n as i32 / DENOMINATOR as i32,
            Pixels::Whole(s) => length * s,
        }
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Where an inlay goes: its subsurface's position on the popup, in logical
/// pixels, and its buffer and view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub(super) at: (i32, i32),
    pub(super) shape: Shape,
}

/// Where `inlay` goes on a popup whose corner is `corner` on its monitor,
/// `monitor` large, in logical pixels, its scene drawn at `zoom` logical
/// pixels to the app's, with its pixels as `pixels` has them. `None` where
/// nothing of it shows on the monitor.
///
/// Each edge lies on whole physical pixels, as a margin's does
/// (`architecture.md`, "Zoom"), so that the buffer maps onto the monitor
/// one to one, rounded outward, so that the inlay fills its cutout to the
/// edge, the card above covering the little it reaches past. What the
/// scene's window hides, and what lies past the monitor, is cut off rather
/// than squeezed in: Hyprland squeezes a subsurface that reaches past the
/// monitor's right or bottom edge into the monitor
/// (<https://github.com/hyprwm/Hyprland/issues/9117>).
pub(super) fn place(
    inlay: &renderer::Inlay,
    zoom: f32,
    pixels: Pixels,
    corner: (i32, i32),
    monitor: (f32, f32),
) -> Option<Place> {
    let k = pixels.step();
    let out = |v: f32, from: i32, up: bool| {
        let v = (v * zoom + from as f32) / k as f32;
        (if up { v.ceil() } else { v.floor() }) as i32 * k
    };
    let snapped = |[p0, p1]: [renderer::Point; 2]| {
        [
            out(p0.x, corner.0, false),
            out(p0.y, corner.1, false),
            out(p1.x, corner.0, true),
            out(p1.y, corner.1, true),
        ]
    };
    let whole = snapped(inlay.rect);
    let shown = snapped(inlay.shown);
    let inward = |v: f32| (v / k as f32).floor() as i32 * k;
    let shown = [
        shown[0].max(whole[0]).max(0),
        shown[1].max(whole[1]).max(0),
        shown[2].min(whole[2]).min(inward(monitor.0)),
        shown[3].min(whole[3]).min(inward(monitor.1)),
    ];
    let [x0, y0, x1, y1] = whole;
    if shown[2] <= shown[0] || shown[3] <= shown[1] || x1 <= x0 || y1 <= y0 {
        return None;
    }
    let buffer = (pixels.physical(x1 - x0), pixels.physical(y1 - y0));
    Some(match pixels {
        Pixels::Fraction(_) => {
            let (w, h) = (shown[2] - shown[0], shown[3] - shown[1]);
            let source = [
                pixels.physical(shown[0] - x0),
                pixels.physical(shown[1] - y0),
                pixels.physical(w),
                pixels.physical(h),
            ];
            Place {
                at: (shown[0] - corner.0, shown[1] - corner.1),
                shape: Shape {
                    buffer,
                    view: View::Cut {
                        source,
                        destination: (w, h),
                    },
                },
            }
        }
        // Without wp_viewporter nothing can cut it, so it shows whole.
        Pixels::Whole(s) => Place {
            at: (x0 - corner.0, y0 - corner.1),
            shape: Shape {
                buffer,
                view: View::Whole(s),
            },
        },
    })
}

/// The ids a frame cuts out, `cut`, that gain an inlay: those that neither
/// have one, in `held`, nor got none before, in `asked`. And those that
/// lose theirs, as indices into `held`: the ones the frame no longer cuts
/// out.
pub(super) fn changes(
    cut: &[InlayId],
    held: &[InlayId],
    asked: &[InlayId],
) -> (Vec<InlayId>, Vec<usize>) {
    let mut gain: Vec<InlayId> = Vec::new();
    for id in cut {
        if !held.contains(id) && !asked.contains(id) && !gain.contains(id) {
            gain.push(*id);
        }
    }
    let lose = (0..held.len())
        .filter(|&i| !cut.contains(&held[i]))
        .collect();
    (gain, lose)
}

/// Whether an inlay can show now, by the GPU's state.
enum Room {
    /// On the GPU's display.
    Shows(Arc<Display>),
    /// The GPU is on its way, and every surface is drawn again once it
    /// runs, which asks again.
    Later,
    /// Never, for this reason.
    Never(&'static str),
}

/// The room `gles` leaves an inlay, with `gpu` as the command line or
/// [`App::cpu_only`](crate::App::cpu_only) last set it.
fn room(gles: &GlesState, gpu: Gpu) -> Room {
    match gles {
        GlesState::Running(thread) => match &thread.display {
            Some(display) => Room::Shows(Arc::clone(display)),
            None => Room::Later,
        },
        GlesState::Starting(_) => Room::Later,
        GlesState::NotStarted if gpu == Gpu::Enabled => Room::Later,
        GlesState::NotStarted => Room::Never("the GPU is off"),
        GlesState::Failed => Room::Never("the GPU failed"),
    }
}

impl Engine {
    /// The inlays of the popup on `output` as a frame of it cuts them out,
    /// `cut`, on a monitor `monitor` large at `zoom` and `scale`. Each id
    /// newly cut out gains an inlay where the GPU runs and the app names a
    /// painter for it, and waits for a later frame while the GPU is on its
    /// way; otherwise it isn't asked for again while the popup is open, and
    /// the app hears that it failed, unless it named no painter. Each id no
    /// longer cut out loses its inlay, and each kept takes its new place.
    /// Returns where every inlay is, for the frame's commit.
    pub(super) fn follow_inlays(
        &mut self,
        output: OutputId,
        cut: &[renderer::Inlay],
        zoom: f32,
        scale: &Scale,
        monitor: (f32, f32),
    ) -> Vec<(WlSubsurface, (i32, i32))> {
        let Some(corner) = self.spec(output).map(|s| s.at) else {
            return Vec::new();
        };
        let pixels = match (&self.viewporter, scale) {
            (Some(_), s) => Pixels::Fraction((s.factor() * DENOMINATOR as f32).round() as u32),
            (None, Scale::Whole(s)) => Pixels::Whole(*s),
            (None, Scale::Fraction(n, _)) => Pixels::Whole(n.div_ceil(DENOMINATOR) as i32),
        };
        let places: Vec<(InlayId, Place)> = (cut.iter())
            .filter_map(|i| Some((i.id, place(i, zoom, pixels, corner, monitor)?)))
            .collect();
        let ids: Vec<InlayId> = places.iter().map(|(id, _)| *id).collect();
        let room = room(&self.gles, self.gpu);
        let Some(shown) = self.popups.iter_mut().find(|p| p.output == output) else {
            return Vec::new();
        };
        let held: Vec<InlayId> = shown.inlays.iter().map(|i| i.id).collect();
        let (gain, lose) = changes(&ids, &held, &shown.asked);
        let mut k = 0;
        shown.inlays.retain(|_| {
            k += 1;
            !lose.contains(&(k - 1))
        });
        for (id, place) in &places {
            if let Some(held) = shown.inlays.iter_mut().find(|i| i.id == *id)
                && held.place != *place
            {
                if held.place.shape != place.shape {
                    held.thread.reshape(place.shape);
                }
                held.place = *place;
            }
        }
        let parent = shown.surface.role.wl_surface().clone();
        for id in gain {
            let Some(&(_, place)) = places.iter().find(|(i, _)| *i == id) else {
                continue;
            };
            let made = match &room {
                // Asked again at the frame drawn once the GPU runs.
                Room::Later => continue,
                Room::Never(why) => Err((*why).to_owned()),
                Room::Shows(display) => {
                    let Some(painter) = self.app.painter(id) else {
                        // The app's own to know of: it named no painter.
                        if let Some(shown) = self.shown_mut(output) {
                            shown.asked.push(id);
                        }
                        continue;
                    };
                    self.make_inlay(display, &parent, id, place, painter)
                }
            };
            match made {
                Ok(inlay) => {
                    debug!(id = ?id, at = ?place.at, buffer = ?place.shape.buffer, "inlay made");
                    if let Some(shown) = self.shown_mut(output) {
                        shown.inlays.push(inlay);
                    }
                }
                Err(e) => {
                    if let Some(shown) = self.shown_mut(output) {
                        shown.asked.push(id);
                    }
                    warn!(id = ?id, "inlay could not show: {e}");
                    self.app.inlay_failed(id);
                }
            }
        }
        (self.shown(output).into_iter())
            .flat_map(|p| &p.inlays)
            .map(|i| (i.subsurface.clone(), i.place.at))
            .collect()
    }

    /// A subsurface under the popup's `parent` at `place`, which takes no
    /// input, and the thread that draws it with `painter`.
    fn make_inlay(
        &self,
        display: &Arc<Display>,
        parent: &WlSurface,
        id: InlayId,
        place: Place,
        painter: Arc<dyn crate::app::Painter>,
    ) -> Result<Inlay, String> {
        let subcompositor = (self.subcompositor.as_ref())
            .ok_or("the compositor has no subsurfaces (wl_subcompositor)")?;
        let (subsurface, surface) = subcompositor.create_subsurface(parent.clone(), &self.qh);
        // Applied with the popup's commit, which carries the frame that
        // cut it out.
        subsurface.place_below(parent);
        subsurface.set_desync();
        subsurface.set_position(place.at.0, place.at.1);
        // Clicks on the inlay go to the popup over it, where its input
        // region takes them, and elsewhere to what is under the popup, as
        // clicks on the rest of it do.
        if let Ok(none) = Region::new(&self.compositor) {
            surface.set_input_region(Some(none.wl_region()));
        }
        let viewport = (self.viewporter.as_ref()).map(|v| v.get_viewport(&surface, &self.qh, ()));
        let thread = inlay::Thread::start(
            Arc::clone(display),
            surface.clone(),
            viewport.clone(),
            painter,
            place.shape,
        );
        match thread {
            Ok(thread) => Ok(Inlay {
                id,
                thread,
                viewport,
                subsurface,
                surface,
                place,
            }),
            Err(e) => {
                if let Some(v) = &viewport {
                    v.destroy();
                }
                subsurface.destroy();
                surface.destroy();
                Err(e)
            }
        }
    }

    /// Asked after every batch of events: each inlay whose thread failed
    /// goes, and the app hears of it, once, as the popup doesn't make it
    /// again.
    pub(super) fn reap_inlays(&mut self) {
        let mut failed = Vec::new();
        for p in &mut self.popups {
            let before = failed.len();
            p.inlays.retain(|i| match i.thread.failed() {
                Some(e) => {
                    failed.push((i.id, e));
                    false
                }
                None => true,
            });
            // Not made again while the frames still cut them out.
            p.asked.extend(failed[before..].iter().map(|(id, _)| *id));
        }
        for (id, e) in failed {
            warn!(id = ?id, "inlay could not show: {e}");
            self.app.inlay_failed(id);
        }
    }
}

delegate_subcompositor!(Engine);

#[cfg(test)]
mod tests {
    use super::*;
    use renderer::Point;

    fn inlay(id: InlayId, [x0, y0, x1, y1]: [f32; 4]) -> renderer::Inlay {
        let rect = [Point::new(x0, y0), Point::new(x1, y1)];
        renderer::Inlay {
            id,
            rect,
            shown: rect,
        }
    }

    const MONITOR: (f32, f32) = (1920.0, 1080.0);

    #[test]
    fn an_inlay_lies_on_whole_physical_pixels_at_a_fractional_scale() {
        let cut = inlay(InlayId::new(), [10.3, 20.6, 110.2, 76.9]);
        // At 1.5, every other logical pixel's edge is a physical one's,
        // rounded outward, from the popup at (101, 50).
        let p = place(&cut, 1.0, Pixels::Fraction(180), (101, 50), MONITOR).unwrap();
        assert_eq!(p.at, (9, 20));
        assert_eq!(
            p.shape,
            Shape {
                buffer: (153, 87),
                view: View::Cut {
                    source: [0, 0, 153, 87],
                    destination: (102, 58),
                },
            }
        );
        // At 1.25, every fourth, the scene drawn at a zoom of 2.
        let p = place(&cut, 2.0, Pixels::Fraction(150), (0, 0), MONITOR).unwrap();
        assert_eq!(p.at, (20, 40));
        assert_eq!(p.shape.buffer, (255, 145));
        // Without a viewport, at the monitor's whole scale.
        let p = place(&cut, 1.0, Pixels::Whole(2), (101, 50), MONITOR).unwrap();
        assert_eq!(p.at, (10, 20));
        assert_eq!(p.shape.buffer, (202, 114));
        assert_eq!(p.shape.view, View::Whole(2));
    }

    #[test]
    fn an_inlay_past_the_monitor_s_edge_is_cut_to_it() {
        let cut = inlay(InlayId::new(), [0.0, 0.0, 200.0, 112.5]);
        // Past the right and the bottom.
        let p = place(&cut, 1.0, Pixels::Fraction(120), (1800, 1000), MONITOR).unwrap();
        assert_eq!(p.at, (0, 0));
        assert_eq!(
            p.shape,
            Shape {
                buffer: (200, 113),
                view: View::Cut {
                    source: [0, 0, 120, 80],
                    destination: (120, 80),
                },
            }
        );
        // Past the left and the top, the part on the monitor at its corner.
        let p = place(&cut, 1.0, Pixels::Fraction(240), (-50, -12), MONITOR).unwrap();
        assert_eq!(p.at, (50, 12));
        assert_eq!(
            p.shape,
            Shape {
                buffer: (400, 226),
                view: View::Cut {
                    source: [100, 24, 300, 202],
                    destination: (150, 101),
                },
            }
        );
        // Wholly off it, nothing.
        assert_eq!(
            place(&cut, 1.0, Pixels::Fraction(120), (1920, 0), MONITOR),
            None
        );
        // Cut by the scene's window as by the monitor's edge.
        let shown = renderer::Inlay {
            shown: [Point::new(0.0, 40.0), Point::new(200.0, 112.5)],
            ..cut
        };
        let p = place(&shown, 1.0, Pixels::Fraction(120), (0, 0), MONITOR).unwrap();
        assert_eq!(p.at, (0, 40));
        assert_eq!(
            p.shape.view,
            View::Cut {
                source: [0, 40, 200, 73],
                destination: (200, 73),
            }
        );
    }

    #[test]
    fn an_id_a_frame_cuts_out_gains_an_inlay_once() {
        let (a, b) = (InlayId::new(), InlayId::new());
        assert_eq!(changes(&[a, b, a], &[], &[]), (vec![a, b], vec![]));
        // Held from the frame before, it gains none.
        assert_eq!(changes(&[a, b], &[a], &[]), (vec![b], vec![]));
        assert_eq!(changes(&[a, b], &[a, b], &[]), (vec![], vec![]));
    }

    #[test]
    fn an_id_a_frame_no_longer_cuts_out_loses_its_inlay() {
        let (a, b, c) = (InlayId::new(), InlayId::new(), InlayId::new());
        assert_eq!(changes(&[b], &[a, b, c], &[]), (vec![], vec![0, 2]));
        assert_eq!(changes(&[], &[a], &[a]), (vec![], vec![0]));
    }

    #[test]
    fn without_the_gpu_an_inlay_fails_once_and_makes_no_subsurface() {
        let never = |gles, gpu| matches!(room(&gles, gpu), Room::Never(_));
        assert!(never(GlesState::NotStarted, Gpu::Disabled));
        assert!(never(GlesState::Failed, Gpu::Enabled));
        // On its way, the frame drawn once it runs asks again.
        assert!(matches!(
            room(&GlesState::NotStarted, Gpu::Enabled),
            Room::Later
        ));
        // Once it has failed, the popup holds it as asked, and no later
        // frame gains it again, until the popup opens anew.
        let id = InlayId::new();
        assert_eq!(changes(&[id], &[], &[]), (vec![id], vec![]));
        assert_eq!(changes(&[id], &[], &[id]), (vec![], vec![]));
    }
}
