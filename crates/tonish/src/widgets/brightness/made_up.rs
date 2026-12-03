//! A made-up machine for the tests, which must never read or set the
//! monitors of the machine they run on: its sysfs under a folder of its
//! own, monitors on made-up I²C buses that keep what they are sent, and a
//! made-up logind.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::Path;

use super::backlight::Logind;
use super::ddc::{self, Bus};
use super::reader::Level;
use crate::testing::Folder;

/// The PCI devices the buses hang from: a GPU, a display controller by its
/// class, and the chipset's SMBus, which holds the memory's SPD chips.
pub(super) const GPU: (&str, &str) = ("0000:01:00.0", "0x030000");
pub(super) const SMBUS: (&str, &str) = ("0000:00:1f.4", "0x0c0500");

/// A monitor as its bus carries it.
#[derive(Clone, Debug, Default)]
pub(super) struct Screen {
    pub edid: Option<[u8; 128]>,
    /// Its brightness, or none where it answers no DDC/CI.
    pub level: Option<Level>,
    /// Whether it answers that it has no brightness, as DDC/CI lets it.
    pub unsupported: bool,
    /// How many replies it garbles before it answers right.
    pub garbled: usize,
    /// Whether every write fails, as on a bus that fails under load.
    pub broken: bool,
}

/// Made-up buses by their numbers, each with its monitor.
#[derive(Default)]
pub(super) struct Buses {
    screens: RefCell<HashMap<u32, Screen>>,
    refused: bool,
    /// Every bus opened, by its number, in turn.
    pub opened: RefCell<Vec<u32>>,
    /// Every write, by its bus and its address.
    writes: RefCell<Vec<(u32, u16, Vec<u8>)>>,
}

impl Buses {
    pub fn with(screens: impl IntoIterator<Item = (u32, Screen)>) -> Self {
        Buses {
            screens: RefCell::new(screens.into_iter().collect()),
            ..Buses::default()
        }
    }

    /// Buses that refuse tonish, as without the access their files need.
    pub fn refusing() -> Self {
        Buses {
            refused: true,
            ..Buses::default()
        }
    }

    /// What tonish opens a bus with, by its number.
    pub fn open<'b>(&'b self) -> impl FnMut(u32) -> io::Result<OnBus<'b>> + 'b {
        move |n| {
            self.opened.borrow_mut().push(n);
            if self.refused {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(OnBus {
                buses: self,
                n,
                asked: 0,
            })
        }
    }

    /// The levels Set VCP brought bus `n`'s monitor, in turn.
    pub fn sets(&self, n: u32) -> Vec<u16> {
        (self.writes.borrow().iter())
            .filter(|(on, address, bytes)| *on == n && *address == ddc::DDC && bytes[2] == ddc::SET)
            .map(|(_, _, bytes)| u16::from_be_bytes([bytes[4], bytes[5]]))
            .collect()
    }

    /// How many requests went to bus `n`'s monitor.
    pub fn requests(&self, n: u32) -> usize {
        (self.writes.borrow().iter())
            .filter(|(on, address, _)| *on == n && *address == ddc::DDC)
            .count()
    }
}

/// A made-up bus, opened.
pub(super) struct OnBus<'b> {
    buses: &'b Buses,
    n: u32,
    /// The code Get VCP last asked for.
    asked: u8,
}

/// ENXIO, which an I²C adapter gives for an address that no device
/// answers at.
fn nothing() -> io::Error {
    io::Error::from_raw_os_error(6)
}

impl Bus for OnBus<'_> {
    fn write(&mut self, address: u16, bytes: &[u8]) -> io::Result<()> {
        let screens = self.buses.screens.borrow();
        let screen = screens.get(&self.n).ok_or_else(nothing)?;
        if screen.broken {
            return Err(io::Error::other("the bus failed"));
        }
        (self.buses.writes.borrow_mut()).push((self.n, address, bytes.to_vec()));
        if address == ddc::DDC && bytes[2] == ddc::GET {
            self.asked = bytes[3];
        }
        Ok(())
    }

    fn read(&mut self, address: u16, into: &mut [u8]) -> io::Result<()> {
        let mut screens = self.buses.screens.borrow_mut();
        let screen = screens.get_mut(&self.n).ok_or_else(nothing)?;
        match address {
            ddc::EDID => {
                let edid = screen.edid.ok_or_else(nothing)?;
                into.copy_from_slice(&edid[..into.len()]);
            }
            _ => {
                let level = screen.level.ok_or_else(nothing)?;
                let mut bytes = reply(self.asked, level, screen.unsupported);
                if screen.garbled > 0 {
                    screen.garbled -= 1;
                    bytes[10] ^= 0xff;
                }
                into.copy_from_slice(&bytes);
            }
        }
        Ok(())
    }
}

