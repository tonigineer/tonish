use std::os::unix::net::UnixStream;
use std::time::Instant;

use calloop::generic::Generic;
use calloop::signals::{Signal, Signals};
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken};
use renderer::Scene;
use smithay_client_toolkit::{
    compositor::CompositorState,
    delegate_registry, delegate_shm,
    output::OutputState,
    reexports::calloop_wayland_source::WaylandSource,
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{SeatState, pointer::cursor_shape::CursorShapeManager},
    shell::{wlr_layer::LayerShell, xdg::XdgShell},
    shm::{Shm, ShmHandler, slot::SlotPool},
    subcompositor::SubcompositorState,
};
use tracing::{debug, info, warn};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_seat},
};

use crate::app::{App, On, PopupSpec, Redraw};
use crate::socket::{self, Socket};

mod draw;
mod gpu;
mod idle;
mod inlay;
mod input;
mod keys;
mod outputs;
mod popup;
mod scale;
mod surface;
mod watch;
mod window;
mod zoom;

use gpu::GlesState;
pub(crate) use scale::Scale;
use surface::Out;
pub(crate) use surface::Target;
use watch::Watch;
pub use zoom::{Landing, lands, logical};

/// Whether surfaces are drawn with OpenGL ES once it has started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gpu {
    /// The GPU starts in the background after the first frame, which the
    /// CPU draws, and every surface moves to it once it is ready, so that
    /// the panels appear at once and nothing waits for the GPU.
    #[default]
    Enabled,
    /// Every surface on the CPU, for the memory: measured with NVIDIA's
    /// driver, the GPU adds about 100 MB to tonish even while idle.
    Disabled,
}

/// How the engine runs, as the command line sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub gpu: Gpu,
    /// Every surface is drawn again as soon as it has been drawn, without
    /// waiting for the compositor's next frame, unless [`App::max_fps`] caps
    /// it: to see how many frames a second tonish reaches.
    pub draw_always: bool,
}

/// Returns `Ok` after a quit message, [`App::to_quit`], SIGINT (Ctrl+C) or
/// SIGTERM, once the loop has finished what it was doing, and an error once
/// the compositor has gone. The errors are strings, because the only thing a
/// caller does with them is print them. Afterwards, the process ends through
/// [`leave`](crate::leave) if [`left_the_gpu_behind`](crate::left_the_gpu_behind).
pub fn run(app: Box<dyn App>, options: Options) -> Result<(), String> {
    let Options { gpu, draw_always } = options;
    // Before connecting to Wayland, so that a second instance stops before
    // it has made a single surface.
    let listening = app.socket().map(|path| socket::listen(&path)).transpose()?;
    let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland display: {e}"))?;
    let (globals, queue) = registry_queue_init(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<Engine> = EventLoop::try_new().map_err(|e| e.to_string())?;
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|e| e.to_string())?;

    // A signalfd on the loop instead of a handler, so that a signal is
    // handled between events like any other input and never interrupts the
    // engine halfway through a frame.
    let signals = Signals::new(&[Signal::SIGINT, Signal::SIGTERM]).map_err(|e| e.to_string())?;
    event_loop
        .handle()
        .insert_source(signals, |event, _, engine| {
            info!(signal = ?event.signal(), "shutting down");
            engine.quit = true;
        })
        .map_err(|e| e.error.to_string())?;

    // Declared after the event loop, so that it is dropped first: the file is
    // gone before the clients' connections close with the loop, and a client
    // waiting for tonish to end can start a new one at once.
    let _socket: Option<Socket> = match listening {
        Some((listener, socket)) => {
            let clients = event_loop.handle();
            event_loop
                .handle()
                .insert_source(
                    Generic::new(listener, Interest::READ, Mode::Level),
                    move |_, listener, _| {
                        while let Ok((stream, _)) = listener.accept() {
                            let _ = stream.set_nonblocking(true);
                            let mut line = Vec::new();
                            let _ = clients.insert_source(
                                Generic::new(stream, Interest::READ, Mode::Level),
                                move |_, stream, engine| Ok(engine.client(stream, &mut line)),
                            );
                        }
                        Ok(PostAction::Continue)
                    },
                )
                .map_err(|e| e.error.to_string())?;
            Some(socket)
        }
        None => None,
    };

    crate::nudge::listen(&event_loop.handle())?;
    let shm = Shm::bind(&globals, &qh).map_err(|_| "no wl_shm")?;
    let watch = Watch::start(app.watched(), &event_loop.handle())?;

    let compositor = CompositorState::bind(&globals, &qh).map_err(|_| "no wl_compositor")?;
    let subcompositor =
        SubcompositorState::bind(compositor.wl_compositor().clone(), &globals, &qh).ok();
    let mut engine = Engine {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        subcompositor,
        layer_shell: LayerShell::bind(&globals, &qh)
            .map_err(|_| "no layer shell (wlr-layer-shell)")?,
        pool: SlotPool::new(1 << 16, &shm).map_err(|e| e.to_string())?,
        warmed: 0,
        shm,
        qh: qh.clone(),
        conn: conn.clone(),
        handle: event_loop.handle(),
        seat_state: SeatState::new(&globals, &qh),
        xdg_shell: XdgShell::bind(&globals, &qh).ok(),
        cursor_shapes: CursorShapeManager::bind(&globals, &qh).ok(),
        viewporter: globals.bind(&qh, 1..=1, ()).ok(),
        fractional_scales: globals.bind(&qh, 1..=1, ()).ok(),
        idle: idle::Idle::bind(&globals, &qh),
        exporter: globals.bind(&qh, 1..=1, ()).ok(),
        pointers: Vec::new(),
        keyboards: Vec::new(),
        keymap: None,
        modifiers: keys::Modifiers::default(),
        // wl_keyboard's version 4 sends its own, and before, these are
        // what compositors commonly use.
        repeat_info: (25, 600),
        repeating: None,
        pressed: None,
        pressed_now: false,
        keyed: None,
        keys_on: None,
        grab: None,
        window: None,
        popups: Vec::new(),
        wanted: Vec::new(),
        grab_failed: false,
        grab_pressed: false,
        wake: None,
        outs: Vec::new(),
        reshapes: 0,
        app,
        scene: Scene::new(),
        gpu,
        draw_always,
        gles: GlesState::NotStarted,
        watch,
        quit: false,
    };

    if engine.viewporter.is_none() || engine.fractional_scales.is_none() {
        warn!(
            "the compositor has no fractional scaling, so at a scale such as 1.5 it shrinks panels drawn at 2"
        );
    }

    while !engine.quit {
        // The other sources' callbacks never fail, so the error is the
        // connection's. calloop wraps it twice, in texts of its own such as
        // "underlying IO error" that leave out the error itself.
        if let Err(e) = event_loop.dispatch(None, &mut engine) {
            let mut cause: &dyn std::error::Error = &e;
            while let Some(inner) = cause.source() {
                cause = inner;
            }
            return Err(format!("lost the connection to the compositor: {cause}"));
        }
        if engine.app.to_quit() {
            info!("shutting down");
            break;
        }
        if engine.app.to_reshape() {
            engine.reshape(false);
        }
        engine.follow_app();
        engine.reap_inlays();
        engine.follow_awake();
        engine.update_popups();
        engine.update_window();
        engine.redraw();
        // Once more for what the app changed in answer to the frames the
        // CPU drew just now, which it hears of in the middle of drawing,
        // such as a surface that is to show what another showed: no event
        // may come to ask again soon.
        engine.update_popups();
        engine.redraw();
        engine.set_wake();
        engine.pressed_now = false;
    }
    // Destroys the surfaces and sends that, so the panels are gone before a
    // client waiting for the end hears about it.
    drop(engine);
    let _ = conn.flush();
    Ok(())
}

