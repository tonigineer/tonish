//! Hyprland's own view of the desktop: which monitor has the focus, the
//! workspaces and special workspaces on each, and the windows on them.
//! Read from its sockets rather than with hyprctl: the event socket tells
//! at once when any of it changes, and a request on the other answers
//! within a millisecond, without a process for each.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use serde::Deserialize;
use tracing::{debug, info, warn};

use crate::sync::lock;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desktop {
    pub monitors: Vec<Monitor>,
    /// The normal ones by id, then the special ones.
    pub workspaces: Vec<Workspace>,
    pub clients: Vec<Client>,
    /// The special workspaces Hyprland's rules name, by their full names,
    /// which exist only while they hold a window or show.
    pub specials: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: i64,
    /// Its connector's name, as Wayland's output names it too.
    pub name: String,
    pub focused: bool,
    pub workspace: i64,
    /// The special workspace shown over its workspace, while one is, by
    /// its full name, as Hyprland gives no id for it.
    pub special: Option<String>,
    /// Its workspace, or the special workspace shown over it, has a
    /// fullscreen window.
    pub fullscreen: bool,
    /// Where it is in the layout, and how large, in logical pixels.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub monitor: String,
    pub windows: u32,
    pub special: bool,
    /// The title of the window last used on it.
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub address: String,
    pub class: String,
    pub title: String,
    /// Its process, whose program finds its desktop file where its class
    /// does not.
    pub pid: i64,
    pub workspace: i64,
    pub monitor: i64,
    /// Where it is and how large, in the layout's logical pixels.
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub floating: bool,
    /// It asked for attention, and has not been looked at since.
    pub urgent: bool,
    /// How long ago it had the focus, 0 for the window that has it.
    pub focus: i64,
}

impl Desktop {
    pub fn workspace(&self, id: i64) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn focused(&self) -> Option<&Monitor> {
        self.monitors.iter().find(|m| m.focused)
    }

    pub fn clients_on(&self, id: i64) -> impl Iterator<Item = &Client> {
        self.clients.iter().filter(move |c| c.workspace == id)
    }

    /// Whether a window on workspace `id` asks for attention.
    pub fn urgent(&self, id: i64) -> bool {
        self.clients_on(id).any(|c| c.urgent)
    }

    /// For the settings' pictures of the widget outside Hyprland: four
    /// workspaces on one monitor, the second in use, and two special ones.
    pub fn sample() -> Desktop {
        let monitor = Monitor {
            id: 0,
            name: String::new(),
            focused: true,
            workspace: 2,
            special: None,
            fullscreen: false,
            x: 0.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        };
        let workspace = |id: i64, name: &str, windows: u32, title: &str| Workspace {
            id,
            name: name.into(),
            monitor: String::new(),
            windows,
            special: id < 0,
            title: title.into(),
        };
        let client = |class: &str, workspace: i64, x: f32, w: f32| Client {
            address: format!("{class}{workspace}{x}"),
            class: class.into(),
            title: class.into(),
            pid: 0,
            workspace,
            monitor: 0,
            at: (x, 0.0),
            size: (w, 1080.0),
            floating: false,
            urgent: false,
            focus: 0,
        };
        Desktop {
            monitors: vec![monitor],
            workspaces: vec![
                workspace(1, "1", 0, ""),
                workspace(2, "2", 2, "kitty"),
                workspace(3, "3", 1, "Firefox"),
                workspace(4, "4", 1, "Steam"),
                workspace(-98, "special:communication", 1, "Vesktop"),
                workspace(-97, "special:scratchpad", 1, "kitty"),
            ],
            clients: vec![
                client("kitty", 2, 0.0, 960.0),
                client("kitty", 2, 960.0, 960.0),
                client("firefox", 3, 0.0, 1920.0),
                client("steam", 4, 0.0, 1920.0),
                client("vesktop", -98, 0.0, 1920.0),
                client("kitty", -97, 0.0, 1920.0),
            ],
            specials: Vec::new(),
        }
    }
}

