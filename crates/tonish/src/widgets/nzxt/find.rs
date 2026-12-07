//! The NZXT devices under a root, `/` but in tests, by the ids each hidraw
//! node's HID device gives in its `uevent`: the node itself, and for a
//! Kraken, the hwmon the kernel's `nzxt-kraken3` makes for it and the USB
//! node its screen's pictures go through.

use std::fs;
use std::path::{Path, PathBuf};

use super::models::{self, Model};

/// A device found.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub model: Model,
    /// `/dev/hidrawN`, under the root.
    pub node: PathBuf,
    /// The hwmon folder under the root, where the kernel's driver is bound.
    pub hwmon: Option<PathBuf>,
    /// `/dev/bus/usb/BBB/DDD`, under the root, for a Kraken's pictures.
    pub usb: Option<PathBuf>,
}

/// Every NZXT device tonish knows under `root`, in the order of their
/// nodes' names.
pub(crate) fn devices(root: &Path) -> Vec<Found> {
    let class = root.join("sys/class/hidraw");
    let mut found: Vec<_> = (fs::read_dir(class).into_iter().flatten().flatten())
        .filter_map(|entry| {
            let device = entry.path().join("device");
            let uevent = fs::read_to_string(device.join("uevent")).ok()?;
            let (vendor, product) = ids(&uevent)?;
            let model = models::model(vendor, product)?;
            let kraken = matches!(model.kind, models::Kind::Kraken(_));
            Some(Found {
                model,
                node: root.join("dev").join(entry.file_name()),
                hwmon: kraken.then(|| hwmon(&device)).flatten(),
                usb: kraken.then(|| usb(root, &device)).flatten(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.node.cmp(&b.node));
    found
}

/// The vendor and product ids of `HID_ID=0003:00001E71:0000300C`.
fn ids(uevent: &str) -> Option<(u16, u16)> {
    let id = uevent.lines().find_map(|l| l.strip_prefix("HID_ID="))?;
    let mut parts = id.split(':').skip(1);
    let hex = |p: Option<&str>| u32::from_str_radix(p?, 16).ok()?.try_into().ok();
    Some((hex(parts.next())?, hex(parts.next())?))
}

/// The hwmon `nzxt-kraken3` makes under the HID device `device`, whose
/// `name` is the model's, such as `kraken2023elite`.
fn hwmon(device: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(device.join("hwmon")).ok()?;
    entries
        .flatten()
        .map(|e| e.path())
        .find(|p| p.join("temp1_input").exists())
}

/// The USB node of the device the HID interface `device` belongs to: the
/// nearest folder up from it with a bus and a device number.
fn usb(root: &Path, device: &Path) -> Option<PathBuf> {
    let dir = fs::canonicalize(device).ok()?;
    // The links resolve to the root's own path, which may itself go
    // through a link.
    let root_dir = fs::canonicalize(root).unwrap_or_else(|_| root.to_owned());
    let number = |d: &Path, name| -> Option<u32> {
        fs::read_to_string(d.join(name)).ok()?.trim().parse().ok()
    };
    let (bus, dev) = (dir.ancestors())
        .take_while(|d| d.starts_with(&root_dir) && *d != root_dir)
        .find_map(|d| Some((number(d, "busnum")?, number(d, "devnum")?)))?;
    Some(root.join(format!("dev/bus/usb/{bus:03}/{dev:03}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::nzxt::made_up::{Machine, STATUS};

    #[test]
    fn a_kraken_is_found_with_its_hwmon_and_usb_node() {
        let m = Machine::new("nzxt-find-kraken");
        m.kraken(9, 0x300c, Some(STATUS));
        let found = devices(m.root());
        assert_eq!(found.len(), 1, "{found:?}");
        let kraken = &found[0];
        assert_eq!(kraken.model.name, "Kraken 2023 Elite");
        assert_eq!(kraken.node, m.root().join("dev/hidraw9"));
        let hwmon = kraken.hwmon.as_ref().expect("its hwmon");
        assert!(hwmon.ends_with("hwmon/hwmon4"), "{}", hwmon.display());
        assert_eq!(kraken.usb, Some(m.root().join("dev/bus/usb/001/014")));
    }

    /// Without the kernel's driver bound, it has no hwmon.
    #[test]
    fn a_kraken_without_its_driver_is_found_without_a_hwmon() {
        let m = Machine::new("nzxt-find-unbound");
        m.kraken(4, 0x3008, None);
        let found = devices(m.root());
        assert_eq!(found[0].model.name, "Kraken Z");
        assert_eq!(found[0].hwmon, None);
        assert!(found[0].usb.is_some());
    }

    /// Both of its product ids, neither with a hwmon nor a USB node, in the
    /// order of their nodes.
    #[test]
    fn the_rgb_controller_is_found_by_its_product_id() {
        let m = Machine::new("nzxt-find-rgb");
        m.rgb(12, 0x2012);
        m.rgb(10, 0x2021);
        let found = devices(m.root());
        let nodes: Vec<_> = found.iter().map(|f| f.node.clone()).collect();
        assert_eq!(nodes, [m.node(10), m.node(12)]);
        for f in &found {
            assert_eq!(f.model.kind, models::Kind::Rgb);
            assert_eq!((&f.hwmon, &f.usb), (&None, &None));
        }
    }

    /// A mouse, and an NZXT device tonish doesn't know, such as a Kraken X.
    #[test]
    fn other_vendors_hid_devices_are_left_alone() {
        let m = Machine::new("nzxt-find-others");
        m.other(0, 0x046d, 0xc52b);
        m.other(1, models::VENDOR, 0x2007);
        m.other(2, 0x1e70, 0x300c);
        assert_eq!(devices(m.root()), []);
        m.kraken(3, 0x3014, None);
        assert_eq!(devices(m.root()).len(), 1);
        assert_eq!(devices(&m.root().join("nowhere")), []);
    }

    #[test]
    fn the_ids_are_read_from_the_hid_id() {
        assert_eq!(
            ids("HID_ID=0003:00001E71:0000300C\n"),
            Some((0x1e71, 0x300c))
        );
        assert_eq!(
            ids("DRIVER=hid-generic\nHID_ID=0003:0000046D:0000C52B"),
            Some((0x046d, 0xc52b))
        );
        assert_eq!(ids("DRIVER=hid-generic\n"), None);
        assert_eq!(ids("HID_ID=0003:XYZ:0000300C"), None);
    }
}
