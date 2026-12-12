//! The one video that plays: a libmpv core made at [`play`], which plays the
//! link through yt-dlp once the card can show the video, or can't, and a
//! thread of its own that waits for mpv's events and turns them into the
//! [`State`] the card draws. The card is drawn again only when what it
//! shows changes, the time once a second, not at each of mpv's many
//! changes of the position, which is noted then in the record of what was
//! watched and in the current video.
//!
//! Nothing plays while no card shows the video: the last card's closing
//! pauses it, sound and all, and keeps it loaded, so that the next opening
//! carries on at once. After [`LET_GO`] closed, the core goes, and the next
//! opening loads the current video again where it was, as it does after
//! tonish started again.
//!
//! A YouTube video loads through the answer resolved ahead where there is
//! one, and without the login first, unless YouTube asked this machine
//! for it within [`login::HOUR`] ([`ahead`], [`login`]). Where yt-dlp says
//! it wants the login, the same core loads it again with it, before mpv
//! tries the link on its own.

use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use engine::renderer::InlayId;
use tracing::{debug, info, warn};

use super::ahead::{self, Shim};
use super::current::{self, Current};
use super::login::{self, Asked};
use super::mpv::{Core, Failed, Told};
use super::painter::Painter;
use super::{feed, tell, watched};
use crate::config::{Quality, VideoSettings};
use crate::sync::lock;

/// What the card shows of a video.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    /// As it was asked to play.
    pub link: String,
    /// As mpv names it: the page's title, or the file's name.
    pub title: Option<String>,
    /// In seconds, once mpv knows it.
    pub length: Option<f64>,
    pub position: f64,
    pub paused: bool,
    /// At its end, where it stays, its last frame showing.
    pub ended: bool,
    /// Why it didn't play, as mpv says.
    pub error: Option<String>,
    /// mpv's, from 0 to 100, which it plays at whether muted or not.
    pub volume: f64,
    pub muted: bool,
    /// As a factor of the video's own.
    pub speed: f64,
}

/// mpv's own until it tells otherwise.
impl Default for State {
    fn default() -> Self {
        Self {
            link: String::new(),
            title: None,
            length: None,
            position: 0.0,
            paused: false,
            ended: false,
            error: None,
            volume: 100.0,
            muted: false,
            speed: 1.0,
        }
    }
}

/// Whole seconds, as the card shows a time.
fn seconds(v: f64) -> u64 {
    v.max(0.0) as u64
}

impl State {
    fn new(link: &str) -> Self {
        Self {
            link: link.to_owned(),
            ..Self::default()
        }
    }

    /// The state after mpv told of `told`, and whether what the card shows
    /// changed with it: the title, the length or the time to the second,
    /// a pause, the end, a failure, the volume to the whole, the mute or
    /// the speed.
    pub(super) fn after(&mut self, told: &Told) -> bool {
        fn set<T: PartialEq>(field: &mut T, value: T) -> bool {
            let changed = *field != value;
            *field = value;
            changed
        }
        match told {
            Told::Text("media-title", title) => {
                let title = title.clone().filter(|t| !t.is_empty());
                set(&mut self.title, title)
            }
            Told::Number("duration", length) => {
                let shown = self.length.map(seconds) != length.map(seconds);
                self.length = *length;
                shown
            }
            Told::Number("time-pos", position) => {
                let position = position.unwrap_or(0.0).max(0.0);
                let shown = seconds(self.position) != seconds(position);
                self.position = position;
                shown
            }
            Told::Flag("pause", paused) => set(&mut self.paused, paused.unwrap_or(false)),
            Told::Flag("eof-reached", ended) => set(&mut self.ended, ended.unwrap_or(false)),
            Told::Number("volume", volume) => {
                let volume = volume.unwrap_or(100.0);
                let shown = self.volume.round() != volume.round();
                self.volume = volume;
                shown
            }
            Told::Flag("mute", muted) => set(&mut self.muted, muted.unwrap_or(false)),
            Told::Number("speed", speed) => set(&mut self.speed, speed.unwrap_or(1.0)),
            Told::Failed(reason) => {
                self.error = Some(reason.clone());
                true
            }
            _ => false,
        }
    }
}

/// What the player is doing, for the card.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Status {
    /// Nothing was played, or it was stopped.
    #[default]
    Idle,
    /// libmpv isn't there to play with.
    NoMpv,
    Playing(Playing),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Playing {
    /// What the card's cutout names, which the engine asks a painter for.
    pub id: InlayId,
    pub state: State,
    /// The video can't show, as without the GPU, so its sound plays alone.
    pub sound_only: bool,
}

