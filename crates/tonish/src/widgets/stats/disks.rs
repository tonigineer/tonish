//! The disks' figures as the kernel keeps them in `/proc` and `/sys`, read
//! from their text and from the files under a root, `/` but in tests, so
//! that the readings are tested without this machine's disks.
//!
//! Only the filesystems on drives count. A mount whose device leads to no
//! drive is left out before anything asks for its space, so that no network
//! filesystem is ever asked: `statvfs` on one whose server is gone would
//! hold the thread, and the system's and the GPU's figures with it.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tracing::debug;

/// The bytes in a sector as `/proc/diskstats` and `/sys/block/*/size` count
/// them, whatever the drive's own sectors are.
pub(super) const SECTOR: u64 = 512;
/// A limit at or above this, in °C, is none: NVMe gives 65261.85 °C for a
/// drive that sets none.
const NO_LIMIT: f32 = 150.0;
/// How far down from a mapped or mirrored device the drives under it are
/// followed, far past any real stack, so that a loop in a broken tree ends.
const DEEPEST: usize = 8;

/// A mount, as a line of `/proc/self/mountinfo` has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mount {
    pub point: String,
    /// The folder of its filesystem that it shows, field 4: `/` but for a
    /// bind mount or a btrfs subvolume, as `/@home`.
    pub root: String,
    /// Its device's major:minor, field 3.
    pub device: String,
    pub kind: String,
    pub source: String,
}

fn mountinfo(root: &Path) -> String {
    let text = fs::read(root.join("proc/self/mountinfo")).unwrap_or_default();
    String::from_utf8_lossy(&text).into_owned()
}

/// The mounts in `mountinfo`, with the kernel's octal escapes undone, as
/// `\040` for a space.
pub(super) fn mounts(mountinfo: &str) -> Vec<Mount> {
    (mountinfo.lines())
        .filter_map(|line| {
            let mut fields = line.split(' ');
            let device = fields.nth(2)?;
            let root = fields.next()?;
            let point = fields.next()?;
            // The optional fields run up to a lone hyphen.
            let mut rest = fields.skip_while(|f| *f != "-").skip(1);
            let kind = rest.next()?;
            let source = rest.next()?;
            Some(Mount {
                point: unescape(point),
                root: unescape(root),
                device: device.to_owned(),
                kind: unescape(kind),
                source: unescape(source),
            })
        })
        .collect()
}

