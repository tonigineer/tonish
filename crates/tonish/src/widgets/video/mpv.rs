//! libmpv, loaded as a video starts to play rather than linked, as NVML is,
//! so that tonish runs where mpv isn't installed, and let go once the
//! player ends, which [`engine::trim`] then hands back. It holds the few
//! functions tonish calls, as libmpv's headers declare them for its client
//! API 2: `client.h`, `render.h` and `render_gl.h`.

use std::ffi::{CStr, CString, c_char, c_double, c_int, c_ulong, c_void};
use std::mem::ManuallyDrop;
use std::ptr;
use std::sync::Arc;

use engine::{Gl, Wake};
use libloading::Library;

/// What libmpv returns on success.
const SUCCESS: c_int = 0;

/// `mpv_format`.
const FORMAT_STRING: c_int = 1;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;

/// `mpv_event_id`.
const EVENT_SHUTDOWN: c_int = 1;
const EVENT_SET_PROPERTY_REPLY: c_int = 4;
const EVENT_END_FILE: c_int = 7;
const EVENT_PROPERTY_CHANGE: c_int = 22;
const EVENT_HOOK: c_int = 25;

/// `mpv_end_file_reason`.
const END_FILE_ERROR: c_int = 4;

/// The reply's number of tonish's own `on_load` hook, which
/// [`Told::Loading`] tells of.
const ON_LOAD: u64 = 1;

/// `mpv_render_param_type`.
const RENDER_INVALID: c_int = 0;
const RENDER_API_TYPE: c_int = 1;
const RENDER_OPENGL_INIT_PARAMS: c_int = 2;
const RENDER_OPENGL_FBO: c_int = 3;
const RENDER_FLIP_Y: c_int = 4;

/// `mpv_render_update_flag`: a new frame is due.
const UPDATE_FRAME: u64 = 1;

/// `mpv_handle` and `mpv_render_context`, which tonish only passes back.
type Handle = c_void;
type RenderContext = c_void;

#[repr(C)]
struct Event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct EventProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

/// The start of `mpv_event_end_file`, which is all tonish reads.
#[repr(C)]
struct EventEndFile {
    reason: c_int,
    error: c_int,
}

