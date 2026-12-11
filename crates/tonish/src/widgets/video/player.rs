//! The one video that plays: a libmpv core made at `play`, which plays the
//! link through yt-dlp once the card can show the video, or can't, and a
//! thread of its own that waits for mpv's events and turns them into the
//! [`State`] the card draws. The card is drawn again only when what it
//! shows changes, the time once a second, not at each of mpv's many
//! changes of the position.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use engine::renderer::InlayId;
use tracing::{debug, info, warn};

use super::mpv::{Core, Failed, Told};
use super::painter::Painter;
use super::{feed, tell};
use crate::config::VideoSettings;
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

/// The player's core while one plays.
struct Player {
    id: InlayId,
    core: Arc<Core>,
    load: Load,
    /// Closes as the event thread ends.
    ended: mpsc::Receiver<()>,
}

/// A link held back from its core until the card can show the video, or
/// until it can't, and then loaded once. Loaded while the video is off, a
/// file without sound has nothing that plays, which mpv ends ("no audio or
/// video data played"), and `idle` the core with it. The first of the
/// three to come gives the link, with whether the video is on.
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

    /// The card closed before the video showed, or never opened. The sound
    /// plays, as a card closed while the video plays leaves it playing; a
    /// file without sound has nothing to play, which the card says once it
    /// opens again.
    pub fn closed(&mut self) -> Option<(String, bool)> {
        self.take(false)
    }

    fn take(&mut self, video: bool) -> Option<(String, bool)> {
        self.0.take().map(|link| (link, video))
    }
}

/// What the painter's turning the video on replies with, once it is set,
/// which has the player load a link it holds back.
pub(super) const VIDEO_ON: u64 = 1;

static PLAYER: Mutex<Option<Player>> = Mutex::new(None);
static STATUS: Mutex<Status> = Mutex::new(Status::Idle);

/// How long `stop` waits for mpv to end, as the GPU's thread is waited for.
const QUIT_WAIT: Duration = Duration::from_secs(2);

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

/// mpv's options for a video played with `settings`: [`OPTIONS`], the
/// height yt-dlp is asked for at the most, whether it decodes on the GPU,
/// and the volume it starts at.
pub(super) fn options(settings: &VideoSettings) -> Vec<(&'static str, String)> {
    let format = match settings.quality.height() {
        Some(height) => format!("bestvideo[height<=?{height}]+bestaudio/best"),
        None => "bestvideo+bestaudio/best".to_owned(),
    };
    let decoding = if settings.hardware_decoding {
        "auto-safe"
    } else {
        "no"
    };
    let set = [
        ("ytdl-format", format),
        ("hwdec", decoding.to_owned()),
        ("volume", settings.volume.to_string()),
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

pub(crate) fn status() -> Status {
    lock(&STATUS).clone()
}

fn set(status: Status) {
    *lock(&STATUS) = status;
    tell();
}

/// Plays `link`, in place of what played before, as the video's
/// `settings` say: through yt-dlp with `video.login`, where it is set, at
/// `video.quality` at the most, and so on.
pub(crate) fn play(link: &str, settings: &VideoSettings) {
    stop_quietly();
    #[cfg(test)]
    if super::stand_in::play(link, settings) {
        return;
    }
    let options = options(settings);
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
    if let Some(cookies) = cookies(&settings.login)
        && let Err(e) = core.command(&["change-list", "ytdl-raw-options", "append", &cookies])
    {
        return failed(link, e);
    }
    let id = InlayId::new();
    let (end, ended) = mpsc::channel::<()>();
    // Both before the thread starts, which follows mpv's first events into
    // the status, and lets go of the player should the core end at once.
    set(Status::Playing(Playing {
        id,
        state: State::new(link),
        sound_only: false,
    }));
    *lock(&PLAYER) = Some(Player {
        id,
        core: Arc::clone(&core),
        load: Load::new(link),
        ended,
    });
    let started = std::thread::Builder::new().name("video".into()).spawn({
        let link = link.to_owned();
        move || {
            listen(&core, id, &link);
            drop(core);
            drop(end);
        }
    });
    if let Err(e) = started {
        drop(lock(&PLAYER).take());
        failed(link, format!("no thread to follow it on: {e}"));
    }
}

/// Loads the link the video `id` holds back, if `cue` is the first of
/// [`Load`]'s three to come. It makes mpv's asynchronous calls alone, so
/// that any thread may load, the inlay's too.
fn load(id: InlayId, cue: fn(&mut Load) -> Option<(String, bool)>) {
    let mut player = lock(&PLAYER);
    let Some(p) = player.as_mut().filter(|p| p.id == id) else {
        return;
    };
    let Some((link, video)) = cue(&mut p.load) else {
        return;
    };
    let core = Arc::clone(&p.core);
    drop(player);
    match core.command_async(&["loadfile", &link]) {
        Ok(()) => info!(link = %link, shown = ?video, "video plays"),
        Err(e) => {
            follow(id, &link, &Told::Failed(e));
            // Idle before its first file, it would wait for good.
            let _ = core.command_async(&["quit"]);
        }
    }
}

/// `link` couldn't start to play, for `reason`.
fn failed(link: &str, reason: String) {
    warn!(link = %link, reason = %reason, "video could not play");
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
/// once the painter has turned the video on.
fn listen(core: &Core, id: InlayId, link: &str) {
    loop {
        match core.next() {
            Told::Shutdown => break,
            Told::Set(VIDEO_ON) => load(id, Load::painted),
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
    }
    if *told == Told::Flag("eof-reached", Some(true)) {
        info!(link = %link, "video ended");
    }
    drop(status);
    tell();
}

/// Stops the video, and the card shows how to play another.
pub(crate) fn stop() {
    stop_quietly();
    set(Status::Idle);
}

/// Stops the video without telling the card, as before another plays.
fn stop_quietly() {
    let player = lock(&PLAYER).take();
    let Some(p) = player else {
        return;
    };
    // Already ended where the core ended by itself.
    let _ = p.core.command(&["quit"]);
    if let Err(RecvTimeoutError::Timeout) = p.ended.recv_timeout(QUIT_WAIT) {
        warn!(waited = ?QUIT_WAIT, "mpv did not end in time, so tonish leaves it behind");
    }
    debug!("video stopped");
}

/// Pauses the video, or resumes it; at its end, resuming plays it again
/// from the start.
pub(crate) fn pause(paused: bool) {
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

/// The card closed, or no card opened to show the video: a link held back
/// loads with the video off.
pub(crate) fn card_closed() {
    let id = lock(&PLAYER).as_ref().map(|p| p.id);
    if let Some(id) = id {
        load(id, Load::closed);
    }
}

/// Sets the status, for the stand-in.
#[cfg(test)]
pub(super) fn stand_in_status(status: Status) {
    set(status);
}

/// Changes the status as mpv's telling `told` would, for the stand-in.
#[cfg(test)]
pub(super) fn stand_in_told(told: &Told) {
    let mut status = lock(&STATUS);
    if let Status::Playing(p) = &mut *status
        && p.state.after(told)
    {
        drop(status);
        tell();
    }
}