/// `field` with each `\` and three octal digits as the byte they stand
/// for, as `fs/proc_namespace.c` writes a space, a tab, a newline and a
/// backslash.
fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let octal = (bytes.get(i + 1..i + 4))
            .filter(|d| bytes[i] == b'\\' && d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match octal {
            Some(digits) => {
                out.push((digits.iter()).fold(0u8, |v, c| v.wrapping_mul(8) + (c - b'0')));
                i += 4;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A filesystem on a drive: where it is mounted, and the drive, by its
/// kernel name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OnDrive {
    pub point: String,
    pub drive: String,
    /// Where its partition starts on the drive, in sectors; none for one on
    /// no partition, as on a device mapper's.
    pub start: Option<u64>,
}

/// The mounts of filesystems on `drives`, under `root`: those whose block
/// device leads to one, each device once, by its shortest mount point, so
/// that a bind mount or a second subvolume doesn't show it twice. In the
/// order they lie on their drives, as a partition table lists them, those
/// on no partition after, by mount point.
pub(super) fn on_drives(root: &Path, mounts: &[Mount], drives: &[String]) -> Vec<OnDrive> {
    let mut found: Vec<(String, OnDrive)> = Vec::new();
    for m in mounts {
        let Some((device, drive)) = under(root, m).filter(|(_, d)| drives.contains(d)) else {
            continue;
        };
        match found.iter_mut().find(|(d, _)| *d == device) {
            Some((_, kept)) if m.point.len() < kept.point.len() => kept.point.clone_from(&m.point),
            Some(_) => {}
            None => {
                let start = start_of(root, &device);
                let point = m.point.clone();
                found.push((
                    device,
                    OnDrive {
                        point,
                        drive,
                        start,
                    },
                ));
            }
        }
    }
    let mut out: Vec<OnDrive> = found.into_iter().map(|(_, f)| f).collect();
    out.sort_by(|a, b| {
        let at = |f: &OnDrive| f.start.unwrap_or(u64::MAX);
        at(a).cmp(&at(b)).then_with(|| a.point.cmp(&b.point))
    });
    out
}

/// The files of a drive, as the mounts lay them out.
#[derive(Debug, Default)]
pub(super) struct Tree {
    /// The drive's mount points that lie under no other of them, which lead
    /// to all its files.
    pub tops: Vec<PathBuf>,
    /// The names of the mount points that are not to be entered, by the
    /// folder each is in: every other filesystem's, and a second mount of
    /// the drive's that shows what another shows already. They are never to
    /// be touched, not even by `stat`, which would mount an automount, and
    /// hang on a network filesystem whose server is gone.
    pub others: HashMap<PathBuf, HashSet<OsString>>,
}

/// The files of `drive`, under `root`.
pub(super) fn tree(root: &Path, drive: &str) -> Tree {
    let mounts = mounts(&mountinfo(root));
    // Of two mounts on one point, the later covers the earlier.
    let points: HashMap<&Path, &Mount> =
        (mounts.iter().map(|m| (Path::new(&m.point), m))).collect();
    let devices: HashMap<&Path, String> = (points.iter())
        .filter_map(|(&p, m)| {
            let (device, on) = under(root, m)?;
            (on == drive).then_some((p, device))
        })
        .collect();
    let own: HashSet<&Path> = (devices.iter())
        .filter(|&(&p, device)| {
            let shown_by = |(&q, other): (&&Path, &String)| {
                q != p && other == device && shows(points[q], points[p])
            };
            !devices.iter().any(shown_by)
        })
        .map(|(&p, _)| p)
        .collect();
    let mut tops: Vec<PathBuf> = (own.iter())
        .filter(|p| {
            let above = p.ancestors().skip(1).find(|a| points.contains_key(a));
            !above.is_some_and(|a| own.contains(a))
        })
        .map(|p| p.to_path_buf())
        .collect();
    tops.sort();
    let mut others: HashMap<PathBuf, HashSet<OsString>> = HashMap::new();
    for p in points.keys().filter(|p| !own.contains(*p)) {
        if let (Some(dir), Some(name)) = (p.parent(), p.file_name()) {
            (others.entry(dir.to_owned()).or_default()).insert(name.to_owned());
        }
    }
    Tree { tops, others }
}

/// Whether `a`, a mount of the same filesystem as `m`, shows `m`'s files
/// already, so that `m`'s are not to be counted again: its root holds `m`'s,
/// as for a bind mount, by the shorter mount point where both are one. Not
/// where `m` lies over the very folder it shows, as a folder bound onto
/// itself does: what it hides there is what it shows. Two btrfs subvolumes
/// side by side, as `/@` at `/` and `/@home` at `/home`, show none of each
/// other's.
fn shows(a: &Mount, m: &Mount) -> bool {
    let (a_root, m_root) = (Path::new(&a.root), Path::new(&m.root));
    if !m_root.starts_with(a_root) {
        return false;
    }
    if a_root == m_root {
        return (a.point.len(), &a.point) < (m.point.len(), &m.point);
    }
    let point = Path::new(&m.point).strip_prefix(&a.point);
    point.ok() != m_root.strip_prefix(a_root).ok()
}

/// The block device `m` is on, and the one under that, as [`drive_of`] has
/// it.
///
/// None for FUSE's, those on a block device too, as ntfs-3g's: what is asked
/// of them is asked of a program, and one that hangs would hold the thread.
fn under(root: &Path, m: &Mount) -> Option<(String, String)> {
    if m.kind.starts_with("fuse") {
        return None;
    }
    let device = device_of(root, m)?;
    let drive = drive_of(root, &device)?;
    Some((device, drive))
}

/// Where partition `device` starts on its drive, under `root`, in sectors;
/// none for a device that is no partition.
fn start_of(root: &Path, device: &str) -> Option<u64> {
    let dir = root.join("sys/class/block").join(device);
    if !dir.join("partition").exists() {
        return None;
    }
    fs::read_to_string(dir.join("start"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The block device `m` is on, by its name under `/sys/class/block`.
///
/// Its source first, where that names a device under `/dev`, through any
/// link there, as `/dev/mapper`'s are; then its major:minor. Field 3 is
/// "the value of st_dev for files on this filesystem", which on btrfs is no
/// block device's.
fn device_of(root: &Path, m: &Mount) -> Option<String> {
    let class = root.join("sys/class/block");
    let named = (m.source.strip_prefix("/dev/"))
        .map(|rest| {
            let path = root.join("dev").join(rest);
            fs::canonicalize(&path).unwrap_or(path)
        })
        .and_then(|path| Some(path.file_name()?.to_str()?.to_owned()))
        .filter(|name| class.join(name).exists());
    named.or_else(|| {
        let numbered = fs::canonicalize(root.join("sys/dev/block").join(&m.device)).ok()?;
        Some(numbered.file_name()?.to_str()?.to_owned())
    })
}

/// The device under block device `device`, under `root`: a partition's
/// own, and a device mapper's or an md array's under the first of its
/// `slaves`, followed down. A device with neither is its own, which the
/// caller tells from a drive.
fn drive_of(root: &Path, device: &str) -> Option<String> {
    let class = root.join("sys/class/block");
    let mut name = device.to_owned();
    for _ in 0..DEEPEST {
        let dir = class.join(&name);
        if dir.join("partition").exists() {
            // A partition's folder is in its drive's.
            let real = fs::canonicalize(&dir).ok()?;
            name = real.parent()?.file_name()?.to_str()?.to_owned();
            continue;
        }
        let mut slaves: Vec<String> = (fs::read_dir(dir.join("slaves")).into_iter().flatten())
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        slaves.sort();
        match slaves.into_iter().next() {
            Some(slave) => name = slave,
            None => return Some(name),
        }
    }
    None
}

/// The drives under `root`: the entries of `/sys/block` with hardware
/// behind them and a size, which leaves out loop, zram, ram and device
/// mapper devices, and a card reader or an optical drive without a medium.
/// By name, with their sizes in bytes.
pub(super) fn drives(root: &Path) -> Vec<(String, u64)> {
    let entries = fs::read_dir(root.join("sys/block")).into_iter().flatten();
    let mut out: Vec<(String, u64)> = (entries.flatten())
        .filter_map(|e| {
            let dir = e.path();
            if !dir.join("device").exists() {
                return None;
            }
            let sectors: u64 = (fs::read_to_string(dir.join("size")).ok()?.trim())
                .parse()
                .ok()?;
            let name = e.file_name().into_string().ok()?;
            (sectors > 0).then_some((name, sectors * SECTOR))
        })
        .collect();
    out.sort();
    out
}

/// The model of the drive whose folder in `/sys/block` is `drive`, as it
/// names itself, without the padding it has.
fn model(drive: &Path) -> Option<String> {
    let text = fs::read_to_string(drive.join("device/model")).ok()?;
    let model = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!model.is_empty()).then_some(model)
}

/// A drive's counts since boot, as `/proc/diskstats` has them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    /// In sectors of [`SECTOR`] bytes.
    pub read: u64,
    pub written: u64,
    /// The milliseconds it spent doing I/O.
    pub busy: u64,
}

/// Each device's counts in `/proc/diskstats`, by name: fields 3, 7 and 10
/// of iostats.rst, after the major, the minor and the name.
pub(super) fn diskstats(text: &str) -> HashMap<String, Counts> {
    (text.lines())
        .filter_map(|line| {
            let w: Vec<&str> = line.split_whitespace().collect();
            let field = |k: usize| w.get(2 + k)?.parse().ok();
            let counts = Counts {
                read: field(3)?,
                written: field(7)?,
                busy: field(10)?,
            };
            Some(((*w.get(2)?).to_owned(), counts))
        })
        .collect()
}

/// A filesystem's space, in bytes, as `df` counts it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Space {
    pub used: u64,
    /// What a user may still take, without the blocks a filesystem keeps
    /// for root.
    pub available: u64,
}

impl Space {
    /// From `statvfs`'s counts, in blocks of `size` bytes.
    pub fn of(blocks: u64, free: u64, available: u64, size: u64) -> Self {
        Self {
            used: blocks.saturating_sub(free) * size,
            available: available * size,
        }
    }

    /// The share used, of used and available, as `df` counts it, so that a
    /// full ext4 reads 100% while its blocks kept for root are left.
    pub fn share(&self) -> f32 {
        let whole = self.used + self.available;
        if whole == 0 {
            0.0
        } else {
            self.used as f32 / whole as f32
        }
    }
}

fn space(point: &Path) -> rustix::io::Result<Space> {
    let s = rustix::fs::statvfs(point)?;
    Ok(Space::of(s.f_blocks, s.f_bfree, s.f_bavail, s.f_frsize))
}

/// The temperature sensor of the drive whose folder in `/sys/block` is
/// `drive`: NVMe's hwmon is under its controller, and drivetemp's under its
/// SCSI device, a level further down.
pub(super) fn sensor(drive: &Path) -> Option<PathBuf> {
    let device = drive.join("device");
    [device.clone(), device.join("hwmon")]
        .iter()
        .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| {
            let hwmon = p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("hwmon"));
            hwmon && p.join("temp1_input").exists()
        })
        .min()
}

