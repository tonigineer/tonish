//! The figures the widgets show, gathered on a thread of their own, as the
//! traffic's are: from when a bar first holds a widget, at its settings'
//! pace, and resting while none does. The details a panel shows besides,
//! such as clocks and temperatures, are read only while a panel shows them.
//!
//! A drive's temperature waits for a panel for a reason of its own: NVMe
//! answers every read of it with a command to the drive, and drivetemp's
//! reads reset some drives' timers to spin down, so that reading it every
//! second could keep a drive from resting.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use tracing::warn;

use super::Kind;
use super::disks::{self, Counts, DiskFiles, SECTOR, Space};
use super::gpus::{self, Figures};
use super::proc::{self, Memory, Ticks};
use crate::config;
use crate::sync::{self, lock};
use crate::widgets::graph::{self, End};

/// The readings kept, as many as a graph shows at the most: an hour's at
/// two a second.
pub(super) const KEPT: usize = 7200;
/// How many of the programs that read and wrote the most the disks'
/// panel lists.
pub(super) const PROGRAMS: usize = 2;
/// How long details stay wanted after a panel last asked for them, a
/// little longer than the slowest pace, so that none goes missing.
const DETAILS: Duration = Duration::from_secs(6);

/// What the thread follows: each widget's pace, and the GPU's number, or
/// none for a widget no bar holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Wanted {
    system: Option<Duration>,
    gpu: Option<(Duration, usize)>,
    disks: Option<Duration>,
}

#[derive(Default)]
struct Shared {
    wanted: Wanted,
    system: System,
    gpu: Gpu,
    disks: Disks,
    /// When a panel last asked for each's details.
    system_details: Option<Instant>,
    gpu_details: Option<Instant>,
    disks_details: Option<Instant>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();
/// Whether the drives or the filesystems listed changed since the shell
/// last asked, which grows or shrinks the disks' open panel.
static DISKS_CHANGED: AtomicBool = AtomicBool::new(false);

fn shared() -> MutexGuard<'static, Option<Shared>> {
    lock(&SHARED)
}

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    f(shared().get_or_insert_with(Shared::default))
}

/// Has the thread gather what `system`, `gpu` and `disks` ask, the
/// settings of the first bars that hold each widget, starting it the first
/// time; for none of them, it rests.
pub(super) fn follow(
    system: Option<&config::SystemStats>,
    gpu: Option<&config::GpuStats>,
    disks: Option<&config::DiskStats>,
) {
    let pace = |s: f32| Duration::from_secs_f32(s);
    let wanted = Wanted {
        system: system.map(|s| pace(s.sample)),
        gpu: gpu.map(|g| (pace(g.sample), g.device as usize)),
        disks: disks.map(|d| pace(d.sample)),
    };
    let start = with(|s| {
        let changed = s.wanted != wanted;
        s.wanted = wanted;
        changed && (wanted.system.is_some() || wanted.gpu.is_some() || wanted.disks.is_some())
    });
    if start {
        CHANGED.notify_all();
        thread();
    }
}

/// A panel of `kind` shows the details: read them from now, for a while.
pub(super) fn want_details(kind: Kind) {
    with(|s| {
        let now = Some(Instant::now());
        match kind {
            Kind::System => s.system_details = now,
            Kind::Gpu => s.gpu_details = now,
            Kind::Disks => s.disks_details = now,
        }
    });
}

/// Whether the drives or the filesystems listed changed since this was
/// last asked.
pub(super) fn disks_changed() -> bool {
    DISKS_CHANGED.swap(false, Ordering::Relaxed)
}

fn thread() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        sync::spawn(
            "stats",
            "the system's, the GPU's and the disks' figures",
            gather,
        )
    });
}

