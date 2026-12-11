//! The player the tests play with, which needs no libmpv: a link plays at
//! once as a made-up video 6:05 long, 1:42 in, and its painter clears its
//! inlay to one colour.

use std::ffi::{CStr, c_float, c_uint, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use engine::renderer::InlayId;
use engine::{Gl, Wake};

use super::mpv::Told;
use super::player::{self, Playing, State, Status};
use crate::sync::lock;

/// The made-up video's title, length and time, in seconds.
pub(crate) const TITLE: &str = "A made-up video";
pub(crate) const LENGTH: f64 = 365.0;
pub(crate) const POSITION: f64 = 102.0;

/// The colour the painter clears to, a green no video frame would be
/// mistaken for.
pub(crate) const COLOR: [f32; 3] = [0.0, 1.0, 0.0];

/// Set, a link plays as on a machine without libmpv.
static NO_MPV: AtomicBool = AtomicBool::new(false);

/// Every link from now on plays as on a machine without libmpv.
pub(crate) fn without_mpv() {
    NO_MPV.store(true, Ordering::Relaxed);
}

/// Plays `link` as the made-up video. Always true: under test, nothing
/// plays with libmpv.
pub(super) fn play(link: &str) -> bool {
    if NO_MPV.load(Ordering::Relaxed) {
        player::stand_in_status(Status::NoMpv);
        return true;
    }
    player::stand_in_status(Status::Playing(Playing {
        id: InlayId::new(),
        state: State {
            link: link.to_owned(),
            title: Some(TITLE.to_owned()),
            length: Some(LENGTH),
            position: POSITION,
            ..State::default()
        },
        sound_only: false,
    }));
    true
}

/// Pauses or resumes the made-up video, as mpv tells of it; at its end,
/// resuming starts it again. Always true, as for [`play`].
pub(super) fn pause(paused: bool, ended: bool) -> bool {
    if ended && !paused {
        player::stand_in_told(&Told::Flag("eof-reached", Some(false)));
        player::stand_in_told(&Told::Number("time-pos", Some(0.0)));
    }
    player::stand_in_told(&Told::Flag("pause", Some(paused)));
    true
}

/// A painter that clears to [`COLOR`], for the video `id` names while it
/// plays.
pub(super) fn painter(id: InlayId) -> Option<Arc<dyn engine::Painter>> {
    match player::status() {
        Status::Playing(p) if p.id == id && p.state.error.is_none() => {
            Some(Arc::new(Clear::default()))
        }
        _ => None,
    }
}

type ClearColor = unsafe extern "C" fn(c_float, c_float, c_float, c_float);
type ClearFn = unsafe extern "C" fn(c_uint);

const COLOR_BUFFER_BIT: c_uint = 0x4000;

#[derive(Default)]
struct Clear {
    functions: Mutex<Option<(ClearColor, ClearFn)>>,
}

impl engine::Painter for Clear {
    fn start(&self, gl: Gl, _wake: Wake) {
        let look = |name: &CStr| gl.load(name);
        let (color, clear) = (look(c"glClearColor"), look(c"glClear"));
        if color.is_null() || clear.is_null() {
            return;
        }
        // SAFETY: OpenGL ES's own functions, of the types its headers give
        // them.
        *lock(&self.functions) = Some(unsafe {
            (
                std::mem::transmute::<*const c_void, ClearColor>(color),
                std::mem::transmute::<*const c_void, ClearFn>(clear),
            )
        });
    }

    fn paint(&self, _size: (u32, u32)) -> bool {
        let Some((color, clear)) = *lock(&self.functions) else {
            return false;
        };
        let [r, g, b] = COLOR;
        // SAFETY: on the inlay's thread, with its context current, as the
        // engine paints.
        unsafe {
            color(r, g, b, 1.0);
            clear(COLOR_BUFFER_BIT);
        }
        true
    }

    fn stop(&self) {
        *lock(&self.functions) = None;
    }
}
