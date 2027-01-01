//! Hyprland's own view of the desktop: which monitor has the focus, the
//! workspaces and special workspaces on each, the windows on them, and the
//! room the layer surfaces and Hyprland's gaps keep round the windows, by
//! which [`Desktop::maximised`] tells a window that fills its monitor. Read
//! from its sockets rather than with hyprctl: the event socket tells at
//! once when most of it changes, and a request on the other answers within
//! a millisecond, without a process for each. A window resized, or moved
//! along a scrolling workspace, posts no event, so while the shell follows
//! the windows' sizes ([`follow_sizes`]), the reader asks for the window
//! with the focus between the events too.
//!
//! The game mode and the window looks read and set Hyprland's looks here
//! too ([`options`], [`configure`]), and hear through [`reloaded`] that
//! Hyprland read its settings again, which sets its looks back to what its
//! config says.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use renderer::Rgba;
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
    pub gaps: Gaps,
}

/// What Hyprland's options keep round a tiled window, in logical pixels,
/// each side in CSS's order: top, right, bottom, left. A workspace's own
/// rule is left out on purpose, as [`Desktop::maximised`] says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gaps {
    /// `general:gaps_out`, between the windows and the room the layer
    /// surfaces keep.
    pub outer: [f32; 4],
    /// `general:gaps_in`, between two windows, which the scrolling layout
    /// keeps between a column and the sides of the room too
    /// (`targetBoxWithGaps` in `ScrollingAlgorithm.cpp`, v0.57.2).
    pub inner: [f32; 4],
    /// `general:border_size`: the border lies outside the box `j/clients`
    /// gives a window.
    pub border: f32,
}

/// How far short of a side of the room a window that fills it may stop
/// besides the gaps, in logical pixels: Hyprland rounds a window's box to
/// whole pixels (`CWindowTarget::updatePos`, v0.57.2), and `j/clients`
/// cuts its place and size to whole pixels again.
const ROUNDING: f32 = 2.0;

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
    /// One of those windows is an app's rather than tonish's own settings.
    /// The settings filling the monitor still cover the bar, but they are
    /// what the user looks at, so they hold no notification back.
    pub app_fullscreen: bool,
    /// The room the layer surfaces keep for windows along each of its
    /// edges, tonish's own included, in logical pixels, in CSS's order:
    /// top, right, bottom, left.
    pub reserved: [f32; 4],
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

    /// Whether monitor `name` shows a window maximised, as `bar.hide`
    /// takes it: an app's tiled window, on its workspace or the special
    /// workspace shown over it, that fills the room the layout has for
    /// windows there, as a lone window, a column as wide as the monitor or
    /// Hyprland's own maximise makes it. A floating window never counts,
    /// however large, and neither do tonish's own settings, which show
    /// their changes to the bar on it.
    ///
    /// The room is the monitor less what the layer surfaces keep along
    /// each edge, less the outer gaps, with `room` in place of what tonish
    /// keeps there now where it is more: tonish's room with its bar shown,
    /// in logical pixels, in CSS's order. Judged against the room tonish
    /// keeps now, the answer could undo itself: as the bar hides, Hyprland
    /// keeps less room and lays the window out again, and a read of the
    /// desktop between the two would find the window short of the larger
    /// room. A window that fills the room the bar shown leaves
    /// fills it laid out in either.
    ///
    /// The outer gaps are Hyprland's options rather than a workspace
    /// rule's: a rule that sets wider ones round a lone window keeps it off
    /// the edges on purpose. A window may stop short of each side by the
    /// inner gap, which the scrolling layout keeps there, and by a pixel or
    /// two of Hyprland's rounding, `ROUNDING`.
    pub fn maximised(&self, name: &str, room: [f32; 4]) -> bool {
        let Some(m) = self.monitors.iter().find(|m| m.name == name) else {
            return false;
        };
        let (g, b) = (self.gaps, self.gaps.border);
        // How far in from each of the monitor's edges the window's border
        // may start.
        let side = |i: usize| m.reserved[i].max(room[i]) + g.outer[i] + g.inner[i] + ROUNDING;
        let [top, right, bottom, left] = [0, 1, 2, 3].map(side);
        let special = (m.special.as_ref())
            .and_then(|s| self.workspaces.iter().find(|w| &w.name == s))
            .map(|w| w.id);
        let own = i64::from(std::process::id());
        (self.clients.iter())
            .filter(|c| c.workspace == m.workspace || Some(c.workspace) == special)
            .filter(|c| !c.floating && c.pid != own)
            .any(|c| {
                c.at.0 - b <= m.x + left
                    && c.at.1 - b <= m.y + top
                    && c.at.0 + c.size.0 + b >= m.x + m.width - right
                    && c.at.1 + c.size.1 + b >= m.y + m.height - bottom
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
            app_fullscreen: false,
            reserved: [0.0; 4],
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
            gaps: Gaps::default(),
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
static RELOADED: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// When the latest change [`GENERATION`] counts was read.
static CHANGED_AT: Mutex<Option<Instant>> = Mutex::new(None);
/// Read with the first read of the desktop and again after each reload of
/// Hyprland's settings, which may set the animations otherwise, rather than
/// with every read.
static SLIDE: Mutex<Duration> = Mutex::new(Duration::ZERO);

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

/// Whether monitor `name` shows an app's window in fullscreen, as
/// [`Monitor::app_fullscreen`] has it; never outside Hyprland.
pub fn app_fullscreen(name: &str) -> bool {
    let desktop = lock(&DESKTOP);
    (desktop.as_ref())
        .is_some_and(|d| (d.monitors.iter()).any(|m| m.name == name && m.app_fullscreen))
}

/// The workspace monitor `name` shows under any special workspace, by
/// its id; none outside Hyprland.
pub fn workspace_on(name: &str) -> Option<i64> {
    let desktop = lock(&DESKTOP);
    Some(
        desktop
            .as_ref()?
            .monitors
            .iter()
            .find(|m| m.name == name)?
            .workspace,
    )
}

/// Whether monitor `name` shows a window maximised, as
/// [`Desktop::maximised`] has it with tonish's `room`; never outside
/// Hyprland.
pub fn maximised(name: &str, room: [f32; 4]) -> bool {
    let desktop = lock(&DESKTOP);
    (desktop.as_ref()).is_some_and(|d| d.maximised(name, room))
}

/// Whether the shell needs the windows' sizes followed: while any
/// monitor's `bar.hide` is `Hide.Maximised`.
static SIZES: AtomicBool = AtomicBool::new(false);

/// How often the window with the focus is asked for while [`SIZES`] holds.
/// Hyprland posts no event as a window or a scrolling layout's column is
/// resized, by a key or the pointer, or as a window moves along its
/// workspace, and the window resized or moved is almost always the one
/// with the focus. Each ask is one request, answered in 14 µs on the
/// user's machine (`j/activewindow`, against 135 µs for the seven requests
/// of a whole read; measured from Python on 17 December 2026), and the
/// desktop is read again only where the window has moved or changed its
/// size. Four asks a second follow a resize as it is made, for under
/// 0.1 ms a second.
const SIZES_EVERY: Duration = Duration::from_millis(250);

/// Has the windows' sizes followed too, or no longer, as `on` says. The
/// reader takes it up as it next wakes: at Hyprland's next event, or at its
/// next ask while it asks. Its first wait ends after a quarter of a second
/// either way, `SIZES_EVERY`, by when the shell has answered.
pub fn follow_sizes(on: bool) {
    SIZES.store(on, Ordering::Relaxed);
}

/// Whether the windows' sizes are followed, for the tests.
#[cfg(test)]
pub fn sizes_followed() -> bool {
    SIZES.load(Ordering::Relaxed)
}

/// tonish's own window among Hyprland's, the settings: the one window of
/// tonish's process, whose layer surfaces Hyprland lists as no clients.
pub fn own_window() -> Option<Client> {
    let desktop = lock(&DESKTOP);
    let own = i64::from(std::process::id());
    (desktop.as_ref()?.clients.iter())
        .find(|c| c.pid == own)
        .cloned()
}

pub fn desktop() -> Option<Desktop> {
    lock(&DESKTOP).clone()
}

/// How many windows ask for attention, as Hyprland was last read.
pub fn urgent() -> usize {
    (lock(&DESKTOP).as_ref()).map_or(0, |d| d.clients.iter().filter(|c| c.urgent).count())
}

/// Whether tonish runs in a Hyprland whose sockets answered.
pub fn present() -> bool {
    lock(&DESKTOP).is_some()
}

/// Hyprland's desktop as `desktop`, for the tests, which follow no
/// Hyprland of the machine's.
#[cfg(test)]
pub fn stand_in(desktop: Desktop) {
    *lock(&DESKTOP) = Some(desktop);
    *lock(&CHANGED_AT) = Some(Instant::now());
    GENERATION.fetch_add(1, Ordering::Relaxed);
    CHANGED.store(true, Ordering::Relaxed);
}

/// Hyprland's workspace slide as `slide`, for the tests.
#[cfg(test)]
pub fn stand_in_slide(slide: Duration) {
    *lock(&SLIDE) = slide;
}

/// Whether the desktop changed since this was last asked, which the shell
/// asks after each nudge, to draw the workspaces again.
pub fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Whether Hyprland read its settings again since this was last asked,
/// which sets its looks back to what its config says. The shell asks after
/// each nudge, for the game mode to set its own looks over them again.
pub fn reloaded() -> bool {
    RELOADED.swap(false, Ordering::Relaxed)
}

/// Event `line`, as Hyprland's socket would post it, for the tests, whose
/// Hyprland posts nothing.
#[cfg(test)]
pub(crate) fn post(line: &str) {
    take(line);
}

/// Counts the changes, so that each bar's widget can tell whether it drew
/// the latest.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// When tonish read the latest change of the desktop, a few milliseconds
/// after Hyprland made it; none outside Hyprland.
pub fn changed_at() -> Option<Instant> {
    *lock(&CHANGED_AT)
}

/// How long Hyprland takes to slide one workspace out and the next in, as
/// its `workspacesIn` animation has it; zero outside Hyprland, and where
/// that animation is off or gives no speed.
pub fn slide() -> Duration {
    *lock(&SLIDE)
}

// ── Following ────────────────────────────────────────────────────────────────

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
    read_slide(&dir);
    info!("following Hyprland's monitors and workspaces");
    crate::sync::spawn("hyprland", "Hyprland's workspaces", move || {
        follow(&dir, events)
    });
}

/// Hyprland's sockets, where its instance names them; older versions kept
/// them under /tmp.
#[cfg(not(test))]
fn folder() -> Option<PathBuf> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    (runtime.into_iter())
        .map(|r| r.join("hypr"))
        .chain([PathBuf::from("/tmp/hypr")])
        .map(|d| d.join(&signature))
        .find(|d| d.join(".socket.sock").exists())
}

/// The tests' Hyprland is the stand-in [`Answering`], or none: tests run
/// in the user's Hyprland would otherwise change it.
#[cfg(test)]
fn folder() -> Option<PathBuf> {
    lock(&ANSWERING).clone()
}

fn follow(dir: &Path, events: UnixStream) {
    let mut events = BufReader::new(events);
    let mut line = Vec::new();
    // The wait for an event ends after each ask's time while the shell
    // follows the sizes, and is set again only as that changes. A line cut
    // off by the end of a wait stays in `line`, for the rest to join it: as
    // bytes, since `read_line` drops what it read of a line cut inside a
    // character, and the rest then reads as no text, which ends the reader.
    let mut waiting = Some(SIZES_EVERY);
    set_wait(&events, waiting);
    // When the desktop was last read or the window with the focus asked
    // for: events the reader takes no notice of, which come more often
    // than the wait ends, still leave time to ask.
    let mut asked = Instant::now();
    loop {
        let waited = match events.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {
                let mut reloaded = line.starts_with(b"configreloaded>>");
                let mut wanted = take(&String::from_utf8_lossy(&line));
                line.clear();
                // A switch comes as a burst, of a workspace's event, a
                // monitor's and more: one read for all that arrived
                // together.
                while events.buffer().contains(&b'\n') {
                    if events.read_until(b'\n', &mut line).is_err() {
                        break;
                    }
                    reloaded |= line.starts_with(b"configreloaded>>");
                    wanted |= take(&String::from_utf8_lossy(&line));
                    line.clear();
                }
                if wanted {
                    refresh_in(dir);
                    asked = Instant::now();
                }
                if reloaded {
                    read_slide(dir);
                }
                false
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => true,
            Err(e) => {
                warn!("cannot read Hyprland's events: {e}");
                break;
            }
        };
        let sizes = SIZES.load(Ordering::Relaxed);
        if sizes && (waited || asked.elapsed() >= SIZES_EVERY) {
            asked = Instant::now();
            if resized(dir) {
                refresh_in(dir);
            }
        }
        let every = sizes.then_some(SIZES_EVERY);
        if every != waiting {
            waiting = every;
            set_wait(&events, waiting);
        }
    }
    warn!("Hyprland's event socket closed, so the workspaces stay as they were");
}

/// Has the wait for Hyprland's next event end after `every`, or never.
fn set_wait(events: &BufReader<UnixStream>, every: Option<Duration>) {
    if let Err(e) = events.get_ref().set_read_timeout(every) {
        warn!("cannot follow the windows' sizes: {e}");
    }
}

/// Whether the window with the focus is no longer where the desktop has it,
/// or as large. Not where there is no such window, Hyprland answers
/// nothing, or the desktop doesn't list the window, which is on its way in
/// or out, as an event says: the next ask asks again.
fn resized(dir: &Path) -> bool {
    #[derive(Deserialize)]
    struct Active {
        address: String,
        at: (f32, f32),
        size: (f32, f32),
    }
    // With no window focused, Hyprland answers `{}`.
    let Some(active) = (ask(dir, "j/activewindow").ok()).and_then(|t| parse::<Active>(&t).ok())
    else {
        return false;
    };
    let address = active.address.trim_start_matches("0x");
    let desktop = lock(&DESKTOP);
    let kept = (desktop.as_ref()).and_then(|d| d.clients.iter().find(|c| c.address == address));
    kept.is_some_and(|c| (c.at, c.size) != (active.at, active.size))
}

/// Whether event `line` asks for a read, after noting a window's call for
/// attention, that one was looked at, or that Hyprland read its settings
/// again.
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
        "configreloaded" => {
            RELOADED.store(true, Ordering::Relaxed);
            engine::nudge();
        }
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
                *lock(&CHANGED_AT) = Some(Instant::now());
                GENERATION.fetch_add(1, Ordering::Relaxed);
                CHANGED.store(true, Ordering::Relaxed);
                engine::nudge();
            }
        }
        Err(e) => warn!("cannot read Hyprland's monitors and workspaces: {e}"),
    }
}