/// A special workspace's name without "special:".
pub fn short(name: &str) -> &str {
    name.strip_prefix("special:").unwrap_or(name)
}

/// None outside Hyprland, or until its sockets answered.
static DESKTOP: Mutex<Option<Desktop>> = Mutex::new(None);
/// The windows that asked for attention since they were last looked at,
/// by their addresses without "0x".
static URGENT: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CHANGED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The monitor Hyprland has the focus on, by its connector's name.
pub fn focused_monitor() -> Option<String> {
    let desktop = lock(&DESKTOP);
    Some(desktop.as_ref()?.focused()?.name.clone())
}

/// Whether monitor `name`, by its connector's name, shows a fullscreen
/// window; never outside Hyprland.
pub fn fullscreen(name: &str) -> bool {
    let desktop = lock(&DESKTOP);
    (desktop.as_ref()).is_some_and(|d| d.monitors.iter().any(|m| m.name == name && m.fullscreen))
}

pub fn desktop() -> Option<Desktop> {
    lock(&DESKTOP).clone()
}

/// Hyprland's desktop as `desktop`, for the tests, which follow no
/// Hyprland of the machine's.
#[cfg(test)]
pub fn stand_in(desktop: Desktop) {
    *lock(&DESKTOP) = Some(desktop);
    GENERATION.fetch_add(1, Ordering::Relaxed);
    CHANGED.store(true, Ordering::Relaxed);
}

/// Whether the desktop changed since this was last asked, which the shell
/// asks after each nudge, to draw the workspaces again.
pub fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Counts the changes, so that each bar's widget can tell whether it drew
/// the latest.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

// ── Following ───────────────────────────────────────────────────────────────

/// The events after which the desktop is read again; the others, such as
/// a layer surface opening, change none of it.
const EVENTS: &[&str] = &[
    "focusedmon",
    "focusedmonv2",
    "workspace",
    "workspacev2",
    "activespecial",
    "activespecialv2",
    "createworkspace",
    "createworkspacev2",
    "destroyworkspace",
    "destroyworkspacev2",
    "moveworkspace",
    "moveworkspacev2",
    "renameworkspace",
    "monitoradded",
    "monitoraddedv2",
    "monitorremoved",
    "monitorremovedv2",
    "openwindow",
    "closewindow",
    "movewindow",
    "movewindowv2",
    "windowtitlev2",
    "activewindowv2",
    "changefloatingmode",
    "urgent",
    // Its data says only whether a window entered or left fullscreen, and
    // may come more than once for one change (<https://wiki.hypr.land/IPC/>),
    // so the workspaces' `hasfullscreen` is read again after it.
    "fullscreen",
];

/// Follows Hyprland where tonish runs in it, from the first call on. The
/// event socket is connected before the first read, so that nothing changes
/// unseen between the two.
///
/// Called as the first monitor is added, inside the engine's loop: after
/// the engine has blocked SIGINT and SIGTERM for its signalfd, which only
/// blocks them on the thread that asks and the threads it starts after. A
/// thread started before would take the signal itself, and its default
/// action ends tonish without its orderly quit.
pub fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    if cfg!(test) {
        return;
    }
    STARTED.call_once(follow_from_now);
}

fn follow_from_now() {
    let Some(dir) = folder() else {
        return;
    };
    let events = match UnixStream::connect(dir.join(".socket2.sock")) {
        Ok(s) => s,
        Err(e) => {
            warn!(folder = %dir.display(), "cannot follow Hyprland: {e}");
            return;
        }
    };
    refresh(&dir);
    info!("following Hyprland's monitors and workspaces");
    crate::sync::spawn("hyprland", "Hyprland's workspaces", move || {
        follow(&dir, events)
    });
}