fn gather() {
    let model = std::fs::read_to_string("/proc/cpuinfo")
        .map_or_else(|_| String::new(), |t| proc::model(&t));
    with(|s| s.system.model = model);
    // The GPU's source, opened for the device wanted, and which that was.
    let mut source: Option<(usize, Option<gpus::Source>)> = None;
    let mut reader = disks::Reader::default();
    let (mut next_system, mut next_gpu) = (Instant::now(), Instant::now());
    let mut next_disks = Instant::now();
    loop {
        let (wanted, details) = {
            let mut guard = shared();
            loop {
                let s = guard.get_or_insert_with(Shared::default);
                // No bar holds the GPU widget: its library goes, and the
                // memory its driver took with it.
                if s.wanted.gpu.is_none() && source.take().is_some() {
                    engine::trim();
                }
                let due = [
                    s.wanted.system.map(|_| next_system),
                    s.wanted.gpu.map(|_| next_gpu),
                    s.wanted.disks.map(|_| next_disks),
                ]
                .into_iter()
                .flatten()
                .min();
                let now = Instant::now();
                match due {
                    Some(at) if at <= now => {
                        let fresh = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < DETAILS);
                        let details = [s.system_details, s.gpu_details, s.disks_details];
                        break (s.wanted, details.map(fresh));
                    }
                    _ => guard = sync::wait(&CHANGED, guard, due.map(|at| at - now)),
                }
            }
        };
        let now = Instant::now();
        if let Some(pace) = wanted.system.filter(|_| next_system <= now) {
            let reading = read_system(details[0]);
            with(|s| s.system.feed(reading));
            next_system = now + pace;
        }
        if let Some((pace, device)) = wanted.gpu.filter(|_| next_gpu <= now) {
            if source.as_ref().is_none_or(|(d, _)| *d != device) {
                let opened = gpus::open(device);
                if opened.is_none() {
                    warn!(
                        device,
                        "the GPU widget shows no figures: neither NVIDIA's NVML nor amdgpu has that GPU"
                    );
                }
                source = Some((device, opened));
            }
            let figures = (source.as_mut()).and_then(|(_, s)| s.as_mut()?.read(details[1]));
            with(|s| s.gpu.feed(figures));
            next_gpu = now + pace;
        }
        if let Some(pace) = wanted.disks.filter(|_| next_disks <= now) {
            let files = reader.read(Path::new("/"), details[2]);
            if with(|s| s.disks.feed(files, now)) {
                DISKS_CHANGED.store(true, Ordering::Relaxed);
            }
            next_disks = now + pace;
        }
    }
}

/// One reading of the files the system's figures come from.
struct SystemFiles {
    ticks: (Ticks, Vec<Ticks>),
    memory: Memory,
    load: [f32; 3],
    frequency: Option<f32>,
    temperature: Option<f32>,
}

fn read_system(details: bool) -> SystemFiles {
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    SystemFiles {
        ticks: proc::ticks(&read("/proc/stat")),
        memory: proc::memory(&read("/proc/meminfo")),
        load: proc::load(&read("/proc/loadavg")).0,
        frequency: details
            .then(|| proc::frequency(Path::new("/sys/devices/system/cpu")))
            .flatten(),
        temperature: details
            .then(|| proc::temperature(Path::new("/sys/class/hwmon")))
            .flatten(),
    }
}

/// What the next reading's shares are worked out from: the CPUs' ticks at
/// the last, all and each.
type Last = (Ticks, Vec<Ticks>);

/// The system's figures so far.
#[derive(Debug, Default)]
struct System {
    model: String,
    last: Option<Last>,
    now: SystemReading,
    /// The CPU's and the memory's shares at each reading, oldest first.
    history: VecDeque<(f32, f32)>,
    /// The readings taken into `history` since the thread started, those
    /// it let go of too.
    taken: u64,
    /// When the newest of `history` was read.
    at: Option<Instant>,
}

impl System {
    fn feed(&mut self, f: SystemFiles) {
        if let Some((all, each)) = &self.last {
            let r = &mut self.now;
            r.cpu = f.ticks.0.busy_since(*all);
            r.cores = (f.ticks.1.iter().zip(each))
                .map(|(n, b)| n.busy_since(*b))
                .collect();
            self.history.push_back((r.cpu, f.memory.share()));
            self.taken += 1;
            self.at = Some(Instant::now());
            while self.history.len() > KEPT {
                self.history.pop_front();
            }
        }
        let r = &mut self.now;
        r.memory = f.memory;
        r.load = f.load;
        r.frequency = f.frequency;
        r.temperature = f.temperature;
        r.read = self.last.is_some();
        self.last = Some(f.ticks);
    }
}

