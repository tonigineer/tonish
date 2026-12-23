use renderer::{InlayId, Scene};
use smithay_client_toolkit::shell::wlr_layer::Anchor;
use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The wl_output's global name, so that a shell can key per-monitor state on
/// it for as long as the monitor stays connected. A monitor plugged in again
/// gets a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutputId(pub u32);

/// The index of the surface in the list [`App::surfaces`] returned for its
/// output. A shell finds what to draw by indexing its own list the same way,
/// so the order of that list must not change while the output exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceId(pub usize);

/// Taken when the monitor appears, and again whenever the compositor
/// reports it otherwise, after which [`App::surfaces`] is asked for every
/// monitor again.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: OutputId,
    /// `None` on compositors without wl_output version 4, so a shell needs a
    /// screen that applies to any monitor.
    pub name: Option<String>,
    /// Logical pixels, from xdg-output, rather than the app's, since the app
    /// may work out its [`App::zoom`] from it. A compositor that does not
    /// send it gets a guessed 1920×1080, which is why shells should anchor
    /// to edges instead of positioning by this size.
    pub size: (f32, f32),
    /// An integer, because wl_output rounds a scale such as 1.5 up to 2.
    /// Surfaces are drawn at [`Paint::scale`], which is the exact one where
    /// the compositor offers fractional scaling.
    pub scale: i32,
    /// The monitor's current mode, where the compositor tells it: its
    /// pixels, as `size` lies, rotated where the monitor is, and its
    /// refresh rate in millihertz, 0 for one without, such as a virtual
    /// monitor.
    pub mode: Option<((i32, i32), i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Background,
    Bottom,
    Top,
    Overlay,
}

/// Mirrors the wlr-layer-shell requests one to one, so that the protocol's
/// documentation applies field by field, though in the app's pixels, which
/// [`App::zoom`] sets.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceSpec {
    /// Becomes the layer surface's namespace, behind a prefix the engine
    /// adds. Compositors match namespaces in rules such as sway's
    /// `layer_effects`, so renaming it breaks those rules in users' configs.
    pub name: &'static str,
    pub layer: Layer,
    pub anchor: Anchor,
    /// 0 along an axis leaves that length to the compositor. The protocol
    /// only allows that when the surface is anchored to both edges of that
    /// axis; otherwise the compositor ends the connection.
    pub size: (u32, u32),
    pub exclusive: i32,
    /// In the protocol's order: top, right, bottom, left.
    pub margin: (i32, i32, i32, i32),
    /// How far the surface draws past the box the fields above describe, on
    /// each side, in the protocol's order, as for a shadow. The engine grows
    /// the layer surface by it and keeps the band from the app: [`Paint`]
    /// and every pointer position are the box's, and the scene is drawn with
    /// its origin at the box's corner. The band takes no clicks and keeps no
    /// room for windows. Toward an edge the surface is anchored to, it can't
    /// be more than the margin there. Along an axis the compositor stretches
    /// the surface across, the band at its far end still takes clicks, since
    /// the surface's length there is the compositor's.
    pub shade: (u32, u32, u32, u32),
    /// `false` lets every click through to whatever is under the surface,
    /// as for figures shown over windows.
    pub input: bool,
    /// A part of the box, as x, y, width and height from its corner, that
    /// lets clicks through to what is under it while the rest of the box
    /// takes them, as where a surface draws over another of the app's that
    /// should still take its own clicks. Nothing without
    /// [`input`](Self::input).
    pub through: Option<(i32, i32, i32, i32)>,
    /// `false` keeps it on the CPU for good, for a surface drawn once and
    /// small: the CPU draws it in microseconds, while an EGL window holds
    /// its buffers for as long as the surface lives.
    pub gpu: bool,
    /// `true` for one given in the compositor's logical pixels already,
    /// which [`App::zoom`] leaves as it is, while [`Paint`] and the pointer
    /// stay in the app's pixels: for a surface whose edges have to land on
    /// logical pixels of the app's choosing, such as those that are whole
    /// physical ones at a monitor's fractional scale. At a zoom above 1, the
    /// app's whole pixels land on only some of the logical ones: at 1.25, 41
    /// lands on 51 and 42 on 53. [`logical`](crate::logical) makes a spec
    /// so.
    pub logical: bool,
}

/// One of the app's surfaces, for the events that happen on it and for
/// [`Redraw`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum On {
    Surface(OutputId, SurfaceId),
    /// The popup on this monitor.
    Popup(OutputId),
    /// The app's window.
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    /// The evdev code, as wl_pointer sends it.
    Other(u32),
}

