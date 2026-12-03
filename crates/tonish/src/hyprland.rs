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
    /// window in fullscreen, covering the monitor, rather than one
    /// maximized into the room the bars and the frame keep.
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
    /// How it tiles, as Hyprland names the layout: "master", "scrolling",
    /// "dwindle", "monocle", or the name a layout from Lua or a plugin
    /// registers. Empty from a Hyprland that doesn't say.
    pub layout: String,
}

/// Where the view is along a scrolling workspace's row of columns, by
/// their places on the monitor: from the left, or from the top on a row
/// that runs down or up, whichever way the row itself runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    pub count: usize,
    /// The first column in view, and how many are in view from it.
    pub first: usize,
    pub shown: usize,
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

    /// The workspace monitor `name` shows, by its connector's name: the
    /// special workspace shown over its own, while one is.
    pub fn shown_on(&self, name: &str) -> Option<&Workspace> {
        let m = self.monitors.iter().find(|m| m.name == name)?;
        let special =
            (m.special.as_ref()).and_then(|s| self.workspaces.iter().find(|w| &w.name == s));
        special.or_else(|| self.workspace(m.workspace))
    }

    /// How the workspace monitor `name` shows tiles, where Hyprland says.
    pub fn layout(&self, name: &str) -> Option<&str> {
        let w = self.shown_on(name)?;
        Some(w.layout.as_str()).filter(|l| !l.is_empty())
    }

    /// Where the view is along the row of columns of the scrolling
    /// workspace monitor `name` shows, while a column lies out of view.
    ///
    /// Hyprland places the columns out of view past the monitor's edges
    /// rather than hiding them (`ScrollTapeController::calculateStripBox`,
    /// v0.57.2), and `j/clients` gives the places a scroll is taking the
    /// windows to rather than where its animation has them
    /// (`GEOMETRIC_GOAL` in `ipc/s1/Commands.cpp`), so the tiled windows'
    /// places give the columns. They give the row's direction too, which a
    /// workspace rule may set apart from `scrolling:direction`
    /// (`getDynamicDirection`): it runs the way a window lies out of view.
    /// With every column in view, a row across can't be told from a column
    /// of rows, so there is no answer then.
    pub fn columns(&self, name: &str) -> Option<Columns> {
        let m = self.monitors.iter().find(|m| m.name == name)?;
        let w = self.shown_on(name)?;
        // A fullscreen window covers the row, whose windows keep their
        // places behind it.
        if w.layout != "scrolling" || m.fullscreen {
            return None;
        }
        let tiled: Vec<&Client> = self.clients_on(w.id).filter(|c| !c.floating).collect();
        let within = |(at, size): (f32, f32), (from, span): (f32, f32)| {
            (from..=from + span).contains(&(at + size / 2.0))
        };
        let x: fn(&Client) -> (f32, f32) = |c| (c.at.0, c.size.0);
        let y: fn(&Client) -> (f32, f32) = |c| (c.at.1, c.size.1);
        let (along, monitor) = if tiled.iter().any(|c| !within(x(c), (m.x, m.width))) {
            (x, (m.x, m.width))
        } else if tiled.iter().any(|c| !within(y(c), (m.y, m.height))) {
            (y, (m.y, m.height))
        } else {
            return None;
        };
        let mut places: Vec<(f32, f32)> = tiled.iter().map(|c| along(c)).collect();
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The windows of a column share its edge, which Hyprland gives in
        // whole pixels; a pixel apart leaves room for its rounding.
        let mut columns: Vec<(f32, f32)> = Vec::new();
        for p in places {
            if columns.last().is_none_or(|c| p.0 - c.0 > 1.0) {
                columns.push(p);
            }
        }
        let shown: Vec<usize> = (0..columns.len())
            .filter(|&i| within(columns[i], monitor))
            .collect();
        Some(Columns {
            count: columns.len(),
            first: *shown.first()?,
            shown: shown.len(),
        })
    }

    /// For the tests, which follow no Hyprland of the machine's: four
    /// workspaces on one monitor, the second in use, and two special ones.
    #[cfg(test)]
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
            layout: "master".into(),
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