// ── The player ───────────────────────────────────────────────────────────────

/// The player's core while one plays.
struct Player {
    id: InlayId,
    core: Arc<Core>,
    load: Load,
    /// Where its link starts, in seconds, once it loads; none from its
    /// beginning.
    start: Option<f64>,
    /// Closes as the event thread ends.
    ended: mpsc::Receiver<()>,
}

/// A link held back from its core until the card can show the video, or
/// until it can't, and then loaded once. Loaded while the video is off, a
/// file without sound has nothing that plays, which mpv ends ("no audio or
/// video data played"), and `idle` the core with it. The first of the two
/// to come gives the link, with whether the video is on. A card that
/// closes first leaves it held back until one opens again.
#[derive(Debug, PartialEq)]
pub(super) struct Load(Option<String>);

impl Load {
    pub fn new(link: &str) -> Self {
        Self(Some(link.to_owned()))
    }

    /// The painter turned the video on, its render context there to take
    /// it.
    pub fn painted(&mut self) -> Option<(String, bool)> {
        self.take(true)
    }

    /// The inlay can't show the video, so that its sound plays alone.
    pub fn failed(&mut self) -> Option<(String, bool)> {
        self.take(false)
    }

    fn take(&mut self, video: bool) -> Option<(String, bool)> {
        self.0.take().map(|link| (link, video))
    }
}

/// What the painter's turning the video on replies with, once it is set,
/// which has the player load a link it holds back.
pub(super) const VIDEO_ON: u64 = 1;

/// Whether a card shows the video, on any monitor, active, pinned or
/// waiting.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Card {
    Open,
    /// Since the last one closed, none before one opened; and whether the
    /// video played as it closed, which it does again at the next opening.
    Closed {
        since: Option<Instant>,
        plays_on: bool,
    },
}

static PLAYER: Mutex<Option<Player>> = Mutex::new(None);
static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
static CARD: Mutex<Card> = Mutex::new(Card::Closed {
    since: None,
    plays_on: false,
});

/// How long [`stop_quietly`] waits for mpv to end, as the GPU's thread is
/// waited for.
const QUIT_WAIT: Duration = Duration::from_secs(2);

/// How long no card shows the video before the player lets go of its
/// core, and of the memory and the stream it holds while paused. The next
/// opening loads it again where it was.
const LET_GO: Duration = Duration::from_secs(60 * 60);

// ── How a link loads ─────────────────────────────────────────────────────────

/// mpv's options, set before its core starts, but for those the settings
/// give, which [`options`] adds.
const OPTIONS: [(&str, &str); 5] = [
    ("vo", "libmpv"),
    ("ytdl", "yes"),
    // Stays at the last frame at the end, rather than ending the core,
    // which `idle` would then do.
    ("keep-open", "yes"),
    // Ends the core once the link fails, which nothing else plays after.
    // Before its first file, the core waits, as it does while `Load` holds
    // the link back.
    ("idle", "once"),
    // No video until the inlay's render context is there to take it: video
    // starts without one only to fail (render.h), and the card may be
    // closed. The painter turns it on as it starts and off as it stops, so
    // that a card opened again shows the video where it is, and one that
    // can't show it plays the sound alone. `Load` holds the link back
    // until then.
    ("vid", "no"),
];

/// The YouTube clients yt-dlp asks for a video: its own choice, but for
/// `web`. With a login it asks `tv_downgraded` and `web`, and solves
/// YouTube's challenge in the player of each, only to drop `web`'s
/// formats, which want a PO token it has none of. Without `web`, a resolve
/// with the login gave the same formats, title and subtitles in 3.2 s
/// against 4.0 s (medians of 3, Big Buck Bunny, yt-dlp 2026.12.06,
/// December 2026). The cost falls on a Premium account alone, whose `web`
/// formats need no token, its Premium ones among them. Without a login,
/// yt-dlp never asks `web`, and nothing changes (`_get_requested_clients`
/// in its `extractor/youtube/_video.py`).
pub(super) const CLIENTS: &str = "youtube:player_client=default,-web";

/// The format yt-dlp is asked for, `quality`'s height at the most.
pub(super) fn format(quality: Quality) -> String {
    match quality.height() {
        Some(height) => format!("bestvideo[height<=?{height}]+bestaudio/best"),
        None => "bestvideo+bestaudio/best".to_owned(),
    }
}

