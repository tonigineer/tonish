//! BlueZ, on the system bus: the adapter, whether it is on and looking for
//! devices, and every device it knows, paired or in reach, with its kind
//! and its battery. All of it comes in one call, and again after BlueZ
//! signals a change.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::bus::{Daemon, Follower};
use crate::sync::{self, lock};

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
static FOLLOWER: Follower = Follower::new(Daemon {
    name: "BlueZ",
    thread: "bluetooth",
    first: found,
    read: refresh,
    signals,
    unreachable,
});

pub(super) fn bt() -> Option<Result<Bt, String>> {
    lock(&BT).clone()
}

/// Has the widget show `bt` as BlueZ's, or why it could not be read, for
/// the tests, whose thread never starts.
#[cfg(test)]
pub(super) fn read_as(bt: Result<Bt, String>) {
    *lock(&BT) = Some(bt);
}

/// Follows BlueZ while a bar holds the widget or a card shows its panel,
/// as [`Follower::follow`] does.
pub(crate) fn follow(wanted: bool) {
    FOLLOWER.follow(wanted);
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

fn signals() -> zbus::Result<MatchRule<'static>> {
    MatchRule::builder().sender(BLUEZ).map(|b| b.build())
}

fn unreachable(why: &str) {
    *lock(&BT) = Some(Err(why.to_owned()));
}

/// Once a start of the thread, rather than at every read after one that
/// failed, which bluetoothd's restarts would bring.
fn found(c: &Connection) {
    refresh(c);
    if lock(&BT).as_ref().is_some_and(Result::is_ok) {
        info!("bluetooth found");
    }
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
    let was = match &*lock(&BT) {
        Some(Ok(bt)) => bt.adapter.as_ref().map(|a| a.path.clone()),
        _ => None,
    };
    Ok(bt_of(&objects, was.as_deref()))
}

/// The adapter and the devices among the `objects` BlueZ keeps, which come
/// in another order at every reading. Of several adapters, one that is on
/// shows before one that is off, and then the one at `was`, which showed
/// last: with every one off, the switch turns on the one it turned off.
fn bt_of(objects: &Objects, was: Option<&str>) -> Bt {
    let mut adapters = Vec::new();
    let mut devices = Vec::new();
    for (path, interfaces) in objects {
        if let Some(a) = interfaces.get(ADAPTER) {
            adapters.push(Adapter {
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
    let adapter = (adapters.into_iter())
        .min_by_key(|a| (!a.powered, Some(a.path.as_str()) != was, a.path.clone()));
    devices.sort_by_cached_key(|d| {
        let name = d.name.to_lowercase();
        (!d.paired, !d.connected, name, d.path.clone())
    });
    Bt { adapter, devices }
}

// ── Acting ───────────────────────────────────────────────────────────────────

/// `f` on a thread with the bus, as BlueZ answers once it is done, which
/// connecting a device takes seconds for; what changes comes back as its
/// signals.
fn act(what: &'static str, f: impl FnOnce(&Connection) -> zbus::Result<()> + Send + 'static) {
    let Some(c) = FOLLOWER.connection() else {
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

/// For the tests: an adapter that is on, a pad and headphones paired, one
/// of them connected, and a keyboard in reach.
#[cfg(test)]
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

    fn properties(of: Vec<(&str, Value<'static>)>) -> Properties {
        (of.into_iter())
            .map(|(k, v)| (k.to_owned(), OwnedValue::try_from(v).unwrap()))
            .collect()
    }

    /// An object of BlueZ's at `path` with `of` on `interface`.
    fn object(
        path: &str,
        interface: &str,
        of: Vec<(&str, Value<'static>)>,
    ) -> (OwnedObjectPath, HashMap<String, Properties>) {
        let path = OwnedObjectPath::try_from(path).unwrap();
        (path, HashMap::from([(interface.into(), properties(of))]))
    }

    fn adapter(path: &str, powered: bool) -> (OwnedObjectPath, HashMap<String, Properties>) {
        object(path, ADAPTER, vec![("Powered", powered.into())])
    }

    /// The path of the adapter shown of those in `on`, each with whether it
    /// is on, in every one of many readings, whose maps each have an order
    /// of their own.
    fn shown(on: &[(&str, bool)]) -> String {
        let read = || {
            let objects = on.iter().map(|&(path, on)| adapter(path, on)).collect();
            bt_of(&objects, None).adapter.unwrap().path
        };
        let first = read();
        assert!(
            (0..50).all(|_| read() == first),
            "another at another reading"
        );
        first
    }

    /// As with a stick beside the one built in.
    #[test]
    fn of_two_adapters_the_same_one_shows_at_every_reading() {
        let both = [("/org/bluez/hci0", true), ("/org/bluez/hci1", true)];
        assert_eq!(shown(&both), "/org/bluez/hci0");
    }

    /// As with the one built in turned off for the stick.
    #[test]
    fn of_two_adapters_the_one_that_is_on_shows() {
        let second = [("/org/bluez/hci0", false), ("/org/bluez/hci1", true)];
        assert_eq!(shown(&second), "/org/bluez/hci1");
    }

    #[test]
    fn an_adapter_turned_off_still_shows_beside_another_that_is_off() {
        let both = ["/org/bluez/hci0", "/org/bluez/hci1"];
        let objects = both.iter().map(|path| adapter(path, false)).collect();
        for was in both {
            let shown = bt_of(&objects, Some(was)).adapter.unwrap();
            assert_eq!(shown.path, was);
        }
    }

    #[test]
    fn devices_of_one_name_keep_their_places() {
        let pads: Vec<String> = (1..=4)
            .map(|i| format!("/org/bluez/hci0/dev_00_00_00_00_00_0{i}"))
            .collect();
        for _ in 0..50 {
            let objects = (pads.iter())
                .map(|path| {
                    let name = || Value::from("Wireless Controller");
                    let of = vec![("Name", name()), ("Alias", name()), ("Paired", true.into())];
                    object(path, DEVICE, of)
                })
                .collect();
            let read: Vec<String> = bt_of(&objects, None)
                .devices
                .into_iter()
                .map(|d| d.path)
                .collect();
            assert_eq!(read, pads);
        }
    }
}
