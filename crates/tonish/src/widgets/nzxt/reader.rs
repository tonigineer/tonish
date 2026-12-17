//! The NZXT devices, on a thread of its own, which starts at tonish's start
//! while `nzxt.control` is on, the first time a bar holds the widget or its
//! panel shows otherwise, or as the settings show its pictures. It has the
//! devices run the preset of the NZXT mode that the active power mode names
//! in `powermode.nzxt`, the one `gamemode.nzxt` names while the game mode
//! is on, or one picked by hand, writing only what differs from what it
//! last wrote: a change of the settings, of the power mode, of the game
//! mode or of the pick reaches the devices at once, as it wakes the
//! thread.
//! After a resume, or once a device is found again, everything is written
//! anew, since after a resume the kernel's driver only sets the Kraken's
//! polling again (`kraken3_reset_resume`).
//!
//! How often it reads the devices follows what wants them, as [`Want`]
//! has it: every `nzxt.sample` seconds for the widget, and for the presets
//! alone only where a curve follows the CPU, whose duty is set at each
//! reading, or the settings show the readings. A liquid curve runs on the
//! Kraken by itself.
//!
//! A device is looked for at the start, after a change, a resume or a
//! failed read or write, and at every reading while the widget wants it
//! and none is found, which is how one plugged in later or plugged in
//! again under another node is found. The presets alone don't look on a
//! timer, which a machine without NZXT devices would pay for in every
//! `nzxt.sample`.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Once};
use std::time::{Duration, Instant};

use renderer::Pixmap;
use tracing::{debug, error, info, warn};

use super::find::{self, Found};
use super::hid::{Hid, Hidraw, Report};
use super::kraken::{self, DUTIES, Status};
use super::models::{self, Kind};
use super::rgb;
use super::screen::{self, Bulk, Usb};
use crate::config::{
    NzxtMode, NzxtPreset, NzxtSettings, NzxtShows, NzxtSource, PUMP_LEAST, PowerModeNzxt,
};
use crate::sync::{self, lock, wait};
use crate::widgets::powermode::{self, Mode};

/// What the bar, the panel and the settings show.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct State {
    /// Whether the devices were looked for since the thread started.
    pub looked: bool,
    pub kraken: Option<KrakenState>,
    pub rgb: bool,
    /// Whether a device's node refuses tonish's writes.
    pub denied: bool,
    /// The CPU's temperature, as the CPU curves follow it, while one does
    /// or the panel or the settings' NZXT part shows.
    pub cpu: Option<f32>,
    /// The picture being sent: how many bytes have gone, of how many.
    pub sending: Option<(usize, usize)>,
    /// Why the last picture wasn't sent, until the next one is.
    pub unsent: Option<String>,
    pub running: Option<Running>,
}

/// The NZXT mode the devices run, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Running {
    pub mode: NzxtMode,
    pub by: By,
    /// The power mode whose choice in `powermode.nzxt` it is, where one
    /// chose it.
    pub power: Option<Mode>,
}

impl Running {
    fn by(mode: NzxtMode, by: By) -> Self {
        Self {
            mode,
            by,
            power: None,
        }
    }

    /// The NZXT mode that the power mode `power` names.
    fn of(power: Mode) -> Self {
        Self {
            mode: modes().of(power),
            by: By::PowerMode,
            power: Some(power),
        }
    }

    /// As the log names why it runs: the power mode too, where one chose
    /// it, as `powermode:balanced`.
    fn why(&self) -> String {
        match self.power {
            Some(power) => format!("{}:{}", self.by.name(), power.name()),
            None => self.by.name().to_owned(),
        }
    }
}

/// What has the devices run an NZXT mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// power-profiles-daemon's active mode, or, while the game mode's hold
    /// parts and until the power mode switches, the mode the daemon goes
    /// back to, names it in `powermode.nzxt`.
    PowerMode,
    /// tonish's game mode is on, whether the user or a game GameMode runs
    /// turned it on: the NZXT mode `gamemode.nzxt` names, whatever the
    /// power mode.
    GameMode,
    /// The user picked it, on the panel's chips or in a message, as `tonish
    /// msg nzxt quiet`, or named a power mode that the CPU's governor keeps
    /// the daemon from, as GameMode's does during a game. It runs until the
    /// power mode switches, the game mode turns on or off, or GameMode puts
    /// the governor back.
    User,
    /// Without the daemon, or where its mode is one tonish doesn't know:
    /// the one balanced names.
    Fallback,
}

impl By {
    /// As the log names it.
    fn name(self) -> &'static str {
        match self {
            By::PowerMode => "powermode",
            By::GameMode => "gamemode",
            By::User => "user",
            By::Fallback => "fallback",
        }
    }
}

/// What the panel, the hover and the settings call the game mode where it
/// has the devices run its NZXT mode.
pub(crate) const GAME_MODE: &str = "game mode";

/// The NZXT mode the devices run now, the first of: the game mode's while
/// it is on; one picked by hand; the one named by the mode the daemon goes
/// back to while the game mode's hold parts, as the daemon reports the mode
/// held until then, and only until the power mode switches, after which
/// the daemon reports the mode switched to
/// ([`gamemode::returning`](crate::gamemode::returning)); and the one the
/// daemon's mode names. None before power-profiles-daemon is first read or
/// found missing, so that a start doesn't write balanced's choice a moment
/// before the active mode's.
pub(crate) fn running() -> Option<Running> {
    if let Some(mode) = crate::gamemode::preset() {
        return Some(Running::by(mode, By::GameMode));
    }
    if let Some(mode) = alone() {
        return Some(Running::by(mode, By::User));
    }
    if let Some(power) = crate::gamemode::returning() {
        return Some(Running::of(power));
    }
    if !powermode::known() {
        return None;
    }
    Some(match powermode::active() {
        Some(power) => Running::of(power),
        None => Running::by(modes().of(Mode::Balanced), By::Fallback),
    })
}

/// What each power mode names in `powermode.nzxt`, as the shell last gave
/// it.
pub(crate) fn modes() -> PowerModeNzxt {
    *lock(&MODES)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KrakenState {
    pub name: &'static str,
    /// Its screen's side in pixels.
    pub side: usize,
    /// None until the first reading.
    pub status: Option<Status>,
}

/// One of `nzxt.pictures`, small, for the settings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Thumbnail {
    /// As `nzxt.pictures` writes it, and `screen.picture` names it.
    pub path: String,
    /// From what its name ends in, so that the settings mark it before it
    /// is read.
    pub gif: bool,
    /// None while it is being made, or where it doesn't decode.
    pub pixmap: Option<Arc<Pixmap>>,
    /// It doesn't decode, or isn't there.
    pub broken: bool,
}

impl Thumbnail {
    fn new(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            gif: path.to_lowercase().ends_with(".gif"),
            pixmap: None,
            broken: false,
        }
    }

    /// Whether the thread is still to make it.
    fn wanted(&self) -> bool {
        self.pixmap.is_none() && !self.broken
    }
}

/// The settings' pictures: the list they are of, as `nzxt.pictures` writes
/// it, and the side in pixels their thumbnails are made at, none before one
/// is asked for.
#[derive(Default)]
struct Thumbnails {
    files: Vec<String>,
    side: Option<usize>,
    list: Vec<Thumbnail>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
/// The NZXT mode picked by hand, with how many switches the daemon had
/// taken then, as the next switch ends it.
static ALONE: Mutex<Option<(NzxtMode, u32)>> = Mutex::new(None);
/// What each power mode names in `powermode.nzxt`, which [`follow`] sets.
/// Apart from [`JOBS`], which a caller of [`running`] may hold, and never
/// held while another lock is taken, so that no order of the two can
/// deadlock.
static MODES: Mutex<PowerModeNzxt> = Mutex::new(PowerModeNzxt::OWN);
static THUMBNAILS: Mutex<Thumbnails> = Mutex::new(Thumbnails {
    files: Vec::new(),
    side: None,
    list: Vec::new(),
});
/// How round a thumbnail's corners are, as a share of its side.
pub(crate) const ROUND: f32 = 0.12;
/// What the bar shows changed since [`changed`] last asked.
static BAR_CHANGED: AtomicBool = AtomicBool::new(false);
/// What the panel and the settings alone show changed since [`changed`]
/// last asked.
static PANEL_CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the panel shows.
static PANEL: AtomicBool = AtomicBool::new(false);
/// Whether the settings' NZXT part shows.
static SETTINGS: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
static SLEEPS: Once = Once::new();
static JOBS: Mutex<Jobs> = Mutex::new(Jobs {
    want: Want::Nothing,
    changed: false,
    resumed: false,
    thumbnails: false,
    sleeps: None,
});
static WAKE: Condvar = Condvar::new();
/// Wakes the sleep follower, which waits on [`JOBS`] as the thread does:
/// with one condition variable for both, a `notify_one` could wake the one
/// it wasn't meant for.
static SLEEPS_WAKE: Condvar = Condvar::new();
/// The liquid curves to hand the Kraken as tonish quits, for the channels
/// that follow the CPU: its node, and a report for each.
static HAND_BACK: Mutex<Option<(PathBuf, Vec<Report>)>> = Mutex::new(None);

struct Jobs {
    want: Want,
    /// What is wanted, the settings, the power mode or the game mode
    /// changed since the last reading.
    changed: bool,
    /// The machine woke from a sleep.
    resumed: bool,
    /// The settings asked for thumbnails they don't have.
    thumbnails: bool,
    /// The sleep follower's connection, which is closed to end its
    /// messages once nothing wants the devices.
    sleeps: Option<zbus::blocking::Connection>,
}

/// How much of the devices tonish follows, with the settings it follows
/// them by, as the shell chooses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Want {
    /// The thread hands the Kraken its liquid curves and lets the devices
    /// go.
    Nothing,
    /// The presets alone, while no bar holds the widget: applied as they,
    /// the power mode or the game mode change, after a sleep and as a
    /// device is found, and read only for a curve on the CPU or the
    /// settings' NZXT part.
    Presets(Box<Follow>),
    /// The readings too, every `nzxt.sample` seconds, for the bar and the
    /// panel.
    Readings(Box<Follow>),
}

/// The settings the devices follow, of one monitor, as the devices are one
/// per machine: the NZXT modes, and which of them each power mode names.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Follow {
    pub nzxt: NzxtSettings,
    pub modes: PowerModeNzxt,
}

