//! Feral's GameMode, on the session bus: how many games it runs, and in
//! which programs. A thread of its own follows it while the game mode's
//! games turn it on (`gamemode.games`), while a panel that switches the
//! power mode shows, and while the NZXT devices run a preset alone or the
//! game mode's hold parts, which both end as GameMode puts the governor
//! back: GameMode sets the CPU's governor to performance while a game runs
//! and back once the last one quits. GameMode never touches
//! power-profiles-daemon itself (gamemoded 1.8 has no call to it).
//!
//! What it hears is kept for the shell, which hands it on after the nudge
//! in [`Shell::step_gamemode`](crate::shell::Shell::step_gamemode), to the
//! game mode, the power mode's governor and the NZXT devices, so that
//! GameMode's follower names none of them.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use tracing::debug;
use zbus::MatchRule;
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::names::BusName;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::sync::{self, lock};

/// GameMode's name on the session bus, which names its interface too, and
/// its object; and the bus's own.
const GAMEMODE: &str = "com.feralinteractive.GameMode";
const GAMEMODE_PATH: &str = "/com/feralinteractive/GameMode";
const BUS: &str = "org.freedesktop.DBus";

static FOLLOWING: Mutex<Following> = Mutex::new(Following {
    wanted: false,
    running: false,
    connection: None,
});
static HEARD: Mutex<Heard> = Mutex::new(Heard {
    count: None,
    signalled: false,
    games: Vec::new(),
});

struct Following {
    wanted: bool,
    running: bool,
    /// The thread's, which is closed to end it once nothing wants it.
    connection: Option<Connection>,
}

/// What GameMode said, kept for the shell.
struct Heard {
    /// How many games it runs, none without it on the bus, or before it
    /// answered.
    count: Option<i32>,
    /// Whether it signalled since the shell last asked.
    signalled: bool,
    /// Each change of the count since the shell last asked, in turn, with
    /// the programs of the games then.
    games: Vec<(Option<i32>, Vec<String>)>,
}

/// How many games GameMode runs, as it last said.
pub(crate) fn count() -> Option<i32> {
    lock(&HEARD).count
}

/// Whether GameMode signalled since this was last asked, which the shell
/// asks after each nudge. It sets the governor before it signals the count,
/// waiting for `cpugovctl` to have written it, so the governor read then is
/// the new one, but for the first of two games that quit together: it
/// lowers the count before it puts the governor back
/// (`game_mode_context_unregister` in gamemoded 1.8.2), so the first one's
/// signal can find the count at 0 with the governor still at performance,
/// and only the last one's comes with the governor back.
pub(crate) fn signalled() -> bool {
    std::mem::take(&mut lock(&HEARD).signalled)
}

/// Each change of the count of games GameMode runs since this was last
/// asked, in turn, with their programs' names, which the shell asks after
/// each nudge.
pub(crate) fn games() -> Vec<(Option<i32>, Vec<String>)> {
    std::mem::take(&mut lock(&HEARD).games)
}