/// `mpv_event_hook`, its name unread: tonish adds one hook.
#[repr(C)]
struct EventHook {
    _name: *const c_char,
    id: u64,
}

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct OpenglInitParams {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
struct OpenglFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

/// libmpv's functions, while its library is loaded.
struct Lib {
    // Holds the library the functions below are in.
    _lib: Library,
    create: unsafe extern "C" fn() -> *mut Handle,
    initialize: unsafe extern "C" fn(*mut Handle) -> c_int,
    set_option_string: unsafe extern "C" fn(*mut Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(*mut Handle, *mut *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(*mut Handle, u64, *mut *const c_char) -> c_int,
    set_property_async:
        unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int, *mut c_void) -> c_int,
    observe_property: unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int) -> c_int,
    get_property_string: unsafe extern "C" fn(*mut Handle, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
    hook_add: unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int) -> c_int,
    hook_continue: unsafe extern "C" fn(*mut Handle, u64) -> c_int,
    wait_event: unsafe extern "C" fn(*mut Handle, c_double) -> *mut Event,
    terminate_destroy: unsafe extern "C" fn(*mut Handle),
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    render_create:
        unsafe extern "C" fn(*mut *mut RenderContext, *mut Handle, *mut RenderParam) -> c_int,
    render_set_update_callback: unsafe extern "C" fn(
        *mut RenderContext,
        Option<unsafe extern "C" fn(*mut c_void)>,
        *mut c_void,
    ),
    render_update: unsafe extern "C" fn(*mut RenderContext) -> u64,
    render_render: unsafe extern "C" fn(*mut RenderContext, *mut RenderParam) -> c_int,
    render_free: unsafe extern "C" fn(*mut RenderContext),
}

impl Lib {
    fn load() -> Result<Self, String> {
        // SAFETY: loading libmpv runs no code of its own beyond what its
        // libraries do to load.
        let lib = unsafe { Library::new("libmpv.so.2") }.map_err(|e| e.to_string())?;
        macro_rules! get {
            ($name:literal) => {
                // SAFETY: each symbol has the type libmpv's headers give it.
                *unsafe { lib.get($name) }.map_err(|e| e.to_string())?
            };
        }
        let version: unsafe extern "C" fn() -> c_ulong = get!(b"mpv_client_api_version\0");
        // SAFETY: as declared, taking nothing.
        let major = unsafe { version() } >> 16;
        if major != 2 {
            return Err(format!("libmpv's client API is {major}, not 2"));
        }
        Ok(Self {
            create: get!(b"mpv_create\0"),
            initialize: get!(b"mpv_initialize\0"),
            set_option_string: get!(b"mpv_set_option_string\0"),
            command: get!(b"mpv_command\0"),
            command_async: get!(b"mpv_command_async\0"),
            set_property_async: get!(b"mpv_set_property_async\0"),
            observe_property: get!(b"mpv_observe_property\0"),
            get_property_string: get!(b"mpv_get_property_string\0"),
            free: get!(b"mpv_free\0"),
            hook_add: get!(b"mpv_hook_add\0"),
            hook_continue: get!(b"mpv_hook_continue\0"),
            wait_event: get!(b"mpv_wait_event\0"),
            terminate_destroy: get!(b"mpv_terminate_destroy\0"),
            error_string: get!(b"mpv_error_string\0"),
            render_create: get!(b"mpv_render_context_create\0"),
            render_set_update_callback: get!(b"mpv_render_context_set_update_callback\0"),
            render_update: get!(b"mpv_render_context_update\0"),
            render_render: get!(b"mpv_render_context_render\0"),
            render_free: get!(b"mpv_render_context_free\0"),
            _lib: lib,
        })
    }

    fn error(&self, code: c_int) -> String {
        // SAFETY: libmpv's error strings are static, and it names unknown
        // codes too.
        let text = unsafe { CStr::from_ptr((self.error_string)(code)) };
        text.to_string_lossy().into_owned()
    }
}

/// Why a core didn't start.
#[derive(Debug)]
pub(super) enum Failed {
    /// libmpv isn't there, or isn't one tonish speaks to.
    Missing(String),
    /// libmpv is, and refused.
    Refused(String),
}

/// A player core, destroyed as the last of its holders lets go: the
/// player, its event thread and the painter.
pub(super) struct Core {
    /// Let go after the handle is destroyed, as its last user.
    lib: ManuallyDrop<Lib>,
    handle: *mut Handle,
}

// SAFETY: libmpv's client API may be called from any thread ("generally
// fully thread-safe", client.h), and `wait_event`, which only one thread
// may call at a time, is called by the event thread alone.
unsafe impl Send for Core {}
// SAFETY: as above.
unsafe impl Sync for Core {}

impl Drop for Core {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, and nothing calls on it after this,
        // nor did the render context outlive it: a painter that held one
        // keeps the core for good.
        unsafe { (self.lib.terminate_destroy)(self.handle) };
        // SAFETY: dropped once, here, and nothing calls into it after.
        unsafe { ManuallyDrop::drop(&mut self.lib) };
        engine::trim();
    }
}

