//! A made-up machine for the tests, which must never touch the NZXT devices
//! of the machine they run on: its sysfs and its device nodes under a
//! folder of its own, with Krakens and RGB Controllers that answer reports
//! as liquidctl 1.16.0 reads the real ones' answers, and keep what they are
//! sent.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use super::hid::{self, Hid, Report};
use super::kraken::{Speed, Status};
use super::models::VENDOR;
use super::reader::Nodes;
use super::screen::Bulk;
use crate::testing::Folder;

/// A Kraken's status as the tests read it: 31.5 °C, the pump at 2000 rpm
/// and 60 %, the fan at 900 rpm and 40 %.
pub(super) const STATUS: Status = Status {
    liquid: 31.5,
    pump: Speed {
        rpm: 2000,
        duty: 60.0,
    },
    fan: Speed {
        rpm: 900,
        duty: 40.0,
    },
};

/// [`STATUS`] with the liquid at `liquid` °C.
pub(crate) fn status_at(liquid: f32) -> Status {
    Status { liquid, ..STATUS }
}

/// What a made-up device answers as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Kraken,
    Rgb,
    /// Another vendor's, which answers nothing.
    Other,
}

/// A device on a hidraw node, as its reports have it.
#[derive(Debug)]
pub(super) struct Device {
    kind: Kind,
    /// Every report written to it, in turn.
    pub written: Vec<Report>,
    /// What it has to send, in turn.
    unread: VecDeque<Report>,
    /// How many status reports it sends before each answer, as a Kraken
    /// does twice a second while the kernel's driver asks it to.
    pub chatter: usize,
    /// Whether it answers nothing, and sends its status alone.
    pub mute: bool,
    /// How many reads it was asked for.
    pub reads: usize,
    pub status: Status,
    /// The screen's brightness in per cent, and its quarter turns.
    pub screen: (u8, u8),
    pub firmware: [u8; 3],
    /// Each bucket's start and size in KiB, none for an empty one.
    pub buckets: [Option<(u16, u16)>; 16],
    /// Whether it refuses every switch of what the screen shows.
    pub refusing: bool,
}

impl Device {
    fn new(kind: Kind) -> Self {
        Device {
            kind,
            written: Vec::new(),
            unread: VecDeque::new(),
            chatter: 0,
            mute: false,
            reads: 0,
            status: STATUS,
            screen: (100, 0),
            firmware: [2, 0, 1],
            buckets: [None; 16],
            refusing: false,
        }
    }

    /// A Kraken with its screen at full and upright, its memory empty.
    pub fn kraken() -> Self {
        Self::new(Kind::Kraken)
    }

    pub fn rgb() -> Self {
        Self::new(Kind::Rgb)
    }

    /// The reports written to it that start with `prefix`.
    pub fn sent(&self, prefix: &[u8]) -> Vec<Report> {
        (self.written.iter())
            .filter(|r| r.starts_with(prefix))
            .copied()
            .collect()
    }

    /// The first two bytes of every report written to it, in turn.
    pub fn requests(&self) -> Vec<[u8; 2]> {
        self.written.iter().map(|r| [r[0], r[1]]).collect()
    }

    /// Its status report, `0x75 0x01`.
    fn status_report(&self) -> Report {
        let s = self.status;
        let mut r = hid::report(&[0x75, 0x01]);
        r[15] = s.liquid as u8;
        r[16] = ((s.liquid.fract() * 10.0).round()) as u8;
        r[17..19].copy_from_slice(&(s.pump.rpm as u16).to_le_bytes());
        r[19] = s.pump.duty as u8;
        r[23..25].copy_from_slice(&(s.fan.rpm as u16).to_le_bytes());
        r[25] = s.fan.duty as u8;
        r
    }