/// Hyprland's sockets, where its instance names them; older versions kept
/// them under /tmp.
fn folder() -> Option<PathBuf> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    (runtime.into_iter())
        .map(|r| r.join("hypr"))
        .chain([PathBuf::from("/tmp/hypr")])
        .map(|d| d.join(&signature))
        .find(|d| d.join(".socket.sock").exists())
}

fn follow(dir: &Path, events: UnixStream) {
    let mut events = BufReader::new(events);
    let mut line = String::new();
    loop {
        line.clear();
        match events.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                warn!("cannot read Hyprland's events: {e}");
                break;
            }
        }
        let mut wanted = take(&line);
        // A switch comes as a burst, of a workspace's event, a monitor's
        // and more: one read for all that arrived together.
        while events.buffer().contains(&b'\n') {
            line.clear();
            if events.read_line(&mut line).is_err() {
                break;
            }
            wanted |= take(&line);
        }
        if wanted {
            refresh(dir);
        }
    }
    warn!("Hyprland's event socket closed, so the workspaces stay as they were");
}

/// Whether event `line` asks for a read, after noting a window's call for
/// attention, or that one was looked at.
fn take(line: &str) -> bool {
    let (event, data) = line.trim_end().split_once(">>").unwrap_or((line, ""));
    let address = data
        .split(',')
        .next()
        .unwrap_or("")
        .trim_start_matches("0x");
    match event {
        "urgent" => {
            let mut urgent = lock(&URGENT);
            if !urgent.iter().any(|a| a == address) {
                urgent.push(address.into());
            }
        }
        "activewindowv2" => lock(&URGENT).retain(|a| a != address),
        _ => {}
    }
    EVENTS.contains(&event)
}

fn refresh(dir: &Path) {
    match read(dir) {
        Ok(desktop) => {
            let mut kept = lock(&DESKTOP);
            if kept.as_ref() != Some(&desktop) {
                debug!(desktop = %shown(&desktop), "Hyprland's desktop changed");
                *kept = Some(desktop);
                GENERATION.fetch_add(1, Ordering::Relaxed);
                CHANGED.store(true, Ordering::Relaxed);
                engine::nudge();
            }
        }
        Err(e) => warn!("cannot read Hyprland's monitors and workspaces: {e}"),
    }
}

// ── Reading ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct RawMonitor {
    id: i64,
    name: String,
    focused: bool,
    #[serde(rename = "activeWorkspace")]
    workspace: RawRef,
    #[serde(rename = "specialWorkspace")]
    special: RawRef,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    scale: f32,
    #[serde(default)]
    transform: i64,
}

/// A monitor's workspace, or a window's. With none, as a monitor's special
/// workspace mostly is, Hyprland gives an empty name.
#[derive(Deserialize)]
struct RawRef {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    name: String,
}

impl RawRef {
    fn id(&self) -> i64 {
        self.id.unwrap_or_else(|| special_id(&self.name))
    }
}

/// An id for special workspace `name`, which Hyprland 0.57 gives none,
/// for it and for the windows on it alike: negative, as older versions'
/// are, and the same for the name each time it is read.
fn special_id(name: &str) -> i64 {
    let hash = (name.bytes()).fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    -1000 - (hash % 1_000_000) as i64
}

#[derive(Deserialize)]
struct RawWorkspace {
    #[serde(default)]
    id: Option<i64>,
    name: String,
    monitor: String,
    windows: u32,
    #[serde(default)]
    lastwindowtitle: String,
    #[serde(default)]
    hasfullscreen: bool,
}

#[derive(Deserialize)]
struct RawClient {
    address: String,
    #[serde(default = "yes")]
    mapped: bool,
    #[serde(default)]
    hidden: bool,
    at: (f32, f32),
    size: (f32, f32),
    workspace: RawRef,
    #[serde(default)]
    floating: bool,
    #[serde(default)]
    monitor: i64,
    class: String,
    title: String,
    #[serde(default)]
    pid: i64,
    #[serde(default = "never", rename = "focusHistoryID")]
    focus: i64,
}

