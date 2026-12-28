//! UPower, on the system bus: the battery tonish runs on, as UPower's
//! display device sums its batteries up; the battery behind it, for its
//! health and its charge limit; the other devices UPower knows a battery
//! of, such as a mouse or a headset; and the battery's last day. All but
//! the day come in one round of calls, again after each burst of UPower's
//! signals. The day is read only while the panel, which alone draws it,
//! shows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::Connection;
use zbus::zvariant::{DeserializeDict, OwnedObjectPath, Type};

use crate::bus::{Daemon, Follower};
use crate::sync::{self, lock, wait};

/// Where UPower answers, and the interface each of its devices has.
const NAME: &str = "org.freedesktop.UPower";
const PATH: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
/// The device UPower sums the batteries that power the machine up in.
const DISPLAY: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
/// UPower's `Type` of a battery and of a mains supply, as in
/// `org.freedesktop.UPower.Device.xml`.
const BATTERY: u32 = 2;
const LINE_POWER: u32 = 1;

/// How often the panel's graph reads the last day again while it shows:
/// UPower adds a point to the history at most every half minute, and the
/// graph's columns are half an hour each.
const HISTORY_EVERY: Duration = Duration::from_secs(300);
/// The while the graph spans, in seconds, and the most points it asks
/// UPower for, one for each of its columns.
pub(super) const DAY: u32 = 86_400;
pub(super) const POINTS: u32 = 48;

/// What the battery is doing, by UPower's `State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Unknown,
    Charging,
    Discharging,
    Empty,
    Full,
    /// On the mains but not charging, as while the charge limit holds it.
    PendingCharge,
    PendingDischarge,
}

impl State {
    fn of(n: u32) -> State {
        match n {
            1 => State::Charging,
            2 => State::Discharging,
            3 => State::Empty,
            4 => State::Full,
            5 => State::PendingCharge,
            6 => State::PendingDischarge,
            _ => State::Unknown,
        }
    }

    /// As the panel's row says it.
    pub fn words(self) -> &'static str {
        match self {
            State::Unknown => "Unknown",
            State::Charging => "Charging",
            State::Discharging => "On battery",
            State::Empty => "Empty",
            State::Full => "Fully charged",
            State::PendingCharge => "Not charging",
            State::PendingDischarge => "Waiting to discharge",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Battery {
    /// From 0 to 100.
    pub percentage: f32,
    pub state: State,
    /// Seconds until it is empty and until it is full, 0 where UPower
    /// can't tell, as while it neither charges nor discharges.
    pub to_empty: u64,
    pub to_full: u64,
    /// What it gives or takes, in watts.
    pub rate: f32,
    /// What it holds full, as a share in percent of what it held new; none
    /// where UPower doesn't know.
    pub capacity: Option<f32>,
    /// None where UPower doesn't know, which it says with -1.
    pub cycles: Option<u32>,
    /// None where the firmware can't hold the charge at a limit.
    pub limit: Option<Limit>,
    /// The battery's object, whose history the panel reads, where UPower
    /// keeps one.
    pub history: Option<String>,
    /// The other devices' batteries, by their models.
    pub devices: Vec<Device>,
}

/// Where the firmware stops charging, and starts again, in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Limit {
    pub on: bool,
    pub start: u32,
    pub end: u32,
}

/// A device with a battery of its own, which doesn't power the machine.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    /// UPower's `Type`, such as 5 for a mouse.
    pub kind: u32,
    pub model: String,
    pub percentage: f32,
}

/// Why there is no battery to show.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Missing {
    /// UPower answered, and knows no battery that powers the machine, as
    /// on a desktop.
    NoBattery,
    /// UPower didn't answer, and why.
    Unreachable(String),
}

/// None until first read; then what was read, or why there is nothing.
static BATTERY_READ: Mutex<Option<Result<Battery, Missing>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static FOLLOWER: Follower = Follower::new(Daemon {
    name: "UPower",
    thread: "battery",
    first,
    read: refresh,
    signals,
    unreachable,
});
/// Whether the log has said there is no battery since the thread started,
/// and that UPower can't be reached, which every read would say again.
static SAID_NONE: AtomicBool = AtomicBool::new(false);
static SAID_UNREACHABLE: AtomicBool = AtomicBool::new(false);

