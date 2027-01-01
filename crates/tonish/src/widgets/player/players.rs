//! The players on the session bus, over MPRIS, which browsers, Spotify, mpv
//! with its script and most others answer to: which there are, what each
//! plays and how far along it is, and what they are asked to do.
//!
//! Each is asked by its unique name on the bus and never by the one it
//! took, so that a question starts no program.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use tracing::debug;
use zbus::MatchRule;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator, connection};
use zbus::message::Type;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use super::choice::{self, Current};
use super::cover;
use crate::sync::{self, lock, wait};

/// What every player's name on the bus starts with, and its object and
/// interfaces there; and the bus's own name.
const MPRIS: &str = "org.mpris.MediaPlayer2";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const BUS: &str = "org.freedesktop.DBus";

/// playerctl's daemon, which mirrors whichever other player was last
/// active, and would show that one twice.
const MIRROR: &str = "org.mpris.MediaPlayer2.playerctld";

/// The track a player names while it has none.
const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

/// How long a player gets to answer.
const ANSWER: Duration = Duration::from_millis(400);

/// How long the follower waits for the rest of a burst: a new song is
/// usually several signals in a row.
const BURST: Duration = Duration::from_millis(60);

/// A song's name on its player, by which a seek names it.
pub(super) type Track = OwnedObjectPath;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Status {
    Playing,
    Paused,
    Stopped,
}

/// What a player says it can be asked, each false where it can't be
/// controlled at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Can {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Player {
    /// Its unique name on the bus.
    pub owner: String,
    /// What it calls itself.
    pub name: String,
    pub status: Status,
    /// Since when it has had that status, as far as tonish saw.
    pub since: Instant,
    pub rate: f64,
    /// The song's, which a seek names, so that one that comes too late is
    /// ignored; none while it gives none.
    pub track: Option<Track>,
    /// The player's name where the song has no title.
    pub title: String,
    pub artist: String,
    pub album: String,
    /// In seconds.
    pub length: Option<f64>,
    /// The address of its cover.
    pub cover: Option<String>,
    pub can: Can,
    /// How far along it was, in seconds, and when it was there: players
    /// signal a jump, but not that time goes on.
    pub position: (f64, Instant),
}

impl Player {
    /// Whether there is something of it to show: a stopped one has nothing.
    pub fn shows(&self) -> bool {
        self.status != Status::Stopped
    }

    pub fn plays(&self) -> bool {
        self.status == Status::Playing
    }

    /// How far along it is at `now`, in seconds.
    pub fn position(&self, now: Instant) -> f64 {
        let (at, read) = self.position;
        let on = match self.status {
            Status::Playing => now.saturating_duration_since(read).as_secs_f64() * self.rate,
            _ => 0.0,
        };
        (at + on).clamp(0.0, self.length.unwrap_or(f64::MAX))
    }

    /// Whether it does `command`. Where it says it can't, the call would
    /// do nothing.
    pub fn can(&self, command: &Command) -> bool {
        match command {
            Command::PlayPause if self.plays() => self.can.pause,
            Command::PlayPause | Command::Play => self.can.play,
            Command::Pause => self.can.pause,
            Command::Next => self.can.next,
            Command::Previous => self.can.previous,
            Command::Seek { .. } => self.seeks(),
        }
    }

    /// Whether it can be sought, for which it has to name the song and its
    /// length too.
    pub fn seeks(&self) -> bool {
        self.can.seek && self.track.is_some() && self.length.is_some()
    }
}

/// What a player is asked to do.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Command {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    /// To this many seconds into the song, if it is still `track`.
    Seek {
        track: Track,
        to: f64,
    },
}

// ── State ────────────────────────────────────────────────────────────────────

/// What was last read, which the widget draws.
struct State {
    players: Vec<Player>,
    current: Option<Current>,
}

