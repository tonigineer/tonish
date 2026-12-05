//! The CPU's governor, which can leave power-profiles-daemon no mode but
//! performance, and GameMode, which sets the governor to performance while
//! a game runs and back once the last one quits. The governor is read as
//! the panel opens and after a refusal, and again at each change GameMode
//! signals; the bar's wheel and the game mode read it afresh, from sysfs
//! alone, as they need it. GameMode is followed while a panel that
//! switches the power mode shows, its own or the NZXT one, and while its
//! games turn tonish's game mode on (`gamemode.games`), which hears of each
//! change of their count: GameMode never touches power-profiles-daemon
//! itself (gamemoded 1.8 has no call to it).

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::debug;
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::sync::{self, lock};

/// GameMode's name on the session bus, which names its interface too, and
/// its object; and the bus's own.
const GAMEMODE: &str = "com.feralinteractive.GameMode";
const GAMEMODE_PATH: &str = "/com/feralinteractive/GameMode";
const BUS: &str = "org.freedesktop.DBus";

/// cpufreq's governor and driver of the first CPU, as sysfs names them,
/// and the games GameMode runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Governor {
    /// Empty where unread, or where cpufreq has none, as in a virtual
    /// machine.
    pub name: String,
    pub driver: String,
    /// None without GameMode on the session bus, or before it answered.
    pub games: Option<i32>,
}

impl Governor {
    /// Whether it leaves the daemon, writing its modes to the CPU through
    /// `daemon_driver`, no mode but performance: those drivers write the
    /// energy preference, which it may [refuse](Self::refuses_preferences).
    /// The other drivers the daemon has, such as the platform's, take any
    /// mode.
    pub fn pins(&self, daemon_driver: Option<&str>) -> bool {
        self.refuses_preferences() && matches!(daemon_driver, Some("intel_pstate" | "amd_pstate"))
    }

    /// Whether it refuses every energy preference but performance's, as
    /// intel_pstate in its active mode and amd-pstate in its EPP mode do
    /// with EBUSY under the performance governor:
    /// `intel_pstate_set_energy_pref_index` and amd-pstate's
    /// `store_energy_performance_preference` in the kernel.
    pub fn refuses_preferences(&self) -> bool {
        self.performance() && matches!(self.driver.as_str(), "intel_pstate" | "amd-pstate-epp")
    }

    pub fn performance(&self) -> bool {
        self.name == "performance"
    }

    /// Whether GameMode runs a game.
    pub fn gaming(&self) -> bool {
        self.games.is_some_and(|n| n > 0)
    }

    /// Who keeps the CPU at performance, short enough for the panel's
    /// header to say on one line after "Locked: ".
    pub fn why(&self) -> &'static str {
        if self.gaming() {
            "GameMode holds performance"
        } else {
            "governor is performance"
        }
    }
}

/// What was last read, kept between openings of the panel, so that one
/// opening during a game names GameMode from its first frame.
static GOVERNOR: Mutex<Governor> = Mutex::new(Governor {
    name: String::new(),
    driver: String::new(),
    games: None,
});
static CHANGED: AtomicBool = AtomicBool::new(false);
static FOLLOWING: Mutex<Following> = Mutex::new(Following {
    panel: false,
    games: false,
    running: false,
    connection: None,
});

struct Following {
    /// Whether a panel that switches the power mode shows, its own or the
    /// NZXT one.
    panel: bool,
    /// Whether GameMode's games turn the game mode on.
    games: bool,
    running: bool,
    /// The thread's, which is closed to end it once nothing wants it.
    connection: Option<Connection>,
}

impl Following {
    fn wanted(&self) -> bool {
        self.panel || self.games
    }
}

pub(super) fn governor() -> Governor {
    lock(&GOVERNOR).clone()
}

/// Whether it changed since this was last asked, which the shell asks
/// after each nudge, to draw the widget again.
pub(super) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Has the widget see `governor`, for the tests, which read no sysfs.
#[cfg(test)]
pub(super) fn read_as(governor: Governor) {
    *lock(&GOVERNOR) = governor;
}

/// Whether GameMode is to be followed, as a panel that switches the power
/// mode shows, its own or the NZXT one, for the tests, whose thread never
/// starts.
#[cfg(test)]
pub(crate) fn followed() -> bool {
    lock(&FOLLOWING).panel
}