pub(super) fn battery() -> Option<Result<Battery, Missing>> {
    lock(&BATTERY_READ).clone()
}

/// Whether the machine runs on its battery, as UPower was last read. Not
/// without a battery, nor where UPower wasn't reached.
pub(crate) fn on_battery() -> bool {
    matches!(&*lock(&BATTERY_READ), Some(Ok(b)) if b.state == State::Discharging)
}

/// Follows UPower while `wanted`, as [`Follower::follow`] does: while a
/// bar holds the widget or a card shows its panel.
pub(crate) fn follow(wanted: bool) {
    FOLLOWER.follow(wanted);
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed) | HISTORY_CHANGED.swap(false, Ordering::Relaxed)
}

/// Every signal of UPower's: its devices' `PropertiesChanged`, and its
/// own `DeviceAdded` and `DeviceRemoved`.
fn signals() -> zbus::Result<MatchRule<'static>> {
    MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(NAME)
        .map(|b| b.build())
}

fn unreachable(why: &str) {
    keep(Err(Missing::Unreachable(why.to_owned())));
}

/// As the thread starts, which may say again that there is no battery.
fn first(c: &Connection) {
    SAID_NONE.store(false, Ordering::Relaxed);
    refresh(c);
}

fn refresh(c: &Connection) {
    let read = read(c).and_then(|(display, devices)| battery_of(&display, &devices));
    match &read {
        Ok(b) => {
            SAID_UNREACHABLE.store(false, Ordering::Relaxed);
            debug!(
                percentage = b.percentage,
                state = ?b.state,
                devices = b.devices.len(),
                "battery read"
            );
        }
        Err(Missing::NoBattery) => {
            if !SAID_NONE.swap(true, Ordering::Relaxed) {
                info!("no battery found");
            }
        }
        Err(Missing::Unreachable(e)) => {
            if !SAID_UNREACHABLE.swap(true, Ordering::Relaxed) {
                warn!(error = %e, "UPower can't be reached");
            }
        }
    }
    keep(read);
}

/// Keeps `read` and has the widget drawn again, where it is new.
fn keep(read: Result<Battery, Missing>) {
    let mut kept = lock(&BATTERY_READ);
    if kept.as_ref() == Some(&read) {
        return;
    }
    let found = history_path(kept.as_ref()) != history_path(Some(&read));
    *kept = Some(read);
    drop(kept);
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
    // A panel opened by a message, with no bar holding the widget, asks for
    // the day before UPower is first read, and the history's thread would
    // otherwise wait a whole `HISTORY_EVERY` with nothing to read. Notified
    // under the lock its thread looks at the battery under, so that it
    // can't miss this between the look and its wait; with `BATTERY_READ`
    // let go first, which that thread takes inside it.
    if found {
        let _wanted = lock(&HISTORY_WANTED);
        HISTORY_WAKE.notify_one();
    }
}

/// The object whose history the panel reads, in what was read.
fn history_path(read: Option<&Result<Battery, Missing>>) -> Option<&str> {
    read?.as_ref().ok()?.history.as_deref()
}

/// What `GetAll` answers of a device, by UPower's names. A device has
/// only those of its kind: a mouse has no charge limit, and the display
/// device no model.
#[derive(Debug, Default, DeserializeDict, Type)]
#[zvariant(
    signature = "a{sv}",
    rename_all = "PascalCase",
    crate = "zbus::zvariant"
)]
pub(super) struct Properties {
    #[zvariant(rename = "Type")]
    pub kind: Option<u32>,
    pub is_present: Option<bool>,
    pub power_supply: Option<bool>,
    pub model: Option<String>,
    pub percentage: Option<f64>,
    pub state: Option<u32>,
    pub time_to_empty: Option<i64>,
    pub time_to_full: Option<i64>,
    pub energy_rate: Option<f64>,
    pub capacity: Option<f64>,
    pub charge_cycles: Option<i32>,
    pub charge_threshold_supported: Option<bool>,
    pub charge_threshold_enabled: Option<bool>,
    pub charge_start_threshold: Option<u32>,
    pub charge_end_threshold: Option<u32>,
    pub has_history: Option<bool>,
}