// ── Reading ──────────────────────────────────────────────────────────────────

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
    /// In Hyprland's order: left, top, right, bottom.
    #[serde(default)]
    reserved: [f32; 4],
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
    xwayland: bool,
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

impl RawClient {
    /// Whether it is an app's menu rather than a window. X11 has an app open
    /// each menu as a window of its own, and Hyprland lists those XWayland
    /// shows among the others: Steam's come floating and without a title
    /// (v0.57.2). `j/clients` doesn't give X11's override-redirect, which
    /// would tell a menu for certain.
    fn is_menu(&self) -> bool {
        self.xwayland && self.floating && self.title.is_empty()
    }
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
    let mut desktop = desktop_of(&monitors, &workspaces, &clients, rules.as_deref())?;
    desktop.gaps = gaps(dir);
    Ok(desktop)
}

/// Hyprland's gaps and border, read with the desktop each time, since the
/// game mode and `hyprctl keyword` change them without an event. Each is 0
/// where Hyprland gives none of a kind [`Value`] has, which leaves a window
/// short of the room, and the bar as it is.
fn gaps(dir: &Path) -> Gaps {
    let option = |name: &str| {
        let answer = ask(dir, &format!("j/getoption {name}")).ok()?;
        value_of(&answer).and_then(Value::sides)
    };
    Gaps {
        outer: option("general:gaps_out").unwrap_or_default(),
        inner: option("general:gaps_in").unwrap_or_default(),
        border: option("general:border_size").map_or(0.0, |[all, ..]| all),
    }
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
    // tonish's settings, the one window of its process, fill the monitor
    // when the user opens them so. A window from a Hyprland that gives no
    // modes may cover it, as far as can be told.
    let own = i64::from(std::process::id());
    let app_full = |name: &str| {
        full(name)
            && (clients.iter())
                .filter(|c| c.workspace.name == name && c.pid != own)
                .any(|c| c.fullscreen.is_none_or(FullscreenMode::covers))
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
            let app_fullscreen = app_full(&m.workspace.name) || app_full(&m.special.name);
            let [left, top, right, bottom] = m.reserved;
            Monitor {
                id: m.id,
                name: m.name,
                focused: m.focused,
                workspace: m.workspace.id(),
                special: Some(m.special.name).filter(|n| !n.is_empty()),
                fullscreen,
                app_fullscreen,
                reserved: [top, right, bottom, left],
                x: m.x,
                y: m.y,
                width: w / scale,
                height: h / scale,
            }
        })
        .collect();
    // Only after the monitors: a fullscreen window without a title covers
    // one, though it is taken for a menu here.
    let (menus, clients): (Vec<RawClient>, Vec<RawClient>) =
        (clients.into_iter()).partition(RawClient::is_menu);
    let mut workspaces: Vec<Workspace> = (workspaces.into_iter())
        .map(|w| {
            let menus = (menus.iter())
                .filter(|m| m.workspace.name == w.name)
                .count() as u32;
            Workspace {
                // Special workspaces have negative ids, and names that start so.
                special: w.id.is_none_or(|id| id < 0) || w.name.starts_with("special"),
                id: w.id.unwrap_or_else(|| special_id(&w.name)),
                name: w.name,
                monitor: w.monitor,
                // Hyprland counts the menus too. A menu that opened between
                // its two answers is in the windows but not in the count.
                windows: w.windows.saturating_sub(menus),
                title: w.lastwindowtitle,
                layout: w.tiled_layout,
            }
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
        gaps: Gaps::default(),
    })
}

