//! power-profiles-daemon, on the system bus: the power mode it keeps, the
//! modes the machine offers, why performance is held back, the programs
//! that hold a mode, and whether balanced saves more on battery. All of it
//! comes in one call, and again after the daemon signals a change.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock, mpsc};
use std::time::Duration;

use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{DeserializeDict, Type, Value};

use crate::icons::symbols::Symbol;
use crate::sync::{self, lock, wait};

/// Where the daemon answers: its name on the bus, which names its interface
/// too, and its object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Address {
    name: &'static str,
    path: &'static str,
}

/// The name power-profiles-daemon has answered on since 0.20, then the one
/// it answered on before.
const ADDRESSES: [Address; 2] = [
    Address {
        name: "org.freedesktop.UPower.PowerProfiles",
        path: "/org/freedesktop/UPower/PowerProfiles",
    },
    Address {
        name: "net.hadess.PowerProfiles",
        path: "/net/hadess/PowerProfiles",
    },
];

/// A power mode, from the least power to the most, which is the order the
/// daemon lists them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    PowerSaver,
    Balanced,
    Performance,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::PowerSaver, Mode::Balanced, Mode::Performance];

    /// As power-profiles-daemon names it on the bus, which is also how
    /// `tonish msg powermode` takes it.
    pub fn name(self) -> &'static str {
        match self {
            Mode::PowerSaver => "power-saver",
            Mode::Balanced => "balanced",
            Mode::Performance => "performance",
        }
    }

    pub fn from_name(name: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name() == name)
    }

    /// As the panel names it.
    pub fn title(self) -> &'static str {
        match self {
            Mode::PowerSaver => "Power saver",
            Mode::Balanced => "Balanced",
            Mode::Performance => "Performance",
        }
    }

    /// As the panel's slider names its stop, a third of the panel wide.
    pub(super) fn label(self) -> &'static str {
        match self {
            Mode::PowerSaver => "Saver",
            Mode::Balanced => "Balanced",
            Mode::Performance => "Performance",
        }
    }

    pub(crate) fn symbol(self) -> Symbol {
        match self {
            Mode::PowerSaver => Symbol::Leaf,
            Mode::Balanced => Symbol::Gauge,
            Mode::Performance => Symbol::Bolt,
        }
    }

    /// Its symbol struck through, for a mode that can't be set.
    pub(super) fn struck(self) -> Symbol {
        match self {
            Mode::PowerSaver => Symbol::LeafOff,
            Mode::Balanced => Symbol::GaugeOff,
            Mode::Performance => Symbol::BoltOff,
        }
    }

    /// Its stop on the panel's slider, counted from the power saver's, as
    /// [`Mode::ALL`] has them.
    pub(super) fn stop(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Service {
    /// Where it answered, which is where a mode is set.
    pub address: Address,
    pub version: String,
    /// None for a mode tonish doesn't know, as a later daemon might name.
    pub active: Option<Mode>,
    /// Those the machine offers, from the least power to the most.
    pub modes: Vec<Mode>,
    /// The driver the daemon writes a mode to the CPU through, as it names
    /// it, such as `intel_pstate`; none where it writes none.
    pub cpu_driver: Option<String>,
    /// Why performance is held back, as the daemon names each reason, such
    /// as `lap-detected`; none while it isn't.
    pub degraded: Vec<String>,
    pub holds: Vec<Hold>,
    /// Whether balanced saves more on battery; none from a daemon before
    /// 0.20, which can't.
    pub battery_aware: Option<bool>,
    /// Whether the machine runs on a battery, without which the daemon
    /// has nothing to be aware of.
    pub battery: bool,
}

/// A program holding a mode while it runs, as a game holds performance.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hold {
    /// As the daemon names the mode, which is one tonish knows unless a
    /// later daemon adds one.
    pub profile: String,
    /// The program's own name for itself, such as `com.valvesoftware.Steam`.
    pub app: String,
    pub reason: String,
}

