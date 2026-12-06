//! The notifications apps send on D-Bus to whichever program owns
//! `org.freedesktop.Notifications`, as the Desktop Notifications
//! Specification 1.3 has them, and what tonish keeps of them.
//!
//! tonish asks for the name without taking it from a program that has it:
//! while mako, swaync or another daemon shows the notifications, tonish
//! waits in the bus's queue, and takes over once that one lets the name go.
//! Taking it would leave that daemon's user without the notifications they
//! set it up for, and without a word why. The tray does the same with
//! another bar's watcher.
//!
//! What tonish keeps is in memory only, and goes with tonish: notifications
//! carry private text, and tonish leaves nothing behind on the machine.
//!
//! A thread of its own holds the name while `notifications.serve` is on,
//! and tells the apps what became of their notifications, so that the
//! shell never waits on the bus, nor zbus's thread on the shell.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use enumflags2::BitFlags;
use tracing::{debug, info, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::fdo::RequestNameReply;
use zbus::zvariant::{OwnedValue, Value};

use super::sound::Sound;
use crate::icons::pixels::{Format, Pixels};
use crate::sync::{self, lock, wait};
use crate::widgets::markup::entities;

/// The bus name, and the interface's, which the spec makes one.
const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// `body-markup`, though tonish shows none of it, so that every app sends
/// its markup with a `<` of its text escaped, and taking the tags out
/// never takes text with them. An app told there is no markup may send it
/// anyway, and its `<` then can't be told from a tag's.
///
/// `persistence`, since a notification stays on the bell's panel once it
/// has gone from the column, until it is dismissed there.
const CAPABILITIES: [&str; 5] = [
    "actions",
    "body",
    "body-markup",
    "icon-static",
    "persistence",
];

/// Named among the capabilities only while `notifications.sound` finds a
/// sound to play: an app told the server plays sounds may stop playing its
/// own, which it goes on doing while tonish plays none.
const SOUND: &str = "sound";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Urgency {
    Low,
    #[default]
    Normal,
    Critical,
}

/// How long an app asked for its notification to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Timeout {
    /// As long as `notifications.timeout`, as an app's -1 leaves it.
    Server,
    Never,
    After(Duration),
}

/// What an app sends to show beside the text, such as a sender's face or
/// an album's cover.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Picture {
    Pixels(Pixels),
    /// A file's path, or an icon's name in the theme.
    Named(String),
}

/// What an app asks to hear as its notification comes, by the spec's
/// `sound-file`, `sound-name` and `suppress-sound` hints.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Asked {
    /// A file's path, its `file://` taken off.
    pub file: Option<String>,
    /// A sound of the sound theme, by its name in the sound naming
    /// specification.
    pub name: Option<String>,
    /// None at all.
    pub silent: bool,
}

/// Why a notification closed, as the spec numbers the reasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    Expired = 1,
    Dismissed = 2,
    /// By the app's `CloseNotification`.
    Closed = 3,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Notification {
    pub id: u32,
    pub app: String,
    pub summary: String,
    /// Without its markup, its entities decoded.
    pub body: String,
    /// The app's icon by its name in the theme or a file's path, "" for
    /// none.
    pub icon: String,
    pub picture: Option<Picture>,
    pub urgency: Urgency,
    /// Its actions by key and label, but for `default`, which a click on
    /// the notification itself invokes.
    pub actions: Vec<(String, String)>,
    pub default: bool,
    /// How far along it is, from 0 to 1. The `value` hint is outside the
    /// spec, but it is how apps send progress, as `notify-send -h
    /// int:value:42` does, and most daemons draw it.
    pub value: Option<f32>,
    /// An action leaves it open.
    pub resident: bool,
    /// It stays out of the history.
    pub transient: bool,
    pub sound: Asked,
    pub timeout: Timeout,
    pub came: Instant,
    pub seen: bool,
    /// Kept quiet as it came, by Do not disturb or a fullscreen window,
    /// rather than shown on the column.
    pub held: bool,
    /// On the column, or on its way there, which keeps it whatever the
    /// history's cap.
    out: bool,
}

/// What became of the notifications, which the shell hears of in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A notification came, or with `again`, came in the place of an
    /// earlier one still kept: the shell shows it, holds it back,
    /// [`shelve`]s it, or refuses it.
    Came {
        id: u32,
        again: bool,
    },
    Gone(u32),
}

/// Whether tonish serves the notifications.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Serving {
    /// `notifications.serve` is off, or the server is starting.
    #[default]
    Off,
    Yes,
    /// Another program has the name, and tonish waits for it.
    Waiting,
    /// No session bus answered.
    Unavailable,
}