/// The display device's properties, and each other device's with its
/// object, in one round of calls.
fn read(c: &Connection) -> Result<(Properties, Vec<(String, Properties)>), Missing> {
    let unreachable = |e: zbus::Error| Missing::Unreachable(e.to_string());
    let display = get_all(c, DISPLAY).map_err(unreachable)?;
    let reply = c
        .call_method(Some(NAME), PATH, Some(NAME), "EnumerateDevices", &())
        .map_err(unreachable)?;
    let paths: Vec<OwnedObjectPath> = reply.body().deserialize().map_err(unreachable)?;
    let mut devices = Vec::new();
    for path in paths {
        // A device gone between the two calls is gone, not an error.
        if let Ok(p) = get_all(c, path.as_str()) {
            devices.push((path.as_str().to_owned(), p));
        }
    }
    Ok((display, devices))
}

fn get_all(c: &Connection, path: &str) -> zbus::Result<Properties> {
    let reply = c.call_method(
        Some(NAME),
        path,
        Some("org.freedesktop.DBus.Properties"),
        "GetAll",
        &(DEVICE,),
    )?;
    reply.body().deserialize()
}

/// The battery from what UPower answered: `display`, its display
/// device, which sums up the batteries that power the machine, and
/// `devices`, each by its object: the first battery among those that
/// power the machine, for its health and its limit, and the rest that
/// don't, such as a mouse, for the panel's list.
pub(super) fn battery_of(
    display: &Properties,
    devices: &[(String, Properties)],
) -> Result<Battery, Missing> {
    if display.kind != Some(BATTERY) || display.is_present != Some(true) {
        return Err(Missing::NoBattery);
    }
    let own =
        (devices.iter()).find(|(_, p)| p.kind == Some(BATTERY) && p.power_supply == Some(true));
    let own = own.map(|(path, p)| (path.as_str(), p));
    let seconds = |t: Option<i64>| t.unwrap_or(0).max(0) as u64;
    let limit = own.and_then(|(_, p)| {
        (p.charge_threshold_supported == Some(true)).then(|| Limit {
            on: p.charge_threshold_enabled.unwrap_or(false),
            start: p.charge_start_threshold.unwrap_or(0),
            end: p.charge_end_threshold.unwrap_or(100),
        })
    });
    let others = (devices.iter())
        .map(|(_, p)| p)
        .filter(|p| p.power_supply == Some(false) && p.is_present != Some(false))
        .filter(|p| !matches!(p.kind, None | Some(0 | LINE_POWER)))
        .map(|p| Device {
            kind: p.kind.unwrap_or(0),
            model: p.model.clone().unwrap_or_default(),
            percentage: p.percentage.unwrap_or(0.0) as f32,
        });
    Ok(Battery {
        percentage: display.percentage.unwrap_or(0.0).clamp(0.0, 100.0) as f32,
        state: State::of(display.state.unwrap_or(0)),
        to_empty: seconds(display.time_to_empty),
        to_full: seconds(display.time_to_full),
        rate: display.energy_rate.unwrap_or(0.0) as f32,
        capacity: own
            .and_then(|(_, p)| p.capacity)
            .filter(|c| *c > 0.0)
            .map(|c| c as f32),
        cycles: own
            .and_then(|(_, p)| p.charge_cycles)
            .and_then(|n| u32::try_from(n).ok()),
        limit,
        history: own
            .filter(|(_, p)| p.has_history == Some(true))
            .map(|(path, _)| path.to_owned()),
        devices: others.collect(),
    })
}

// ── The last day ─────────────────────────────────────────────────────────────

/// The battery's level over the last day, as UPower kept it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct History {
    /// When, in seconds since the epoch, and the level then, from 0 to
    /// 100, the oldest first.
    pub points: Vec<(u32, f32)>,
}