impl Want {
    fn settings(&self) -> Option<&NzxtSettings> {
        match self {
            Want::Nothing => None,
            Want::Presets(f) | Want::Readings(f) => Some(&f.nzxt),
        }
    }
}

/// How long after a reading the next is due, none where no reading is due
/// before something changes: for the presets alone, a reading only sets a
/// curve on the CPU, the one the Kraken can't follow by itself, or shows
/// the settings' NZXT part the readings, and with no device `found` there
/// is nothing to read.
fn every(want: &Want, found: bool, follows_cpu: bool, shown: bool) -> Option<Duration> {
    let sample = |f: &Follow| Duration::from_secs_f32(f.nzxt.sample);
    match want {
        Want::Nothing => None,
        Want::Presets(f) => (found && (follows_cpu || shown)).then(|| sample(f)),
        Want::Readings(f) => Some(sample(f)),
    }
}

/// Has the thread follow the devices as `want` says, and starts it where
/// anything is wanted. The sleep follower lets go of the bus where nothing
/// is, and reaches it again once something is.
pub(crate) fn follow(want: Want) {
    let wanted = !matches!(want, Want::Nothing);
    if let Want::Presets(f) | Want::Readings(f) = &want {
        *lock(&MODES) = f.modes;
    }
    let mut jobs = lock(&JOBS);
    let mut sleeps = None;
    if jobs.want != want {
        jobs.want = want;
        jobs.changed = true;
        WAKE.notify_one();
        SLEEPS_WAKE.notify_one();
        if !follows_sleeps(&jobs.want) {
            sleeps = jobs.sleeps.take();
        }
    }
    drop(jobs);
    if let Some(c) = sleeps {
        let _ = c.close();
    }
    if wanted {
        start();
    }
}

/// Whether the sleep follower holds the system bus under `want`: only
/// while the devices are wanted, since a resume matters only to the
/// presets the thread writes then.
fn follows_sleeps(want: &Want) -> bool {
    !matches!(want, Want::Nothing)
}

/// What the thread follows now, for the tests, whose thread never starts.
#[cfg(test)]
pub(crate) fn wanted() -> Want {
    lock(&JOBS).want.clone()
}

/// The power mode or the game mode changed, which may change the NZXT mode
/// to run.
pub(crate) fn mode_changed() {
    lock(&JOBS).changed = true;
    WAKE.notify_one();
}

/// Has the devices run NZXT mode `mode`, picked by hand, until the power
/// mode switches, the game mode turns on or off ([`end_pick`]) or GameMode
/// puts the governor back ([`signalled`]).
pub(crate) fn run_alone(mode: NzxtMode) {
    *lock(&ALONE) = Some((mode, powermode::switches()));
    debug!(mode = %mode.name(), "nzxt mode picked");
    mode_changed();
}

/// The NZXT mode picked by hand, while no switch of the power mode came
/// since.
pub(crate) fn alone() -> Option<NzxtMode> {
    let (mode, at) = (*lock(&ALONE))?;
    (at == powermode::switches()).then_some(mode)
}

/// The game mode turned on or off, which says what the devices run: a mode
/// picked by hand before would otherwise outlive it, which nothing on
/// screen would explain.
pub(crate) fn end_pick() {
    if lock(&ALONE).take().is_some() {
        mode_changed();
    }
}

/// GameMode signalled, which it does again once it has put the CPU's
/// governor back after the last game: the mode picked by hand ends then,
/// and the devices follow the power mode again.
pub(crate) fn signalled() {
    if powermode::governor_pins() {
        return;
    }
    if lock(&ALONE).take().is_some() {
        mode_changed();
    }
}

/// Whether the devices found follow the presets, with `nzxt.control` on,
/// without which a mode picked by hand would do nothing.
pub(crate) fn runs_presets() -> bool {
    found() && lock(&JOBS).want.settings().is_some_and(|s| s.control)
}

/// What the devices read and do, none before the thread first looked.
pub(crate) fn state() -> Option<State> {
    lock(&STATE).clone()
}

/// Whether the thread found a Kraken, without the copy of its state that
/// [`state`] makes, for the settings that ask as they lay out.
pub(crate) fn kraken() -> bool {
    lock(&STATE).as_ref().is_some_and(|s| s.kraken.is_some())
}

/// Whether the thread looked for the devices and found no RGB Controller:
/// not while it rests, as with the presets off and no widget, when
/// nothing is known of the devices.
pub(crate) fn rgb_missing() -> bool {
    lock(&STATE).as_ref().is_some_and(|s| s.looked && !s.rgb)
}

/// Whether the thread found a Kraken or an RGB Controller, which run the
/// NZXT modes.
pub(crate) fn found() -> bool {
    lock(&STATE)
        .as_ref()
        .is_some_and(|s| s.kraken.is_some() || s.rgb)
}

/// Whether what the bar shows or the devices found changed since this was
/// last asked, or what the panel and the settings show while they do, which
/// the shell asks after each nudge, to draw the widget again and follow the
/// power mode for the devices.
pub(crate) fn changed() -> bool {
    let bar = BAR_CHANGED.swap(false, Ordering::Relaxed);
    let panel = PANEL_CHANGED.swap(false, Ordering::Relaxed);
    bar || (panel && shown())
}

/// Whether the panel shows, for which the thread reads the CPU's
/// temperature too.
pub(crate) fn panel(shows: bool) {
    shown_now(&PANEL, shows);
}

/// Whether the settings show the NZXT part, whose curves mark the CPU's
/// temperature too, and which the presets alone are read for.
pub(crate) fn in_settings(shows: bool) {
    shown_now(&SETTINGS, shows);
}

/// Wakes the thread only as `flag` changes, since the panel says it shows
/// at every frame and the settings at every layout. The lock is taken
/// before the wake, so that it can't come between the thread's look at
/// the flags and its wait, and be lost.
fn shown_now(flag: &AtomicBool, shows: bool) {
    if flag.swap(shows, Ordering::Relaxed) != shows {
        let _jobs = lock(&JOBS);
        WAKE.notify_one();
    }
}

/// Whether the panel or the settings' NZXT part shows.
fn shown() -> bool {
    PANEL.load(Ordering::Relaxed) || SETTINGS.load(Ordering::Relaxed)
}

/// The thumbnails of `files`, as `nzxt.pictures` lists them, `side` pixels
/// square where the settings give a side, as far as the thread has made
/// them. Another list keeps those of the files it still holds, so that a
/// picture added or taken off makes no other again; another side has the
/// thread make them all anew.
pub(crate) fn thumbnails(files: &[String], side: Option<usize>) -> Vec<Thumbnail> {
    let mut t = lock(&THUMBNAILS);
    let mut make = false;
    if t.files != files {
        let mut had = std::mem::take(&mut t.list);
        t.list = (files.iter())
            .map(|path| match had.iter().position(|p| p.path == *path) {
                Some(i) => had.swap_remove(i),
                None => Thumbnail::new(path),
            })
            .collect();
        t.files = files.to_vec();
        make = t.side.is_some();
    }
    if let Some(side) = side
        && t.side != Some(side)
    {
        t.side = Some(side);
        for picture in &mut t.list {
            (picture.pixmap, picture.broken) = (None, false);
        }
        make = true;
    }
    if make && t.list.iter().any(Thumbnail::wanted) {
        lock(&JOBS).thumbnails = true;
        WAKE.notify_one();
        // The settings show the pictures whether or not a bar holds the
        // widget, whose following starts the thread otherwise.
        start();
    }
    t.list.clone()
}

/// The settings closed: their thumbnails go.
pub(crate) fn forget_thumbnails() {
    *lock(&THUMBNAILS) = Thumbnails::default();
}

/// Hands the Kraken the liquid curves of the channels that follow the CPU,
/// as tonish ends, so that they don't keep the last duty tonish set.
pub fn hand_back() {
    give_back(&Machine);
}

/// As [`hand_back`], through `nodes`.
fn give_back(nodes: &impl Nodes) {
    let Some((node, reports)) = lock(&HAND_BACK).take() else {
        return;
    };
    match write_all(nodes, &node, &reports) {
        Ok(()) => info!(node = %node.display(), "nzxt liquid curves handed back"),
        Err(e) => error!(report = "curve", "nzxt write failed: {e}"),
    }
}

/// The devices as though the thread had read them, for the tests, whose
/// thread reads nothing.
#[cfg(test)]
pub(crate) fn stand_in(state: Option<State>) {
    *lock(&STATE) = state;
    tell(true);
}