/// What the system widget draws: the figures at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SystemReading {
    /// Whether there were two readings yet, which the shares need.
    pub read: bool,
    pub model: String,
    /// The CPU's share busy, of all its cores and of each, from 0 to 1.
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub memory: Memory,
    pub load: [f32; 3],
    /// The CPU's clock in MHz and its temperature in °C, while a panel
    /// shows them.
    pub frequency: Option<f32>,
    pub temperature: Option<f32>,
    /// The CPU's and the memory's shares at the last readings, `None` for
    /// those before the first, oldest first.
    pub history: Vec<Option<(f32, f32)>>,
    /// The readings taken since the thread started, the newest the last of
    /// `history`, which a graph puts each reading in its column by.
    pub taken: u64,
    /// When the newest of `history` was read, which a sliding graph slides
    /// its columns along from.
    pub at: Option<Instant>,
}

/// The GPU's figures so far.
#[derive(Debug, Default)]
struct Gpu {
    now: Option<Figures>,
    tried: bool,
    history: VecDeque<(f32, f32)>,
    /// As the system's.
    taken: u64,
    at: Option<Instant>,
}

impl Gpu {
    fn feed(&mut self, figures: Option<Figures>) {
        self.tried = true;
        if let Some(f) = &figures {
            let memory = if f.total == 0 {
                0.0
            } else {
                f.used as f32 / f.total as f32
            };
            self.history.push_back((f.usage, memory));
            self.taken += 1;
            self.at = Some(Instant::now());
            while self.history.len() > KEPT {
                self.history.pop_front();
            }
        }
        self.now = figures;
    }
}

/// What the GPU widget draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct GpuReading {
    /// None before the first reading, or where no GPU gives figures.
    pub figures: Option<Figures>,
    /// Whether it was read at all yet, which tells a GPU that gives no
    /// figures from one not asked yet.
    pub tried: bool,
    pub history: Vec<Option<(f32, f32)>>,
    /// As the system's.
    pub taken: u64,
    pub at: Option<Instant>,
}

/// The disks' figures so far.
#[derive(Debug, Default)]
struct Disks {
    /// Each drive's counts at the last reading, by name, and when that was.
    last: Option<(Instant, HashMap<String, Counts>)>,
    now: DisksReading,
    /// Every drive's reads and writes together at each reading, in bytes
    /// a second, oldest first.
    history: VecDeque<(f32, f32)>,
    /// As the system's.
    taken: u64,
    at: Option<Instant>,
}