/// Follows GameMode while `wanted`: the thread starts where it doesn't
/// run, and ends where nothing wants it. Only a change of `wanted` does
/// either, since the shell asks at every change of the settings or the
/// monitors, and without a session bus each ask would start a thread that
/// fails again.
pub(crate) fn follow(wanted: bool) {
    let mut f = lock(&FOLLOWING);
    if f.wanted == wanted {
        return;
    }
    f.wanted = wanted;
    if !wanted {
        let connection = f.connection.take();
        drop(f);
        // Ends the thread's messages, and with the connection the bus drops
        // its match rules.
        if let Some(c) = connection {
            let _ = c.close();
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

/// Tests run without the machine's GameMode, and count the starts instead.
fn start() {
    if cfg!(test) {
        #[cfg(test)]
        STARTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        lock(&FOLLOWING).running = false;
        return;
    }
    sync::spawn("gamemode", "following GameMode", || {
        loop {
            let followed = follow_gamemode();
            let mut f = lock(&FOLLOWING);
            // Unwanted and wanted again before the thread saw its connection
            // close, it is followed on a new one.
            if !(followed && f.wanted) {
                f.running = false;
                return;
            }
        }
    });
}

/// Follows GameMode on a connection of its own until nothing wants it,
/// which closes the connection: its coming and going on the bus, and its
/// games while it is there. Returns whether it did, which it doesn't where
/// the bus can't be reached or nothing wanted it by the time it could.
///
/// One iterator over every message the connection gets, with the bus's
/// match rules added and removed by hand, rather than an iterator for each
/// rule, so that one thread waits on both: GameMode's changes are followed
/// only while it is on the bus.
fn follow_gamemode() -> bool {
    let c = match Connection::session() {
        Ok(c) => c,
        Err(e) => {
            debug!("cannot reach the session bus for GameMode: {e}");
            return false;
        }
    };
    let comings = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(BUS)
        .and_then(|b| b.member("NameOwnerChanged"))
        .and_then(|b| b.add_arg(GAMEMODE))
        .map(|b| b.build());
    let changes = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(GAMEMODE)
        .and_then(|b| b.path(GAMEMODE_PATH))
        .and_then(|b| b.interface("org.freedesktop.DBus.Properties"))
        .and_then(|b| b.member("PropertiesChanged"))
        .map(|b| b.build());
    let (Ok(comings), Ok(changes), Ok(bus)) = (comings, changes, DBusProxy::new(&c)) else {
        return false;
    };
    // Made before the rules are added, and the rules before the count is
    // read, so that a game starting in between can't slip by.
    let messages = MessageIterator::from(&c);
    if ask_bus(&bus, true, &comings).is_none() {
        return false;
    }
    let mut owner = owner(&bus);
    if owner.is_some() {
        ask_bus(&bus, true, &changes);
    }
    let mut running = owner.as_deref().and_then(|o| count_of(&c, o));
    hear(&c, owner.as_deref(), running, true);
    {
        let mut f = lock(&FOLLOWING);
        if !f.wanted {
            drop(f);
            let _ = c.close();
            return false;
        }
        f.connection = Some(c.clone());
    }
    for m in messages.flatten() {
        let h = m.header();
        if m.message_type() != Type::Signal {
            continue;
        }
        match h.member().map(|m| m.as_str()) {
            Some("NameOwnerChanged") if h.sender().is_some_and(|s| s.as_str() == BUS) => {
                let Ok((name, _, new)) = m.body().deserialize::<(String, String, String)>() else {
                    continue;
                };
                if name != GAMEMODE {
                    continue;
                }
                let came = !new.is_empty();
                ask_bus(&bus, came, &changes);
                owner = came.then_some(new);
            }
            Some("PropertiesChanged")
                if owner.is_some()
                    && h.sender().map(|s| s.as_str()) == owner.as_deref()
                    && h.path().is_some_and(|p| p.as_str() == GAMEMODE_PATH) => {}
            _ => continue,
        }
        let now = owner.as_deref().and_then(|o| count_of(&c, o));
        hear(&c, owner.as_deref(), now, now != running);
        running = now;
    }
    true
}

/// Keeps for the shell that GameMode, on the bus as `owner`, signalled and
/// runs `count` games, and where the count `changed`, their programs'
/// names, which are read only then.
fn hear(c: &Connection, owner: Option<&str>, count: Option<i32>, changed: bool) {
    let names = changed.then(|| match owner {
        Some(o) if count.is_some_and(|n| n > 0) => games_of(c, o),
        _ => Vec::new(),
    });
    keep(count, names);
}

/// Keeps for the shell that GameMode signalled and runs `count` games, in
/// the programs `names` where the count changed, and nudges it.
fn keep(count: Option<i32>, names: Option<Vec<String>>) {
    let mut h = lock(&HEARD);
    h.count = count;
    h.signalled = true;
    h.games.extend(names.map(|names| (count, names)));
    drop(h);
    engine::nudge();
}

/// GameMode runs `count` games, in the programs `names`, as its thread
/// would hear it, for the tests, whose thread never starts.
#[cfg(test)]
pub(crate) fn pretend_games(count: i32, names: Vec<String>) {
    keep(Some(count), Some(names));
}

/// GameMode signals with its count as it was, as it does for the last game
/// once it has put the governor back, after a signal that already read the
/// count at 0, for the tests.
#[cfg(test)]
pub(crate) fn pretend_signal() {
    let count = lock(&HEARD).count;
    keep(count, None);
}

/// Whether GameMode is followed, for the tests, whose thread never starts.
#[cfg(test)]
pub(crate) fn followed() -> bool {
    lock(&FOLLOWING).wanted
}

#[cfg(test)]
static STARTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The names of the programs GameMode, on the bus as `owner`, runs games
/// in, as `ListGames` gives their pids, which name no program.
fn games_of(c: &Connection, owner: &str) -> Vec<String> {
    let reply = c.call_method(Some(owner), GAMEMODE_PATH, Some(GAMEMODE), "ListGames", &());
    let games: Vec<(i32, OwnedObjectPath)> = (reply.ok())
        .and_then(|r| r.body().deserialize().ok())
        .unwrap_or_default();
    (games.iter())
        .filter_map(|&(pid, _)| program(Path::new("/"), pid))
        .collect()
}

/// The name of process `pid`'s program under `root`, `/` but in tests, as
/// the kernel keeps it, cut to 15 bytes.
fn program(root: &Path, pid: i32) -> Option<String> {
    let comm = fs::read_to_string(root.join(format!("proc/{pid}/comm"))).ok()?;
    Some(comm.trim_end().to_owned()).filter(|n| !n.is_empty())
}

/// Has the bus add the match `rule`, or remove it unless `add`. None where
/// it refused.
fn ask_bus(bus: &DBusProxy, add: bool, rule: &MatchRule<'static>) -> Option<()> {
    let asked = if add {
        bus.add_match_rule(rule.clone())
    } else {
        bus.remove_match_rule(rule.clone())
    };
    if let Err(e) = &asked {
        let method = if add { "AddMatch" } else { "RemoveMatch" };
        debug!(method, "the bus refused a match rule for GameMode: {e}");
    }
    asked.ok()
}

/// GameMode's unique name on the bus, none where it isn't on it. It is
/// asked by that name from then on: GameMode starts on demand, which a
/// question to its well-known name would do had it just quit.
fn owner(bus: &DBusProxy) -> Option<String> {
    let name = BusName::try_from(GAMEMODE).ok()?;
    bus.get_name_owner(name).ok().map(|o| o.to_string())
}

/// How many games GameMode, on the bus as `owner`, runs.
fn count_of(c: &Connection, owner: &str) -> Option<i32> {
    let reply = c
        .call_method(
            Some(owner),
            GAMEMODE_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(GAMEMODE, "ClientCount"),
        )
        .ok()?;
    let count: OwnedValue = reply.body().deserialize().ok()?;
    i32::try_from(count).ok()
}

/// How many games GameMode runs, asked now on a connection of its own, for
/// a message while nothing may follow it. None where it isn't on the bus.
pub(crate) fn count_now() -> Option<i32> {
    let c = Connection::session().ok()?;
    let bus = DBusProxy::new(&c).ok()?;
    count_of(&c, &owner(&bus)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_change_of_what_is_wanted_starts_the_follower() {
        follow(true);
        follow(true);
        assert_eq!(STARTS.load(std::sync::atomic::Ordering::Relaxed), 1);
        follow(false);
        follow(false);
        follow(true);
        assert_eq!(STARTS.load(std::sync::atomic::Ordering::Relaxed), 2);
    }
}