fn read_slide(dir: &Path) {
    // A classic config's bool comes as an int.
    let enabled = (ask(dir, "j/getoption animations:enabled").ok())
        .and_then(|a| value_of(&a))
        .is_none_or(|v| v.same(Value::Bool(true)));
    let slide = ask(dir, "j/animations").and_then(|a| slide_of(&a, enabled));
    let slide = slide.unwrap_or_else(|e| {
        warn!("cannot read Hyprland's workspace slide: {e}");
        Duration::ZERO
    });
    debug!(ms = slide.as_millis(), "Hyprland's workspace slide");
    *lock(&SLIDE) = slide;
}

/// The workspace slide's length from Hyprland's answer to `j/animations`,
/// with its animations `enabled` or not. An animation Hyprland's config
/// doesn't set takes its parent's, `workspacesIn` from `workspaces` and
/// that from `global`, and Hyprland lists it as not overridden, with no
/// speed. A speed is in tenths of a second (wiki.hypr.land,
/// "Animations", Hyprland 0.50 to 0.57). A spring curve from Hyprland 0.57
/// may give none, and the slide then takes no time as far as can be told.
fn slide_of(animations: &str, enabled: bool) -> Result<Duration, String> {
    #[derive(Deserialize)]
    struct RawAnimation {
        name: String,
        #[serde(default)]
        overridden: bool,
        #[serde(default = "yes")]
        enabled: bool,
        #[serde(default)]
        speed: f32,
    }
    // The animations, then the curves, which the slide's length needs not.
    let (tree, _): (Vec<RawAnimation>, serde::de::IgnoredAny) = parse(animations)?;
    if !enabled {
        return Ok(Duration::ZERO);
    }
    let named = |name: &str| tree.iter().find(|a| a.name == name);
    let set = (["workspacesIn", "workspaces"].into_iter())
        .filter_map(named)
        .find(|a| a.overridden)
        .or_else(|| named("global"));
    let Some(a) = set.filter(|a| a.enabled && a.speed > 0.0) else {
        return Ok(Duration::ZERO);
    };
    Ok(Duration::try_from_secs_f32(a.speed / 10.0).unwrap_or_default())
}

fn parse<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// How long [`ask`] waits for Hyprland's answer. Hyprland answers nothing
/// while it runs its config, which took 650 ms with a config that starts
/// programs as it loads (0.57.2).
const ANSWER_WAIT: Duration = Duration::from_millis(500);

fn ask(dir: &Path, what: &str) -> Result<String, String> {
    let mut s = UnixStream::connect(dir.join(".socket.sock")).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(ANSWER_WAIT));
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

// ── Switching ────────────────────────────────────────────────────────────────

/// Which form Hyprland takes a dispatcher and a setting in: unknown yet,
/// its Lua config's, `hl.dsp.focus({ workspace = 2 })` and
/// `eval hl.config({ … })`, or the older one's, `workspace 2` and
/// `keyword …`. A Lua config refuses the older form, and the older config
/// knows no Lua, so the first that works is kept.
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
    let (lua, classic) = toggle_special_in_forms(name);
    dispatch("a workspace switch", lua, classic);
}

fn toggle_special_in_forms(name: &str) -> (String, String) {
    let short = short(name);
    (
        format!("hl.dsp.workspace.toggle_special({short:?})"),
        format!("togglespecialworkspace {short}"),
    )
}

/// Shows special workspace `name` over the focused monitor, unless it
/// shows there already, and then calls `done` with whether it shows:
/// `false` where Hyprland refused, or at once outside Hyprland, and never
/// where it doesn't answer.
/// Hyprland makes a special workspace that doesn't exist yet, and shows it
/// before it answers (`toggle_special` in `LuaBindingsDispatchers.cpp`,
/// v0.57.2), so that a window that maps after the answer maps onto it.
pub fn show_special(name: &str, done: impl FnOnce(bool) + Send + 'static) {
    let full = format!("special:{}", short(name));
    let focused = desktop().and_then(|d| d.focused().cloned());
    if focused.is_some_and(|m| m.special.as_ref() == Some(&full)) {
        done(true);
        return;
    }
    let (lua, classic) = toggle_special_in_forms(name);
    dispatch_then("a workspace switch", lua, classic, done);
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

/// Has Hyprland read its config again, as `hyprctl reload` does, which
/// posts `configreloaded`, after which the game mode sets its looks over it
/// again. It waits for Hyprland's answer, so it is for a thread of its
/// own. An error says why it couldn't: outside Hyprland, that none runs.
pub(crate) fn reload() -> Result<(), String> {
    let dir = folder().ok_or("no Hyprland runs")?;
    match ask(&dir, "reload")? {
        reply if reply.trim() == "ok" => Ok(()),
        reply => Err(reply.trim().to_owned()),
    }
}

/// Whether Hyprland reads its config again by itself where a file of it
/// changed, as its config watcher does for every file it read unless
/// `misc:disable_autoreload` is set (`CConfigWatcher` since 0.47, the same
/// for a Lua config in 0.57). False where it can't be asked, or doesn't
/// know the option: a reload asked then reads the config twice at worst,
/// where none would leave the colours as they were. It waits for
/// Hyprland's answer, so it is for a thread of its own.
pub(crate) fn autoreloads() -> bool {
    matches!(
        options(&["misc:disable_autoreload"]).as_deref(),
        Ok([Some(off)]) if off.same(Value::Bool(false))
    )
}

/// On a thread, as Hyprland answers once it has switched, which a frame
/// should not wait for. `what` names it for the log.
fn dispatch(what: &'static str, lua: String, classic: String) {
    dispatch_then(what, lua, classic, |_| {});
}

/// As [`dispatch`], and then calls `done` on that thread with whether
/// Hyprland answered `ok`; at once with `false` outside Hyprland.
fn dispatch_then(
    what: &'static str,
    lua: String,
    classic: String,
    done: impl FnOnce(bool) + Send + 'static,
) {
    let Some(dir) = folder() else {
        done(false);
        return;
    };
    crate::sync::spawn("hyprland-dispatch", what, move || {
        let answer = in_form(
            &dir,
            &format!("dispatch {lua}"),
            &format!("dispatch {classic}"),
        );
        if let Err(reply) = &answer {
            warn!(what, reply = %reply.trim(), "Hyprland refused a dispatch");
        }
        done(answer.is_ok());
    });
}

/// Asks `lua` of a Lua config and `classic` of an older one, in the form
/// [`FORM`] has found, or each in turn until one is answered `ok`, which
/// sets it. The last reply where neither is.
fn in_form(dir: &Path, lua: &str, classic: &str) -> Result<(), String> {
    let form = FORM.load(Ordering::Relaxed);
    let mut reply = String::new();
    for (kind, text) in [(LUA, lua), (CLASSIC, classic)] {
        if form != 0 && form != kind {
            continue;
        }
        // A batch answers each of its requests, three newlines apart
        // (`dispatchBatch` in `HyprCtl.cpp`).
        match ask(dir, text) {
            Ok(r) if r.split("\n\n\n").all(|each| each.trim() == "ok") => {
                FORM.store(kind, Ordering::Relaxed);
                return Ok(());
            }
            Ok(r) => reply = r,
            Err(e) => reply = e,
        }
    }
    Err(reply)
}

// ── Options ──────────────────────────────────────────────────────────────────

/// A value of one of Hyprland's options, of the kinds `j/getoption` gives
/// for those the game mode and the window looks change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    /// A gap on each side, in Hyprland's pixels, in CSS's order: top,
    /// right, bottom, left.
    Gap([i64; 4]),
    /// A colour, as a border's is.
    Gradient(Gradient),
}