    /// What it answers `r` with, where it answers.
    fn answer(&mut self, r: &Report) -> Option<Report> {
        // An answer's number is one past its request's.
        let reply = |request: &[u8]| hid::report(&[request[0] + 1, request[1]]);
        let done = |request: &[u8]| {
            let mut a = reply(request);
            a[14] = 0x01;
            a
        };
        match (self.kind, [r[0], r[1]]) {
            (Kind::Kraken, [0x74, 0x01]) => Some(self.status_report()),
            (Kind::Kraken, [0x30, 0x01]) => {
                let mut a = reply(&[0x30, 0x01]);
                (a[0x18], a[0x1a]) = self.screen;
                Some(a)
            }
            (Kind::Kraken, [0x30, 0x02]) => {
                self.screen = (r[3], r[7]);
                None
            }
            (Kind::Kraken | Kind::Rgb, [0x10, 0x01]) => {
                let mut a = reply(&[0x10, 0x01]);
                a[0x11..0x14].copy_from_slice(&self.firmware);
                Some(a)
            }
            (Kind::Rgb, [0x20, 0x03]) => Some(reply(&[0x20, 0x03])),
            (Kind::Kraken, [0x36, _]) => Some(reply(&r[..2])),
            (Kind::Kraken, [0x38, 0x01]) if self.refusing => Some(reply(&[0x38, 0x01])),
            (Kind::Kraken, [0x38, 0x01]) => Some(done(&[0x38, 0x01])),
            (Kind::Kraken, [0x30, 0x04]) => {
                let mut a = reply(&[0x30, 0x04]);
                if let Some((start, kib)) = self.buckets[usize::from(r[2])] {
                    a[15] = r[2] + 1;
                    a[17..19].copy_from_slice(&start.to_le_bytes());
                    a[19..21].copy_from_slice(&kib.to_le_bytes());
                }
                Some(a)
            }
            (Kind::Kraken, [0x32, 0x02]) => {
                self.buckets[usize::from(r[2])] = None;
                Some(done(&[0x32, 0x02]))
            }
            (Kind::Kraken, [0x32, 0x01]) => {
                let start = u16::from_le_bytes([r[4], r[5]]);
                let kib = u16::from_le_bytes([r[6], r[7]]);
                self.buckets[usize::from(r[2])] = Some((start, kib));
                Some(done(&[0x32, 0x01]))
            }
            _ => None,
        }
    }
}

impl Hid for Device {
    fn write(&mut self, report: &Report) -> io::Result<()> {
        self.written.push(*report);
        if self.mute {
            return Ok(());
        }
        if let Some(answer) = self.answer(report) {
            for _ in 0..self.chatter {
                let status = self.status_report();
                self.unread.push_back(status);
            }
            self.unread.push_back(answer);
        }
        Ok(())
    }

    fn read(&mut self, _wait: Duration) -> io::Result<Option<Report>> {
        self.reads += 1;
        if self.mute {
            return Ok(Some(self.status_report()));
        }
        Ok(self.unread.pop_front())
    }
}

/// Every bulk transfer, by the USB node it went to, shared by the machine
/// and the nodes it opens.
type Transfers = Rc<RefCell<Vec<(PathBuf, Vec<u8>)>>>;

/// A made-up machine, its sysfs and `/dev` under a folder of its own.
pub(super) struct Machine {
    folder: Folder,
    devices: RefCell<HashMap<PathBuf, Rc<RefCell<Device>>>>,
    /// Whether the nodes refuse tonish, as without the access their files
    /// need.
    pub refusing: Cell<bool>,
    pub bulk: Transfers,
}

impl Machine {
    pub fn new(name: &str) -> Self {
        Machine {
            folder: Folder::new(name),
            devices: RefCell::new(HashMap::new()),
            refusing: Cell::new(false),
            bulk: Rc::default(),
        }
    }

    pub fn root(&self) -> &Path {
        self.folder.path()
    }

    /// `/dev/hidrawN` under the root.
    pub fn node(&self, n: u32) -> PathBuf {
        self.root().join(format!("dev/hidraw{n}"))
    }

    /// The HID device of hidraw `n`, in its USB device `1-n` on bus 1 as
    /// device `n + 5`, with `uevent` naming `vendor` and `product`.
    fn hid_device(&self, n: u32, (vendor, product): (u16, u16)) -> PathBuf {
        let usb = self
            .root()
            .join(format!("sys/devices/pci0000:00/usb1/1-{n}"));
        fs::create_dir_all(&usb).unwrap();
        fs::write(usb.join("busnum"), "1\n").unwrap();
        fs::write(usb.join("devnum"), format!("{}\n", n + 5)).unwrap();
        let device = usb.join(format!("1-{n}:1.1/0003:{vendor:04X}:{product:04X}.0005"));
        fs::create_dir_all(&device).unwrap();
        let uevent =
            format!("DRIVER=hid-generic\nHID_ID=0003:0000{vendor:04X}:0000{product:04X}\n");
        fs::write(device.join("uevent"), uevent).unwrap();
        let class = self.root().join(format!("sys/class/hidraw/hidraw{n}"));
        fs::create_dir_all(&class).unwrap();
        symlink(&device, class.join("device")).unwrap();
        fs::create_dir_all(self.root().join("dev")).unwrap();
        fs::write(self.node(n), "").unwrap();
        device
    }

