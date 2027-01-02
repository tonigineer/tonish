//! OpenGL ES through EGL on the Wayland connection, on a thread of its own
//! that draws every surface's GPU frames. It starts after the first frame,
//! which the CPU draws, because starting takes about 0.1 s with NVIDIA's
//! driver. It keeps its context to itself for good, because NVIDIA's driver
//! makes the first frame cost about 45 ms on any thread but the one that
//! started EGL, and about 2 ms on that one. An inlay draws on a thread of
//! its own instead, with a context of its own on the same [`Display`], in
//! [`crate::inlay`].

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ffi::c_void;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use calloop::channel::Sender;
use khronos_egl as egl;
use renderer::Scene;
use renderer::gpu::{Gpu, Unsupported};
use tracing::{debug, error, info, warn};

use crate::app::{Drawn, On};
use crate::wayland::{Scale, Target};
use wayland_client::protocol::{wl_subsurface::WlSubsurface, wl_surface::WlSurface};
use wayland_client::{Connection, Proxy};

/// From EGL_KHR_platform_wayland, which khronos-egl has no constant for.
const PLATFORM_WAYLAND: egl::Enum = 0x31D8;

type Lib = egl::DynamicInstance<egl::EGL1_5>;

/// `eglSwapBuffers`, called as it is: khronos-egl's own panics where the
/// driver fails without saying why, as NVIDIA's does for a frame it could
/// not sync or found no buffer for.
type Swap = extern "system" fn(egl::EGLDisplay, egl::EGLSurface) -> egl::Boolean;

/// The waits before a frame the driver refused is tried again, short enough
/// to go unseen, and growing, for what the driver lacked to come free.
const AGAIN: [Duration; 3] = [
    Duration::from_millis(1),
    Duration::from_millis(10),
    Duration::from_millis(50),
];

/// Calls `swap`, which gives the driver's reason where it failed with one,
/// until the frame is shown. Without a reason, nothing says that the next
/// try would fail too, as it would on a lost context.
fn until_shown(mut swap: impl FnMut() -> Result<(), Option<egl::Error>>) -> Result<(), String> {
    let mut waits = AGAIN.iter();
    loop {
        match (swap(), waits.next()) {
            (Ok(()), _) => return Ok(()),
            (Err(Some(e)), _) => return Err(format!("cannot show the frame: {e}")),
            (Err(None), None) => {
                return Err("cannot show the frame: the driver refuses it without a reason".into());
            }
            (Err(None), Some(wait)) => {
                warn!("the GPU's driver refused a frame, which is tried again");
                std::thread::sleep(*wait);
            }
        }
    }
}

/// Shared by [`Gles`], every [`EglWindow`], the engine's end of the GPU's
/// [`Thread`] and every inlay's thread, so that it outlives all of them:
/// EGL has one display for the connection, which a second `eglInitialize`
/// would share, and whose `eglTerminate` would end it for every thread.
pub(crate) struct Display {
    pub(crate) lib: Lib,
    pub(crate) display: egl::Display,
    pub(crate) config: egl::Config,
    context: egl::Context,
    swap: Swap,
}

// SAFETY: EGL's handles are the process's, not a thread's, and EGL and its
// client APIs are thread-safe (EGL 1.5, section 2.6, "Multiple Threads");
// only a context is current on one thread at a time, which each thread
// keeps to its own.
unsafe impl Send for Display {}
// SAFETY: as above.
unsafe impl Sync for Display {}