/// How far a wheel or a touchpad scrolled, down being positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scroll {
    /// A wheel's notches, fractions of one from a wheel that turns finely,
    /// which the app gives a length of its own, such as a few rows.
    Steps(f32),
    /// A touchpad's, or another source's that moves with the hand, in the
    /// app's pixels, for what is under the fingers to follow them exactly.
    Pixels(f32),
}

/// The cursor over a spot of a surface, from cursor-shape-v1's names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Default,
    /// Over something that does something when clicked.
    Pointer,
    /// Over something that can be dragged.
    Grab,
    /// While something is dragged.
    Grabbing,
}

/// A key as the keyboard's layout makes it: one that edits, or a character
/// it types. Held, a key arrives again at the keyboard's rate of repeat.
/// Without libxkbcommon, only the keys that edit arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    /// Enter with Shift held, which the layout's state tells, so that only
    /// with a keymap.
    ShiftEnter,
    /// Tab, and with Shift, which completes what is typed, forward and back.
    Tab,
    ShiftTab,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    /// What moves a list by the rows it shows at once.
    PageUp,
    PageDown,
    Char(char),
    /// Control held with a letter, in lower case whatever Shift says, which
    /// types no character. Only with a keymap, and never with n or p, which
    /// arrive as Down and Up.
    Ctrl(char),
}

/// A layer surface of its own over the monitor rather than an xdg_popup,
/// which the compositor unmaps the moment a click lands outside it, so that
/// it can animate as it closes. The engine gives it an invisible xdg_popup
/// for the compositor's grab. The app places it, so it ends up exactly where
/// it was asked to be, even off the monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupSpec {
    /// The surface whose button press opened it, which the grab hangs from.
    pub parent: (OutputId, SurfaceId),
    /// On the monitor, from its top left corner, regardless of the room
    /// other surfaces keep. This and the rest are in the app's pixels, which
    /// [`App::zoom`] sets.
    pub at: (i32, i32),
    /// Room for everything it shows while it moves, so that it is never
    /// resized during an animation, which would make it flicker.
    pub size: (u32, u32),
    /// While `true`, it holds the grab: it gets the keyboard, and a click
    /// outside every surface of the app reaches [`App::popup_dismissed`]
    /// instead of the window under it. The grab starts once the popup shows
    /// with the keyboard, a frame or so later. Turned on in the batch of a
    /// button press, it names that press; otherwise it names the keyboard's
    /// entry into the popup as it maps, or its last key, as xdg-shell takes
    /// either, and without a keyboard it starts on the last press, if any.
    pub grab: bool,
    /// Without the grab, it still takes the keyboard when it is clicked,
    /// and gives it up when another window is, as a window does.
    pub on_demand: bool,
    /// The parts that take the pointer, each as x, y, width and height on
    /// the popup. Clicks elsewhere go to whatever is under it.
    /// While it holds the grab, the parts as they are when the grab starts
    /// take the pointer through the grab's own surface: Hyprland lets only
    /// that surface have the pointer during a grab, not the popup's.
    pub input: Vec<(i32, i32, i32, i32)>,
    /// Where the surface it opens from is on the popup, by its box, past
    /// any [`SurfaceSpec::shade`], for the grab's surface, which hangs
    /// from it.
    pub parent_at: (i32, i32),
}

/// A window as the compositor's other windows are, an xdg_toplevel, which
/// the compositor places, sizes, decorates and closes, rather than a layer
/// surface, which the app places. A window cannot ask to float: a rule by
/// its class does that in the compositor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSpec {
    /// Becomes the window's class, its app_id, behind a prefix the engine
    /// adds, as a surface's namespace does. Compositors match it in their
    /// window rules, so renaming it breaks those rules in users' configs.
    pub name: &'static str,
    pub title: String,
    /// Its size where the compositor leaves that to it, as for a floating
    /// window. This and `least` are in the app's pixels, which [`App::zoom`]
    /// sets for the monitor the window is on.
    pub size: (u32, u32),
    /// The least it is drawn at, which a compositor that tiles need not
    /// honour: narrower than this, the window is drawn this large and the
    /// compositor cuts it off.
    pub least: (u32, u32),
    /// Asked before the window maps, so that a compositor that takes it
    /// opens the window so from its first frame rather than a frame later.
    /// [`WindowMode::Maximized`] is asked again once the window has drawn a
    /// frame, since Hyprland drops it before the window maps.
    pub mode: WindowMode,
}