/// None until first read; then what was read, or why nothing could be.
static SERVICE: Mutex<Option<Result<Service, String>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the thread runs: it ends where it cannot reach the bus, and
/// starts again when the widget is next wanted.
static RUNNING: AtomicBool = AtomicBool::new(false);
static CONNECTION: OnceLock<Connection> = OnceLock::new();
static WAITING: Mutex<Waiting> = Mutex::new(Waiting {
    dirty: false,
    wanted: false,
});
static WAKE: Condvar = Condvar::new();
/// Whether the log has said the daemon is missing, which a machine without
/// it would otherwise hear at every read.
static SAID_MISSING: AtomicBool = AtomicBool::new(false);
/// Whether the log has said the bus can't be reached, which every start of
/// the thread would otherwise say again.
static SAID_UNREACHABLE: AtomicBool = AtomicBool::new(false);
/// What the daemon refused of the switches the panel asked for since it
/// opened. The daemon signals nothing then, so that without it a press
/// would seem to do nothing at all.
static REFUSED: Mutex<Refused> = Mutex::new(Refused {
    last: None,
    modes: Vec::new(),
});
/// Whether a switch the panel asked for waits for the daemon's answer,
/// which the panel's knob waits at the mode asked for while it does.
static ASKING: AtomicBool = AtomicBool::new(false);

/// What the thread waits for: a change the daemon signalled, which it reads
/// only while the widget is wanted.
struct Waiting {
    dirty: bool,
    wanted: bool,
}

struct Refused {
    /// Why the last switch was refused, until the next one.
    last: Option<Refusal>,
    /// Each mode refused for a reason that isn't the session's, which the
    /// panel crosses out until it closes.
    modes: Vec<(Mode, Refusal)>,
}

/// Why the daemon refused a switch.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Refusal {
    /// The daemon failed to write the CPU's energy preference with EBUSY,
    /// which intel_pstate and amd-pstate answer to any preference but
    /// performance's while the CPU's governor is performance.
    Busy,
    /// polkit's answer to a session that isn't the active one, which the
    /// active one would not get.
    Session,
    /// In the daemon's own words, without the error's name.
    Other(String),
}

impl Refusal {
    /// In tonish's words where it is one tonish knows, short enough for
    /// the panel's header to say on one line after "Not switched: ".
    pub fn words(&self) -> &str {
        match self {
            Refusal::Busy => "governor is performance",
            Refusal::Session => "session not allowed",
            Refusal::Other(text) => text,
        }
    }
}

pub(super) fn service() -> Option<Result<Service, String>> {
    lock(&SERVICE).clone()
}

/// Why the last switch the panel asked for was refused, until the next.
pub(super) fn refused() -> Option<Refusal> {
    lock(&REFUSED).last.clone()
}

/// The modes refused since the panel opened, for reasons that aren't the
/// session's, each with why.
pub(super) fn refusals() -> Vec<(Mode, Refusal)> {
    lock(&REFUSED).modes.clone()
}

/// The panel closed: the next one opens without them.
pub(super) fn forget_refusals() {
    *lock(&REFUSED) = Refused {
        last: None,
        modes: Vec::new(),
    };
}

pub(super) fn asking() -> bool {
    ASKING.load(Ordering::Relaxed)
}

/// Has the widget show `service` as the daemon's, or why it could not be
/// read, for the tests, whose thread never starts.
#[cfg(test)]
pub(super) fn read_as(service: Result<Service, String>) {
    *lock(&SERVICE) = Some(service);
}

/// Whether the daemon is followed, for the tests, whose thread never
/// starts.
#[cfg(test)]
pub(crate) fn followed() -> bool {
    lock(&WAITING).wanted
}

/// Follows the daemon while `wanted`, as while a bar holds the widget, its
/// panel shows without one, or NZXT devices found follow its mode's preset,
/// from the first time it is. While it isn't, the thread rests; it keeps its
/// connection, whose signals it reads all at once when it is wanted again.
/// A connection that failed is tried again then.
pub(crate) fn follow(wanted: bool) {
    let running = RUNNING.load(Ordering::SeqCst);
    {
        let mut w = lock(&WAITING);
        w.dirty |= wanted && !w.wanted && running;
        w.wanted = wanted;
    }
    WAKE.notify_one();
    if wanted && !RUNNING.swap(true, Ordering::SeqCst) {
        start();
    }
}