/// mpv's options for a video played with `settings`: [`OPTIONS`], the
/// height yt-dlp is asked for at the most, whether it decodes on the GPU,
/// the volume it starts at, and the ytdl hook's, which runs `shim` in place
/// of yt-dlp where there is one.
pub(super) fn options(
    settings: &VideoSettings,
    shim: Option<&Path>,
) -> Vec<(&'static str, String)> {
    let decoding = if settings.hardware_decoding {
        "auto-safe"
    } else {
        "no"
    };
    // Each of yt-dlp's formats a track of its own, as the hook's
    // `all_formats` has it by default, has mpv open the video's decoder
    // twice, for the codec the hook names and again for the stream's own
    // (`formats_to_edl` in mpv's ytdl_hook.lua, libmpv 0.42.0): 0.17 s of
    // every load, measured through tonish. tonish never picks another of
    // those tracks.
    let mut hook = "ytdl_hook-all_formats=no".to_owned();
    // In the one value, as mpv takes the option once. The hook splits the
    // path at `:` and the option at `,`, which no shim's path holds
    // (`ahead`'s folder).
    if let Some(shim) = shim {
        hook.push_str(&format!(",ytdl_hook-ytdl_path={}", shim.display()));
    }
    let set = [
        ("ytdl-format", format(settings.quality)),
        ("hwdec", decoding.to_owned()),
        ("volume", settings.volume.to_string()),
        ("script-opts", hook),
    ];
    (OPTIONS
        .iter()
        .map(|&(name, value)| (name, value.to_owned())))
    .chain(set)
    .collect()
}

/// What mpv's `ytdl-raw-options` gets with `login`, the browser whose
/// login yt-dlp plays with, so that a video that needs one plays too; none
/// without a login.
pub(super) fn cookies(login: &str) -> Option<String> {
    let login = login.trim();
    (!login.is_empty()).then(|| format!("cookies-from-browser={}", feed::browser(login)))
}

/// What mpv's `ytdl-raw-options` gets before a link loads: the YouTube
/// [`CLIENTS`], and the login `cookies` where the load takes it. The
/// clients go with every link, as yt-dlp's YouTube extractor alone reads
/// them.
pub(super) fn raw_options(cookies: Option<&str>) -> Vec<String> {
    let clients = format!("extractor-args={CLIENTS}");
    std::iter::once(clients)
        .chain(cookies.map(str::to_owned))
        .collect()
}

/// How a link loads: with the login or without it, and through a shim.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Way {
    /// The login, as [`cookies`] gives it, which [`raw_options`] hands
    /// `ytdl-raw-options` before the link loads.
    pub cookies: Option<String>,
    /// The login held back, which the link loads again with, once, where
    /// yt-dlp asks for it.
    pub retry: Option<String>,
    /// What mpv's ytdl hook runs in place of yt-dlp, which hands it the
    /// answer resolved ahead, or waits for it. Kept as long as the core,
    /// which runs it again as it loads again with the login.
    pub shim: Option<Arc<Shim>>,
}

/// How `link` loads with `settings`: a YouTube video through its answer
/// resolved ahead where there is one, and without the login first, unless
/// YouTube asked this machine for it within [`login::HOUR`]; any other
/// link with the login, where it is set.
pub(super) fn way(link: &str, settings: &VideoSettings) -> Way {
    let cookies = cookies(&settings.login);
    if watched::youtube_id(link).is_none() {
        return Way {
            cookies,
            ..Way::default()
        };
    }
    let shim = ahead::shim(link, settings.quality);
    if shim.is_some() {
        debug!(link = %link, "video plays as resolved ahead");
    }
    match login::takes(&settings.login) {
        true => Way {
            cookies,
            retry: None,
            shim,
        },
        false => Way {
            cookies: None,
            retry: cookies,
            shim,
        },
    }
}

// ── Playing ──────────────────────────────────────────────────────────────────

pub(crate) fn status() -> Status {
    lock(&STATUS).clone()
}

fn set(status: Status) {
    *lock(&STATUS) = status;
    tell();
}

/// Plays `link`, in place of what played before, as the video's
/// `settings` say: through yt-dlp, with `video.login` as [`way`] has it, at
/// `video.quality` at the most, and so on, from where it was left.
pub(crate) fn play(link: &str, settings: &VideoSettings) {
    let start = watched::start(link);
    begin(
        &Current::new(link, start, f64::from(settings.volume)),
        settings,
    );
}

