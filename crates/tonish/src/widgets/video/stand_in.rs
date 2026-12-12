//! What every test plays, loads and resolves with in place of libmpv and
//! yt-dlp, which a test run may lack, and which would reach YouTube.
//!
//! - The player: a link plays at once as a made-up video 6:05 long, 1:42
//!   in, or where the record of what was watched or the current video has
//!   it start, and its painter clears its inlay to [`COLOR`]. A test may
//!   have a load without the login fail as yt-dlp would
//!   ([`fails_without_login`]), and the stand-in loads it again with the
//!   login where yt-dlp's words ask for it, as the player does.
//! - The feed: a load comes back at once, with the made-up videos of
//!   [`FEED`], or as [`feed_answers`] has it.
//! - The resolves ahead: they answer with the made-up video once
//!   [`hold_resolves`] lets them, and fail without the login as a load
//!   does, with their shims and pipes in the folder [`resolve_into`] gives.
//!   Without one, nothing is resolved.

use std::ffi::{CStr, c_float, c_uint, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::renderer::InlayId;
use engine::{Gl, Wake};

use super::current::{self, Current};
use super::feed::{Entry, Failure};
use super::login::{self, Asked};
use super::mpv::Told;
use super::player::{self, Playing, State, Status, Way};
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

/// What a load without the login fails with, as yt-dlp's stderr, once a
/// test has it fail.
static FAILS: Mutex<Option<String>> = Mutex::new(None);

/// The ways the links loaded, in order, a load again with the login its
/// own.
static WAYS: Mutex<Vec<Way>> = Mutex::new(Vec::new());

/// What mpv says of a link whose yt-dlp failed.
pub(crate) const LOAD_FAILED: &str = "loading failed";

/// Every load and every resolve ahead without the login from now on
/// fails, yt-dlp saying `stderr`.
pub(crate) fn fails_without_login(stderr: &str) {
    *lock(&FAILS) = Some(stderr.to_owned());
}

/// The ways the links loaded, in order.
pub(super) fn ways() -> Vec<Way> {
    lock(&WAYS).clone()
}

/// Plays `current` as the made-up video, as it says: from where a load
/// would ask mpv to start it, or else [`POSITION`], paused or not, at its
/// volume, mute and speed. Loaded the `way` given, without the login it
/// fails as [`fails_without_login`] has it, unless yt-dlp's words ask for
/// the login and the way holds it back for a retry: then it loads again
/// with it, as the player does. Always true: under test, nothing plays with
/// libmpv.
pub(super) fn play(current: &Current, way: &Way) -> bool {
    lock(&WAYS).push(way.clone());
    if NO_MPV.load(Ordering::Relaxed) {
        player::stand_in_status(Status::NoMpv);
        return true;
    }
    let fails = lock(&FAILS).clone().filter(|_| way.cookies.is_none());
    if let Some(stderr) = fails {
        match (login::heard(&stderr), &way.retry) {
            (Asked::Login | Asked::Bot, Some(cookies)) => lock(&WAYS).push(Way {
                cookies: Some(cookies.clone()),
                retry: None,
                shim: way.shim.clone(),
            }),
            _ => {
                current::forget();
                player::stand_in_status(Status::Playing(Playing {
                    id: InlayId::new(),
                    state: State {
                        link: current.link.clone(),
                        error: Some(LOAD_FAILED.to_owned()),
                        ..State::default()
                    },
                    sound_only: false,
                }));
                return true;
            }
        }
    }
    player::stand_in_status(Status::Playing(Playing {
        id: InlayId::new(),
        state: State {
            link: current.link.clone(),
            title: Some(TITLE.to_owned()),
            length: Some(LENGTH),
            position: current.position.unwrap_or(POSITION),
            paused: current.paused,
            volume: current.volume,
            muted: current.muted,
            speed: current.speed,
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

/// Seeks the made-up video to `to` seconds, as mpv tells of it. Always
/// true, as for [`play`].
pub(super) fn seek(to: f64) -> bool {
    player::stand_in_told(&Told::Number("time-pos", Some(to)));
    true
}

/// Sets the made-up video's volume, and unmutes it, as mpv tells of them.
/// Always true, as for [`play`].
pub(super) fn volume(volume: f64) -> bool {
    player::stand_in_told(&Told::Number("volume", Some(volume)));
    player::stand_in_told(&Told::Flag("mute", Some(false)));
    true
}

/// Mutes or unmutes the made-up video, as mpv tells of it. Always true,
/// as for [`play`].
pub(super) fn mute(muted: bool) -> bool {
    player::stand_in_told(&Told::Flag("mute", Some(muted)));
    true
}

/// Plays the made-up video at `speed`, as mpv tells of it. Always true,
/// as for [`play`].
pub(super) fn speed(speed: f64) -> bool {
    player::stand_in_told(&Told::Number("speed", Some(speed)));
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

/// The made-up feed: each video's title, channel and length, in seconds,
/// none for the live one.
pub(crate) const FEED: [(&str, &str, Option<u32>); 12] = [
    (
        "Building a tiny Wayland compositor in a weekend",
        "Low Level Lounge",
        Some(2292),
    ),
    (
        "The quiet engineering of night trains",
        "Rail Notes",
        Some(1065),
    ),
    (
        "Ten minutes of rain on a tin roof",
        "Slow Sounds",
        Some(603),
    ),
    (
        "Why every map projection lies to you",
        "Atlas Club",
        Some(1351),
    ),
    (
        "Restoring a 1970s synthesizer, part 3",
        "Bench Work",
        Some(2468),
    ),
    ("How sourdough actually rises", "Kitchen Physics", Some(836)),
    ("A walk through Kyoto at dawn", "Walk Along", Some(3734)),
    ("Lo-fi beats to write Rust to", "Night Shift Radio", None),
    (
        "The physics of a perfect skipping stone",
        "Fluid Matters",
        Some(567),
    ),
    (
        "Inside a chip fab, step by step",
        "Silicon Story",
        Some(1780),
    ),
    (
        "Mountain bike line choice, explained",
        "Trail Lab",
        Some(912),
    ),
    (
        "The strange history of the QWERTY keyboard",
        "Type History",
        Some(1145),
    ),
];

/// What a load of the stand-in feed comes back with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum FeedAnswer {
    /// The videos of [`FEED`].
    #[default]
    Videos,
    /// None, as for a browser logged out of YouTube.
    Nothing,
    /// A failure, as yt-dlp's [`FAILURE`].
    Fails,
    /// None, as without yt-dlp.
    NoYtDlp,
}

/// Why the stand-in feed fails, as yt-dlp says.
pub(crate) const FAILURE: &str = "could not find firefox cookies database";

static FEED_ANSWER: Mutex<FeedAnswer> = Mutex::new(FeedAnswer::Videos);
static LOADS: AtomicUsize = AtomicUsize::new(0);

/// Every load of the feed from now on comes back with `answer`.
pub(crate) fn feed_answers(answer: FeedAnswer) {
    *lock(&FEED_ANSWER) = answer;
}

/// How many loads of the feed ran.
pub(crate) fn loads() -> usize {
    LOADS.load(Ordering::Relaxed)
}

/// The made-up feed's videos, the one without a length live.
pub(crate) fn entries() -> Vec<Entry> {
    (FEED.iter().enumerate())
        .map(|(i, &(title, channel, length))| Entry {
            id: format!("made-up-{i}"),
            link: format!("https://www.youtube.com/watch?v=made-up-{i}"),
            title: title.to_owned(),
            channel: channel.to_owned(),
            length,
            live: length.is_none(),
            thumb: None,
        })
        .collect()
}

/// A load of the feed, as [`FEED_ANSWER`] says. Always some: under test,
/// nothing runs yt-dlp.
pub(super) fn load_feed() -> Option<Result<Vec<Entry>, Failure>> {
    LOADS.fetch_add(1, Ordering::Relaxed);
    Some(match *lock(&FEED_ANSWER) {
        FeedAnswer::Videos => Ok(entries()),
        FeedAnswer::Nothing => Ok(Vec::new()),
        FeedAnswer::Fails => Err(Failure::Said(FAILURE.into())),
        FeedAnswer::NoYtDlp => Err(Failure::Missing("No such file or directory".into())),
    })
}

/// The folder the shims and pipes of resolves ahead go into, once a test
/// gives one: without, nothing is resolved.
static AHEAD_FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Set, a resolve waits until it is cleared.
static HELD: AtomicBool = AtomicBool::new(false);
/// The links resolved ahead, in the order their resolves started, and
/// whether each took the login.
static RESOLVED: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());

/// What the made-up answer made with the login holds of the browser's
/// cookies, as yt-dlp's does, which no file may hold.
pub(crate) const COOKIES: &str = "made-up login cookies";

/// The shims and pipes of resolves ahead go into `folder` from now on.
pub(crate) fn resolve_into(folder: &Path) {
    *lock(&AHEAD_FOLDER) = Some(folder.to_owned());
}

pub(super) fn ahead_folder() -> Option<PathBuf> {
    lock(&AHEAD_FOLDER).clone()
}

/// Every resolve from now on waits until `held` is false again, as one
/// that runs a while.
pub(crate) fn hold_resolves(held: bool) {
    HELD.store(held, Ordering::Relaxed);
}

/// The links resolved ahead, in the order their resolves started, those
/// that wait included, and whether each took the login.
pub(crate) fn resolved() -> Vec<(String, bool)> {
    lock(&RESOLVED).clone()
}

/// The resolve of `link` ahead, `with_login` or not, started, which is
/// told as the queue starts it rather than by its thread: two threads
/// started one after the other may run in either order.
pub(super) fn started(link: &str, with_login: bool) {
    lock(&RESOLVED).push((link.to_owned(), with_login));
}

/// A resolve of `link` ahead, `with_login` or not, as yt-dlp would answer
/// once [`hold_resolves`] lets it: the made-up video, with [`COOKIES`] where
/// it took the login, or without the login, the stderr a load without it
/// fails with ([`fails_without_login`]). Always some: under test, nothing
/// runs yt-dlp.
pub(super) fn resolve(link: &str, with_login: bool) -> Option<Result<Vec<u8>, String>> {
    while HELD.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let fails = lock(&FAILS).clone().filter(|_| !with_login);
    Some(match (fails, with_login) {
        (Some(stderr), _) => Err(stderr),
        (None, false) => {
            Ok(format!(r#"{{"webpage_url": "{link}", "title": "{TITLE}"}}"#).into_bytes())
        }
        (None, true) => Ok(format!(
            r#"{{"webpage_url": "{link}", "title": "{TITLE}", "cookies": "{COOKIES}"}}"#
        )
        .into_bytes()),
    })
}