fn tell(bar: bool) {
    if bar {
        BAR_CHANGED.store(true, Ordering::Relaxed);
    }
    PANEL_CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// Has the state be `next`, telling the shell where that changes what it
/// shows.
fn publish(next: State) {
    let mut state = lock(&STATE);
    if state.as_ref() == Some(&next) {
        return;
    }
    // With the RGB Controller, which the bar doesn't show, but which the
    // shell follows the power mode for, as it does a Kraken.
    let shown = |s: Option<&State>| {
        s.map(|s| {
            let kraken = s.kraken.as_ref();
            (
                kraken.map(|k| k.status.map(|st| st.liquid.round() as i32)),
                s.looked,
                s.running,
                s.rgb,
            )
        })
    };
    let bar = shown(state.as_ref()) != shown(Some(&next));
    *state = Some(next);
    drop(state);
    tell(bar);
}

fn set_sending(sending: Option<(usize, usize)>) {
    let mut state = lock(&STATE);
    if let Some(s) = state.as_mut() {
        s.sending = sending;
    }
    drop(state);
    tell(false);
}

// ── The thread ───────────────────────────────────────────────────────────────

/// Tests write to no device of the machine's. A check at run time rather
/// than another `start` for them, which would leave the rest unused in
/// their build.
fn start() {
    if cfg!(test) {
        return;
    }
    START.call_once(|| sync::spawn("nzxt", "the NZXT devices", work));
}

/// Starts following sleeps once a device is found rather than with the
/// thread, which runs on machines without NZXT devices too: a system-bus
/// connection and a thread would follow sleeps there for nothing.
fn follow_sleeps() {
    if cfg!(test) {
        return;
    }
    SLEEPS.call_once(|| {
        sync::spawn("nzxt sleep", "the NZXT presets after a sleep", follow_sleep);
    });
}

/// Follows sleeps while the devices are wanted, and otherwise waits for
/// them to be, holding no connection. Ends where the bus can't be reached.
fn follow_sleep() {
    loop {
        let mut jobs = lock(&JOBS);
        while !follows_sleeps(&jobs.want) {
            jobs = wait(&SLEEPS_WAKE, jobs, None);
        }
        drop(jobs);
        if let Err(e) = follow_sleeps_on_bus() {
            warn!("cannot follow sleeps for the NZXT presets: {e}");
            return;
        }
    }
}

/// Follows logind's `PrepareForSleep` on a connection of its own, until
/// [`follow`] closes it once nothing wants the devices. The signal's `false`
/// says the machine woke, and has the presets written again: a Kraken
/// resumed by the kernel's driver has its polling set again and nothing
/// more, and so forgets its curves.
///
/// One iterator over every message the connection gets, with the rule added
/// apart, as [`crate::gamemoded`] does: an iterator for the rule would
/// remove it as it drops, from a connection closed by then, which zbus
/// warns of.
fn follow_sleeps_on_bus() -> zbus::Result<()> {
    use zbus::MatchRule;
    use zbus::blocking::fdo::DBusProxy;
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::message::Type;
    const MANAGER: &str = "org.freedesktop.login1.Manager";
    let c = Connection::system()?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.login1")
        .and_then(|b| b.interface(MANAGER))
        .and_then(|b| b.member("PrepareForSleep"))
        .map(|b| b.build())?;
    let messages = MessageIterator::from(&c);
    DBusProxy::new(&c)?.add_match_rule(rule)?;
    // Asked again, since a `follow(Want::Nothing)` while the connection was
    // made found none to close.
    {
        let mut jobs = lock(&JOBS);
        if !follows_sleeps(&jobs.want) {
            drop(jobs);
            let _ = c.close();
            return Ok(());
        }
        jobs.sleeps = Some(c.clone());
    }
    for m in messages.flatten() {
        let h = m.header();
        let sleep = m.message_type() == Type::Signal
            && h.interface().is_some_and(|i| i.as_str() == MANAGER)
            && h.member().is_some_and(|m| m.as_str() == "PrepareForSleep");
        if sleep && let Ok(false) = m.body().deserialize::<bool>() {
            debug!("woke from a sleep, the NZXT presets apply again");
            lock(&JOBS).resumed = true;
            WAKE.notify_one();
        }
    }
    Ok(())
}

/// What one round of the thread has to do.
struct Round {
    want: Want,
    /// A reading is due, as [`every`] has it.
    due: bool,
    changed: bool,
    resumed: bool,
    thumbnails: bool,
}

/// Waits until a reading is due after `read_at`, as [`every`] has it for
/// the devices `found` and a running curve that `follows_cpu`, or another
/// job comes; not at all where the thread holds devices `found` that
/// nothing wants, so that it lets them go.
fn next(read_at: Option<Instant>, found: bool, follows_cpu: bool) -> Round {
    let mut jobs = lock(&JOBS);
    loop {
        let every = every(&jobs.want, found, follows_cpu, shown());
        let left = every
            .map(|every| read_at.map_or(Duration::ZERO, |at| every.saturating_sub(at.elapsed())));
        let due = left.is_some_and(|left| left.is_zero());
        let rest = matches!(jobs.want, Want::Nothing) && found;
        if due || rest || jobs.changed || jobs.resumed || jobs.thumbnails {
            return Round {
                want: jobs.want.clone(),
                due,
                changed: std::mem::take(&mut jobs.changed),
                resumed: std::mem::take(&mut jobs.resumed),
                thumbnails: std::mem::take(&mut jobs.thumbnails),
            };
        }
        jobs = wait(&WAKE, jobs, left);
    }
}

fn work() {
    let mut thread = Thread::new(Path::new("/"), Machine);
    loop {
        let round = next(thread.read_at, thread.devices.any(), thread.follows_cpu);
        thread.round(round);
    }
}

/// What the thread opens the devices' nodes with: the machine's own, or a
/// made-up machine's in the tests, which must never touch the devices of
/// the machine they run on.
pub(super) trait Nodes {
    type Hid: Hid;
    type Bulk: Bulk;
    fn hid(&self, node: &Path) -> io::Result<Self::Hid>;
    fn bulk(&self, node: &Path) -> io::Result<Self::Bulk>;
}

/// The machine's hidraw and usbfs nodes.
struct Machine;

impl Nodes for Machine {
    type Hid = Hidraw;
    type Bulk = Usb;

    fn hid(&self, node: &Path) -> io::Result<Hidraw> {
        Hidraw::open(node)
    }

    fn bulk(&self, node: &Path) -> io::Result<Usb> {
        Usb::open(node)
    }
}

/// What the thread keeps from one round to the next: the devices under
/// `root`, `/` but in tests, and what it read of them.
struct Thread<N> {
    root: PathBuf,
    nodes: N,
    devices: Devices,
    cpu: Cpu,
    /// When the devices were last read, none while nothing wants them.
    read_at: Option<Instant>,
    /// Whether the preset that ran at the last reading has a curve on the
    /// CPU, which the presets alone are read for.
    follows_cpu: bool,
}

impl<N: Nodes> Thread<N> {
    fn new(root: &Path, nodes: N) -> Self {
        Self {
            root: root.to_owned(),
            nodes,
            devices: Devices::default(),
            cpu: Cpu::default(),
            read_at: None,
            follows_cpu: false,
        }
    }

    fn round(&mut self, round: Round) {
        if round.thumbnails {
            make_thumbnails();
        }
        let Some(settings) = round.want.settings() else {
            self.devices.rest(&self.nodes);
            self.read_at = None;
            return;
        };
        let devices = &mut self.devices;
        if round.resumed {
            devices.forget();
        }
        let lost = std::mem::take(&mut devices.lost);
        // Not at every round while none is found, but at every reading: the
        // presets alone have none due without a device.
        if round.changed || round.resumed || lost || (round.due && !devices.any()) {
            devices.find(&self.root);
            if devices.any() {
                follow_sleeps();
            }
        }
        if !(round.due || round.changed || round.resumed) {
            return;
        }
        self.read_at = Some(Instant::now());
        if !settings.control {
            devices.let_go(&self.nodes);
        }
        let running = running().filter(|_| settings.control);
        let preset = running.map(|r| settings.preset(r.mode));
        let follows_cpu = (preset.iter())
            .flat_map(|p| [&p.pump, &p.fan])
            .any(|c| c.source == NzxtSource::Cpu);
        self.follows_cpu = follows_cpu;
        let cpu_now = (follows_cpu || shown())
            .then(|| self.cpu.read(&self.root))
            .flatten();
        let status = devices.read(&self.nodes);
        let mut state = State {
            looked: true,
            kraken: (devices.kraken.as_ref()).and_then(|d| {
                let Kind::Kraken(k) = d.found.model.kind else {
                    return None;
                };
                Some(KrakenState {
                    name: d.found.model.name,
                    side: k.side,
                    status,
                })
            }),
            rgb: devices.rgb.is_some(),
            denied: devices.denied(),
            cpu: cpu_now,
            sending: None,
            unsent: lock(&STATE).as_ref().and_then(|s| s.unsent.clone()),
            running,
        };
        publish(state.clone());
        let (Some(running), Some(preset)) = (running, preset) else {
            return;
        };
        let unsent = devices.apply(&self.nodes, settings, running, preset, cpu_now);
        if let Some(why) = unsent {
            state.unsent = why;
        }
        state.denied = devices.denied();
        publish(state);
    }
}

/// The CPU's last temperatures, whose mean a CPU curve follows, so that
/// the fans don't jump with every spike.
#[derive(Default)]
struct Cpu(VecDeque<f32>);

/// How many readings the CPU's temperature is the mean of.
const MEAN_OF: usize = 3;

impl Cpu {
    /// The mean of the last readings, with one more read under `root`.
    fn read(&mut self, root: &Path) -> Option<f32> {
        let t = crate::widgets::stats::proc::temperature(&root.join("sys/class/hwmon"));
        if let Some(t) = t {
            self.0.push_back(t);
            while self.0.len() > MEAN_OF {
                self.0.pop_front();
            }
        }
        (!self.0.is_empty()).then(|| self.0.iter().sum::<f32>() / self.0.len() as f32)
    }
}

/// What a device was last sent, which is sent again only where it differs.
#[derive(Clone, Debug, Default, PartialEq)]
struct Written {
    pump: Option<[u8; DUTIES]>,
    fan: Option<[u8; DUTIES]>,
    /// Brightness in per cent, and quarter turns.
    screen: Option<(u8, u8)>,
    shows: Option<Shows>,
    lighting: Option<Report>,
    running: Option<Running>,
}

/// What the screen shows: the liquid, black, or the picture at this path
/// turned so many quarter turns.
#[derive(Clone, Debug, PartialEq)]
enum Shows {
    Liquid,
    Black,
    Picture(PathBuf, u8),
}

struct Device {
    found: Found,
    written: Written,
    /// Whether its node refused tonish's writes.
    denied: bool,
    /// Whether the Kraken's screen refused to show the liquid when last
    /// asked, which is warned of once until it takes it.
    refused_liquid: bool,
}

#[derive(Default)]
struct Devices {
    kraken: Option<Device>,
    rgb: Option<Device>,
    /// The nodes warned of as refusing writes, once each.
    warned: HashSet<PathBuf>,
    /// A device went since the last reading, which has the devices looked
    /// for again, as under another node once it is plugged in again.
    lost: bool,
}

/// Why a device took nothing.
enum Failed {
    /// Its node refuses tonish's writes.
    Denied,
    /// It is gone, or answered wrong, at the report named: it is looked for
    /// again.
    Gone(&'static str, io::Error),
}

/// What a failed write of `report` comes to.
fn failed(report: &'static str) -> impl Fn(io::Error) -> Failed {
    move |e| {
        if e.kind() == io::ErrorKind::PermissionDenied {
            Failed::Denied
        } else {
            Failed::Gone(report, e)
        }
    }
}

impl Devices {
    fn any(&self) -> bool {
        self.kraken.is_some() || self.rgb.is_some()
    }

    fn denied(&self) -> bool {
        [&self.kraken, &self.rgb]
            .iter()
            .any(|d| d.as_ref().is_some_and(|d| d.denied))
    }

    /// Looks for the devices under `root`, keeping what was written to
    /// those still at the same node.
    fn find(&mut self, root: &Path) {
        let found = find::devices(root);
        let kraken = found
            .iter()
            .find(|f| matches!(f.model.kind, Kind::Kraken(_)));
        let rgb = found.iter().find(|f| f.model.kind == Kind::Rgb);
        for (slot, now) in [(&mut self.kraken, kraken), (&mut self.rgb, rgb)] {
            if slot.as_ref().map(|d| &d.found) == now {
                continue;
            }
            *slot = now.map(|f| {
                info!(model = %f.model.name, node = %f.node.display(), "nzxt device found");
                Device {
                    found: f.clone(),
                    written: Written::default(),
                    denied: false,
                    refused_liquid: false,
                }
            });
        }
    }

    /// Has every device be sent everything again, as after a resume.
    fn forget(&mut self) {
        for d in [&mut self.kraken, &mut self.rgb].into_iter().flatten() {
            d.written = Written::default();
        }
    }

    /// The presets are off: the Kraken gets its liquid curves back where it
    /// follows the CPU, as when tonish quits, so that a flat curve can't hold
    /// its duty while the CPU heats. Every device is written anew once they
    /// are on again, since another program may set it meanwhile.
    fn let_go(&mut self, nodes: &impl Nodes) {
        for d in [&mut self.kraken, &mut self.rgb].into_iter().flatten() {
            if d.written.running.is_some() {
                info!(model = %d.found.model.name, "nzxt presets off");
            }
            d.written = Written::default();
        }
        give_back(nodes);
    }

    /// Nothing wants the devices: the presets are off, and the devices are
    /// let go. The shell is told, so that the power mode's reader stops
    /// following the daemon for them.
    fn rest(&mut self, nodes: &impl Nodes) {
        self.let_go(nodes);
        *self = Devices {
            warned: std::mem::take(&mut self.warned),
            ..Devices::default()
        };
        let had = lock(&STATE).take().is_some();
        if had {
            tell(true);
        }
    }

    /// The Kraken's status, from the kernel's hwmon where its driver is
    /// bound, and else over HID. A Kraken whose read fails other than for
    /// want of access is gone.
    fn read(&mut self, nodes: &impl Nodes) -> Option<Status> {
        let d = self.kraken.as_mut()?;
        let t = Instant::now();
        let read = match &d.found.hwmon {
            Some(hwmon) => from_hwmon(hwmon),
            None => nodes
                .hid(&d.found.node)
                .and_then(|mut h| kraken::ask_status(&mut h)),
        };
        match read {
            Ok(status) => {
                let ms = t.elapsed().as_millis();
                debug!(
                    liquid = status.liquid,
                    pump = status.pump.rpm,
                    fan = status.fan.rpm,
                    ms,
                    "nzxt read"
                );
                Some(status)
            }
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => None,
            Err(e) => {
                debug!(node = %d.found.node.display(), "nzxt device gone: {e}");
                self.kraken = None;
                self.lost = true;
                None
            }
        }
    }

    /// Has the devices follow `preset`, the NZXT mode `running`'s, with
    /// `cpu` the CPU's temperature where it was read. Returns, where what
    /// the screen shows was written, why its picture wasn't sent, or none.
    fn apply(
        &mut self,
        nodes: &impl Nodes,
        settings: &NzxtSettings,
        running: Running,
        preset: &NzxtPreset,
        cpu: Option<f32>,
    ) -> Option<Option<String>> {
        let mut unsent = None;
        if let Some(d) = self.kraken.as_mut() {
            match apply_kraken(nodes, d, settings, preset, cpu, &mut unsent) {
                Ok(()) => d.denied = false,
                Err(failed) => self.failed(true, failed),
            }
        }
        if let Some(d) = self.rgb.as_mut() {
            match apply_rgb(nodes, d, preset) {
                Ok(()) => d.denied = false,
                Err(failed) => self.failed(false, failed),
            }
        }
        for d in [&mut self.kraken, &mut self.rgb].into_iter().flatten() {
            if d.written.running != Some(running) && !d.denied {
                d.written.running = Some(running);
                let (mode, by) = (running.mode.name(), running.why());
                info!(mode = %mode, by = %by, model = %d.found.model.name, "nzxt mode applied");
            }
        }
        unsent
    }

    /// A write to the Kraken, or else to the RGB Controller, `failed`.
    fn failed(&mut self, kraken: bool, failed: Failed) {
        let slot = if kraken {
            &mut self.kraken
        } else {
            &mut self.rgb
        };
        let Some(d) = slot.as_mut() else {
            return;
        };
        match failed {
            Failed::Denied => {
                d.denied = true;
                if self.warned.insert(d.found.node.clone()) {
                    warn!(node = %d.found.node.display(), "nzxt device not writable");
                }
            }
            Failed::Gone(report, e) => {
                error!(report, model = %d.found.model.name, "nzxt write failed: {e}");
                *slot = None;
                self.lost = true;
            }
        }
    }
}

/// The status from the kernel's hwmon at `dir`: its duties are the ones the
/// device reports, which hwmon gives out of 255.
fn from_hwmon(dir: &Path) -> io::Result<Status> {
    let read = |name: &str| -> io::Result<f32> {
        let text = fs::read_to_string(dir.join(name))?;
        text.trim().parse::<f32>().map_err(io::Error::other)
    };
    let speed = |fan: &str, pwm: &str| -> io::Result<kraken::Speed> {
        Ok(kraken::Speed {
            rpm: read(fan)? as u32,
            duty: (read(pwm)? * 100.0 / 255.0).round(),
        })
    };
    Ok(Status {
        liquid: read("temp1_input")? / 1000.0,
        pump: speed("fan1_input", "pwm1")?,
        fan: speed("fan2_input", "pwm2")?,
    })
}

fn apply_kraken<N: Nodes>(
    nodes: &N,
    d: &mut Device,
    settings: &NzxtSettings,
    preset: &NzxtPreset,
    cpu: Option<f32>,
    unsent: &mut Option<Option<String>>,
) -> Result<(), Failed> {
    let Kind::Kraken(k) = d.found.model.kind else {
        return Ok(());
    };
    let node = d.found.node.clone();
    // Opened at the first report that differs, so that a reading that
    // changes nothing opens nothing.
    let mut hid: Option<N::Hid> = None;
    let open = || nodes.hid(&node);
    // The curves first, which matter most, then the screen.
    let pump = kraken::running(&preset.pump, PUMP_LEAST, cpu);
    let fan = kraken::running(&preset.fan, 0.0, cpu);
    let mut back = Vec::new();
    for ((duties, cpu), channel, written, curves, least, name) in [
        (
            pump,
            k.pump,
            &mut d.written.pump,
            &preset.pump,
            PUMP_LEAST,
            "pump",
        ),
        (fan, k.fan, &mut d.written.fan, &preset.fan, 0.0, "fan"),
    ] {
        if cpu {
            back.push(kraken::curve(
                channel,
                &kraken::duties(&curves.liquid, least),
            ));
        }
        if *written == Some(duties) {
            continue;
        }
        (opened(&mut hid, open).and_then(|h| h.write(&kraken::curve(channel, &duties))))
            .map_err(failed("curve"))?;
        debug!(
            channel = name,
            at_20 = duties[0],
            at_58 = duties[DUTIES - 2],
            "nzxt curve written"
        );
        *written = Some(duties);
    }
    *lock(&HAND_BACK) = (!back.is_empty()).then(|| (node.clone(), back));

    let turns = settings.orientation.quarters();
    // A black picture alone glows grey with the backlight on. At 0 the
    // backlight is off, as tried on a Kraken 2023 Elite.
    let black = preset.screen.show == NzxtShows::Black;
    let brightness = if black {
        0
    } else {
        preset.screen.brightness as u8
    };
    let lit = (brightness, turns);
    // A Kraken just found may have the screen as it is to be already, as
    // after tonish starts again: a write would flash it.
    if d.written.screen.is_none() {
        let h = opened(&mut hid, open).map_err(failed("screen"))?;
        d.written.screen = kraken::screen_info(h).ok();
    }
    // The backlight goes down before Black's picture is sent, and comes up
    // after another's, which takes seconds for a large GIF: with the
    // backlight on, the black screen between them would glow grey all that
    // time.
    if black {
        write_screen(&mut hid, open, &mut d.written.screen, lit)?;
    }
    let shows = match preset.screen.show {
        NzxtShows::Picture if !preset.screen.picture.is_empty() => {
            let path = crate::xdg::setting(&preset.screen.picture).unwrap_or_default();
            Shows::Picture(path, turns)
        }
        NzxtShows::Black => Shows::Black,
        _ => Shows::Liquid,
    };
    if d.written.shows.as_ref() != Some(&shows) {
        let h = opened(&mut hid, open).map_err(failed("screen"))?;
        let mut took = true;
        match &shows {
            Shows::Liquid => {
                took = kraken::show_liquid(h).map_err(failed("liquid"))?;
                // Asked again at the next reading, which would warn at every
                // one of them.
                if !took && !std::mem::replace(&mut d.refused_liquid, true) {
                    warn!(model = %d.found.model.name, "nzxt screen refused the liquid");
                }
                *unsent = Some(None);
            }
            Shows::Black => {
                let black = || Ok(screen::black(k.side));
                *unsent = Some(send_picture(nodes, h, &d.found, k, "black", black).err());
            }
            Shows::Picture(path, turns) => {
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let prepare = || {
                    // Rather than the system's "No such file or directory",
                    // which names no file, in the settings.
                    if !path.is_file() {
                        let folder = path.parent().unwrap_or(path);
                        return Err(format!("{name} isn't in {}", folder.display()));
                    }
                    screen::prepare(path, k.side, *turns)
                };
                *unsent = Some(send_picture(nodes, h, &d.found, k, &name, prepare).err());
            }
        }
        if took {
            d.refused_liquid = false;
            d.written.shows = Some(shows);
        }
    }
    if !black {
        write_screen(&mut hid, open, &mut d.written.screen, lit)?;
    }
    Ok(())
}

/// Writes the screen's brightness and quarter turns, `screen`, through the
/// node `hid` holds or `open` opens, where they differ from what was
/// `written`.
fn write_screen<H: Hid>(
    hid: &mut Option<H>,
    open: impl FnOnce() -> io::Result<H>,
    written: &mut Option<(u8, u8)>,
    screen: (u8, u8),
) -> Result<(), Failed> {
    if *written == Some(screen) {
        return Ok(());
    }
    (opened(hid, open).and_then(|h| h.write(&kraken::screen(screen.0, screen.1))))
        .map_err(failed("screen"))?;
    debug!(
        brightness = screen.0,
        turns = screen.1,
        "nzxt screen written"
    );
    *written = Some(screen);
    Ok(())
}

/// The node `hid` holds, or else the one `open` opens.
fn opened<H>(hid: &mut Option<H>, open: impl FnOnce() -> io::Result<H>) -> io::Result<&mut H> {
    Ok(match hid.take() {
        Some(h) => hid.insert(h),
        None => hid.insert(open()?),
    })
}

/// Sends the picture `name`, as `prepare` makes it for the screen, to the
/// Kraken `found` through `hid`, saying how far it is as it goes. A
/// picture that isn't sent is warned of and said in the settings, and not
/// tried again until the preset or the Kraken changes.
fn send_picture<N: Nodes>(
    nodes: &N,
    hid: &mut N::Hid,
    found: &Found,
    k: models::Kraken,
    name: &str,
    prepare: impl FnOnce() -> Result<screen::Prepared, String>,
) -> Result<(), String> {
    let tried = (|| -> Result<(), String> {
        if found.model.product == models::KRAKEN_2023 {
            let [major, ..] = kraken::firmware(hid).map_err(|e| e.to_string())?;
            if major == 2 {
                return Err(
                    "this Kraken's firmware 2 takes pictures in a way tonish doesn't know".into(),
                );
            }
        }
        let usb = found
            .usb
            .as_ref()
            .ok_or("the Kraken's USB node wasn't found")?;
        let t = Instant::now();
        let prepared = prepare()?;
        let ms = t.elapsed().as_millis();
        debug!(picture = %name, bytes = prepared.len(), ms, "nzxt picture prepared");
        let mut bulk = nodes.bulk(usb).map_err(|e| e.to_string())?;
        let total = prepared.len();
        set_sending(Some((0, total)));
        let t = Instant::now();
        let sent = send(hid, &mut bulk, &prepared, k.chunk, total);
        set_sending(None);
        sent.map_err(|e| e.to_string())?;
        let ms = t.elapsed().as_millis();
        debug!(picture = %name, bytes = total, ms, "nzxt picture sent");
        Ok(())
    })();
    if let Err(e) = &tried {
        warn!(picture = %name, "nzxt picture not sent: {e}");
    }
    tried
}

fn send(
    hid: &mut impl Hid,
    bulk: &mut impl Bulk,
    prepared: &screen::Prepared,
    chunk: usize,
    total: usize,
) -> io::Result<()> {
    screen::send(hid, bulk, prepared, chunk, |gone| {
        set_sending(Some((gone, total)));
    })
}

fn apply_rgb(nodes: &impl Nodes, d: &mut Device, preset: &NzxtPreset) -> Result<(), Failed> {
    let l = &preset.lighting;
    let report = rgb::effect(l.effect, &l.colors, l.speed);
    if d.written.lighting == Some(report) {
        return Ok(());
    }
    let mut hid = nodes.hid(&d.found.node).map_err(failed("lighting"))?;
    // Once each time it is found or the machine wakes, before its first
    // effect.
    if d.written.lighting.is_none()
        && let Err(e) = rgb::initialize(&mut hid)
    {
        debug!(node = %d.found.node.display(), "no answer to the controller's initialisation: {e}");
    }
    hid.write(&report).map_err(failed("lighting"))?;
    debug!(effect = %l.effect.value(), colors = l.colors.len(), "nzxt lighting written");
    d.written.lighting = Some(report);
    Ok(())
}

fn write_all(nodes: &impl Nodes, node: &Path, reports: &[Report]) -> io::Result<()> {
    let mut hid = nodes.hid(node)?;
    for r in reports {
        hid.write(r)?;
    }
    Ok(())
}

/// Makes the thumbnails of the settings' pictures still to be made, in
/// their order, each shown as it is made, until none is left: one made at
/// a side the settings no longer want is made again at theirs.
fn make_thumbnails() {
    loop {
        let (path, side) = {
            let t = lock(&THUMBNAILS);
            let Some(side) = t.side else {
                return;
            };
            let Some(picture) = t.list.iter().find(|p| p.wanted()) else {
                return;
            };
            (picture.path.clone(), side)
        };
        let made = (crate::xdg::setting(&path).ok_or_else(|| "there is no home folder".to_owned()))
            .and_then(|file| crate::picture::first_frame(&file))
            .map(|p| {
                let mut bytes = crate::picture::cover(&p, (side, side)).bytes;
                crate::picture::round_corners(&mut bytes, (side, side), side as f32 * ROUND);
                Pixmap::new((side, side), bytes)
            });
        if let Err(e) = &made {
            debug!(picture = %path, "no thumbnail: {e}");
        }
        let mut t = lock(&THUMBNAILS);
        // The list may name a file twice, whose thumbnails are made in turn.
        if t.side == Some(side)
            && let Some(picture) = (t.list.iter_mut()).find(|p| p.path == path && p.wanted())
        {
            picture.broken = made.is_err();
            picture.pixmap = made.ok();
        }
        drop(t);
        tell(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::gamemode;
    use crate::widgets::nzxt::made_up::{self, Machine, STATUS};

    /// The product ids of a Kraken 2023 Elite and of an RGB Controller.
    const KRAKEN: u16 = 0x300c;
    const RGB: u16 = 0x2021;

    /// The shipped settings.
    fn settings() -> NzxtSettings {
        Config::default().nzxt
    }

    /// What the thread follows with `settings`, and each power mode
    /// running its own NZXT mode, as the shipped settings have them.
    fn follow(settings: &NzxtSettings) -> Box<Follow> {
        Box::new(Follow {
            nzxt: settings.clone(),
            modes: PowerModeNzxt::OWN,
        })
    }

    /// A round for `want` with nothing to do, which a test gives its job.
    fn nothing(want: Want) -> Round {
        Round {
            want,
            due: false,
            changed: false,
            resumed: false,
            thumbnails: false,
        }
    }

    /// A reading due, as every `nzxt.sample` seconds for the widget.
    fn read(thread: &mut Thread<&Machine>, settings: &NzxtSettings) {
        thread.round(Round {
            due: true,
            ..nothing(Want::Readings(follow(settings)))
        });
    }

    /// A change of the settings or of the mode.
    fn changed(thread: &mut Thread<&Machine>, settings: &NzxtSettings) {
        thread.round(Round {
            changed: true,
            ..nothing(Want::Readings(follow(settings)))
        });
    }

    /// The curve reports written to `channel`, by their duties.
    fn curves(device: &made_up::Device, channel: [u8; 3]) -> Vec<[u8; DUTIES]> {
        (device.sent(&[[0x72].as_slice(), &channel].concat()).iter())
            .map(|r| r[4..4 + DUTIES].try_into().unwrap())
            .collect()
    }

    fn status() -> Option<Status> {
        state()?.kraken?.status
    }

    /// From the kernel's hwmon where its driver is bound, which needs no
    /// write access, the duties out of 255 in per cent; over HID without
    /// it.
    #[test]
    fn the_status_is_read_from_the_kraken_s_hwmon() {
        let m = Machine::new("nzxt-read-hwmon");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        m.refusing.set(true);
        let mut thread = Thread::new(m.root(), &m);
        read(&mut thread, &settings());
        assert_eq!(status(), Some(STATUS));
        assert!(kraken.borrow().written.is_empty());
        let state = state().unwrap();
        assert_eq!(
            state.kraken.map(|k| (k.name, k.side)),
            Some(("Kraken 2023 Elite", 640))
        );
        assert!(state.looked && !state.rgb);

        let m = Machine::new("nzxt-read-hid");
        let kraken = m.kraken(9, KRAKEN, None);
        kraken.borrow_mut().status.liquid = 40.2;
        let mut thread = Thread::new(m.root(), &m);
        read(&mut thread, &settings());
        assert_eq!(status().map(|s| s.liquid), Some(40.2));
        assert_eq!(kraken.borrow().requests(), [[0x74, 0x01]]);
    }

    /// Plugged in again, under another node.
    #[test]
    fn a_kraken_that_is_gone_is_found_again_at_the_next_reading() {
        let m = Machine::new("nzxt-gone");
        m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        read(&mut thread, &settings());
        assert_eq!(status(), Some(STATUS));
        m.unplug(9);
        let mut warm = STATUS;
        warm.liquid = 36.0;
        m.kraken(11, KRAKEN, Some(warm));
        read(&mut thread, &settings());
        assert_eq!(state().unwrap().kraken, None, "gone");
        read(&mut thread, &settings());
        assert_eq!(status(), Some(warm));
        let found = thread.devices.kraken.as_ref().map(|d| d.found.node.clone());
        assert_eq!(found, Some(m.node(11)));
    }

    /// Its curves, the liquid on its screen after the screen's info is
    /// read, and then its brightness; the controller initialised before
    /// its lighting. A reading that changes nothing writes nothing.
    #[test]
    fn the_active_mode_s_curves_are_written_when_the_kraken_is_found() {
        powermode::stand_in();
        let m = Machine::new("nzxt-found");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let rgb = m.rgb(10, RGB);
        let settings = settings();
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        let balanced = &settings.normal;
        let k = kraken.borrow();
        assert_eq!(
            curves(&k, [1, 1, 0]),
            [kraken::duties(&balanced.pump.liquid, PUMP_LEAST)]
        );
        assert_eq!(
            curves(&k, [2, 1, 1]),
            [kraken::duties(&balanced.fan.liquid, 0.0)]
        );
        let requests = k.requests();
        assert_eq!(
            requests,
            [
                [0x72, 1],
                [0x72, 2],
                [0x30, 0x01],
                [0x38, 0x01],
                [0x30, 0x02]
            ]
        );
        assert_eq!(k.screen, (80, 0));
        drop(k);
        let lighting = rgb::effect(
            balanced.lighting.effect,
            &balanced.lighting.colors,
            balanced.lighting.speed,
        );
        let r = rgb.borrow();
        assert_eq!(r.requests(), [[0x10, 0x01], [0x20, 0x03], [0x2a, 0x04]]);
        assert_eq!(r.written[2], lighting);
        drop(r);
        let by_mode = Running {
            mode: NzxtMode::Normal,
            by: By::PowerMode,
            power: Some(Mode::Balanced),
        };
        assert_eq!(state().unwrap().running, Some(by_mode));
        read(&mut thread, &settings);
        assert_eq!(kraken.borrow().written.len(), 5);
        assert_eq!(rgb.borrow().written.len(), 3);
    }

    /// Before power-profiles-daemon is first read, nothing is written, so
    /// that a start doesn't write balanced's choice a moment before the
    /// active mode's.
    #[test]
    fn nothing_is_written_before_the_mode_is_known() {
        let m = Machine::new("nzxt-unknown");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings());
        assert!(kraken.borrow().written.is_empty());
        assert_eq!(state().unwrap().running, None);
        assert_eq!(status(), Some(STATUS), "but read");
    }

    /// And the preset it applies is said once, by the mode and its cause.
    #[test]
    fn a_new_mode_writes_its_curves() {
        powermode::stand_in();
        let m = Machine::new("nzxt-new-mode");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let settings = settings();
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        assert!(powermode::ask(Mode::Performance));
        changed(&mut thread, &settings);
        let performance = &settings.full;
        let pump = curves(&kraken.borrow(), [1, 1, 0]);
        assert_eq!(pump.len(), 2);
        assert_eq!(
            pump[1],
            kraken::duties(&performance.pump.liquid, PUMP_LEAST)
        );
        assert_eq!(kraken.borrow().screen, (100, 0));
        let running = Running {
            mode: NzxtMode::Full,
            by: By::PowerMode,
            power: Some(Mode::Performance),
        };
        let written = thread.devices.kraken.as_ref().map(|d| d.written.running);
        assert_eq!(written, Some(Some(running)));
        assert_eq!(state().unwrap().running, Some(running));
    }

    /// After a resume the kernel's driver sets the Kraken's polling again
    /// and nothing more.
    #[test]
    fn a_resume_writes_the_curves_again() {
        powermode::stand_in();
        let m = Machine::new("nzxt-resume");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let settings = settings();
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        kraken.borrow_mut().written.clear();
        thread.round(Round {
            resumed: true,
            ..nothing(Want::Readings(follow(&settings)))
        });
        let k = kraken.borrow();
        let pump = kraken::duties(&settings.normal.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&k, [1, 1, 0]), [pump]);
        assert_eq!(curves(&k, [2, 1, 1]).len(), 1);
        assert_eq!(k.sent(&[0x38, 0x01]).len(), 1, "the liquid again");
    }

    /// The balanced pump on the CPU's curve, 40 % at 30 °C to 60 % at
    /// 60 °C, 80 % at 75 °C and 100 % at 90 °C.
    fn on_the_cpu() -> NzxtSettings {
        let mut settings = settings();
        settings.normal.pump.source = NzxtSource::Cpu;
        settings
    }

    /// The duty a flat curve of the pump's holds below 59 °C.
    fn flat_duty(device: &made_up::Device) -> Vec<u8> {
        curves(device, [1, 1, 0]).iter().map(|d| d[0]).collect()
    }

    #[test]
    fn a_cpu_curve_sets_the_duty_from_the_mean_of_three_readings() {
        powermode::stand_in();
        let m = Machine::new("nzxt-cpu");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let settings = on_the_cpu();
        let mut thread = Thread::new(m.root(), &m);
        m.cpu(50.0);
        changed(&mut thread, &settings);
        // At 50 °C, 53.3 %; then the means of 50, 80; of 50, 80, 80; of
        // 80, 80, 80.
        for _ in 0..3 {
            m.cpu(80.0);
            read(&mut thread, &settings);
        }
        assert_eq!(flat_duty(&kraken.borrow()), [53, 67, 73, 87]);
        let flat = curves(&kraken.borrow(), [1, 1, 0])[0];
        assert_eq!(flat[DUTIES - 1], 100, "full from 59 °C");
        assert_eq!(state().unwrap().cpu, Some(80.0));
        assert_eq!(
            curves(&kraken.borrow(), [2, 1, 1]).len(),
            1,
            "the fan on the liquid"
        );
    }

    /// Where the CPU's temperature can't be read, the liquid curve runs.
    #[test]
    fn a_duty_that_moves_less_than_one_percent_is_not_written() {
        powermode::stand_in();
        let m = Machine::new("nzxt-cpu-still");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let settings = on_the_cpu();
        let mut thread = Thread::new(m.root(), &m);
        m.cpu(50.0);
        changed(&mut thread, &settings);
        m.cpu(50.4);
        read(&mut thread, &settings);
        assert_eq!(flat_duty(&kraken.borrow()), [53]);
        m.cpu(52.0);
        read(&mut thread, &settings);
        assert_eq!(flat_duty(&kraken.borrow()), [53, 54]);
        let m = Machine::new("nzxt-no-cpu");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        let liquid = kraken::duties(&settings.normal.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&kraken.borrow(), [1, 1, 0]), [liquid]);
    }

    /// As tonish quits, and as nothing wants the devices any more: a flat
    /// curve left behind would hold its duty however hot the liquid ran.
    #[test]
    fn quitting_hands_the_kraken_its_liquid_curve() {
        powermode::stand_in();
        let m = Machine::new("nzxt-hand-back");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let settings = on_the_cpu();
        let mut thread = Thread::new(m.root(), &m);
        m.cpu(50.0);
        changed(&mut thread, &settings);
        kraken.borrow_mut().written.clear();
        give_back(&&m);
        let liquid = kraken::duties(&settings.normal.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&kraken.borrow(), [1, 1, 0]), [liquid]);
        give_back(&&m);
        assert_eq!(kraken.borrow().written.len(), 1, "once");
        read(&mut thread, &settings);
        kraken.borrow_mut().written.clear();
        thread.round(Round {
            changed: true,
            ..nothing(Want::Nothing)
        });
        assert_eq!(curves(&kraken.borrow(), [1, 1, 0]), [liquid]);
        assert!(!thread.devices.any());
        assert_eq!(state(), None);
    }

    /// What is read still shows, and the warning comes once.
    #[test]
    fn a_device_that_refuses_writes_is_read_and_marked_denied() {
        powermode::stand_in();
        let m = Machine::new("nzxt-denied");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        m.refusing.set(true);
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings());
        let state = state().unwrap();
        assert!(state.denied);
        assert_eq!(state.kraken.and_then(|k| k.status), Some(STATUS));
        assert!(kraken.borrow().written.is_empty());
        read(&mut thread, &settings());
        assert_eq!(thread.devices.warned.len(), 1);
        assert!(thread.devices.kraken.is_some(), "not taken for gone");
        m.refusing.set(false);
        changed(&mut thread, &settings());
        assert!(!self::state().unwrap().denied);
        assert!(!kraken.borrow().written.is_empty());
    }

    /// Balanced showing `picture`, the one file of `nzxt.pictures`.
    fn showing(picture: &Path) -> NzxtSettings {
        let mut settings = settings();
        let path = picture.display().to_string();
        settings.pictures = vec![path.clone()];
        settings.normal.screen.show = NzxtShows::Picture;
        settings.normal.screen.picture = path;
        settings
    }

    /// A PNG of `side` pixels square, all `rgba`.
    fn png(side: u32, rgba: [u8; 4]) -> Vec<u8> {
        let n = (side * side) as usize;
        crate::testing::png_of((side, side), png::ColorType::Rgba, 4, &vec![rgba; n])
    }

    /// Over the Kraken's USB node, after its header, then the liquid again
    /// as the preset goes back to it, without sending the picture again.
    #[test]
    fn a_preset_s_picture_is_sent_to_the_screen() {
        powermode::stand_in();
        let m = Machine::new("nzxt-picture");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let folder = crate::testing::Folder::new("nzxt-picture-folder");
        let red = folder.path().join("red.png");
        std::fs::write(&red, png(2, [200, 40, 40, 255])).unwrap();
        let settings = showing(&red);
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        let usb = m.root().join("dev/bus/usb/001/014");
        let bulk = m.bulk.borrow().clone();
        let side = 640 * 640 * 4;
        let sizes: Vec<usize> = bulk
            .iter()
            .map(|(node, data)| {
                assert_eq!(node, &usb);
                data.len()
            })
            .collect();
        assert_eq!(sizes, [20, side]);
        assert_eq!(bulk[1].1[..4], [200, 40, 40, 0]);
        assert_eq!(state().unwrap().unsent, None);
        assert_eq!(kraken.borrow().sent(&[0x38, 0x01]).last().unwrap()[2], 0x04);
        changed(&mut thread, &settings);
        assert_eq!(m.bulk.borrow().len(), 2, "sent once");
        let mut liquid = settings.clone();
        liquid.normal.screen.show = NzxtShows::Liquid;
        changed(&mut thread, &liquid);
        assert_eq!(
            kraken.borrow().sent(&[0x38, 0x01]).last().unwrap()[..4],
            [0x38, 0x01, 0x02, 0x00]
        );
    }

    /// Rather than by its name in a folder: two files of one name in two
    /// folders are two pictures.
    #[test]
    fn the_picture_shown_is_read_by_its_path() {
        powermode::stand_in();
        let m = Machine::new("nzxt-by-path");
        m.kraken(9, KRAKEN, Some(STATUS));
        let folder = crate::testing::Folder::new("nzxt-by-path-folder");
        let [red, blue] = ["red", "blue"].map(|f| folder.path().join(f).join("cat.png"));
        for (file, rgba) in [(&red, [200, 40, 40, 255]), (&blue, [40, 80, 200, 255])] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, png(2, rgba)).unwrap();
        }
        let mut settings = showing(&blue);
        settings.pictures.insert(0, red.display().to_string());
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        assert_eq!(m.bulk.borrow()[1].1[..4], [40, 80, 200, 0]);
    }

    /// Said in the settings until the next is sent: the Kraken 2023 whose
    /// firmware 2 takes pictures in a protocol tonish doesn't speak is
    /// sent none.
    #[test]
    fn a_picture_that_can_t_be_sent_says_why() {
        powermode::stand_in();
        let folder = crate::testing::Folder::new("nzxt-unsent-folder");
        let m = Machine::new("nzxt-firmware-2");
        m.kraken(9, models::KRAKEN_2023, Some(STATUS));
        let one = folder.path().join("one.png");
        std::fs::write(&one, png(1, [9; 4])).unwrap();
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &showing(&one));
        let unsent = state().unwrap().unsent.unwrap();
        assert!(unsent.contains("firmware 2"), "{unsent}");
        assert!(m.bulk.borrow().is_empty());
    }

    /// Rather than the system's "No such file or directory", which names
    /// neither the picture nor where it was looked for.
    #[test]
    fn a_missing_picture_is_named_with_its_folder() {
        powermode::stand_in();
        let m = Machine::new("nzxt-missing");
        m.kraken(9, KRAKEN, Some(STATUS));
        let folder = crate::testing::Folder::new("nzxt-missing-folder");
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &showing(&folder.path().join("gone.png")));
        let unsent = state().unwrap().unsent.unwrap();
        let want = format!("gone.png isn't in {}", folder.path().display());
        assert_eq!(unsent, want);
        assert!(m.bulk.borrow().is_empty());
    }

    /// Normal's screen black, at the shipped brightness of 80.
    fn black() -> NzxtSettings {
        let mut settings = settings();
        settings.normal.screen.show = NzxtShows::Black;
        settings
    }

    /// Where request `prefix` was last written to `device`, among its
    /// requests.
    fn last(device: &made_up::Device, prefix: [u8; 2]) -> usize {
        let requests = device.requests();
        requests.iter().rposition(|&r| r == prefix).unwrap()
    }

    /// A black picture alone glows grey with the backlight on. The
    /// backlight goes off before the picture is sent, so that the screen
    /// doesn't glow while it is.
    #[test]
    fn black_sends_a_black_picture_with_the_backlight_off() {
        powermode::stand_in();
        let m = Machine::new("nzxt-black");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &black());
        let bulk = m.bulk.borrow().clone();
        assert_eq!(bulk.len(), 2);
        assert_eq!(bulk[1].1.len(), 640 * 640 * 4);
        assert!(bulk[1].1.iter().all(|&b| b == 0), "black");
        assert_eq!(state().unwrap().unsent, None);
        let k = kraken.borrow();
        assert_eq!(k.screen, (0, 0));
        assert_eq!(k.sent(&[0x38, 0x01]).last().unwrap()[2], 0x04);
        assert!(last(&k, [0x30, 0x02]) < last(&k, [0x38, 0x01]));
    }

    /// After the liquid or the picture shows, so that the black screen
    /// doesn't glow while a picture is sent.
    #[test]
    fn leaving_black_writes_the_preset_s_brightness_again() {
        powermode::stand_in();
        let m = Machine::new("nzxt-black-left");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &black());
        assert_eq!(kraken.borrow().screen, (0, 0));
        changed(&mut thread, &settings());
        let k = kraken.borrow();
        assert_eq!(k.screen, (80, 0));
        let liquid = k.sent(&[0x38, 0x01]);
        assert_eq!(liquid.last().unwrap()[..4], [0x38, 0x01, 0x02, 0x00]);
        assert!(last(&k, [0x38, 0x01]) < last(&k, [0x30, 0x02]));
    }

    /// Asked again at the next reading, rather than taken for shown, and
    /// warned of once until it takes the liquid, rather than at every
    /// reading. A resume asks it again of the Kraken kept, rather than of
    /// one found anew, which would warn in any case.
    #[test]
    fn a_screen_that_refuses_the_liquid_is_asked_again_and_warned_of_once() {
        let log = logged(|| {
            powermode::stand_in();
            let m = Machine::new("nzxt-liquid-refused");
            let kraken = m.kraken(9, KRAKEN, Some(STATUS));
            kraken.borrow_mut().refusing = true;
            let mut thread = Thread::new(m.root(), &m);
            let asked = || kraken.borrow().sent(&[0x38, 0x01, 0x02, 0x00]).len();
            changed(&mut thread, &settings());
            assert_eq!(asked(), 1);
            read(&mut thread, &settings());
            assert_eq!(asked(), 2);
            kraken.borrow_mut().refusing = false;
            read(&mut thread, &settings());
            read(&mut thread, &settings());
            assert_eq!(asked(), 3, "once taken");
            kraken.borrow_mut().refusing = true;
            thread.round(Round {
                resumed: true,
                ..nothing(Want::Readings(follow(&settings())))
            });
            assert_eq!(asked(), 4, "after the resume");
        });
        let refused = log.matches("nzxt screen refused the liquid").count();
        assert_eq!(refused, 2, "{log}");
    }

    /// As the settings ask for them, at the side they ask: a GIF's first
    /// frame, in the list's order rather than the names'. Another list
    /// keeps those it still holds, and another side makes them anew.
    #[test]
    fn the_thumbnails_follow_the_list_in_its_order() {
        let m = Machine::new("nzxt-thumbnails");
        let folder = crate::testing::Folder::new("nzxt-thumbnails-folder");
        let blue = folder.path().join("blue.png");
        std::fs::write(&blue, png(2, [40, 80, 200, 255])).unwrap();
        let red = folder.path().join("red.gif");
        let gif = crate::testing::gif_of((1, 1), &[[200, 40, 40]], None, &[(vec![0], 10)]);
        std::fs::write(&red, gif).unwrap();
        let list: Vec<String> = [&red, &blue].map(|f| f.display().to_string()).into();
        let listed = thumbnails(&list, None);
        let paths: Vec<_> = listed.iter().map(|t| (t.path.as_str(), t.gif)).collect();
        assert_eq!(paths, [(list[0].as_str(), true), (list[1].as_str(), false)]);
        assert!(listed.iter().all(|t| t.pixmap.is_none()));
        thumbnails(&list, Some(8));
        let mut thread = Thread::new(m.root(), &m);
        thread.round(Round {
            thumbnails: true,
            ..nothing(Want::Nothing)
        });
        let made = thumbnails(&list, Some(8));
        let middle = |t: &Thumbnail| {
            let p = t.pixmap.as_ref().unwrap();
            assert_eq!(p.size(), (8, 8));
            p.rgba()[(4 * 8 + 4) * 4..][..4].to_vec()
        };
        assert_eq!(middle(&made[0]), [200, 40, 40, 255]);
        assert_eq!(middle(&made[1]), [40, 80, 200, 255]);
        let blue_alone = thumbnails(&list[1..], Some(8));
        assert_eq!(blue_alone.len(), 1);
        assert_eq!(blue_alone[0].pixmap, made[1].pixmap, "kept");
        let again = thumbnails(&list, Some(16));
        assert!(
            again.iter().all(|t| t.pixmap.is_none() && !t.broken),
            "another side, made anew"
        );
    }

    /// As one that doesn't decode is, rather than left out, so that the
    /// settings show it to take off.
    #[test]
    fn a_file_that_isn_t_there_is_a_broken_cell() {
        let m = Machine::new("nzxt-thumbnails-broken");
        let folder = crate::testing::Folder::new("nzxt-thumbnails-broken-folder");
        let torn = folder.path().join("torn.jpg");
        std::fs::write(&torn, b"not a JPEG").unwrap();
        let gone = folder.path().join("gone.png");
        let list: Vec<String> = [&torn, &gone].map(|f| f.display().to_string()).into();
        thumbnails(&list, Some(8));
        let mut thread = Thread::new(m.root(), &m);
        thread.round(Round {
            thumbnails: true,
            ..nothing(Want::Nothing)
        });
        let made = thumbnails(&list, Some(8));
        assert_eq!(made.len(), 2);
        assert!(made.iter().all(|t| t.broken && t.pixmap.is_none()));
    }

    /// Each power mode to another NZXT mode than the one in its place, so
    /// that a test shows `powermode.nzxt` at work.
    const SHUFFLED: PowerModeNzxt = PowerModeNzxt {
        power_saver: NzxtMode::Full,
        balanced: NzxtMode::Quiet,
        performance: NzxtMode::Normal,
    };

    /// What the thread follows with the shipped presets and `modes`.
    fn naming(modes: PowerModeNzxt) -> Want {
        Want::Presets(Box::new(Follow {
            nzxt: settings(),
            modes,
        }))
    }

    /// Whichever is in its place, and the devices get that mode's curves.
    #[test]
    fn each_power_mode_runs_the_nzxt_mode_it_names() {
        powermode::stand_in();
        let m = Machine::new("nzxt-modes-named");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        super::follow(naming(SHUFFLED));
        let mut thread = Thread::new(m.root(), &m);
        for (power, mode) in [
            (Mode::Balanced, NzxtMode::Quiet),
            (Mode::Performance, NzxtMode::Normal),
            (Mode::PowerSaver, NzxtMode::Full),
        ] {
            if powermode::active() != Some(power) {
                assert!(powermode::ask(power), "{power:?}");
            }
            thread.round(Round {
                changed: true,
                ..nothing(naming(SHUFFLED))
            });
            let named = Running {
                mode,
                by: By::PowerMode,
                power: Some(power),
            };
            assert_eq!(state().unwrap().running, Some(named), "{power:?}");
            let pump = kraken::duties(&settings().preset(mode).pump.liquid, PUMP_LEAST);
            let written = curves(&kraken.borrow(), [1, 1, 0]);
            assert_eq!(written.last(), Some(&pump), "{power:?}");
        }
    }

    /// Without power-profiles-daemon, the one balanced names, as a
    /// fallback, before which nothing runs.
    #[test]
    fn without_the_daemon_the_cooler_runs_what_balanced_names() {
        assert_eq!(running(), None, "before it is read");
        powermode::stand_in_missing();
        let fallback = |mode| Running {
            mode,
            by: By::Fallback,
            power: None,
        };
        assert_eq!(running(), Some(fallback(NzxtMode::Normal)));
        super::follow(naming(SHUFFLED));
        assert_eq!(running(), Some(fallback(NzxtMode::Quiet)));
    }

    /// The thread is woken for it, rather than waiting for its next
    /// reading, and writes the mode the new choice names.
    #[test]
    fn a_change_of_powermode_nzxt_reaches_the_cooler_at_once() {
        powermode::stand_in();
        let m = Machine::new("nzxt-modes-changed");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        let mut settings = settings();
        // The shortest reading, which bounds the wait for a round where
        // the change didn't wake the thread.
        settings.sample = 0.5;
        let want = |modes| {
            Want::Readings(Box::new(Follow {
                nzxt: settings.clone(),
                modes,
            }))
        };
        super::follow(want(PowerModeNzxt::OWN));
        thread.round(next(None, false, false));
        let pump = |mode: NzxtMode| kraken::duties(&settings.preset(mode).pump.liquid, PUMP_LEAST);
        let last = || curves(&kraken.borrow(), [1, 1, 0]).last().copied();
        assert_eq!(last(), Some(pump(NzxtMode::Normal)));
        super::follow(want(SHUFFLED));
        let round = next(Some(Instant::now()), true, false);
        assert!(round.changed && !round.due, "at once");
        thread.round(round);
        assert_eq!(last(), Some(pump(NzxtMode::Quiet)));
    }

    /// Whoever turned it on, and whatever the power mode, until it is off.
    #[test]
    fn the_game_mode_runs_the_preset_its_setting_names() {
        powermode::stand_in();
        let by_mode = Running {
            mode: NzxtMode::Normal,
            by: By::PowerMode,
            power: Some(Mode::Balanced),
        };
        assert_eq!(running(), Some(by_mode));
        let mut settings = Config::default().gamemode;
        settings.nzxt = NzxtMode::Quiet;
        gamemode::configure(&settings);
        let saver = Running {
            mode: NzxtMode::Quiet,
            by: By::GameMode,
            power: None,
        };
        for by in [gamemode::By::User, gamemode::By::Games] {
            gamemode::set(true, by);
            assert_eq!(running(), Some(saver), "{by:?}");
            gamemode::set(false, by);
            assert_eq!(running(), Some(by_mode));
        }
        settings.nzxt = NzxtMode::Full;
        gamemode::configure(&settings);
        gamemode::set(true, gamemode::By::User);
        assert_eq!(running().map(|r| r.mode), Some(NzxtMode::Full));
    }

    fn sample(settings: &NzxtSettings) -> Option<Duration> {
        Some(Duration::from_secs_f32(settings.sample))
    }

    /// For the bar and the panel, whatever the preset, and while no device
    /// is found too, since a reading is when the widget looks for one
    /// plugged in later.
    #[test]
    fn with_the_widget_the_thread_reads_every_sample() {
        let settings = settings();
        let want = Want::Readings(follow(&settings));
        for (found, follows_cpu, shown) in [(true, false, false), (false, false, false)] {
            let every = every(&want, found, follows_cpu, shown);
            assert_eq!(every, sample(&settings), "found {found}");
        }
    }

    /// The Kraken runs a liquid curve by itself: the preset is written as
    /// the Kraken is found, and then nothing is due until something
    /// changes.
    #[test]
    fn without_the_widget_a_preset_on_the_liquid_reads_nothing_until_a_change() {
        powermode::stand_in();
        let m = Machine::new("nzxt-presets-liquid");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let want = Want::Presets(follow(&settings()));
        let mut thread = Thread::new(m.root(), &m);
        thread.round(Round {
            changed: true,
            ..nothing(want.clone())
        });
        assert!(!kraken.borrow().written.is_empty(), "applied");
        let every = every(&want, thread.devices.any(), thread.follows_cpu, false);
        assert_eq!(every, None);
    }

    /// Only tonish can set a CPU curve's duty, which it does at each
    /// reading.
    #[test]
    fn without_the_widget_a_curve_on_the_cpu_reads_every_sample() {
        powermode::stand_in();
        let m = Machine::new("nzxt-presets-cpu");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let settings = on_the_cpu();
        let want = Want::Presets(follow(&settings));
        let mut thread = Thread::new(m.root(), &m);
        m.cpu(50.0);
        thread.round(Round {
            changed: true,
            ..nothing(want.clone())
        });
        let every = every(&want, thread.devices.any(), thread.follows_cpu, false);
        assert_eq!(every, sample(&settings));
        m.cpu(80.0);
        thread.round(Round {
            due: true,
            ..nothing(want)
        });
        assert_eq!(flat_duty(&kraken.borrow()), [53, 67]);
    }

    /// Whose curves mark the temperatures now and the duties the Kraken
    /// reports, while it shows alone.
    #[test]
    fn the_settings_nzxt_part_reads_every_sample_while_it_shows() {
        let settings = settings();
        let want = Want::Presets(follow(&settings));
        assert_eq!(every(&want, true, false, shown()), None);
        in_settings(true);
        assert_eq!(every(&want, true, false, shown()), sample(&settings));
        in_settings(false);
        assert_eq!(every(&want, true, false, shown()), None);
    }

    /// A wake matters only to the presets the thread writes, which
    /// `Nothing` lets go: the follower's connection goes with them, and
    /// comes back with either of the others.
    #[test]
    fn the_sleep_follower_holds_the_bus_only_while_the_devices_are_wanted() {
        assert!(!follows_sleeps(&Want::Nothing));
        assert!(follows_sleeps(&Want::Presets(follow(&settings()))));
        assert!(follows_sleeps(&Want::Readings(follow(&settings()))));
    }

    /// tonish runs on machines without NZXT devices too, which a search at
    /// every `nzxt.sample` would cost for nothing: one plugged in later is
    /// looked for at the next change, as a save of the settings, or a wake.
    #[test]
    fn without_a_device_the_presets_set_no_timer() {
        powermode::stand_in();
        let m = Machine::new("nzxt-presets-none");
        let want = Want::Presets(follow(&on_the_cpu()));
        let mut thread = Thread::new(m.root(), &m);
        thread.round(Round {
            changed: true,
            ..nothing(want.clone())
        });
        assert!(state().unwrap().looked);
        assert_eq!(every(&want, thread.devices.any(), true, true), None);
        m.kraken(9, KRAKEN, Some(STATUS));
        thread.round(Round {
            thumbnails: true,
            ..nothing(want.clone())
        });
        assert!(!thread.devices.any(), "looked for on a change alone");
        thread.round(Round {
            resumed: true,
            ..nothing(want)
        });
        assert!(thread.devices.any());
    }

    /// As a Kraken does, though the bar shows nothing of it: the shell
    /// follows the power mode for it.
    #[test]
    fn an_rgb_controller_found_later_wakes_the_shell() {
        let m = Machine::new("nzxt-rgb-later");
        let want = Want::Presets(follow(&settings()));
        let mut thread = Thread::new(m.root(), &m);
        thread.round(Round {
            changed: true,
            ..nothing(want.clone())
        });
        super::changed();
        m.rgb(10, RGB);
        thread.round(Round {
            changed: true,
            ..nothing(want)
        });
        assert!(super::changed());
    }

    /// `settings` with the presets off, as for another program.
    fn off(settings: &NzxtSettings) -> NzxtSettings {
        NzxtSettings {
            control: false,
            ..settings.clone()
        }
    }

    /// So that the droplet rests, rather than take the colour of a preset
    /// that nothing applies. The devices are read all the same.
    #[test]
    fn with_control_off_the_running_preset_is_none() {
        powermode::stand_in();
        let m = Machine::new("nzxt-control-off");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &off(&settings()));
        let state = state().unwrap();
        assert_eq!(state.running, None);
        assert_eq!(state.kraken.and_then(|k| k.status), Some(STATUS));
        assert!(kraken.borrow().written.is_empty());
    }

    /// Turned off while a CPU curve runs, the Kraken gets its liquid curve
    /// back, once, as when tonish quits, and nothing more is written until the
    /// presets are on again, when everything is written anew, since
    /// another program may have set it meanwhile.
    #[test]
    fn with_control_off_nothing_is_written_and_the_liquid_curves_go_back() {
        powermode::stand_in();
        let m = Machine::new("nzxt-control-hand-back");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let rgb = m.rgb(10, RGB);
        let settings = on_the_cpu();
        let mut thread = Thread::new(m.root(), &m);
        m.cpu(50.0);
        changed(&mut thread, &settings);
        kraken.borrow_mut().written.clear();
        rgb.borrow_mut().written.clear();
        changed(&mut thread, &off(&settings));
        let liquid = kraken::duties(&settings.normal.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&kraken.borrow(), [1, 1, 0]), [liquid]);
        m.cpu(80.0);
        read(&mut thread, &off(&settings));
        assert_eq!(kraken.borrow().written.len(), 1, "once");
        assert!(rgb.borrow().written.is_empty());
        kraken.borrow_mut().written.clear();
        changed(&mut thread, &settings);
        let pump = curves(&kraken.borrow(), [1, 1, 0]);
        assert!(pump.len() == 1 && pump[0] != liquid, "the CPU's curve");
        assert!(!rgb.borrow().written.is_empty(), "the lighting again");
    }

    /// What the log is sent, kept for a test to read.
    #[derive(Clone, Default)]
    struct Logged(Arc<Mutex<Vec<u8>>>);

    impl io::Write for Logged {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            lock(&self.0).extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// What the log was sent while `run` ran.
    fn logged(run: impl FnOnce()) -> String {
        let logged = Logged::default();
        let writer = logged.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, run);
        String::from_utf8(lock(&logged.0).clone()).unwrap()
    }

    /// Not at every reading, which would fill the log at info, and again
    /// where only the cause changes, as the game mode taking over the NZXT
    /// mode performance runs.
    #[test]
    fn the_preset_applied_is_logged_once_for_each_mode_and_cause() {
        let log = logged(|| {
            powermode::stand_in();
            let m = Machine::new("nzxt-applied-logged");
            m.kraken(9, KRAKEN, Some(STATUS));
            let settings = settings();
            let mut thread = Thread::new(m.root(), &m);
            changed(&mut thread, &settings);
            read(&mut thread, &settings);
            assert!(powermode::ask(Mode::Performance));
            changed(&mut thread, &settings);
            read(&mut thread, &settings);
            let mut game = Config::default().gamemode;
            game.nzxt = NzxtMode::Full;
            gamemode::configure(&game);
            gamemode::set(true, gamemode::By::User);
            changed(&mut thread, &settings);
            read(&mut thread, &settings);
        });
        let applied: Vec<&str> = (log.lines())
            .filter(|l| l.contains("nzxt mode applied"))
            .collect();
        let causes = [
            "mode=normal by=powermode:balanced",
            "mode=full by=powermode:performance",
            "mode=full by=gamemode",
        ];
        assert_eq!(applied.len(), causes.len(), "{log}");
        for (line, cause) in applied.iter().zip(causes) {
            assert!(line.contains(cause), "{line}");
        }
    }
}