/// The temperature `sensor` reads, in °C.
pub(super) fn temperature(sensor: &Path) -> Option<f32> {
    degrees(&sensor.join("temp1_input"))
}

/// The heat the drive of `sensor` warns from, in °C, where it gives one.
pub(super) fn limit(sensor: &Path) -> Option<f32> {
    degrees(&sensor.join("temp1_max")).filter(|&c| c > 0.0 && c < NO_LIMIT)
}

/// A hwmon file's millidegrees, in °C.
fn degrees(file: &Path) -> Option<f32> {
    let milli: f32 = fs::read_to_string(file).ok()?.trim().parse().ok()?;
    Some(milli / 1000.0)
}

/// One reading of the disks.
#[derive(Clone, Debug, Default)]
pub(super) struct DiskFiles {
    pub filesystems: Vec<(OnDrive, Space)>,
    pub drives: Vec<DriveFiles>,
    /// The programs that read or wrote since the reading before, by name,
    /// with the bytes each read and wrote, the most first; none until two
    /// readings, which the bytes since need.
    pub programs: Option<Vec<(String, u64, u64)>>,
}

/// The bytes a process caused to be read from storage and written to it,
/// as its `/proc/<pid>/io` has them: what the drives did for it, rather
/// than `rchar` and `wchar`, which count reads the page cache answered too.
pub(super) fn io(text: &str) -> Option<(u64, u64)> {
    let field = |name: &str| {
        (text.lines())
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))
            .and_then(|v| v.trim().parse().ok())
    };
    Some((field("read_bytes")?, field("write_bytes")?))
}

/// Each process under `proc` whose I/O can be read, by its pid. Only the
/// user's own can: the kernel keeps the others', root's and the system's
/// services', to those who may trace them.
fn processes(proc: &Path) -> HashMap<u32, (u64, u64)> {
    let entries = fs::read_dir(proc).into_iter().flatten().flatten();
    (entries.filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok()))
        .filter_map(|pid| {
            let text = fs::read_to_string(proc.join(pid.to_string()).join("io")).ok()?;
            Some((pid, io(&text)?))
        })
        .collect()
}

/// The programs that read or wrote between `before` and `now`, each
/// process's counts by pid, under `proc`: by name, as `comm` has it, so
/// that a browser's many processes count as one, the most bytes first. A
/// process new since `before` counts from its next reading.
fn programs(
    proc: &Path,
    now: &HashMap<u32, (u64, u64)>,
    before: &HashMap<u32, (u64, u64)>,
) -> Vec<(String, u64, u64)> {
    let mut by_name: HashMap<String, (u64, u64)> = HashMap::new();
    for (pid, &(read, written)) in now {
        let Some(&(r0, w0)) = before.get(pid) else {
            continue;
        };
        let (read, written) = (read.saturating_sub(r0), written.saturating_sub(w0));
        if read == 0 && written == 0 {
            continue;
        }
        let comm = proc.join(pid.to_string()).join("comm");
        let name =
            fs::read_to_string(comm).map_or_else(|_| format!("pid {pid}"), |n| n.trim().to_owned());
        let sum = by_name.entry(name).or_default();
        (sum.0, sum.1) = (sum.0 + read, sum.1 + written);
    }
    let mut out: Vec<(String, u64, u64)> = (by_name.into_iter())
        .map(|(name, (r, w))| (name, r, w))
        .collect();
    out.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)).then_with(|| a.0.cmp(&b.0)));
    out
}

