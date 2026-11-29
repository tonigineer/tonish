//! A laptop's own screen's backlight, from the files under a root, `/` but
//! in tests, set through logind, which lets an unprivileged session do it
//! where the files are root's to write. Neither sysfs nor the kernel's
//! documentation ties a backlight to a connector, so the backlight goes
//! with the one built-in screen a laptop has.

use std::fs;
use std::path::Path;

use zbus::blocking::Connection;

use super::reader::Level;
use crate::logind;

/// The kinds of backlight, best first: "firmware control should be
/// preferred to platform control should be preferred to raw control", in
/// the kernel's `sysfs-class-backlight`.
const KINDS: [&str; 3] = ["firmware", "platform", "raw"];
/// The connectors of a built-in screen, by the start of their names.
const BUILT_IN: [&str; 3] = ["eDP", "LVDS", "DSI"];

/// A backlight under `sys/class/backlight`, by its name there, which
/// logind takes too.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Backlight {
    pub name: String,
    pub level: Level,
}

/// The backlight under `root` to set: of the best kind there is, and the
/// first by name of that kind.
pub(super) fn find(root: &Path) -> Option<Backlight> {
    let class = root.join("sys/class/backlight");
    let mut found: Vec<_> = (fs::read_dir(class).into_iter().flatten().flatten())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let kind = fs::read_to_string(entry.path().join("type")).unwrap_or_default();
            let rank = (KINDS.iter())
                .position(|k| *k == kind.trim())
                .unwrap_or(KINDS.len());
            Some((rank, name))
        })
        .collect();
    found.sort();
    let (_, name) = found.into_iter().next()?;
    let level = level(root, &name)?;
    Some(Backlight { name, level })
}

/// Backlight `name`'s level under `root`. `brightness` rather than
/// `actual_brightness`, as the kernel's documentation asks of userspace.
pub(super) fn level(root: &Path, name: &str) -> Option<Level> {
    let dir = root.join("sys/class/backlight").join(name);
    let number = |file: &str| -> Option<u32> {
        fs::read_to_string(dir.join(file)).ok()?.trim().parse().ok()
    };
    let most = number("max_brightness").filter(|&most| most > 0)?;
    let current = number("brightness")?.min(most);
    Some(Level {
        current,
        most,
        least: least(most),
    })
}

/// The built-in screen among the monitors `names`, which the backlight
/// goes with.
pub(super) fn built_in(names: &[String]) -> Option<&str> {
    (names.iter())
        .find(|name| BUILT_IN.iter().any(|b| name.starts_with(b)))
        .map(String::as_str)
}

/// The least a backlight whose most is `most` goes to, 1 % of it: on many
/// laptops 0 turns the backlight off and leaves the screen black, where a
/// DDC/CI monitor's 0 is only its dimmest.
fn least(most: u32) -> u32 {
    most.div_ceil(100).max(1)
}

/// logind, which sets the backlight, apart from the machine's in tests.
pub(super) trait Logind {
    /// Whether tonish's session answers, or why not.
    fn reach(&mut self) -> Result<(), String>;
    fn set(&mut self, backlight: &str, value: u32) -> Result<(), String>;
}

/// The system's logind, connected to at the first call and for one job
/// alone, so that no connection stays open at rest.
#[derive(Default)]
pub(super) struct SystemLogind {
    connection: Option<Connection>,
}

impl SystemLogind {
    fn session(&mut self) -> Result<zbus::blocking::Proxy<'static>, String> {
        if self.connection.is_none() {
            let c =
                Connection::system().map_err(|e| format!("cannot reach the system bus: {e}"))?;
            self.connection = Some(c);
        }
        let c = self.connection.as_ref().expect("connected just above");
        logind::session(c).map_err(|e| e.to_string())
    }
}

impl Logind for SystemLogind {
    fn reach(&mut self) -> Result<(), String> {
        self.session().map(|_| ())
    }

    fn set(&mut self, backlight: &str, value: u32) -> Result<(), String> {
        let session = self.session()?;
        (session.call_method("SetBrightness", &("backlight", backlight, value)))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::super::made_up::Machine;
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&n| n.to_owned()).collect()
    }

    /// As the kernel's documentation asks, whatever their names: a laptop
    /// with an ACPI and a GPU backlight sets the one that works.
    #[test]
    fn the_firmware_backlight_is_preferred_to_platform_and_raw() {
        let machine = Machine::new("kinds");
        machine.backlight("amdgpu_bl0", "raw", 100, 255);
        machine.backlight("asus_screenpad", "platform", 50, 100);
        machine.backlight("acpi_video0", "firmware", 7, 15);
        let found = |m: &Machine| find(m.root()).map(|b| b.name);
        assert_eq!(found(&machine).as_deref(), Some("acpi_video0"));
        let machine = Machine::new("platform");
        machine.backlight("amdgpu_bl0", "raw", 100, 255);
        machine.backlight("asus_screenpad", "platform", 50, 100);
        assert_eq!(found(&machine).as_deref(), Some("asus_screenpad"));
        assert_eq!(found(&Machine::new("none")), None);
    }

    /// Since neither sysfs nor the kernel ties a backlight to a connector:
    /// the one built-in screen, by its connector's kind.
    #[test]
    fn the_backlight_goes_with_the_built_in_monitor() {
        for built_in_screen in ["eDP-1", "LVDS-1", "DSI-1"] {
            let shell = names(&["DP-1", built_in_screen, "HDMI-A-1"]);
            assert_eq!(built_in(&shell), Some(built_in_screen));
        }
        assert_eq!(built_in(&names(&["DP-1", "HDMI-A-1"])), None);
    }

    /// On many laptops 0 turns the backlight off and leaves the screen
    /// black.
    #[test]
    fn a_backlight_goes_no_lower_than_one_percent() {
        let machine = Machine::new("least");
        for (name, most, least) in [("a", 1200, 12), ("b", 255, 3), ("c", 15, 1)] {
            machine.backlight(name, "raw", most / 2, most);
            let lit = level(machine.root(), name).unwrap();
            assert_eq!(lit.least, least, "{name}");
            assert_eq!(lit.at(0.0), least, "{name}");
        }
    }

    /// Of `brightness` and `max_brightness`, however the backlight counts;
    /// a `brightness` past the most counts as the most, and a most of 0 is
    /// no level.
    #[test]
    fn a_level_is_a_share_of_the_backlight_s_most() {
        let machine = Machine::new("share");
        machine.backlight("intel_backlight", "raw", 96000, 120000);
        let lit = level(machine.root(), "intel_backlight").unwrap();
        assert_eq!(lit.share(), 0.8);
        assert_eq!(lit.at(0.25), 30000);
        machine.backlight("past", "raw", 300, 255);
        assert_eq!(level(machine.root(), "past").unwrap().share(), 1.0);
        machine.backlight("unlit", "raw", 0, 0);
        assert_eq!(level(machine.root(), "unlit"), None);
    }
}