impl Disks {
    /// Takes in `f`, read at `at`. Returns whether the drives or the
    /// filesystems listed changed.
    fn feed(&mut self, f: DiskFiles, at: Instant) -> bool {
        let last = self.last.take();
        let seconds = (last.as_ref())
            .map(|(then, _)| at.duration_since(*then).as_secs_f32())
            .filter(|&s| s > 0.0);
        let drives: Vec<Drive> = (f.drives.iter())
            .map(|d| {
                let before = last.as_ref().and_then(|(_, counts)| counts.get(&d.name));
                let (read, written, busy) = match (seconds, before, d.counts) {
                    (Some(s), Some(b), Some(n)) => {
                        let rate = |sectors: u64| (sectors * SECTOR) as f32 / s;
                        let busy = n.busy.saturating_sub(b.busy) as f32 / 1000.0 / s;
                        (
                            rate(n.read.saturating_sub(b.read)),
                            rate(n.written.saturating_sub(b.written)),
                            busy.min(1.0),
                        )
                    }
                    _ => (0.0, 0.0, 0.0),
                };
                Drive {
                    name: d.name.clone(),
                    model: d.model.clone(),
                    size: d.size,
                    read,
                    written,
                    busy,
                    temperature: d.temperature,
                    limit: d.limit,
                }
            })
            .collect();
        let filesystems: Vec<Filesystem> = (f.filesystems.into_iter())
            .map(|(on, space)| Filesystem {
                point: on.point,
                drive: on.drive,
                space,
            })
            .collect();
        // The drive the system runs from first, as the one to look at
        // first; the rest by where their first filesystem is mounted, and
        // those with none last. Not by their kernel names: NVMe drives are
        // numbered as they answer at boot, which changes from one to the
        // next.
        let system = (filesystems.iter().find(|f| f.point == "/")).map(|f| f.drive.clone());
        let first_mount =
            |d: &Drive| (filesystems.iter().find(|f| f.drive == d.name)).map(|f| f.point.clone());
        let mut drives = drives;
        drives.sort_by_cached_key(|d| {
            let label = d.model.clone().unwrap_or_else(|| d.name.clone());
            (
                Some(&d.name) != system.as_ref(),
                first_mount(d).is_none(),
                first_mount(d),
                label,
            )
        });
        let programs = seconds.zip(f.programs).map(|(s, programs)| {
            (programs.into_iter().take(PROGRAMS))
                .map(|(name, read, written)| Program {
                    name,
                    read: read as f32 / s,
                    written: written as f32 / s,
                })
                .collect()
        });
        if seconds.is_some() {
            let read = drives.iter().map(|d| d.read).sum();
            let written = drives.iter().map(|d| d.written).sum();
            self.history.push_back((read, written));
            self.taken += 1;
            self.at = Some(at);
            while self.history.len() > KEPT {
                self.history.pop_front();
            }
        }
        let fresh = DisksReading {
            read: seconds.is_some(),
            tried: true,
            filesystems,
            drives,
            programs,
            ..DisksReading::default()
        };
        let changed = listed(&fresh) != listed(&self.now);
        self.now = fresh;
        let counts = (f.drives.into_iter())
            .filter_map(|d| Some((d.name, d.counts?)))
            .collect();
        self.last = Some((at, counts));
        changed
    }
}

/// What the disks' panel has a line for: each drive, and each filesystem
/// with the drive it is on.
fn listed(r: &DisksReading) -> Vec<(&str, &str)> {
    let drives = r.drives.iter().map(|d| (d.name.as_str(), ""));
    let filesystems = (r.filesystems.iter()).map(|f| (f.drive.as_str(), f.point.as_str()));
    drives.chain(filesystems).collect()
}

/// What the disks widget draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct DisksReading {
    /// Whether there were two readings yet, which the rates and the
    /// activity need.
    pub read: bool,
    /// Whether it was read at all yet, which tells a machine without disks
    /// from one not asked yet.
    pub tried: bool,
    /// In the order they lie on their drives.
    pub filesystems: Vec<Filesystem>,
    /// The drive holding `/` first, then by where their first filesystem
    /// is mounted, those with none last.
    pub drives: Vec<Drive>,
    /// The programs that read and wrote the most over the last reading,
    /// while a panel shows them; none before two readings with details,
    /// and an empty list where none did.
    pub programs: Option<Vec<Program>>,
    /// Every drive's reads and writes together at the last readings, in
    /// bytes a second, `None` for those before the first, oldest first.
    pub history: Vec<Option<(f32, f32)>>,
    /// As the system's.
    pub taken: u64,
    pub at: Option<Instant>,
}

impl DisksReading {
    /// The filesystem with the largest share used.
    pub fn fullest(&self) -> Option<&Filesystem> {
        (self.filesystems.iter()).max_by(|a, b| a.space.share().total_cmp(&b.space.share()))
    }

    /// The share of the last reading the busiest drive was busy.
    pub fn busiest(&self) -> f32 {
        self.drives.iter().map(|d| d.busy).fold(0.0, f32::max)
    }
}

/// A filesystem on a drive.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Filesystem {
    pub point: String,
    /// The drive it is on, by its kernel name.
    pub drive: String,
    pub space: Space,
}