/// Plays `current` in place of what played before, and as it says: from
/// its position, paused or not, at its volume, mute and speed; otherwise as
/// [`play`] does.
fn begin(current: &Current, settings: &VideoSettings) {
    stop_quietly();
    current::start(current.clone());
    let link = current.link.as_str();
    let way = way(link, settings);
    #[cfg(test)]
    if super::stand_in::play(current, &way) {
        return;
    }
    let options = options(settings, way.shim.as_deref().map(Shim::path));
    let options: Vec<(&str, &str)> = (options.iter())
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let core = match Core::start(&options) {
        Ok(core) => Arc::new(core),
        Err(Failed::Missing(e)) => {
            warn!("libmpv could not load: {e}");
            return set(Status::NoMpv);
        }
        Err(Failed::Refused(e)) => return failed(link, e),
    };
    // Appended by command, which takes the value whole, commas and all,
    // where the option would split it at them (mpv(1), List Options): the
    // option's `-append` form is the command line's alone, which libmpv's
    // options answer with "option not found". Before the link loads, as
    // the hook that runs yt-dlp reads it then.
    for raw in raw_options(way.cookies.as_deref()) {
        if let Err(e) = core.command(&["change-list", "ytdl-raw-options", "append", &raw]) {
            return failed(link, e);
        }
    }
    // Before the link loads, which keeps them: a video kept paused never
    // plays a moment, nor at another volume or speed.
    for (name, value) in properties(current) {
        if let Err(e) = core.command(&["set", name, &value]) {
            debug!(property = name, "mpv did not take a property: {e}");
        }
    }
    let id = InlayId::new();
    let (end, ended) = mpsc::channel::<()>();
    // Both before the thread starts, which follows mpv's first events into
    // the status, and lets go of the player should the core end at once.
    set(Status::Playing(Playing {
        id,
        state: State {
            // Where mpv starts it: the duration it may tell of before the
            // position would otherwise write 0 into the record.
            position: current.position.unwrap_or_default(),
            paused: current.paused,
            volume: current.volume,
            muted: current.muted,
            speed: current.speed,
            ..State::new(link)
        },
        sound_only: false,
    }));
    *lock(&PLAYER) = Some(Player {
        id,
        core: Arc::clone(&core),
        load: Load::new(link),
        start: current.position,
        ended,
    });
    let started = std::thread::Builder::new().name("video".into()).spawn({
        let link = link.to_owned();
        move || {
            listen(&core, id, &link, way.retry);
            drop(core);
            drop(way.shim);
            drop(end);
        }
    });
    if let Err(e) = started {
        drop(lock(&PLAYER).take());
        failed(link, format!("no thread to follow it on: {e}"));
    }
}