static STATE: Mutex<State> = Mutex::new(State {
    players: Vec::new(),
    current: None,
});
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Whether what the widget shows changed since this was last asked, which
/// the shell asks after each nudge.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Has the shell draw the widget again, from any thread.
pub(super) fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// The player that shows; none while none plays or is paused.
pub(super) fn current() -> Option<Player> {
    let state = lock(&STATE);
    let owner = &state.current.as_ref()?.owner;
    state.players.iter().find(|p| p.owner == *owner).cloned()
}

/// The other players with something to show, those playing first, and the
/// one that started or paused last first among each.
pub(super) fn others() -> Vec<Player> {
    let state = lock(&STATE);
    let current = state.current.as_ref().map(|c| c.owner.as_str());
    let mut others: Vec<Player> = (state.players.iter())
        .filter(|p| p.shows() && Some(p.owner.as_str()) != current)
        .cloned()
        .collect();
    others.sort_by_key(|p| (!p.plays(), std::cmp::Reverse(p.since)));
    others
}

/// Has the player `owner` show, until it goes or another starts.
pub(super) fn pick(owner: &str) {
    lock(&STATE).current = Some(Current {
        owner: owner.to_owned(),
        picked: Some(Instant::now()),
    });
    tell();
}

/// Keeps `players` as read, and works out which shows. Returns when to work
/// that out again, should nothing change until then.
pub(super) fn keep(players: Vec<Player>) -> Option<Instant> {
    let mut state = lock(&STATE);
    let (current, wake) = choice::next(&players, state.current.as_ref(), Instant::now());
    let owner = |c: &Option<Current>| c.as_ref().map(|c| c.owner.clone());
    if owner(&current) != owner(&state.current)
        && let Some(p) = (players.iter()).find(|p| Some(&p.owner) == owner(&current).as_ref())
    {
        debug!(player = %p.name, "player shows");
    }
    let changed = state.players != players || state.current != current;
    *state = State { players, current };
    let covers: Vec<String> = (state.players.iter().filter(|p| p.shows()))
        .filter_map(|p| p.cover.clone())
        .collect();
    drop(state);
    cover::keep(&covers);
    if changed {
        tell();
    }
    wake
}

/// Has the widget show the first of `players`, and the others as read, for
/// the tests, whose thread never starts.
#[cfg(test)]
pub(super) fn read_as(players: Vec<Player>) {
    let current = players.first().map(|p| Current {
        owner: p.owner.clone(),
        picked: None,
    });
    *lock(&STATE) = State { players, current };
}

// ── Following ────────────────────────────────────────────────────────────────

static FOLLOWING: Mutex<Following> = Mutex::new(Following {
    wanted: false,
    running: false,
    reached: None,
});

struct Following {
    wanted: bool,
    running: bool,
    /// The thread's, once it has read the players.
    reached: Option<Reached>,
}

struct Reached {
    connection: Connection,
    heard: Arc<Heard>,
}

/// What the signals said changed, for the follower to read again.
#[derive(Default)]
struct Heard {
    changes: Mutex<Changes>,
    wake: Condvar,
}

#[derive(Default)]
struct Changes {
    /// A player came or went.
    names: bool,
    /// The players that changed, by their unique names.
    owners: HashSet<String>,
    /// The connection closed, or is about to.
    ended: bool,
}

impl Heard {
    fn note(&self, change: impl FnOnce(&mut Changes)) {
        change(&mut lock(&self.changes));
        self.wake.notify_one();
    }

    /// Waits for a change, and [`BURST`] longer for those that come with
    /// it, or until `due`. None once it ended.
    fn next(&self, due: Option<Instant>) -> Option<Changes> {
        let mut changes = lock(&self.changes);
        while !changes.ended && !changes.names && changes.owners.is_empty() {
            let left = due.map(|at| at.saturating_duration_since(Instant::now()));
            if left == Some(Duration::ZERO) {
                return Some(Changes::default());
            }
            changes = wait(&self.wake, changes, left);
        }
        if !changes.ended {
            drop(changes);
            std::thread::sleep(BURST);
            changes = lock(&self.changes);
        }
        (!changes.ended).then(|| std::mem::take(&mut *changes))
    }
}