/// One reading of a drive.
#[derive(Clone, Debug, Default)]
pub(super) struct DriveFiles {
    pub name: String,
    pub model: Option<String>,
    /// In bytes.
    pub size: u64,
    pub counts: Option<Counts>,
    /// In °C, while a panel asks for it, and the heat it warns from.
    pub temperature: Option<f32>,
    pub limit: Option<f32>,
}

/// What the disks are read with, kept from one reading to the next: the
/// mounts as `mountinfo` last had them with the drives they are on, what
/// is read of a drive only once, and the mounts whose space could not be
/// read, each logged once rather than at every reading.
#[derive(Default)]
pub(super) struct Reader {
    mountinfo: String,
    names: Vec<String>,
    on_drives: Vec<OnDrive>,
    models: HashMap<String, Option<String>>,
    /// Each drive's sensor and its limit, read once a panel first asks.
    /// The limit is read once because NVMe answers a read of it with a
    /// command to the drive.
    sensors: HashMap<String, Option<(PathBuf, Option<f32>)>>,
    unread: HashSet<String>,
    /// Each process's I/O at the last reading, by pid, which the programs'
    /// bytes since are counted from.
    io: Option<HashMap<u32, (u64, u64)>>,
}

impl Reader {
    /// The disks under `root` now, with the programs' I/O, and each drive's
    /// temperature if `details`.
    pub fn read(&mut self, root: &Path, details: bool) -> DiskFiles {
        let drives = drives(root);
        let names: Vec<String> = drives.iter().map(|(name, _)| name.clone()).collect();
        let mountinfo = mountinfo(root);
        if names != self.names {
            // A name comes back for another drive, as sda does for the next
            // stick plugged in.
            self.models.retain(|name, _| names.contains(name));
            self.sensors.retain(|name, _| names.contains(name));
        }
        if mountinfo != self.mountinfo || names != self.names {
            self.on_drives = on_drives(root, &mounts(&mountinfo), &names);
            (self.mountinfo, self.names) = (mountinfo, names);
        }
        let unread = &mut self.unread;
        let filesystems = (self.on_drives.iter())
            .filter_map(
                |f| match space(&root.join(f.point.trim_start_matches('/'))) {
                    Ok(space) => {
                        unread.remove(&f.point);
                        Some((f.clone(), space))
                    }
                    Err(e) => {
                        if unread.insert(f.point.clone()) {
                            debug!(mount = %f.point, "disk space unread: {e}");
                        }
                        None
                    }
                },
            )
            .collect();
        let counts =
            diskstats(&fs::read_to_string(root.join("proc/diskstats")).unwrap_or_default());
        let drives = (drives.into_iter())
            .map(|(name, size)| {
                let dir = root.join("sys/block").join(&name);
                let model = (self.models.entry(name.clone()))
                    .or_insert_with(|| model(&dir))
                    .clone();
                let sensor = details.then(|| {
                    (self.sensors.entry(name.clone()))
                        .or_insert_with(|| sensor(&dir).map(|s| (s.clone(), limit(&s))))
                        .clone()
                });
                let (temperature, limit) = match sensor.flatten() {
                    Some((sensor, limit)) => (temperature(&sensor), limit),
                    None => (None, None),
                };
                DriveFiles {
                    counts: counts.get(&name).copied(),
                    name,
                    model,
                    size,
                    temperature,
                    limit,
                }
            })
            .collect();
        let proc = root.join("proc");
        let now = processes(&proc);
        let programs = (self.io.as_ref()).map(|before| programs(&proc, &now, before));
        self.io = Some(now);
        DiskFiles {
            filesystems,
            drives,
            programs,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::testing::Folder;

    /// A machine made up under a folder of its own, as `/sys`, `/dev` and
    /// `/proc` have one: each device's folder under `sys/devices`, linked
    /// to from `sys/class/block`, `sys/block` and `sys/dev/block` as the
    /// kernel links them.
    struct Machine(Folder);

    impl Machine {
        fn new(name: &str) -> Self {
            Self(Folder::new(&format!("disks-{name}")))
        }

        fn root(&self) -> &Path {
            self.0.path()
        }

        fn write(&self, path: &str, text: &str) {
            let at = self.root().join(path);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, text).unwrap();
        }

        /// A link at `at` to `to`, both under the root.
        fn link(&self, at: &str, to: &str) {
            let at = self.root().join(at);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            symlink(self.root().join(to), at).unwrap();
        }

        /// A block device whose folder is `dir`, by its major:minor.
        fn device(&self, dir: &str, numbers: &str) {
            let name = Path::new(dir).file_name().unwrap().to_str().unwrap();
            fs::create_dir_all(self.root().join(dir)).unwrap();
            self.link(&format!("sys/class/block/{name}"), dir);
            self.link(&format!("sys/dev/block/{numbers}"), dir);
        }

        /// A drive with hardware behind it, `sectors` long, and its
        /// partitions, each by its name, its major:minor and its start.
        fn drive(&self, name: &str, numbers: &str, sectors: u64, partitions: &[(&str, &str, u64)]) {
            let dir = format!("sys/devices/pci0000:00/{name}");
            self.device(&dir, numbers);
            self.link(&format!("sys/block/{name}"), &dir);
            fs::create_dir_all(self.root().join(&dir).join("device")).unwrap();
            self.write(&format!("{dir}/size"), &format!("{sectors}\n"));
            for (part, numbers, start) in partitions {
                let at = format!("{dir}/{part}");
                self.device(&at, numbers);
                self.write(&format!("{at}/partition"), "1\n");
                self.write(&format!("{at}/start"), &format!("{start}\n"));
            }
        }

        /// A device with no hardware behind it, as a loop or a device
        /// mapper's is, on the devices in `slaves`.
        fn virtual_device(&self, name: &str, numbers: &str, sectors: u64, slaves: &[&str]) {
            let dir = format!("sys/devices/virtual/block/{name}");
            self.device(&dir, numbers);
            self.link(&format!("sys/block/{name}"), &dir);
            self.write(&format!("{dir}/size"), &format!("{sectors}\n"));
            fs::create_dir_all(self.root().join(&dir).join("slaves")).unwrap();
            for slave in slaves {
                self.link(
                    &format!("{dir}/slaves/{slave}"),
                    &format!("sys/class/block/{slave}"),
                );
            }
        }

        /// This machine's own: an NVMe drive with `/boot`, `/` and `/home`
        /// on it, a SATA drive with a btrfs partition and one for Windows,
        /// an encrypted filesystem on a partition of the first, a snap's
        /// loop device, and an empty card reader.
        fn usual(name: &str) -> Self {
            let m = Self::new(name);
            m.drive(
                "nvme0n1",
                "259:0",
                3_907_029_168,
                &[
                    ("nvme0n1p1", "259:1", 2048),
                    ("nvme0n1p2", "259:2", 2_099_200),
                    ("nvme0n1p3", "259:3", 211_814_400),
                    ("nvme0n1p4", "259:4", 3_000_000_000),
                ],
            );
            m.drive(
                "sda",
                "8:0",
                1_953_525_168,
                &[("sda1", "8:1", 2048), ("sda2", "8:2", 900_000_000)],
            );
            m.virtual_device("dm-0", "254:0", 900_000_000, &["nvme0n1p4"]);
            m.write("dev/dm-0", "");
            m.link("dev/mapper/secret", "dev/dm-0");
            m.virtual_device("loop0", "7:0", 131_072, &[]);
            m.drive("sdb", "8:16", 0, &[]);
            m
        }
    }

    /// The lines of `/proc/self/mountinfo` on [`Machine::usual`], with the
    /// mounts that are on no drive among them.
    const MOUNTINFO: &str = "\
22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw
26 22 259:1 / /boot rw,relatime shared:6 - vfat /dev/nvme0n1p1 rw,fmask=0022
27 22 259:3 / /home rw,relatime shared:7 - ext4 /dev/nvme0n1p3 rw
30 22 0:26 / /tmp rw,nosuid,nodev shared:13 - tmpfs tmpfs rw
40 22 0:45 / /var/lib/docker/overlay2/abc/merged rw,relatime - overlay overlay rw,lowerdir=/x
41 22 0:50 / /net rw,relatime shared:30 - nfs4 server:/export rw,vers=4.2
42 22 0:51 / /mnt/sshfs rw,nosuid,nodev,relatime shared:31 - fuse.sshfs me@host:/ rw
43 22 8:2 / /mnt/windows rw,relatime shared:32 - fuseblk /dev/sda2 rw,user_id=0
44 22 7:0 / /snap/core/1 ro,nodev,relatime shared:33 - squashfs /dev/loop0 ro
45 22 0:35 /@data /data rw,relatime shared:34 - btrfs /dev/sda1 rw,ssd
46 22 254:0 / /secret rw,relatime shared:35 - ext4 /dev/mapper/secret rw
47 22 259:3 /toni/Music /home/toni/Music rw,relatime shared:36 - ext4 /dev/nvme0n1p3 rw
";

    fn drive_names(m: &Machine) -> Vec<String> {
        drives(m.root()).into_iter().map(|(name, _)| name).collect()
    }

    /// The mount points on drives in `mountinfo`, each with its drive, by
    /// mount point, whatever order they are listed in.
    fn found(m: &Machine, mountinfo: &str) -> Vec<(String, String)> {
        let on = on_drives(m.root(), &mounts(mountinfo), &drive_names(m));
        let mut out: Vec<_> = on.into_iter().map(|f| (f.point, f.drive)).collect();
        out.sort();
        out
    }

    fn pair(point: &str, drive: &str) -> (String, String) {
        (point.to_owned(), drive.to_owned())
    }

    /// As a partition table lists them, so that /boot, / and /home read as
    /// they lie on the drive; one on no partition, as on a device mapper,
    /// after them.
    #[test]
    fn each_drive_s_filesystems_come_in_the_order_they_lie_on_it() {
        let m = Machine::usual("order");
        let on = on_drives(m.root(), &mounts(MOUNTINFO), &drive_names(&m));
        let on_drive = |drive: &str| -> Vec<String> {
            (on.iter().filter(|f| f.drive == drive))
                .map(|f| f.point.clone())
                .collect()
        };
        assert_eq!(on_drive("nvme0n1"), ["/boot", "/", "/home", "/secret"]);
        assert_eq!(on_drive("sda"), ["/data"]);
    }

    /// `read_bytes` and `write_bytes`, what the drives did for it, not
    /// `rchar`, which counts what the page cache answered too.
    #[test]
    fn io_reads_the_bytes_the_drives_did_rather_than_the_cache() {
        let text = "rchar: 900000\nwchar: 800000\nsyscr: 7\nsyscw: 3\n\
                    read_bytes: 4096\nwrite_bytes: 8192\ncancelled_write_bytes: 0\n";
        assert_eq!(io(text), Some((4096, 8192)));
        assert_eq!(io("rchar: 1\n"), None);
    }

    /// A browser's processes count as one program, the most bytes first,
    /// and one that started since the reading before counts from the next.
    #[test]
    fn programs_count_each_program_s_bytes_since_the_last_reading_by_name() {
        let m = Machine::new("programs");
        for (pid, name) in [
            (100, "firefox"),
            (101, "firefox"),
            (200, "cargo"),
            (300, "new"),
        ] {
            m.write(&format!("proc/{pid}/comm"), &format!("{name}\n"));
        }
        let before = HashMap::from([(100, (0, 0)), (101, (100, 0)), (200, (0, 0))]);
        let now = HashMap::from([
            (100, (1_000, 500)),
            (101, (200, 0)),
            (200, (5_000, 5_000)),
            (300, (10, 10)),
        ]);
        let proc = m.root().join("proc");
        assert_eq!(
            programs(&proc, &now, &before),
            [
                ("cargo".to_owned(), 5_000, 5_000),
                ("firefox".to_owned(), 1_100, 500),
            ]
        );
        assert_eq!(programs(&proc, &now, &now), [], "nothing since");
    }

    #[test]
    fn each_mount_gives_its_mount_point_its_type_and_its_device() {
        let all = mounts(MOUNTINFO);
        assert_eq!(all.len(), 12);
        assert_eq!(
            all[0],
            Mount {
                point: "/".into(),
                root: "/".into(),
                device: "259:2".into(),
                kind: "ext4".into(),
                source: "/dev/nvme0n1p2".into(),
            }
        );
        // Past optional fields of any number, up to the lone hyphen.
        let none = "50 22 0:60 / /x rw - tmpfs tmpfs rw";
        let many = "50 22 0:60 / /x rw shared:1 master:2 propagate_from:3 - tmpfs tmpfs rw";
        assert_eq!(mounts(none), mounts(many));
        assert!(mounts("50 22 0:60 / /x rw").is_empty(), "no hyphen");
    }

    #[test]
    fn an_escaped_space_in_a_mount_point_reads_back_as_a_space() {
        let line = r"50 22 8:17 / /mnt/my\040disk rw - ext4 /dev/sdb1 rw";
        assert_eq!(mounts(line)[0].point, "/mnt/my disk");
        assert_eq!(unescape(r"tab\011and\134slash"), "tab\tand\\slash");
        assert_eq!(unescape(r"not\9an\04escape"), r"not\9an\04escape");
    }

    /// A btrfs mount's field 3 is its own `st_dev`, no block device's, so
    /// its source tells its device; a source that names none falls back to
    /// field 3.
    #[test]
    fn a_mount_s_source_names_its_device_before_its_major_and_minor() {
        let m = Machine::usual("source");
        let data = &mounts(MOUNTINFO)[9];
        assert_eq!(data.device, "0:35");
        assert_eq!(device_of(m.root(), data).as_deref(), Some("sda1"));
        let both = &mounts("45 22 259:2 / /data rw - btrfs /dev/sda1 rw")[0];
        assert_eq!(device_of(m.root(), both).as_deref(), Some("sda1"));
        let unnamed = &mounts("22 1 259:2 / / rw - ext4 rootfs rw")[0];
        assert_eq!(device_of(m.root(), unnamed).as_deref(), Some("nvme0n1p2"));
        let nowhere = &mounts("22 1 0:99 / /x rw - ext4 /dev/gone rw")[0];
        assert_eq!(device_of(m.root(), nowhere), None);
    }

    /// And FUSE's, the one on a block device too, whose space a program
    /// would be asked for.
    #[test]
    fn overlays_tmpfs_and_network_filesystems_are_left_out() {
        let m = Machine::usual("left-out");
        let points: Vec<String> = found(&m, MOUNTINFO).into_iter().map(|(p, _)| p).collect();
        for gone in [
            "/tmp",
            "/var/lib/docker/overlay2/abc/merged",
            "/net",
            "/mnt/sshfs",
        ] {
            assert!(!points.iter().any(|p| p == gone), "{gone}");
        }
        assert!(!points.iter().any(|p| p == "/mnt/windows"), "fuseblk");
        assert!(points.iter().any(|p| p == "/home"));
    }

    /// As a bind mount does, or a second subvolume of a btrfs.
    #[test]
    fn a_device_mounted_twice_shows_once_by_its_shortest_mount_point() {
        let m = Machine::usual("twice");
        let home: Vec<_> = (found(&m, MOUNTINFO).into_iter())
            .filter(|(p, _)| p.starts_with("/home"))
            .collect();
        assert_eq!(home, [pair("/home", "nvme0n1")]);
        // The longer listed first.
        let backwards = "\
47 22 259:3 /toni/Music /home/toni/Music rw - ext4 /dev/nvme0n1p3 rw
27 22 259:3 / /home rw - ext4 /dev/nvme0n1p3 rw
";
        assert_eq!(found(&m, backwards), [pair("/home", "nvme0n1")]);
    }

    #[test]
    fn a_partition_belongs_to_its_drive_and_a_mapped_device_to_the_one_under_it() {
        let m = Machine::usual("parents");
        assert_eq!(drive_of(m.root(), "nvme0n1p3").as_deref(), Some("nvme0n1"));
        assert_eq!(drive_of(m.root(), "dm-0").as_deref(), Some("nvme0n1"));
        assert_eq!(drive_of(m.root(), "sda").as_deref(), Some("sda"));
        assert_eq!(
            found(&m, MOUNTINFO),
            [
                pair("/", "nvme0n1"),
                pair("/boot", "nvme0n1"),
                pair("/data", "sda"),
                pair("/home", "nvme0n1"),
                pair("/secret", "nvme0n1"),
            ]
        );
    }

    /// A broken tree whose mapped devices lead to each other ends.
    #[test]
    fn a_loop_of_mapped_devices_leads_to_no_drive() {
        let m = Machine::new("loop-of-slaves");
        m.virtual_device("dm-0", "254:0", 8, &[]);
        m.virtual_device("dm-1", "254:1", 8, &["dm-0"]);
        m.link(
            "sys/devices/virtual/block/dm-0/slaves/dm-1",
            "sys/class/block/dm-1",
        );
        assert_eq!(drive_of(m.root(), "dm-0"), None);
    }

    #[test]
    fn a_loop_device_s_filesystem_is_left_out() {
        let m = Machine::usual("loop");
        let snap = "44 22 7:0 / /snap/core/1 ro - squashfs /dev/loop0 ro";
        assert_eq!(drive_of(m.root(), "loop0").as_deref(), Some("loop0"));
        assert!(found(&m, snap).is_empty());
    }

    /// Not a loop, a device mapper's or an empty card reader's.
    #[test]
    fn a_drive_is_a_block_device_with_hardware_and_a_size() {
        let m = Machine::usual("drives");
        assert_eq!(
            drives(m.root()),
            [
                ("nvme0n1".to_owned(), 3_907_029_168 * SECTOR),
                ("sda".to_owned(), 1_953_525_168 * SECTOR),
            ]
        );
        assert!(drives(&m.root().join("nowhere")).is_empty());
    }

    /// So that a full ext4 reads 100% while its blocks kept for root are
    /// left.
    #[test]
    fn space_is_used_of_used_and_available_as_df_counts_it() {
        // 1000 blocks of 4 KiB, 100 free, of which 50 kept for root.
        let s = Space::of(1000, 100, 50, 4096);
        assert_eq!((s.used, s.available), (900 * 4096, 50 * 4096));
        assert!((s.share() - 900.0 / 950.0).abs() < 1e-6);
        assert_eq!(Space::of(1000, 50, 0, 4096).share(), 1.0, "full");
        assert_eq!(Space::default().share(), 0.0, "of nothing");
    }

    #[test]
    fn diskstats_gives_each_drive_its_sectors_and_its_busy_time() {
        let text = "\
 259       0 nvme0n1 120 5 9000 40 300 7 16000 90 0 2500 130 0 0 0 0 10 3
 259       1 nvme0n1p1 20 0 1000 4 0 0 0 0 0 30 4 0 0 0 0 0 0
   7       0 loop0 3 0 8 0 0 0 0 0 0 1 0 0 0 0 0 0 0
   8       0 sda 1 2 3
";
        let counts = diskstats(text);
        assert_eq!(
            counts.get("nvme0n1"),
            Some(&Counts {
                read: 9000,
                written: 16000,
                busy: 2500,
            })
        );
        assert_eq!(counts.get("nvme0n1p1").map(|c| c.read), Some(1000));
        assert_eq!(counts.get("sda"), None, "too short a line");
    }

    /// `/proc/diskstats` lists each partition and each mapped device beside
    /// the drive under it, whose own line counts them already.
    #[test]
    fn partitions_count_nothing_toward_their_drive_s_activity() {
        let m = Machine::usual("partitions");
        m.write(
            "proc/diskstats",
            "\
 259       0 nvme0n1 120 5 9000 40 300 7 16000 90 0 2500 130 0 0 0 0 10 3
 259       2 nvme0n1p2 100 5 8000 40 300 7 16000 90 0 2400 130 0 0 0 0 0 0
 254       0 dm-0 10 0 500 4 0 0 0 0 0 100 4 0 0 0 0 0 0
",
        );
        let files = Reader::default().read(m.root(), false);
        let mut counts: Vec<_> = (files.drives.iter())
            .map(|d| (d.name.as_str(), d.counts))
            .collect();
        counts.sort_by_key(|(name, _)| *name);
        let nvme = Counts {
            read: 9000,
            written: 16000,
            busy: 2500,
        };
        assert_eq!(counts, [("nvme0n1", Some(nvme)), ("sda", None)]);
    }

    /// NVMe's hwmon under its controller, drivetemp's a level further down,
    /// both in millidegrees.
    #[test]
    fn a_drive_s_temperature_comes_from_its_hwmon_with_its_own_limit() {
        let m = Machine::usual("temperature");
        let nvme = m.root().join("sys/block/nvme0n1");
        m.write("sys/block/nvme0n1/device/hwmon3/temp1_input", "36850\n");
        m.write("sys/block/nvme0n1/device/hwmon3/temp1_max", "80850\n");
        let sensor = sensor(&nvme).unwrap();
        assert_eq!(temperature(&sensor), Some(36.85));
        assert_eq!(limit(&sensor), Some(80.85));
        let sata = m.root().join("sys/block/sda");
        m.write("sys/block/sda/device/hwmon/hwmon5/temp1_input", "41000\n");
        let sensor = super::sensor(&sata).unwrap();
        assert_eq!(temperature(&sensor), Some(41.0));
        assert_eq!(limit(&sensor), None, "none given");
        assert_eq!(super::sensor(&m.root().join("sys/block/sdb")), None);
    }

    /// NVMe gives 65261.85 °C for a drive that sets none.
    #[test]
    fn a_limit_no_drive_reaches_is_no_limit() {
        let m = Machine::usual("no-limit");
        m.write("sys/block/nvme0n1/device/hwmon1/temp1_input", "36850\n");
        m.write("sys/block/nvme0n1/device/hwmon1/temp1_max", "65261850\n");
        let sensor = sensor(&m.root().join("sys/block/nvme0n1")).unwrap();
        assert_eq!(limit(&sensor), None);
        m.write("sys/block/nvme0n1/device/hwmon1/temp1_max", "0\n");
        assert_eq!(limit(&sensor), None, "none set");
    }

    /// The mount points of `tree` that are not to be entered, each by its
    /// path.
    fn kept_out(tree: &Tree) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = (tree.others.iter())
            .flat_map(|(dir, names)| names.iter().map(move |n| dir.join(n)))
            .collect();
        out.sort();
        out
    }

