//! The VPNs NetworkManager keeps, WireGuard's and its plugins', and which
//! of them is up, and Tailscale, read again at each line `nmcli monitor`
//! prints, as the network's reader in `nm.rs` reads the network; Proton's
//! servers, from the list its app keeps in the cache; and Proton's
//! WireGuard files in the downloads, from Proton's account page, to
//! import.
//!
//! A Proton server is joined by putting it in the peer of a WireGuard
//! connection to Proton: one Proton's app made, or one imported from such
//! a file, whose key works on every server and lasts until revoked. Its key
//! NetworkManager keeps, and tonish never reads.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Once};
use std::time::{Duration, SystemTime};

use tracing::{debug, info, warn};

use super::proton::{self, Proton, Server};
use super::used;
use crate::children::{self, Follower};
use crate::sync::{self, lock, wait};
use crate::widgets::network::tailscale::{self, Tailnet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum State {
    Up,
    Going,
    Down,
}

#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct Profile {
    pub name: String,
    pub uuid: String,
    pub wireguard: bool,
    /// Its interface while it is up, such as proton0.
    pub device: String,
    pub state: State,
    /// Proton's server it reaches, such as "DE#775", where it is Proton's.
    pub server: Option<String>,
}

impl Profile {
    pub fn proton(&self) -> Option<&str> {
        self.server.as_deref()
    }
}

/// A Proton WireGuard file in the downloads, not imported yet.
#[derive(Clone, Debug, PartialEq)]
pub(in super::super) struct File {
    pub path: PathBuf,
    pub name: String,
    pub server: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(in super::super) struct Vpns {
    pub profiles: Vec<Profile>,
    /// Tailscale, where it is installed, read along with the VPNs.
    pub tailscale: Option<Tailnet>,
    /// Whether Proton's own library is here, which connects with the
    /// session Proton's app keeps, renewing its key, without a file.
    pub library: bool,
    /// The interface the internet's traffic goes out of.
    pub route: String,
    pub proton: Option<Arc<Proton>>,
    pub files: Vec<File>,
    /// The server or connection a click asked for, until NetworkManager
    /// answers.
    pub pending: Option<String>,
    /// What the last change was of, and what refused it said.
    pub failed: Option<(String, String)>,
}

impl Vpns {
    /// The VPN the traffic goes through, or else the first one up.
    pub fn active(&self) -> Option<&Profile> {
        let up = |p: &&Profile| p.state != State::Down;
        (self.profiles.iter().filter(up))
            .find(|p| p.device == self.route)
            .or_else(|| self.profiles.iter().find(up))
    }

    pub fn carries(&self) -> bool {
        self.active()
            .is_some_and(|p| p.state == State::Up && p.device == self.route)
    }

    /// The connection to Proton every Proton server is joined through.
    pub fn proton_profile(&self) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.proton().is_some())
    }
}

/// Imports Proton's library, which fails without it, then prints where
/// Proton's app is. `find_spec` finds the app without importing it, and GTK
/// with it, wherever Python would, whichever its version or its folder
/// for packages. It raises for a missing parent package, where it returns
/// `None` for a missing leaf, and the app missing must not fail the
/// library's check.
const LOOK_FOR_PROTON: &str = "\
import importlib.util
import proton.vpn.core.api
try:
    app = importlib.util.find_spec('proton.vpn.app.gtk')
except ModuleNotFoundError:
    app = None
if app and app.submodule_search_locations:
    print(app.submodule_search_locations[0])
";

static VPNS: Mutex<Option<Vpns>> = Mutex::new(None);
static LIBRARY: AtomicBool = AtomicBool::new(false);
static CHANGED: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
static DIRTY: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();
static FOLLOWER: Follower = Follower::new();

pub(in super::super) fn vpns() -> Option<Vpns> {
    lock(&VPNS).clone()
}

/// Follows the VPNs while a bar holds the network or a card shows its
/// panel, from the first time either does. While neither does, `nmcli
/// monitor` stops and both threads rest, without the timeout the reader
/// keeps while followed; once either does again, they are read again for
/// what changed meanwhile.
pub(crate) fn follow(wanted: bool) {
    if FOLLOWER.want(wanted) {
        if START.is_completed() {
            ask();
        }
        START.call_once(start);
    } else if !wanted {
        WAKE.notify_one();
    }
}

pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

pub(super) fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// Reads it all again soon, as when the panel opens, for a file just
/// downloaded.
pub(super) fn ask() {
    *lock(&DIRTY) = true;
    WAKE.notify_one();
}

fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("vpn", "following the VPNs", || {
        let mut list: Option<(SystemTime, Arc<Proton>)> = None;
        let looked = children::output(Command::new("python3").args(["-I", "-c", LOOK_FOR_PROTON]));
        let (library, app) = match looked {
            Ok(o) if o.status.success() => (true, app_folder(&String::from_utf8_lossy(&o.stdout))),
            _ => (false, None),
        };
        LIBRARY.store(library, Ordering::Relaxed);
        if let Some(folder) = &app {
            proton::found_app(folder.clone());
        }
        info!(library, ?app, "Proton's library looked for");
        loop {
            FOLLOWER.wait();
            // Read below, whatever asked while it rested.
            *lock(&DIRTY) = false;
            // Proton's app writes its list again every so often, while it
            // runs.
            let at = proton::modified();
            if let Some(at) = at
                && list.as_ref().map(|l| l.0) != Some(at)
            {
                let read = proton::read();
                match &read {
                    Some(p) => info!(countries = p.countries.len(), "Proton's servers read"),
                    None => debug!("cannot read Proton's servers"),
                }
                list = read.map(|p| (at, Arc::new(p)));
            }
            refresh(list.as_ref().map(|l| l.1.clone()));
            let mut dirty = lock(&DIRTY);
            if !*dirty {
                dirty = wait(&WAKE, dirty, Some(Duration::from_secs(600)));
            }
            *dirty = false;
            drop(dirty);
            std::thread::sleep(Duration::from_millis(150));
            *lock(&DIRTY) = false;
        }
    });
    sync::spawn("vpn monitor", "the VPNs' changes", || {
        loop {
            FOLLOWER.wait();
            let mut monitor = Command::new("nmcli");
            monitor.arg("monitor").stderr(Stdio::null());
            let _ = FOLLOWER.run(&mut monitor, |_| ask());
            if FOLLOWER.wanted() {
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    });
}

/// Proton's app's folder, from what [`LOOK_FOR_PROTON`] printed.
fn app_folder(printed: &str) -> Option<PathBuf> {
    let line = printed.lines().next()?.trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

fn refresh(proton: Option<Arc<Proton>>) {
    let mut profiles = match read() {
        Ok(p) => p,
        Err(e) => {
            debug!("cannot read the VPNs: {e}");
            return;
        }
    };
    let list = proton.as_deref();
    for p in profiles.iter_mut().filter(|p| p.wireguard) {
        let named = p.name.strip_prefix("ProtonVPN ").map(str::to_owned);
        let reached = list
            .zip(endpoint(&p.uuid))
            .and_then(|(l, ip)| l.server_at(&ip).map(str::to_owned));
        p.server = named.or(reached);
    }
    profiles.sort_by_key(|p| (p.proton().is_none(), p.name.to_lowercase()));
    let files = list.map(downloads).unwrap_or_default();
    let mut kept = lock(&VPNS);
    // The first reading finds what was up before tonish started, which
    // it did not see joined.
    let first = kept.is_none();
    let was = kept.take().unwrap_or_default();
    let next = Vpns {
        profiles,
        tailscale: tailscale::read(),
        library: LIBRARY.load(Ordering::Relaxed),
        route: route(),
        proton,
        files,
        pending: was.pending.clone(),
        failed: was.failed.clone(),
    };
    let differs = next != was;
    let joined = joined(&was, &next).filter(|_| !first);
    *kept = Some(next);
    drop(kept);
    if let Some(code) = joined {
        used::count(&code);
    }
    if differs {
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

/// The country of the Proton server a connection is up on in `now`, where
/// none was up on that server in `was`.
fn joined(was: &Vpns, now: &Vpns) -> Option<String> {
    let up = |v: &Vpns| {
        (v.profiles.iter())
            .find(|p| p.state == State::Up && p.proton().is_some())
            .and_then(|p| p.server.clone())
    };
    let server = up(now)?;
    if up(was).as_ref() == Some(&server) {
        return None;
    }
    let (_, code, _) = now.proton.as_deref()?.places.get(&server)?;
    Some(code.clone())
}

fn nmcli(args: &[&str]) -> Result<String, String> {
    let out = children::output(Command::new("nmcli").args(args))
        .map_err(|e| format!("cannot run nmcli: {e}"))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr);
        let last = text.trim().lines().last().unwrap_or_default();
        return Err(last.trim_start_matches("Error: ").to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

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

/// WireGuard's connections and the plugins', OpenVPN's and the rest; not a
/// tunnel such as Tailscale's, which its own daemon brings up and down.
fn read() -> Result<Vec<Profile>, String> {
    let list = nmcli(&[
        "-t",
        "-f",
        "NAME,UUID,TYPE,DEVICE,STATE",
        "connection",
        "show",
    ])?;
    Ok(profiles_of(&list))
}

/// The VPNs in nmcli's `list` of connections.
fn profiles_of(list: &str) -> Vec<Profile> {
    (list.lines())
        .filter_map(|l| {
            let f = fields(l);
            let [name, uuid, kind, device, state] = &f[..] else {
                return None;
            };
            let wireguard = kind == "wireguard";
            if !wireguard && kind != "vpn" {
                return None;
            }
            Some(Profile {
                name: name.clone(),
                uuid: uuid.clone(),
                wireguard,
                device: device.clone(),
                state: match state.as_str() {
                    "activated" => State::Up,
                    "activating" | "deactivating" => State::Going,
                    _ => State::Down,
                },
                server: None,
            })
        })
        .collect()
}

/// The address the peer of WireGuard connection `uuid` is reached at,
/// from "… endpoint=IP:PORT", whose colons nmcli escapes.
fn endpoint(uuid: &str) -> Option<String> {
    ip_of(&peers(uuid)?)
}

/// The peers of WireGuard connection `uuid`, as nmcli prints them.
fn peers(uuid: &str) -> Option<String> {
    nmcli(&["-g", "wireguard.peers", "connection", "show", "uuid", uuid]).ok()
}

fn ip_of(peers: &str) -> Option<String> {
    let at = address(peers)?;
    let (ip, _) = at.rsplit_once(':')?;
    Some(ip.trim_matches(['[', ']']).to_owned())
}

/// The first peer's address and port, without the comma nmcli sets between
/// two peers, and the backslashes it escapes colons with.
fn address(peers: &str) -> Option<String> {
    let at = (peers.split_whitespace()).find_map(|w| w.strip_prefix("endpoint="))?;
    Some(at.trim_end_matches(',').replace("\\:", ":"))
}

fn port(uuid: &str) -> Option<u16> {
    port_of(&peers(uuid)?)
}

fn port_of(peers: &str) -> Option<u16> {
    address(peers)?.rsplit_once(':')?.1.parse().ok()
}

/// The downloads folder, as xdg-user-dirs names it.
fn downloads_dir() -> Option<PathBuf> {
    let named = children::output(Command::new("xdg-user-dir").arg("DOWNLOAD"))
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|d| !d.is_empty());
    named
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Downloads")))
}

/// The WireGuard files in the downloads whose peer is one of Proton's
/// servers. Of each, only its peer's address is looked at.
fn downloads(list: &Proton) -> Vec<File> {
    let Some(dir) = downloads_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<File> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "conf"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let ip = text.lines().find_map(|l| {
                let (key, value) = l.split_once('=')?;
                (key.trim() == "Endpoint").then(|| value.trim().to_owned())
            })?;
            let (ip, _) = ip.rsplit_once(':')?;
            let server = list.server_at(ip.trim_matches(['[', ']']))?.to_owned();
            let name = path.file_name()?.to_string_lossy().into_owned();
            Some(File { path, name, server })
        })
        .collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

// ── Acting ───────────────────────────────────────────────────────────────────

/// What the tests' presses would have changed, by what each was of: a test
/// never changes the machine's VPNs.
static ACTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// `work` on a thread, with `what` pending meanwhile; what NetworkManager
/// said where it failed shows on the panel.
pub(in super::super) fn act(
    what: String,
    work: impl FnOnce() -> Result<(), String> + Send + 'static,
) {
    if cfg!(test) {
        lock(&ACTED).push(what);
        return;
    }
    if let Some(v) = lock(&VPNS).as_mut() {
        v.pending = Some(what.clone());
        v.failed = None;
    }
    tell();
    sync::spawn("vpn act", "a VPN change", move || {
        let failed = work().err().map(|e| (what.clone(), e));
        match &failed {
            Some((_, e)) => warn!(what, "the VPN refused: {e}"),
            None => info!(what, "VPN changed"),
        }
        if let Some(v) = lock(&VPNS).as_mut() {
            v.pending = None;
            v.failed = failed;
        }
        tell();
        ask();
    });
}

/// The leak guard Proton's app brings up with its connection, where it
/// left one: a dummy device that takes IPv6's default route, which must go
/// down with the connection, or IPv6 goes nowhere.
fn guard(up: bool) {
    let verb = if up { "up" } else { "down" };
    let _ = nmcli(&["connection", verb, "id", "pvpn-killswitch-ipv6"]);
}

pub(super) fn up(p: &Profile) {
    let (uuid, proton) = (p.uuid.clone(), p.proton().is_some());
    act(p.name.clone(), move || {
        if proton {
            guard(true);
        }
        nmcli(&["connection", "up", "uuid", &uuid]).map(drop)
    });
}

pub(super) fn down(p: &Profile) {
    let (uuid, proton) = (p.uuid.clone(), p.proton().is_some());
    act(p.name.clone(), move || {
        let done = nmcli(&["connection", "down", "uuid", &uuid]).map(drop);
        if proton {
            guard(false);
        }
        done
    });
}

/// Runs the helper on Proton's library with `args`: what it printed where
/// it worked, the last line it wrote to stderr where not.
fn helper(args: &[&str]) -> Result<String, String> {
    let path = crate::xdg::runtime_folder().join("proton_helper.py");
    std::fs::write(&path, include_str!("proton_helper.py")).map_err(|e| e.to_string())?;
    let out = children::output(Command::new("python3").arg("-I").arg(&path).args(args))
        .map_err(|e| format!("cannot run python3: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    }
    let text = String::from_utf8_lossy(&out.stderr);
    Err((text.trim().lines().last())
        .unwrap_or("Proton's library failed")
        .to_owned())
}

/// Connects to `what` with Proton's library: "fastest", a country's code,
/// or a server's name.
pub(super) fn proton_connect(what: &str) {
    let what = what.to_owned();
    act(what.clone(), move || helper(&["connect", &what]).map(drop));
}

pub(super) fn proton_disconnect(name: &str) {
    act(name.to_owned(), move || helper(&["disconnect"]).map(drop));
}

/// Joins Proton's `server`: with Proton's library, where it is here, or
/// else through the connection to Proton, its peer and name changed, and
/// brought up again, on the port it had.
pub(super) fn join(vpns: &Vpns, server: &Server) {
    if vpns.library {
        proton_connect(&server.name);
        return;
    }
    let Some(p) = vpns.proton_profile() else {
        return;
    };
    let uuid = p.uuid.clone();
    let (key, ip) = (server.key.clone(), server.ip.clone());
    let name = format!("ProtonVPN {}", server.name);
    act(server.name.clone(), move || {
        let port = port(&uuid).unwrap_or(51820);
        let peer = format!("{key} allowed-ips=0.0.0.0/0;::/0 endpoint={ip}:{port}");
        nmcli(&[
            "connection",
            "modify",
            "uuid",
            &uuid,
            "connection.id",
            &name,
            "wireguard.peers",
            &peer,
        ])?;
        guard(true);
        nmcli(&["connection", "up", "uuid", &uuid]).map(drop)
    });
}

/// Imports Proton's WireGuard `file` and connects through it. NetworkManager
/// names a connection and its interface after the file, which may be no
/// interface's name: it reads it through a link named proton0.
pub(super) fn import(file: &File) {
    let (path, server) = (file.path.clone(), file.server.clone());
    act(server.clone(), move || {
        let link = crate::xdg::runtime_folder().join("proton0.conf");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&path, &link).map_err(|e| e.to_string())?;
        let link_s = link.to_string_lossy().into_owned();
        let added = nmcli(&["connection", "import", "type", "wireguard", "file", &link_s]);
        let _ = std::fs::remove_file(&link);
        // "Connection 'proton0' (UUID) successfully added."
        let added = added?;
        let uuid = (added.split(['(', ')']).nth(1))
            .ok_or_else(|| format!("no connection in {added:?}"))?
            .to_owned();
        let name = format!("ProtonVPN {server}");
        nmcli(&[
            "connection",
            "modify",
            "uuid",
            &uuid,
            "connection.id",
            &name,
            "connection.autoconnect",
            "no",
        ])?;
        nmcli(&["connection", "up", "uuid", &uuid]).map(drop)
    });
}

/// For the tests: Proton up on a server in Frankfurt, and a WireGuard
/// connection of one's own.
#[cfg(test)]
pub(in super::super) fn sample() -> Vpns {
    let profile = |name: &str, device: &str, state, server: Option<&str>| Profile {
        name: name.into(),
        uuid: String::new(),
        wireguard: true,
        device: device.into(),
        state,
        server: server.map(str::to_owned),
    };
    Vpns {
        profiles: vec![
            profile("ProtonVPN DE#775", "proton0", State::Up, Some("DE#775")),
            profile("Office", "", State::Down, None),
        ],
        route: "proton0".into(),
        tailscale: Some(tailscale::sample()),
        library: true,
        proton: Some(Arc::new(proton::sample())),
        files: Vec::new(),
        pending: None,
        failed: None,
    }
}

#[cfg(test)]
pub(in super::super) mod tests {
    use super::*;

    /// Has the widget show `vpns` as the VPN's reader's.
    pub(in super::super::super) fn read(vpns: Vpns) {
        *lock(&VPNS) = Some(vpns);
    }

    /// What the presses asked of the VPNs since this was last asked, by
    /// what each was of.
    pub(in super::super::super) fn acted() -> Vec<String> {
        std::mem::take(&mut lock(&ACTED))
    }

    /// The sample, with Proton's connection `state` on `server`.
    fn on(server: &str, state: State) -> Vpns {
        let mut v = sample();
        v.profiles[0].server = Some(server.into());
        v.profiles[0].state = state;
        v
    }

    #[test]
    fn a_join_counts_its_country_once_it_is_seen_up_on_a_server() {
        let down = on("DE#775", State::Down);
        let up = on("DE#775", State::Up);
        assert_eq!(joined(&down, &up).as_deref(), Some("DE"));
        assert_eq!(joined(&up, &up), None, "a reading of the same join");
        let mut elsewhere = on("DE#775", State::Up);
        let p = Arc::make_mut(elsewhere.proton.as_mut().unwrap());
        p.places
            .insert("NL#212".into(), ("Amsterdam".into(), "NL".into(), 48));
        let moved = Vpns {
            proton: elsewhere.proton.clone(),
            ..on("NL#212", State::Up)
        };
        assert_eq!(joined(&elsewhere, &moved).as_deref(), Some("NL"));
    }

    #[test]
    fn of_the_connections_only_the_vpns_are_read_with_their_state() {
        let list = r"Wired connection 1:u1:802-3-ethernet:eno2:activated
ProtonVPN DE#775:u2:wireguard:proton0:activated
Work\: Berlin:u3:vpn::
Office:u4:vpn:eno2:activating
tailscale0:u5:tun:tailscale0:activated
";
        let read: Vec<_> = (profiles_of(list).into_iter())
            .map(|p| (p.name, p.uuid, p.wireguard, p.device, p.state))
            .collect();
        let is = |name: &str, uuid: &str, wireguard, device: &str, state| {
            (
                name.to_owned(),
                uuid.to_owned(),
                wireguard,
                device.to_owned(),
                state,
            )
        };
        let want = [
            is("ProtonVPN DE#775", "u2", true, "proton0", State::Up),
            is("Work: Berlin", "u3", false, "", State::Down),
            is("Office", "u4", false, "eno2", State::Going),
        ];
        assert_eq!(read, want);
    }

    /// As NetworkManager prints one peer and several, its colons escaped.
    #[test]
    fn a_peer_s_address_and_port_are_read_over_ipv4_and_ipv6() {
        for (peers, ip, port) in [
            (
                r"KEY= allowed-ips=0.0.0.0/0;\:\:/0 endpoint=192.0.2.9\:51820",
                "192.0.2.9",
                51820,
            ),
            (
                r"KEY= endpoint=[2001\:db8\:\:1]\:1194 persistent-keepalive=25",
                "2001:db8::1",
                1194,
            ),
            (
                r"KEY= endpoint=192.0.2.9\:1194, KEY2= endpoint=192.0.2.10\:51820",
                "192.0.2.9",
                1194,
            ),
        ] {
            assert_eq!(ip_of(peers).as_deref(), Some(ip), "{peers}");
            assert_eq!(port_of(peers), Some(port), "{peers}");
        }
        assert_eq!(ip_of("KEY= allowed-ips=0.0.0.0/0"), None);
        assert_eq!(port_of(""), None);
    }

    #[test]
    fn the_library_s_check_reads_where_proton_s_app_is() {
        let gtk = "/usr/lib/python3.14/site-packages/proton/vpn/app/gtk";
        assert_eq!(app_folder(&format!("{gtk}\n")), Some(PathBuf::from(gtk)));
        assert_eq!(app_folder("\n"), None, "an empty line");
        assert_eq!(app_folder(""), None, "the library without the app");
    }

    #[test]
    fn a_failed_join_counts_nothing() {
        let down = on("DE#775", State::Down);
        assert_eq!(joined(&down, &on("DE#775", State::Going)), None);
        assert_eq!(joined(&down, &down), None, "refused, so never up");
        let unknown = on("XX#1", State::Up);
        assert_eq!(joined(&down, &unknown), None, "a server not listed");
    }
}
