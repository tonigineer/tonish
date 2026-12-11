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
use crate::sync::lock;

/// What the card shows of a video.
#[derive(Clone, Debug, Default, PartialEq)]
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
    /// a pause, the end or a failure.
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

/// mpv's options, set before its core starts.
const OPTIONS: [(&str, &str); 7] = [
    ("vo", "libmpv"),
    ("hwdec", "auto-safe"),
    ("ytdl", "yes"),
    ("ytdl-format", "bestvideo[height<=?1080]+bestaudio/best"),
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

/// Plays `link`, in place of what played before, through yt-dlp with
/// `login`, `video.login`, where it is set.
pub(crate) fn play(link: &str, login: &str) {
    stop_quietly();
    #[cfg(test)]
    if super::stand_in::play(link) {
        return;
    }
    let core = match Core::start(&OPTIONS) {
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
    if let Some(cookies) = cookies(login)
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
