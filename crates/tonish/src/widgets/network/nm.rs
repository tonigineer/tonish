//! NetworkManager, through nmcli: the wired, wireless and VPN devices with
//! their connections and addresses, the Wi-Fi radio and the networks in
//! reach. `nmcli monitor` prints a line at every change, after which all of
//! it is read again, as the sound follows `pactl subscribe`. The Wi-Fi
//! signal in dBm, which NetworkManager gives only as a percentage, comes
//! from the kernel instead, on a timer, since no change is told of it.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, Once};
use std::time::Duration;

use tracing::{debug, info, warn};

use crate::children::{self, Follower};
use crate::config::NetworkSettings;
use crate::sync::{self, lock, wait};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Wired,
    Wifi,
    Vpn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Connected,
    Connecting,
    Disconnected,
    /// Unplugged, or its radio off.
    Unavailable,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    /// Its interface's name, such as eno2, by which nmcli acts on it.
    pub name: String,
    pub kind: Kind,
    pub state: State,
    /// The connection's name, such as "Wired connection 1", or empty.
    pub connection: String,
    pub address: String,
    /// A wired card's speed, in Mb/s.
    pub speed: Option<u32>,
}

/// A wireless network in reach.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Network {
    pub ssid: String,
    /// From 0 to 100.
    pub signal: u8,
    pub secured: bool,
    pub in_use: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Net {
    pub devices: Vec<Device>,
    pub radio: bool,
    pub networks: Vec<Network>,
    /// The networks NetworkManager keeps a connection for, by their SSIDs,
    /// which join with the password it keeps.
    pub known: Vec<String>,
    /// The interface the internet's traffic goes out of, which a VPN's is
    /// only while it carries it, as a mesh such as Tailscale's does not.
    pub route: String,
    /// The signal of the Wi-Fi card in use, in dBm, while the bar shows it
    /// and the kernel tells it.
    pub dbm: Option<i32>,
}

impl Net {
    /// The connection the bar shows: a wired or wireless one that is up,
    /// the wired first.
    pub fn primary(&self) -> Option<&Device> {
        let up =
            |k: Kind| (self.devices.iter()).find(|d| d.kind == k && d.state == State::Connected);
        up(Kind::Wired).or_else(|| up(Kind::Wifi))
    }

    /// The VPN the internet's traffic goes through, while one does.
    pub fn vpn(&self) -> Option<&Device> {
        (self.devices.iter())
            .find(|d| d.kind == Kind::Vpn && d.state == State::Connected && d.name == self.route)
    }

    pub fn has_wifi(&self) -> bool {
        self.devices.iter().any(|d| d.kind == Kind::Wifi)
    }

    /// The Wi-Fi card a new network is joined with.
    pub fn wifi(&self) -> Option<&Device> {
        self.devices.iter().find(|d| d.kind == Kind::Wifi)
    }

    /// Whether joining `n` takes a password tonish asks for: it is secured,
    /// and NetworkManager keeps none for it.
    pub fn asks(&self, n: &Network) -> bool {
        n.secured && !n.in_use && !self.known.contains(&n.ssid)
    }

    /// The signal of the network in use, where a wireless one is.
    pub fn signal(&self) -> Option<u8> {
        self.networks.iter().find(|n| n.in_use).map(|n| n.signal)
    }

    /// The Wi-Fi card that is the connection the bar shows, where one is.
    pub fn wifi_in_use(&self) -> Option<&Device> {
        self.primary().filter(|d| d.kind == Kind::Wifi)
    }
}

/// None until first read; then what was read, or why nothing could be.
static NET: Mutex<Option<Result<Net, String>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
/// Set by `nmcli monitor` at a change, for the reader to read again.
static DIRTY: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();
static FOLLOWER: Follower = Follower::new();
/// Whether the bar shows the Wi-Fi signal in dBm, which the reader then
/// takes from the kernel every [`SIGNAL_EVERY`] while on Wi-Fi.
static SIGNAL: AtomicBool = AtomicBool::new(false);
/// A signal drifts, and reading it more often would show its noise as
/// change.
const SIGNAL_EVERY: Duration = Duration::from_secs(5);
/// What the kernel knows of each wireless card, the signal among it: one
/// read of a small file, with no program started. nl80211 would tell it
/// too, but through a netlink crate tonish would take for this one figure,
/// and so would `iw`, which few machines have.
const WIRELESS: &str = "/proc/net/wireless";

