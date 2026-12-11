//! The player the tests play with, which needs no libmpv: a link plays at
//! once as a made-up video 6:05 long, 1:42 in, and its painter clears its
//! inlay to one colour. And the feed they load, which needs no yt-dlp: a
//! load comes back at once, with made-up videos.

use std::ffi::{CStr, c_float, c_uint, c_void};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use engine::renderer::InlayId;
use engine::{Gl, Wake};

use super::feed::{Entry, Failure};
use super::mpv::Told;
use super::player::{self, Playing, State, Status};
use crate::config::VideoSettings;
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

/// Plays `link` as the made-up video, at the volume `settings` start it
/// at. Always true: under test, nothing plays with libmpv.
pub(super) fn play(link: &str, settings: &VideoSettings) -> bool {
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
            volume: f64::from(settings.volume),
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
