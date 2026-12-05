//! The NZXT devices, on a thread of its own, which starts the first time a
//! bar holds the widget, its panel shows or the settings show its pictures.
//! Every `nzxt.sample` seconds it reads the Kraken and has the devices
//! follow the preset of the power mode that is active, or of the one
//! `gamemode.nzxt` names while the game mode is on, writing only what
//! differs from what it last wrote: a change of the settings, of the mode
//! or of the game mode reaches the devices at the next reading, which each
//! wakes the thread for at once. A CPU curve's duty follows the CPU at each
//! reading in the same way. After a resume, or once a device is found
//! again, everything is written anew, since after a resume the kernel's
//! driver only sets the Kraken's polling again (`kraken3_reset_resume`).
//!
//! A device is looked for while none is found, and again after a change,
//! a resume or a failed write, which is how one plugged in later or
//! plugged in again under another node is found.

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
use super::lcd::{self, Bulk, Usb};
use super::models::{self, Kind};
use super::rgb;
use crate::config::{NzxtCurves, NzxtPreset, NzxtSettings, NzxtShows, NzxtSource, PUMP_LEAST};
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

/// The mode whose preset the devices follow, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Running {
    pub mode: Mode,
    pub by: By,
}

/// What has the devices follow a mode's preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// power-profiles-daemon's active mode.
    PowerMode,
    /// tonish's game mode is on, whether the user or a game GameMode runs
    /// turned it on: the preset of the mode `gamemode.nzxt` names, whatever
    /// the power mode.
    GameMode,
    /// Without the daemon, or where its mode is one tonish doesn't know:
    /// balanced's.
    Fallback,
}

impl By {
    /// As the log names it.
    fn name(self) -> &'static str {
        match self {
            By::PowerMode => "powermode",
            By::GameMode => "gamemode",
            By::Fallback => "fallback",
        }
    }
}

/// What the panel, the hover and the settings call the game mode where it
/// has the devices follow its preset.
pub(crate) const GAME_MODE: &str = "game mode";

/// The preset the devices follow now; none before power-profiles-daemon is
/// first read or found missing, so that a start doesn't write balanced's
/// a moment before the active mode's.
pub(crate) fn running() -> Option<Running> {
    if let Some(mode) = crate::gamemode::preset() {
        return Some(Running {
            mode,
            by: By::GameMode,
        });
    }
    if !powermode::known() {
        return None;
    }
    Some(match powermode::active() {
        Some(mode) => Running {
            mode,
            by: By::PowerMode,
        },
        None => Running {
            mode: Mode::Balanced,
            by: By::Fallback,
        },
    })
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct KrakenState {
    pub name: &'static str,
    /// Its screen's side in pixels.
    pub side: usize,
    /// None until the first reading.
    pub status: Option<Status>,
}

/// A picture in `nzxt.pictures`, small, for the settings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Thumbnail {
    /// The file's name, as `screen.picture` names it.
    pub name: String,
    pub gif: bool,
    /// None while it is being made, or where it doesn't decode.
    pub pixmap: Option<Arc<Pixmap>>,
    pub broken: bool,
}