struct Engine {
    registry_state: RegistryState,
    output_state: OutputState,
    compositor: CompositorState,
    /// `None` on a compositor without wl_subcompositor, where no inlay
    /// shows.
    subcompositor: Option<SubcompositorState>,
    layer_shell: LayerShell,
    shm: Shm,
    pool: SlotPool,
    /// The bytes [`Engine::warm_pool`] last warmed the pool for, or tried
    /// to, so that it doesn't try again at every frame.
    warmed: usize,
    qh: QueueHandle<Engine>,
    /// For EGL, which works on the connection's wl_display, for a reshape's
    /// `wl_display.sync`, and for a flush outside the loop's.
    conn: Connection,
    /// For the source that hears from the GPU's thread, added only when the
    /// thread starts.
    handle: LoopHandle<'static, Engine>,
    seat_state: SeatState,
    /// `None` on a compositor without xdg-shell, where no popup takes a
    /// grab and no window opens.
    xdg_shell: Option<XdgShell>,
    /// `None` on a compositor without cursor-shape-v1, which then shows
    /// whatever cursor it likes over the surfaces.
    cursor_shapes: Option<CursorShapeManager>,
    /// `None` on a compositor without wp_viewporter, where the grab's
    /// transparent surface takes a buffer as large as itself, surfaces
    /// keep to whole scales, and an inlay shows whole, as nothing can cut
    /// it to the monitor or to the scene's window.
    viewporter: Option<popup::WpViewporter>,
    /// `None` on a compositor without wp_fractional_scale_v1, where surfaces
    /// keep to the output's whole scale.
    fractional_scales: Option<scale::WpFractionalScaleManagerV1>,
    /// `None` on a compositor without xdg-foreign, where another client's
    /// dialog for the window, such as the file chooser, is stacked as the
    /// compositor likes.
    exporter: Option<window::ZxdgExporterV2>,
    pointers: Vec<input::Pointer>,
    keyboards: Vec<(wl_seat::WlSeat, wl_keyboard::WlKeyboard)>,
    /// The layout of the keyboard last given one, which says what keys
    /// type. `None` without libxkbcommon, or before the compositor sends it.
    keymap: Option<keys::Keymap>,
    modifiers: keys::Modifiers,
    /// How many times a second a held key repeats, and after how many
    /// milliseconds, as the compositor has it, and the key repeating now.
    repeat_info: (i32, i32),
    repeating: Option<(u32, RegistrationToken)>,
    /// The last button press, which a grab the app asked for in the
    /// press's batch of events names, as [`PopupSpec::grab`] asks, and any
    /// other grab where the keyboard has given no serial.
    pressed: Option<(wl_seat::WlSeat, u32)>,
    /// A button press came in this batch of events, so that a grab the app
    /// asks for in it names the press.
    pressed_now: bool,
    /// The keyboard's last entry into a surface of the app, or its last key
    /// press, which a grab the app asked for without a press names.
    keyed: Option<(wl_seat::WlSeat, u32)>,
    /// The surface of the app's the keyboard last entered, until it leaves,
    /// which every key is typed on.
    keys_on: Option<On>,
    /// The invisible xdg_popup over one popup that holds the grab. Before
    /// `outs`, so that it is dropped first: an xdg_popup has to go before the
    /// surface it hangs from.
    grab: Option<popup::Grab>,
    /// Before `gles`, as `outs` is, so that its EGL window goes while the
    /// GPU's thread still runs.
    window: Option<window::Open>,
    /// At most one on each monitor.
    popups: Vec<popup::Shown>,
    /// [`App::popups`]'s answer when last asked, so that a popup opens or
    /// changes only when the answer does.
    wanted: Vec<PopupSpec>,
    /// Taking the grab failed for this answer of [`App::popups`], so that it
    /// isn't tried again at every batch.
    grab_failed: bool,
    /// The grab the app asks for now was first asked for in the batch of a
    /// button press, so that it names the press rather than the keyboard's
    /// event.
    grab_pressed: bool,
    /// [`App::wake`]'s answer, and the timer set for it.
    wake: Option<(Instant, RegistrationToken)>,
    /// Before `outs`, so that the inhibitors are destroyed before their
    /// surfaces as the engine ends.
    idle: idle::Idle,
    outs: Vec<Out>,
    /// How many reshapes have been, which numbers the sync each sends.
    reshapes: u64,
    app: Box<dyn App>,
    scene: Scene,
    gpu: Gpu,
    draw_always: bool,
    gles: GlesState,
    watch: Option<Watch>,
    quit: bool,
}

