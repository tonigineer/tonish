//! Which I²C bus each connected monitor is on, from the files under a
//! root, `/` but in tests. A connector's `ddc` link names its bus where
//! the driver makes one, as amdgpu and i915 do; NVIDIA's makes none, and
//! there the EDID read on each display bus tells which connector it is.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use super::ddc::{self, Bus};
use super::reader::Why;

/// A connector sysfs has, with a monitor on it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Connector {
    /// As Wayland names it, which is sysfs's name after the card's:
    /// `DP-1` for `card1-DP-1`.
    pub name: String,
    pub edid: Vec<u8>,
    /// The bus its `ddc` link names.
    pub ddc: Option<u32>,
}

/// The connectors under `root` with a monitor on them.
pub(super) fn connectors(root: &Path) -> Vec<Connector> {
    let class = root.join("sys/class/drm");
    let mut found: Vec<_> = (fs::read_dir(class).into_iter().flatten().flatten())
        .filter_map(|entry| {
            let file = entry.file_name();
            let (_, name) = file.to_str()?.split_once('-')?;
            let dir = entry.path();
            let status = fs::read_to_string(dir.join("status")).ok()?;
            if status.trim() != "connected" {
                return None;
            }
            let ddc = (fs::read_link(dir.join("ddc")).ok())
                .and_then(|to| bus_number(to.file_name()?.to_str()?));
            Some(Connector {
                name: name.to_owned(),
                edid: fs::read(dir.join("edid")).unwrap_or_default(),
                ddc,
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// N of `i2c-N`.
fn bus_number(name: &str) -> Option<u32> {
    name.strip_prefix("i2c-")?.parse().ok()
}

/// The buses i2c-dev makes under `root` whose nearest PCI device is a
/// display controller, PCI class `0x03`, in order; `None` without
/// i2c-dev. Every other bus is left alone: an SMBus holds the memory's SPD
/// chips at the EDID's address, and ddcutil's udev rule gives access to
/// the same buses alone.
pub(super) fn display_buses(root: &Path) -> Option<Vec<u32>> {
    let class = root.join("sys/class/i2c-dev");
    let entries = fs::read_dir(&class).ok()?;
    // The links resolve to the root's own path, which may itself go
    // through a link.
    let root = &fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
    let mut buses: Vec<_> = (entries.flatten())
        .filter_map(|entry| {
            let n = bus_number(entry.file_name().to_str()?)?;
            let dir = fs::canonicalize(entry.path()).ok()?;
            let pci = (dir.ancestors())
                .take_while(|d| d.starts_with(root) && *d != root)
                .find_map(|d| fs::read_to_string(d.join("class")).ok())?;
            pci.trim().starts_with("0x03").then_some(n)
        })
        .collect();
    buses.sort_unstable();
    Some(buses)
}

/// The bus each of `connectors` is on, by its name, or why it is on none,
/// with `open` opening a bus by its number. A bus goes to one connector
/// only, so that two monitors whose EDIDs are alike take one each.
pub(super) fn buses<B: Bus>(
    root: &Path,
    connectors: &[Connector],
    mut open: impl FnMut(u32) -> io::Result<B>,
) -> HashMap<String, Result<u32, Why>> {
    let mut found = HashMap::new();
    if connectors.is_empty() {
        return found;
    }
    // Without i2c-dev, a bus that a `ddc` link names has no file to open.
    let Some(display) = display_buses(root) else {
        for c in connectors {
            found.insert(c.name.clone(), Err(Why::NoI2cDev));
        }
        return found;
    };
    let mut taken = Vec::new();
    for c in connectors {
        if let Some(n) = c.ddc {
            found.insert(c.name.clone(), Ok(n));
            taken.push(n);
        }
    }
    let mut left: Vec<_> = (connectors.iter()).filter(|c| c.ddc.is_none()).collect();
    for n in display.into_iter().filter(|n| !taken.contains(n)) {
        if left.is_empty() {
            break;
        }
        let edid = match open(n) {
            Ok(mut bus) => ddc::edid(&mut bus),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                for c in left {
                    found.insert(c.name.clone(), Err(Why::NoAccess));
                }
                return found;
            }
            Err(e) => Err(e),
        };
        // A bus with nothing at the EDID's address goes to no monitor.
        let Ok(edid) = edid else {
            continue;
        };
        if let Some(k) = left
            .iter()
            .position(|c| c.edid.get(..128) == Some(&edid[..]))
        {
            found.insert(left.remove(k).name.clone(), Ok(n));
        }
    }
    for c in left {
        found.insert(c.name.clone(), Err(Why::NoDdc));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::made_up::{self, Buses, GPU, Machine, SMBUS, Screen};
    use super::*;

    fn screen(edid: [u8; 128]) -> Screen {
        Screen {
            edid: Some(edid),
            ..Screen::default()
        }
    }

    /// Without a bus opened, as amdgpu's and i915's connectors have one.
    #[test]
    fn a_connector_s_ddc_link_names_its_bus() {
        let machine = Machine::new("ddc-link");
        let edid = made_up::edid("PG27UQR", 1);
        machine.connector("DP-1", Some(&edid), Some(4));
        machine.bus(GPU, 4);
        let found = connectors(machine.root());
        assert_eq!(found[0].ddc, Some(4));
        let screens = Buses::with([(4, screen(edid))]);
        let on = buses(machine.root(), &found, screens.open());
        assert_eq!(on, HashMap::from([("DP-1".to_owned(), Ok(4))]));
        assert!(screens.opened.borrow().is_empty());
    }

    /// As NVIDIA's connectors have no link: each monitor on the bus that
    /// carries its EDID, a bus with nothing at the EDID's address going to
    /// none, and two monitors alike but for their serials told apart.
    #[test]
    fn without_a_link_the_bus_is_found_by_its_edid() {
        let machine = Machine::new("by-edid");
        let (one, three) = (made_up::edid("PG27UQR", 1), made_up::edid("PG27UQR", 2));
        machine.connector("DP-1", Some(&one), None);
        machine.connector("DP-3", Some(&three), None);
        for n in [7, 8, 10] {
            machine.bus(GPU, n);
        }
        let screens = Buses::with([
            (7, screen(three)),
            (8, Screen::default()),
            (10, screen(one)),
        ]);
        let on = buses(machine.root(), &connectors(machine.root()), screens.open());
        let want = [("DP-1".to_owned(), Ok(10)), ("DP-3".to_owned(), Ok(7))];
        assert_eq!(on, HashMap::from(want));
    }

    /// An SMBus holds the memory's SPD chips at the EDID's address, which
    /// a read could upset; here one even carries the monitor's EDID.
    #[test]
    fn only_buses_on_a_display_controller_are_read() {
        let machine = Machine::new("smbus");
        let edid = made_up::edid("PG27UQR", 1);
        machine.connector("DP-1", Some(&edid), None);
        machine.bus(SMBUS, 3);
        machine.bus(GPU, 7);
        let screens = Buses::with([(3, screen(edid)), (7, Screen::default())]);
        let on = buses(machine.root(), &connectors(machine.root()), screens.open());
        assert_eq!(on, HashMap::from([("DP-1".to_owned(), Err(Why::NoDdc))]));
        assert_eq!(*screens.opened.borrow(), [7]);
        assert_eq!(display_buses(machine.root()), Some(vec![7]));
    }

    #[test]
    fn a_disconnected_connector_is_left_out() {
        let machine = Machine::new("disconnected");
        let edid = made_up::edid("PG27UQR", 1);
        machine.connector("DP-1", Some(&edid), None);
        machine.connector("DP-2", None, None);
        machine.connector("HDMI-A-1", Some(&edid), None);
        let names: Vec<_> = (connectors(machine.root()).into_iter())
            .map(|c| c.name)
            .collect();
        assert_eq!(names, ["DP-1", "HDMI-A-1"]);
    }
}