/// Whether monitor `name`, by its connector's name, shows a window in
/// fullscreen, as [`Monitor::fullscreen`] has it; never outside Hyprland.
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
    // A layout's change posts no event of its own (`updateWorkspaceLayouts`
    // in `WorkspaceAlgoMatcher.cpp`, v0.57.2), but a reload of Hyprland's
    // settings may change one, and costs nothing to follow.
    "configreloaded",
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
    refresh_in(&dir);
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
            refresh_in(dir);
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

/// Reads the desktop again at once, on the calling thread, as the reader
/// does after an event: for a change Hyprland posts no event for, as a
/// workspace's layout's, which a message asks to be read.
pub fn refresh() {
    // The tests' desktop is a stand-in, which a read of the machine's
    // Hyprland, the user's, would replace.
    if cfg!(test) {
        return;
    }
    if let Some(dir) = folder() {
        refresh_in(&dir);
    }
}

fn refresh_in(dir: &Path) {
    // One read at a time, so that a read on request and one after an event
    // can't keep their desktops in the other order, the older last.
    static READING: Mutex<()> = Mutex::new(());
    let _reading = lock(&READING);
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
    #[serde(default, rename = "tiledLayout")]
    tiled_layout: String,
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
    #[serde(default)]
    fullscreen: Option<FullscreenMode>,
}

/// A window's `fullscreen`: since Hyprland v0.42 its mode, 1 maximized and
/// 2 fullscreen, which v0.42's bits could make both at once, as 3; before
/// v0.42, whether it is either.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum FullscreenMode {
    Mode(u8),
    Either(bool),
}

impl FullscreenMode {
    fn covers(self) -> bool {
        match self {
            FullscreenMode::Mode(mode) => mode & 2 != 0,
            FullscreenMode::Either(on) => on,
        }
    }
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
    // left fullscreen on a workspace not shown keeps too. A workspace
    // counts a maximized window too, which covers nothing, so its windows'
    // modes have the last word, where they give one.
    let covered = |name: &str| {
        let mut modes = (clients.iter())
            .filter(|c| c.workspace.name == name)
            .filter_map(|c| c.fullscreen)
            .peekable();
        modes.peek().is_none() || modes.any(FullscreenMode::covers)
    };
    let full = |name: &str| {
        (workspaces.iter()).any(|w| w.name == name && w.hasfullscreen) && covered(name)
    };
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
            layout: w.tiled_layout,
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
/// fullscreen; 一 0 on DP-1 master, 二 2 on DP-1 scrolling`.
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
        .map(|w| {
            let line = format!("{} {} on {} {}", w.name, w.windows, w.monitor, w.layout);
            line.trim_end().to_owned()
        })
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
        "a workspace switch",
        format!("hl.dsp.focus({{ workspace = {id} }})"),
        format!("workspace {id}"),
    );
}

/// Shows special workspace `name` over the focused monitor, or hides it.
pub fn toggle_special(name: &str) {
    let short = short(name).to_owned();
    dispatch(
        "a workspace switch",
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
                "a workspace switch",
                format!("hl.dsp.focus({{ window = \"address:0x{address}\" }})"),
                format!("focuswindow address:0x{address}"),
            );
        }
    }
}

/// Ends Hyprland, and the session with it, as its own `exit` does. Returns
/// whether there was a Hyprland to ask.
pub fn exit() -> bool {
    if folder().is_none() {
        return false;
    }
    dispatch("logging out", "hl.dsp.exit()".into(), "exit".into());
    true
}