impl Engine {
    /// The client asking to quit keeps its connection, which closes when the
    /// process ends: its read then returns once the shell is really gone.
    fn client(&mut self, stream: &UnixStream, line: &mut Vec<u8>) -> PostAction {
        let Some(text) = socket::read_line(stream, line) else {
            return PostAction::Continue;
        };
        let reply = self.app.message(&text);
        debug!(msg = %text, reply = %reply.text, "message");
        socket::reply(stream, &reply.text);
        if reply.quit {
            info!(msg = %text, "shutting down");
            self.quit = true;
            PostAction::Disable
        } else {
            PostAction::Remove
        }
    }

    /// Keeps one timer, at the instant the app asks to be woken at. Its
    /// event ends a dispatch like any other, after which the loop asks the
    /// app what to draw.
    fn set_wake(&mut self) {
        let at = self.app.wake();
        if self.wake.map(|(when, _)| when) == at {
            return;
        }
        if let Some((_, token)) = self.wake.take() {
            self.handle.remove(token);
        }
        let Some(at) = at else {
            return;
        };
        let timer = self
            .handle
            .insert_source(Timer::from_deadline(at), |_, _, e: &mut Engine| {
                e.wake = None;
                TimeoutAction::Drop
            });
        match timer {
            Ok(token) => self.wake = Some((at, token)),
            Err(e) => warn!("cannot set the timer the app asked for: {e}"),
        }
    }

    fn redraw(&mut self) {
        let redraw = self.app.to_redraw();
        if redraw == Redraw::Nothing {
            return;
        }
        for t in self.targets(redraw) {
            self.draw(t);
        }
    }
}

impl ShmHandler for Engine {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Engine {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_shm!(Engine);
delegate_registry!(Engine);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Output, OutputId, Paint, SurfaceId, SurfaceSpec};

    struct Nothing;

    impl App for Nothing {
        fn surfaces(&mut self, _: &Output) -> Vec<SurfaceSpec> {
            Vec::new()
        }
        fn draw(&mut self, _: OutputId, _: SurfaceId, _: &mut Paint) {}
    }

    #[test]
    fn without_a_wayland_display_it_says_so() {
        // SAFETY: nextest runs each test in a process of its own.
        unsafe {
            std::env::remove_var("WAYLAND_SOCKET");
            std::env::set_var("WAYLAND_DISPLAY", "tonish-no-such-display");
        }
        let err = run(Box::new(Nothing), Options::default()).unwrap_err();
        assert!(err.starts_with("no Wayland display"), "{err}");
    }
}