/// One of Hyprland's gradients, which every colour of a border is: its
/// colours in their order and its angle in degrees. One colour is a plain
/// colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gradient {
    /// Those past `count` are transparent black, so that two gradients of
    /// the same colours are equal.
    colors: [Rgba; Gradient::MOST],
    count: usize,
    angle: i64,
}

impl Gradient {
    /// The most colours Hyprland draws of one: its border's shader takes
    /// `vec4 gradient[10]` (`border.glsl.inc`, Hyprland 0.57.2).
    const MOST: usize = 10;

    pub fn plain(color: Rgba) -> Self {
        let mut colors = [Rgba::from_rgb(0, 0, 0, 0.0); Self::MOST];
        colors[0] = color;
        Self {
            colors,
            count: 1,
            angle: 0,
        }
    }

    /// As `j/getoption` gives one: each colour as `aarrggbb` in hex, a Lua
    /// config's behind `0x`, and then the angle, as `ffd7827e 0deg`
    /// (`CGradientValueData::toString` and `CLuaConfigGradient::toString`,
    /// Hyprland 0.57.2). None for more colours than [`Gradient::MOST`], or
    /// anything else.
    fn parse(text: &str) -> Option<Self> {
        let mut words: Vec<&str> = text.split_whitespace().collect();
        let angle = words.pop()?.strip_suffix("deg")?.parse().ok()?;
        if words.is_empty() || words.len() > Self::MOST {
            return None;
        }
        let mut colors = [Rgba::from_rgb(0, 0, 0, 0.0); Self::MOST];
        for (color, word) in colors.iter_mut().zip(&words) {
            let hex = word.trim_start_matches("0x");
            let [a, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
            *color = Rgba { r, g, b, a };
        }
        Some(Self {
            colors,
            count: words.len(),
            angle,
        })
    }

    /// Each colour as Hyprland's configs of either form read one.
    fn rgba(self) -> impl Iterator<Item = String> {
        (self.colors.into_iter().take(self.count))
            .map(|c| format!("rgba({:02x}{:02x}{:02x}{:02x})", c.r, c.g, c.b, c.a))
    }
}

impl Value {
    /// Whether it is `other`, across the kinds one option comes in from
    /// different Hyprlands: a classic config's bool reads as an int, and an
    /// older one's gap as one number.
    pub fn same(self, other: Value) -> bool {
        match (self.sides(), other.sides()) {
            (Some(a), Some(b)) => a == b,
            _ => self == other,
        }
    }

    /// None for a gradient, which comes in one kind alone.
    fn sides(self) -> Option<[f32; 4]> {
        match self {
            Value::Bool(b) => Some([f32::from(u8::from(b)); 4]),
            Value::Int(n) => Some([n as f32; 4]),
            Value::Gap(g) => Some(g.map(|n| n as f32)),
            Value::Gradient(_) => None,
        }
    }

    /// As a Lua config's `hl.config` takes it. A gap is a table: it refuses
    /// the four numbers `j/getoption` gives ("css_gap type requires an
    /// integer or a table with optional top, right, bottom, left fields",
    /// Hyprland 0.57.2). A gradient is a table of its colours, each a
    /// string, and its angle in degrees (`CLuaConfigGradient::parse`,
    /// Hyprland 0.57.2).
    fn lua(self) -> String {
        match self {
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Gap([top, right, bottom, left]) => {
                format!("{{ top = {top}, right = {right}, bottom = {bottom}, left = {left} }}")
            }
            Value::Gradient(g) => {
                let colors: Vec<String> = g.rgba().map(|c| format!("{c:?}")).collect();
                format!(
                    "{{ colors = {{ {} }}, angle = {} }}",
                    colors.join(", "),
                    g.angle
                )
            }
        }
    }

    /// As a classic config's `keyword` takes it.
    fn keyword(self) -> String {
        match self {
            Value::Bool(b) => b.to_string(),
            Value::Int(n) => n.to_string(),
            Value::Gap(g) => g.map(|n| n.to_string()).join(" "),
            Value::Gradient(g) => {
                let colors: Vec<String> = g.rgba().collect();
                format!("{} {}deg", colors.join(" "), g.angle)
            }
        }
    }
}

/// Hyprland's answer to `j/getoption`, of a kind [`Value`] has; none for
/// another kind, such as a float, or an option Hyprland doesn't have.
/// A gap comes as `css` from Hyprland 0.57, and as `custom` before it.
fn value_of(answer: &str) -> Option<Value> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        bool: Option<bool>,
        #[serde(default)]
        int: Option<i64>,
        #[serde(default)]
        css: Option<String>,
        #[serde(default)]
        custom: Option<String>,
        #[serde(default)]
        gradient: Option<String>,
    }
    let a: Answer = serde_json::from_str(answer).ok()?;
    if let Some(g) = a.gradient {
        return Gradient::parse(&g).map(Value::Gradient);
    }
    if let Some(b) = a.bool {
        return Some(Value::Bool(b));
    }
    if let Some(n) = a.int {
        return Some(Value::Int(n));
    }
    let numbers: Vec<i64> = (a.css.or(a.custom)?.split([' ', ',']))
        .filter(|w| !w.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    // As CSS reads one to four numbers.
    Some(Value::Gap(match numbers[..] {
        [all] => [all; 4],
        [vertical, horizontal] => [vertical, horizontal, vertical, horizontal],
        [top, horizontal, bottom] => [top, horizontal, bottom, horizontal],
        [top, right, bottom, left] => [top, right, bottom, left],
        _ => return None,
    }))
}

/// The options `names`, as Hyprland's `name:inner` names them, each none
/// where Hyprland gave none of a kind [`Value`] has. Asked one at a time on
/// the calling thread, which is to be a thread of its own: Hyprland answers
/// each within a millisecond, but may not at all.
pub fn options(names: &[&str]) -> Result<Vec<Option<Value>>, String> {
    let dir = folder().ok_or("tonish runs outside Hyprland")?;
    (names.iter())
        .map(|name| Ok(value_of(&ask(&dir, &format!("j/getoption {name}"))?)))
        .collect()
}

/// Sets `values` in one request, in the form Hyprland's config takes, on
/// the calling thread, which is to be a thread of its own: Hyprland
/// answers once it has laid the windows out again. Where it refuses the
/// request, each is set alone, and the options it refused come back with
/// its reply, the rest set.
pub fn configure(values: &[(&str, Value)]) -> Vec<(String, String)> {
    let Some(dir) = folder() else {
        let why = "tonish runs outside Hyprland";
        return (values.iter())
            .map(|(n, _)| (n.to_string(), why.into()))
            .collect();
    };
    if values.is_empty() || in_form(&dir, &lua(values), &keywords(values)).is_ok() {
        return Vec::new();
    }
    let mut refused = Vec::new();
    for &one in values {
        let one = [one];
        if let Err(reply) = in_form(&dir, &lua(&one), &keywords(&one)) {
            refused.push((one[0].0.to_owned(), reply.trim().to_owned()));
        }
    }
    refused
}

/// `values` as one `hl.config` for a Lua config's `eval`, each option a
/// table inside its section's, as `decoration:shadow:enabled` is
/// `decoration = { shadow = { enabled = … } }`, and
/// `general:col.active_border` is
/// `general = { col = { active_border = … } }`. The table sets only what it
/// names: the options beside it keep their values (checked with `shadow`
/// and `blur`, Hyprland 0.57.2).
fn lua(values: &[(&str, Value)]) -> String {
    #[derive(Default)]
    struct Table(Vec<(String, Entry)>);
    enum Entry {
        Value(Value),
        Table(Table),
    }
    impl Table {
        fn put(&mut self, path: &[&str], value: Value) {
            let [first, rest @ ..] = path else {
                return;
            };
            if rest.is_empty() {
                self.0.push(((*first).to_owned(), Entry::Value(value)));
                return;
            }
            let at = self
                .0
                .iter()
                .position(|(k, e)| k == first && matches!(e, Entry::Table(_)));
            let at = at.unwrap_or_else(|| {
                self.0
                    .push(((*first).to_owned(), Entry::Table(Table::default())));
                self.0.len() - 1
            });
            if let Entry::Table(t) = &mut self.0[at].1 {
                t.put(rest, value);
            }
        }

        fn text(&self) -> String {
            let entries: Vec<String> = (self.0.iter())
                .map(|(k, e)| match e {
                    Entry::Value(v) => format!("{k} = {}", v.lua()),
                    Entry::Table(t) => format!("{k} = {}", t.text()),
                })
                .collect();
            format!("{{ {} }}", entries.join(", "))
        }
    }
    let mut table = Table::default();
    for (name, value) in values {
        table.put(&name.split([':', '.']).collect::<Vec<_>>(), *value);
    }
    format!("eval hl.config({})", table.text())
}