impl Display {
    fn open(conn: &Connection) -> Result<Self, String> {
        if !wayland_egl::is_available() {
            return Err("no libwayland-egl".into());
        }
        // SAFETY: libEGL is the system's EGL, which implements the API.
        let lib = unsafe { Lib::load_required() }.map_err(|e| format!("no libEGL: {e}"))?;
        // SAFETY: the pointer is the connection's live wl_display, and the
        // display is terminated in `Display::drop`, by the last of the GPU's
        // thread, the engine's end of it and the inlays' threads to let go
        // of it, all of which end before the engine lets go of the
        // connection.
        let display = unsafe {
            lib.get_platform_display(
                PLATFORM_WAYLAND,
                conn.backend().display_ptr().cast(),
                &[egl::ATTRIB_NONE],
            )
        }
        .map_err(|e| format!("no EGL display: {e}"))?;
        let swap = lib
            .get_proc_address("eglSwapBuffers")
            .ok_or("no eglSwapBuffers")?;
        // SAFETY: EGL declares the function of that name with this signature.
        let swap = unsafe { std::mem::transmute::<extern "system" fn(), Swap>(swap) };
        lib.initialize(display)
            .map_err(|e| format!("EGL does not start: {e}"))?;
        let context = lib
            .bind_api(egl::OPENGL_ES_API)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                lib.choose_first_config(
                    display,
                    &[
                        egl::RED_SIZE,
                        8,
                        egl::GREEN_SIZE,
                        8,
                        egl::BLUE_SIZE,
                        8,
                        egl::ALPHA_SIZE,
                        8,
                        egl::SURFACE_TYPE,
                        egl::WINDOW_BIT,
                        egl::RENDERABLE_TYPE,
                        egl::OPENGL_ES3_BIT,
                        egl::NONE,
                    ],
                )
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "no RGBA configuration for OpenGL ES 3".to_string())
            })
            .and_then(|config| {
                let attrs = [egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE];
                let context = lib
                    .create_context(display, config, None, &attrs)
                    .map_err(|e| format!("no OpenGL ES 3 context: {e}"))?;
                Ok((config, context))
            });
        let (config, context) = match context {
            Ok(both) => both,
            Err(e) => {
                let _ = lib.terminate(display);
                return Err(e);
            }
        };
        Ok(Self {
            lib,
            display,
            config,
            context,
            swap,
        })
    }

    /// Shows what was drawn into `surface`, which is current on this thread.
    pub(crate) fn show(&self, surface: egl::Surface) -> Result<(), String> {
        until_shown(|| {
            if (self.swap)(self.display.as_ptr(), surface.as_ptr()) == egl::TRUE {
                return Ok(());
            }
            Err(self.lib.get_error())
        })
    }

    /// The EGL implementation, such as "NVIDIA" or "Mesa Project", for the
    /// log.
    fn vendor(&self) -> String {
        self.lib
            .query_string(Some(self.display), egl::VENDOR)
            .map_or_else(|_| "unknown".into(), |s| s.to_string_lossy().into_owned())
    }

    fn current(&self, surface: Option<egl::Surface>) -> Result<(), egl::Error> {
        self.lib
            .make_current(self.display, surface, surface, Some(self.context))
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        let _ = self.lib.make_current(self.display, None, None, None);
        let _ = self.lib.destroy_context(self.display, self.context);
        let _ = self.lib.terminate(self.display);
    }
}

/// What the GPU's thread tells the engine.
pub(crate) enum Report {
    /// It takes frames from now on, on this device, and its display is
    /// there for inlays to make contexts of their own on.
    Started(String, Arc<Display>),
    /// A frame is on the screen's way, for the app's statistics.
    Drew(On, Drawn),
    /// It failed, to start or later, and has ended. Every window was gone
    /// before it said so, so the engine may destroy the surfaces.
    Failed(String),
}

/// One surface's frame, made on the engine's thread.
pub(crate) struct Frame {
    pub(crate) surface: WlSurface,
    /// Physical pixels.
    pub(crate) size: (i32, i32),
    /// Logical pixels, for a viewport's destination.
    pub(crate) logical: (u32, u32),
    pub(crate) scale: Scale,
    /// Physical pixels per one of the scene's, which are the app's.
    pub(crate) factor: f32,
    /// The physical pixel the scene's origin is at, past a layer surface's
    /// shade.
    pub(crate) origin: (i32, i32),
    pub(crate) scene: Scene,
    /// Where each of a popup's inlays is on it, in logical pixels, which
    /// applies with the commit that shows this frame, so that an inlay
    /// moves in step with what the frame draws round it. Every inlay's, not
    /// only those that moved: a frame that waits here is dropped for a
    /// newer one.
    pub(crate) inlays: Vec<(WlSubsurface, (i32, i32))>,
    /// The rest is for the log.
    pub(crate) monitor: String,
    pub(crate) target: Target,
    pub(crate) on: On,
    /// How long the engine took to build the scene, which the log counts
    /// with the drawing, as for a frame the CPU draws.
    pub(crate) built: Duration,
    /// When the engine handed the frame over, so that the log can tell the
    /// time it waited for the thread from the time spent on it.
    pub(crate) sent: Instant,
}