/// Get VCP's reply for `code` at `level`, or that the monitor has no such
/// code, as a monitor sends it.
pub(super) fn reply(code: u8, level: Level, unsupported: bool) -> [u8; 11] {
    let [most_high, most_low] = (level.most as u16).to_be_bytes();
    let [high, low] = (level.current as u16).to_be_bytes();
    let result = u8::from(unsupported);
    let mut bytes = [
        0x6e,
        0x88,
        ddc::GOT,
        result,
        code,
        0,
        most_high,
        most_low,
        high,
        low,
        0,
    ];
    bytes[10] = (bytes[..10].iter()).fold(0x50, |sum, b| sum ^ b);
    bytes
}

/// A level of 100, as most monitors count.
pub(super) fn percent(current: u32) -> Level {
    Level {
        current,
        most: 100,
        least: 0,
    }
}

/// The EDID's base block of monitor `model`, serial number `serial`: its
/// header, its serial, and its name in the last of its descriptors, after a
/// timing and a serial descriptor.
pub(super) fn edid(model: &str, serial: u32) -> [u8; 128] {
    let mut block = [0; 128];
    block[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    block[12..16].copy_from_slice(&serial.to_le_bytes());
    block[54] = 0x4d;
    block[72..77].copy_from_slice(&[0, 0, 0, 0xff, 0]);
    block[77..90].copy_from_slice(b"0123456789\n  ");
    block[90..95].copy_from_slice(&[0, 0, 0, 0xfc, 0]);
    let mut name = [b' '; 13];
    name[..model.len()].copy_from_slice(model.as_bytes());
    if model.len() < 13 {
        name[model.len()] = b'\n';
    }
    block[95..108].copy_from_slice(&name);
    block
}

/// A machine's sysfs, made up under a folder of its own, as the kernel
/// lays it out: each bus under the PCI device it hangs from, linked to
/// from `sys/class/i2c-dev`.
pub(super) struct Machine(Folder);

impl Machine {
    pub fn new(name: &str) -> Self {
        Machine(Folder::new(&format!("brightness-{name}")))
    }

    pub fn root(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let at = self.root().join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, bytes).unwrap();
    }

    fn link(&self, at: &str, to: &str) {
        let at = self.root().join(at);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        symlink(self.root().join(to), at).unwrap();
    }

    fn bus_dir((pci, _): (&str, &str), n: u32) -> String {
        format!("sys/devices/pci0000:00/{pci}/i2c-{n}")
    }

    /// Card 1's connector `name`, with a monitor of `edid` on it, or with
    /// none, and with its `ddc` link to bus `ddc`, as amdgpu and i915 make
    /// one.
    pub fn connector(&self, name: &str, edid: Option<&[u8; 128]>, ddc: Option<u32>) {
        let dir = format!("sys/class/drm/card1-{name}");
        let status = if edid.is_some() {
            "connected\n"
        } else {
            "disconnected\n"
        };
        self.write(&format!("{dir}/status"), status.as_bytes());
        self.write(&format!("{dir}/edid"), edid.map_or(&[][..], |e| &e[..]));
        if let Some(n) = ddc {
            self.link(&format!("{dir}/ddc"), &Self::bus_dir(GPU, n));
        }
    }

    /// Bus `n`, as i2c-dev makes it, on PCI device `pci`.
    pub fn bus(&self, pci: (&str, &str), n: u32) {
        self.write(
            &format!("sys/devices/pci0000:00/{}/class", pci.0),
            pci.1.as_bytes(),
        );
        let dev = format!("{}/i2c-dev/i2c-{n}", Self::bus_dir(pci, n));
        fs::create_dir_all(self.root().join(&dev)).unwrap();
        self.link(&format!("sys/class/i2c-dev/i2c-{n}"), &dev);
    }

    /// Backlight `name` of `kind`, at `current` of `most`.
    pub fn backlight(&self, name: &str, kind: &str, current: u32, most: u32) {
        let dir = format!("sys/class/backlight/{name}");
        self.write(&format!("{dir}/type"), format!("{kind}\n").as_bytes());
        self.write(
            &format!("{dir}/brightness"),
            format!("{current}\n").as_bytes(),
        );
        self.write(
            &format!("{dir}/max_brightness"),
            format!("{most}\n").as_bytes(),
        );
    }
}

/// logind, made up: reached or not, and keeping what it was asked to set.
#[derive(Default)]
pub(super) struct MadeUpLogind {
    pub gone: bool,
    pub sets: Vec<(String, u32)>,
}

impl Logind for MadeUpLogind {
    fn reach(&mut self) -> Result<(), String> {
        if self.gone {
            return Err("org.freedesktop.login1 was not provided by any .service files".into());
        }
        Ok(())
    }

    fn set(&mut self, backlight: &str, value: u32) -> Result<(), String> {
        self.reach()?;
        self.sets.push((backlight.to_owned(), value));
        Ok(())
    }
}