fn never() -> i64 {
    i64::MAX
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct RawRule {
    #[serde(rename = "workspaceString")]
    workspace: String,
}

fn read(dir: &Path) -> Result<Desktop, String> {
    let (monitors, workspaces) = (ask(dir, "j/monitors")?, ask(dir, "j/workspaces")?);
    let clients = ask(dir, "j/clients")?;
    // Older Hyprlands may lack the request; the rules only add the empty
    // special workspaces.
    let rules = ask(dir, "j/workspacerules").ok();
    desktop_of(&monitors, &workspaces, &clients, rules.as_deref())
}

/// The desktop Hyprland's answers to `j/monitors`, `j/workspaces`,
/// `j/clients` and `j/workspacerules` tell, apart from asking for them, so
/// that the tests can make them up.
fn desktop_of(
    monitors: &str,
    workspaces: &str,
    clients: &str,
    rules: Option<&str>,
) -> Result<Desktop, String> {
    let monitors: Vec<RawMonitor> = parse(monitors)?;
    let workspaces: Vec<RawWorkspace> = parse(workspaces)?;
    let clients: Vec<RawClient> = parse(clients)?;
    let rules: Vec<RawRule> = rules.and_then(|t| parse(t).ok()).unwrap_or_default();
    // By the workspace, rather than a window's own state, which a window
    // left fullscreen on a workspace not shown keeps too.
    let full = |name: &str| (workspaces.iter()).any(|w| w.name == name && w.hasfullscreen);
    let monitors: Vec<Monitor> = (monitors.into_iter())
        .map(|m| {
            // A turned monitor is as high as it is wide unturned.
            let (w, h) = if m.transform % 2 == 1 {
                (m.height, m.width)
            } else {
                (m.width, m.height)
            };
            let scale = if m.scale > 0.0 { m.scale } else { 1.0 };
            let fullscreen = full(&m.workspace.name) || full(&m.special.name);
            Monitor {
                id: m.id,
                name: m.name,
                focused: m.focused,
                workspace: m.workspace.id(),
                special: Some(m.special.name).filter(|n| !n.is_empty()),
                fullscreen,
                x: m.x,
                y: m.y,
                width: w / scale,
                height: h / scale,
            }
        })
        .collect();
    let mut workspaces: Vec<Workspace> = (workspaces.into_iter())
        .map(|w| Workspace {
            // Special workspaces have negative ids, and names that start so.
            special: w.id.is_none_or(|id| id < 0) || w.name.starts_with("special"),
            id: w.id.unwrap_or_else(|| special_id(&w.name)),
            name: w.name,
            monitor: w.monitor,
            windows: w.windows,
            title: w.lastwindowtitle,
        })
        .collect();
    workspaces.sort_by_key(|w| (w.special, w.id));
    // What shows now is looked at, so that what asked there has its answer.
    let looked: Vec<i64> = (monitors.iter())
        .flat_map(|m| {
            let special = (m.special.as_ref())
                .and_then(|s| workspaces.iter().find(|w| &w.name == s))
                .map(|w| w.id);
            [Some(m.workspace), special]
        })
        .flatten()
        .collect();
    let mut urgent = lock(&URGENT);
    let clients: Vec<Client> = (clients.into_iter())
        .filter(|c| c.mapped && !c.hidden)
        .map(|c| {
            let address = c.address.trim_start_matches("0x").to_owned();
            if looked.contains(&c.workspace.id()) {
                urgent.retain(|a| *a != address);
            }
            Client {
                urgent: urgent.contains(&address),
                address,
                class: c.class,
                title: c.title,
                pid: c.pid,
                workspace: c.workspace.id(),
                monitor: c.monitor,
                at: c.at,
                size: c.size,
                floating: c.floating,
                focus: c.focus,
            }
        })
        .collect();
    drop(urgent);
    let mut specials: Vec<String> = Vec::new();
    for r in rules {
        if r.workspace.starts_with("special:") && !specials.contains(&r.workspace) {
            specials.push(r.workspace);
        }
    }
    Ok(Desktop {
        monitors,
        workspaces,
        clients,
        specials,
    })
}

fn parse<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

fn ask(dir: &Path, what: &str) -> Result<String, String> {
    let mut s = UnixStream::connect(dir.join(".socket.sock")).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
    s.write_all(what.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = String::new();
    s.read_to_string(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// One line for the log, such as `DP-1* 三 (special:music), DP-3 五
/// fullscreen; 一 0 on DP-1, 二 2 on DP-1`.
fn shown(d: &Desktop) -> String {
    let name = |id: i64| {
        (d.workspaces.iter())
            .find(|w| w.id == id)
            .map_or_else(|| id.to_string(), |w| w.name.clone())
    };
    let monitors: Vec<String> = (d.monitors.iter())
        .map(|m| {
            let focus = if m.focused { "*" } else { "" };
            let special = m.special.as_ref().map(|s| format!(" ({s})"));
            let full = if m.fullscreen { " fullscreen" } else { "" };
            format!(
                "{}{focus} {}{}{full}",
                m.name,
                name(m.workspace),
                special.unwrap_or_default()
            )
        })
        .collect();
    let workspaces: Vec<String> = (d.workspaces.iter())
        .map(|w| format!("{} {} on {}", w.name, w.windows, w.monitor))
        .collect();
    format!("{}; {}", monitors.join(", "), workspaces.join(", "))
}

// ── Switching ───────────────────────────────────────────────────────────────

/// Which form Hyprland takes a dispatcher in: unknown yet, its Lua
/// config's, `hl.dsp.focus({ workspace = 2 })`, or the older one's,
/// `workspace 2`. A Lua config refuses the older form, and the older
/// config knows no Lua, so the first that works is kept.
static FORM: AtomicU8 = AtomicU8::new(0);
const LUA: u8 = 1;
const CLASSIC: u8 = 2;

/// Shows workspace `id` on its monitor, and moves the focus there.
pub fn go(id: i64) {
    dispatch(
        format!("hl.dsp.focus({{ workspace = {id} }})"),
        format!("workspace {id}"),
    );
}

/// Shows special workspace `name` over the focused monitor, or hides it.
pub fn toggle_special(name: &str) {
    let short = short(name).to_owned();
    dispatch(
        format!("hl.dsp.workspace.toggle_special({short:?})"),
        format!("togglespecialworkspace {short}"),
    );
}

/// Shows window `c` where it is: its special workspace, where that is
/// hidden, which focuses a window on it; else focuses the window, which
/// switches its monitor to its workspace.
pub fn show_window(c: &Client) {
    let special = desktop().and_then(|d| {
        let w = d.workspace(c.workspace)?;
        let hidden = w.special
            && !d
                .monitors
                .iter()
                .any(|m| m.special.as_ref() == Some(&w.name));
        hidden.then(|| w.name.clone())
    });
    match special {
        Some(name) => toggle_special(&name),
        None => {
            let address = &c.address;
            dispatch(
                format!("hl.dsp.focus({{ window = \"address:0x{address}\" }})"),
                format!("focuswindow address:0x{address}"),
            );
        }
    }
}

/// On a thread, as Hyprland answers once it has switched, which a frame
/// should not wait for.
fn dispatch(lua: String, classic: String) {
    let Some(dir) = folder() else {
        return;
    };
    crate::sync::spawn("hyprland-dispatch", "a workspace switch", move || {
        let form = FORM.load(Ordering::Relaxed);
        let mut reply = String::new();
        for (kind, text) in [(LUA, &lua), (CLASSIC, &classic)] {
            if form != 0 && form != kind {
                continue;
            }
            match ask(&dir, &format!("dispatch {text}")) {
                Ok(r) if r.trim() == "ok" => {
                    FORM.store(kind, Ordering::Relaxed);
                    return;
                }
                Ok(r) => reply = r,
                Err(e) => reply = e,
            }
        }
        warn!(reply = %reply.trim(), "Hyprland refused a workspace switch");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hyprland's answer to `j/monitors` for DP-1 showing workspace 1 and
    /// DP-3 showing workspace 2, with special workspace `special` over
    /// DP-1, or none where it is empty.
    fn monitors(special: &str) -> String {
        let monitor = |id: i64, name: &str, workspace: i64, special: &str| {
            format!(
                r#"{{ "id": {id}, "name": "{name}", "focused": {focused},
                    "activeWorkspace": {{ "id": {workspace}, "name": "{workspace}" }},
                    "specialWorkspace": {{ "id": 0, "name": "{special}" }},
                    "x": {x}, "y": 0, "width": 1920, "height": 1080, "scale": 1 }}"#,
                focused = id == 0,
                x = id * 1920,
            )
        };
        format!(
            "[{}, {}]",
            monitor(0, "DP-1", 1, special),
            monitor(1, "DP-3", 2, "")
        )
    }

    /// Hyprland's answer to `j/workspaces`: workspaces 1 to 3 and a special
    /// one, those named in `holding` with a fullscreen window.
    fn workspaces(holding: &[&str]) -> String {
        let workspace = |id: i64, name: &str, monitor: &str| {
            format!(
                r#"{{ "id": {id}, "name": "{name}", "monitor": "{monitor}", "windows": 1,
                    "hasfullscreen": {} }}"#,
                holding.contains(&name),
            )
        };
        format!(
            "[{}, {}, {}, {}]",
            workspace(1, "1", "DP-1"),
            workspace(2, "2", "DP-3"),
            workspace(3, "3", "DP-1"),
            workspace(-98, "special:music", "DP-1"),
        )
    }

    /// Which monitors show a fullscreen window, by name, with special
    /// workspace `special` shown over DP-1, and the workspaces named in
    /// `holding` holding a fullscreen window.
    fn full(special: &str, holding: &[&str]) -> Vec<String> {
        let d = desktop_of(&monitors(special), &workspaces(holding), "[]", None).unwrap();
        (d.monitors.into_iter())
            .filter(|m| m.fullscreen)
            .map(|m| m.name)
            .collect()
    }

    #[test]
    fn a_monitor_whose_workspace_has_a_fullscreen_window_is_fullscreen() {
        assert_eq!(full("", &["2"]), ["DP-3"]);
        assert!(full("", &[]).is_empty());
    }

    /// As Hyprland keeps a window fullscreen on a workspace it has hidden.
    #[test]
    fn a_fullscreen_window_on_a_workspace_not_shown_leaves_its_monitor_as_it_is() {
        assert!(full("", &["3"]).is_empty());
        assert!(full("", &["special:music"]).is_empty());
    }

    #[test]
    fn a_special_workspace_with_a_fullscreen_window_makes_its_monitor_fullscreen() {
        assert_eq!(full("special:music", &["special:music"]), ["DP-1"]);
    }

    /// Workspaces from a Hyprland that says nothing of fullscreen windows.
    #[test]
    fn workspaces_without_hasfullscreen_show_no_fullscreen_window() {
        let workspaces = r#"[{ "id": 1, "name": "1", "monitor": "DP-1", "windows": 1 }]"#;
        let d = desktop_of(&monitors(""), workspaces, "[]", None).unwrap();
        assert!(d.monitors.iter().all(|m| !m.fullscreen));
    }

    /// Hyprland sends `fullscreen>>1` as a window enters fullscreen and
    /// `fullscreen>>0` as it leaves.
    #[test]
    fn the_fullscreen_event_reads_the_desktop_again() {
        assert!(take("fullscreen>>1\n"));
        assert!(take("fullscreen>>0\n"));
        assert!(!take("openlayer>>tonish\n"));
    }

    #[test]
    fn without_hyprland_no_monitor_is_fullscreen() {
        assert!(!fullscreen("DP-1"));
    }
}