enum Command {
    /// Boxed, because a frame is several times the size of the others.
    Draw(u64, Box<Frame>),
    /// Commits the surface, then answers.
    Commit(WlSurface, mpsc::Sender<()>),
    /// Destroys the surface's window, then answers.
    Forget(u64, mpsc::Sender<()>),
    Quit,
}

/// How long the engine waits for the GPU's thread, or an inlay's, to answer
/// before it goes on without it, once for the GPU's thread and every window
/// together, and once for each inlay's thread: a quit with the GPU joins in
/// milliseconds, and a shell switcher that checks soon after the
/// compositor's end would still find a tonish that waits longer.
pub(crate) const QUIT_WAIT: Duration = Duration::from_secs(1);

/// For the process rather than in a [`Thread`], since `main` asks once the
/// engine, and the thread's end of it, are gone.
static LEFT_BEHIND: AtomicBool = AtomicBool::new(false);

/// Whether the engine went on without the GPU's thread or an inlay's that
/// did not answer, which is then still inside the driver. The process must
/// then end through [`leave`] rather than return from `main`.
pub fn left_the_gpu_behind() -> bool {
    LEFT_BEHIND.load(Ordering::Relaxed)
}

/// Ends the process at once with `code`, without the handlers that `exit`
/// runs: libEGL's and the driver's would run while a thread left behind is
/// still inside the driver, the crash that `gles::Thread`'s doc names.
pub fn leave(code: i32) -> ! {
    unsafe extern "C" {
        fn _exit(status: i32) -> !;
    }
    // SAFETY: the C library's, which takes any status and ends the process
    // without running any code of the process's own.
    unsafe { _exit(code) }
}

/// The engine's end of the GPU's thread. Dropping it ends the thread and
/// joins it: when tonish quit while the thread was still inside libEGL,
/// the process crashed on its way out, as the desktop tests found.
///
/// The waits for the thread, here and in [`Window`], end after
/// [`QUIT_WAIT`]: when Hyprland went away, NVIDIA's `eglSwapBuffers` waited
/// in the kernel for a release point only the dead compositor could
/// signal, and tonish hung on its way out, where a shell switcher took it
/// for running and started no new one. The thread is then left behind, and
/// the process ends with [`leave`]. `test_gpu.py`'s test marked hardware
/// ends sway under the thread that way.
pub(crate) struct Thread {
    commands: mpsc::Sender<Command>,
    thread: Option<JoinHandle<()>>,
    /// Closes once the thread has ended, as a `JoinHandle` has no join with
    /// a time limit.
    ended: mpsc::Receiver<()>,
    /// Shared with every [`Window`], so that once the thread has not
    /// answered, nothing waits for it again.
    stuck: Arc<AtomicBool>,
    next: u64,
    /// The thread's display, once it has started, for the inlays' threads
    /// to make contexts of their own on.
    pub(crate) display: Option<Arc<Display>>,
}

impl Thread {
    /// `report` hears when the thread is ready for frames, and when it fails.
    pub(crate) fn start(conn: Connection, report: Sender<Report>) -> Result<Self, String> {
        Self::spawn(move |commands| {
            // Reported like any failure, or the panels on the GPU would
            // stay as they are for good. The unwinding has dropped every
            // window by the time it is caught.
            let ran = panic::catch_unwind(AssertUnwindSafe(|| run(&conn, commands, &report)));
            if ran.is_err() {
                let _ = report.send(Report::Failed("the GPU's thread panicked".into()));
            }
        })
    }

    /// Apart from [`Thread::start`], so that a test can start a thread that
    /// never answers.
    fn spawn(body: impl FnOnce(&mpsc::Receiver<Command>) + Send + 'static) -> Result<Self, String> {
        let (commands, received) = mpsc::channel();
        let (end, ended) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("gpu".into())
            .spawn(move || {
                body(&received);
                drop(end);
            })
            .map_err(|e| format!("no thread to start it on: {e}"))?;
        Ok(Self {
            commands,
            thread: Some(thread),
            ended,
            stuck: Arc::default(),
            next: 0,
            display: None,
        })
    }

    /// The thread makes the window itself, at the surface's first frame.
    pub(crate) fn window(&mut self) -> Window {
        let key = self.next;
        self.next += 1;
        Window {
            key,
            commands: self.commands.clone(),
            stuck: Arc::clone(&self.stuck),
        }
    }
}

