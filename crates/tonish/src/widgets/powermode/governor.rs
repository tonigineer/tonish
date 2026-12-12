//! The CPU's governor, which can leave power-profiles-daemon no mode but
//! performance, and which GameMode sets to performance while a game runs
//! and back once the last one quits. The governor is read as the panel
//! opens and after a refusal, and again at each change GameMode signals,
//! with the count of games it last said (`gamemoded.rs`); the bar's wheel
//! and the game mode read it afresh, from sysfs alone, as they need it.

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::debug;

use crate::gamemoded;
use crate::sync::lock;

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

    /// Who keeps the CPU at performance, for a message to say "while …
    /// holds it" of.
    pub fn holder(&self) -> &'static str {
        if self.gaming() {
            "GameMode"
        } else {
            "its governor"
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

/// Reads the governor anew, as the panel opens, after the daemon refused a
/// switch, and as GameMode signals, with the count of games GameMode last
/// said.
pub(crate) fn reread() {
    // The tests' governor is the one they set, whatever the machine's is.
    if cfg!(test) {
        return;
    }
    let (name, driver) = read(Path::new("/"));
    let read = Governor {
        name,
        driver,
        games: gamemoded::count(),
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

/// The governor read now, as GameMode sets it during a game, with the
/// count of games GameMode last said while it is followed, rather than
/// asked, which a message on the shell's thread can't wait for. The tests
/// get what they had the widget see instead.
pub(super) fn now() -> Governor {
    if cfg!(test) {
        return governor();
    }
    let (name, driver) = read(Path::new("/"));
    Governor {
        name,
        driver,
        games: gamemoded::count(),
    }
}

/// [`now`], for a message while the panel may be closed and GameMode may
/// not be followed: GameMode is asked on a connection of its own, and only
/// where the governor is performance, the only time it is named. The tests
/// keep the count they had the widget see, with no session bus to ask.
pub(super) fn read_now() -> Governor {
    let mut g = now();
    if g.name == "performance" && !cfg!(test) {
        g.games = gamemoded::count_now();
    }
    g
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
        assert_eq!(gaming.holder(), "GameMode");
        let idle = Governor {
            games: Some(0),
            ..gaming
        };
        assert_eq!(idle.why(), "governor is performance");
        assert_eq!(idle.holder(), "its governor");
    }
}