pub(super) fn net() -> Option<Result<Net, String>> {
    lock(&NET).clone()
}

/// Follows the network as `settings` say, the settings of a bar that holds
/// the widget or of the monitor a card shows its panel on, from the first
/// time either does. While neither does, `nmcli monitor` stops and both
/// threads rest; once either does again, it is read again for what changed
/// meanwhile, as it is for the signal once the bar shows it.
pub(crate) fn follow(settings: Option<&NetworkSettings>) {
    let signal = settings.is_some_and(|s| s.signal);
    let shown = SIGNAL.swap(signal, Ordering::Relaxed) != signal && signal;
    if FOLLOWER.want(settings.is_some()) || shown {
        if START.is_completed() {
            ask();
        }
        START.call_once(start);
    }
}

fn ask() {
    *lock(&DIRTY) = true;
    WAKE.notify_one();
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Has the shell draw the widget again, as after a key the panel took.
pub(super) fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// Tests draw the widget without the machine's NetworkManager. A check at
/// run time rather than another `start` for them, which would leave the
/// rest unused in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("network", "following the network", || {
        refresh();
        if lock(&NET).as_ref().is_some_and(Result::is_ok) {
            info!("network found");
        }
        loop {
            let mut dirty = lock(&DIRTY);
            while !*dirty {
                let every = signal_followed().then_some(SIGNAL_EVERY);
                dirty = wait(&WAKE, dirty, every);
                if !*dirty && every.is_some() {
                    drop(dirty);
                    resignal();
                    dirty = lock(&DIRTY);
                }
            }
            *dirty = false;
            drop(dirty);
            // A change comes as several lines: one read for them all.
            std::thread::sleep(Duration::from_millis(150));
            *lock(&DIRTY) = false;
            refresh();
        }
    });
    sync::spawn("network monitor", "the network's changes", || {
        loop {
            FOLLOWER.wait();
            let mut monitor = Command::new("nmcli");
            monitor.arg("monitor").stderr(Stdio::null());
            let _ = FOLLOWER.run(&mut monitor, |_| ask());
            // nmcli ended, as when NetworkManager restarts: start again
            // soon.
            if FOLLOWER.wanted() {
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    });
}

/// Whether the reader takes the signal on a timer: the bar shows it, the
/// widget is wanted, and Wi-Fi is the connection in use.
fn signal_followed() -> bool {
    SIGNAL.load(Ordering::Relaxed)
        && FOLLOWER.wanted()
        && (lock(&NET).as_ref())
            .is_some_and(|n| n.as_ref().is_ok_and(|n| n.wifi_in_use().is_some()))
}

/// Takes the signal of the Wi-Fi card in use from the kernel again, and has
/// the widget drawn again where it changed.
fn resignal() {
    let device = lock(&NET)
        .as_ref()
        .and_then(|n| n.as_ref().ok())
        .and_then(Net::wifi_in_use)
        .map(|d| d.name.clone());
    let Some(device) = device else {
        return;
    };
    // Read outside the lock, which every draw takes.
    let dbm = dbm(&device);
    let mut kept = lock(&NET);
    // NetworkManager may have been read again meanwhile, off this card.
    let Some(Ok(n)) = kept
        .as_mut()
        .filter(|n| (n.as_ref().ok().and_then(Net::wifi_in_use)).is_some_and(|d| d.name == device))
    else {
        return;
    };
    if n.dbm != dbm {
        n.dbm = dbm;
        drop(kept);
        debug!(dbm = ?dbm, "wi-fi signal");
        tell();
    }
}

/// The signal of Wi-Fi card `device` in dBm, as the kernel last heard it,
/// where it tells it.
fn dbm(device: &str) -> Option<i32> {
    wireless_dbm(&std::fs::read_to_string(WIRELESS).ok()?, device)
}

/// The signal of Wi-Fi card `device` in dBm, from `text` as
/// `/proc/net/wireless` has it, for a card that is associated to a network
/// and whose driver gives its signal in dBm.
///
/// The kernel prints a line for each card: its name and status, then its
/// link's quality, level and noise, each with a mark after it
/// (`net/wireless/wext-proc.c`). The mark after the level is a dot only
/// where the level was heard, which it never is for a card that is not
/// associated (`cfg80211_wireless_stats`). The level comes out below 0
/// only where it is in dBm, which it is printed less 256 for: a driver
/// that gives its signal in units of its own prints it from 0 up.
pub(super) fn wireless_dbm(text: &str, device: &str) -> Option<i32> {
    // Two lines of headings, then one a card.
    let fields = (text.lines().skip(2))
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.trim() == device)?
        .1;
    let level = fields.split_whitespace().nth(2)?;
    let dbm: i32 = level.strip_suffix('.')?.parse().ok()?;
    (dbm < 0).then_some(dbm)
}