impl Drop for Thread {
    fn drop(&mut self) {
        // A message rather than closing the channel, which every `Window`
        // keeps open.
        let _ = self.commands.send(Command::Quit);
        // Terminating the display under a thread still inside the driver is
        // the crash `leave` keeps tonish from, so a display it may still use
        // is never let go.
        if self.stuck.load(Ordering::Relaxed) {
            std::mem::forget(self.display.take());
            return;
        }
        if let Err(RecvTimeoutError::Timeout) = self.ended.recv_timeout(QUIT_WAIT) {
            given_up(&self.stuck);
            std::mem::forget(self.display.take());
            return;
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn given_up(stuck: &AtomicBool) {
    stuck.store(true, Ordering::Relaxed);
    LEFT_BEHIND.store(true, Ordering::Relaxed);
    error!(waited = ?QUIT_WAIT, "the GPU's thread did not answer, so tonish leaves it behind");
}

/// An inlay's thread didn't answer within [`QUIT_WAIT`], as the GPU's may
/// not, and is left behind in the driver, which has the process end
/// through [`leave`] as for the GPU's.
pub(crate) fn inlay_given_up() {
    LEFT_BEHIND.store(true, Ordering::Relaxed);
    error!(waited = ?QUIT_WAIT, "an inlay's thread did not answer, so tonish leaves it behind");
}

/// A surface's window on the GPU's thread, as the engine holds it. Dropping
/// it destroys the window there, and waits for that, so that the
/// wl_surface, dropped after it, outlives the window.
pub(crate) struct Window {
    key: u64,
    commands: mpsc::Sender<Command>,
    stuck: Arc<AtomicBool>,
}

impl Window {
    /// The thread commits the surface, with the buffer swap. A frame of the
    /// same surface that still waits there is dropped, so that the GPU never
    /// falls behind.
    pub(crate) fn draw(&self, frame: Frame) {
        // Fails only once the thread has ended, which it reports.
        let _ = self.commands.send(Command::Draw(self.key, Box::new(frame)));
    }

    /// Commits the surface's pending state on the GPU's thread, between its
    /// frames. A commit on another thread could fall between a frame's
    /// attach and its commit, and a compositor with explicit sync ends the
    /// connection for a buffer committed without its sync point.
    ///
    /// Returns once the thread has committed, so that the commit reaches the
    /// compositor before the requests the engine makes after it, such as a
    /// reshape's `wl_display.sync`. sway configures every layer surface on a
    /// monitor, from the state each has committed, at a layer surface's
    /// first commit, at one that maps or unmaps it and at one that changes
    /// its state, such as its size or margins, though not at one that only
    /// brings a buffer, and as one goes. A reshaped bar takes the last
    /// configure that comes before the compositor answers the sync, so one
    /// whose commit reached sway after the sync could take a configure sent
    /// with its old size, and draw its new look cut to that size.
    pub(crate) fn commit(&self, surface: WlSurface) {
        self.ask(|done| Command::Commit(surface, done));
    }

    fn ask(&self, with: impl FnOnce(mpsc::Sender<()>) -> Command) {
        let (done, answered) = mpsc::channel();
        if self.commands.send(with(done)).is_ok() && !self.stuck.load(Ordering::Relaxed) {
            // Returns as well when the thread ends without answering, which
            // it does only after dropping every window.
            if let Err(RecvTimeoutError::Timeout) = answered.recv_timeout(QUIT_WAIT) {
                given_up(&self.stuck);
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let key = self.key;
        self.ask(|done| Command::Forget(key, done));
    }
}

fn run(conn: &Connection, commands: &mpsc::Receiver<Command>, report: &Sender<Report>) {
    let mut gles = match Gles::start(conn) {
        Ok(gles) => gles,
        Err(e) => {
            let _ = report.send(Report::Failed(e));
            return;
        }
    };
    let display = Arc::clone(&gles.display);
    let _ = report.send(Report::Started(gles.gpu.device(), display));
    // What compiling the shaders took, freed.
    crate::vendor::trim();
    let mut windows = HashMap::new();
    let mut frames: Vec<(u64, Box<Frame>)> = Vec::new();
    while let Ok(first) = commands.recv() {
        for command in std::iter::once(first).chain(commands.try_iter()) {
            match command {
                Command::Draw(key, frame) => {
                    frames.retain(|(k, _)| *k != key);
                    frames.push((key, frame));
                }
                Command::Commit(surface, done) => {
                    surface.commit();
                    // No frame need follow to flush it, as eglSwapBuffers
                    // would, and the main thread's flush may have gone by
                    // already. A broken connection shows on the main thread.
                    let _ = conn.flush();
                    let _ = done.send(());
                }
                Command::Forget(key, done) => {
                    frames.retain(|(k, _)| *k != key);
                    windows.remove(&key);
                    let _ = done.send(());
                    // The card's frames, as large as the monitor, freed.
                    crate::vendor::trim();
                }
                Command::Quit => return,
            }
        }
        for (key, frame) in frames.drain(..) {
            match gles.draw(&mut windows, key, *frame) {
                Ok((on, drawn)) => {
                    let _ = report.send(Report::Drew(on, drawn));
                }
                Err(e) => {
                    windows.clear();
                    let _ = report.send(Report::Failed(e));
                    return;
                }
            }
        }
    }
}

/// Never leaves the GPU's thread, the only one that makes the context
/// current.
struct Gles {
    display: Arc<Display>,
    gpu: Gpu,
    /// For the frames the CPU draws, kept so that its allocation is reused.
    pixels: Vec<u8>,
}

impl Gles {
    fn start(conn: &Connection) -> Result<Self, String> {
        let started = Instant::now();
        let egl = Display::open(conn)?;
        debug!(vendor = %egl.vendor(), took = ?started.elapsed(), "EGL started");
        // Without a surface, which EGL_KHR_surfaceless_context allows, as Mesa
        // and NVIDIA's driver offer, because the shaders are compiled before
        // any surface has a window.
        egl.current(None)
            .map_err(|e| format!("cannot use a context without a surface: {e}"))?;
        let lib = &egl.lib;
        // SAFETY: the context was just made current on this thread, which
        // is the only one that uses the `Gpu`, and makes it current first.
        let gpu = unsafe {
            Gpu::new(|name| {
                lib.get_proc_address(name)
                    .map_or(std::ptr::null(), |f| f as *const c_void)
            })
        }
        .map_err(|e| format!("the shaders do not compile: {e}"))?;
        // Only now, because the device is only known once a context is
        // current.
        info!(device = %gpu.device(), took = ?started.elapsed(), "GPU started");
        Ok(Self {
            display: Arc::new(egl),
            gpu,
            pixels: Vec::new(),
        })
    }

    fn draw(
        &mut self,
        windows: &mut HashMap<u64, EglWindow>,
        key: u64,
        frame: Frame,
    ) -> Result<(On, Drawn), String> {
        let waited = frame.sent.elapsed();
        let (window, fresh) = match windows.entry(key) {
            Entry::Occupied(window) => (window.into_mut(), false),
            Entry::Vacant(entry) => {
                let started = Instant::now();
                let window = EglWindow::new(&self.display, &frame.surface, frame.size)?;
                debug!(
                    monitor = %frame.monitor,
                    surface = %frame.target,
                    took = ?started.elapsed(),
                    "moved to the GPU"
                );
                (entry.insert(window), true)
            }
        };
        let started = Instant::now();
        let on = self.show(window, &frame)?;
        let took = frame.built + started.elapsed();
        debug!(
            monitor = %frame.monitor,
            surface = %frame.target,
            size = ?frame.size,
            on = %on,
            took = ?took,
            waited = ?waited,
            "drew"
        );
        let drawn = Drawn {
            took,
            waited,
            gpu: on == "gpu",
        };
        // Twice more, back to back, so that EGL allocates the three buffers a
        // fast animation needs now, while the surface shows the same image,
        // rather than at an animation's first frames: each allocation stalls
        // the swap for 0.2 to 2 ms, measured with NVIDIA's driver. After the
        // first frame rather than before, so that the surface shows without
        // waiting for them.
        if fresh {
            for _ in 0..2 {
                self.show(window, &frame)?;
            }
        }
        Ok((frame.on, drawn))
    }

    /// Draws the frame and commits the surface, which the buffer swap
    /// does. Returns which rasteriser drew it, for the log: a scene with a
    /// shape the shader does not know is drawn by the CPU, here, and the GPU
    /// shows the result.
    fn show(&mut self, window: &mut EglWindow, frame: &Frame) -> Result<&'static str, String> {
        let d = &self.display;
        let failed = |what: &str, e: egl::Error| format!("{what}: {e}");
        let size = frame.size;
        if window.size != size {
            window.window.resize(size.0, size.1, 0, 0);
            window.size = size;
        }
        d.current(Some(window.surface))
            .map_err(|e| failed("cannot draw on the surface", e))?;
        let (w, h) = (size.0 as u32, size.1 as u32);
        let (scale, origin, shapes) = (frame.factor, frame.origin, &frame.scene.shapes);
        let on = match self.gpu.draw_at(w, h, scale, origin, shapes) {
            Ok(()) => "gpu",
            Err(Unsupported) => {
                self.pixels.resize((w * h * 4) as usize, 0);
                let (pw, ph) = (w as usize, h as usize);
                renderer::cpu::draw_at(&mut self.pixels, pw, ph, scale, origin, shapes);
                self.gpu.draw_image(w, h, &self.pixels);
                "cpu"
            }
        };
        // Here rather than on the engine's thread, so that it is committed
        // with the frame it belongs to: with another, a buffer that the new
        // scale does not divide is a protocol error, and a viewport stretches
        // the frame over the wrong size.
        frame.scale.apply(&frame.surface, frame.logical);
        for (subsurface, (x, y)) in &frame.inlays {
            subsurface.set_position(*x, *y);
        }
        d.show(window.surface)?;
        Ok(on)
    }
}

impl Drop for Gles {
    /// The display may outlive this thread, held by the engine's end of it
    /// or by an inlay's thread, and EGL destroys a context only once no
    /// thread has it current: one that ends with it current keeps it, and
    /// the driver's memory with it, after the display is terminated.
    fn drop(&mut self) {
        let d = &self.display;
        let _ = d.lib.make_current(d.display, None, None, None);
    }
}

/// A surface's EGL side.
struct EglWindow {
    display: Arc<Display>,
    surface: egl::Surface,
    /// Destroyed after `surface`, which `drop` destroys first and which
    /// draws into it.
    window: wayland_egl::WlEglSurface,
    size: (i32, i32),
}

impl EglWindow {
    /// Left current, because the swap interval can only be set on the
    /// current surface, and EGL keeps it per surface.
    fn new(display: &Arc<Display>, surface: &WlSurface, size: (i32, i32)) -> Result<Self, String> {
        let d = display;
        let window = wayland_egl::WlEglSurface::new(surface.id(), size.0, size.1)
            .map_err(|e| format!("no EGL window: {e}"))?;
        // SAFETY: the window lives in the returned `EglWindow`, which
        // destroys the EGL surface before it.
        let egl_surface = unsafe {
            d.lib.create_window_surface(
                d.display,
                d.config,
                window.ptr() as egl::NativeWindowType,
                None,
            )
        }
        .map_err(|e| format!("no EGL surface: {e}"))?;
        let window = Self {
            display: Arc::clone(display),
            surface: egl_surface,
            window,
            size,
        };
        d.current(Some(window.surface))
            .map_err(|e| format!("cannot draw on the surface: {e}"))?;
        // 0, because at 1 the swap waits for the compositor to show the
        // previous frame, which holds up every surface's frames, and forever
        // while the surface is hidden.
        d.lib
            .swap_interval(d.display, 0)
            .map_err(|e| format!("cannot set the swap interval: {e}"))?;
        Ok(window)
    }
}

impl Drop for EglWindow {
    fn drop(&mut self) {
        let d = &self.display;
        // EGL only destroys a surface once it is no longer current, which
        // would be after its wl_egl_window is gone.
        let _ = d.lib.make_current(d.display, None, None, None);
        let _ = d.lib.destroy_surface(d.display, self.surface);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Room past [`QUIT_WAIT`] for a loaded machine to schedule the threads.
    const MARGIN: Duration = Duration::from_millis(500);

    /// On a thread of its own, so that a wait without a limit fails the test
    /// rather than hanging it.
    fn time_to_drop(value: impl Send + 'static) -> Duration {
        let (done, took) = mpsc::channel();
        std::thread::spawn(move || {
            let started = Instant::now();
            drop(value);
            let _ = done.send(started.elapsed());
        });
        took.recv_timeout(5 * QUIT_WAIT)
            .expect("the drop still waits")
    }

    /// What became of a frame whose swaps end as `swaps` has it, and how
    /// many of them were made.
    fn swapped(swaps: &[Result<(), Option<egl::Error>>]) -> (Result<(), String>, usize) {
        let mut made = 0;
        let shown = until_shown(|| {
            made += 1;
            swaps[made - 1]
        });
        (shown, made)
    }

    #[test]
    fn a_frame_refused_without_a_reason_is_tried_again() {
        assert_eq!(swapped(&[Ok(())]), (Ok(()), 1));
        assert_eq!(swapped(&[Err(None), Err(None), Ok(())]), (Ok(()), 3));
    }

    #[test]
    fn a_frame_refused_each_time_or_with_a_reason_fails() {
        let (shown, made) = swapped(&[Err(None); 9]);
        assert!(shown.is_err());
        assert_eq!(made, 1 + AGAIN.len());
        let (shown, made) = swapped(&[Err(Some(egl::Error::ContextLost)), Ok(())]);
        assert!(shown.is_err());
        assert_eq!(made, 1);
    }

    /// As NVIDIA's driver held the thread in `eglSwapBuffers` once Hyprland
    /// had gone: it reads no command until the sender returned is dropped.
    fn stuck_thread() -> (Thread, mpsc::Sender<()>) {
        let (release, held) = mpsc::channel::<()>();
        let thread = Thread::spawn(move |_| {
            let _ = held.recv();
        })
        .unwrap();
        (thread, release)
    }

    #[test]
    fn a_thread_that_ends_is_joined() {
        let ended = Arc::new(AtomicBool::new(false));
        let mut thread = Thread::spawn({
            let ended = Arc::clone(&ended);
            move |commands| {
                for command in commands {
                    match command {
                        Command::Forget(_, done) => {
                            let _ = done.send(());
                        }
                        Command::Quit => break,
                        _ => {}
                    }
                }
                // Long enough that a drop that didn't wait for the end
                // would return first.
                std::thread::sleep(Duration::from_millis(100));
                ended.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
        let stuck = Arc::clone(&thread.stuck);
        assert!(time_to_drop(thread.window()) < MARGIN);
        assert!(time_to_drop(thread) < QUIT_WAIT);
        assert!(ended.load(Ordering::Relaxed), "the drop returned first");
        assert!(!stuck.load(Ordering::Relaxed));
    }

    /// A surface no compositor knows of, for a thread that never commits it.
    /// The connection still loads libwayland-client, as the engine's does.
    fn surface() -> WlSurface {
        let (ours, _theirs) = std::os::unix::net::UnixStream::pair().unwrap();
        let conn = Connection::from_socket(ours).unwrap();
        WlSurface::inert(conn.backend().downgrade())
    }

    #[test]
    fn a_commit_returns_once_the_thread_has_committed() {
        let committed = Arc::new(AtomicBool::new(false));
        let mut thread = Thread::spawn({
            let committed = Arc::clone(&committed);
            move |commands| {
                for command in commands {
                    match command {
                        Command::Commit(_, done) => {
                            // Long enough that a commit that didn't wait
                            // would return first.
                            std::thread::sleep(Duration::from_millis(100));
                            committed.store(true, Ordering::Relaxed);
                            let _ = done.send(());
                        }
                        Command::Forget(_, done) => {
                            let _ = done.send(());
                        }
                        Command::Quit => break,
                        Command::Draw(..) => {}
                    }
                }
            }
        })
        .unwrap();
        let window = thread.window();
        window.commit(surface());
        assert!(
            committed.load(Ordering::Relaxed),
            "the commit returned first"
        );
    }

    #[test]
    fn a_thread_that_never_answers_is_left_behind_after_the_limit() {
        let (thread, _release) = stuck_thread();
        let stuck = Arc::clone(&thread.stuck);
        let took = time_to_drop(thread);
        assert!((QUIT_WAIT..QUIT_WAIT + MARGIN).contains(&took), "{took:?}");
        assert!(stuck.load(Ordering::Relaxed));
        assert!(left_the_gpu_behind());
    }

    #[test]
    fn windows_dropped_while_the_thread_is_stuck_wait_once_between_them() {
        let (mut thread, _release) = stuck_thread();
        let windows: Vec<Window> = (0..3).map(|_| thread.window()).collect();
        let took = time_to_drop(windows);
        assert!((QUIT_WAIT..QUIT_WAIT + MARGIN).contains(&took), "{took:?}");
        let took = time_to_drop(thread);
        assert!(took < MARGIN, "the thread waited again: {took:?}");
    }
}
