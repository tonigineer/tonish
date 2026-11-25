//! Tailscale, which its own daemon brings up and down rather than
//! NetworkManager: what `tailscale status --json` says of the tailnet and
//! its machines, which the VPN's reader reads along with the VPNs; the
//! commands that change it, which go through the VPN's `act`, so that they
//! show as pending and as refused as a VPN's changes do; and its page on
//! the network's panel: a switch, the tailnet, the exit node, which a click
//! chooses, and the machines, which scroll.

use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

use jiff::Timestamp;
use serde::Deserialize;

use super::panel::{BOTTOM, List, TILE_FOOT, TITLE, TOP};
use super::vpn::{self, State, Vpns};
use crate::children;
use crate::icons::symbols::Symbol;
use crate::sync::lock;
use crate::units;
use crate::widgets::lines::{self, Line, ROW};
use crate::widgets::sheet::{SPACE, Sheet};

/// What the VPN's `pending` and `failed` name Tailscale's changes by.
pub(super) const NAME: &str = "Tailscale";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tailnet {
    pub state: State,
    /// Its daemon's state in its own word, such as "NeedsLogin" or
    /// "Stopped", which says why it is down.
    pub backend: String,
    /// Such as "example.github", while it is logged in.
    pub name: Option<String>,
    /// This machine.
    pub this: Option<Machine>,
    /// The others, online first, then by name.
    pub machines: Vec<Machine>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Machine {
    /// As `tailscale status` names it: the first label of its DNS name,
    /// which Tailscale keeps apart from every other machine's, where host
    /// names may be alike, as two phones' "localhost".
    pub name: String,
    /// Such as "linux" or "iOS", in Tailscale's words.
    pub os: String,
    pub online: bool,
    /// Its addresses in the tailnet, IPv4's first.
    pub addresses: Vec<String>,
    /// Whether it offers to carry the traffic as an exit node, and whether
    /// it carries this machine's.
    pub offers_exit: bool,
    pub exit: bool,
    /// When it was last seen, for one offline.
    pub seen: Option<Timestamp>,
}

impl Tailnet {
    /// How many of the other machines are online.
    pub fn online(&self) -> usize {
        self.machines.iter().filter(|m| m.online).count()
    }

    /// The machine the traffic goes out through, while one does.
    pub fn exit_node(&self) -> Option<&Machine> {
        self.machines.iter().find(|m| m.exit)
    }

    /// The machines that offer to carry the traffic.
    pub fn offering(&self) -> impl Iterator<Item = &Machine> {
        self.machines.iter().filter(|m| m.offers_exit)
    }
}

impl Machine {
    pub fn address(&self) -> &str {
        self.addresses.first().map_or("", String::as_str)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    backend_state: String,
    current_tailnet: Option<Current>,
    #[serde(rename = "Self")]
    this: Option<Peer>,
    peer: Option<HashMap<String, Peer>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Current {
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Peer {
    host_name: String,
    #[serde(rename = "DNSName")]
    dns_name: String,
    #[serde(rename = "OS")]
    os: String,
    online: bool,
    #[serde(rename = "TailscaleIPs")]
    addresses: Option<Vec<String>>,
    exit_node: bool,
    exit_node_option: bool,
    last_seen: Option<String>,
}

impl Peer {
    fn machine(self) -> Machine {
        let label = self.dns_name.split('.').next().unwrap_or_default();
        let name = if label.is_empty() {
            self.host_name
        } else {
            label.to_owned()
        };
        let mut addresses = self.addresses.unwrap_or_default();
        addresses.sort_by_key(|a| a.contains(':'));
        // Tailscale writes the year 1 for a machine it never saw offline.
        let seen = (self.last_seen.as_deref())
            .and_then(|s| s.parse::<Timestamp>().ok())
            .filter(|t| t.as_second() > 0);
        Machine {
            name,
            os: self.os,
            online: self.online,
            addresses,
            offers_exit: self.exit_node_option,
            exit: self.exit_node,
            seen,
        }
    }
}

/// Tailscale as its command says, where it is installed.
pub(super) fn read() -> Option<Tailnet> {
    read_from("tailscale")
}

/// As [`read`], from `program`, which the tests name one that is not there.
fn read_from(program: &str) -> Option<Tailnet> {
    let out = children::output(Command::new(program).args(["status", "--json"])).ok()?;
    Some(parse(&out.stdout).unwrap_or_else(|| Tailnet {
        state: State::Down,
        backend: "tailscaled is not running".into(),
        name: None,
        this: None,
        machines: Vec::new(),
    }))
}

/// What `tailscale status --json` printed, `text`, where it is its status.
pub(super) fn parse(text: &[u8]) -> Option<Tailnet> {
    let status: Status = serde_json::from_slice(text).ok()?;
    let state = match status.backend_state.as_str() {
        "Running" => State::Up,
        "Starting" => State::Going,
        _ => State::Down,
    };
    let mut machines: Vec<Machine> = (status.peer.unwrap_or_default().into_values())
        .map(Peer::machine)
        .collect();
    machines.sort_by_key(|m| (!m.online, m.name.to_lowercase()));
    Some(Tailnet {
        state,
        backend: status.backend_state,
        name: status.current_tailnet.map(|t| t.name),
        this: status.this.map(Peer::machine),
        machines,
    })
}

// ── Acting ───────────────────────────────────────────────────────────────────

/// What the tests' presses would have asked of Tailscale: a test never
/// changes the machine's tailnet.
static ACTED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

pub(super) fn set(up: bool) {
    run(vec![if up { "up" } else { "down" }.into()]);
}

/// Sends the traffic out through the machine at `address`, or straight out
/// again without one, which `--exit-node` takes as an empty value.
pub(super) fn exit_node(address: Option<&str>) {
    let node = address.unwrap_or_default();
    run(vec!["set".into(), format!("--exit-node={node}")]);
}

fn run(args: Vec<String>) {
    if cfg!(test) {
        lock(&ACTED).push(args);
        return;
    }
    vpn::act(NAME.into(), move || tailscale(&args));
}

fn tailscale(args: &[String]) -> Result<(), String> {
    let out = children::output(Command::new("tailscale").args(args))
        .map_err(|e| format!("cannot run tailscale: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&out.stderr);
    // Without the right to, it says to run it with sudo, or to make the
    // user its operator once, which only the user can do.
    if text.contains("--operator") {
        return Err("Run once: sudo tailscale set --operator=$USER".into());
    }
    Err((text.trim().lines().next())
        .unwrap_or("tailscale failed")
        .to_owned())
}

// ── Its page ─────────────────────────────────────────────────────────────────

/// Whether the machines' tile lists those that offer to be an exit node,
/// to choose from, rather than every machine, and how far its list is
/// scrolled, at the shipped size, kept apart from the widget as the other
/// pages' are.
static CHOOSING: Mutex<bool> = Mutex::new(false);
static SCROLL: Mutex<f32> = Mutex::new(0.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    Switch,
    /// The exit node's row, which opens those to choose from.
    Exit,
    /// A machine to send the traffic out through, by its place among the
    /// machines, or none.
    Node(Option<usize>),
    /// A machine, by its place, which a press does nothing on: the list is
    /// one to read.
    Machine(usize),
}

/// Where the page's tiles and rows are down the panel, at the shipped size.
struct Layout {
    tailnet: (f32, f32),
    rows: Vec<(Hit, f32, f32)>,
    /// The machines' tile's top, and its list.
    machines: (f32, List<Hit>),
}

fn choosing(t: &Tailnet) -> bool {
    *lock(&CHOOSING) && t.offering().next().is_some()
}

fn layout(t: &Tailnet) -> Layout {
    let rows = vec![
        (Hit::Switch, TOP, TITLE),
        (Hit::Exit, TOP + TITLE + ROW, ROW),
    ];
    let bottom = TOP + TITLE + 2.0 * ROW + TILE_FOOT;
    let top = bottom + SPACE;
    let entries: Vec<(Hit, f32)> = if choosing(t) {
        let offering = (t.machines.iter().enumerate())
            .filter(|(_, m)| m.offers_exit)
            .map(|(i, _)| (Hit::Node(Some(i)), ROW));
        std::iter::once((Hit::Node(None), ROW))
            .chain(offering)
            .collect()
    } else {
        (0..t.machines.len())
            .map(|i| (Hit::Machine(i), ROW))
            .collect()
    };
    Layout {
        tailnet: (TOP, bottom),
        rows,
        machines: (top, List::new(top + TITLE, BOTTOM - TILE_FOOT, entries)),
    }
}

/// What `y` down the panel is on, at the shipped size: nothing without
/// Tailscale, which has no switch then, and no exit node's row where no
/// machine offers to be one.
pub(super) fn hit(v: &Vpns, y: f32) -> Option<Hit> {
    let t = v.tailscale.as_ref()?;
    let l = layout(t);
    let hit = match l.machines.1.at(y, *lock(&SCROLL)) {
        Some(hit) => hit,
        None => (l.rows.into_iter())
            .find(|&(_, top, h)| y >= top && y < top + h)
            .map(|(hit, ..)| hit)?,
    };
    match hit {
        Hit::Machine(_) => None,
        Hit::Exit if t.offering().next().is_none() => None,
        hit => Some(hit),
    }
}

/// Its daemon's state in words, as "needs login" for "NeedsLogin".
fn words(backend: &str) -> String {
    let mut out = String::new();
    for (i, c) in backend.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

pub(super) fn draw(s: &mut Sheet, v: Option<&Vpns>, lit: Option<Hit>) {
    let accent = s.pen.theme.primary;
    let (left, right) = (s.left(), s.right());
    let Some((v, t)) = v.and_then(|v| Some((v, v.tailscale.as_ref()?))) else {
        s.tile(left, right, TOP, TOP + TITLE + ROW + TILE_FOOT);
        s.tile_title(left, right, TOP, "Tailscale", "");
        let why = match v {
            None => "Looking for Tailscale…",
            Some(_) => "Tailscale is not installed",
        };
        lines::draw_empty(s, TOP + TITLE, why);
        return;
    };
    let going = v.pending.as_deref() == Some(NAME);
    let failed = (v.failed.as_ref())
        .filter(|(what, _)| what == NAME)
        .map(|(_, e)| e.clone());
    let l = layout(t);
    let (top, bottom) = l.tailnet;
    s.tile(left, right, top, bottom);
    s.tile_title(left, right, top, "Tailscale", "");
    let up = t.state == State::Up;
    lines::draw_switch(s, top, t.state != State::Down, lit == Some(Hit::Switch));
    let detail = failed.unwrap_or_else(|| match &t.this {
        Some(m) => format!("{} · {}", m.name, m.address()),
        None => words(&t.backend),
    });
    let figure = match (going, t.state) {
        (true, _) | (_, State::Going) => "…".into(),
        (_, State::Up) => "up".into(),
        (_, State::Down) => words(&t.backend),
    };
    let line = Line {
        picture: Symbol::Tailnet,
        on: up,
        name: t.name.as_deref().unwrap_or("Not logged in"),
        detail: &detail,
        figure: &figure,
    };
    lines::draw(s, top + TITLE, ROW, &line, accent, false);
    let exit = t.exit_node();
    let (detail, figure) = exit_words(t);
    let line = Line {
        picture: if exit.is_some() {
            Symbol::Guarded
        } else {
            Symbol::Shield
        },
        on: exit.is_some(),
        name: "Exit node",
        detail: &detail,
        figure,
    };
    lines::draw(
        s,
        top + TITLE + ROW,
        ROW,
        &line,
        accent,
        lit == Some(Hit::Exit),
    );

    let (top, list) = &l.machines;
    s.tile(left, right, *top, BOTTOM);
    if choosing(t) {
        s.tile_title(
            left,
            right,
            *top,
            "Exit node",
            "the traffic goes out through it",
        );
    } else {
        let note = format!("{} of {} on", t.online(), t.machines.len());
        s.tile_title(left, right, *top, "Machines", &note);
    }
    if t.machines.is_empty() {
        let why = if up {
            "No other machine in the tailnet"
        } else {
            "Tailscale is off"
        };
        lines::draw_empty(s, top + TITLE, why);
    }
    let now = Timestamp::now();
    list.draw(s, *lock(&SCROLL), |s, hit, top, h| {
        let is_lit = lit == Some(hit);
        match hit {
            Hit::Machine(i) => draw_machine(s, &t.machines[i], top, h, now),
            Hit::Node(None) => {
                let line = Line {
                    picture: Symbol::Unguarded,
                    on: exit.is_none(),
                    name: "None",
                    detail: "The traffic goes out directly",
                    figure: if exit.is_none() { "in use" } else { "" },
                };
                lines::draw(s, top, h, &line, accent, is_lit);
            }
            Hit::Node(Some(i)) => {
                let m = &t.machines[i];
                let detail = format!("{} · {}", m.os, m.address());
                let line = Line {
                    picture: Symbol::Guarded,
                    on: m.exit,
                    name: &m.name,
                    detail: &detail,
                    figure: if m.exit { "in use" } else { "" },
                };
                lines::draw(s, top, h, &line, accent, is_lit);
            }
            Hit::Switch | Hit::Exit => {}
        }
    });
}

/// What the exit node's row says of `t`, and its figure: the machine in
/// use, or none and that a click chooses one, or that none can be chosen.
fn exit_words(t: &Tailnet) -> (String, &'static str) {
    match t.exit_node() {
        Some(m) => (format!("{} · {}", m.name, m.address()), "in use"),
        None if t.offering().next().is_some() => ("none".into(), "choose"),
        None => ("none of your machines offers one".into(), ""),
    }
}

/// Machine `m`'s row, from `top`: what it is, by its OS, its name over its
/// OS and its address, and whether it is online, or when it was last seen.
fn draw_machine(s: &mut Sheet, m: &Machine, top: f32, h: f32, now: Timestamp) {
    let accent = s.pen.theme.primary;
    let picture = match m.os.to_lowercase().as_str() {
        "ios" | "android" => Symbol::Phone,
        _ => Symbol::Display,
    };
    let detail = format!("{} · {}", m.os, m.address());
    let figure = match m.seen.filter(|_| !m.online) {
        _ if m.online => "online".into(),
        Some(seen) => {
            let secs = now.as_second().saturating_sub(seen.as_second()).max(0) as u64;
            format!("{} ago", units::ago(secs))
        }
        None => "offline".into(),
    };
    let line = Line {
        picture,
        on: m.online,
        name: &m.name,
        detail: &detail,
        figure: &figure,
    };
    lines::draw(s, top, h, &line, accent, false);
}

pub(super) fn press(v: &Vpns, hit: Hit) {
    let Some(t) = &v.tailscale else {
        return;
    };
    let exit = t.exit_node().map(Machine::address);
    match hit {
        Hit::Switch => set(t.state == State::Down),
        Hit::Exit => {
            let mut choosing = lock(&CHOOSING);
            *choosing = !*choosing;
            *lock(&SCROLL) = 0.0;
        }
        Hit::Node(node) => {
            let address = node.and_then(|i| t.machines.get(i)).map(Machine::address);
            if address != exit {
                exit_node(address);
            }
            *lock(&CHOOSING) = false;
            *lock(&SCROLL) = 0.0;
        }
        Hit::Machine(_) => {}
    }
}

/// The machines, a row for each of the wheel's `steps`.
pub(super) fn scroll(v: &Vpns, steps: f32) -> bool {
    (v.tailscale.as_ref()).is_some_and(|t| layout(t).machines.1.scroll(&SCROLL, steps))
}

/// The panel closed: the machines show again, from the top.
pub(super) fn closed() {
    *lock(&CHOOSING) = false;
    *lock(&SCROLL) = 0.0;
}

/// For the settings' pictures of the widget: a tailnet of four machines,
/// one of them offline and one offering to be an exit node.
pub(super) fn sample() -> Tailnet {
    let machine = |name: &str, os: &str, online, address: &str| Machine {
        name: name.into(),
        os: os.into(),
        online,
        addresses: vec![address.into()],
        offers_exit: false,
        exit: false,
        seen: None,
    };
    let mut laptop = machine("laptop", "linux", true, "100.101.7.12");
    laptop.offers_exit = true;
    let mut old = machine("old-laptop", "windows", false, "100.88.3.40");
    old.seen = "2026-11-20T09:30:00Z".parse().ok();
    Tailnet {
        state: State::Up,
        backend: "Running".into(),
        name: Some("example.github".into()),
        this: Some(machine("desktop", "linux", true, "100.116.115.58")),
        machines: vec![
            laptop,
            machine("nas", "linux", true, "100.97.8.54"),
            machine("phone", "iOS", true, "100.80.29.39"),
            old,
        ],
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::nm;
    use super::super::panel::{Hit as Panel, Page};
    use super::super::tests::{network, press, spot};
    use super::*;
    use crate::widgets::Pressed;

    /// What the presses asked of Tailscale since this was last asked.
    pub(in super::super) fn acted() -> Vec<Vec<String>> {
        std::mem::take(&mut lock(&ACTED))
    }

    /// `tailscale status --json` as 1.104 prints it on a running tailnet,
    /// cut to what is read and a little more: this machine, with its IPv6
    /// address first; a phone whose host name is "localhost", never seen
    /// offline; a laptop offline since November; and a NAS that offers to
    /// be an exit node.
    const RUNNING: &str = r#"{
        "Version": "1.104.7",
        "BackendState": "Running",
        "Self": {
            "HostName": "desktop",
            "DNSName": "desktop.tail1234.ts.net.",
            "OS": "linux",
            "Online": true,
            "TailscaleIPs": ["fd7a:115c:a1e0::3a01:7c3a", "100.116.115.58"]
        },
        "CurrentTailnet": {
            "Name": "example.github",
            "MagicDNSSuffix": "tail1234.ts.net",
            "MagicDNSEnabled": true
        },
        "Peer": {
            "nodekey:01": {
                "HostName": "localhost",
                "DNSName": "phone.tail1234.ts.net.",
                "OS": "iOS",
                "Online": true,
                "TailscaleIPs": ["100.80.29.39"],
                "LastSeen": "0001-01-01T00:00:00Z"
            },
            "nodekey:02": {
                "HostName": "old-laptop",
                "DNSName": "old-laptop.tail1234.ts.net.",
                "OS": "windows",
                "Online": false,
                "TailscaleIPs": ["100.88.3.40"],
                "LastSeen": "2026-11-20T09:30:00Z"
            },
            "nodekey:03": {
                "HostName": "NAS",
                "DNSName": "nas.tail1234.ts.net.",
                "OS": "linux",
                "Online": true,
                "TailscaleIPs": ["100.97.8.54"],
                "ExitNodeOption": true,
                "ExitNode": false
            }
        }
    }"#;

    fn running() -> Tailnet {
        parse(RUNNING.as_bytes()).unwrap()
    }

    #[test]
    fn a_running_tailnet_reads_its_name_address_and_machines() {
        let t = running();
        assert_eq!((t.state, t.backend.as_str()), (State::Up, "Running"));
        assert_eq!(t.name.as_deref(), Some("example.github"));
        let this = t.this.as_ref().unwrap();
        assert_eq!(this.name, "desktop");
        assert_eq!(this.address(), "100.116.115.58", "IPv4's first");
        let phone = t.machines.iter().find(|m| m.os == "iOS").unwrap();
        assert_eq!(phone.name, "phone", "by its DNS name, not localhost");
        assert_eq!(phone.seen, None, "never seen offline");
        let old = t.machines.iter().find(|m| !m.online).unwrap();
        assert_eq!(old.seen, "2026-11-20T09:30:00Z".parse().ok());
        assert_eq!((t.online(), t.machines.len()), (2, 3));
    }

    #[test]
    fn a_stopped_one_reads_why() {
        let text = r#"{ "BackendState": "NeedsLogin", "CurrentTailnet": null, "Peer": null }"#;
        let t = parse(text.as_bytes()).unwrap();
        assert_eq!(t.state, State::Down);
        assert_eq!(words(&t.backend), "needs login");
        assert_eq!((t.name, t.this, t.machines), (None, None, Vec::new()));
        let starting = RUNNING.replace(r#""Running""#, r#""Starting""#);
        assert_eq!(parse(starting.as_bytes()).unwrap().state, State::Going);
        // `false` prints nothing, as the command does while tailscaled is
        // not running.
        let t = read_from("false").unwrap();
        assert_eq!(t.state, State::Down);
        assert_eq!(t.backend, "tailscaled is not running");
    }

    #[test]
    fn the_exit_node_in_use_and_those_offered_are_read() {
        let t = running();
        let offering: Vec<&str> = t.offering().map(|m| m.name.as_str()).collect();
        assert_eq!(offering, ["nas"]);
        assert_eq!(t.exit_node(), None);
        let text = RUNNING.replace(r#""ExitNode": false"#, r#""ExitNode": true"#);
        let t = parse(text.as_bytes()).unwrap();
        assert_eq!(t.exit_node().map(Machine::address), Some("100.97.8.54"));
    }

    #[test]
    fn without_tailscale_there_is_none() {
        assert_eq!(read_from("tonish-no-such-tailscale"), None);
        let v = Vpns {
            tailscale: None,
            ..vpn::sample()
        };
        let none = (0..super::super::panel::HEIGHT as usize).find_map(|y| hit(&v, y as f32));
        assert_eq!(none, None, "no switch, and nothing else to press");
    }

    #[test]
    fn the_tailscale_page_lists_the_machines_online_first() {
        let t = running();
        let names: Vec<&str> = t.machines.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["nas", "phone", "old-laptop"]);
        let rows: Vec<Hit> = layout(&t).machines.1.rows.iter().map(|r| r.0).collect();
        assert_eq!(rows, [Hit::Machine(0), Hit::Machine(1), Hit::Machine(2)]);
        // A list to read: a press on a machine does nothing.
        let v = Vpns {
            tailscale: Some(t),
            ..vpn::sample()
        };
        let list = &layout(v.tailscale.as_ref().unwrap()).machines.1;
        assert_eq!(hit(&v, list.top + ROW / 2.0), None);
    }

    /// The network's panel on Tailscale's page, with `t`.
    fn on_page(t: Tailnet) -> super::super::Network {
        nm::tests::read(nm::sample());
        vpn::tests::read(Vpns {
            tailscale: Some(t),
            ..vpn::sample()
        });
        let w = network();
        press(&w, Panel::Tile(Page::Tailscale));
        w
    }

    #[test]
    fn the_switch_brings_tailscale_down_and_up() {
        let w = on_page(sample());
        assert_eq!(press(&w, Panel::Tailscale(Hit::Switch)), Pressed::Redraw);
        assert_eq!(acted(), [["down"]]);
        let w = on_page(Tailnet {
            state: State::Down,
            ..sample()
        });
        press(&w, Panel::Tailscale(Hit::Switch));
        assert_eq!(acted(), [["up"]]);
    }

    #[test]
    fn the_exit_node_row_lists_the_machines_that_offer_one() {
        let w = on_page(sample());
        let laptop = Panel::Tailscale(Hit::Node(Some(0)));
        assert_eq!(spot(&w, laptop), None, "before the row is pressed");
        press(&w, Panel::Tailscale(Hit::Exit));
        assert!(spot(&w, laptop).is_some());
        assert!(spot(&w, Panel::Tailscale(Hit::Node(None))).is_some());
        let others = (1..4).filter_map(|i| spot(&w, Panel::Tailscale(Hit::Node(Some(i)))));
        assert_eq!(others.count(), 0, "only the laptop offers");
        press(&w, Panel::Tailscale(Hit::Exit));
        assert_eq!(spot(&w, laptop), None, "a second press closes it");
        assert!(acted().is_empty());
    }

    #[test]
    fn a_click_sets_the_exit_node_and_none_clears_it() {
        let w = on_page(sample());
        press(&w, Panel::Tailscale(Hit::Exit));
        press(&w, Panel::Tailscale(Hit::Node(Some(0))));
        assert_eq!(acted(), [["set", "--exit-node=100.101.7.12"]]);
        assert!(!*lock(&CHOOSING), "the list closes");
        let mut t = sample();
        t.machines[0].exit = true;
        assert_eq!(exit_words(&t).1, "in use");
        let w = on_page(t);
        press(&w, Panel::Tailscale(Hit::Exit));
        press(&w, Panel::Tailscale(Hit::Node(Some(0))));
        assert!(acted().is_empty(), "the one in use again");
        press(&w, Panel::Tailscale(Hit::Exit));
        press(&w, Panel::Tailscale(Hit::Node(None)));
        assert_eq!(acted(), [["set", "--exit-node="]]);
    }

    #[test]
    fn without_an_offer_the_row_says_so() {
        let mut t = sample();
        t.machines[0].offers_exit = false;
        assert_eq!(
            exit_words(&t),
            ("none of your machines offers one".into(), "")
        );
        let w = on_page(t.clone());
        assert_eq!(spot(&w, Panel::Tailscale(Hit::Exit)), None);
        *lock(&CHOOSING) = true;
        let rows: Vec<Hit> = layout(&t).machines.1.rows.iter().map(|r| r.0).collect();
        assert_eq!(rows[0], Hit::Machine(0), "the machines, still");
        assert_eq!(exit_words(&sample()), ("none".into(), "choose"));
    }
}