/// A property mpv tells of as it changes, an event that ends playing, or
/// a property set.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Told {
    /// `name`'s new value, `None` where it has none, as `duration` before
    /// the file loads.
    Text(&'static str, Option<String>),
    Number(&'static str, Option<f64>),
    Flag(&'static str, Option<bool>),
    /// A file didn't play, for this reason.
    Failed(String),
    /// A property [`Core::set_async`] set, by the reply's number it was
    /// given, whether mpv took the value or not.
    Set(u64),
    /// A file is about to open, mpv's ytdl hook done with it, and mpv waits
    /// until [`Core::carry_on`] is called with this.
    Loading(u64),
    /// The core is ending.
    Shutdown,
}

/// The properties tonish observes, each by its index, which mpv hands back
/// with its changes.
const OBSERVED: [(&str, c_int); 8] = [
    ("media-title", FORMAT_STRING),
    ("duration", FORMAT_DOUBLE),
    ("time-pos", FORMAT_DOUBLE),
    ("pause", FORMAT_FLAG),
    ("eof-reached", FORMAT_FLAG),
    ("volume", FORMAT_DOUBLE),
    ("mute", FORMAT_FLAG),
    ("speed", FORMAT_DOUBLE),
];

fn c(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| format!("{text:?} holds a nul"))
}

/// `args` as `mpv_command` takes them, a list ended by a null, and the
/// strings it points into, which are to outlive it.
fn c_list(args: &[&str]) -> Result<(Vec<CString>, Vec<*const c_char>), String> {
    let owned: Vec<CString> = args.iter().map(|a| c(a)).collect::<Result<_, _>>()?;
    let mut list: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
    list.push(ptr::null());
    Ok((owned, list))
}

impl Core {
    /// libmpv loaded and a core started with `options`, each set before
    /// it starts, observing what [`Core::next`] tells of.
    pub fn start(options: &[(&str, &str)]) -> Result<Self, Failed> {
        let lib = Lib::load().map_err(Failed::Missing)?;
        // SAFETY: as declared, taking nothing; null where it fails.
        let handle = unsafe { (lib.create)() };
        if handle.is_null() {
            return Err(Failed::Refused("mpv_create failed".into()));
        }
        // Dropped from here on, it destroys the handle.
        let core = Self {
            lib: ManuallyDrop::new(lib),
            handle,
        };
        for (name, value) in options {
            let (n, v) = (
                c(name).map_err(Failed::Refused)?,
                c(value).map_err(Failed::Refused)?,
            );
            // SAFETY: a live handle, and two strings libmpv copies.
            let r = unsafe { (core.lib.set_option_string)(handle, n.as_ptr(), v.as_ptr()) };
            if r != SUCCESS {
                let e = core.lib.error(r);
                return Err(Failed::Refused(format!("option {name}={value}: {e}")));
            }
        }
        // SAFETY: a live handle, not yet initialised.
        let r = unsafe { (core.lib.initialize)(handle) };
        if r != SUCCESS {
            return Err(Failed::Refused(core.lib.error(r)));
        }
        for (i, (name, format)) in OBSERVED.iter().enumerate() {
            let n = c(name).map_err(Failed::Refused)?;
            // SAFETY: a live handle, and a string libmpv copies.
            unsafe { (core.lib.observe_property)(handle, i as u64, n.as_ptr(), *format) };
        }
        // At priority 0, after the ytdl hook's: a Lua script's hook at 10
        // is mpv's -40 (`mp.add_hook` in mpv's defaults.lua), and the lower
        // runs first (client.h). The ytdl hook's result is there then. The
        // hook deletes it again at the file's end, and a read after
        // `END_FILE` found it gone 5 times in 20.
        // SAFETY: a live handle, and a string libmpv copies.
        unsafe { (core.lib.hook_add)(handle, ON_LOAD, c"on_load".as_ptr(), 0) };
        Ok(core)
    }

    /// Runs `args`, as mpv's input.conf would, and waits for it: not on
    /// the inlay's thread, which [`Core::command_async`] and
    /// [`Core::set_async`] serve.
    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let (_owned, mut list) = c_list(args)?;
        // SAFETY: a live handle, and a list of strings ended by a null,
        // which libmpv reads before it returns.
        let r = unsafe { (self.lib.command)(self.handle, list.as_mut_ptr()) };
        (r == SUCCESS)
            .then_some(())
            .ok_or_else(|| self.lib.error(r))
    }

    /// Runs `args` without waiting, as any thread may: libmpv marks it safe
    /// to call from a render thread. A command that fails only as it runs
    /// is not told of: `loadfile`, the one tonish runs this way, fails as
    /// it is queued or not at all (`cmd_loadfile` in mpv's `command.c`).
    pub fn command_async(&self, args: &[&str]) -> Result<(), String> {
        let (_owned, mut list) = c_list(args)?;
        // SAFETY: as for `command`, and no reply is asked for, which
        // `next` would pass over.
        let r = unsafe { (self.lib.command_async)(self.handle, 0, list.as_mut_ptr()) };
        (r == SUCCESS)
            .then_some(())
            .ok_or_else(|| self.lib.error(r))
    }

    /// Property `name`'s value as text, as mpv formats it; none where it
    /// has none, or there is no such property.
    pub fn text(&self, name: &str) -> Option<String> {
        let n = c(name).ok()?;
        // SAFETY: a live handle, and a string libmpv reads before it
        // returns; a string of mpv's own, or null.
        let value = unsafe { (self.lib.get_property_string)(self.handle, n.as_ptr()) };
        if value.is_null() {
            return None;
        }
        // SAFETY: a string mpv ended with a nul, and freed once, with
        // `mpv_free`, as client.h asks, after it was copied.
        unsafe {
            let text = CStr::from_ptr(value).to_string_lossy().into_owned();
            (self.lib.free)(value.cast());
            Some(text)
        }
    }

    /// Lets mpv go on with the file that [`Told::Loading`] told of. mpv
    /// serves calls while it waits, from the event thread too.
    pub fn carry_on(&self, hook: u64) {
        // SAFETY: a live handle, and the hook's own id, as mpv gave it.
        unsafe { (self.lib.hook_continue)(self.handle, hook) };
    }

    /// Sets property `name` to `value` without waiting, as the inlay's
    /// thread may: libmpv marks it safe to call from a render thread.
    /// `reply`, unless 0, comes back as [`Told::Set`] once it is set,
    /// which is how a call after it is sure to come after it: mpv may run
    /// asynchronous calls in any order (client.h).
    pub fn set_async(&self, name: &str, value: &str, reply: u64) {
        let (Ok(n), Ok(v)) = (c(name), c(value)) else {
            return;
        };
        let mut data = v.as_ptr();
        // SAFETY: a live handle, and a string, given as a pointer to it as
        // MPV_FORMAT_STRING takes it, which libmpv copies before it returns.
        unsafe {
            (self.lib.set_property_async)(
                self.handle,
                reply,
                n.as_ptr(),
                FORMAT_STRING,
                (&raw mut data).cast(),
            )
        };
    }

    /// The next event, waiting for it as long as it takes. On the event
    /// thread alone.
    pub fn next(&self) -> Told {
        loop {
            // SAFETY: a live handle, on the one thread that waits on it.
            let event = unsafe { &*(self.lib.wait_event)(self.handle, -1.0) };
            if let Some(told) = self.read(event) {
                return told;
            }
        }
    }

    /// What `event` tells of, if anything tonish follows.
    fn read(&self, event: &Event) -> Option<Told> {
        match event.event_id {
            EVENT_SHUTDOWN => Some(Told::Shutdown),
            EVENT_SET_PROPERTY_REPLY => {
                (event.reply_userdata != 0).then_some(Told::Set(event.reply_userdata))
            }
            EVENT_HOOK if event.reply_userdata == ON_LOAD => {
                // SAFETY: a HOOK event's data is its mpv_event_hook, valid
                // until the next wait.
                let hook = unsafe { &*event.data.cast::<EventHook>() };
                Some(Told::Loading(hook.id))
            }
            EVENT_END_FILE => {
                // SAFETY: an END_FILE event's data is its mpv_event_end_file,
                // valid until the next wait.
                let end = unsafe { &*event.data.cast::<EventEndFile>() };
                (end.reason == END_FILE_ERROR).then(|| Told::Failed(self.lib.error(end.error)))
            }
            EVENT_PROPERTY_CHANGE => {
                let &(name, format) = OBSERVED.get(event.reply_userdata as usize)?;
                // SAFETY: a PROPERTY_CHANGE event's data is its
                // mpv_event_property, valid until the next wait.
                let p = unsafe { &*event.data.cast::<EventProperty>() };
                // Where the property has no value, as `duration` before the
                // file loads, mpv gives it no format.
                let given = p.format == format && !p.data.is_null();
                // SAFETY: the value is of the format it was observed in,
                // which `given` checked, valid until the next wait.
                Some(unsafe {
                    match format {
                        FORMAT_STRING => Told::Text(
                            name,
                            given.then(|| {
                                let s = *p.data.cast::<*const c_char>();
                                CStr::from_ptr(s).to_string_lossy().into_owned()
                            }),
                        ),
                        FORMAT_DOUBLE => {
                            Told::Number(name, given.then(|| *p.data.cast::<c_double>()))
                        }
                        _ => Told::Flag(name, given.then(|| *p.data.cast::<c_int>() != 0)),
                    }
                })
            }
            _ => None,
        }
    }
}

