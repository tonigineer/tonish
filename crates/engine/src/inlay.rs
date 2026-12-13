//! An inlay's thread, which draws into the inlay's surface under the popup
//! with the app's [`Painter`], on an OpenGL ES context of its own on the
//! display the GPU's thread uses. A thread of its own rather than the
//! GPU's: a painter that waits, as libmpv's render waits for a video's
//! frame to be due, would hold up the bar's and the cards' frames there.
//!
//! The thread waits on a condition variable until the painter's [`Wake`]
//! or a new size rings it, and swaps only when the painter drew, at a swap
//! interval of 0: at 1, a swap waits for the compositor to show the frame
//! before, which a hidden popup's surface never is, and NVIDIA's driver may
//! never return from such a swap.

use std::ffi::{CStr, c_void};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use khronos_egl as egl;
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_client::Proxy;
use wayland_client::protocol::wl_surface::WlSurface;

use crate::app::{Gl, Painter, Wake};
use crate::gles::{self, Display, QUIT_WAIT};

/// The inlay's buffer, and how it shows on its surface, as the engine works
/// them out from where the popup's frame cuts it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    /// The whole of the cutout's box, in physical pixels, which the painter
    /// draws.
    pub(crate) buffer: (i32, i32),
    pub(crate) view: View,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum View {
    /// Through wp_viewport: the part of the buffer that shows, as x, y,
    /// width and height in its pixels, and the logical size it shows at.
    Cut {
        source: [i32; 4],
        destination: (i32, i32),
    },
    /// The whole buffer at the output's whole scale, on a compositor
    /// without wp_viewporter, which can't cut it.
    Whole(i32),
}

/// What wakes the thread, behind one lock.
#[derive(Debug, Default)]
struct Rings {
    /// The painter's [`Wake`] rang.
    rung: bool,
    /// A shape the thread hasn't drawn at yet.
    shape: Option<Shape>,
    quit: bool,
}

/// What the thread does once it wakes.
#[derive(Debug, PartialEq)]
enum Turn {
    /// Paints, at the new shape where there is one.
    Paint(Option<Shape>),
    Quit,
}

/// Shared by the engine's end of the thread and the painter's [`Wake`].
#[derive(Debug, Default)]
pub(crate) struct Bell {
    rings: Mutex<Rings>,
    woken: Condvar,
}

impl Bell {
    /// A lock whose thread panicked is used anyway: the rings are flags.
    fn rings(&self) -> MutexGuard<'_, Rings> {
        self.rings.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ring(&self) {
        self.rings().rung = true;
        self.woken.notify_one();
    }

    fn reshape(&self, shape: Shape) {
        self.rings().shape = Some(shape);
        self.woken.notify_one();
    }

    fn quit(&self) {
        self.rings().quit = true;
        self.woken.notify_one();
    }

    /// Waits until something rings, and takes all that rang: rung several
    /// times meanwhile, it paints once.
    fn wait(&self) -> Turn {
        let mut rings = self.rings();
        loop {
            if let Some(turn) = turn(&mut rings) {
                return turn;
            }
            rings = self.woken.wait(rings).unwrap_or_else(|e| e.into_inner());
        }
    }
}

fn turn(rings: &mut Rings) -> Option<Turn> {
    if rings.quit {
        return Some(Turn::Quit);
    }
    let shape = rings.shape.take();
    let rung = std::mem::take(&mut rings.rung);
    (rung || shape.is_some()).then_some(Turn::Paint(shape))
}

/// What the thread draws through: an EGL window on the inlay's surface, or
/// in the tests a record of what it was asked.
trait Target {
    /// Applies with the next frame shown.
    fn resize(&mut self, buffer: (i32, i32));

    /// Shows what was drawn, as `view` has it where it changed.
    fn show(&mut self, view: Option<View>) -> Result<(), String>;

    /// Shows the frame shown last as `view` has it, without a new one.
    fn view(&mut self, view: View);

    /// Makes the inlay's context current again, whatever a swap that
    /// failed did to it, for the painter's `stop`.
    fn current(&mut self);
}