impl Serving {
    /// Why tonish shows no notifications, as `tonish msg notifications`
    /// says it, or `None` while it serves them.
    pub(crate) fn why_not(self) -> Option<&'static str> {
        match self {
            Serving::Off => Some("notifications are off"),
            Serving::Waiting => Some("another program shows notifications"),
            Serving::Unavailable => Some("notifications unavailable"),
            Serving::Yes => None,
        }
    }
}

/// What the apps are told, on the server's thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Signal {
    Closed(u32, Reason),
    Invoked(u32, String),
}

struct Store {
    /// Whether the settings ask for the server, which its thread follows.
    wanted: bool,
    serving: Serving,
    /// How many the history keeps, `notifications.history`.
    history: usize,
    /// Whether `notifications.sound` finds a sound to play, which names
    /// [`SOUND`] among the capabilities.
    sound: bool,
    /// The id the next new notification gets: never 0, which means none
    /// to the spec, and never one given before.
    next: u32,
    /// Newest first.
    list: Vec<Notification>,
    events: Vec<Event>,
    outbox: Vec<Signal>,
}

impl Store {
    const fn new() -> Self {
        Self {
            wanted: false,
            serving: Serving::Off,
            history: 0,
            sound: false,
            next: 1,
            list: Vec::new(),
            events: Vec::new(),
            outbox: Vec::new(),
        }
    }

    /// `n`, in the place of notification `replaces` where that is still
    /// kept, which keeps its id and its place, or else as a new one at
    /// the top. Returns its id.
    fn add(&mut self, replaces: u32, mut n: Notification) -> u32 {
        n.out = true;
        let (id, again) = match self
            .list
            .iter_mut()
            .find(|o| replaces != 0 && o.id == replaces)
        {
            Some(old) => {
                n.id = replaces;
                *old = n;
                (replaces, true)
            }
            None => {
                let id = self.next;
                self.next = self.next.checked_add(1).unwrap_or(1);
                n.id = id;
                self.list.insert(0, n);
                (id, false)
            }
        };
        self.events.push(Event::Came { id, again });
        self.trim();
        id
    }

    /// Notification `id` is off the column, or never went on it: it goes
    /// to the history, or where it is transient, closes.
    fn shelve(&mut self, id: u32) {
        if let Some(n) = self.list.iter_mut().find(|n| n.id == id) {
            n.out = false;
        }
        self.trim();
    }

    /// Notification `id` was kept quiet rather than shown on the column:
    /// it goes to the history held back.
    fn hold(&mut self, id: u32) {
        if let Some(n) = self.list.iter_mut().find(|n| n.id == id) {
            n.held = true;
        }
        self.shelve(id);
    }

    /// Past the history's cap, the oldest go, as do the transient ones
    /// once they are off the column.
    fn trim(&mut self) {
        let mut kept = 0;
        let mut gone = Vec::new();
        for n in &self.list {
            if n.out {
                continue;
            }
            if n.transient || kept >= self.history {
                gone.push(n.id);
            } else {
                kept += 1;
            }
        }
        for id in gone {
            self.close(id, Reason::Expired);
        }
    }

    /// Returns whether there was one to close.
    fn close(&mut self, id: u32, reason: Reason) -> bool {
        let Some(i) = self.list.iter().position(|n| n.id == id) else {
            return false;
        };
        self.list.remove(i);
        debug!(id, reason = ?reason, "notification closed");
        self.events.push(Event::Gone(id));
        self.outbox.push(Signal::Closed(id, reason));
        true
    }

    /// The app hears of action `key`, and its notification closes unless
    /// the app made it resident.
    fn invoke(&mut self, id: u32, key: &str) {
        let Some(n) = self.list.iter().find(|n| n.id == id) else {
            return;
        };
        let resident = n.resident;
        debug!(id, action = %key, "notification action");
        self.outbox.push(Signal::Invoked(id, key.to_owned()));
        if !resident {
            self.close(id, Reason::Dismissed);
        }
    }

    /// Every notification, or app `app`'s, dismissed.
    fn clear(&mut self, app: Option<&str>) {
        let ids: Vec<u32> = (self.list.iter())
            .filter(|n| app.is_none_or(|a| n.app == a))
            .map(|n| n.id)
            .collect();
        for id in ids {
            self.close(id, Reason::Dismissed);
        }
    }

    /// How many in the history are unseen, and how many of those are
    /// critical.
    fn unseen(&self) -> (usize, usize) {
        let unseen = || self.list.iter().filter(|n| !n.seen && !n.transient);
        let critical = unseen().filter(|n| n.urgency == Urgency::Critical);
        (unseen().count(), critical.count())
    }
}

static STORE: Mutex<Store> = Mutex::new(Store::new());
static WAKE: Condvar = Condvar::new();
static CHANGED: AtomicBool = AtomicBool::new(false);
/// Whether the thread runs: it ends where it cannot reach the bus, and
/// starts again when the settings next ask for it.
static RUNNING: AtomicBool = AtomicBool::new(false);