/// Follows GameMode while a panel that switches the power mode shows, its
/// own or the NZXT one, held on a bar or not, and reads the governor as it
/// opens. GameMode changes the governor only as games start and quit,
/// which the panel needn't hear of while it is closed.
pub(crate) fn follow(shows: bool) {
    lock(&FOLLOWING).panel = shows;
    if shows {
        reread();
    }
    want();
}

/// Follows GameMode while its `games` turn the game mode on.
pub(crate) fn follow_games(games: bool) {
    let mut f = lock(&FOLLOWING);
    if f.games != games {
        f.games = games;
        drop(f);
        want();
    }
}

/// Starts the thread where anything wants it, and ends it where nothing
/// does.
fn want() {
    let mut f = lock(&FOLLOWING);
    if !f.wanted() {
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

/// Tests draw the panel without the machine's GameMode.
fn start() {
    if cfg!(test) {
        lock(&FOLLOWING).running = false;
        return;
    }
    sync::spawn("gamemode", "following GameMode", || {
        loop {
            let followed = follow_gamemode();
            let mut f = lock(&FOLLOWING);
            // A panel closed and opened again before the thread saw its
            // connection close is followed on a new one.
            if !(followed && f.wanted()) {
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
    let rule =
        |b: zbus::Result<zbus::match_rule::Builder<'static>>| b.map(|b| b.build().to_string());
    let comings = rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(BUS)
            .and_then(|b| b.member("NameOwnerChanged"))
            .and_then(|b| b.add_arg(GAMEMODE)),
    );
    let changes = rule(
        MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(GAMEMODE)
            .and_then(|b| b.path(GAMEMODE_PATH))
            .and_then(|b| b.interface("org.freedesktop.DBus.Properties"))
            .and_then(|b| b.member("PropertiesChanged")),
    );
    let (Ok(comings), Ok(changes)) = (comings, changes) else {
        return false;
    };
    // Made before the rules are added, and the rules before the count is
    // read, so that a game starting in between can't slip by.
    let messages = MessageIterator::from(&c);
    if ask_bus(&c, "AddMatch", &comings).is_none() {
        return false;
    }
    let mut owner = owner(&c);
    if owner.is_some() {
        ask_bus(&c, "AddMatch", &changes);
    }
    let mut running = owner.as_deref().and_then(|o| count(&c, o));
    reread_with(running);
    tell(&c, owner.as_deref(), running);
    {
        let mut f = lock(&FOLLOWING);
        if !f.wanted() {
            drop(f);
            let _ = c.close();
            return false;
        }
        f.connection = Some(c.clone());
    }
    // GameMode sets the governor before it signals the count, waiting for
    // `cpugovctl` to have written it, so the governor read then is the new
    // one.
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
                ask_bus(&c, if came { "AddMatch" } else { "RemoveMatch" }, &changes);
                owner = came.then_some(new);
            }
            Some("PropertiesChanged")
                if owner.is_some()
                    && h.sender().map(|s| s.as_str()) == owner.as_deref()
                    && h.path().is_some_and(|p| p.as_str() == GAMEMODE_PATH) => {}
            _ => continue,
        }
        let now = owner.as_deref().and_then(|o| count(&c, o));
        reread_with(now);
        if now != running {
            tell(&c, owner.as_deref(), now);
        }
        running = now;
    }
    true
}

/// Tells the game mode how many games GameMode, on the bus as `owner`,
/// runs, and their programs' names, read only as the count changes.
fn tell(c: &Connection, owner: Option<&str>, count: Option<i32>) {
    let names = match owner {
        Some(o) if count.is_some_and(|n| n > 0) => games_of(c, o),
        _ => Vec::new(),
    };
    crate::gamemode::games(count, names);
}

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

/// Has the bus add or remove a match `rule`, `method` being `AddMatch` or
/// `RemoveMatch`. None where it refused.
fn ask_bus(c: &Connection, method: &str, rule: &str) -> Option<()> {
    let asked = c.call_method(
        Some(BUS),
        "/org/freedesktop/DBus",
        Some(BUS),
        method,
        &(rule,),
    );
    if let Err(e) = &asked {
        debug!(method, "the bus refused a match rule for GameMode: {e}");
    }
    asked.ok().map(drop)
}

/// GameMode's unique name on the bus, none where it isn't on it. It is
/// asked by that name from then on: GameMode starts on demand, which a
/// question to its well-known name would do had it just quit.
fn owner(c: &Connection) -> Option<String> {
    let reply = c
        .call_method(
            Some(BUS),
            "/org/freedesktop/DBus",
            Some(BUS),
            "GetNameOwner",
            &(GAMEMODE,),
        )
        .ok()?;
    reply.body().deserialize::<String>().ok()
}

/// How many games GameMode, on the bus as `owner`, runs.
fn count(c: &Connection, owner: &str) -> Option<i32> {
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

/// How many games GameMode runs, none where it isn't on the bus.
fn games(c: &Connection) -> Option<i32> {
    count(c, &owner(c)?)
}

/// Reads the governor anew, as the panel opens and after the daemon
/// refused a switch, keeping what GameMode last said.
pub(super) fn reread() {
    let games = governor().games;
    reread_with(games);
}

fn reread_with(games: Option<i32>) {
    // The tests' governor is the one they set, whatever the machine's is.
    if cfg!(test) {
        return;
    }
    let (name, driver) = read(Path::new("/"));
    let read = Governor {
        name,
        driver,
        games,
    };
    let mut kept = lock(&GOVERNOR);
    if *kept != read {
        debug!(governor = %read.name, driver = %read.driver, games = ?read.games, "CPU governor read");
        *kept = read;
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    }
}

/// The first CPU's governor and driver under `root`, `/` but in tests,
/// empty where cpufreq has none. power-profiles-daemon writes every CPU
/// alike, and GameMode sets every CPU's governor.
fn read(root: &Path) -> (String, String) {
    let dir = root.join("sys/devices/system/cpu/cpu0/cpufreq");
    let read = |name| {
        let text = fs::read_to_string(dir.join(name)).unwrap_or_default();
        text.trim().to_owned()
    };
    (read("scaling_governor"), read("scaling_driver"))
}

/// The governor read now, as GameMode sets it during a game, without
/// GameMode's count. The tests get what they had the widget see instead.
pub(super) fn now() -> Governor {
    if cfg!(test) {
        return governor();
    }
    let (name, driver) = read(Path::new("/"));
    Governor {
        name,
        driver,
        games: None,
    }
}

/// The governor read now, for a message while the panel may be closed:
/// GameMode is asked on a connection of its own, and only where the
/// governor is performance, the only time it is named. The tests get what
/// they had the widget see instead.
pub(super) fn read_now() -> Governor {
    if cfg!(test) {
        return governor();
    }
    let (name, driver) = read(Path::new("/"));
    let games = (name == "performance")
        .then(|| Connection::session().ok().and_then(|c| games(&c)))
        .flatten();
    Governor {
        name,
        driver,
        games,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    /// As this machine has them during a game, and empty in a virtual
    /// machine without cpufreq.
    #[test]
    fn the_governor_and_driver_are_read_under_a_root() {
        let root = Folder::new("powermode-governor");
        assert_eq!(read(root.path()), (String::new(), String::new()));
        let dir = root.path().join("sys/devices/system/cpu/cpu0/cpufreq");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("scaling_governor"), "performance\n").unwrap();
        fs::write(dir.join("scaling_driver"), "intel_pstate\n").unwrap();
        let read = read(root.path());
        assert_eq!(read, ("performance".into(), "intel_pstate".into()));
    }

    /// Only intel_pstate in its active mode and amd-pstate with EPP refuse
    /// a preference under the performance governor, and only a daemon that
    /// writes the preference through them is refused.
    #[test]
    fn the_performance_governor_pins_the_drivers_that_write_a_preference() {
        let governor = |name: &str, driver: &str| Governor {
            name: name.into(),
            driver: driver.into(),
            games: None,
        };
        let intel = Some("intel_pstate");
        assert!(governor("performance", "intel_pstate").pins(intel));
        assert!(governor("performance", "amd-pstate-epp").pins(Some("amd_pstate")));
        assert!(!governor("powersave", "intel_pstate").pins(intel));
        assert!(
            !governor("performance", "intel_cpufreq").pins(intel),
            "passive"
        );
        assert!(!governor("performance", "amd-pstate").pins(Some("amd_pstate")));
        assert!(!governor("performance", "acpi-cpufreq").pins(None));
        assert!(
            !governor("performance", "intel_pstate").pins(None),
            "no CPU driver"
        );
        let gaming = Governor {
            games: Some(1),
            ..governor("performance", "intel_pstate")
        };
        assert_eq!(gaming.why(), "GameMode holds performance");
        let idle = Governor {
            games: Some(0),
            ..gaming
        };
        assert_eq!(idle.why(), "governor is performance");
    }
}