/// Paints until the bell asks the thread to quit, starting at `shape`.
/// The view of a new shape applies with the frame drawn at it, or where
/// the painter drew nothing new, on its own, as when a paused video's card
/// is dragged past the monitor's edge. But not on its own at a new size:
/// it would stretch the buffer before over it, or crop it past its edge,
/// which is a protocol error.
fn serve(
    bell: &Bell,
    painter: &dyn Painter,
    target: &mut impl Target,
    shape: Shape,
) -> Result<(), String> {
    let mut size = shape.buffer;
    let mut view = Some(shape.view);
    // The size of the frame shown last, none before the first.
    let mut shown = None;
    target.resize(size);
    // The first paint, at the first shape, whatever rings.
    let mut next = Turn::Paint(None);
    while let Turn::Paint(new) = next {
        if let Some(new) = new {
            if new.buffer != size {
                size = new.buffer;
                target.resize(size);
            }
            view = Some(new.view);
        }
        let (w, h) = (size.0.max(1) as u32, size.1.max(1) as u32);
        if painter.paint((w, h)) {
            target.show(view.take())?;
            shown = Some(size);
        } else if shown == Some(size)
            && let Some(view) = view.take()
        {
            target.view(view);
        }
        next = bell.wait();
    }
    Ok(())
}

/// The engine's end of an inlay's thread.
pub(crate) struct Thread {
    bell: Arc<Bell>,
    thread: Option<JoinHandle<()>>,
    /// Closes once the thread has ended, as for the GPU's thread.
    ended: mpsc::Receiver<()>,
    /// Why the thread ended before it was asked to, for the engine to hear
    /// after the batch of events in which it rang.
    failed: Arc<Mutex<Option<String>>>,
}

impl Thread {
    /// Starts drawing into `surface` with `painter`, at `shape`, on a
    /// context of its own on `display`.
    pub(crate) fn start(
        display: Arc<Display>,
        surface: WlSurface,
        viewport: Option<WpViewport>,
        painter: Arc<dyn Painter>,
        shape: Shape,
    ) -> Result<Self, String> {
        let bell = Arc::new(Bell::default());
        let failed = Arc::new(Mutex::new(None));
        let (end, ended) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("inlay".into())
            .spawn({
                let (bell, failed) = (Arc::clone(&bell), Arc::clone(&failed));
                move || {
                    let ran = panic::catch_unwind(AssertUnwindSafe(|| {
                        run(
                            &display,
                            &surface,
                            viewport.as_ref(),
                            &*painter,
                            &bell,
                            shape,
                        )
                    }));
                    let e = match ran {
                        Ok(Ok(())) => None,
                        Ok(Err(e)) => Some(e),
                        Err(_) => Some("the inlay's thread panicked".into()),
                    };
                    if let Some(e) = e {
                        *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
                        crate::nudge();
                    }
                    drop(end);
                }
            })
            .map_err(|e| format!("no thread to draw it on: {e}"))?;
        Ok(Self {
            bell,
            thread: Some(thread),
            ended,
            failed,
        })
    }

    pub(crate) fn reshape(&self, shape: Shape) {
        self.bell.reshape(shape);
    }

    /// Why the thread failed, once it has.
    pub(crate) fn failed(&self) -> Option<String> {
        self.failed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Asks the thread to stop its painter and let go of its window, and
    /// waits for that, no longer than [`QUIT_WAIT`]. `false` when it didn't
    /// answer in time: it is then left behind, still drawing into the
    /// surface, which must stay.
    pub(crate) fn end(&mut self) -> bool {
        let Some(thread) = self.thread.take() else {
            return true;
        };
        self.bell.quit();
        if let Err(RecvTimeoutError::Timeout) = self.ended.recv_timeout(QUIT_WAIT) {
            gles::inlay_given_up();
            return false;
        }
        let _ = thread.join();
        // What the painter and the driver held for the inlay, freed on the
        // thread, whose arena glibc keeps otherwise.
        crate::trim();
        true
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.end();
    }
}

/// The context, the EGL window and the surface EGL draws into it through,
/// let go in the order EGL needs as it drops.
struct Egl<'a> {
    display: &'a Display,
    context: egl::Context,
    /// Destroyed after `surface`, which draws into it.
    window: Option<wayland_egl::WlEglSurface>,
    surface: Option<egl::Surface>,
    wl: &'a WlSurface,
    viewport: Option<&'a WpViewport>,
}

impl Drop for Egl<'_> {
    fn drop(&mut self) {
        let d = self.display;
        // EGL destroys a surface or a context only once it is no longer
        // current, which would be after the window is gone.
        let _ = d.lib.make_current(d.display, None, None, None);
        if let Some(surface) = self.surface.take() {
            let _ = d.lib.destroy_surface(d.display, surface);
        }
        self.window = None;
        let _ = d.lib.destroy_context(d.display, self.context);
    }
}

impl Egl<'_> {
    fn set_view(&self, view: View) {
        match (view, self.viewport) {
            (
                View::Cut {
                    source,
                    destination,
                },
                Some(viewport),
            ) => {
                let [x, y, w, h] = source.map(f64::from);
                viewport.set_source(x, y, w, h);
                viewport.set_destination(destination.0.max(1), destination.1.max(1));
            }
            (View::Whole(scale), _) => self.wl.set_buffer_scale(scale),
            (View::Cut { .. }, None) => {}
        }
    }
}