// ── What the shell asks ──────────────────────────────────────────────────────

/// Serves the notifications while the settings say so, keeping `history`
/// of them, from the first time they do, and telling the apps it plays
/// `sound`s or not. While they don't, the name and the connection go, for
/// another program to take, and the thread rests. A bus that could not be
/// reached is tried again when the settings next ask for the server.
pub(crate) fn follow(wanted: bool, history: usize, sound: bool) {
    {
        let mut s = lock(&STORE);
        s.wanted = wanted;
        s.sound = sound;
        if s.history != history {
            s.history = history;
            s.trim();
        }
    }
    WAKE.notify_all();
    if wanted && !RUNNING.swap(true, Ordering::SeqCst) {
        start();
    }
}

/// Whether anything changed since this was last asked, which the shell
/// asks after each nudge.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

pub(super) fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// What came and went since the last ask, in order.
pub(crate) fn events() -> Vec<Event> {
    std::mem::take(&mut lock(&STORE).events)
}

pub(crate) fn serving() -> Serving {
    lock(&STORE).serving
}

pub(crate) fn get(id: u32) -> Option<Notification> {
    lock(&STORE).list.iter().find(|n| n.id == id).cloned()
}

/// The notifications the bell's panel lists, newest first: all but the
/// transient ones.
pub(crate) fn history() -> Vec<Notification> {
    (lock(&STORE).list.iter())
        .filter(|n| !n.transient)
        .cloned()
        .collect()
}

/// How many are unseen, and how many of those are critical.
pub(crate) fn unseen() -> (usize, usize) {
    lock(&STORE).unseen()
}

pub(crate) fn mark_seen() {
    let mut s = lock(&STORE);
    let unseen = s.list.iter().any(|n| !n.seen);
    for n in &mut s.list {
        n.seen = true;
    }
    drop(s);
    if unseen {
        tell();
    }
}

/// Notification `id` went off the column, or never went on it.
pub(crate) fn shelve(id: u32) {
    act(|s| s.shelve(id));
}

/// Notification `id` was kept quiet rather than shown on the column.
pub(crate) fn hold(id: u32) {
    act(|s| s.hold(id));
}

pub(crate) fn close(id: u32, reason: Reason) {
    act(|s| {
        s.close(id, reason);
    });
}

pub(crate) fn invoke(id: u32, key: &str) {
    act(|s| s.invoke(id, key));
}

/// Dismisses every notification, or app `app`'s.
pub(crate) fn clear(app: Option<&str>) {
    act(|s| s.clear(app));
}

/// `change` on the store, after which the server's thread tells the apps
/// what it closed or invoked, and the shell hears of it.
fn act(change: impl FnOnce(&mut Store)) {
    change(&mut lock(&STORE));
    WAKE.notify_all();
    tell();
}

/// The sounds notification `n` may play as it comes, the first that is
/// found playing, with `own` the sound `notifications.sound` finds, as
/// [`sound::playable`](super::sound::playable) has it: none without it, as
/// the apps are then told tonish plays none, nor where the app asks for
/// silence; else the app's file and its named sound, which the spec has
/// the server play, and `own`.
pub(crate) fn sounds(n: &Notification, own: Option<Sound>) -> Vec<Sound> {
    let Some(own) = own else {
        return Vec::new();
    };
    if n.sound.silent {
        return Vec::new();
    }
    let file = (n.sound.file.as_ref()).map(|f| Sound::File(f.into()));
    let name = n.sound.name.clone().map(Sound::Named);
    file.into_iter().chain(name).chain([own]).collect()
}

/// Sends tonish's test notification, and returns its id, or why it can't
/// while tonish doesn't serve the notifications. It comes in through
/// [`Store::add`] and the shell's rules, Do not disturb's included, as an
/// app's does, since a test is there to show what an app's would do.
pub(crate) fn test() -> Result<u32, &'static str> {
    let mut s = lock(&STORE);
    if let Some(why) = s.serving.why_not() {
        return Err(why);
    }
    let id = s.add(0, test_notification());
    drop(s);
    debug!(id, "test notification");
    tell();
    Ok(id)
}

/// The test notification, which the settings' preview shows too, so that
/// what it shows is what a press on Send a Test sends: a body longer than
/// the shipped lines, a picture and an action, so that every setting of a
/// notification's look shows on it. A theme without the picture's icon
/// shows tonish's initial in its place, as it does for an app's, and
/// tonish has no icon of its own for the head, which shows the initial too.
pub(crate) fn test_notification() -> Notification {
    let actions = ["dismiss".to_owned(), "Dismiss".to_owned()];
    let summary = "A test notification".to_owned();
    let body = "It comes out as any app's would, with the settings as they are \
                now: its width, how many lines of its body show, the picture \
                beside them, and the line along its foot that drains as its \
                time runs out.";
    let hints = HashMap::new();
    let (mut n, _) = read("tonish".into(), "", summary, body, &actions, &hints, -1);
    n.picture = Some(Picture::Named("preferences-system-notifications".into()));
    n
}