fn signalled() {
    lock(&WAITING).dirty = true;
    WAKE.notify_one();
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Tests draw the widget without the machine's daemon. A check at run time
/// rather than another `start` for them, which would leave the rest unused
/// in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("powermode", "following the power mode", || {
        let c = match Connection::system() {
            Ok(c) => c,
            Err(e) => return unreachable(e),
        };
        let _ = CONNECTION.set(c.clone());
        refresh(&c);
        // Where the daemon answered, so that only its own signals count; the
        // newer name where none did, which a daemon started later takes.
        let address = match service() {
            Some(Ok(s)) => s.address,
            _ => ADDRESSES[0],
        };
        let listener = c.clone();
        sync::spawn("powermode signals", "the power mode's changes", move || {
            let rule = MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender(address.name)
                .and_then(|b| b.path(address.path))
                .map(|b| b.build());
            let messages =
                rule.and_then(|rule| MessageIterator::for_match_rule(rule, &listener, Some(64)));
            let messages = match messages {
                Ok(m) => m,
                Err(e) => {
                    warn!("cannot follow the power mode's changes: {e}");
                    return;
                }
            };
            for _ in messages {
                signalled();
            }
        });
        loop {
            let mut w = lock(&WAITING);
            while !(w.dirty && w.wanted) {
                w = wait(&WAKE, w, None);
            }
            w.dirty = false;
            drop(w);
            // A change comes as several signals: one read for them all.
            std::thread::sleep(Duration::from_millis(120));
            lock(&WAITING).dirty = false;
            refresh(&c);
        }
    });
}

/// The bus can't be reached: the thread ends, for the next `follow(true)`
/// to start it again. The shell calls `follow` at every change the NZXT
/// thread tells it of, and each start fails alike: only a new error draws
/// the widget again, since the shell has the NZXT thread look for its
/// devices at every change of the power mode.
pub(super) fn unreachable(e: impl std::fmt::Display) {
    if SAID_UNREACHABLE.swap(true, Ordering::Relaxed) {
        debug!("power mode unavailable, no system bus: {e}");
    } else {
        warn!("power mode unavailable, no system bus: {e}");
    }
    RUNNING.store(false, Ordering::SeqCst);
    let read = Err(format!("cannot reach the system bus: {e}"));
    let mut kept = lock(&SERVICE);
    if kept.as_ref() != Some(&read) {
        *kept = Some(read);
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

fn refresh(c: &Connection) {
    let read = read(c);
    let mut kept = lock(&SERVICE);
    match (&read, kept.as_ref()) {
        (Ok(s), Some(Ok(before))) => {
            if s.active != before.active {
                let mode = s.active.map_or("unknown", Mode::name);
                debug!(mode = %mode, "power mode changed");
            }
        }
        (Ok(s), _) => {
            let mode = s.active.map_or("unknown", Mode::name);
            info!(name = %s.address.name, version = %s.version, mode = %mode, "power mode service found");
        }
        (Err(e), _) if !SAID_MISSING.swap(true, Ordering::Relaxed) => {
            warn!("power mode service missing: {e}");
        }
        (Err(e), _) => debug!("cannot read the power mode: {e}"),
    }
    if kept.as_ref() != Some(&read) {
        *kept = Some(read);
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

/// What `GetAll` answers, by power-profiles-daemon's names. The holds and
/// the battery came in later versions than the rest.
#[derive(Debug, DeserializeDict, Type)]
#[zvariant(
    signature = "a{sv}",
    rename_all = "PascalCase",
    crate = "zbus::zvariant"
)]
struct Properties {
    version: Option<String>,
    active_profile: String,
    profiles: Vec<Profile>,
    performance_degraded: Option<String>,
    active_profile_holds: Option<Vec<HoldProperties>>,
    battery_aware: Option<bool>,
}

#[derive(Debug, DeserializeDict, Type)]
#[zvariant(
    signature = "a{sv}",
    rename_all = "PascalCase",
    crate = "zbus::zvariant"
)]
struct Profile {
    profile: String,
    cpu_driver: Option<String>,
}

#[derive(Debug, DeserializeDict, Type)]
#[zvariant(
    signature = "a{sv}",
    rename_all = "PascalCase",
    crate = "zbus::zvariant"
)]
struct HoldProperties {
    application_id: String,
    profile: String,
    reason: String,
}

fn read(c: &Connection) -> Result<Service, String> {
    let battery = battery(Path::new("/"));
    first_answer(battery, |address| {
        let p = Proxy::new(
            c,
            address.name,
            address.path,
            "org.freedesktop.DBus.Properties",
        )
        .map_err(|e| e.to_string())?;
        let reply = (p.call_method("GetAll", &(address.name,))).map_err(|e| e.to_string())?;
        reply.body().deserialize().map_err(|e| e.to_string())
    })
}

/// The service at the first of [`ADDRESSES`] that `get_all` has an answer
/// from, or else the first one's error, which says the daemon isn't there.
fn first_answer(
    battery: bool,
    mut get_all: impl FnMut(Address) -> Result<Properties, String>,
) -> Result<Service, String> {
    let mut first = None;
    for address in ADDRESSES {
        match get_all(address) {
            Ok(p) => return Ok(service_of(address, p, battery)),
            Err(e) => {
                first.get_or_insert(e);
            }
        }
    }
    Err(first.unwrap_or_default())
}