/// A program's reads and writes over the last reading, in bytes a second,
/// all its processes' together.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Program {
    pub name: String,
    pub read: f32,
    pub written: f32,
}

/// A drive, as the last reading had it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Drive {
    /// The kernel's, as `nvme0n1`, which shows where it has no model.
    pub name: String,
    pub model: Option<String>,
    /// In bytes.
    pub size: u64,
    /// In bytes a second over the last reading, and the share of it the
    /// drive was busy, from 0 to 1, iostat's `%util`.
    pub read: f32,
    pub written: f32,
    pub busy: f32,
    /// In °C, while a panel shows them, and the heat the drive warns from,
    /// where it gives one.
    pub temperature: Option<f32>,
    pub limit: Option<f32>,
}

/// The system's figures now, with the `n` readings that end at `end`.
pub(super) fn system(n: usize, end: End) -> SystemReading {
    with(|s| SystemReading {
        model: s.system.model.clone(),
        history: graph::window(&s.system.history, s.system.taken, n, end.of(s.system.taken)),
        taken: s.system.taken,
        at: s.system.at,
        ..s.system.now.clone()
    })
}

/// The GPU's figures now, with the `n` readings that end at `end`.
pub(super) fn gpu(n: usize, end: End) -> GpuReading {
    with(|s| GpuReading {
        figures: s.gpu.now.clone(),
        tried: s.gpu.tried,
        history: graph::window(&s.gpu.history, s.gpu.taken, n, end.of(s.gpu.taken)),
        taken: s.gpu.taken,
        at: s.gpu.at,
    })
}

#[cfg(test)]
thread_local! {
    /// The disks' reading a test gives its widgets in place of the
    /// thread's, per thread, so that tests running beside it don't see it.
    static PRETENDED: std::cell::RefCell<Option<DisksReading>> =
        const { std::cell::RefCell::new(None) };
}

/// Has [`disks()`] give `r` on this thread, as if the thread had read it.
#[cfg(test)]
pub(super) fn pretend_disks(r: DisksReading) {
    PRETENDED.set(Some(r));
}