/// A notification from `app` that says `summary`, as `Notify` reads one
/// sent without hints, for the tests to change and send with [`stand_in`].
#[cfg(test)]
pub(crate) fn sample(app: &str, summary: &str) -> Notification {
    read(app.into(), "", summary.into(), "", &[], &HashMap::new(), -1).0
}

/// Notification `n`, in `replaces`'s place, as though an app had sent it
/// to tonish serving on the bus, for the tests, whose server serves
/// nothing. Returns its id.
#[cfg(test)]
pub(crate) fn stand_in(replaces: u32, n: Notification) -> u32 {
    let mut s = lock(&STORE);
    s.serving = Serving::Yes;
    let id = s.add(replaces, n);
    drop(s);
    tell();
    id
}

/// Whether tonish serves, as though the server's thread had found out,
/// for the tests.
/// Whether the apps are told that tonish plays sounds.
#[cfg(test)]
pub(crate) fn names_sound() -> bool {
    Server.get_capabilities().iter().any(|c| c == SOUND)
}

#[cfg(test)]
pub(crate) fn serve_as(serving: Serving) {
    lock(&STORE).serving = serving;
    tell();
}

/// What the apps were told since this was last asked, for the tests,
/// whose server's thread tells them nothing.
#[cfg(test)]
pub(crate) fn told() -> Vec<Signal> {
    std::mem::take(&mut lock(&STORE).outbox)
}

// ── The server ───────────────────────────────────────────────────────────────

struct Server;

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let (mut n, entry) = read(
            app_name,
            &app_icon,
            summary,
            &body,
            &actions,
            &hints,
            expire_timeout,
        );
        // Looked up here, on zbus's thread: the apps are read from their
        // desktop files the first time, which may take a while.
        if n.icon.is_empty()
            && let Some(entry) = entry
        {
            let apps = crate::widgets::launcher::apps::all();
            if let Some(app) = apps.iter().find(|a| a.id.eq_ignore_ascii_case(&entry)) {
                n.icon = app.icon.clone();
            }
        }
        let (app, urgency) = (n.app.clone(), n.urgency);
        let id = lock(&STORE).add(replaces_id, n);
        debug!(app = %app, id, urgency = ?urgency, "notification");
        tell();
        id
    }

    /// The spec answers an id that has gone with an error.
    fn close_notification(&self, id: u32) -> zbus::fdo::Result<()> {
        let closed = lock(&STORE).close(id, Reason::Closed);
        if !closed {
            return Err(zbus::fdo::Error::Failed(format!("no notification {id}")));
        }
        WAKE.notify_all();
        tell();
        Ok(())
    }

    fn get_capabilities(&self) -> Vec<String> {
        let sound = lock(&STORE).sound.then_some(SOUND);
        (CAPABILITIES.into_iter().chain(sound))
            .map(String::from)
            .collect()
    }

    #[zbus(out_args("name", "vendor", "version", "spec_version"))]
    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "tonish".into(),
            "tonish".into(),
            env!("CARGO_PKG_VERSION").into(),
            "1.3".into(),
        )
    }
}

/// Tests read notifications without the session's bus. A check at run
/// time rather than another `start` for them, which would leave the rest
/// unused in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("notifications", "the notifications", || {
        loop {
            let mut s = lock(&STORE);
            while !s.wanted {
                s = wait(&WAKE, s, None);
            }
            drop(s);
            if let Err(e) = serve() {
                warn!("cannot serve notifications: {e}");
                lock(&STORE).serving = Serving::Unavailable;
                RUNNING.store(false, Ordering::SeqCst);
                tell();
                return;
            }
        }
    });
}

