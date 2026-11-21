//! NetworkManager, through nmcli: the wired, wireless and VPN devices with
//! their connections and addresses, the Wi-Fi radio and the networks in
//! reach. `nmcli monitor` prints a line at every change, after which all of
//! it is read again, as the sound follows `pactl subscribe`.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, Once};
use std::time::Duration;

use tracing::{debug, info, warn};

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
    /// The interface the internet's traffic goes out of, which a VPN's is
    /// only while it carries it, as a mesh such as Tailscale's does not.
    pub route: String,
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

    /// The signal of the network in use, where a wireless one is.
    pub fn signal(&self) -> Option<u8> {
        self.networks.iter().find(|n| n.in_use).map(|n| n.signal)
    }
}

/// None until first read; then what was read, or why nothing could be.
static NET: Mutex<Option<Result<Net, String>>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
/// Set by `nmcli monitor` at a change, for the reader to read again.
static DIRTY: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();

pub(super) fn net() -> Option<Result<Net, String>> {
    START.call_once(start);
    lock(&NET).clone()
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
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
                dirty = wait(&WAKE, dirty, None);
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
            follow();
            // nmcli ended, as when NetworkManager restarts: start again soon.
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn follow() {
    let child = Command::new("nmcli")
        .arg("monitor")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return;
    };
    let Some(out) = child.stdout.take() else {
        return;
    };
    for line in BufReader::new(out).lines() {
        if line.is_err() {
            break;
        }
        *lock(&DIRTY) = true;
        WAKE.notify_one();
    }
    let _ = child.wait();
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
    let out = Command::new("nmcli")
        .args(args)
        .output()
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
    let out = Command::new("ip")
        .args(["-o", "route", "get", "1.1.1.1"])
        .output();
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

fn read() -> Result<Net, String> {
    let shown = nmcli(&[
        "-t",
        "-f",
        "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,IP4.ADDRESS",
        "device",
        "show",
    ])?;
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
        if kind == Kind::Wired
            && !std::path::Path::new(&format!("/sys/class/net/{name}/device")).exists()
        {
            continue;
        }
        let speed = (kind == Kind::Wired)
            .then(|| std::fs::read_to_string(format!("/sys/class/net/{name}/speed")).ok())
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
    let radio = nmcli(&["radio", "wifi"]).is_ok_and(|r| r.trim() == "enabled");
    let mut networks: Vec<Network> = Vec::new();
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
                Some(m) if m.signal < n.signal || n.in_use => *m = n,
                Some(_) => {}
                None => networks.push(n),
            }
        }
        networks.sort_by_key(|n| (!n.in_use, 100 - u16::from(n.signal)));
        networks.truncate(8);
    }
    // Tailscale's device is its daemon's, which NetworkManager may call
    // unmanaged while it runs: its state is what Tailscale says.
    for d in devices.iter_mut().filter(|d| is_tailscale(d)) {
        if let Some(state) = tailscale_state() {
            d.state = state;
            if d.connection.is_empty() {
                d.connection = "Tailscale".into();
            }
        }
    }
    Ok(Net {
        devices,
        radio,
        networks,
        route: route(),
    })
}

pub(super) fn is_tailscale(d: &Device) -> bool {
    d.kind == Kind::Vpn && d.name.starts_with("tailscale")
}

fn tailscale_state() -> Option<State> {
    let out = Command::new("tailscale")
        .args(["status", "--json"])
        .output()
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    Some(match v.get("BackendState")?.as_str()? {
        "Running" => State::Connected,
        "Starting" => State::Connecting,
        _ => State::Disconnected,
    })
}

/// What refused the last change of a device said, by the device's name.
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
    sync::spawn("network act", "a network change", move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Err(e) = nmcli(&args) {
            warn!(args = ?args, "NetworkManager refused: {e}");
        }
    });
}

/// Brings device `name` up where it is down, or down where it is up:
/// Tailscale's with its own command, which NetworkManager cannot.
pub(super) fn toggle(d: &Device) {
    *lock(&FAILED) = None;
    if is_tailscale(d) {
        let (name, verb) = (
            d.name.clone(),
            if d.state == State::Connected {
                "down"
            } else {
                "up"
            },
        );
        sync::spawn("network act", "a network change", move || {
            let out = Command::new("tailscale").arg(verb).output();
            let failed = match out {
                Ok(o) if o.status.success() => None,
                Ok(o) => {
                    let text = String::from_utf8_lossy(&o.stderr).into_owned();
                    // Without the right to, it says to make the user its
                    // operator once, which only the user can do.
                    Some(if text.contains("--operator") {
                        "Run once: sudo tailscale set --operator=$USER".to_owned()
                    } else {
                        text.trim()
                            .lines()
                            .next()
                            .unwrap_or("tailscale failed")
                            .to_owned()
                    })
                }
                Err(e) => Some(format!("cannot run tailscale: {e}")),
            };
            if let Some(e) = &failed {
                warn!(verb, "Tailscale refused: {e}");
            }
            *lock(&FAILED) = failed.map(|e| (name, e));
            *lock(&DIRTY) = true;
            WAKE.notify_one();
        });
        return;
    }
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

/// Asks the Wi-Fi cards to look for networks, which the monitor tells of.
pub(super) fn rescan() {
    act(vec!["device".into(), "wifi".into(), "rescan".into()]);
}

/// For the settings' pictures of the widget: a wired connection up, a VPN,
/// and a Wi-Fi card in reach of a few networks.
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
    }
}