/// Follows the players while a bar holds the widget or a card shows its
/// panel. Only a change of `wanted` starts the thread or ends it, as the
/// shell asks at every change of the settings or the monitors.
pub(crate) fn follow(wanted: bool) {
    let mut f = lock(&FOLLOWING);
    if f.wanted == wanted {
        return;
    }
    f.wanted = wanted;
    if !wanted {
        let reached = f.reached.take();
        drop(f);
        // Closing it has the bus drop its match rules, and ends the thread
        // that takes its signals.
        if let Some(r) = reached {
            r.heard.note(|c| c.ended = true);
            let _ = r.connection.close();
        }
        return;
    }
    let starts = !f.running;
    f.running = true;
    drop(f);
    if starts {
        start();
    }
}

/// Tests run without the machine's players.
fn start() {
    if cfg!(test) {
        lock(&FOLLOWING).running = false;
        return;
    }
    sync::spawn("player", "following the players", || {
        loop {
            let followed = follow_players();
            keep(Vec::new());
            let mut f = lock(&FOLLOWING);
            f.reached = None;
            // Unwanted and wanted again before the thread saw that it was
            // to end, they are followed on a new connection.
            if !(followed && f.wanted) {
                f.running = false;
                return;
            }
        }
    });
}

/// Follows the players on a connection of its own until nothing wants it.
/// Returns whether it reached them, without which trying again would do no
/// better.
fn follow_players() -> bool {
    let (c, bus) = match connect() {
        Ok(reached) => reached,
        Err(e) => {
            debug!("cannot reach the session bus for the players: {e}");
            return false;
        }
    };
    let heard = Arc::new(Heard::default());
    // Taken before the rules are added, and the rules added before the
    // players are read, so that a change in between can't slip by.
    let messages = MessageIterator::from(&c);
    let added = rules()
        .and_then(|rules| (rules.into_iter()).try_for_each(|rule| Ok(bus.add_match_rule(rule)?)));
    if let Err(e) = added {
        debug!("cannot follow the players: {e}");
        return false;
    }
    {
        let heard = heard.clone();
        sync::spawn("player signals", "the players' signals", move || {
            listen(messages, &heard);
        });
    }
    let mut known = Vec::new();
    come_and_go(&c, &bus, &mut known);
    for k in &mut known {
        k.read(&c);
    }
    let mut due = keep(shown(&known));
    {
        let mut f = lock(&FOLLOWING);
        if !f.wanted {
            drop(f);
            let _ = c.close();
            return true;
        }
        f.reached = Some(Reached {
            connection: c.clone(),
            heard: heard.clone(),
        });
    }
    while let Some(mut changes) = heard.next(due) {
        if changes.names {
            changes.owners.extend(come_and_go(&c, &bus, &mut known));
        }
        for k in &mut known {
            if changes.owners.contains(&k.owner) {
                k.read(&c);
            }
        }
        due = keep(shown(&known));
    }
    true
}

/// The session bus, where a player that hangs holds a call up for
/// [`ANSWER`] at most.
fn connect() -> zbus::Result<(Connection, DBusProxy<'static>)> {
    let c = connection::Builder::session()?
        .method_timeout(ANSWER)
        .build()?;
    let bus = DBusProxy::new(&c)?;
    Ok((c, bus))
}

/// A player coming or going, its properties changing, and a jump along its
/// song, which no property tells of.
fn rules() -> zbus::Result<[MatchRule<'static>; 3]> {
    let signal = || MatchRule::builder().msg_type(Type::Signal);
    Ok([
        (signal().sender(BUS)?)
            .member("NameOwnerChanged")?
            .arg0ns(MPRIS)?
            .build(),
        (signal().path(PATH)?)
            .interface(PROPERTIES)?
            .member("PropertiesChanged")?
            .build(),
        (signal().path(PATH)?)
            .interface(PLAYER)?
            .member("Seeked")?
            .build(),
    ])
}