fn service_of(address: Address, p: Properties, battery: bool) -> Service {
    let holds = (p.active_profile_holds.unwrap_or_default().into_iter())
        .map(|h| Hold {
            profile: h.profile,
            app: h.application_id,
            reason: h.reason,
        })
        .collect();
    // Several reasons come joined by commas, the CPU's before the
    // platform's.
    let degraded = (p.performance_degraded.unwrap_or_default().split(','))
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(str::to_owned)
        .collect();
    Service {
        address,
        version: p.version.unwrap_or_default(),
        active: Mode::from_name(&p.active_profile),
        modes: (p.profiles.iter())
            .filter_map(|m| Mode::from_name(&m.profile))
            .collect(),
        // The same for every mode, from the one CPU driver the daemon
        // chose.
        cpu_driver: (p.profiles.into_iter()).find_map(|m| m.cpu_driver),
        degraded,
        holds,
        battery_aware: p.battery_aware,
        battery,
    }
}

/// Whether the machine under `root`, `/` but in tests, runs on a battery
/// of its own: one the kernel lists among its power supplies, but not a
/// mouse's or a pad's, whose scope is `Device`.
fn battery(root: &Path) -> bool {
    let Ok(supplies) = fs::read_dir(root.join("sys/class/power_supply")) else {
        return false;
    };
    supplies.flatten().any(|supply| {
        let read = |name| fs::read_to_string(supply.path().join(name)).unwrap_or_default();
        read("type").trim() == "Battery" && read("scope").trim() != "Device"
    })
}

// ── Acting ───────────────────────────────────────────────────────────────────

/// Sets `property` of the daemon at `address` to `value`, as polkit allows
/// the active session's user without a password and refuses others.
fn write(c: &Connection, address: Address, property: &str, value: Value) -> zbus::Result<()> {
    let p = Proxy::new(
        c,
        address.name,
        address.path,
        "org.freedesktop.DBus.Properties",
    )?;
    p.call_method("Set", &(address.name, property, value))
        .map(|_| ())
}

/// `f` on a thread with the bus, which the daemon answers once it has
/// written the mode out to the CPU and the platform; what changes comes
/// back as its signals. Returns whether it went, which it doesn't before
/// the thread has reached the bus.
fn act(what: &'static str, f: impl FnOnce(&Connection) + Send + 'static) -> bool {
    let Some(c) = CONNECTION.get().cloned() else {
        return false;
    };
    sync::spawn("powermode act", what, move || f(&c));
    true
}

/// Switches `s` to `mode`, as the panel and the wheel do. With `said`, as
/// from the panel, the panel waits for the daemon's answer, and why the
/// daemon refuses stays for it to say. Read again as soon as the daemon
/// answers, rather than at its signals a moment later, so that the panel
/// follows the press at once.
pub(super) fn set(s: &Service, mode: Mode, said: bool) {
    let address = s.address;
    lock(&REFUSED).last = None;
    // Before the thread starts, which may answer before `act` returns.
    ASKING.store(said, Ordering::Relaxed);
    #[cfg(test)]
    if let Some(answer) = stand_in::switch(mode) {
        return answered(mode, said, answer);
    }
    let went = act("switching the power mode", move |c| {
        let answer = write(c, address, "ActiveProfile", Value::from(mode.name()));
        if answer.is_ok() {
            refresh(c);
        }
        answered(mode, said, answer);
    });
    if !went {
        ASKING.store(false, Ordering::Relaxed);
    }
}

