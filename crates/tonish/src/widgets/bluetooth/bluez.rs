//! BlueZ, on the system bus: the adapter, whether it is on and looking for
//! devices, and every device it knows, paired or in reach, with its kind
//! and its battery. All of it comes in one call, and again after BlueZ
//! signals a change.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::sync::{self, lock, wait};

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Adapter {
    pub path: String,
    pub name: String,
    pub powered: bool,
    pub discovering: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    pub path: String,
    pub name: String,
    /// The icon's name BlueZ gives its kind, such as input-gaming.
    pub icon: String,
    pub paired: bool,
    pub connected: bool,
    /// From 0 to 100, where it tells.
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Bt {
    pub adapter: Option<Adapter>,
    /// The paired ones first, the connected among them first, then those
    /// in reach, each by name.
    pub devices: Vec<Device>,
}

impl Bt {
    pub fn powered(&self) -> bool {
        self.adapter.as_ref().is_some_and(|a| a.powered)
    }

    pub fn connected(&self) -> impl Iterator<Item = &Device> {
        self.devices.iter().filter(|d| d.connected)
    }
}

/// None until first read; then what was read, or why nothing could be.
static BT: Mutex<Option<Result<Bt, String>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the thread runs: it ends where it cannot reach the bus, and
/// starts again when a bar next takes the widget.
static RUNNING: AtomicBool = AtomicBool::new(false);
static CONNECTION: OnceLock<Connection> = OnceLock::new();
static WAITING: Mutex<Waiting> = Mutex::new(Waiting {
    dirty: false,
    wanted: false,
});
static WAKE: Condvar = Condvar::new();

/// What the thread waits for: a change BlueZ signalled, which it reads
/// only while a bar holds the widget.
struct Waiting {
    dirty: bool,
    wanted: bool,
}

pub(super) fn bt() -> Option<Result<Bt, String>> {
    lock(&BT).clone()
}

/// Has the widget show `bt` as BlueZ's, or why it could not be read, for
/// the tests, whose thread never starts.
#[cfg(test)]
pub(super) fn read_as(bt: Result<Bt, String>) {
    *lock(&BT) = Some(bt);
}

/// Follows BlueZ while a bar holds the widget, from the first time one
/// does. While none does, the thread rests; it keeps its connection, whose
/// signals it reads all at once when a bar takes the widget again. A
/// connection that failed is tried again then.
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

/// Whether a bar holds the widget, without which what was read is stale.
pub(super) fn followed() -> bool {
    lock(&WAITING).wanted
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

/// Tests draw the widget without the machine's BlueZ. A check at run time
/// rather than another `start` for them, which would leave the rest unused
/// in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("bluetooth", "following Bluetooth", || {
        let c = match Connection::system() {
            Ok(c) => c,
            Err(e) => return unreachable(e),
        };
        let _ = CONNECTION.set(c.clone());
        refresh(&c);
        if lock(&BT).as_ref().is_some_and(Result::is_ok) {
            info!("bluetooth found");
        }
        let listener = c.clone();
        sync::spawn("bluetooth signals", "Bluetooth's changes", move || {
            let Ok(rule) = MatchRule::builder().sender(BLUEZ).map(|b| b.build()) else {
                return;
            };
            let Ok(messages) = MessageIterator::for_match_rule(rule, &listener, Some(64)) else {
                return;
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
/// to start it again.
fn unreachable(e: impl std::fmt::Display) {
    *lock(&BT) = Some(Err(format!("cannot reach the system bus: {e}")));
    RUNNING.store(false, Ordering::SeqCst);
}

fn refresh(c: &Connection) {
    let read = read(c);
    if let Err(e) = &read {
        debug!("cannot read Bluetooth: {e}");
    }
    let mut kept = lock(&BT);
    if kept.as_ref() != Some(&read) {
        *kept = Some(read);
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

type Properties = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

fn get<T: TryFrom<OwnedValue>>(p: &Properties, key: &str) -> Option<T> {
    T::try_from(p.get(key)?.try_clone().ok()?).ok()
}

fn read(c: &Connection) -> Result<Bt, String> {
    let manager = Proxy::new(c, BLUEZ, "/", "org.freedesktop.DBus.ObjectManager")
        .map_err(|e| e.to_string())?;
    let reply = manager
        .call_method("GetManagedObjects", &())
        .map_err(|e| format!("no BlueZ: {e}"))?;
    let objects: Objects = reply.body().deserialize().map_err(|e| e.to_string())?;
    let mut adapter = None;
    let mut devices = Vec::new();
    for (path, interfaces) in &objects {
        if let Some(a) = interfaces.get(ADAPTER) {
            adapter = Some(Adapter {
                path: path.to_string(),
                name: get::<String>(a, "Alias")
                    .or_else(|| get(a, "Name"))
                    .unwrap_or_default(),
                powered: get(a, "Powered").unwrap_or(false),
                discovering: get(a, "Discovering").unwrap_or(false),
            });
        }
        if let Some(d) = interfaces.get(DEVICE) {
            let name: String = get(d, "Alias")
                .or_else(|| get(d, "Name"))
                .unwrap_or_default();
            let paired: bool = get(d, "Paired").unwrap_or(false);
            // One in reach that gives no name is mostly a beacon, which no
            // one pairs.
            if !paired && (name.is_empty() || get::<String>(d, "Name").is_none()) {
                continue;
            }
            devices.push(Device {
                path: path.to_string(),
                name,
                icon: get(d, "Icon").unwrap_or_default(),
                paired,
                connected: get(d, "Connected").unwrap_or(false),
                battery: interfaces.get(BATTERY).and_then(|b| get(b, "Percentage")),
            });
        }
    }
    devices.sort_by(|a, b| {
        (!a.paired, !a.connected, a.name.to_lowercase()).cmp(&(
            !b.paired,
            !b.connected,
            b.name.to_lowercase(),
        ))
    });
    Ok(Bt { adapter, devices })
}

// ── Acting ───────────────────────────────────────────────────────────────────

/// `f` on a thread with the bus, as BlueZ answers once it is done, which
/// connecting a device takes seconds for; what changes comes back as its
/// signals.
fn act(what: &'static str, f: impl FnOnce(&Connection) -> zbus::Result<()> + Send + 'static) {
    let Some(c) = CONNECTION.get().cloned() else {
        return;
    };
    sync::spawn("bluetooth act", what, move || {
        if let Err(e) = f(&c) {
            warn!(what, "BlueZ refused: {e}");
        }
    });
}

pub(super) fn power(path: &str, on: bool) {
    let path = path.to_owned();
    act("turning Bluetooth on or off", move |c| {
        let p = Proxy::new(c, BLUEZ, path, "org.freedesktop.DBus.Properties")?;
        p.call_method("Set", &(ADAPTER, "Powered", Value::Bool(on)))
            .map(|_| ())
    });
}

/// Looks for devices in reach, or stops.
pub(super) fn discover(path: &str, on: bool) {
    let path = path.to_owned();
    act("looking for Bluetooth devices", move |c| {
        let p = Proxy::new(c, BLUEZ, path, ADAPTER)?;
        let method = if on {
            "StartDiscovery"
        } else {
            "StopDiscovery"
        };
        p.call_method(method, &()).map(|_| ())
    });
}

/// Connects a paired device, or disconnects a connected one; pairs one in
/// reach first, and trusts it, so that it connects by itself from then on.
pub(super) fn toggle(d: &Device) {
    let (path, paired, connected) = (d.path.clone(), d.paired, d.connected);
    act("connecting a Bluetooth device", move |c| {
        let device = Proxy::new(c, BLUEZ, path.clone(), DEVICE)?;
        if connected {
            return device.call_method("Disconnect", &()).map(|_| ());
        }
        if !paired {
            device.call_method("Pair", &())?;
            let props = Proxy::new(c, BLUEZ, path, "org.freedesktop.DBus.Properties")?;
            props.call_method("Set", &(DEVICE, "Trusted", Value::Bool(true)))?;
        }
        device.call_method("Connect", &()).map(|_| ())
    });
}

/// For the settings' pictures of the widget: an adapter that is on, a pad
/// and headphones paired, one of them connected, and a keyboard in reach.
pub(super) fn sample() -> Bt {
    let device = |name: &str, icon: &str, paired, connected, battery| Device {
        path: String::new(),
        name: name.into(),
        icon: icon.into(),
        paired,
        connected,
        battery,
    };
    Bt {
        adapter: Some(Adapter {
            path: String::new(),
            name: "Computer".into(),
            powered: true,
            discovering: false,
        }),
        devices: vec![
            device("Headphones", "audio-headphones", true, true, Some(80)),
            device("Wireless Controller", "input-gaming", true, false, None),
            device("Keyboard", "input-keyboard", false, false, None),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> bool {
        RUNNING.load(Ordering::SeqCst)
    }

    #[test]
    fn bluetooth_retries_its_connection_when_wanted_again() {
        follow(true);
        assert!(running());
        unreachable("no bus");
        assert!(matches!(bt(), Some(Err(_))));
        assert!(!running());
        follow(false);
        assert!(!running(), "not while no bar holds it");
        follow(true);
        assert!(running(), "started again");
    }

    #[test]
    fn bluetooth_reads_again_when_wanted_again() {
        follow(true);
        follow(false);
        assert!(!lock(&WAITING).dirty);
        follow(true);
        assert!(lock(&WAITING).dirty, "for what changed while it rested");
    }
}