/// mpv's properties that start `current` as it says, set before its link
/// loads.
fn properties(current: &Current) -> [(&'static str, String); 4] {
    let flag = |on: bool| if on { "yes" } else { "no" }.to_owned();
    [
        ("pause", flag(current.paused)),
        ("volume", current.volume.to_string()),
        ("mute", flag(current.muted)),
        ("speed", current.speed.to_string()),
    ]
}

/// Loads the link the video `id` holds back, if `cue` is the first of
/// [`Load`]'s two to come. It makes mpv's asynchronous calls alone, so
/// that any thread may load, the inlay's too.
fn load(id: InlayId, cue: fn(&mut Load) -> Option<(String, bool)>) {
    let mut player = lock(&PLAYER);
    let Some(p) = player.as_mut().filter(|p| p.id == id) else {
        return;
    };
    let Some((link, video)) = cue(&mut p.load) else {
        return;
    };
    let (core, start) = (Arc::clone(&p.core), p.start);
    drop(player);
    if let Some(start) = start {
        debug!(seconds = start, "video resumed");
    }
    let args = loadfile(&link, start);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match core.command_async(&args) {
        Ok(()) => info!(link = %link, shown = ?video, "video plays"),
        Err(e) => {
            follow(id, &link, &Told::Failed(e));
            // Idle before its first file, it would wait for good.
            let _ = core.command_async(&["quit"]);
        }
    }
}

/// mpv's command that loads `link`, from `start` seconds in where there is
/// one: `loadfile <url> [<flags> [<index> [<options>]]]` (mpv(1), mpv
/// 0.42), the index unused by `replace`. The index came in mpv 0.38.0,
/// before which the third argument was the options, so that a resume
/// needs libmpv 0.38 at the least.
pub(super) fn loadfile(link: &str, start: Option<f64>) -> Vec<String> {
    let mut args = vec!["loadfile".to_owned(), link.to_owned()];
    if let Some(start) = start {
        args.extend([
            "replace".to_owned(),
            "-1".to_owned(),
            format!("start={start}"),
        ]);
    }
    args
}

/// `link` couldn't start to play, for `reason`: the card shows why, and
/// the current video is forgotten, so that it doesn't load again.
fn failed(link: &str, reason: String) {
    warn!(link = %link, reason = %reason, "video could not play");
    current::forget();
    set(Status::Playing(Playing {
        id: InlayId::new(),
        state: State {
            error: Some(reason),
            ..State::new(link)
        },
        sound_only: false,
    }));
}

/// The event thread's: follows `core`'s events into the status while the
/// video `id` is the one playing, until the core ends, and loads its link
/// once the painter has turned the video on, and again with the login
/// `retry` where yt-dlp asks for it.
fn listen(core: &Core, id: InlayId, link: &str, mut retry: Option<String>) {
    loop {
        match core.next() {
            Told::Shutdown => break,
            Told::Set(VIDEO_ON) => load(id, Load::painted),
            Told::Loading(hook) => {
                if asked(core) != Asked::Nothing
                    && let Some(cookies) = retry.take()
                {
                    again(core, id, link, &cookies);
                }
                core.carry_on(hook);
            }
            told => follow(id, link, &told),
        }
    }
    // A core that ended by itself, as after a link that failed, which the
    // player held on to: let go of it, while the card still says why.
    let mut player = lock(&PLAYER);
    if player.as_ref().is_some_and(|p| p.id == id) {
        let gone = player.take();
        drop(player);
        drop(gone);
    }
}

/// What yt-dlp asked for, where it failed as mpv's ytdl hook ran it for
/// the file that opens: the hook keeps its result in mpv's `user-data`
/// before it gives up (`json-subprocess-result` in mpv's ytdl_hook.lua,
/// libmpv 0.42.0), there while mpv waits on tonish's own hook. Only its
/// stderr is read: its stdout, the answer, holds the login's cookies where
/// it went with the login.
fn asked(core: &Core) -> Asked {
    const RESULT: &str = "user-data/mpv/ytdl/json-subprocess-result";
    let failed = (core.text(&format!("{RESULT}/status"))).is_some_and(|status| status != "0");
    let Some(stderr) = core.text(&format!("{RESULT}/stderr")).filter(|_| failed) else {
        return Asked::Nothing;
    };
    // mpv writes a value of `user-data` as JSON, the text in quotes.
    let stderr = serde_json::from_str::<String>(&stderr).unwrap_or(stderr);
    login::heard(&stderr)
}

/// Loads `link` again in `core`, from where its load started, with the
/// login `cookies`, as yt-dlp asked for it. In place of the file that
/// opens, before mpv tries its link on its own, which would only fail, so
/// that the card shows the load going on, with no failure between, and
/// `idle` doesn't end the core. From mpv's hook, which serves the calls
/// while it waits.
fn again(core: &Core, id: InlayId, link: &str, cookies: &str) {
    info!(link = %link, "video needs the login");
    let start = (lock(&PLAYER).as_ref())
        .filter(|p| p.id == id)
        .and_then(|p| p.start);
    let args = loadfile(link, start);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let again = (core.command(&["change-list", "ytdl-raw-options", "append", cookies]))
        .and_then(|()| core.command(&args));
    if let Err(e) = again {
        debug!(link = %link, "mpv did not load the video again with the login: {e}");
    }
}

/// Changes the status as `told` does, while the video `id` is the one
/// playing, and has the card drawn again where what it shows changed.
fn follow(id: InlayId, link: &str, told: &Told) {
    let mut status = lock(&STATUS);
    let Status::Playing(p) = &mut *status else {
        return;
    };
    if p.id != id || !p.state.after(told) {
        return;
    }
    if let Told::Failed(reason) = told {
        warn!(link = %link, reason = %reason, "video could not play");
        // A restart would only fail again, with nothing on the card but
        // the failure to leave it by.
        current::forget();
    }
    if *told == Told::Flag("eof-reached", Some(true)) {
        info!(link = %link, "video ended");
    }
    let state = p.state.clone();
    drop(status);
    noted(&state, told);
    tell();
}

/// Keeps how far `state` played in the record of what was watched, and
/// how it plays in the current video, as mpv told of it with `told`. A
/// value mpv has none for, as the position before the file loads and as
/// the core ends, keeps nothing, which would note the start. A pause the
/// card's closing made isn't the user's, and the current video plays on.
fn noted(state: &State, told: &Told) {
    if state.error.is_some() {
        return;
    }
    match told {
        Told::Number("time-pos" | "duration", Some(_)) => {
            watched::note(&state.link, state.position, state.length);
        }
        Told::Flag("eof-reached", Some(true)) => watched::ended(&state.link, state.length),
        _ => {}
    }
    current::note(&state.link, |c| match *told {
        // A live one has no place to come back to.
        Told::Number("time-pos", Some(_)) if state.length.is_some() => {
            c.position = Some(state.position);
        }
        Told::Flag("pause", Some(paused)) => c.paused = paused && !plays_on(),
        Told::Number("volume", Some(volume)) => c.volume = volume,
        Told::Flag("mute", Some(muted)) => c.muted = muted,
        Told::Number("speed", Some(speed)) => c.speed = speed,
        _ => {}
    });
}

// ── Controls ─────────────────────────────────────────────────────────────────

/// Stops the video, and the card shows how to play another: the current
/// video is forgotten, so that a restart brings back none.
pub(crate) fn stop() {
    current::forget();
    stop_quietly();
    set(Status::Idle);
}

/// Stops the video without telling the card, as before another plays, and
/// writes where it was left.
fn stop_quietly() {
    let player = lock(&PLAYER).take();
    if let Some(p) = player {
        // Already ended where the core ended by itself.
        let _ = p.core.command(&["quit"]);
        if let Err(RecvTimeoutError::Timeout) = p.ended.recv_timeout(QUIT_WAIT) {
            warn!(waited = ?QUIT_WAIT, "mpv did not end in time, so tonish leaves it behind");
        }
        debug!("video stopped");
    }
    keep();
}

/// Writes the record of what was watched and the current video.
pub(super) fn keep() {
    watched::keep();
    current::keep();
}

/// Pauses the video, or resumes it; at its end, resuming plays it again
/// from the start. Paused while no card shows it, it stays paused at the
/// next opening.
pub(crate) fn pause(paused: bool) {
    if paused {
        stay_paused();
    }
    set_pause(paused);
}

/// The user paused a video while no card shows it: it stays paused at the
/// next opening, and after a restart. With nothing loaded, as after a
/// restart or once the core was let go, the kept video is the one the
/// opening loads.
fn stay_paused() {
    let mut card = lock(&CARD);
    let Card::Closed { plays_on, .. } = &mut *card else {
        return;
    };
    *plays_on = false;
    drop(card);
    let link = match status() {
        Status::Playing(p) => Some(p.state.link),
        Status::Idle => current::get().map(|c| c.link),
        Status::NoMpv => None,
    };
    if let Some(link) = link {
        current::note(&link, |c| c.paused = true);
    }
}

/// Pauses mpv, or resumes it, as [`pause`] does, but whatever the card.
fn set_pause(paused: bool) {
    let ended = matches!(status(), Status::Playing(p) if p.state.ended);
    #[cfg(test)]
    if super::stand_in::pause(paused, ended) {
        return;
    }
    let player = lock(&PLAYER);
    let Some(p) = player.as_ref() else {
        return;
    };
    let mut asked = Ok(());
    if ended && !paused {
        asked = p.core.command(&["seek", "0", "absolute"]);
    }
    let asked = asked.and_then(|()| {
        p.core
            .command(&["set", "pause", if paused { "yes" } else { "no" }])
    });
    if let Err(e) = asked {
        debug!("mpv did not take the pause: {e}");
    }
}

/// Pauses a video that plays, and resumes one that doesn't.
pub(crate) fn toggle_pause() {
    if let Status::Playing(p) = status() {
        pause(!p.state.paused && !p.state.ended);
    }
}

/// What plays, while it can be controlled, as the card's controls have it.
fn controlled() -> Option<State> {
    super::controlled(&status()).cloned()
}

/// Has the core that plays run `args`, as mpv's input.conf would; nothing
/// while none plays.
fn command(args: &[&str]) {
    let player = lock(&PLAYER);
    let Some(p) = player.as_ref() else {
        return;
    };
    if let Err(e) = p.core.command(args) {
        debug!(command = %args.join(" "), "mpv did not take a command: {e}");
    }
}

/// Seeks `by` seconds on from where it plays, back where negative. Returns
/// where to, no further than its start or its end, unless nothing plays.
pub(crate) fn seek(by: f64) -> Option<f64> {
    let state = controlled()?;
    let to = (state.position + by)
        .min(state.length.unwrap_or(f64::MAX))
        .max(0.0);
    debug!(to, "video seek");
    #[cfg(test)]
    if super::stand_in::seek(to) {
        return Some(to);
    }
    command(&["seek", &by.to_string(), "relative"]);
    Some(to)
}

/// Seeks to `share` of its length, from 0 to 1: exactly where a press
/// lands, and to the keyframe nearest as a drag follows the pointer,
/// which keeps up with it, as mpv's own controls do (osc.lua's seekbar).
/// Returns where to, unless nothing plays or its length isn't known.
pub(crate) fn seek_to(share: f64, exact: bool) -> Option<f64> {
    let state = controlled()?;
    let share = share.clamp(0.0, 1.0);
    let to = share * state.length?;
    debug!(to, "video seek");
    #[cfg(test)]
    if super::stand_in::seek(to) {
        return Some(to);
    }
    let how = match exact {
        true => "absolute-percent+exact",
        false => "absolute-percent",
    };
    command(&["seek", &(share * 100.0).to_string(), how]);
    Some(to)
}

/// Sets the volume, from 0 to 100, and unmutes it, as a player's volume
/// does once it is turned. Returns the volume, unless nothing plays.
pub(crate) fn volume(volume: f64) -> Option<f64> {
    controlled()?;
    // Not rounded, so that a wheel that turns finely, a fraction of a notch
    // at a time, adds up to its 5 a notch rather than rounding each away.
    let volume = volume.clamp(0.0, 100.0);
    debug!(volume, "video volume");
    #[cfg(test)]
    if super::stand_in::volume(volume) {
        return Some(volume);
    }
    command(&["set", "volume", &volume.to_string()]);
    command(&["set", "mute", "no"]);
    Some(volume)
}

/// Mutes it, or unmutes it.
pub(crate) fn mute(muted: bool) {
    if controlled().is_none() {
        return;
    }
    #[cfg(test)]
    if super::stand_in::mute(muted) {
        return;
    }
    command(&["set", "mute", if muted { "yes" } else { "no" }]);
}

/// Mutes a video that isn't muted, and unmutes one that is.
pub(crate) fn toggle_mute() {
    if let Some(state) = controlled() {
        mute(!state.muted);
    }
}

/// The speeds that `faster` and `slower` step through: YouTube's, then 2.5
/// and 3, as mpv keeps the pitch at any speed (`audio-pitch-correction`,
/// on by default). The first and the last bound the speed a message sets.
pub(crate) const SPEEDS: [f64; 10] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// The step of [`SPEEDS`] after `now`, up or down, which stops at either
/// end. From a speed between two steps, as a message may set, it is the
/// nearer of them that way.
pub(crate) fn next_speed(now: f64, up: bool) -> f64 {
    // Past `now` by more than a float's noise, so that no step is its own
    // next.
    let past = |s: &&f64| match up {
        true => **s > now + 1e-6,
        false => **s < now - 1e-6,
    };
    let (first, last) = (SPEEDS[0], SPEEDS[SPEEDS.len() - 1]);
    match up {
        true => SPEEDS.iter().find(past).copied().unwrap_or(last),
        false => SPEEDS.iter().rev().find(past).copied().unwrap_or(first),
    }
}

/// Plays it at `speed` times its own. Returns the speed, unless nothing
/// plays.
pub(crate) fn speed(speed: f64) -> Option<f64> {
    controlled()?;
    debug!(speed, "video speed");
    #[cfg(test)]
    if super::stand_in::speed(speed) {
        return Some(speed);
    }
    command(&["set", "speed", &speed.to_string()]);
    Some(speed)
}

/// Plays it a step of [`SPEEDS`] faster. Returns the speed, unless
/// nothing plays.
pub(crate) fn faster() -> Option<f64> {
    speed(next_speed(controlled()?.speed, true))
}

/// Plays it a step of [`SPEEDS`] slower, as [`faster`] plays it faster.
pub(crate) fn slower() -> Option<f64> {
    speed(next_speed(controlled()?.speed, false))
}

// ── The card and its inlay ───────────────────────────────────────────────────

/// The painter for the inlay `id` names, while the video it names plays.
pub(crate) fn painter(id: InlayId) -> Option<Arc<dyn engine::Painter>> {
    #[cfg(test)]
    if let Some(p) = super::stand_in::painter(id) {
        return Some(p);
    }
    let player = lock(&PLAYER);
    let p = player.as_ref().filter(|p| p.id == id)?;
    Some(Arc::new(Painter::new(Arc::clone(&p.core), id)))
}

/// The video `id` names can't show, as the engine or its painter found:
/// its link loads with the video off, if it hasn't, and the card says the
/// sound plays alone.
pub(crate) fn sound_only(id: InlayId) {
    load(id, Load::failed);
    let mut status = lock(&STATUS);
    if let Status::Playing(p) = &mut *status
        && p.id == id
        && !p.sound_only
    {
        p.sound_only = true;
        drop(status);
        tell();
    }
}

/// Whether a card shows the video, on any monitor.
pub(crate) fn card_open() -> bool {
    *lock(&CARD) == Card::Open
}

/// Whether the card's closing paused a video that played, which plays on
/// at the next opening.
fn plays_on() -> bool {
    matches!(*lock(&CARD), Card::Closed { plays_on: true, .. })
}

/// A card shows the video, after none did: a video the last card's closing
/// paused plays on; with nothing loaded, as after tonish started again or
/// its core was let go, the current video loads as it was. A link held
/// back loads once the card can show it, as at any opening.
pub(crate) fn card_opened(settings: &VideoSettings) {
    let was = std::mem::replace(&mut *lock(&CARD), Card::Open);
    if status() == Status::Idle
        && let Some(current) = current::get()
    {
        debug!(link = %current.link, "video loads as it was kept");
        return begin(&current, settings);
    }
    if let Card::Closed { plays_on: true, .. } = was {
        debug!("video plays on as its card opens");
        set_pause(false);
    }
}

/// No card shows the video any more, on any monitor: it pauses, sound and
/// all, and stays loaded, so that the next opening carries on at once. A
/// link held back stays held back until then. Where it was is written.
pub(crate) fn card_closed() {
    let plays = matches!(
        status(),
        Status::Playing(p) if p.state.error.is_none() && !p.state.paused && !p.state.ended
    );
    // Before the pause, which mpv tells of on the player's thread: told of
    // first, it would count as the user's, and stay at the next opening.
    *lock(&CARD) = Card::Closed {
        since: Some(Instant::now()),
        plays_on: plays,
    };
    if plays {
        debug!("video paused as its card closed");
        set_pause(true);
    }
    keep();
}

/// When the player lets go of the video's core, [`LET_GO`] after the last
/// card closed, while one is there.
pub(crate) fn let_go_at() -> Option<Instant> {
    let Card::Closed {
        since: Some(since), ..
    } = *lock(&CARD)
    else {
        return None;
    };
    #[cfg(not(test))]
    let after = LET_GO;
    #[cfg(test)]
    let after = lock(&LET_GO_TESTED).unwrap_or(LET_GO);
    matches!(*lock(&STATUS), Status::Playing(_)).then_some(since + after)
}

/// Lets go of the video's core while no card shows it, as [`let_go_at`]
/// says, which writes where it was: the next opening loads it again from
/// there, as after a restart.
pub(crate) fn let_go() {
    if card_open() {
        return;
    }
    debug!(closed = ?LET_GO, "video let go while its card stays closed");
    stop_quietly();
    set(Status::Idle);
}

/// Whether resuming would play something: a video that is loaded, or the
/// current one, which the card's next opening loads.
pub(crate) fn resumable() -> bool {
    match status() {
        Status::Playing(p) => p.state.error.is_none(),
        Status::Idle => current::get().is_some(),
        Status::NoMpv => false,
    }
}

// ── For the tests ────────────────────────────────────────────────────────────

/// Sets the status, for the stand-in.
#[cfg(test)]
pub(super) fn stand_in_status(status: Status) {
    set(status);
}

/// Changes the status as mpv's telling `told` would, for the stand-in.
#[cfg(test)]
pub(super) fn stand_in_told(told: &Told) {
    if let Status::Playing(p) = status() {
        follow(p.id, &p.state.link, told);
    }
}

/// How long no card shows the video before the player lets go of its
/// core, once a test has it shorter than [`LET_GO`], which it can't wait
/// for, nor put the closing that far back: a machine just started has no
/// instant an hour before.
#[cfg(test)]
static LET_GO_TESTED: Mutex<Option<Duration>> = Mutex::new(None);

/// The player lets go of the video's core `after` the last card closed,
/// for a test, in place of [`LET_GO`].
#[cfg(test)]
pub(crate) fn stand_in_let_go_after(after: Duration) {
    *lock(&LET_GO_TESTED) = Some(after);
}