impl Target for Egl<'_> {
    fn resize(&mut self, (w, h): (i32, i32)) {
        if let Some(window) = &self.window {
            window.resize(w.max(1), h.max(1), 0, 0);
        }
    }

    /// The view goes with the swap's commit, which carries the buffer it
    /// was worked out for.
    fn show(&mut self, view: Option<View>) -> Result<(), String> {
        let d = self.display;
        if let Some(view) = view {
            self.set_view(view);
        }
        let surface = self.surface.ok_or("no EGL surface")?;
        d.lib
            .swap_buffers(d.display, surface)
            .map_err(|e| format!("cannot show the frame: {e}"))
    }

    /// Committed here, as this thread alone attaches the surface's
    /// buffers: a commit on another could fall between a swap's attach and
    /// its commit.
    fn view(&mut self, view: View) {
        self.set_view(view);
        self.wl.commit();
    }

    fn current(&mut self) {
        let d = self.display;
        let _ = (d.lib).make_current(d.display, self.surface, self.surface, Some(self.context));
    }
}

/// Starts the painter, paints until the bell asks the thread to quit, and
/// stops the painter before `target`, which holds the window, goes: what
/// the painter made, it made on the window's context.
fn attend(
    bell: &Bell,
    painter: &dyn Painter,
    mut target: impl Target,
    shape: Shape,
    gl: Gl,
    wake: Wake,
) -> Result<(), String> {
    painter.start(gl, wake);
    let served = serve(bell, painter, &mut target, shape);
    target.current();
    painter.stop();
    drop(target);
    served
}