/// `values` as `keyword`s in one batch, for a classic config.
fn keywords(values: &[(&str, Value)]) -> String {
    let each: Vec<String> = (values.iter())
        .map(|(name, value)| format!("keyword {name} {}", value.keyword()))
        .collect();
    format!("[[BATCH]]{}", each.join(";"))
}

// ── A stand-in for the tests ─────────────────────────────────────────────────

#[cfg(test)]
static ANSWERING: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Hyprland's request socket as the tests' Hyprland, which answers on a
/// thread while it lives: `j/getoption` with its options, and the rest in
/// the form its config takes, a Lua one's `eval` and dispatches or a
/// classic one's batches of `keyword`s and dispatches, each `ok` but for
/// what it refuses. A classic config's keywords set its options, which an
/// `eval`'s don't, as reading Lua is beyond it. A `reload` puts its
/// options back to what its config has. A dispatch waits for its answer
/// while it is held.
#[cfg(test)]
pub(crate) struct Answering {
    _folder: crate::testing::Folder,
    answers: std::sync::Arc<Mutex<Answers>>,
}

#[cfg(test)]
#[derive(Default)]
struct Answers {
    lua: bool,
    options: Vec<(String, Value)>,
    /// The options as its config has them, which a reload goes back to.
    config: Vec<(String, Value)>,
    refuses: Vec<String>,
    asked: Vec<String>,
    held: bool,
    /// The file it watches, with what it last read there.
    watched: Option<(PathBuf, Vec<u8>)>,
}

#[cfg(test)]
impl Answering {
    pub(crate) fn new(lua: bool, options: &[(&str, Value)]) -> Self {
        use std::os::unix::net::UnixListener;
        let folder = crate::testing::Folder::new("hyprland");
        let listener = UnixListener::bind(folder.path().join(".socket.sock")).unwrap();
        let answers = std::sync::Arc::new(Mutex::new(Answers {
            lua,
            ..Answers::default()
        }));
        let answering = answers.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                // A request comes in one write, which `ask` makes.
                let mut request = vec![0; 1 << 16];
                let n = stream.read(&mut request).unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).into_owned();
                if lock(&answering).reads_again() {
                    std::thread::sleep(ANSWER_WAIT + Duration::from_millis(100));
                }
                if request.starts_with("dispatch ") {
                    lock(&answering).asked.push(request.clone());
                    while lock(&answering).held {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                }
                let answer = lock(&answering).answer(&request);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        *lock(&ANSWERING) = Some(folder.path().to_owned());
        let hyprland = Self {
            _folder: folder,
            answers,
        };
        for &(name, value) in options {
            hyprland.set(name, value);
        }
        hyprland
    }

    /// The value it has of option `name`.
    pub(crate) fn option(&self, name: &str) -> Option<Value> {
        let answers = lock(&self.answers);
        let found = answers.options.iter().find(|(n, _)| n == name);
        found.map(|&(_, value)| value)
    }

    /// Sets option `name`, as its config does.
    pub(crate) fn set(&self, name: &str, value: Value) {
        let mut answers = lock(&self.answers);
        answers.set(name, value);
        match answers.config.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => *v = value,
            None => answers.config.push((name.to_owned(), value)),
        }
    }

    /// Refuses every request that names `name`, an option or what a
    /// dispatch acts on.
    pub(crate) fn refuse(&self, name: &str) {
        lock(&self.answers).refuses.push(name.to_owned());
    }

    /// While `held`, answers no dispatch, as a Hyprland too slow to answer
    /// before the shell stops waiting for it.
    pub(crate) fn hold(&self, held: bool) {
        lock(&self.answers).held = held;
    }

    /// Watches `file` from here on, as its config watcher does a file its
    /// config read: once the file changes, the next request gets its answer
    /// only after [`ask`] has stopped waiting for one, as from a Hyprland
    /// that is running its config again.
    pub(crate) fn watch(&self, file: &Path) {
        let read = std::fs::read(file).unwrap_or_default();
        lock(&self.answers).watched = Some((file.to_owned(), read));
    }

    /// Every request, in the order it came.
    pub(crate) fn asked(&self) -> Vec<String> {
        lock(&self.answers).asked.clone()
    }
}

#[cfg(test)]
impl Drop for Answering {
    fn drop(&mut self) {
        *lock(&ANSWERING) = None;
    }
}

#[cfg(test)]
impl Answers {
    /// Whether the file it watches changed since it last read it, which it
    /// does here.
    fn reads_again(&mut self) -> bool {
        let Some((file, read)) = &mut self.watched else {
            return false;
        };
        let now = std::fs::read(&*file).unwrap_or_default();
        let changed = now != *read;
        *read = now;
        changed
    }