static HISTORY: Mutex<Option<History>> = Mutex::new(None);
static HISTORY_CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the panel wants the day, and whether its thread has started,
/// which waits for it while it doesn't.
static HISTORY_WANTED: Mutex<(bool, bool)> = Mutex::new((false, false));
static HISTORY_WAKE: Condvar = Condvar::new();

pub(super) fn history() -> Option<History> {
    lock(&HISTORY).clone()
}

/// Reads the last day while `wanted`, as while the panel shows: at once,
/// then every [`HISTORY_EVERY`], on a thread of its own, started the
/// first time it is wanted, which rests while it isn't.
pub(crate) fn follow_history(wanted: bool) {
    let start = {
        let mut w = lock(&HISTORY_WANTED);
        w.0 = wanted;
        let start = wanted && !w.1;
        w.1 |= start;
        start
    };
    HISTORY_WAKE.notify_one();
    if start && !cfg!(test) {
        sync::spawn("battery history", "the battery's last day", read_history);
    }
}

fn read_history() {
    loop {
        let mut w = lock(&HISTORY_WANTED);
        while !w.0 {
            w = wait(&HISTORY_WAKE, w, None);
        }
        drop(w);
        let path = history_path(battery().as_ref()).map(str::to_owned);
        if let (Some(path), Some(c)) = (&path, FOLLOWER.connection()) {
            match day(&c, path) {
                Ok(h) => {
                    let mut kept = lock(&HISTORY);
                    if kept.as_ref() != Some(&h) {
                        *kept = Some(h);
                        HISTORY_CHANGED.store(true, Ordering::Relaxed);
                        engine::nudge();
                    }
                }
                Err(e) => debug!("cannot read the battery's history: {e}"),
            }
        }
        // Until it is due again, or no longer wanted, which waits above,
        // or the battery to read is found, as `keep` tells.
        let w = lock(&HISTORY_WANTED);
        let same = history_path(battery().as_ref()) == path.as_deref();
        if w.0 && same {
            drop(wait(&HISTORY_WAKE, w, Some(HISTORY_EVERY)));
        }
    }
}

/// `GetHistory` of the charge over [`DAY`] at the battery's `path`.
fn day(c: &Connection, path: &str) -> zbus::Result<History> {
    let reply = c.call_method(
        Some(NAME),
        path,
        Some(DEVICE),
        "GetHistory",
        &("charge", DAY, POINTS),
    )?;
    let points: Vec<(u32, f64, u32)> = reply.body().deserialize()?;
    Ok(history_of(points))
}

/// The points UPower answered, as `(time, value, state)`, in time order:
/// UPower answers them newest first.
pub(super) fn history_of(points: Vec<(u32, f64, u32)>) -> History {
    let mut points: Vec<(u32, f32)> = (points.into_iter())
        .map(|(at, value, _)| (at, value.clamp(0.0, 100.0) as f32))
        .collect();
    points.sort_by_key(|&(at, _)| at);
    History { points }
}

/// Has the widget show `read` as UPower's, or nothing read yet, for the
/// tests, whose thread never starts.
#[cfg(test)]
pub(super) fn read_as(read: Option<Result<Battery, Missing>>) {
    *lock(&BATTERY_READ) = read;
}

/// A laptop's battery on its own, at 79 % and 3 h 42 min from empty,
/// with no history, limit or other devices, for the tests.
#[cfg(test)]
pub(super) fn sample() -> Battery {
    Battery {
        percentage: 79.0,
        state: State::Discharging,
        to_empty: 3 * 3600 + 42 * 60,
        to_full: 0,
        rate: 9.5,
        capacity: None,
        cycles: None,
        limit: None,
        history: None,
        devices: Vec::new(),
    }
}

/// Has the panel show `history` as the battery's last day, for the tests.
#[cfg(test)]
pub(super) fn history_as(history: History) {
    *lock(&HISTORY) = Some(history);
}

/// Whether the panel wants the last day, for the tests, whose history
/// thread never starts.
#[cfg(test)]
pub(crate) fn history_wanted() -> bool {
    lock(&HISTORY_WANTED).0
}