fn refresh() {
    let read = read();
    if let Err(e) = &read {
        debug!("cannot read the network: {e}");
    }
    let mut kept = lock(&NET);
    if kept.as_ref() != Some(&read) {
        *kept = Some(read);
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

fn nmcli(args: &[&str]) -> Result<String, String> {
    let out = children::output(Command::new("nmcli").args(args))
        .map_err(|e| format!("cannot run nmcli: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The interface a packet to the internet leaves by, as the kernel would
/// route it now: the routing tables a VPN adds its own to, which
/// NetworkManager's devices do not tell.
fn route() -> String {
    let out = children::output(Command::new("ip").args(["-o", "route", "get", "1.1.1.1"]));
    let text = out
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let mut words = text.split_whitespace();
    while let Some(w) = words.next() {
        if w == "dev" {
            return words.next().unwrap_or_default().to_owned();
        }
    }
    String::new()
}

/// A line of nmcli's terse output split at its colons, which it escapes
/// with a backslash inside a field.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.last_mut().unwrap().extend(chars.next()),
            ':' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}

/// The cards and tunnels in what nmcli has `shown` of every device, with
/// what the kernel tells of them in `net`, its `/sys/class/net`.
fn devices_of(shown: &str, net: &Path) -> Vec<Device> {
    let mut devices = Vec::new();
    for record in shown.split("\n\n") {
        let get = |key: &str| {
            (record.lines())
                .find_map(|l| l.strip_prefix(key)?.split_once(':').map(|(_, v)| v))
                .unwrap_or_default()
                .to_owned()
        };
        let kind = match get("GENERAL.TYPE").as_str() {
            "ethernet" => Kind::Wired,
            "wifi" => Kind::Wifi,
            "tun" | "wireguard" | "vpn" => Kind::Vpn,
            // Bridges, containers' links and the loopback are no
            // connection of the user's.
            _ => continue,
        };
        let code: u32 = (get("GENERAL.STATE").split_whitespace().next())
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        let state = match code {
            100 => State::Connected,
            40..=90 => State::Connecting,
            30 => State::Disconnected,
            _ => State::Unavailable,
        };
        let name = get("GENERAL.DEVICE");
        // NetworkManager calls a container's link, veth, ethernet too: a
        // wired card is one with hardware under it.
        if kind == Kind::Wired && !net.join(&name).join("device").exists() {
            continue;
        }
        let speed = (kind == Kind::Wired)
            .then(|| std::fs::read_to_string(net.join(&name).join("speed")).ok())
            .flatten()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .filter(|&s| s > 0)
            .map(|s| s as u32);
        let address = get("IP4.ADDRESS");
        devices.push(Device {
            name,
            kind,
            state,
            connection: get("GENERAL.CONNECTION"),
            address: address.split('/').next().unwrap_or_default().to_owned(),
            speed,
        });
    }
    devices
}

fn read() -> Result<Net, String> {
    let shown = nmcli(&[
        "-t",
        "-f",
        "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS",
        "device",
        "show",
    ])?;
    let devices = devices_of(&shown, Path::new("/sys/class/net"));
    let radio = nmcli(&["radio", "wifi"]).is_ok_and(|r| r.trim() == "enabled");
    let mut networks = Vec::new();
    let mut known = Vec::new();
    if radio && devices.iter().any(|d| d.kind == Kind::Wifi) {
        let list = nmcli(&[
            "-t",
            "-f",
            "IN-USE,SSID,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
            "--rescan",
            "no",
        ])
        .unwrap_or_default();
        networks = networks_of(&list);
        known = known_ssids();
    }
    let mut net = Net {
        devices,
        radio,
        networks,
        known,
        route: route(),
        dbm: None,
    };
    if SIGNAL.load(Ordering::Relaxed) {
        net.dbm = net.wifi_in_use().and_then(|d| dbm(&d.name));
    }
    Ok(net)
}

/// The networks in nmcli's `list` of access points, one for each name: the
/// one in use first, then the strongest.
fn networks_of(list: &str) -> Vec<Network> {
    let mut networks: Vec<Network> = Vec::new();
    for line in list.lines() {
        let f = fields(line);
        let [in_use, ssid, signal, security] = &f[..] else {
            continue;
        };
        if ssid.is_empty() {
            continue;
        }
        let n = Network {
            ssid: ssid.clone(),
            signal: signal.parse().unwrap_or(0),
            secured: !security.is_empty() && security != "--",
            in_use: in_use == "*",
        };
        match networks.iter_mut().find(|m| m.ssid == n.ssid) {
            Some(m) if n.in_use || (!m.in_use && m.signal < n.signal) => *m = n,
            Some(_) => {}
            None => networks.push(n),
        }
    }
    networks.sort_by_key(|n| (!n.in_use, 100 - u16::from(n.signal)));
    networks.truncate(8);
    networks
}

/// An SSID as nmcli's `-g` printed it, which escapes as in [`fields`].
fn ssid_of(printed: &str) -> String {
    fields(printed.trim_end_matches('\n')).join(":")
}

/// The SSIDs of the Wi-Fi connections NetworkManager keeps. A connection's
/// name need not be its SSID, which only a question of its own per
/// connection tells: so each is asked once, and kept by its UUID, which
/// never changes.
fn known_ssids() -> Vec<String> {
    static SSIDS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let Ok(list) = nmcli(&["-t", "-f", "UUID,TYPE", "connection", "show"]) else {
        return Vec::new();
    };
    let uuids: Vec<String> = (list.lines())
        .filter_map(|l| match &fields(l)[..] {
            [uuid, kind] if kind == "802-11-wireless" => Some(uuid.clone()),
            _ => None,
        })
        .collect();
    let mut kept = lock(&SSIDS);
    kept.retain(|(uuid, _)| uuids.contains(uuid));
    for uuid in &uuids {
        if kept.iter().any(|(u, _)| u == uuid) {
            continue;
        }
        let args = [
            "-g",
            "802-11-wireless.ssid",
            "connection",
            "show",
            "uuid",
            uuid,
        ];
        if let Ok(ssid) = nmcli(&args) {
            kept.push((uuid.clone(), ssid_of(&ssid)));
        }
    }
    kept.iter().map(|(_, ssid)| ssid.clone()).collect()
}

/// What the tests' presses would have asked of NetworkManager: a test
/// never changes the machine's network.
static ACTED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

/// What refused the last change of a device said, by the device's name, or
/// of a network joined with a password, by its SSID.
static FAILED: Mutex<Option<(String, String)>> = Mutex::new(None);

pub(super) fn failed(name: &str) -> Option<String> {
    (lock(&FAILED).as_ref())
        .filter(|(n, _)| n == name)
        .map(|(_, e)| e.clone())
}

// ── Acting ───────────────────────────────────────────────────────────────────

/// nmcli `args`, on a thread, as NetworkManager answers once it is done,
/// which a frame should not wait for; what changes comes back through the
/// monitor.
fn act(args: Vec<String>) {
    // The tests press the panel without changing the machine's network.
    if cfg!(test) {
        lock(&ACTED).push(args);
        return;
    }
    sync::spawn("network act", "a network change", move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = nmcli(&args) {
            warn!(args = ?args, "NetworkManager refused: {e}");
        }
    });
}

pub(super) fn toggle(d: &Device) {
    *lock(&FAILED) = None;
    let verb = if d.state == State::Connected {
        "disconnect"
    } else {
        "connect"
    };
    act(vec!["device".into(), verb.into(), d.name.clone()]);
}

pub(super) fn radio(on: bool) {
    let word = if on { "on" } else { "off" };
    act(vec!["radio".into(), "wifi".into(), word.into()]);
}

/// Joins `ssid`, with the password NetworkManager keeps for it, or none.
pub(super) fn join(ssid: &str) {
    act(vec![
        "device".into(),
        "wifi".into(),
        "connect".into(),
        ssid.into(),
    ]);
}

/// Joins secured network `ssid`, which NetworkManager keeps no connection
/// for, with `device` and `password`: a connection made for it, brought up
/// with the password, and deleted again where that fails, so that a wrong
/// password leaves nothing behind.
pub(super) fn join_with(ssid: &str, device: &str, password: String) {
    *lock(&FAILED) = None;
    if cfg!(test) {
        lock(&ACTED).push(vec!["join".into(), ssid.into(), device.into()]);
        return;
    }
    let (ssid, device) = (ssid.to_owned(), device.to_owned());
    sync::spawn("network act", "joining a network", move || {
        let folder = crate::xdg::runtime_folder();
        match add_and_join(&ssid, &device, password, &folder, nmcli) {
            Ok(()) => info!(ssid = %ssid, "wifi joined"),
            Err(e) => {
                warn!(ssid = %ssid, "NetworkManager refused: {e}");
                *lock(&FAILED) = Some((ssid, "refused".into()));
            }
        }
        ask();
    });
}

/// As [`join_with`] joins, with the password's file in `folder`, through
/// `nmcli`, which the tests swap for a recorder.
fn add_and_join(
    ssid: &str,
    device: &str,
    password: String,
    folder: &Path,
    mut nmcli: impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<(), String> {
    let added = nmcli(&[
        "connection",
        "add",
        "type",
        "wifi",
        "con-name",
        ssid,
        "ifname",
        device,
        "ssid",
        ssid,
        "wifi-sec.key-mgmt",
        "wpa-psk",
    ])?;
    // "Connection 'Home' (UUID) successfully added.": by its UUID from here
    // on, since another connection may have the same name.
    let uuid = (added.split(['(', ')']).nth(1))
        .ok_or_else(|| format!("no connection in {added:?}"))?
        .to_owned();
    let up = with_secret(folder, password, |file| {
        nmcli(&["connection", "up", "uuid", &uuid, "passwd-file", file])
    });
    if up.is_err() {
        let _ = nmcli(&["connection", "delete", "uuid", &uuid]);
    }
    up.map(drop)
}

/// `f` with the path of a file in `folder` that holds `password` for
/// nmcli's `passwd-file`, which is gone again once `f` returns. The
/// password never goes into an argument, where `/proc` would show it to
/// the user's other processes: the file is the user's alone, in the
/// runtime folder, made new, so that no file or link put there before is
/// written through.
fn with_secret<T>(
    folder: &Path,
    password: String,
    f: impl FnOnce(&str) -> Result<T, String>,
) -> Result<T, String> {
    use std::hash::{BuildHasher, Hasher};
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let random = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let path = folder.join(format!("wifi-{random:016x}"));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .and_then(|mut file| writeln!(file, "802-11-wireless-security.psk:{password}"));
    drop(password);
    let done = match written {
        Ok(()) => f(&path.to_string_lossy()),
        Err(e) => Err(format!("cannot keep the password for nmcli: {e}")),
    };
    let _ = std::fs::remove_file(&path);
    done
}

/// Asks the Wi-Fi cards to look for networks, which the monitor tells of,
/// where `n` has one and its radio is on: NetworkManager refuses a scan
/// with the radio off, as it stays on a desktop whose Wi-Fi is switched off
/// for good, and each refusal would be a warning in the log.
pub(super) fn rescan(n: &Net) {
    if n.radio && n.has_wifi() {
        act(vec!["device".into(), "wifi".into(), "rescan".into()]);
    }
}

/// For the tests: a wired connection up, a VPN, and a Wi-Fi card in reach
/// of a few networks.
#[cfg(test)]
pub(super) fn sample() -> Net {
    let device = |name: &str, kind, state, connection: &str, address: &str| Device {
        name: name.into(),
        kind,
        state,
        connection: connection.into(),
        address: address.into(),
        speed: (kind == Kind::Wired).then_some(1000),
    };
    let network = |ssid: &str, signal, in_use| Network {
        ssid: ssid.into(),
        signal,
        secured: true,
        in_use,
    };
    Net {
        known: Vec::new(),
        devices: vec![
            device(
                "eno2",
                Kind::Wired,
                State::Connected,
                "Wired connection 1",
                "192.168.178.50",
            ),
            device("wlan0", Kind::Wifi, State::Disconnected, "", ""),
            device(
                "tailscale0",
                Kind::Vpn,
                State::Connected,
                "tailscale0",
                "100.116.115.58",
            ),
        ],
        radio: true,
        networks: vec![network("Home", 82, false), network("Neighbours", 40, false)],
        route: "eno2".into(),
        dbm: None,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::testing::Folder;

    /// Has the widget show `net` as NetworkManager's.
    pub(in super::super) fn read(net: Net) {
        *lock(&NET) = Some(Ok(net));
    }

    /// Has the widget show that NetworkManager could not be read, for
    /// `why`, as nmcli said.
    pub(in super::super) fn failed(why: &str) {
        *lock(&NET) = Some(Err(why.to_owned()));
    }

    /// The sample on Wi-Fi rather than the wire: wlan0 connected to Home at
    /// `signal`, which the traffic goes out of.
    pub(in super::super) fn on_wifi(signal: u8) -> Net {
        let mut n = sample();
        n.devices[0].state = State::Disconnected;
        n.devices[1].state = State::Connected;
        n.devices[1].connection = "Home".into();
        n.networks[0].in_use = true;
        n.networks[0].signal = signal;
        n.route = "wlan0".into();
        n
    }

    /// `/proc/net/wireless` with wlan0 associated, its level heard at -56
    /// dBm, and wlp2s0 not, whose driver gave nothing, as
    /// `net/wireless/wext-proc.c` prints them.
    const WIRELESS: &str = "\
Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE
 face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22
 wlan0: 0000   54.  -56.  -256        0      0      0      0      0        0
wlp2s0: 0000    0     0     0         0      0      0      0      0        0
";

    fn network(ssid: &str, signal: u8, secured: bool, in_use: bool) -> Network {
        Network {
            ssid: ssid.into(),
            signal,
            secured,
            in_use,
        }
    }

    #[test]
    fn a_network_shows_once_with_its_strongest_point_and_hidden_ones_never() {
        let list = "\
 :Cafe:40:
 :Home:55:WPA2
 :Cafe:71:
 ::90:WPA2
 :Home:30:WPA2
";
        let want = [
            network("Cafe", 71, false, false),
            network("Home", 55, true, false),
        ];
        assert_eq!(networks_of(list), want);
    }

    /// As with a repeater beside the router, which the card isn't on.
    #[test]
    fn a_network_in_use_stays_in_use_beside_a_stronger_point_of_it() {
        let used = network("Home", 48, true, true);
        let other = network("Cafe", 90, false, false);
        for list in [
            "*:Home:48:WPA2\n :Cafe:90:\n :Home:83:WPA2\n",
            " :Home:83:WPA2\n :Cafe:90:\n*:Home:48:WPA2\n",
        ] {
            assert_eq!(networks_of(list), [used.clone(), other.clone()]);
        }
    }

    /// nmcli escapes its separator and its escape in both outputs, so that a
    /// known network would else ask for its password again.
    #[test]
    fn a_known_network_with_a_colon_in_its_name_is_found_in_the_list() {
        for (printed, name) in [
            (r"Cafe\:5G", "Cafe:5G"),
            (r"back\\slash", r"back\slash"),
            ("Home ", "Home "),
        ] {
            let listed = networks_of(&format!(" :{printed}:60:WPA2\n"));
            assert_eq!(listed[0].ssid, name);
            assert_eq!(ssid_of(&format!("{printed}\n")), name);
        }
    }

    #[test]
    fn a_card_is_read_with_its_state_address_and_speed_and_a_container_s_link_is_none() {
        let folder = Folder::new("nm-devices");
        let net = folder.path();
        for card in ["eno2", "enp5s0"] {
            std::fs::create_dir_all(net.join(card).join("device")).unwrap();
        }
        std::fs::create_dir_all(net.join("veth1")).unwrap();
        std::fs::write(net.join("eno2/speed"), "2500\n").unwrap();
        // As the kernel gives a card without a cable.
        std::fs::write(net.join("enp5s0/speed"), "-1\n").unwrap();
        let record = |name: &str, kind: &str, state: &str, connection: &str, address: &str| {
            format!(
                "GENERAL.DEVICE:{name}\nGENERAL.TYPE:{kind}\nGENERAL.STATE:{state}\n\
                 GENERAL.CONNECTION:{connection}\n{address}"
            )
        };
        let shown = [
            record(
                "eno2",
                "ethernet",
                "100 (connected)",
                "Desk: wired",
                "IP4.ADDRESS[1]:192.0.2.7/24\nIP4.ADDRESS[2]:192.0.2.8/24\n",
            ),
            record("enp5s0", "ethernet", "20 (unavailable)", "", ""),
            record("veth1", "ethernet", "100 (connected)", "", ""),
            record("wlan0", "wifi", "50 (connecting (configuring))", "Home", ""),
            record("wg0", "wireguard", "30 (disconnected)", "", ""),
            record("docker0", "bridge", "100 (connected)", "docker0", ""),
        ]
        .join("\n");
        let device = |name: &str, kind, state, connection: &str, address: &str, speed| Device {
            name: name.into(),
            kind,
            state,
            connection: connection.into(),
            address: address.into(),
            speed,
        };
        let want = [
            device(
                "eno2",
                Kind::Wired,
                State::Connected,
                "Desk: wired",
                "192.0.2.7",
                Some(2500),
            ),
            device("enp5s0", Kind::Wired, State::Unavailable, "", "", None),
            device("wlan0", Kind::Wifi, State::Connecting, "Home", "", None),
            device("wg0", Kind::Vpn, State::Disconnected, "", "", None),
        ];
        assert_eq!(devices_of(&shown, net), want);
    }

    #[test]
    fn the_level_of_an_associated_card_is_its_dbm() {
        assert_eq!(wireless_dbm(WIRELESS, "wlan0"), Some(-56));
        // A level not heard since the last reading keeps no dot.
        let stale = WIRELESS.replace("-56.", "-56 ");
        assert_eq!(wireless_dbm(&stale, "wlan0"), None);
    }

    #[test]
    fn a_card_not_associated_gives_no_dbm() {
        assert_eq!(wireless_dbm(WIRELESS, "wlp2s0"), None);
        // A driver that gives its signal in units of its own, from 0 up.
        let own = WIRELESS.replace("-56.", " 60.");
        assert_eq!(wireless_dbm(&own, "wlan0"), None);
    }

    #[test]
    fn no_line_for_the_device_gives_no_dbm() {
        assert_eq!(wireless_dbm(WIRELESS, "wlan1"), None);
        assert_eq!(wireless_dbm(WIRELESS, "lan0"), None);
        let headings: String = WIRELESS
            .lines()
            .take(2)
            .map(|l| l.to_owned() + "\n")
            .collect();
        assert_eq!(wireless_dbm(&headings, "wlan0"), None);
        assert_eq!(wireless_dbm("", "wlan0"), None);
    }

    /// The kernel is read on a timer only while all three hold: a bar shows
    /// the signal, the widget is wanted, and Wi-Fi is in use.
    #[test]
    fn the_signal_is_read_on_a_timer_only_on_wi_fi_with_its_setting_on_a_bar() {
        let off = crate::config::Config::default().network;
        let on = NetworkSettings {
            signal: true,
            ..off.clone()
        };
        read(on_wifi(82));
        follow(None);
        assert!(!signal_followed(), "on no bar");
        follow(Some(&off));
        assert!(!signal_followed(), "without its setting");
        follow(Some(&on));
        assert!(signal_followed());
        read(sample());
        assert!(!signal_followed(), "on a wire");
        read(on_wifi(82));
        follow(None);
        assert!(!signal_followed(), "on no bar again");
    }

    /// What the presses asked NetworkManager for since this was last asked.
    pub(in super::super) fn acted() -> Vec<Vec<String>> {
        std::mem::take(&mut lock(&ACTED))
    }

    /// What joining with a recorder for nmcli came to: the result, the
    /// lines asked for, and the password's file's mode and text while
    /// `connection up` ran.
    struct Joined {
        done: Result<(), String>,
        lines: Vec<Vec<String>>,
        file: Option<(u32, String)>,
    }

    /// Joins Home with wlan0 and a password, through a recorder for nmcli
    /// whose `connection up` answers `up`.
    fn joined(folder: &Folder, up: Result<String, String>) -> Joined {
        let (mut lines, mut file) = (Vec::new(), None);
        let done = add_and_join("Home", "wlan0", "hunter22".into(), folder.path(), |args| {
            lines.push(args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
            match args {
                ["connection", "add", ..] => {
                    Ok("Connection 'Home' (5f1c0e7a) successfully added.\n".into())
                }
                [.., "passwd-file", path] => {
                    let mode = fs::metadata(path).unwrap().permissions().mode() & 0o777;
                    file = Some((mode, fs::read_to_string(path).unwrap()));
                    up.clone()
                }
                _ => Ok(String::new()),
            }
        });
        Joined { done, lines, file }
    }

    #[test]
    fn the_password_is_in_a_private_file_and_no_argument() {
        let folder = Folder::new("wifi-private");
        let Joined { done, lines, file } = joined(&folder, Ok(String::new()));
        assert_eq!(done, Ok(()));
        assert_eq!(
            lines[0],
            [
                "connection",
                "add",
                "type",
                "wifi",
                "con-name",
                "Home",
                "ifname",
                "wlan0",
                "ssid",
                "Home",
                "wifi-sec.key-mgmt",
                "wpa-psk"
            ]
        );
        assert_eq!(
            lines[1][..5],
            ["connection", "up", "uuid", "5f1c0e7a", "passwd-file"]
        );
        assert_eq!(lines.len(), 2);
        assert!(!lines.iter().flatten().any(|a| a.contains("hunter22")));
        let line = "802-11-wireless-security.psk:hunter22\n";
        assert_eq!(file, Some((0o600, line.into())));
    }

    #[test]
    fn the_file_is_gone_after_joining_or_failing() {
        for up in [Ok(String::new()), Err("Secrets were required".into())] {
            let folder = Folder::new("wifi-gone");
            let Joined { done, file, .. } = joined(&folder, up);
            assert!(file.is_some(), "{done:?}");
            assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0, "{done:?}");
        }
    }

    #[test]
    fn a_failed_join_deletes_the_connection_it_added() {
        let folder = Folder::new("wifi-failed");
        let Joined { done, lines, .. } = joined(&folder, Err("Secrets were required".into()));
        assert_eq!(done, Err("Secrets were required".into()));
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[2], ["connection", "delete", "uuid", "5f1c0e7a"]);
    }
}