/// Notes in `heard` who each of `messages` came from, until the connection
/// closes.
fn listen(messages: MessageIterator, heard: &Heard) {
    for m in messages.flatten() {
        if m.message_type() != Type::Signal {
            continue;
        }
        let h = m.header();
        match h.member().map(|m| m.as_str()) {
            Some("NameOwnerChanged") => heard.note(|c| c.names = true),
            Some("PropertiesChanged" | "Seeked") => {
                if let Some(sender) = h.sender() {
                    heard.note(|c| _ = c.owners.insert(sender.to_string()));
                }
            }
            _ => {}
        }
    }
    heard.note(|c| c.ended = true);
}

/// Has the follower read player `owner` again, as where its panel opens,
/// since a player may drift from the time worked out.
pub(super) fn read_again(owner: &str) {
    if let Some(r) = &lock(&FOLLOWING).reached {
        r.heard.note(|c| _ = c.owners.insert(owner.to_owned()));
    }
}

// ── Reading ──────────────────────────────────────────────────────────────────

pub(super) type Properties = HashMap<String, OwnedValue>;

/// A player on the bus, whether it has answered yet or not: one may take
/// its name before it serves its object.
struct Known {
    owner: String,
    name: String,
    player: Option<Player>,
}

impl Known {
    /// Reads it again on `c`. One that doesn't answer keeps what it last
    /// said.
    fn read(&mut self, c: &Connection) {
        let asked = Instant::now();
        match properties(c, &self.owner, PLAYER) {
            Ok(p) => {
                // Halfway between the question and the answer, which a slow
                // player gives late.
                let read = asked + asked.elapsed() / 2;
                let before = self.player.take();
                self.player = Some(player(&self.owner, &self.name, &p, read, before.as_ref()));
            }
            Err(e) => debug!(player = %self.name, "a player did not answer: {e}"),
        }
    }
}

fn shown(known: &[Known]) -> Vec<Player> {
    known.iter().filter_map(|k| k.player.clone()).collect()
}

/// Brings `known` in line with the players on the bus now, and returns
/// those that came, by their unique names.
fn come_and_go(c: &Connection, bus: &DBusProxy, known: &mut Vec<Known>) -> Vec<String> {
    let names = match bus.list_names() {
        Ok(names) => names,
        Err(e) => {
            debug!("cannot list the players: {e}");
            return Vec::new();
        }
    };
    // By owner, as VLC takes two names for its one player.
    let mut owners: Vec<(String, String)> = Vec::new();
    for name in names.iter().filter(|n| is_player(n.as_str())) {
        if let Ok(owner) = bus.get_name_owner(name.inner().clone())
            && !owners.iter().any(|(o, _)| *o == *owner.as_str())
        {
            owners.push((owner.to_string(), name.to_string()));
        }
    }
    known.retain(|k| {
        let stays = owners.iter().any(|(o, _)| *o == k.owner);
        if !stays {
            debug!(player = %k.name, "player gone");
        }
        stays
    });
    owners.retain(|(o, _)| !known.iter().any(|k| k.owner == *o));
    (owners.into_iter())
        .map(|(owner, on_bus)| {
            let name = identity(c, &owner, &on_bus);
            debug!(player = %name, "player appeared");
            known.push(Known {
                owner: owner.clone(),
                name,
                player: None,
            });
            owner
        })
        .collect()
}

pub(super) fn is_player(name: &str) -> bool {
    let rest = name.strip_prefix(MPRIS).and_then(|r| r.strip_prefix('.'));
    rest.is_some_and(|r| !r.is_empty()) && name != MIRROR
}