/// Serves the notifications until the settings no longer ask for it.
fn serve() -> zbus::Result<()> {
    let c = zbus::blocking::connection::Builder::session()?
        .serve_at(PATH, Server)?
        .build()?;
    // Followed from before the name is asked for, so that its coming
    // can't slip in between.
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameAcquired")?
        .arg(0, NAME)?
        .build();
    let acquired = MessageIterator::for_match_rule(rule, &c, Some(4))?;
    // No flags: without DoNotQueue, tonish waits in the queue, and without
    // ReplaceExisting, it takes the name from nobody.
    let owner = match c.request_name_with_flags(NAME, BitFlags::empty())? {
        RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner => true,
        RequestNameReply::InQueue | RequestNameReply::Exists => false,
    };
    {
        let mut s = lock(&STORE);
        if !s.wanted {
            drop(s);
            let _ = c.release_name(NAME);
            return c.close();
        }
        s.serving = if owner {
            Serving::Yes
        } else {
            Serving::Waiting
        };
    }
    tell();
    if owner {
        info!("serving notifications");
    } else {
        info!("waiting to serve notifications while another program does");
        // Ends with the connection, which ends the messages.
        sync::spawn(
            "notifications' name",
            "the notifications' name",
            move || {
                if acquired.into_iter().next().is_some() {
                    let mut s = lock(&STORE);
                    if s.serving == Serving::Waiting {
                        s.serving = Serving::Yes;
                        drop(s);
                        info!("serving notifications");
                        tell();
                    }
                }
            },
        );
    }
    loop {
        let (wanted, outbox) = {
            let mut s = lock(&STORE);
            while s.wanted && s.outbox.is_empty() {
                s = wait(&WAKE, s, None);
            }
            (s.wanted, std::mem::take(&mut s.outbox))
        };
        for signal in outbox {
            emit(&c, &signal);
        }
        if !wanted {
            break;
        }
    }
    let _ = c.release_name(NAME);
    {
        let mut s = lock(&STORE);
        s.serving = Serving::Off;
        let gone: Vec<Event> = s.list.drain(..).map(|n| Event::Gone(n.id)).collect();
        s.events.extend(gone);
    }
    tell();
    info!("notifications let go");
    c.close()
}

fn emit(c: &Connection, signal: &Signal) {
    let sent = match signal {
        Signal::Closed(id, reason) => c.emit_signal(
            None::<&str>,
            PATH,
            NAME,
            "NotificationClosed",
            &(*id, *reason as u32),
        ),
        Signal::Invoked(id, key) => c.emit_signal(
            None::<&str>,
            PATH,
            NAME,
            "ActionInvoked",
            &(*id, key.as_str()),
        ),
    };
    if let Err(e) = sent {
        warn!(signal = ?signal, "cannot tell an app of its notification: {e}");
    }
}

// ── Reading ──────────────────────────────────────────────────────────────────

/// A notification as `Notify`'s arguments have it, its id to be given, and
/// the desktop entry it names, whose icon it takes where the app gives
/// none.
fn read(
    app: String,
    app_icon: &str,
    summary: String,
    body: &str,
    actions: &[String],
    hints: &HashMap<String, OwnedValue>,
    expire_timeout: i32,
) -> (Notification, Option<String>) {
    let hint = |names: &[&str]| names.iter().find_map(|n| hints.get(*n).map(|v| &**v));
    let text = |names: &[&str]| match hint(names) {
        Some(Value::Str(s)) if !s.is_empty() => Some(s.as_str().to_owned()),
        _ => None,
    };
    let flag = |name: &str| match hint(&[name]) {
        Some(Value::Bool(b)) => *b,
        Some(v) => number(v).is_some_and(|n| n != 0),
        None => false,
    };
    let urgency = match hint(&["urgency"]).and_then(number) {
        Some(0) => Urgency::Low,
        Some(2) => Urgency::Critical,
        _ => Urgency::Normal,
    };
    // The spec's order of precedence for a picture, of which tonish shows
    // the app's icon apart, in the notification's head, where it is a name
    // in the theme rather than a file.
    let is_file = app_icon.starts_with('/') || app_icon.starts_with("file://");
    let picture = (hint(&["image-data", "image_data"]).and_then(pixels))
        .map(Picture::Pixels)
        .or_else(|| text(&["image-path", "image_path"]).map(|p| Picture::Named(path(&p))))
        .or_else(|| is_file.then(|| Picture::Named(path(app_icon))))
        .or_else(|| hint(&["icon_data"]).and_then(pixels).map(Picture::Pixels));
    let mut pairs: Vec<(String, String)> = (actions.as_chunks::<2>().0.iter())
        .map(|[key, label]| (key.clone(), label.clone()))
        .collect();
    let default = pairs.iter().any(|(k, _)| k == "default");
    pairs.retain(|(k, label)| k != "default" && !label.is_empty());
    let timeout = match expire_timeout {
        _ if urgency == Urgency::Critical => Timeout::Never,
        0 => Timeout::Never,
        ms if ms > 0 => Timeout::After(Duration::from_millis(ms as u64)),
        _ => Timeout::Server,
    };
    let n = Notification {
        id: 0,
        app,
        summary,
        body: plain(body),
        icon: if is_file {
            String::new()
        } else {
            app_icon.to_owned()
        },
        picture,
        urgency,
        actions: pairs,
        default,
        value: (hint(&["value"]).and_then(number)).map(|v| (v as f32 / 100.0).clamp(0.0, 1.0)),
        resident: flag("resident"),
        transient: flag("transient"),
        sound: Asked {
            file: text(&["sound-file"]).map(|f| path(&f)),
            name: text(&["sound-name"]),
            silent: flag("suppress-sound"),
        },
        timeout,
        came: Instant::now(),
        seen: false,
        held: false,
        out: false,
    };
    (n, text(&["desktop-entry"]))
}