/// Keeps what the daemon's `answer` to a switch to `mode` means for the
/// panel, where `said` has the switch the panel's.
fn answered(mode: Mode, said: bool, answer: zbus::Result<()>) {
    if let Err(e) = answer {
        warn!(mode = %mode.name(), "power mode not set: {e}");
        if said {
            let refusal = refusal(&e);
            let mut refused = lock(&REFUSED);
            if refusal != Refusal::Session {
                refused.modes.push((mode, refusal.clone()));
            }
            refused.last = Some(refusal);
            drop(refused);
            // The governor may have changed since the panel opened, as it
            // does when a game starts.
            super::governor::reread();
        }
    }
    // Drawn again even where nothing the daemon shows changed, so that the
    // panel's knob stops waiting.
    if said {
        ASKING.store(false, Ordering::Relaxed);
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

/// Why the daemon refused a switch, from the error it answered with.
fn refusal(e: &zbus::Error) -> Refusal {
    let zbus::Error::MethodError(name, text, _) = e else {
        return Refusal::Other(e.to_string());
    };
    let text = text.as_deref().unwrap_or_default();
    if text.contains("energy_performance_preference") && text.contains("resource busy") {
        return Refusal::Busy;
    }
    if name.as_str() == "org.freedesktop.DBus.Error.AccessDenied" {
        return Refusal::Session;
    }
    Refusal::Other(if text.is_empty() {
        name.to_string()
    } else {
        text.to_owned()
    })
}

/// Has balanced save more on battery, or not.
pub(super) fn set_battery_aware(s: &Service, on: bool) {
    #[cfg(test)]
    if stand_in::battery_aware(on) {
        return;
    }
    let address = s.address;
    act("following the battery", move |c| {
        if let Err(e) = write(c, address, "BatteryAware", Value::from(on)) {
            warn!(on, "power mode battery switch not set: {e}");
        }
    });
}

/// Switches to the mode `choose` picks from what the daemon has, or says
/// why it picks none, waiting at most `timeout` for the daemon to answer,
/// as a message does to say which mode it set or why it set none. Whether
/// or not a bar holds the widget, and so with a connection of its own where
/// the thread has none.
pub(super) fn switch(
    timeout: Duration,
    choose: impl FnOnce(&Service) -> Result<Mode, String> + Send + 'static,
) -> Result<Mode, String> {
    let (tx, rx) = mpsc::channel();
    sync::spawn("powermode act", "switching the power mode", move || {
        let _ = tx.send(switch_now(choose));
    });
    rx.recv_timeout(timeout)
        .unwrap_or_else(|_| Err("power-profiles-daemon didn't answer".into()))
}

fn switch_now(choose: impl FnOnce(&Service) -> Result<Mode, String>) -> Result<Mode, String> {
    #[cfg(test)]
    if let Some(Ok(s)) = service() {
        let mode = choose(&s)?;
        let answer = stand_in::switch(mode).expect("the stand-in shows a daemon");
        return reply(mode, answer);
    }
    let c = connection()?;
    let s = read(&c).map_err(|e| format!("power-profiles-daemon isn't running: {e}"))?;
    let mode = choose(&s)?;
    reply(
        mode,
        write(&c, s.address, "ActiveProfile", Value::from(mode.name())),
    )
}

/// What a message replies to the daemon's `answer` to a switch to `mode`.
fn reply(mode: Mode, answer: zbus::Result<()>) -> Result<Mode, String> {
    answer.map(|()| mode).map_err(|e| {
        warn!(mode = %mode.name(), "power mode not set: {e}");
        format!("power-profiles-daemon refused: {}", refusal(&e).words())
    })
}

/// The daemon read now, waiting at most `timeout`, for a message while
/// nothing follows it, whose last reading may be long out of date or never
/// taken. The tests get what they had the widget show instead.
pub(super) fn read_now(timeout: Duration) -> Option<Service> {
    if cfg!(test) {
        return service()?.ok();
    }
    let (tx, rx) = mpsc::channel();
    sync::spawn("powermode read", "reading the power mode", move || {
        let _ = tx.send(connection().and_then(|c| read(&c)));
    });
    rx.recv_timeout(timeout).ok()?.ok()
}

/// The thread's connection, or else one of its own for a message, as while
/// nothing follows the daemon. None in the tests, which may never switch
/// the machine's daemon.
fn connection() -> Result<Connection, String> {
    if cfg!(test) {
        return Err("the tests reach no system bus".into());
    }
    match CONNECTION.get() {
        Some(c) => Ok(c.clone()),
        None => Connection::system().map_err(|e| format!("cannot reach the system bus: {e}")),
    }
}

// ── Holding ──────────────────────────────────────────────────────────────────

/// What the bus answers a call to a name that nothing owns and nothing can
/// start, as where the daemon isn't running.
const SERVICE_UNKNOWN: &str = "org.freedesktop.DBus.Error.ServiceUnknown";

fn unknown(e: &zbus::Error) -> bool {
    matches!(e, zbus::Error::MethodError(name, ..) if name.as_str() == SERVICE_UNKNOWN)
}

/// A mode the daemon holds for tonish, on a connection of its own. The
/// daemon ends a hold once its holder leaves the bus, so the hold lasts no
/// longer than the connection, and a tonish that ends or crashes leaves
/// nothing held.
pub(crate) struct Held {
    connection: Connection,
    address: Address,
    /// The daemon's number for the hold, which its release names.
    pub cookie: u32,
}

impl Held {
    /// Lets the hold go, on a thread, as the daemon switches back to the
    /// mode set by hand before it answers, then closes the connection. The
    /// receiver hears once the daemon has answered, for a switch by hand
    /// that has to come after the hold's end: the daemon takes a switch to
    /// the mode held, while it holds it, for no switch at all.
    pub fn release(self) -> mpsc::Receiver<()> {
        let (tx, rx) = mpsc::channel();
        sync::spawn("powermode release", "releasing the power mode", move || {
            let Held {
                connection,
                address,
                cookie,
            } = self;
            let asked = connection.call_method(
                Some(address.name),
                address.path,
                Some(address.name),
                "ReleaseProfile",
                &(cookie,),
            );
            // The connection's end lets go of the hold where this didn't.
            if let Err(e) = asked {
                debug!(cookie, "power mode hold not released: {e}");
            }
            let _ = connection.close();
            let _ = tx.send(());
        });
        rx
    }

    /// Closes the connection, which ends the thread that waits for the
    /// hold's end, for a hold the daemon has already let go.
    pub fn close(self) {
        let _ = self.connection.close();
    }
}

/// Has the daemon hold `mode` for `reason`, as the program `app`, waiting
/// for its answer, which comes once it has switched to the mode. The
/// daemon lets every hold go at a switch by hand (`set_active_profile`
/// releases them all), and tells each holder alone with `ProfileReleased`,
/// for which a thread waits while the connection is open, to run
/// `released` with the hold's cookie.
pub(crate) fn hold(
    mode: Mode,
    reason: &str,
    app: &str,
    released: impl FnOnce(u32) + Send + 'static,
) -> Result<Held, String> {
    if cfg!(test) {
        return Err("the tests reach no system bus".into());
    }
    let c = Connection::system().map_err(|e| format!("cannot reach the system bus: {e}"))?;
    // Followed before the hold is asked for, so that a release straight
    // after it can't slip by. One iterator over every message, with the
    // rule added apart, as `governor.rs` does: an iterator for the rule
    // would remove it as it drops, from a connection closed by then, which
    // zbus warns of.
    let messages = MessageIterator::from(&c);
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .member("ProfileReleased")
        .map(|b| b.build());
    let followed = (rule.map_err(zbus::fdo::Error::from))
        .and_then(|rule| zbus::blocking::fdo::DBusProxy::new(&c)?.add_match_rule(rule));
    followed.map_err(|e| format!("cannot follow power-profiles-daemon: {e}"))?;
    let ask = |address: Address| {
        let reply = c.call_method(
            Some(address.name),
            address.path,
            Some(address.name),
            "HoldProfile",
            &(mode.name(), reason, app),
        )?;
        reply.body().deserialize::<u32>()
    };
    // At the older name only where nothing answers at the newer one, since
    // a daemon that has both refuses alike at either.
    let (address, asked) = match ask(ADDRESSES[0]) {
        Err(e) if unknown(&e) => (ADDRESSES[1], ask(ADDRESSES[1])),
        asked => (ADDRESSES[0], asked),
    };
    let cookie = asked.map_err(|e| match e {
        e if unknown(&e) => "power-profiles-daemon isn't running".to_owned(),
        zbus::Error::MethodError(..) => {
            format!("power-profiles-daemon refused: {}", refusal(&e).words())
        }
        e => e.to_string(),
    })?;
    sync::spawn("powermode hold", "the power mode hold's end", move || {
        let ended = messages.flatten().any(|m| {
            let h = m.header();
            m.message_type() == zbus::message::Type::Signal
                && h.member().is_some_and(|n| n.as_str() == "ProfileReleased")
                && h.path().is_some_and(|p| p.as_str() == address.path)
                && m.body().deserialize::<u32>().is_ok_and(|n| n == cookie)
        });
        if ended {
            released(cookie);
        }
    });
    Ok(Held {
        connection: c,
        address,
        cookie,
    })
}

/// For the tests: every mode offered, balanced active, nothing held back
/// or held, and no battery.
#[cfg(test)]
pub(super) fn sample() -> Service {
    Service {
        address: ADDRESSES[0],
        version: "0.30".into(),
        active: Some(Mode::Balanced),
        modes: Mode::ALL.to_vec(),
        cpu_driver: Some("intel_pstate".into()),
        degraded: Vec::new(),
        holds: Vec::new(),
        battery_aware: Some(true),
        battery: false,
    }
}

/// The daemon the tests switch in place of the machine's, which no test may
/// switch: the one [`read_as`] has the widget show, which takes every
/// switch unless [`refuse`](stand_in::refuse) has it refuse them.
#[cfg(test)]
pub(super) mod stand_in {
    use super::*;

    /// What the daemon answered on this machine while GameMode had the
    /// governor at performance.
    pub(in super::super) const BUSY: &str = "Failed to activate CPU driver 'intel_pstate': \
        Error writing '/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference': \
        Device or resource busy";

    /// The error's name and its text, as the daemon answers a switch with.
    static REFUSING: Mutex<Option<(&'static str, &'static str)>> = Mutex::new(None);

    /// Has the daemon refuse every switch with the error `name` and its
    /// `text`, or take them again.
    pub(in super::super) fn refuse(with: Option<(&'static str, &'static str)>) {
        *lock(&REFUSING) = with;
    }

    /// The answer to a switch to `mode`, which takes it at once rather than
    /// signalling it a moment later; none while the widget shows no daemon.
    pub(in super::super) fn switch(mode: Mode) -> Option<zbus::Result<()>> {
        let mut kept = lock(&SERVICE);
        let Some(Ok(s)) = kept.as_mut() else {
            return None;
        };
        if let Some((name, text)) = *lock(&REFUSING) {
            return Some(Err(method_error(name, text)));
        }
        s.active = Some(mode);
        CHANGED.store(true, Ordering::Relaxed);
        Some(Ok(()))
    }

    /// Takes `BatteryAware` set to `on` at once, as a switch; false while
    /// the widget shows no daemon.
    pub(in super::super) fn battery_aware(on: bool) -> bool {
        let mut kept = lock(&SERVICE);
        let Some(Ok(s)) = kept.as_mut() else {
            return false;
        };
        s.battery_aware = Some(on);
        CHANGED.store(true, Ordering::Relaxed);
        true
    }

    /// The error a call answered with the error `name` and its `text`, as
    /// zbus makes it of the reply.
    pub(in super::super) fn method_error(name: &str, text: &str) -> zbus::Error {
        let call = zbus::Message::method_call("/org/freedesktop/UPower/PowerProfiles", "Set")
            .and_then(|b| b.build(&()))
            .unwrap();
        let reply = zbus::Message::error(&call.header(), name)
            .and_then(|b| b.build(&(text,)))
            .unwrap();
        zbus::Error::from(reply)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use zbus::zvariant::serialized::Context;

    use super::*;
    use crate::testing::Folder;

    /// `fields` as `GetAll` answers them, read as [`read`] reads them.
    fn answered(fields: Vec<(&str, Value)>) -> Properties {
        let dict: Dict = fields.into_iter().collect();
        let ctxt = Context::new_dbus(zbus::zvariant::LE, 0);
        let data = zbus::zvariant::to_bytes(ctxt, &dict).unwrap();
        data.deserialize::<Properties>().unwrap().0
    }

    type Dict<'a> = HashMap<&'a str, Value<'a>>;

    fn profile<'a>(name: &'a str, driver: &'a str) -> Dict<'a> {
        Dict::from([
            ("Profile", Value::from(name)),
            ("CpuDriver", Value::from(driver)),
            ("PlatformDriver", Value::from("platform_profile")),
            ("Driver", Value::from("multiple")),
        ])
    }

    fn hold<'a>(app: &'a str, profile: &'a str, reason: &'a str) -> Dict<'a> {
        Dict::from([
            ("ApplicationId", Value::from(app)),
            ("Profile", Value::from(profile)),
            ("Reason", Value::from(reason)),
        ])
    }

    /// power-profiles-daemon 0.30's answer, which lists the modes from the
    /// least power, with a mode a later daemon might add among them.
    fn latest() -> Properties {
        answered(vec![
            ("Version", Value::from("0.30")),
            ("ActiveProfile", Value::from("performance")),
            (
                "Profiles",
                Value::from(vec![
                    profile("power-saver", "intel_pstate"),
                    profile("balanced", "intel_pstate"),
                    profile("turbo", "intel_pstate"),
                    profile("performance", "intel_pstate"),
                ]),
            ),
            (
                "PerformanceDegraded",
                Value::from("lap-detected, high-operating-temperature"),
            ),
            ("PerformanceInhibited", Value::from("")),
            (
                "ActiveProfileHolds",
                Value::from(vec![hold(
                    "com.valvesoftware.Steam",
                    "performance",
                    "game running",
                )]),
            ),
            ("BatteryAware", Value::from(true)),
            ("Actions", Value::from(vec!["trickle_charge"])),
        ])
    }

    #[test]
    fn the_profiles_and_the_active_one_are_read_from_the_service() {
        let s = service_of(ADDRESSES[0], latest(), true);
        assert_eq!(s.version, "0.30");
        assert_eq!(s.active, Some(Mode::Performance));
        assert_eq!(s.modes, Mode::ALL, "without the mode tonish doesn't know");
        assert_eq!(s.cpu_driver.as_deref(), Some("intel_pstate"));
        assert_eq!(s.degraded, ["lap-detected", "high-operating-temperature"]);
        let steam = Hold {
            profile: "performance".into(),
            app: "com.valvesoftware.Steam".into(),
            reason: "game running".into(),
        };
        assert_eq!(s.holds, [steam]);
        assert_eq!((s.battery_aware, s.battery), (Some(true), true));
        // A daemon before 0.20, without the holds and the battery's switch.
        let old = answered(vec![
            ("ActiveProfile", Value::from("balanced")),
            (
                "Profiles",
                Value::from(vec![profile("balanced", ""), profile("power-saver", "")]),
            ),
        ]);
        let s = service_of(ADDRESSES[1], old, false);
        assert_eq!(s.active, Some(Mode::Balanced));
        assert_eq!(s.modes, [Mode::Balanced, Mode::PowerSaver]);
        assert!(s.degraded.is_empty() && s.holds.is_empty());
        assert_eq!(s.battery_aware, None);
    }

    #[test]
    fn without_the_new_name_the_old_one_is_asked() {
        let mut asked = Vec::new();
        let s = first_answer(false, |address| {
            asked.push(address.name);
            if address == ADDRESSES[0] {
                Err("org.freedesktop.DBus.Error.ServiceUnknown".into())
            } else {
                Ok(latest())
            }
        });
        assert_eq!(asked, [ADDRESSES[0].name, ADDRESSES[1].name]);
        assert_eq!(s.map(|s| s.address), Ok(ADDRESSES[1]));
        let neither = first_answer(false, |address| Err(format!("not at {}", address.name)));
        let first = "not at org.freedesktop.UPower.PowerProfiles";
        assert_eq!(neither, Err(first.into()), "the first name's error");
    }

    /// As the daemon refused a switch on this machine while GameMode had
    /// the governor at performance; polkit's refusal is the session's, and
    /// anything else is in the daemon's words, or its error's name without
    /// any.
    #[test]
    fn a_busy_preference_is_the_governor_s_doing() {
        let failed = "org.freedesktop.DBus.Error.Failed";
        let e = stand_in::method_error(failed, stand_in::BUSY);
        assert_eq!(refusal(&e), Refusal::Busy);
        assert_eq!(refusal(&e).words(), "governor is performance");
        let denied = "org.freedesktop.DBus.Error.AccessDenied";
        let e = stand_in::method_error(denied, "Not authorized");
        assert_eq!(refusal(&e), Refusal::Session);
        let e = stand_in::method_error(failed, "No such profile");
        assert_eq!(refusal(&e), Refusal::Other("No such profile".into()));
        let e = stand_in::method_error(failed, "");
        assert_eq!(refusal(&e), Refusal::Other(failed.into()));
    }

    /// A mouse's or a pad's battery, which the kernel lists among the power
    /// supplies too, is no battery the machine runs on.
    #[test]
    fn only_the_machine_s_own_battery_counts() {
        let root = Folder::new("powermode-battery");
        let supplies = root.path().join("sys/class/power_supply");
        let supply = |name: &str, kind: &str, scope: Option<&str>| {
            let dir = supplies.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("type"), format!("{kind}\n")).unwrap();
            if let Some(scope) = scope {
                fs::write(dir.join("scope"), format!("{scope}\n")).unwrap();
            }
        };
        assert!(!battery(root.path()), "no power supplies at all");
        supply("AC", "Mains", None);
        supply("hidpp_battery_0", "Battery", Some("Device"));
        assert!(!battery(root.path()), "a mouse's");
        supply("BAT0", "Battery", Some("System"));
        assert!(battery(root.path()));
    }
}