/// What the player on the bus as `owner` calls itself, or the first word of
/// its name `on_bus` after MPRIS's, such as `mpv`, where it doesn't say.
fn identity(c: &Connection, owner: &str, on_bus: &str) -> String {
    let said = (properties(c, owner, MPRIS).ok())
        .and_then(|p| text(p.get("Identity")?))
        .filter(|name| !name.trim().is_empty());
    said.unwrap_or_else(|| {
        let rest = on_bus.strip_prefix(MPRIS).unwrap_or(on_bus);
        let word = rest.trim_start_matches('.').split('.').next();
        word.unwrap_or(on_bus).to_owned()
    })
}

fn properties(c: &Connection, owner: &str, interface: &str) -> zbus::Result<Properties> {
    let reply = c.call_method(Some(owner), PATH, Some(PROPERTIES), "GetAll", &(interface,))?;
    reply.body().deserialize()
}

/// The player on the bus as `owner`, which calls itself `name`, from its
/// properties `p` as they were at `read`, after it was as `before`.
pub(super) fn player(
    owner: &str,
    name: &str,
    p: &Properties,
    read: Instant,
    before: Option<&Player>,
) -> Player {
    let status = match p.get("PlaybackStatus").and_then(text).as_deref() {
        Some("Playing") => Status::Playing,
        Some("Paused") => Status::Paused,
        _ => Status::Stopped,
    };
    let flag = |key| p.get(key).is_some_and(|v| matches!(**v, Value::Bool(true)));
    // Left out, it says the player can be controlled.
    let controlled = !p.contains_key("CanControl") || flag("CanControl");
    let can = |key| controlled && flag(key);
    let metadata: Properties = (p.get("Metadata"))
        .and_then(|m| m.try_clone().ok()?.try_into().ok())
        .unwrap_or_default();
    let said = |key| {
        (metadata.get(key).and_then(text))
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
    };
    // On one line and without control characters, which a web page may put
    // in its title, and a terminal `tonish msg` prints it in would obey.
    let words = |key| {
        let t: String = said(key)?;
        let words = t.split(|c: char| c.is_whitespace() || c.is_control());
        let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
        (!words.is_empty()).then(|| words.join(" "))
    };
    let seconds = |v: &OwnedValue| number(v).map(|us| us / 1e6);
    Player {
        owner: owner.to_owned(),
        name: name.to_owned(),
        status,
        since: (before.filter(|b| b.status == status)).map_or(read, |b| b.since),
        rate: (p.get("Rate").and_then(number)).map_or(1.0, |r| r.max(0.0)),
        track: said("mpris:trackid")
            .filter(|t| t != NO_TRACK)
            .and_then(|t| Track::try_from(t).ok()),
        title: words("xesam:title").unwrap_or_else(|| name.to_owned()),
        artist: words("xesam:artist").unwrap_or_default(),
        album: words("xesam:album").unwrap_or_default(),
        length: (metadata.get("mpris:length").and_then(seconds)).filter(|&l| l > 0.0),
        cover: said("mpris:artUrl"),
        can: Can {
            play: can("CanPlay"),
            pause: can("CanPause"),
            next: can("CanGoNext"),
            previous: can("CanGoPrevious"),
            seek: can("CanSeek"),
        },
        position: (p.get("Position").and_then(seconds).unwrap_or(0.0), read),
    }
}

/// `v` as text: a string, an object's path, or a list of strings joined,
/// as the artists are. Some players give one of them where the
/// specification has another.
fn text(v: &OwnedValue) -> Option<String> {
    fn of(v: &Value) -> Option<String> {
        match v {
            Value::Str(s) => Some(s.to_string()),
            Value::ObjectPath(p) => Some(p.to_string()),
            Value::Array(a) => Some(a.iter().filter_map(of).collect::<Vec<_>>().join(", ")),
            Value::Value(v) => of(v),
            _ => None,
        }
    }
    of(v)
}

/// `v` as a number, whichever type it came in: the specification has a
/// length as an `x`, and some players send a `t` or a `d`.
fn number(v: &OwnedValue) -> Option<f64> {
    Some(match **v {
        Value::I64(n) => n as f64,
        Value::U64(n) => n as f64,
        Value::I32(n) => f64::from(n),
        Value::U32(n) => f64::from(n),
        Value::F64(n) if n.is_finite() => n,
        _ => return None,
    })
}