    /// `/boot`, `/home` and the encrypted `/secret` as folders of `/`, which
    /// leads to them all, and a folder bound onto itself as the folder it
    /// is; every other drive's mount and every other filesystem kept out.
    #[test]
    fn a_drive_s_filesystems_are_one_tree() {
        let m = Machine::usual("tree");
        m.write("proc/self/mountinfo", MOUNTINFO);
        let tree = super::tree(m.root(), "nvme0n1");
        assert_eq!(tree.tops, [PathBuf::from("/")]);
        let out = kept_out(&tree);
        for point in [
            "/data",
            "/mnt/sshfs",
            "/mnt/windows",
            "/net",
            "/snap/core/1",
            "/tmp",
            "/var/lib/docker/overlay2/abc/merged",
        ] {
            assert!(out.contains(&PathBuf::from(point)), "{point} in {out:?}");
        }
        assert_eq!(out.len(), 7, "{out:?}");
        let data = super::tree(m.root(), "sda");
        assert_eq!(data.tops, [PathBuf::from("/data")]);
        assert!(kept_out(&data).contains(&PathBuf::from("/home")));
    }

    /// A folder of `/home` bound elsewhere shows what `/home` shows already,
    /// whichever is listed first, and so does the same filesystem mounted
    /// twice, by its longer mount point.
    #[test]
    fn a_bind_mount_is_not_counted_twice() {
        let m = Machine::usual("bind");
        m.write(
            "proc/self/mountinfo",
            "\
48 22 259:3 /toni/Music /mnt/music rw - ext4 /dev/nvme0n1p3 rw
22 1 259:2 / / rw - ext4 /dev/nvme0n1p2 rw
27 22 259:3 / /home rw - ext4 /dev/nvme0n1p3 rw
49 22 259:3 / /mnt/home rw - ext4 /dev/nvme0n1p3 rw
",
        );
        let tree = super::tree(m.root(), "nvme0n1");
        assert_eq!(tree.tops, [PathBuf::from("/")]);
        let twice = ["/mnt/home", "/mnt/music"].map(PathBuf::from);
        assert_eq!(kept_out(&tree), twice);
    }