/// A hint's whole number, in whichever of D-Bus's types an app sent it:
/// the spec gives `urgency` as a byte, but some send an int32.
fn number(v: &Value) -> Option<i64> {
    match *v {
        Value::U8(n) => Some(n.into()),
        Value::I16(n) => Some(n.into()),
        Value::U16(n) => Some(n.into()),
        Value::I32(n) => Some(n.into()),
        Value::U32(n) => Some(n.into()),
        Value::I64(n) => Some(n),
        Value::U64(n) => i64::try_from(n).ok(),
        _ => None,
    }
}

/// `image-data`'s `(iiibiiay)`: width, height, the bytes from one row to
/// the next, whether there is alpha, the bits of a channel, the channels,
/// and the bytes, RGB or RGBA.
fn pixels(v: &Value) -> Option<Pixels> {
    type Raw = (i32, i32, i32, bool, i32, i32, Vec<u8>);
    let (w, h, stride, alpha, bits, channels, bytes) = Raw::try_from(v).ok()?;
    let format = match (alpha, bits, channels) {
        (false, 8, 3) => Format::Rgb,
        (true, 8, 4) => Format::Rgba,
        _ => return None,
    };
    let size = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
    Pixels::new(size, usize::try_from(stride).ok()?, format, bytes)
}