// ── Asking ───────────────────────────────────────────────────────────────────

/// The player that shows, and the connection it is reached on: the
/// follower's, or while nothing follows the players, one of its own, on
/// which they are read for the answer.
pub(super) fn reach() -> Option<(Player, Option<Connection>)> {
    let following = (lock(&FOLLOWING).reached.as_ref()).map(|r| r.connection.clone());
    if following.is_some() || cfg!(test) {
        return Some((current()?, following));
    }
    let (c, bus) = match connect() {
        Ok(reached) => reached,
        Err(e) => {
            debug!("cannot reach the session bus for the players: {e}");
            return None;
        }
    };
    let mut known = Vec::new();
    come_and_go(&c, &bus, &mut known);
    for k in &mut known {
        k.read(&c);
    }
    let mut players = shown(&known);
    let (current, _) = choice::next(&players, None, Instant::now());
    let owner = current?.owner;
    let k = players.iter().position(|p| p.owner == owner)?;
    Some((players.swap_remove(k), Some(c)))
}

/// Asks `player` for `command`, as a press on the widget does.
pub(super) fn ask(player: &Player, command: Command) {
    let following = (lock(&FOLLOWING).reached.as_ref()).map(|r| r.connection.clone());
    ask_on(following, player, command);
}

/// As [`ask`], on `connection`, as [`reach`] gives it. On a thread of its
/// own, so that a player slow to answer holds nothing up, and what it
/// changes comes back as its signals.
pub(super) fn ask_on(connection: Option<Connection>, player: &Player, command: Command) {
    if !player.can(&command) {
        return;
    }
    #[cfg(test)]
    lock(&ASKED).push((player.owner.clone(), command.clone()));
    let Some(c) = connection else {
        return;
    };
    let (owner, name) = (player.owner.clone(), player.name.clone());
    sync::spawn("player call", "asking a player", move || {
        let call =
            |method: &str| c.call_method(Some(owner.as_str()), PATH, Some(PLAYER), method, &());
        let asked = match &command {
            Command::PlayPause => call("PlayPause"),
            Command::Play => call("Play"),
            Command::Pause => call("Pause"),
            Command::Next => call("Next"),
            Command::Previous => call("Previous"),
            Command::Seek { track, to } => {
                let to = (to * 1e6) as i64;
                let body = (track, to);
                c.call_method(
                    Some(owner.as_str()),
                    PATH,
                    Some(PLAYER),
                    "SetPosition",
                    &body,
                )
            }
        };
        if let Err(e) = asked {
            debug!(player = %name, "a player did not answer: {e}");
        }
        // Not every player signals the jump it was asked for.
        if matches!(command, Command::Seek { .. }) {
            read_again(&owner);
        }
    });
}

/// What the players were asked in the tests, which reach none, by their
/// unique names.
#[cfg(test)]
static ASKED: Mutex<Vec<(String, Command)>> = Mutex::new(Vec::new());

/// What the players were asked since this was last called.
#[cfg(test)]
pub(super) fn asked() -> Vec<(String, Command)> {
    std::mem::take(&mut lock(&ASKED))
}

/// For the tests: a song of four minutes that plays, a quarter of the way
/// along, on a player that does everything.
#[cfg(test)]
pub(super) fn sample() -> Player {
    let now = Instant::now();
    Player {
        owner: ":1.1".into(),
        name: "Spotify".into(),
        status: Status::Playing,
        since: now,
        rate: 1.0,
        track: Track::try_from("/track/1").ok(),
        title: "Paper Lanterns".into(),
        artist: "Northbound".into(),
        album: "Harbour Lights".into(),
        length: Some(240.0),
        cover: None,
        can: Can {
            play: true,
            pause: true,
            next: true,
            previous: true,
            seek: true,
        },
        position: (60.0, now),
    }
}