    fn answer(&mut self, request: &str) -> String {
        if let Some(dispatch) = request.strip_prefix("dispatch ") {
            // Asked as it came, before a hold.
            return self.check(dispatch.starts_with("hl.") == self.lua, request);
        }
        self.asked.push(request.to_owned());
        if let Some(name) = request.strip_prefix("j/getoption ") {
            let Some(&(_, value)) = self.options.iter().find(|(n, _)| n == name) else {
                return "no such option".into();
            };
            let kind = match value {
                Value::Bool(b) => format!(r#""bool": {b}"#),
                Value::Int(n) => format!(r#""int": {n}"#),
                Value::Gap(g) => format!(r#""css": "{}""#, g.map(|n| n.to_string()).join(" ")),
                Value::Gradient(g) => {
                    let colors: Vec<String> = (g.colors.iter().take(g.count))
                        .map(|c| format!("{:02x}{:02x}{:02x}{:02x}", c.a, c.r, c.g, c.b))
                        .collect();
                    format!(r#""gradient": "{} {}deg""#, colors.join(" "), g.angle)
                }
            };
            return format!(r#"{{"option": "{name}", {kind}, "set": true}}"#);
        }
        if request.starts_with("eval ") {
            return self.check(self.lua, request);
        }
        if request == "reload" {
            let answer = self.check(true, request);
            if answer == "ok" {
                self.options.clone_from(&self.config);
            }
            return answer;
        }
        let Some(batch) = request.strip_prefix("[[BATCH]]") else {
            return "unknown request".into();
        };
        let each: Vec<String> = (batch.split(';'))
            .map(|one| {
                let answer = self.check(!self.lua, one);
                if answer == "ok"
                    && let Some((name, value)) = one.trim_start_matches("keyword ").split_once(' ')
                {
                    self.set(name, keyword_value(value));
                }
                answer
            })
            .collect();
        each.join("\n\n\n")
    }

    /// `ok` where Hyprland `takes` the request's form, and it names nothing
    /// refused.
    fn check(&self, takes: bool, request: &str) -> String {
        if !takes {
            return "unknown request".into();
        }
        match self.refuses.iter().find(|name| request.contains(&**name)) {
            Some(name) => format!("error: {name} can't be set"),
            None => "ok".into(),
        }
    }

    fn set(&mut self, name: &str, value: Value) {
        match self.options.iter_mut().find(|(n, _)| n == name) {
            Some((_, v)) => *v = value,
            None => self.options.push((name.to_owned(), value)),
        }
    }
}

/// A keyword's value, as [`Value::keyword`] writes it.
#[cfg(test)]
fn keyword_value(value: &str) -> Value {
    let numbers: Vec<i64> = (value.split(' ')).filter_map(|n| n.parse().ok()).collect();
    match (value, &numbers[..]) {
        ("true", _) => Value::Bool(true),
        ("false", _) => Value::Bool(false),
        (_, &[n]) => Value::Int(n),
        (_, &[top, right, bottom, left]) => Value::Gap([top, right, bottom, left]),
        _ => keyword_gradient(value)
            .map(Value::Gradient)
            .unwrap_or_else(|| panic!("not a value tonish sets: {value}")),
    }
}

/// A keyword's gradient, as [`Value::keyword`] writes it.
#[cfg(test)]
fn keyword_gradient(value: &str) -> Option<Gradient> {
    let mut words: Vec<&str> = value.split(' ').collect();
    let angle = words.pop()?.strip_suffix("deg")?.parse().ok()?;
    let mut colors = [Rgba::from_rgb(0, 0, 0, 0.0); Gradient::MOST];
    for (color, word) in colors.iter_mut().zip(&words) {
        let hex = word.strip_prefix("rgba(")?.strip_suffix(')')?;
        let [r, g, b, a] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
        *color = Rgba { r, g, b, a };
    }
    Some(Gradient {
        colors,
        count: words.len(),
        angle,
    })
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

    /// tonish's own settings, the one window of its process, filling the
    /// monitor on a special workspace cover it, as the bar's hovers count
    /// it, but hold no notification back, as an app's window does there.
    #[test]
    fn a_fullscreen_settings_window_covers_the_monitor_but_is_no_app_s() {
        let on_music = |pid: u32| {
            let client = format!(
                r#"[{{ "address": "0x1", "at": [0, 0], "size": [1920, 1080],
                    "workspace": {{ "id": -98, "name": "special:music" }}, "class": "c",
                    "title": "t", "pid": {pid}, "fullscreen": 2 }}]"#
            );
            let holding = workspaces(&["special:music"]);
            let d = desktop_of(&monitors("special:music"), &holding, &client, None).unwrap();
            let dp1 = &d.monitors[0];
            (dp1.fullscreen, dp1.app_fullscreen)
        };
        let own = std::process::id();
        assert_eq!(on_music(own), (true, false));
        assert_eq!(on_music(own + 1), (true, true));
    }

    /// Workspaces from a Hyprland that says nothing of fullscreen windows.
    #[test]
    fn workspaces_without_hasfullscreen_show_no_fullscreen_window() {
        let workspaces = r#"[{ "id": 1, "name": "1", "monitor": "DP-1", "windows": 1 }]"#;
        let d = desktop_of(&monitors(""), workspaces, "[]", None).unwrap();
        assert!(d.monitors.iter().all(|m| !m.fullscreen));
    }

    /// The titles of the windows listed, and how many workspace 1 counts,
    /// where Hyprland counts `counted` on it and lists `windows`, each by
    /// its title, whether it floats, and what it gives for `xwayland`.
    fn listed(counted: u32, windows: &[(&str, bool, &str)]) -> (Vec<String>, u32) {
        let workspaces =
            format!(r#"[{{ "id": 1, "name": "1", "monitor": "DP-1", "windows": {counted} }}]"#);
        let clients: Vec<String> = (windows.iter().enumerate())
            .map(|(i, (title, floating, xwayland))| {
                format!(
                    r#"{{ "address": "0x{i}", "at": [391, 244], "size": [136, 201],
                        "workspace": {{ "id": 1, "name": "1" }}, "class": "steam",
                        "title": "{title}", "floating": {floating}{xwayland} }}"#
                )
            })
            .collect();
        let clients = format!("[{}]", clients.join(", "));
        let d = desktop_of(&monitors(""), &workspaces, &clients, None).unwrap();
        let titles = d.clients.iter().map(|c| c.title.clone()).collect();
        (titles, d.workspace(1).unwrap().windows)
    }

    const X11: &str = r#", "xwayland": true"#;
    const WAYLAND: &str = r#", "xwayland": false"#;

    /// As Hyprland v0.57.2 listed Steam with one of its menus open.
    #[test]
    fn a_menu_an_x11_app_opens_is_no_window_and_isn_t_counted() {
        let steam = ("Steam", false, X11);
        let menu = ("", true, X11);
        assert_eq!(listed(2, &[steam, menu]), (vec!["Steam".into()], 1));
        // Opened after Hyprland counted, before it listed.
        assert_eq!(listed(0, &[menu]), (vec![], 0));
    }

    /// A dialog has a title, a window that tiles is no menu, and a Wayland
    /// app's menus are popups, which Hyprland lists as no windows.
    #[test]
    fn a_window_with_a_title_or_tiled_or_wayland_s_own_is_no_menu() {
        for window in [
            ("Friends", true, X11),
            ("", false, X11),
            ("", true, WAYLAND),
            ("", true, ""),
        ] {
            assert_eq!(listed(1, &[window]), (vec![window.0.to_owned()], 1));
        }
    }

    /// Left out of the windows as a menu is, such as a game that never names
    /// its window, it still covers the bar and holds the notifications back.
    #[test]
    fn a_fullscreen_x11_window_without_a_title_still_covers_its_monitor() {
        let on_1 = |fullscreen: u8| {
            let client = format!(
                r#"[{{ "address": "0x1", "at": [0, 0], "size": [1920, 1080],
                    "workspace": {{ "id": 1, "name": "1" }}, "class": "game",
                    "title": "", "xwayland": true, "floating": true,
                    "fullscreen": {fullscreen} }}]"#
            );
            let d = desktop_of(&monitors(""), &workspaces(&["1"]), &client, None).unwrap();
            let dp1 = &d.monitors[0];
            (dp1.fullscreen, dp1.app_fullscreen)
        };
        assert_eq!(on_1(2), (true, true));
        assert_eq!(on_1(1), (false, false), "maximized, which covers nothing");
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

    // ── Layouts ──────────────────────────────────────────────────────────────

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

    /// For the game mode, which the shell hands it to after the nudge.
    #[test]
    fn a_reload_of_hyprland_s_settings_is_told_to_the_shell_once() {
        take("activewindowv2>>55d1c8d8a1f0\n");
        assert!(!reloaded(), "not for another event");
        take("configreloaded>>\n");
        assert!(reloaded());
        assert!(!reloaded(), "once");
    }

    // ── Options ──────────────────────────────────────────────────────────────

    /// As Hyprland 0.57.2 answers on this machine, with a gap as `css`, and
    /// as older ones give a gap, as `custom`.
    /// Hyprland's answer to `j/animations`, the animations and then the
    /// curves, with the workspace slide's tree as Hyprland 0.57.2 lists it
    /// on the machine it was measured on, but where `set` names an
    /// animation with whether it is overridden, enabled, and its speed.
    fn animations(set: &[(&str, bool, bool, f32)]) -> String {
        let measured = [
            ("workspacesIn", false, true, 0.0),
            ("workspaces", true, true, 4.0),
            ("global", true, true, 8.0),
            ("workspacesOut", false, true, 0.0),
        ];
        let tree = measured.map(|(name, overridden, enabled, speed)| {
            let (_, overridden, enabled, speed) = (set.iter())
                .find(|a| a.0 == name)
                .copied()
                .unwrap_or((name, overridden, enabled, speed));
            format!(
                r#"{{ "name": "{name}", "overridden": {overridden}, "bezier": "",
                    "enabled": {enabled}, "speed": {speed:.2}, "style": "" }}"#
            )
        });
        format!(r#"[[{}], [{{ "name": "easeInQuart" }}]]"#, tree.join(", "))
    }

    fn slide_ms(set: &[(&str, bool, bool, f32)], enabled: bool) -> f64 {
        let slide = slide_of(&animations(set), enabled).unwrap();
        (slide.as_secs_f64() * 1000.0).round()
    }

    /// `workspacesIn` takes `workspaces`'s where it isn't set, and that
    /// `global`'s.
    #[test]
    fn the_workspace_slide_takes_its_speed_in_tenths_of_a_second_from_the_nearest_animation_set() {
        assert_eq!(slide_ms(&[], true), 400.0);
        assert_eq!(slide_ms(&[("workspacesIn", true, true, 2.5)], true), 250.0);
        assert_eq!(slide_ms(&[("workspaces", false, true, 0.0)], true), 800.0);
    }

    /// Off everywhere, off for the workspaces, or a curve that gives no
    /// speed, as a spring may.
    #[test]
    fn with_animations_off_the_slide_takes_no_time() {
        assert_eq!(slide_ms(&[], false), 0.0);
        assert_eq!(slide_ms(&[("workspaces", true, false, 4.0)], true), 0.0);
        assert_eq!(slide_ms(&[("workspaces", true, true, 0.0)], true), 0.0);
    }

    #[test]
    fn getoption_answers_are_read_as_values() {
        let read = |kind: &str| value_of(&format!(r#"{{"option": "o", {kind}, "set": true}}"#));
        assert_eq!(read(r#""bool": false"#), Some(Value::Bool(false)));
        assert_eq!(read(r#""int": 2"#), Some(Value::Int(2)));
        assert_eq!(read(r#""css": "10 10 10 10""#), Some(Value::Gap([10; 4])));
        assert_eq!(read(r#""css": "4 8""#), Some(Value::Gap([4, 8, 4, 8])));
        assert_eq!(read(r#""css": "1 2 3""#), Some(Value::Gap([1, 2, 3, 2])));
        assert_eq!(read(r#""custom": "5""#), Some(Value::Gap([5; 4])));
        assert_eq!(read(r#""float": 0.5"#), None);
        // A border's colour: a Lua config's behind `0x`, a classic one's
        // bare, each with its opacity first.
        let white = Gradient::plain(Rgba::from_hex(0xffffff, 1.0));
        let slanted = Value::Gradient(Gradient { angle: 45, ..white });
        assert_eq!(read(r#""gradient": "0xffffffff 45deg""#), Some(slanted));
        let rose = Value::Gradient(Gradient::plain(ROSE));
        assert_eq!(read(r#""gradient": "80d7827e 0deg""#), Some(rose));
        let Some(Value::Gradient(two)) = read(r#""gradient": "80d7827e ffffffff 90deg""#) else {
            panic!("two colours are a gradient");
        };
        assert_eq!((two.count, two.colors[0], two.angle), (2, ROSE, 90));
        assert_eq!(read(r#""gradient": "80d7827e""#), None, "without an angle");
        let eleven = format!(r#""gradient": "{}0deg""#, "ffffffff ".repeat(11));
        assert_eq!(read(&eleven), None, "more than Hyprland draws");
        assert!(rose.same(rose) && !rose.same(slanted) && !rose.same(Value::Int(0)));
        assert_eq!(value_of("no such option"), None);
        // A classic config's bool reads as an int, an older gap as one.
        assert!(Value::Int(0).same(Value::Bool(false)));
        assert!(Value::Int(10).same(Value::Gap([10; 4])));
        assert!(!Value::Gap([10, 0, 10, 0]).same(Value::Int(10)));
        // One request each, and none for an option Hyprland doesn't have.
        let hyprland = Answering::new(true, &[("general:border_size", Value::Int(2))]);
        let names = ["general:border_size", "general:no_such"];
        assert_eq!(options(&names), Ok(vec![Some(Value::Int(2)), None]));
        let asked = [
            "j/getoption general:border_size",
            "j/getoption general:no_such",
        ];
        assert_eq!(hyprland.asked(), asked);
    }

    /// Half there, so that its opacity shows where it is written.
    const ROSE: Rgba = Rgba {
        r: 0xd7,
        g: 0x82,
        b: 0x7e,
        a: 0x80,
    };

    /// With a size, in the one request: a Lua config takes a table of its
    /// colours and its angle, inside `col`'s, and a classic one its
    /// colours and its angle in a row, which reads back as it was set.
    #[test]
    fn a_colour_is_written_in_both_config_forms() {
        let rose = Value::Gradient(Gradient::plain(ROSE));
        let name = "general:col.active_border";
        let looks = [("general:border_size", Value::Int(2)), (name, rose)];
        let eval = "eval hl.config({ general = { border_size = 2, col = { active_border = \
            { colors = { \"rgba(d7827e80)\" }, angle = 0 } } } })";
        let batch = "[[BATCH]]keyword general:border_size 2;\
            keyword general:col.active_border rgba(d7827e80) 0deg";
        let lua = Answering::new(true, &[]);
        assert_eq!(configure(&looks), []);
        assert_eq!(lua.asked(), [eval]);
        drop(lua);
        FORM.store(0, Ordering::Relaxed);
        let classic = Answering::new(false, &[]);
        assert_eq!(configure(&looks), []);
        assert_eq!(classic.asked(), [eval, batch]);
        assert_eq!(classic.option(name), Some(rose));
        assert_eq!(options(&[name]), Ok(vec![Some(rose)]));
    }

    const LOOKS: [(&str, Value); 3] = [
        ("general:border_size", Value::Int(0)),
        ("decoration:rounding", Value::Int(0)),
        ("decoration:shadow:enabled", Value::Bool(false)),
    ];

    /// Its answer kept where Hyprland refuses, and none sent where none
    /// runs.
    #[test]
    fn reload_is_asked_over_the_socket() {
        assert_eq!(reload(), Err("no Hyprland runs".into()));
        let hyprland = Answering::new(true, &[]);
        assert_eq!(reload(), Ok(()));
        assert_eq!(hyprland.asked(), ["reload"]);
        hyprland.refuse("reload");
        assert_eq!(reload(), Err("error: reload can't be set".into()));
    }

    /// A classic config's bool comes as an int. Where Hyprland can't be
    /// asked, or doesn't know the option, tonish asks for the reload.
    #[test]
    fn hyprland_reloads_by_itself_only_where_its_autoreload_is_on() {
        assert!(!autoreloads(), "without Hyprland");
        let hyprland = Answering::new(false, &[]);
        assert!(!autoreloads(), "without the option");
        for (disabled, on) in [
            (Value::Bool(false), true),
            (Value::Int(0), true),
            (Value::Bool(true), false),
            (Value::Int(1), false),
        ] {
            hyprland.set("misc:disable_autoreload", disabled);
            assert_eq!(autoreloads(), on, "{disabled:?}");
        }
    }

    /// In one request, its form the one found to work, which is asked first
    /// from then on.
    #[test]
    fn values_are_set_as_lua_on_a_lua_config_and_as_keywords_on_a_classic_one() {
        let eval = "eval hl.config({ general = { border_size = 0 }, \
            decoration = { rounding = 0, shadow = { enabled = false } } })";
        let batch = "[[BATCH]]keyword general:border_size 0;\
            keyword decoration:rounding 0;keyword decoration:shadow:enabled false";
        let lua = Answering::new(true, &[]);
        assert_eq!(configure(&LOOKS), []);
        assert_eq!(configure(&LOOKS[..1]), []);
        let border = "eval hl.config({ general = { border_size = 0 } })";
        assert_eq!(lua.asked(), [eval, border]);
        drop(lua);
        FORM.store(0, Ordering::Relaxed);
        let classic = Answering::new(false, &[]);
        assert_eq!(configure(&LOOKS), []);
        assert_eq!(configure(&LOOKS[..1]), []);
        let border = "[[BATCH]]keyword general:border_size 0";
        assert_eq!(classic.asked(), [eval, batch, border]);
        assert_eq!(classic.option("decoration:rounding"), Some(Value::Int(0)));
    }

    #[test]
    fn an_option_hyprland_refuses_is_named_with_its_reply_and_the_others_are_set() {
        let hyprland = Answering::new(false, &[]);
        hyprland.refuse("decoration:rounding");
        let reply = "error: decoration:rounding can't be set";
        let refused = vec![("decoration:rounding".to_owned(), reply.to_owned())];
        assert_eq!(configure(&LOOKS), refused);
        assert_eq!(hyprland.option("general:border_size"), Some(Value::Int(0)));
        let shadow = hyprland.option("decoration:shadow:enabled");
        assert_eq!(shadow, Some(Value::Bool(false)));
        assert_eq!(hyprland.option("decoration:rounding"), None);
    }

    /// `hl.config` refuses the four numbers `j/getoption` gives a gap as.
    #[test]
    fn a_gap_is_written_as_a_table_in_lua_and_four_numbers_as_a_keyword() {
        let gap = [("general:gaps_out", Value::Gap([5, 10, 15, 20]))];
        let table = "{ top = 5, right = 10, bottom = 15, left = 20 }";
        let lua_gap = format!("eval hl.config({{ general = {{ gaps_out = {table} }} }})");
        assert_eq!(lua(&gap), lua_gap);
        assert_eq!(
            keywords(&gap),
            "[[BATCH]]keyword general:gaps_out 5 10 15 20"
        );
    }

    #[test]
    fn outside_hyprland_nothing_is_read_and_every_option_is_refused() {
        assert!(options(&["general:border_size"]).is_err());
        let refused = configure(&LOOKS[..1]);
        let why = "tonish runs outside Hyprland".to_owned();
        assert_eq!(refused, [("general:border_size".to_owned(), why)]);
    }

    // ── Columns ──────────────────────────────────────────────────────────────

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

    // ── Maximised ────────────────────────────────────────────────────────────

    /// Hyprland's gaps and border on the user's machine, read on 17
    /// December 2026.
    const GAPS: Gaps = Gaps {
        outer: [10.0; 4],
        inner: [4.0; 4],
        border: 2.0,
    };

    /// tonish's room with the user's bar shown: 28 logical pixels at the
    /// top.
    const ROOM: [f32; 4] = [28.0, 0.0, 0.0, 0.0];

    /// Whether DP-1 shows a window maximised, with special workspace
    /// `special` over it where it isn't empty, the layer surfaces keeping
    /// `top` along its top, the user's gaps, and `windows` as `j/clients`
    /// gives them.
    fn maximised_on(special: &str, top: f32, windows: &[String]) -> bool {
        let scale = r#""scale": 1"#;
        let reserving = format!(r#"{scale}, "reserved": [0, {top}, 0, 0]"#);
        let monitors = monitors(special).replace(scale, &reserving);
        let clients = format!("[{}]", windows.join(", "));
        let mut d = desktop_of(&monitors, &workspaces(&[]), &clients, None).unwrap();
        d.gaps = GAPS;
        d.maximised("DP-1", ROOM)
    }

    /// As [`window`], on workspace `name` of id `id` rather than on 1.
    fn window_on(id: i64, name: &str, at: (f32, f32), size: (f32, f32)) -> String {
        let one = r#""workspace": { "id": 1, "name": "1" }"#;
        let other = format!(r#""workspace": {{ "id": {id}, "name": "{name}" }}"#);
        window(at, size).replace(one, &other)
    }

    /// As zen lay alone on the user's workspace 一, tiled as master.
    #[test]
    fn a_lone_tiled_window_fills_its_monitor() {
        assert!(maximised_on(
            "",
            28.0,
            &[window((12.0, 40.0), (1896.0, 1028.0))]
        ));
        assert!(!maximised_on("", 28.0, &[]));
    }

    /// Laid out under the hidden bar, which keeps no room, below the bar out
    /// over it, which keeps its room, and still below the bar as it sets out
    /// to hide and gives the room back, before Hyprland has moved it: judged
    /// against the room with the bar shown, it fills the monitor every time,
    /// and the bar's room changing under it starts no loop.
    #[test]
    fn a_window_that_makes_room_for_the_bar_still_counts_as_maximised() {
        let under = [window((12.0, 12.0), (1896.0, 1056.0))];
        let below = [window((12.0, 40.0), (1896.0, 1028.0))];
        assert!(maximised_on("", 0.0, &under), "under the hidden bar");
        assert!(maximised_on("", 28.0, &below), "below the bar out");
        assert!(maximised_on("", 0.0, &below), "as the room goes");
    }

    /// The scrolling layout keeps the inner gap at a column's sides even at
    /// the monitor's full width, as Spotify's on the user's special
    /// workspace.
    #[test]
    fn a_column_as_wide_as_the_monitor_fills_it_and_two_half_columns_don_t() {
        assert!(maximised_on(
            "",
            28.0,
            &[window((16.0, 40.0), (1888.0, 1028.0))]
        ));
        let halves = [
            window((16.0, 40.0), (938.0, 1028.0)),
            window((966.0, 40.0), (938.0, 1028.0)),
        ];
        assert!(!maximised_on("", 28.0, &halves));
    }

    #[test]
    fn a_floating_window_never_fills_a_monitor_however_large() {
        for (at, size) in [
            ((12.0, 40.0), (1896.0, 1028.0)),
            ((0.0, 0.0), (1920.0, 1080.0)),
        ] {
            assert!(!maximised_on("", 28.0, &[floating(at, size)]), "{at:?}");
        }
    }

    /// As thunar lay alone on the user's workspace 三, whose rule
    /// `r[3-5] w[t1]` sets gaps of 150 round a lone window.
    #[test]
    fn a_window_kept_off_the_edges_by_a_rule_s_wider_gaps_doesn_t_fill_it() {
        let thunar = window((156.0, 180.0), (1608.0, 748.0));
        assert!(!maximised_on("", 28.0, &[thunar]));
    }

    /// The scrolling layout places a column out of view past the monitor's
    /// edge, on the same workspace.
    #[test]
    fn a_column_scrolled_out_of_view_doesn_t_fill_the_monitor() {
        for x in [16.0 + 1920.0, 16.0 - 1920.0] {
            let column = window((x, 40.0), (1888.0, 1028.0));
            assert!(!maximised_on("", 28.0, &[column]), "{x}");
        }
    }

    /// And one on a workspace the monitor doesn't show, its own special
    /// one hidden or another, fills none.
    #[test]
    fn a_window_on_the_special_workspace_shown_fills_its_monitor() {
        let music = window_on(-98, "special:music", (16.0, 40.0), (1888.0, 1028.0));
        assert!(maximised_on(
            "special:music",
            28.0,
            std::slice::from_ref(&music)
        ));
        assert!(!maximised_on("", 28.0, &[music]));
        let third = window_on(3, "3", (12.0, 40.0), (1896.0, 1028.0));
        assert!(!maximised_on("", 28.0, &[third]));
    }

    /// Hyprland keeps the strip's 8 and lays zen out 20 taller, which the
    /// room the bar shown keeps still counts as filling, so that the bar
    /// thinning doesn't undo itself.
    #[test]
    fn a_window_laid_out_in_the_strip_s_room_still_fills_the_monitor() {
        assert!(maximised_on(
            "",
            8.0,
            &[window((12.0, 20.0), (1896.0, 1048.0))]
        ));
    }

    /// As a read of the desktop between tonish giving the room and
    /// Hyprland laying the window out in it finds it.
    #[test]
    fn a_window_laid_out_before_the_room_was_given_still_fills_the_monitor() {
        assert!(maximised_on(
            "",
            8.0,
            &[window((12.0, 40.0), (1896.0, 1028.0))]
        ));
    }

    /// Another program's bar, 32 above tonish's 28, keeps 60, and Hyprland
    /// lays the window out below it, which tonish's own room alone would
    /// leave short of the room.
    #[test]
    fn another_surface_s_room_on_the_bar_s_edge_leaves_less_room() {
        let below = window((12.0, 72.0), (1896.0, 996.0));
        assert!(maximised_on("", 60.0, std::slice::from_ref(&below)));
        assert!(!maximised_on("", 28.0, &[below]));
    }

    /// They open maximised as they ship, and show their changes to the bar
    /// on it.
    #[test]
    fn tonish_s_own_settings_fill_no_monitor() {
        let of = |pid: u32| {
            let pid = format!(r#"{{ "pid": {pid}, "#);
            window((12.0, 40.0), (1896.0, 1028.0)).replacen('{', &pid, 1)
        };
        let own = std::process::id();
        assert!(!maximised_on("", 28.0, &[of(own)]));
        assert!(maximised_on("", 28.0, &[of(own + 1)]));
    }

    /// Hyprland gives it as left, top, right, bottom, and older ones none.
    #[test]
    fn the_reserved_room_is_read_in_css_order() {
        let scale = r#""scale": 1"#;
        let monitors = monitors("").replacen(scale, r#""scale": 1, "reserved": [1, 2, 3, 4]"#, 1);
        let d = desktop_of(&monitors, &workspaces(&[]), "[]", None).unwrap();
        assert_eq!(d.monitors[0].reserved, [2.0, 3.0, 4.0, 1.0]);
        assert_eq!(d.monitors[1].reserved, [0.0; 4]);
    }

    /// One request each; an option Hyprland doesn't have reads as 0.
    #[test]
    fn gaps_are_read_from_hyprland_s_options() {
        let options = [
            ("general:gaps_out", Value::Gap([10, 20, 30, 40])),
            ("general:gaps_in", Value::Int(4)),
            ("general:border_size", Value::Int(2)),
        ];
        let hyprland = Answering::new(true, &options);
        let dir = folder().unwrap();
        let want = Gaps {
            outer: [10.0, 20.0, 30.0, 40.0],
            inner: [4.0; 4],
            border: 2.0,
        };
        assert_eq!(gaps(&dir), want);
        assert_eq!(hyprland.asked().len(), 3);
        drop(hyprland);
        let _none = Answering::new(true, &[]);
        assert_eq!(gaps(&folder().unwrap()), Gaps::default());
    }

    #[test]
    fn without_hyprland_no_monitor_is_maximised() {
        assert!(!maximised("DP-1", ROOM));
    }
}