/// A render context, which draws the core's video with OpenGL. Made, used
/// and freed on one thread with one OpenGL context current, as libmpv asks
/// (render.h): [`Render::new`]'s caller keeps to that.
pub(super) struct Render {
    raw: *mut RenderContext,
    core: Arc<Core>,
    // Boxed, so that the addresses mpv holds stay put, and held until the
    // context is freed, after which mpv calls neither.
    _gl: Box<Gl>,
    _wake: Box<Wake>,
}

// SAFETY: made, used and dropped on the inlay's thread alone, which the
// painter's mutex leaves it on; another thread only forgets it.
unsafe impl Send for Render {}

unsafe extern "C" fn load(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `ctx` is the `Gl` the render context holds, and `name` a
    // string mpv passes.
    unsafe { (*ctx.cast::<Gl>()).load(CStr::from_ptr(name)) as *mut c_void }
}

unsafe extern "C" fn updated(ctx: *mut c_void) {
    // SAFETY: `ctx` is the `Wake` the render context holds. Ringing calls
    // into no libmpv function, as a callback must not.
    unsafe { (*ctx.cast::<Wake>()).ring() };
}

impl Render {
    /// A render context on `core`, drawing through the functions `gl`
    /// looks up, `wake` rung whenever a frame is due.
    ///
    /// # Safety
    ///
    /// The thread has the OpenGL context `gl` looks up current, and calls
    /// every method of the context's, and drops it, with it current.
    pub unsafe fn new(core: &Arc<Core>, gl: Gl, wake: Wake) -> Result<Self, String> {
        let (gl, wake) = (Box::new(gl), Box::new(wake));
        let mut init = OpenglInitParams {
            get_proc_address: load,
            get_proc_address_ctx: (&raw const *gl).cast_mut().cast(),
        };
        let mut params = [
            RenderParam {
                kind: RENDER_API_TYPE,
                data: c"opengl".as_ptr().cast_mut().cast(),
            },
            RenderParam {
                kind: RENDER_OPENGL_INIT_PARAMS,
                data: (&raw mut init).cast(),
            },
            RenderParam {
                kind: RENDER_INVALID,
                data: ptr::null_mut(),
            },
        ];
        let mut raw = ptr::null_mut();
        let lib = &core.lib;
        // SAFETY: a live handle and the parameters render.h asks for, which
        // libmpv reads before it returns, on the thread with the context
        // current, as the caller promises.
        let r = unsafe { (lib.render_create)(&mut raw, core.handle, params.as_mut_ptr()) };
        if r != SUCCESS {
            return Err(lib.error(r));
        }
        // SAFETY: a live render context, and a callback whose `Wake` lives
        // until the context is freed.
        unsafe {
            (lib.render_set_update_callback)(
                raw,
                Some(updated),
                (&raw const *wake).cast_mut().cast(),
            )
        };
        Ok(Self {
            raw,
            core: Arc::clone(core),
            _gl: gl,
            _wake: wake,
        })
    }