    /// btrfs mounts the subvolumes of one device side by side, `/@` at `/`
    /// and `/@home` at `/home`, which show none of each other's files; a
    /// folder of one bound elsewhere still shows what it does.
    #[test]
    fn btrfs_subvolumes_side_by_side_both_count() {
        let m = Machine::usual("subvolumes");
        m.write(
            "proc/self/mountinfo",
            "\
45 1 0:35 /@ / rw - btrfs /dev/sda1 rw
46 45 0:35 /@home /home rw - btrfs /dev/sda1 rw
47 45 0:35 /@home/toni /mnt/toni rw - btrfs /dev/sda1 rw
",
        );
        let tree = super::tree(m.root(), "sda");
        assert_eq!(tree.tops, [PathBuf::from("/")]);
        assert_eq!(kept_out(&tree), [PathBuf::from("/mnt/toni")]);
    }

    /// At every reading, so that the disks' graph can name the program of a
    /// moment before its panel opened.
    #[test]
    fn the_programs_are_read_without_a_panel() {
        let m = Machine::usual("programs-at-rest");
        m.write("proc/400/comm", "cargo\n");
        m.write("proc/400/io", "read_bytes: 1000\nwrite_bytes: 0\n");
        let mut reader = Reader::default();
        assert_eq!(
            reader.read(m.root(), false).programs,
            None,
            "none before two"
        );
        m.write("proc/400/io", "read_bytes: 5000\nwrite_bytes: 300\n");
        let programs = reader.read(m.root(), false).programs;
        assert_eq!(programs, Some(vec![("cargo".to_owned(), 4000, 300)]));
    }

    /// Not at rest, where reading them would wake the drives: only while a
    /// panel asks for the details.
    #[test]
    fn temperatures_are_read_only_while_a_panel_asks_for_them() {
        let m = Machine::usual("details");
        m.write("sys/block/nvme0n1/device/hwmon3/temp1_input", "36850\n");
        m.write(
            "proc/self/mountinfo",
            "22 1 259:2 / / rw - ext4 /dev/nvme0n1p2 rw\n",
        );
        let mut reader = Reader::default();
        let temperatures = |files: &DiskFiles| -> Vec<Option<f32>> {
            files.drives.iter().map(|d| d.temperature).collect()
        };
        let at_rest = reader.read(m.root(), false);
        assert_eq!(temperatures(&at_rest), [None, None]);
        assert_eq!(at_rest.filesystems.len(), 1, "{at_rest:?}");
        let shown = reader.read(m.root(), true);
        assert_eq!(temperatures(&shown), [Some(36.85), None]);
        assert_eq!(temperatures(&reader.read(m.root(), false)), [None, None]);
    }
}