/// The thread's body: EGL up, the painter started, painting until the bell
/// asks it to quit, and the painter stopped before the window goes.
fn run(
    d: &Arc<Display>,
    wl: &WlSurface,
    viewport: Option<&WpViewport>,
    painter: &dyn Painter,
    bell: &Arc<Bell>,
    shape: Shape,
) -> Result<(), String> {
    // Per thread: this one has not bound an API yet.
    d.lib
        .bind_api(egl::OPENGL_ES_API)
        .map_err(|e| format!("no OpenGL ES: {e}"))?;
    let attrs = [egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE];
    let context = d
        .lib
        .create_context(d.display, d.config, None, &attrs)
        .map_err(|e| format!("no OpenGL ES 3 context: {e}"))?;
    let mut egl = Egl {
        display: d,
        context,
        window: None,
        surface: None,
        wl,
        viewport,
    };
    let (w, h) = shape.buffer;
    let window = wayland_egl::WlEglSurface::new(wl.id(), w.max(1), h.max(1))
        .map_err(|e| format!("no EGL window: {e}"))?;
    // SAFETY: the window lives in `egl`, which destroys the EGL surface
    // before it.
    let surface = unsafe {
        d.lib.create_window_surface(
            d.display,
            d.config,
            window.ptr() as egl::NativeWindowType,
            None,
        )
    }
    .map_err(|e| format!("no EGL surface: {e}"))?;
    egl.window = Some(window);
    egl.surface = Some(surface);
    d.lib
        .make_current(d.display, Some(surface), Some(surface), Some(context))
        .map_err(|e| format!("cannot draw on the surface: {e}"))?;
    d.lib
        .swap_interval(d.display, 0)
        .map_err(|e| format!("cannot set the swap interval: {e}"))?;
    let gl = Gl::new({
        let d = Arc::clone(d);
        move |name: &CStr| -> *const c_void {
            let Ok(name) = name.to_str() else {
                return std::ptr::null();
            };
            (d.lib.get_proc_address(name)).map_or(std::ptr::null(), |f| f as *const c_void)
        }
    });
    let wake = Wake::new({
        let bell = Arc::clone(bell);
        move || bell.ring()
    });
    attend(bell, painter, egl, shape, gl, wake)
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// What the painter and the target were asked, in order.
    type Log = Arc<Mutex<Vec<String>>>;

    fn note(log: &Log, what: String) {
        log.lock().unwrap().push(what);
    }

    /// What rings the bell after a paint.
    enum Ring {
        Wake(usize),
        Reshape(Shape),
        Quit,
    }

    /// A painter that, at each paint, draws or not, and then rings the bell
    /// as its script says, so that the thread's turns run in one thread.
    struct Scripted {
        log: Log,
        bell: Arc<Bell>,
        script: Mutex<VecDeque<(bool, Ring)>>,
    }

    impl Painter for Scripted {
        fn start(&self, _gl: Gl, _wake: Wake) {
            note(&self.log, "start".into());
        }

        fn paint(&self, (w, h): (u32, u32)) -> bool {
            note(&self.log, format!("paint {w}x{h}"));
            let (drew, ring) =
                (self.script.lock().unwrap().pop_front()).unwrap_or((false, Ring::Quit));
            match ring {
                Ring::Wake(n) => (0..n).for_each(|_| self.bell.ring()),
                Ring::Reshape(shape) => self.bell.reshape(shape),
                Ring::Quit => self.bell.quit(),
            }
            drew
        }

        fn stop(&self) {
            note(&self.log, "stop".into());
        }
    }

    struct Window(Log);

    impl Target for Window {
        fn resize(&mut self, (w, h): (i32, i32)) {
            note(&self.0, format!("resize {w}x{h}"));
        }

        fn show(&mut self, view: Option<View>) -> Result<(), String> {
            note(&self.0, format!("show {view:?}"));
            Ok(())
        }

        fn view(&mut self, view: View) {
            note(&self.0, format!("view {view:?}"));
        }

        fn current(&mut self) {
            note(&self.0, "current".into());
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            note(&self.0, "window gone".into());
        }
    }

    fn shape(w: i32, h: i32, shown: i32) -> Shape {
        Shape {
            buffer: (w, h),
            view: View::Cut {
                source: [0, 0, shown, h],
                destination: (shown, h),
            },
        }
    }

    /// What an inlay's thread is asked, from its start at 100 × 50, as
    /// the painter's script rings it.
    fn run(script: Vec<(bool, Ring)>) -> Vec<String> {
        let log = Log::default();
        let bell = Arc::new(Bell::default());
        let painter = Scripted {
            log: Arc::clone(&log),
            bell: Arc::clone(&bell),
            script: Mutex::new(script.into()),
        };
        let (gl, wake) = (Gl::new(|_| std::ptr::null()), Wake::new(|| {}));
        let target = Window(Arc::clone(&log));
        attend(&bell, &painter, target, shape(100, 50, 100), gl, wake).unwrap();
        log.lock().unwrap().clone()
    }

    fn shown(view: Option<View>) -> String {
        format!("show {view:?}")
    }

    #[test]
    fn a_wake_paints_once_however_often_it_rings() {
        let log = run(vec![(true, Ring::Wake(3)), (true, Ring::Quit)]);
        let paints = log.iter().filter(|l| l.starts_with("paint")).count();
        assert_eq!(paints, 2, "{log:?}");
        let bell = Bell::default();
        bell.ring();
        bell.ring();
        assert_eq!(bell.wait(), Turn::Paint(None));
        assert_eq!(turn(&mut bell.rings()), None);
    }

    #[test]
    fn a_new_size_paints_again_at_it() {
        let wider = shape(200, 50, 150);
        let log = run(vec![(true, Ring::Reshape(wider)), (true, Ring::Quit)]);
        assert_eq!(
            log[1..6],
            [
                "resize 100x50".to_owned(),
                "paint 100x50".into(),
                shown(Some(shape(100, 50, 100).view)),
                "resize 200x50".into(),
                "paint 200x50".into(),
            ]
        );
        assert_eq!(log[6], shown(Some(wider.view)));
    }

    #[test]
    fn a_painter_that_drew_nothing_swaps_nothing() {
        let log = run(vec![(false, Ring::Wake(1)), (false, Ring::Quit)]);
        assert!(!log.iter().any(|l| l.starts_with("show")), "{log:?}");
        // Nor shows a new view of a frame it never showed, nor of one at
        // another size, which the view would crop past its edge.
        let log = run(vec![
            (false, Ring::Reshape(shape(100, 50, 60))),
            (true, Ring::Reshape(shape(200, 50, 60))),
            (false, Ring::Quit),
        ]);
        assert!(!log.iter().any(|l| l.starts_with("view")), "{log:?}");
        // But a frame shown at the same size takes it without a new one.
        let narrower = shape(100, 50, 60);
        let log = run(vec![(true, Ring::Reshape(narrower)), (false, Ring::Quit)]);
        assert!(
            log.contains(&format!("view {:?}", narrower.view)),
            "{log:?}"
        );
        assert_eq!(log.iter().filter(|l| l.starts_with("show")).count(), 1);
    }

    #[test]
    fn an_inlay_going_stops_its_painter_before_its_window() {
        let log = run(vec![(true, Ring::Quit)]);
        assert_eq!(log[0], "start");
        assert_eq!(log[log.len() - 3..], ["current", "stop", "window gone"]);
    }
}