    fn plug(&self, n: u32, ids: (u16, u16), device: Device) -> Rc<RefCell<Device>> {
        self.hid_device(n, ids);
        let device = Rc::new(RefCell::new(device));
        self.devices
            .borrow_mut()
            .insert(self.node(n), device.clone());
        device
    }

    /// A Kraken of product `product` on hidraw `n`, with the kernel's
    /// driver bound to read `status` from its hwmon, where it gives one.
    pub fn kraken(&self, n: u32, product: u16, status: Option<Status>) -> Rc<RefCell<Device>> {
        let device = self.plug(n, (VENDOR, product), Device::kraken());
        if let Some(status) = status {
            self.hwmon(n, status);
        }
        device
    }

    pub fn rgb(&self, n: u32, product: u16) -> Rc<RefCell<Device>> {
        self.plug(n, (VENDOR, product), Device::rgb())
    }

    /// Another HID device, such as a mouse.
    pub fn other(&self, n: u32, vendor: u16, product: u16) {
        self.plug(n, (vendor, product), Device::new(Kind::Other));
    }

    /// The hwmon `nzxt-kraken3` makes for the Kraken on hidraw `n`, reading
    /// `status`, its duties out of 255.
    pub fn hwmon(&self, n: u32, status: Status) {
        let class = self
            .root()
            .join(format!("sys/class/hidraw/hidraw{n}/device"));
        let dir = fs::canonicalize(class).unwrap().join("hwmon/hwmon4");
        fs::create_dir_all(&dir).unwrap();
        let pwm = |duty: f32| format!("{}\n", (duty * 255.0 / 100.0).round());
        for (name, text) in [
            ("name", "kraken2023elite\n".to_owned()),
            (
                "temp1_input",
                format!("{}\n", (status.liquid * 1000.0) as u32),
            ),
            ("fan1_input", format!("{}\n", status.pump.rpm)),
            ("fan2_input", format!("{}\n", status.fan.rpm)),
            ("pwm1", pwm(status.pump.duty)),
            ("pwm2", pwm(status.fan.duty)),
        ] {
            fs::write(dir.join(name), text).unwrap();
        }
    }

    /// Hidraw `n`'s device unplugged, its node and its sysfs gone.
    pub fn unplug(&self, n: u32) {
        self.devices.borrow_mut().remove(&self.node(n));
        let _ = fs::remove_file(self.node(n));
        let class = self.root().join(format!("sys/class/hidraw/hidraw{n}"));
        fs::remove_dir_all(class).unwrap();
        let usb = self
            .root()
            .join(format!("sys/devices/pci0000:00/usb1/1-{n}"));
        fs::remove_dir_all(usb).unwrap();
    }

    /// The CPU's temperature, in °C, as AMD's k10temp gives it.
    pub fn cpu(&self, t: f32) {
        let dir = self.root().join("sys/class/hwmon/hwmon2");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("name"), "k10temp\n").unwrap();
        fs::write(
            dir.join("temp1_input"),
            format!("{}\n", (t * 1000.0) as u32),
        )
        .unwrap();
    }
}

/// A device's node, open.
pub(super) struct Opened(Rc<RefCell<Device>>);

impl Hid for Opened {
    fn write(&mut self, report: &Report) -> io::Result<()> {
        self.0.borrow_mut().write(report)
    }

    fn read(&mut self, wait: Duration) -> io::Result<Option<Report>> {
        self.0.borrow_mut().read(wait)
    }
}

/// A Kraken's USB node, which keeps every transfer.
pub(super) struct ToUsb {
    node: PathBuf,
    sent: Transfers,
}

impl Bulk for ToUsb {
    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        self.sent
            .borrow_mut()
            .push((self.node.clone(), data.to_vec()));
        Ok(())
    }
}

impl Nodes for &Machine {
    type Hid = Opened;
    type Bulk = ToUsb;

    fn hid(&self, node: &Path) -> io::Result<Opened> {
        if self.refusing.get() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let device = self.devices.borrow().get(node).cloned();
        device
            .map(Opened)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn bulk(&self, node: &Path) -> io::Result<ToUsb> {
        if self.refusing.get() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(ToUsb {
            node: node.to_owned(),
            sent: self.bulk.clone(),
        })
    }
}