/// The disks' figures now, with the `n` readings that end at `end`.
pub(super) fn disks(n: usize, end: End) -> DisksReading {
    #[cfg(test)]
    if let Some(r) = PRETENDED.with_borrow(Clone::clone) {
        return r;
    }
    with(|s| DisksReading {
        history: graph::window(&s.disks.history, s.disks.taken, n, end.of(s.disks.taken)),
        taken: s.disks.taken,
        at: s.disks.at,
        ..s.disks.now.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(busy: u64, total: u64) -> SystemFiles {
        SystemFiles {
            ticks: (
                Ticks {
                    idle: total - busy,
                    total,
                },
                vec![Ticks {
                    idle: total - busy,
                    total,
                }],
            ),
            memory: Memory {
                total: 100,
                available: 75,
                ..Memory::default()
            },
            load: [1.0, 2.0, 3.0],
            frequency: None,
            temperature: None,
        }
    }

    #[test]
    fn shares_come_from_two_readings() {
        let mut s = System::default();
        s.feed(files(100, 1000));
        assert!(!s.now.read, "one reading has no shares yet");
        assert!(s.history.is_empty());
        s.feed(files(400, 2000));
        assert!(s.now.read);
        assert_eq!(s.now.cpu, 0.3);
        assert_eq!(s.now.cores, [0.3]);
        assert_eq!(s.now.load, [1.0, 2.0, 3.0]);
        assert_eq!(s.now.memory.share(), 0.25);
        assert_eq!(s.history, [(0.3, 0.25)]);
    }

    #[test]
    fn a_gpu_s_memory_share_is_of_its_own_total() {
        let mut g = Gpu::default();
        g.feed(None);
        assert!(g.tried && g.now.is_none() && g.history.is_empty());
        g.feed(Some(Figures {
            usage: 0.5,
            used: 1,
            total: 4,
            ..Figures::default()
        }));
        assert_eq!(g.history, [(0.5, 0.25)]);
    }

    /// Those the history let go of too, so that a graph's columns keep
    /// their readings once it is full; the first, which gives no shares
    /// yet, and a GPU that gives no figures count nothing.
    #[test]
    fn each_reading_counts_toward_taken() {
        let mut s = System::default();
        s.feed(files(100, 1000));
        assert_eq!(s.taken, 0);
        for k in 1..=KEPT as u64 + 5 {
            s.feed(files(100 + 300 * k, 1000 + 1000 * k));
        }
        assert_eq!(s.history.len(), KEPT);
        assert_eq!(s.taken, KEPT as u64 + 5);
        let mut g = Gpu::default();
        g.feed(None);
        g.feed(Some(Figures::default()));
        assert_eq!(g.taken, 1);
    }

    /// A drive as one reading has it, by its counts since boot.
    fn drive(name: &str, read: u64, written: u64, busy: u64) -> disks::DriveFiles {
        disks::DriveFiles {
            name: name.into(),
            size: 1 << 40,
            counts: Some(Counts {
                read,
                written,
                busy,
            }),
            ..disks::DriveFiles::default()
        }
    }

    /// A filesystem mounted at `point` on `drive`, `used` of `used` and
    /// `available` bytes.
    fn on(point: &str, drive: &str, used: u64, available: u64) -> (disks::OnDrive, Space) {
        let on = disks::OnDrive {
            point: point.into(),
            drive: drive.into(),
            start: None,
        };
        (on, Space { used, available })
    }

    fn reading(
        filesystems: Vec<(disks::OnDrive, Space)>,
        drives: Vec<disks::DriveFiles>,
    ) -> DiskFiles {
        DiskFiles {
            filesystems,
            drives,
            programs: None,
        }
    }

    fn drive_now<'d>(d: &'d Disks, name: &str) -> &'d Drive {
        d.now.drives.iter().find(|d| d.name == name).unwrap()
    }

    /// The drive the system runs from first, the others by where their
    /// first filesystem is mounted rather than by their kernel names, which
    /// NVMe drives change from one boot to the next; one with nothing
    /// mounted last.
    #[test]
    fn the_drive_holding_root_comes_first_and_the_rest_by_their_first_mount() {
        let filesystems = vec![
            on("/data", "nvme1n1", 1, 1),
            on("/scratch", "nvme0n1", 1, 1),
            on("/", "nvme2n1", 1, 1),
        ];
        let drives = vec![
            drive("nvme0n1", 0, 0, 0),
            drive("nvme1n1", 0, 0, 0),
            drive("nvme2n1", 0, 0, 0),
            drive("sda", 0, 0, 0),
        ];
        let mut d = Disks::default();
        d.feed(reading(filesystems, drives), Instant::now());
        let order: Vec<&str> = d.now.drives.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(order, ["nvme2n1", "nvme1n1", "nvme0n1", "sda"]);
    }

    /// In bytes a second over the reading's while, two at most, the most
    /// first as the reader gives them; none before two readings.
    #[test]
    fn the_programs_bytes_become_rates_two_at_most() {
        let with = |programs| DiskFiles {
            programs,
            ..reading(vec![on("/", "a", 1, 1)], vec![drive("a", 0, 0, 0)])
        };
        let named = vec![
            ("cargo".to_owned(), 2_000, 1_000),
            ("firefox".to_owned(), 100, 0),
            ("rustc".to_owned(), 50, 50),
        ];
        let mut d = Disks::default();
        let t = Instant::now();
        d.feed(with(Some(named.clone())), t);
        assert_eq!(d.now.programs, None, "no while to divide by yet");
        d.feed(with(Some(named)), t + Duration::from_secs(2));
        let program = |name: &str, read, written| Program {
            name: name.into(),
            read,
            written,
        };
        assert_eq!(
            d.now.programs,
            Some(vec![
                program("cargo", 1_000.0, 500.0),
                program("firefox", 50.0, 0.0)
            ])
        );
        d.feed(with(None), t + Duration::from_secs(4));
        assert_eq!(d.now.programs, None, "no panel asks for them");
    }

    #[test]
    fn the_space_figure_is_the_fullest_filesystem_s() {
        let filesystems = vec![
            on("/", "a", 50, 50),
            on("/home", "a", 90, 10),
            on("/boot", "b", 1, 99),
        ];
        let drives = || vec![drive("a", 0, 0, 0), drive("b", 0, 0, 0)];
        let mut d = Disks::default();
        let t = Instant::now();
        d.feed(reading(filesystems.clone(), drives()), t);
        assert!(!d.now.read, "the rates need two readings");
        d.feed(reading(filesystems, drives()), t + Duration::from_secs(1));
        assert!(d.now.read);
        assert_eq!(d.now.fullest().map(|f| f.point.as_str()), Some("/home"));
        assert_eq!(DisksReading::default().fullest(), None);
    }

    /// In sectors of 512 bytes, whatever the drive's own are.
    #[test]
    fn rates_come_from_two_readings_in_bytes_a_second() {
        let mut d = Disks::default();
        let t = Instant::now();
        d.feed(reading(Vec::new(), vec![drive("a", 1000, 2000, 0)]), t);
        assert_eq!(drive_now(&d, "a").read, 0.0);
        assert!(d.history.is_empty());
        let later = t + Duration::from_secs(2);
        d.feed(reading(Vec::new(), vec![drive("a", 5096, 4048, 0)]), later);
        let a = drive_now(&d, "a");
        assert_eq!((a.read, a.written), (4096.0 * 256.0, 2048.0 * 256.0));
        assert_eq!(d.history, [(a.read, a.written)]);
        assert_eq!(d.taken, 1);
    }

    /// iostat's `%util`: the share of the while each drive was busy at
    /// all, and of them the busiest's, not their sum, which passes 100%,
    /// nor their mean, which hides the one drive a copy keeps busy.
    #[test]
    fn activity_is_the_busiest_drive_s_share_of_the_time_busy() {
        let mut d = Disks::default();
        let t = Instant::now();
        let drives = |a: u64, b: u64| vec![drive("a", 0, 0, a), drive("b", 0, 0, b)];
        d.feed(reading(Vec::new(), drives(100, 100)), t);
        d.feed(
            reading(Vec::new(), drives(600, 1600)),
            t + Duration::from_secs(2),
        );
        assert_eq!(drive_now(&d, "a").busy, 0.25);
        assert_eq!(drive_now(&d, "b").busy, 0.75);
        assert_eq!(d.now.busiest(), 0.75);
        // Queued requests overlap, but busy is at most the whole while.
        d.feed(
            reading(Vec::new(), drives(600, 9600)),
            t + Duration::from_secs(4),
        );
        assert_eq!(d.now.busiest(), 1.0);
    }

    /// As a stick is plugged in and mounted while the panel shows, which
    /// the panel grows by; its space changing is no change to the list.
    #[test]
    fn a_list_of_drives_unlike_the_last_reading_s_says_it_changed() {
        let mut d = Disks::default();
        let t = Instant::now();
        let one = || reading(vec![on("/", "a", 1, 1)], vec![drive("a", 0, 0, 0)]);
        assert!(d.feed(one(), t), "the first");
        assert!(!d.feed(one(), t + Duration::from_secs(1)));
        let fuller = reading(vec![on("/", "a", 2, 0)], vec![drive("a", 0, 0, 0)]);
        assert!(!d.feed(fuller, t + Duration::from_secs(2)));
        let stick = || {
            let mut r = one();
            r.drives.push(drive("sdc", 0, 0, 0));
            r
        };
        assert!(d.feed(stick(), t + Duration::from_secs(3)), "a drive");
        let mut mounted = stick();
        mounted
            .filesystems
            .push(on("/run/media/stick", "sdc", 1, 1));
        assert!(
            d.feed(mounted, t + Duration::from_secs(4)),
            "its filesystem"
        );
        assert!(d.feed(one(), t + Duration::from_secs(5)), "taken out");
    }
}