/// The settings' pictures: the folder listed, their names in it, and the
/// side in pixels their thumbnails are made at, none before one is asked
/// for.
#[derive(Default)]
struct Thumbnails {
    folder: Option<PathBuf>,
    side: Option<usize>,
    list: Vec<Thumbnail>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static THUMBNAILS: Mutex<Thumbnails> = Mutex::new(Thumbnails {
    folder: None,
    side: None,
    list: Vec::new(),
});
/// How round a thumbnail's corners are, as a share of its side.
pub(crate) const ROUND: f32 = 0.12;
/// What the bar shows changed, and what the panel and the settings alone
/// show; and whether the panel shows, and the settings' NZXT part.
static BAR_CHANGED: AtomicBool = AtomicBool::new(false);
static PANEL_CHANGED: AtomicBool = AtomicBool::new(false);
static PANEL: AtomicBool = AtomicBool::new(false);
static SETTINGS: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
static JOBS: Mutex<Jobs> = Mutex::new(Jobs {
    settings: None,
    changed: false,
    resumed: false,
    thumbnails: false,
});
static WAKE: Condvar = Condvar::new();
/// The liquid curves to hand the Kraken as tonish quits, for the channels
/// that follow the CPU: its node, and a report for each.
static HAND_BACK: Mutex<Option<(PathBuf, Vec<Report>)>> = Mutex::new(None);

struct Jobs {
    /// The settings of the bar that holds the widget, or of the monitor
    /// its panel shows on; none while nothing wants it.
    settings: Option<NzxtSettings>,
    /// The settings, the power mode or the game mode changed since the last
    /// reading.
    changed: bool,
    /// The machine woke from a sleep.
    resumed: bool,
    /// The settings asked for thumbnails they don't have.
    thumbnails: bool,
}

/// Has the thread follow `settings`, and starts it where there are some,
/// as while a bar holds the widget or its panel shows. Without them, it
/// hands the Kraken its liquid curves and rests.
pub(crate) fn follow(settings: Option<&NzxtSettings>) {
    let mut jobs = lock(&JOBS);
    if jobs.settings.as_ref() != settings {
        jobs.settings = settings.cloned();
        jobs.changed = true;
        WAKE.notify_one();
    }
    drop(jobs);
    if settings.is_some() {
        start();
    }
}

/// The power mode or the game mode changed, which may change the preset
/// to follow.
pub(crate) fn mode_changed() {
    lock(&JOBS).changed = true;
    WAKE.notify_one();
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

/// Whether what the bar shows changed since this was last asked, or what
/// the panel and the settings show while they do, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    let bar = BAR_CHANGED.swap(false, Ordering::Relaxed);
    let panel = PANEL_CHANGED.swap(false, Ordering::Relaxed);
    bar || (panel && shown())
}

/// Whether the panel shows, for which the thread reads the CPU's
/// temperature too.
pub(crate) fn panel(shows: bool) {
    PANEL.store(shows, Ordering::Relaxed);
}

/// Whether the settings show the NZXT part, whose curves mark the CPU's
/// temperature too.
pub(crate) fn in_settings(shows: bool) {
    SETTINGS.store(shows, Ordering::Relaxed);
}

/// Whether the panel or the settings' NZXT part shows.
fn shown() -> bool {
    PANEL.load(Ordering::Relaxed) || SETTINGS.load(Ordering::Relaxed)
}

/// The pictures in `folder`, listed when the settings first ask for that
/// folder, so that they can lay out its cells before any is decoded: with
/// their thumbnails `side` pixels square, where they give a side, as far as
/// the thread has made them, which it is asked to where they are of another
/// size.
pub(crate) fn thumbnails(folder: &Path, side: Option<usize>) -> Vec<Thumbnail> {
    let mut t = lock(&THUMBNAILS);
    if t.folder.as_deref() != Some(folder) {
        *t = Thumbnails {
            folder: Some(folder.to_owned()),
            side: None,
            list: listed(folder),
        };
    }
    if let Some(side) = side
        && t.side != Some(side)
    {
        t.side = Some(side);
        for picture in &mut t.list {
            (picture.pixmap, picture.broken) = (None, false);
        }
        lock(&JOBS).thumbnails = true;
        WAKE.notify_one();
        // The settings show the pictures whether or not a bar holds the
        // widget, whose following starts the thread otherwise.
        start();
    }
    t.list.clone()
}

/// The pictures in `folder` by their names, in order, from what their
/// names end in: what they hold is read on the thread.
pub(super) fn listed(folder: &Path) -> Vec<Thumbnail> {
    let mut names: Vec<String> = (fs::read_dir(folder).into_iter().flatten().flatten())
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| {
            let lower = n.to_lowercase();
            [".png", ".jpg", ".jpeg", ".gif"]
                .iter()
                .any(|x| lower.ends_with(x))
        })
        .collect();
    names.sort();
    (names.into_iter())
        .map(|name| Thumbnail {
            gif: name.to_lowercase().ends_with(".gif"),
            name,
            pixmap: None,
            broken: false,
        })
        .collect()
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
    let shown = |s: Option<&State>| {
        s.map(|s| {
            let kraken = s.kraken.as_ref();
            (
                kraken.map(|k| k.status.map(|st| st.liquid.round() as i32)),
                s.looked,
                s.running,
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
    START.call_once(|| {
        sync::spawn("nzxt", "the NZXT devices", work);
        sync::spawn("nzxt sleep", "the NZXT presets after a sleep", follow_sleep);
    });
}

/// Follows logind's `PrepareForSleep` on the system bus, whose `false`
/// says the machine woke: a Kraken resumed by the kernel's driver has its
/// polling set again and nothing more, and so forgets its curves.
fn follow_sleep() {
    use zbus::MatchRule;
    use zbus::blocking::{Connection, MessageIterator};
    let c = match Connection::system() {
        Ok(c) => c,
        Err(e) => {
            warn!("cannot follow sleeps for the NZXT presets: {e}");
            return;
        }
    };
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.login1")
        .and_then(|b| b.interface("org.freedesktop.login1.Manager"))
        .and_then(|b| b.member("PrepareForSleep"))
        .map(|b| b.build());
    let Ok(rule) = rule else {
        return;
    };
    let messages = match MessageIterator::for_match_rule(rule, &c, Some(8)) {
        Ok(m) => m,
        Err(e) => {
            warn!("cannot follow sleeps for the NZXT presets: {e}");
            return;
        }
    };
    for m in messages.flatten() {
        if let Ok(false) = m.body().deserialize::<bool>() {
            debug!("woke from a sleep, the NZXT presets apply again");
            lock(&JOBS).resumed = true;
            WAKE.notify_one();
        }
    }
}

/// What one round of the thread has to do.
struct Round {
    settings: Option<NzxtSettings>,
    changed: bool,
    resumed: bool,
    thumbnails: bool,
}

/// Waits until a reading is due, `nzxt.sample` seconds after `read_at`, or
/// another job comes; not at all where the thread is `holding` devices that
/// nothing wants, so that it lets them go.
fn next(read_at: Option<Instant>, holding: bool) -> Round {
    let mut jobs = lock(&JOBS);
    loop {
        let every = (jobs.settings.as_ref()).map(|s| Duration::from_secs_f32(s.sample));
        let left = every
            .map(|every| read_at.map_or(Duration::ZERO, |at| every.saturating_sub(at.elapsed())));
        let due = left.is_some_and(|left| left.is_zero());
        let rest = jobs.settings.is_none() && holding;
        if due || rest || jobs.changed || jobs.resumed || jobs.thumbnails {
            return Round {
                settings: jobs.settings.clone(),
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
        let round = next(thread.read_at, thread.devices.any());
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
}

impl<N: Nodes> Thread<N> {
    fn new(root: &Path, nodes: N) -> Self {
        Self {
            root: root.to_owned(),
            nodes,
            devices: Devices::default(),
            cpu: Cpu::default(),
            read_at: None,
        }
    }

    fn round(&mut self, round: Round) {
        if round.thumbnails {
            make_thumbnails();
        }
        let Some(settings) = round.settings else {
            self.devices.rest(&self.nodes);
            self.read_at = None;
            return;
        };
        let devices = &mut self.devices;
        if round.resumed {
            devices.forget();
        }
        let lost = std::mem::take(&mut devices.lost);
        if round.changed || round.resumed || lost || !devices.any() {
            devices.find(&self.root);
        }
        let every = Duration::from_secs_f32(settings.sample);
        let due =
            self.read_at.is_none_or(|at| at.elapsed() >= every) || round.changed || round.resumed;
        if !due {
            return;
        }
        self.read_at = Some(Instant::now());
        let running = running();
        let preset = running.map(|r| settings.preset(r.mode));
        let follows_cpu = (preset.iter())
            .flat_map(|p| [&p.pump, &p.fan])
            .any(|c| c.source == NzxtSource::Cpu);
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
        let unsent = devices.apply(&self.nodes, &settings, running, preset, cpu_now);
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

/// What the screen shows: the liquid, or the picture at this path turned
/// so many quarter turns.
#[derive(Clone, Debug, PartialEq)]
enum Shows {
    Liquid,
    Picture(PathBuf, u8),
}

struct Device {
    found: Found,
    written: Written,
    /// Whether its node refused tonish's writes.
    denied: bool,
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

    /// Nothing wants the devices: the Kraken gets its liquid curves back
    /// where it follows the CPU, and the devices are let go.
    fn rest(&mut self, nodes: &impl Nodes) {
        give_back(nodes);
        *self = Devices {
            warned: std::mem::take(&mut self.warned),
            ..Devices::default()
        };
        *lock(&STATE) = None;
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

    /// Has the devices follow `preset`, the preset `running`, with `cpu` the
    /// CPU's temperature where it was read. Returns, where what the screen
    /// shows was written, why its picture wasn't sent, or none.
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
                let (mode, by) = (running.mode.name(), running.by.name());
                info!(mode = %mode, by = %by, model = %d.found.model.name, "nzxt preset applied");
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
/// device reports, out of 255.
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

/// The duties channel `curves` runs at now: its liquid curve's, or a flat
/// curve at what its CPU curve gives at `cpu`, the liquid curve's where the
/// CPU's temperature can't be read.
fn duties(curves: &NzxtCurves, least: f32, cpu: Option<f32>) -> ([u8; DUTIES], bool) {
    match (curves.source, cpu) {
        (NzxtSource::Cpu, Some(t)) => {
            let duty = kraken::interpolate(&curves.cpu, t);
            (kraken::flat(duty, least), true)
        }
        _ => (kraken::duties(&curves.liquid, least), false),
    }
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
    let pump = duties(&preset.pump, PUMP_LEAST, cpu);
    let fan = duties(&preset.fan, 0.0, cpu);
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

    let turns = (settings.orientation / 90.0) as u8;
    let screen = (preset.screen.brightness as u8, turns);
    // A Kraken just found may have the screen as it is to be already, as
    // after tonish starts again: a write would flash it.
    if d.written.screen.is_none() {
        let h = opened(&mut hid, open).map_err(failed("screen"))?;
        d.written.screen = kraken::screen_info(h).ok();
    }
    if d.written.screen != Some(screen) {
        (opened(&mut hid, open).and_then(|h| h.write(&kraken::screen(screen.0, screen.1))))
            .map_err(failed("screen"))?;
        debug!(brightness = screen.0, turns, "nzxt screen written");
        d.written.screen = Some(screen);
    }
    let folder = crate::xdg::expand(&settings.pictures).unwrap_or_default();
    let shows = match preset.screen.show {
        NzxtShows::Picture if !preset.screen.picture.is_empty() => {
            Shows::Picture(folder.join(&preset.screen.picture), turns)
        }
        _ => Shows::Liquid,
    };
    if d.written.shows.as_ref() == Some(&shows) {
        return Ok(());
    }
    let h = opened(&mut hid, open).map_err(failed("screen"))?;
    match &shows {
        Shows::Liquid => {
            kraken::show_liquid(h).map_err(failed("liquid"))?;
            *unsent = Some(None);
        }
        Shows::Picture(path, turns) => {
            *unsent = Some(send_picture(nodes, h, &d.found, k, path, *turns).err());
        }
    }
    d.written.shows = Some(shows);
    Ok(())
}

/// The node `hid` holds, or else the one `open` opens.
fn opened<H>(hid: &mut Option<H>, open: impl FnOnce() -> io::Result<H>) -> io::Result<&mut H> {
    Ok(match hid.take() {
        Some(h) => hid.insert(h),
        None => hid.insert(open()?),
    })
}

/// Sends the picture at `path`, turned `turns` quarter turns, to the
/// Kraken `found` through `hid`, saying how far it is as it goes. A
/// picture that isn't sent is warned of and said in the settings, and not
/// tried again until the preset or the Kraken changes.
fn send_picture<N: Nodes>(
    nodes: &N,
    hid: &mut N::Hid,
    found: &Found,
    k: models::Kraken,
    path: &Path,
    turns: u8,
) -> Result<(), String> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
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
        let prepared = lcd::prepare(path, k.side, turns)?;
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
    prepared: &lcd::Prepared,
    chunk: usize,
    total: usize,
) -> io::Result<()> {
    lcd::send(hid, bulk, prepared, chunk, |gone| {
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

/// Makes a thumbnail of each of the settings' pictures, in their order,
/// each shown as it is made, until the settings want others.
fn make_thumbnails() {
    let (folder, side, names) = {
        let t = lock(&THUMBNAILS);
        let (Some(folder), Some(side)) = (t.folder.clone(), t.side) else {
            return;
        };
        let names: Vec<String> = t.list.iter().map(|p| p.name.clone()).collect();
        (folder, side, names)
    };
    for name in names {
        let made = crate::picture::first_frame(&folder.join(&name)).map(|p| {
            let mut bytes = crate::picture::cover(&p, (side, side)).bytes;
            crate::picture::round_corners(&mut bytes, (side, side), side as f32 * ROUND);
            Pixmap::new((side, side), bytes)
        });
        if let Err(e) = &made {
            debug!(picture = %name, "no thumbnail: {e}");
        }
        let mut t = lock(&THUMBNAILS);
        if t.folder.as_ref() != Some(&folder) || t.side != Some(side) {
            return;
        }
        if let Some(picture) = t.list.iter_mut().find(|p| p.name == name) {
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

    /// A reading due, as every `nzxt.sample` seconds.
    fn read(thread: &mut Thread<&Machine>, settings: &NzxtSettings) {
        thread.read_at = None;
        thread.round(Round {
            settings: Some(settings.clone()),
            changed: false,
            resumed: false,
            thumbnails: false,
        });
    }

    /// A change of the settings or of the mode.
    fn changed(thread: &mut Thread<&Machine>, settings: &NzxtSettings) {
        thread.round(Round {
            settings: Some(settings.clone()),
            changed: true,
            resumed: false,
            thumbnails: false,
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

    /// Its curves, its screen's brightness after its info is read, and the
    /// liquid on its screen; the controller initialised before its
    /// lighting. A reading that changes nothing writes nothing.
    #[test]
    fn the_active_mode_s_curves_are_written_when_the_kraken_is_found() {
        powermode::stand_in();
        let m = Machine::new("nzxt-found");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let rgb = m.rgb(10, RGB);
        let settings = settings();
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &settings);
        let balanced = &settings.balanced;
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
                [0x30, 0x02],
                [0x38, 0x01]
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
            mode: Mode::Balanced,
            by: By::PowerMode,
        };
        assert_eq!(state().unwrap().running, Some(by_mode));
        read(&mut thread, &settings);
        assert_eq!(kraken.borrow().written.len(), 5);
        assert_eq!(rgb.borrow().written.len(), 3);
    }

    /// Before power-profiles-daemon is first read, nothing is written, so
    /// that a start doesn't write balanced's a moment before the mode's.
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
        let performance = &settings.performance;
        let pump = curves(&kraken.borrow(), [1, 1, 0]);
        assert_eq!(pump.len(), 2);
        assert_eq!(
            pump[1],
            kraken::duties(&performance.pump.liquid, PUMP_LEAST)
        );
        assert_eq!(kraken.borrow().screen, (100, 0));
        let running = Running {
            mode: Mode::Performance,
            by: By::PowerMode,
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
            settings: Some(settings.clone()),
            changed: false,
            resumed: true,
            thumbnails: false,
        });
        let k = kraken.borrow();
        let pump = kraken::duties(&settings.balanced.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&k, [1, 1, 0]), [pump]);
        assert_eq!(curves(&k, [2, 1, 1]).len(), 1);
        assert_eq!(k.sent(&[0x38, 0x01]).len(), 1, "the liquid again");
    }

    /// The balanced pump on the CPU's curve, 40 % at 30 °C to 60 % at
    /// 60 °C, 80 % at 75 °C and 100 % at 90 °C.
    fn on_the_cpu() -> NzxtSettings {
        let mut settings = settings();
        settings.balanced.pump.source = NzxtSource::Cpu;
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
        let liquid = kraken::duties(&settings.balanced.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&kraken.borrow(), [1, 1, 0]), [liquid]);
    }

    /// As tonish quits, and as the widget leaves the bar: a flat curve
    /// left behind would hold its duty however hot the liquid ran.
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
        let liquid = kraken::duties(&settings.balanced.pump.liquid, PUMP_LEAST);
        assert_eq!(curves(&kraken.borrow(), [1, 1, 0]), [liquid]);
        give_back(&&m);
        assert_eq!(kraken.borrow().written.len(), 1, "once");
        read(&mut thread, &settings);
        kraken.borrow_mut().written.clear();
        thread.round(Round {
            settings: None,
            changed: true,
            resumed: false,
            thumbnails: false,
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

    /// Balanced showing `picture` from `folder`.
    fn showing(folder: &crate::testing::Folder, picture: &str) -> NzxtSettings {
        let mut settings = settings();
        settings.pictures = folder.path().display().to_string();
        settings.balanced.screen.show = NzxtShows::Picture;
        settings.balanced.screen.picture = picture.into();
        settings
    }

    /// Over the Kraken's USB node, after its header, then the liquid again
    /// as the preset goes back to it, without sending the picture again.
    #[test]
    fn a_preset_s_picture_is_sent_to_the_screen() {
        powermode::stand_in();
        let m = Machine::new("nzxt-picture");
        let kraken = m.kraken(9, KRAKEN, Some(STATUS));
        let folder = crate::testing::Folder::new("nzxt-picture-folder");
        let png = crate::testing::png_of((2, 2), png::ColorType::Rgba, 4, &[[200, 40, 40, 255]; 4]);
        std::fs::write(folder.path().join("red.png"), png).unwrap();
        let settings = showing(&folder, "red.png");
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
        liquid.balanced.screen.show = NzxtShows::Liquid;
        changed(&mut thread, &liquid);
        assert_eq!(
            kraken.borrow().sent(&[0x38, 0x01]).last().unwrap()[..4],
            [0x38, 0x01, 0x02, 0x00]
        );
    }

    /// Said in the settings until the next is sent; the Kraken 2023 whose
    /// firmware 2 takes pictures in a protocol tonish doesn't speak is
    /// sent none.
    #[test]
    fn a_picture_that_can_t_be_sent_says_why() {
        powermode::stand_in();
        let m = Machine::new("nzxt-unsent");
        m.kraken(9, KRAKEN, Some(STATUS));
        let folder = crate::testing::Folder::new("nzxt-unsent-folder");
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &showing(&folder, "gone.png"));
        let unsent = state().unwrap().unsent.unwrap();
        assert!(unsent.contains("No such file"), "{unsent}");
        assert!(m.bulk.borrow().is_empty());

        let m = Machine::new("nzxt-firmware-2");
        m.kraken(9, models::KRAKEN_2023, Some(STATUS));
        let png = crate::testing::png_of((1, 1), png::ColorType::Rgba, 4, &[[9; 4]]);
        std::fs::write(folder.path().join("one.png"), png).unwrap();
        let mut thread = Thread::new(m.root(), &m);
        changed(&mut thread, &showing(&folder, "one.png"));
        let unsent = state().unwrap().unsent.unwrap();
        assert!(unsent.contains("firmware 2"), "{unsent}");
        assert!(m.bulk.borrow().is_empty());
    }

    /// As the settings ask for them, at the side they ask: a GIF's first
    /// frame, and a file that doesn't decode marked broken.
    #[test]
    fn the_folder_s_pictures_become_thumbnails() {
        let m = Machine::new("nzxt-thumbnails");
        let folder = crate::testing::Folder::new("nzxt-thumbnails-folder");
        let png = crate::testing::png_of((2, 2), png::ColorType::Rgba, 4, &[[40, 80, 200, 255]; 4]);
        std::fs::write(folder.path().join("blue.png"), png).unwrap();
        let gif = crate::testing::gif_of((1, 1), &[[200, 40, 40]], None, &[(vec![0], 10)]);
        std::fs::write(folder.path().join("red.gif"), gif).unwrap();
        std::fs::write(folder.path().join("torn.jpg"), b"not a JPEG").unwrap();
        let listed = thumbnails(folder.path(), None);
        let names: Vec<_> = listed.iter().map(|t| (t.name.as_str(), t.gif)).collect();
        assert_eq!(
            names,
            [("blue.png", false), ("red.gif", true), ("torn.jpg", false)]
        );
        assert!(listed.iter().all(|t| t.pixmap.is_none()));
        thumbnails(folder.path(), Some(8));
        let mut thread = Thread::new(m.root(), &m);
        thread.round(Round {
            settings: None,
            changed: false,
            resumed: false,
            thumbnails: true,
        });
        let made = thumbnails(folder.path(), Some(8));
        let middle = |t: &Thumbnail| {
            let p = t.pixmap.as_ref().unwrap();
            assert_eq!(p.size(), (8, 8));
            p.rgba()[(4 * 8 + 4) * 4..][..4].to_vec()
        };
        assert_eq!(middle(&made[0]), [40, 80, 200, 255]);
        assert_eq!(middle(&made[1]), [200, 40, 40, 255]);
        assert!(made[2].broken && made[2].pixmap.is_none());
        let again = thumbnails(folder.path(), Some(16));
        assert!(
            again.iter().all(|t| t.pixmap.is_none() && !t.broken),
            "another side, made anew"
        );
    }

    /// Without power-profiles-daemon, balanced's, as a fallback.
    #[test]
    fn without_the_daemon_balanced_s_preset_runs() {
        assert_eq!(running(), None, "before it is read");
        powermode::stand_in_missing();
        let fallback = Running {
            mode: Mode::Balanced,
            by: By::Fallback,
        };
        assert_eq!(running(), Some(fallback));
    }

    /// Whoever turned it on, and whatever the power mode, until it is off.
    #[test]
    fn the_game_mode_runs_the_preset_its_setting_names() {
        powermode::stand_in();
        let by_mode = Running {
            mode: Mode::Balanced,
            by: By::PowerMode,
        };
        assert_eq!(running(), Some(by_mode));
        let mut settings = Config::default().gamemode;
        settings.nzxt = Mode::PowerSaver;
        gamemode::configure(&settings);
        let saver = Running {
            mode: Mode::PowerSaver,
            by: By::GameMode,
        };
        for by in [gamemode::By::User, gamemode::By::Games] {
            gamemode::set(true, by);
            assert_eq!(running(), Some(saver), "{by:?}");
            gamemode::set(false, by);
            assert_eq!(running(), Some(by_mode));
        }
        settings.nzxt = Mode::Performance;
        gamemode::configure(&settings);
        gamemode::set(true, gamemode::By::User);
        assert_eq!(running().map(|r| r.mode), Some(Mode::Performance));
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

    /// Not at every reading, which would fill the log at info, and again
    /// where only the cause changes, as the game mode taking over the
    /// performance mode's preset.
    #[test]
    fn the_preset_applied_is_logged_once_for_each_mode_and_cause() {
        let logged = Logged::default();
        let writer = logged.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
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
            game.nzxt = Mode::Performance;
            gamemode::configure(&game);
            gamemode::set(true, gamemode::By::User);
            changed(&mut thread, &settings);
            read(&mut thread, &settings);
        });
        let log = String::from_utf8(lock(&logged.0).clone()).unwrap();
        let applied: Vec<&str> = (log.lines())
            .filter(|l| l.contains("nzxt preset applied"))
            .collect();
        let causes = [
            "mode=balanced by=powermode",
            "mode=performance by=powermode",
            "mode=performance by=gamemode",
        ];
        assert_eq!(applied.len(), causes.len(), "{log}");
        for (line, cause) in applied.iter().zip(causes) {
            assert!(line.contains(cause), "{line}");
        }
    }
}