/// A file's path from a `file://` URI, its `%20`s and the like decoded,
/// or the path or icon's name as it is.
fn path(text: &str) -> String {
    let Some(rest) = text.strip_prefix("file://") else {
        return text.to_owned();
    };
    let mut out = Vec::new();
    let mut bytes = rest.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex: Vec<u8> = bytes.by_ref().take(2).collect();
            let code = std::str::from_utf8(&hex).ok();
            if let Some(n) = code.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(n);
                continue;
            }
            out.push(b'%');
            out.extend(hex);
        } else {
            out.push(b);
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A body without its markup, its entities decoded: the spec's `b`, `i`,
/// `u`, `a` and `img`, and any other tag an app sends, go, though a
/// link's words stay.
fn plain(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let Some(gt) = rest[lt..].find('>') else {
            rest = &rest[lt..];
            break;
        };
        rest = &rest[lt + gt + 1..];
    }
    out.push_str(rest);
    entities(&out).trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store keeping 50, as shipped.
    fn store() -> Store {
        Store {
            history: 50,
            ..Store::new()
        }
    }

    fn hints(pairs: Vec<(&str, Value<'static>)>) -> HashMap<String, OwnedValue> {
        (pairs.into_iter())
            .map(|(k, v)| (k.to_owned(), OwnedValue::try_from(v).unwrap()))
            .collect()
    }

    /// A notification as `Notify` reads it, with `body`, `actions` and
    /// `hints`.
    fn sent(body: &str, actions: &[&str], hints: HashMap<String, OwnedValue>) -> Notification {
        let actions: Vec<String> = actions.iter().map(|a| (*a).to_owned()).collect();
        read("Mail".into(), "", "Hi".into(), body, &actions, &hints, -1).0
    }

    fn ids(s: &Store) -> Vec<u32> {
        s.list.iter().map(|n| n.id).collect()
    }

    /// `image-data` of a picture `w` wide and 1 high, its bytes all `v`.
    fn image(w: i32, v: u8) -> Value<'static> {
        Value::from((w, 1, w * 3, false, 8, 3, vec![v; w as usize * 3]))
    }

    /// The newest first, and a closed one's id never given again, since an
    /// app that still holds it would replace or close the new one.
    #[test]
    fn ids_start_at_1_and_are_never_reused() {
        let mut s = store();
        let given: Vec<u32> = (0..3).map(|_| s.add(0, sample("Mail", "Hi"))).collect();
        assert_eq!(given, [1, 2, 3]);
        assert_eq!(ids(&s), [3, 2, 1]);
        assert!(s.close(3, Reason::Dismissed));
        assert_eq!(s.add(0, sample("Mail", "Hi")), 4);
    }

    /// As a player's at each track, or a download's as it goes.
    #[test]
    fn replacing_keeps_the_id_and_the_place() {
        let mut s = store();
        for _ in 0..3 {
            s.add(0, sample("Mail", "Hi"));
        }
        s.events.clear();
        assert_eq!(s.add(2, sample("Mail", "Again")), 2);
        assert_eq!(ids(&s), [3, 2, 1]);
        assert_eq!(s.list[1].summary, "Again");
        assert_eq!(s.events, [Event::Came { id: 2, again: true }]);
    }

    #[test]
    fn replacing_one_that_has_gone_makes_a_new_one() {
        let mut s = store();
        s.add(0, sample("Mail", "Hi"));
        s.add(0, sample("Mail", "Hi"));
        s.close(1, Reason::Dismissed);
        s.events.clear();
        assert_eq!(s.add(1, sample("Mail", "Again")), 3);
        assert_eq!(ids(&s), [3, 2]);
        assert_eq!(
            s.events,
            [Event::Came {
                id: 3,
                again: false
            }]
        );
    }

    /// The spec's tags, and one it doesn't name, go, but a link's words
    /// stay; an escaped `<` is text.
    #[test]
    fn the_markup_is_stripped_and_the_entities_decoded() {
        let body = r#"<b>Bold</b> &amp; <a href="https://x.org">a link</a><img src="x.png" alt="x"/> 3 &lt; 4 <span>&#x2713;</span>"#;
        assert_eq!(
            sent(body, &[], HashMap::new()).body,
            "Bold & a link 3 < 4 ✓"
        );
        assert_eq!(plain("  two\nlines  "), "two\nlines");
        assert_eq!(plain("cut <b"), "cut <b");
    }

    /// In the spec's order, with the old names too; an app's icon that is a
    /// file counts as a picture, before `icon_data`, and one in the theme
    /// is the app's icon alone.
    #[test]
    fn image_data_wins_over_image_path_and_icon_data() {
        let picture = |pairs: Vec<(&str, Value<'static>)>, app_icon: &str| {
            let h = hints(pairs);
            let n = read("Mail".into(), app_icon, "Hi".into(), "", &[], &h, -1).0;
            (n.picture, n.icon)
        };
        let drawn = |w| pixels(&image(w, 9)).map(Picture::Pixels);
        let all = || {
            vec![
                ("icon_data", image(1, 9)),
                ("image-path", Value::from("file:///tmp/a%20b.png")),
                ("image-data", image(2, 9)),
            ]
        };
        assert_eq!(picture(all(), "mail"), (drawn(2), "mail".into()));
        let old = vec![
            ("image_data", image(3, 9)),
            ("image-path", Value::from("x")),
        ];
        assert_eq!(picture(old, ""), (drawn(3), String::new()));
        let path = all()
            .into_iter()
            .filter(|(k, _)| *k != "image-data")
            .collect();
        let named = Some(Picture::Named("/tmp/a b.png".into()));
        assert_eq!(picture(path, "/usr/share/mail.png"), (named, String::new()));
        let icon = vec![("icon_data", image(1, 9))];
        let file = Some(Picture::Named("/usr/share/mail.png".into()));
        assert_eq!(
            picture(icon.clone(), "/usr/share/mail.png"),
            (file, String::new())
        );
        assert_eq!(picture(icon, ""), (drawn(1), String::new()));
        let unread = vec![(
            "image-data",
            Value::from((1, 1, 3, true, 8, 3, vec![0u8; 3])),
        )];
        assert_eq!(picture(unread, ""), (None, String::new()));
    }

    /// In whichever whole number an app sends them, and a critical one
    /// stays whatever its timeout; `default` is the click on it, not a
    /// button.
    #[test]
    fn urgency_value_resident_and_transient_are_read() {
        let n = sent(
            "",
            &["default", "Open", "reply", "Reply", "mute", ""],
            hints(vec![
                ("urgency", Value::U8(2)),
                ("value", Value::I32(42)),
                ("resident", Value::Bool(true)),
                ("transient", Value::Bool(true)),
            ]),
        );
        assert_eq!(n.urgency, Urgency::Critical);
        assert_eq!(n.value, Some(0.42));
        assert!(n.resident && n.transient && n.default);
        assert_eq!(n.actions, [("reply".to_owned(), "Reply".to_owned())]);
        assert_eq!(n.timeout, Timeout::Never);
        let n = sent(
            "",
            &[],
            hints(vec![("urgency", Value::I32(0)), ("value", Value::U32(250))]),
        );
        assert_eq!((n.urgency, n.value), (Urgency::Low, Some(1.0)));
        assert!(!n.resident && !n.transient && !n.default);
        assert_eq!(n.timeout, Timeout::Server);
        let timeout = |ms| {
            read("Mail".into(), "", "Hi".into(), "", &[], &HashMap::new(), ms)
                .0
                .timeout
        };
        assert_eq!(timeout(0), Timeout::Never);
        assert_eq!(timeout(2500), Timeout::After(Duration::from_millis(2500)));
    }

    /// On the column while it shows, and then closed as expired, rather
    /// than kept for the panel.
    #[test]
    fn a_transient_notification_stays_out_of_the_history() {
        let mut s = store();
        let mut n = sample("Mail", "Hi");
        n.transient = true;
        let id = s.add(0, n);
        assert_eq!(s.unseen(), (0, 0));
        assert_eq!(ids(&s), [id]);
        s.shelve(id);
        assert!(ids(&s).is_empty());
        assert_eq!(s.outbox, [Signal::Closed(id, Reason::Expired)]);
    }

    /// The oldest go as expired, but none still on the column.
    #[test]
    fn the_history_keeps_the_newest_up_to_its_cap() {
        let mut s = Store {
            history: 2,
            ..Store::new()
        };
        for _ in 0..4 {
            s.add(0, sample("Mail", "Hi"));
        }
        assert_eq!(ids(&s), [4, 3, 2, 1], "all on the column");
        for id in [1, 2, 3] {
            s.shelve(id);
        }
        assert_eq!(ids(&s), [4, 3, 2]);
        assert_eq!(s.outbox, [Signal::Closed(1, Reason::Expired)]);
        s.shelve(4);
        assert_eq!(ids(&s), [4, 3]);
    }

    /// As the spec answers one: the app learns it had gone.
    #[test]
    fn closing_an_unknown_id_is_an_error() {
        let id = stand_in(0, sample("Mail", "Hi"));
        assert!(Server.close_notification(id + 1).is_err());
        assert!(Server.close_notification(id).is_ok());
        assert_eq!(told(), [Signal::Closed(id, Reason::Closed)]);
        assert!(Server.close_notification(id).is_err(), "gone now");
    }

    /// An app that keeps a notification resident, such as a player's, has
    /// its actions answered while it stays.
    #[test]
    fn an_action_closes_its_notification_unless_resident() {
        let mut s = store();
        let id = s.add(0, sample("Mail", "Hi"));
        let mut n = sample("Player", "Song");
        n.resident = true;
        let resident = s.add(0, n);
        s.invoke(resident, "next");
        s.invoke(id, "reply");
        assert_eq!(ids(&s), [resident]);
        assert_eq!(
            s.outbox,
            [
                Signal::Invoked(resident, "next".into()),
                Signal::Invoked(id, "reply".into()),
                Signal::Closed(id, Reason::Dismissed),
            ]
        );
    }

    /// A file by its path or its URI, a sound of the theme by its name, and
    /// silence as a boolean or a whole number; none of them without the
    /// hints.
    #[test]
    fn sound_file_and_sound_name_and_suppress_sound_are_read() {
        let n = sent(
            "",
            &[],
            hints(vec![
                ("sound-file", Value::from("file:///srv/a%20b.oga")),
                ("sound-name", Value::from("message-new-instant")),
                ("suppress-sound", Value::Bool(true)),
            ]),
        );
        let asked = Asked {
            file: Some("/srv/a b.oga".into()),
            name: Some("message-new-instant".into()),
            silent: true,
        };
        assert_eq!(n.sound, asked);
        let n = sent(
            "",
            &[],
            hints(vec![
                ("sound-file", Value::from("/srv/c.wav")),
                ("suppress-sound", Value::U8(0)),
            ]),
        );
        assert_eq!(
            (n.sound.file.as_deref(), n.sound.silent),
            (Some("/srv/c.wav"), false)
        );
        assert_eq!(sent("", &[], HashMap::new()).sound, Asked::default());
    }

    /// An app told the server plays sounds may stop playing its own, so
    /// only while `notifications.sound` finds one to play.
    #[test]
    fn the_capabilities_name_sound_only_while_one_is_found() {
        follow(true, 50, false);
        assert!(!names_sound());
        assert!(Server.get_capabilities().contains(&"body".to_owned()));
        follow(true, 50, true);
        assert!(names_sound());
        follow(true, 50, false);
        assert!(!names_sound());
    }

    /// The app's file, then its named sound, then the setting's, as the
    /// spec has the server play the app's; none where the app asks for
    /// silence, or while the setting finds no sound, which plays none of
    /// the app's either.
    #[test]
    fn an_app_s_sound_wins_and_suppress_sound_silences() {
        let mut n = sample("Chat", "Hi");
        let bell = Sound::Named("bell".into());
        let own = || Some(bell.clone());
        assert_eq!(sounds(&n, own()), std::slice::from_ref(&bell));
        n.sound.name = Some("message-new-instant".into());
        n.sound.file = Some("/srv/ding.oga".into());
        let all = [
            Sound::File("/srv/ding.oga".into()),
            Sound::Named("message-new-instant".into()),
            bell.clone(),
        ];
        assert_eq!(sounds(&n, own()), all);
        assert_eq!(sounds(&n, None), []);
        n.sound.silent = true;
        assert_eq!(sounds(&n, own()), []);
    }
}
