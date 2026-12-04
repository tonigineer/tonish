//! The CPU's governor, which can leave power-profiles-daemon no mode but
//! performance, and GameMode, which sets the governor to performance while
//! a game runs and back once the last one quits. The governor is read as
//! the panel opens and after a refusal, and again at each change GameMode
//! signals, which is followed only while the panel shows.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::debug;
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::OwnedValue;

use crate::sync::{self, lock};

/// GameMode's name on the session bus, which names its interface too, and
/// its object.
const GAMEMODE: &str = "com.feralinteractive.GameMode";
const GAMEMODE_PATH: &str = "/com/feralinteractive/GameMode";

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
    /// `daemon_driver`, no mode but performance. Those drivers write the
    /// energy preference, which intel_pstate in its active mode and
    /// amd-pstate in its EPP mode refuse with EBUSY under the performance
    /// governor for anything but performance's:
    /// `intel_pstate_set_energy_pref_index` and amd-pstate's
    /// `store_energy_performance_preference` in the kernel. The other
    /// drivers the daemon has, such as the platform's, take any mode.
    pub fn pins(&self, daemon_driver: Option<&str>) -> bool {
        self.performance()
            && matches!(self.driver.as_str(), "intel_pstate" | "amd-pstate-epp")
            && matches!(daemon_driver, Some("intel_pstate" | "amd_pstate"))
    }

    pub fn performance(&self) -> bool {
        self.name == "performance"
    }

    /// Who keeps the CPU at performance, short enough for the panel's
    /// header to say on one line after "Locked: ".
    pub fn why(&self) -> &'static str {
        if self.games.is_some_and(|n| n > 0) {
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
    wanted: false,
    running: false,
    connection: None,
});

struct Following {
    /// Whether the panel shows.
    wanted: bool,
    running: bool,
    /// The thread's, which the panel's closing closes to end it.
    connection: Option<Connection>,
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

/// Whether GameMode is to be followed, as the panel shows, for the tests,
/// whose thread never starts.
#[cfg(test)]
pub(crate) fn followed() -> bool {
    lock(&FOLLOWING).wanted
}

/// Follows GameMode while the power mode's panel shows, held on a bar or
/// not, and reads the governor as it opens. GameMode changes the governor
/// only as games start and quit, which nothing needs to hear of while the
/// panel is closed.
pub(crate) fn follow(shows: bool) {
    let mut f = lock(&FOLLOWING);
    f.wanted = shows;
    if !shows {
        let connection = f.connection.take();
        drop(f);
        // Ends the thread's signals, and with the connection the bus drops
        // their match rule.
        if let Some(c) = connection {
            let _ = c.close();
        }
        return;
    }
    let starts = !f.running;
    f.running = true;
    drop(f);
    reread();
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
            if !(followed && f.wanted) {
                f.running = false;
                return;
            }
        }
    });
}

/// Follows GameMode on a connection of its own until the panel closes it.
/// Returns whether it did, which it doesn't where the bus can't be reached,
/// GameMode isn't on it, or the panel closed before it began.
fn follow_gamemode() -> bool {
    let c = match Connection::session() {
        Ok(c) => c,
        Err(e) => {
            debug!("cannot reach the session bus for GameMode: {e}");
            return false;
        }
    };
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(GAMEMODE)
        .and_then(|b| b.path(GAMEMODE_PATH))
        .and_then(|b| b.interface("org.freedesktop.DBus.Properties"))
        .and_then(|b| b.member("PropertiesChanged"))
        .map(|b| b.build());
    // Followed before the count is read, so that a game starting in between
    // can't slip by.
    let Ok(messages) = rule.and_then(|rule| MessageIterator::for_match_rule(rule, &c, Some(8)))
    else {
        return false;
    };
    let running = games(&c);
    reread_with(running);
    {
        let mut f = lock(&FOLLOWING);
        if running.is_none() || !f.wanted {
            drop(f);
            let _ = c.close();
            return false;
        }
        f.connection = Some(c.clone());
    }
    // GameMode sets the governor before it signals the count, waiting for
    // `cpugovctl` to have written it, so the governor read then is the new
    // one.
    for _ in messages {
        reread_with(games(&c));
    }
    true
}

/// How many games GameMode runs, none where it isn't on the bus. It is
/// asked only where it runs already: GameMode starts on demand, and the
/// question itself would start it.
fn games(c: &Connection) -> Option<i32> {
    let owned = c
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &(GAMEMODE,),
        )
        .ok()?;
    if !owned.body().deserialize::<bool>().ok()? {
        return None;
    }
    let reply = c
        .call_method(
            Some(GAMEMODE),
            GAMEMODE_PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(GAMEMODE, "ClientCount"),
        )
        .ok()?;
    let count: OwnedValue = reply.body().deserialize().ok()?;
    i32::try_from(count).ok()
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