/// On a thread, as Hyprland answers once it has switched, which a frame
/// should not wait for. `what` names it for the log.
fn dispatch(what: &'static str, lua: String, classic: String) {
    let Some(dir) = folder() else {
        return;
    };
    crate::sync::spawn("hyprland-dispatch", what, move || {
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
        warn!(what, reply = %reply.trim(), "Hyprland refused a dispatch");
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

    /// Hyprland's workspaces count a maximized window as fullscreen too,
    /// which keeps to the room the bars and the frame keep; the window's own
    /// mode tells the two apart, as v0.57 gives it (2 fullscreen), as v0.42
    /// did in bits (3 both at once), and before v0.42 as a yes or a no.
    #[test]
    fn only_a_window_that_covers_the_monitor_makes_it_fullscreen() {
        let on_2 = |fullscreen: &str| {
            let client = format!(
                r#"[{{ "address": "0x1", "at": [0, 0], "size": [10, 10],
                    "workspace": {{ "id": 2, "name": "2" }}, "class": "game",
                    "title": "game", "fullscreen": {fullscreen} }}]"#
            );
            let d = desktop_of(&monitors(""), &workspaces(&["2"]), &client, None).unwrap();
            d.monitors.iter().any(|m| m.name == "DP-3" && m.fullscreen)
        };
        assert!(on_2("2") && on_2("3") && on_2("true"));
        assert!(!on_2("1") && !on_2("0") && !on_2("false"));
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

    // ── Layouts ─────────────────────────────────────────────────────────────

    /// Hyprland's answer to `j/workspaces`, as [`workspaces`] has them, with
    /// workspace 1 tiling as `first`, 2 as `second` and the special one as
    /// `special`, each without `tiledLayout` where it is empty, and those
    /// named in `holding` with a fullscreen window.
    fn tiled(first: &str, second: &str, special: &str, holding: &[&str]) -> String {
        let workspace = |id: i64, name: &str, monitor: &str, layout: &str| {
            let layout = match layout {
                "" => String::new(),
                l => format!(r#", "tiledLayout": "{l}""#),
            };
            format!(
                r#"{{ "id": {id}, "name": "{name}", "monitor": "{monitor}", "windows": 1,
                    "hasfullscreen": {}{layout} }}"#,
                holding.contains(&name),
            )
        };
        format!(
            "[{}, {}, {}]",
            workspace(1, "1", "DP-1", first),
            workspace(2, "2", "DP-3", second),
            workspace(-98, "special:music", "DP-1", special),
        )
    }

    fn layouts(special: &str, workspaces: &str) -> [Option<String>; 2] {
        let d = desktop_of(&monitors(special), workspaces, "[]", None).unwrap();
        ["DP-1", "DP-3"].map(|m| d.layout(m).map(str::to_owned))
    }

    #[test]
    fn a_monitor_s_layout_is_its_workspace_s() {
        let workspaces = tiled("master", "scrolling", "dwindle", &[]);
        let want = [Some("master".into()), Some("scrolling".into())];
        assert_eq!(layouts("", &workspaces), want);
        let d = desktop_of(&monitors(""), &workspaces, "[]", None).unwrap();
        assert_eq!(d.layout("HDMI-A-1"), None, "no such monitor");
    }

    #[test]
    fn a_special_workspace_shown_gives_its_layout() {
        let workspaces = tiled("master", "scrolling", "monocle", &[]);
        let want = [Some("monocle".into()), Some("scrolling".into())];
        assert_eq!(layouts("special:music", &workspaces), want);
    }

    /// From a Hyprland older than the layouts in `j/workspaces`, which
    /// names none.
    #[test]
    fn a_workspace_without_tiled_layout_has_none() {
        assert_eq!(layouts("", &workspaces(&[])), [None, None]);
        let workspaces = tiled("", "scrolling", "", &[]);
        assert_eq!(layouts("", &workspaces), [None, Some("scrolling".into())]);
    }

    #[test]
    fn a_lua_layout_keeps_its_own_name() {
        let workspaces = tiled("spiral-of-mine", "master", "", &[]);
        assert_eq!(
            layouts("", &workspaces)[0].as_deref(),
            Some("spiral-of-mine")
        );
    }

    /// Hyprland posts no event as a layout changes, but sends
    /// `configreloaded>>` once its settings are read again.
    #[test]
    fn a_reload_of_hyprland_s_settings_reads_the_desktop_again() {
        assert!(take("configreloaded>>\n"));
    }

    // ── Columns ─────────────────────────────────────────────────────────────

    /// A window on workspace 1, the scrolling one on DP-1, at `at`, `size`
    /// large.
    fn window(at: (f32, f32), size: (f32, f32)) -> String {
        format!(
            r#"{{ "address": "0x{x}{y}", "at": [{}, {}], "size": [{}, {}],
                "workspace": {{ "id": 1, "name": "1" }}, "class": "kitty",
                "title": "kitty" }}"#,
            at.0,
            at.1,
            size.0,
            size.1,
            x = at.0.abs(),
            y = at.1.abs(),
        )
    }

    fn floating(at: (f32, f32), size: (f32, f32)) -> String {
        window(at, size).replacen('{', r#"{ "floating": true, "#, 1)
    }

    /// A column of the scrolling row on DP-1, its left edge at `x`: a
    /// window as high as the monitor, 940 wide.
    fn column(x: f32) -> String {
        window((x, 0.0), (940.0, 1080.0))
    }

    /// The columns on DP-1 of `windows`, with workspace 1 tiling as
    /// `layout`, and fullscreen where said.
    fn columns_of(windows: &[String], layout: &str, fullscreen: bool) -> Option<Columns> {
        let holding: &[&str] = if fullscreen { &["1"] } else { &[] };
        let workspaces = tiled(layout, "master", "", holding);
        let clients = format!("[{}]", windows.join(", "));
        let d = desktop_of(&monitors(""), &workspaces, &clients, None).unwrap();
        d.columns("DP-1")
    }

    fn columns(windows: &[String]) -> Option<Columns> {
        columns_of(windows, "scrolling", false)
    }

    /// The two windows stacked in the third column, one of them a pixel
    /// off its edge as Hyprland's rounding may leave it, count once.
    #[test]
    fn a_scrolling_workspace_s_windows_are_grouped_into_columns_by_their_left_edge() {
        let mut windows = [-1900.0, -950.0, 10.0, 960.0, 1910.0].map(column).to_vec();
        windows.push(window((11.0, 545.0), (940.0, 535.0)));
        let want = Columns {
            count: 5,
            first: 2,
            shown: 2,
        };
        assert_eq!(columns(&windows), Some(want));
    }

    /// Half in view counts by its middle: the column from -400 shows its
    /// larger part, and the one from 1500 its smaller.
    #[test]
    fn a_column_whose_middle_lies_on_the_monitor_is_in_view() {
        let windows = [-1340.0, -400.0, 560.0, 1500.0].map(column);
        let want = Columns {
            count: 4,
            first: 1,
            shown: 2,
        };
        assert_eq!(columns(&windows), Some(want));
    }

    #[test]
    fn floating_windows_are_no_columns() {
        let mut windows = [-950.0, 10.0, 960.0].map(column).to_vec();
        windows.push(floating((-1800.0, 100.0), (600.0, 400.0)));
        windows.push(floating((2400.0, 100.0), (600.0, 400.0)));
        let want = Columns {
            count: 3,
            first: 1,
            shown: 2,
        };
        assert_eq!(columns(&windows), Some(want));
        // In view but for a floating window: no column lies out of view.
        let windows = [
            column(10.0),
            column(960.0),
            floating((-1800.0, 100.0), (600.0, 400.0)),
        ];
        assert_eq!(columns(&windows), None);
    }

    /// As with `scrolling:direction` down, where the row runs from the
    /// monitor's top to below its bottom.
    #[test]
    fn a_tape_running_down_groups_by_the_top_edge() {
        let row = |y: f32| window((10.0, y), (1900.0, 1060.0));
        let mut windows = [-1070.0, 10.0, 1090.0].map(row).to_vec();
        windows.push(window((970.0, 1090.0), (940.0, 1060.0)));
        let want = Columns {
            count: 3,
            first: 1,
            shown: 1,
        };
        assert_eq!(columns(&windows), Some(want));
    }

    /// With every column in view, a row across can't be told from a column
    /// of rows, and nothing would show anyway.
    #[test]
    fn with_every_column_in_view_there_are_no_columns() {
        assert_eq!(columns(&[column(10.0), column(960.0)]), None);
        assert_eq!(columns(&[]), None);
    }

    #[test]
    fn other_layouts_have_no_columns() {
        let windows = [-950.0, 10.0, 960.0].map(column);
        for layout in ["master", "dwindle", "monocle", "spiral-of-mine", ""] {
            assert_eq!(columns_of(&windows, layout, false), None, "{layout}");
        }
    }

    /// The row keeps its places behind a fullscreen window.
    #[test]
    fn a_fullscreen_window_covers_the_columns() {
        let windows = [-950.0, 10.0, 960.0].map(column);
        assert!(columns_of(&windows, "scrolling", false).is_some());
        assert_eq!(columns_of(&windows, "scrolling", true), None);
    }
}