    /// Whether a new frame is due, as mpv asks to be asked after each ring
    /// of the wake.
    pub fn frame_due(&self) -> bool {
        // SAFETY: a live render context, on its thread.
        unsafe { (self.core.lib.render_update)(self.raw) & UPDATE_FRAME != 0 }
    }

    /// Draws the frame due, or the last again, into framebuffer 0, `w` by
    /// `h` physical pixels, the right way up for EGL's window.
    pub fn draw(&self, (w, h): (u32, u32)) -> Result<(), String> {
        let mut fbo = OpenglFbo {
            fbo: 0,
            w: w as c_int,
            h: h as c_int,
            internal_format: 0,
        };
        let mut flip: c_int = 1;
        let mut params = [
            RenderParam {
                kind: RENDER_OPENGL_FBO,
                data: (&raw mut fbo).cast(),
            },
            RenderParam {
                kind: RENDER_FLIP_Y,
                data: (&raw mut flip).cast(),
            },
            RenderParam {
                kind: RENDER_INVALID,
                data: ptr::null_mut(),
            },
        ];
        // SAFETY: a live render context, on its thread, and the parameters
        // render.h asks for, read before it returns.
        let r = unsafe { (self.core.lib.render_render)(self.raw, params.as_mut_ptr()) };
        (r == SUCCESS)
            .then_some(())
            .ok_or_else(|| self.core.lib.error(r))
    }
}

impl Drop for Render {
    fn drop(&mut self) {
        let lib = &self.core.lib;
        // SAFETY: a live render context, on its thread, freed once; the
        // callback goes first, so that the `Wake` is never rung after.
        unsafe {
            (lib.render_set_update_callback)(self.raw, None, ptr::null_mut());
            (lib.render_free)(self.raw);
        }
    }
}