/// What a window asks the compositor to make of it, one state at a time,
/// though xdg-shell keeps maximized and fullscreen apart. Either is a
/// request, which a compositor may ignore, as sway ignores maximize: the
/// window is then as [`WindowMode::Normal`] has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowMode {
    /// Tiled or floating, as the compositor's rules say.
    #[default]
    Normal,
    /// The room the compositor gives a maximized window, which on Hyprland
    /// is the monitor less the bars' exclusive zones and the outer gaps,
    /// with the window's border.
    Maximized,
    /// The whole of the monitor the compositor puts it on, which names no
    /// monitor: the compositor picks the one, as it would place any window.
    Fullscreen,
}

/// Where something is from what it opens out of: a panel below a bar along
/// the top, to the right of one down the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// How a frame of a surface went, for an app that shows such figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// Building the scene and drawing it, up to handing it to the
    /// compositor.
    pub took: Duration,
    /// How long it waited for the GPU's thread, busy with other frames.
    pub waited: Duration,
    /// Drawn by the GPU's shader, rather than by the CPU rasteriser.
    pub gpu: bool,
}

/// Lends the engine's one scene, cleared before every draw, so that its
/// allocation is reused across frames and surfaces instead of every draw
/// allocating its own.
///
/// # Examples
///
/// An app drawn as the engine would draw it, without a compositor, as a
/// test does:
///
/// ```
/// use std::time::Instant;
///
/// use engine::renderer::{Point, Rect, Rgba, Scene};
/// use engine::{App, Output, OutputId, Paint, SurfaceId, SurfaceSpec};
///
/// struct Bar;
///
/// impl App for Bar {
///     fn surfaces(&mut self, _output: &Output) -> Vec<SurfaceSpec> {
///         Vec::new()
///     }
///
///     fn draw(&mut self, _output: OutputId, _surface: SurfaceId, paint: &mut Paint) {
///         paint.scene.push(Rect {
///             p0: Point::new(0.0, 0.0),
///             p1: Point::new(paint.size.0, paint.size.1),
///             color: Rgba::from_hex(0x1e1e2e, 1.0),
///         });
///     }
/// }
///
/// let mut scene = Scene::new();
/// let mut paint = Paint {
///     scene: &mut scene,
///     size: (1920.0, 32.0),
///     scale: 1.5,
///     time: Instant::now(),
/// };
/// Bar.draw(OutputId(1), SurfaceId(0), &mut paint);
/// assert_eq!(scene.shapes[0].bounds()[1], Point::new(1920.0, 32.0));
/// ```
pub struct Paint<'a> {
    pub scene: &'a mut Scene,
    /// The size the compositor configured, in the app's pixels, so that a
    /// shell lays out the same way at every scale. At an [`App::zoom`] other
    /// than 1, it need not be whole.
    pub size: (f32, f32),
    /// Physical pixels per one of the app's: [`App::zoom`] times the scale
    /// the compositor prefers for the surface, such as 1.5, where it offers
    /// fractional scaling, or times [`Output::scale`] otherwise. With
    /// fractional scaling, it follows a change of the monitor's scale, which
    /// [`Output::scale`] does not.
    pub scale: f32,
    /// When the engine started drawing the frame, which animations step
    /// their springs to. Passed in rather than read by the app, so that a
    /// shell's animations can be tested at any time.
    pub time: Instant,
}

/// What draws into an inlay, the surface of its own under the popup that a
/// [`Cutout`](renderer::Cutout) in the popup's frame shows, with OpenGL ES
/// on a thread of the inlay's own, so that what it draws, such as a
/// video's frames, never waits for the popup's frames, nor they for it.
/// Every method is called on that thread, with the inlay's context
/// current, in the order `start`, `paint` each time it is woken or the
/// cutout's size or the part of it that shows changes, and `stop`.
pub trait Painter: Send + Sync {
    /// Before the first paint. `gl` looks up the context's functions, and
    /// `wake` has the thread paint again, rung from any thread, as at a new
    /// frame of the painter's own.
    fn start(&self, gl: Gl, wake: Wake);

    /// Draws into framebuffer 0, `size` physical pixels, the whole of the
    /// cutout's box. At a size it has not drawn at, it draws whatever it
    /// shows, if only black, as the inlay's surface shows nothing until it
    /// has. `false` if it drew nothing new, which shows nothing new.
    fn paint(&self, size: (u32, u32)) -> bool;

    /// Before the inlay's window goes, to let go of what `start` made.
    fn stop(&self);
}

/// Looks up an OpenGL ES function by name, as `eglGetProcAddress` does,
/// for as long as it is held: a painter may look up more after
/// [`Painter::start`], as libmpv does as a video's hardware decoding
/// starts.
#[derive(Clone)]
pub struct Gl(Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>);

impl Gl {
    pub fn new(load: impl Fn(&CStr) -> *const c_void + Send + Sync + 'static) -> Self {
        Self(Arc::new(load))
    }

    /// Null where there is no such function.
    pub fn load(&self, name: &CStr) -> *const c_void {
        (self.0)(name)
    }
}

/// Has an inlay's thread call [`Painter::paint`] again, from any thread:
/// rung several times before it gets there, it paints once.
#[derive(Clone)]
pub struct Wake(Arc<dyn Fn() + Send + Sync>);

impl Wake {
    /// A wake that calls `ring`, for a painter tested without an inlay.
    pub fn new(ring: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(ring))
    }

    pub fn ring(&self) {
        (self.0)();
    }
}

/// Keeps the shell free of Wayland: it only says which surfaces it wants
/// and what is on them, so all of it can be tested without a compositor.
pub trait App {
    /// Called when the output appears, and for every output again after
    /// [`App::changed`] returns `true` or after an output changes, which
    /// gets a new [`Output`]. Returning no surfaces leaves the monitor
    /// without any.
    fn surfaces(&mut self, output: &Output) -> Vec<SurfaceSpec>;

    /// Asked right after [`App::surfaces`], for the same output: how many
    /// logical pixels each of the app's pixels takes on it, which grows or
    /// shrinks everything the app shows there. The engine works out the
    /// rest: everything it and the app trade is in the app's pixels, the
    /// specs, [`Paint`] and where the pointer is, all but [`Output::size`].
    /// A zoom that is not a number above 0 counts as 1.
    fn zoom(&self, _output: OutputId) -> f32 {
        1.0
    }

    /// Called when the compositor configures a surface with a new size, for
    /// every surface [`App::to_redraw`] names, and for every surface once
    /// more when the GPU takes over from the CPU. The scene starts empty
    /// each time, so `draw` paints the whole surface, not what changed.
    fn draw(&mut self, output: OutputId, surface: SurfaceId, paint: &mut Paint);

    /// Asked after every batch of events, whatever they were, so that any of
    /// the app's methods can lead to a redraw: the app keeps what changed
    /// until it is asked, and hands it over by taking it. A surface named
    /// several times in one batch is drawn once.
    fn to_redraw(&mut self) -> Redraw {
        Redraw::Nothing
    }

    /// Asked once, before the first output appears, so the set of files is
    /// fixed for the whole run. The engine watches their folders rather than
    /// the files, because editors save by writing a new file and renaming it
    /// over the old one, and a watch on the old file would go quiet.
    fn watched(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    /// `true` makes the engine ask [`App::surfaces`] again. A surface that
    /// keeps its name, its layer and its [`SurfaceSpec::gpu`] is changed in
    /// place and drawn again at the size the compositor gives it, without a
    /// blink. Any other is replaced, because a layer surface's namespace can
    /// never change and its layer only with a newer protocol version than
    /// the engine uses, and a surface that went to the GPU can't come back
    /// to the CPU, while one kept off it would need an EGL window. The
    /// surfaces after a replaced one on its layer are replaced too, since
    /// surfaces on a layer stack in the order they were made. A replaced
    /// surface blinks. A change that leaves every surface's spec as it was
    /// still needs [`App::to_redraw`] to show.
    fn changed(&mut self, _path: &Path) -> bool {
        false
    }

    /// Asked once, before anything else, because the socket also keeps a
    /// second instance in the same session from starting. `None` runs
    /// without one.
    fn socket(&self) -> Option<PathBuf> {
        None
    }

    /// A pointer button pressed on one of the app's surfaces, at `at` on it
    /// in the app's pixels.
    fn pressed(&mut self, _on: On, _at: (f32, f32), _button: Button) {}

    /// The button pressed on `on` was let go, at `at` on that surface, which
    /// may lie outside it after a drag.
    fn released(&mut self, _on: On, _at: (f32, f32), _button: Button) {}

    /// The pointer moved over `on`, or anywhere while a button pressed on it
    /// is held, to `at` on that surface.
    fn moved(&mut self, _on: On, _at: (f32, f32)) {}

    /// The wheel turned, or fingers moved on a touchpad, with the pointer
    /// over `on` at `at`. Up and down only. `shift` is whether Shift is
    /// held, none where the engine can't know: while no surface of the app
    /// has the keyboard, unless the compositor tells the modifiers anyway,
    /// and without libxkbcommon.
    fn scrolled(&mut self, _on: On, _at: (f32, f32), _scroll: Scroll, _shift: Option<bool>) {}

    /// The pointer left `on`, so that what lit up under it can go dark: no
    /// motion over it follows until the pointer comes back.
    fn left(&mut self, _on: On) {}

    /// Asked whenever the pointer enters a surface or moves over it or
    /// while dragging from it.
    fn cursor(&self, _on: On, _at: (f32, f32)) -> Cursor {
        Cursor::Default
    }

    /// A key typed on `on`, the surface the compositor gave the keyboard:
    /// the window, or a popup, the one that holds the grab or one that
    /// takes it on demand, once clicked. The other surfaces never get it.
    fn key(&mut self, _on: On, _key: Key) {}

    /// Asked after every batch of events, like [`App::to_redraw`]: the
    /// popups, at most one on each monitor, the monitor of its `parent`, and
    /// at most one of them holding the grab, since a second grab would have
    /// to hang from the first. A popup opens when one is asked for on its
    /// monitor, changes with it, and closes when none is. A click on another
    /// of the app's surfaces while one holds the grab arrives as
    /// [`App::pressed`].
    fn popups(&self) -> Vec<PopupSpec> {
        Vec::new()
    }

    /// A click outside every surface of the app ended the grab. The popup
    /// that held it stays until [`App::popups`] leaves it out, so that it
    /// can animate away.
    fn popup_dismissed(&mut self) {}

    /// The engine closed the popup on this monitor, as when the monitor went
    /// away. It does not open again until [`App::popups`] asks for something
    /// else there.
    fn popup_closed(&mut self, _output: OutputId) {}

    /// Asked after every batch of events, like [`App::popups`]: the window,
    /// which opens when one is asked for, takes a new title, least size or
    /// mode as it is, and closes when none is. One at most, since nothing
    /// needs a second.
    fn window(&self) -> Option<WindowSpec> {
        None
    }

    /// The compositor asked for the window to close, as at a click on its
    /// title bar's button, or it could not open. It stays until
    /// [`App::window`] leaves it out.
    fn window_closed(&mut self) {}

    /// The window is on this monitor now, the one it entered last, whose
    /// [`App::zoom`] it is drawn at. Until it has entered any, it is drawn
    /// at the first monitor's.
    fn window_entered(&mut self, _output: OutputId) {}

    /// The window was exported with xdg-foreign under `handle`, which
    /// another client takes to stack a dialog above the window, as
    /// xdg-desktop-portal does with `wayland:<handle>` as its
    /// `parent_window`; `None` once the window has gone and the handle names
    /// nothing. Never called on a compositor without xdg-foreign.
    fn window_exported(&mut self, _handle: Option<&str>) {}

    /// The monitor went away, after its popup, as when it was unplugged, or
    /// its surfaces were closed. One plugged in again comes as a new
    /// output, with an id of its own.
    fn output_removed(&mut self, _output: OutputId) {}

    /// Asked after every draw of a surface: whether it moves, so that the
    /// engine draws it again when the compositor is ready for its next
    /// frame. A surface the compositor doesn't show gets no frames, so its
    /// animation waits until it is shown again.
    fn animating(&self, _on: On) -> bool {
        false
    }

    /// Asked after every batch of events: whether every surface is drawn
    /// again and again from now, as `Options::draw_always` has it. `None`
    /// keeps what the command line said.
    fn draw_always(&self) -> Option<bool> {
        None
    }

    /// Asked after every batch of events: whether only the CPU draws from
    /// now. Turned on, the GPU stops, and every surface it drew is made
    /// again for the CPU; turned off, the GPU starts again after the next
    /// frame the CPU draws. `None` keeps what the command line said.
    fn cpu_only(&self) -> Option<bool> {
        None
    }

    /// The GPU stopped, as [`App::cpu_only`] asked.
    fn gpu_stopped(&mut self) {}

    /// Whether the popup that asks for the grab takes it, which a click
    /// outside ends. One that doesn't still has the keyboard, and stays
    /// through a click outside it.
    fn popup_grab(&self) -> bool {
        true
    }

    /// The most frames a second the surface is drawn while it animates.
    /// `None` takes every frame the compositor offers, at the monitor's
    /// refresh rate.
    fn max_fps(&self, _on: On) -> Option<f32> {
        None
    }

    /// Asked after every batch of events, like [`App::to_redraw`]: `true`
    /// makes the engine ask [`App::surfaces`] again for every monitor, as
    /// after [`App::changed`], so that a surface can come or go on a
    /// message. Unlike a change of the settings, it leaves an open popup
    /// open, unless the surface it hangs from is replaced.
    fn to_reshape(&mut self) -> bool {
        false
    }

    /// Asked after every batch of events, like [`App::to_redraw`]: `true`
    /// ends the engine, as a quit message does, for an app that ends
    /// itself, as at a click.
    fn to_quit(&mut self) -> bool {
        false
    }

    /// Asked after every batch of events, like [`App::to_redraw`]: whether
    /// the monitors are kept from idling. While `true`, each surface of
    /// [`App::surfaces`] has an idle inhibitor, which keeps the monitor it
    /// shows on from dimming, locking or blanking for want of input, and an
    /// idle daemon that hears of idleness through ext-idle-notify from
    /// acting. The compositor honours one only while its surface is
    /// visible, so a monitor whose every surface a window covers may still
    /// idle. A compositor without idle-inhibit-unstable-v1 keeps nothing
    /// awake.
    fn awake(&self) -> bool {
        false
    }

    /// Asked after every batch of events, like [`App::to_redraw`]: when to
    /// ask [`App::to_redraw`] again although nothing else happens, as a
    /// clock needs at the turn of each minute. The engine sets a timer for
    /// it, and sets it again only when the answer changes, so an app that
    /// works it out anew each time should give the same instant until it
    /// passes.
    fn wake(&self) -> Option<Instant> {
        None
    }

    /// A frame was drawn. A frame for the GPU is reported once the GPU's
    /// thread has drawn it, in a later batch of events. What the app changes
    /// in answer, its popup or what to draw, is asked for at once.
    fn drew(&mut self, _on: On, _drawn: Drawn) {}

    /// The GPU has taken over drawing, on this device as OpenGL names it.
    fn gpu_started(&mut self, _device: &str) {}

    /// [`App::draw`] for the popup on this monitor.
    fn draw_popup(&mut self, _output: OutputId, _paint: &mut Paint) {}

    /// What draws inlay `id`, asked when a frame of a popup cuts it out with
    /// [`Scene::cut_out`] and no inlay shows it yet, once the GPU runs. The
    /// engine then places a surface of its own under the popup, at the
    /// cutout's box, until a frame no longer cuts it out, and draws into it
    /// with the painter. `None` leaves the cutout empty, until the popup
    /// opens again. Only a popup's frames get inlays: a cutout on a layer
    /// surface or the window only clears what lies under it.
    fn painter(&mut self, _id: InlayId) -> Option<Arc<dyn Painter>> {
        None
    }

    /// Inlay `id` can't show, once each time a popup opens and cuts it out:
    /// without the GPU, as with `--disable-gpu`, [`App::cpu_only`] or a GPU
    /// that failed, on a compositor without wl_subcompositor, or because its
    /// thread or its EGL window failed. Its cutout shows what is under the
    /// popup until the app draws something else there.
    fn inlay_failed(&mut self, _id: InlayId) {}

    /// [`App::draw`] for the window, at every size the compositor gives it.
    fn draw_window(&mut self, _paint: &mut Paint) {}

    /// One line from a client, already trimmed. The engine owns the socket
    /// and the app the meaning of the messages, so that the protocol can grow
    /// without touching Wayland code.
    fn message(&mut self, _text: &str) -> Reply {
        Reply {
            text: "error: no messages are understood".into(),
            quit: false,
        }
    }
}

/// `Everything` is a variant of its own so that an app need not list its
/// surfaces to draw them all.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Redraw {
    #[default]
    Nothing,
    Everything,
    /// Surfaces that are gone by the time the engine asks, or that the
    /// compositor has not configured yet, are skipped; a configure draws them
    /// anyway.
    Surfaces(Vec<On>),
}

/// `quit` is part of the reply rather than a call the app makes, because the
/// app has no hold on the event loop, which is what keeps it testable.
pub struct Reply {
    /// One line, like the message. No length goes with it, because clients
    /// read until the connection closes.
    pub text: String,
    pub quit: bool,
}
