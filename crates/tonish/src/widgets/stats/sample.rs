//! The figures the widgets show, gathered on a thread of their own, as the
//! traffic's are: from when a bar first holds a widget, at its settings'
//! pace, and resting while none does. The details a panel shows besides,
//! such as clocks and temperatures, are read only while a panel shows them.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use tracing::warn;

use super::gpus::{self, Figures};
use super::proc::{self, Memory, Ticks};
use crate::config;
use crate::sync::{self, lock};

/// The readings kept, as many as a graph shows at the most: an hour's at
/// two a second.
pub(super) const KEPT: usize = 7200;
/// How long details stay wanted after a panel last asked for them, a
/// little longer than the slowest pace, so that none goes missing.
const DETAILS: Duration = Duration::from_secs(6);

/// What the thread follows: each widget's pace, and the GPU's number, or
/// none for a widget no bar holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Wanted {
    system: Option<Duration>,
    gpu: Option<(Duration, usize)>,
}

#[derive(Default)]
struct Shared {
    wanted: Wanted,
    system: System,
    gpu: Gpu,
    /// When a panel last asked for each's details.
    system_details: Option<Instant>,
    gpu_details: Option<Instant>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();

fn shared() -> MutexGuard<'static, Option<Shared>> {
    lock(&SHARED)
}

fn with<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    f(shared().get_or_insert_with(Shared::default))
}

/// Has the thread gather what `system` and `gpu` ask, the settings of the
/// first bars that hold each widget, starting it the first time; for none
/// of either, it rests.
pub(super) fn follow(system: Option<&config::SystemStats>, gpu: Option<&config::GpuStats>) {
    let pace = |s: f32| Duration::from_secs_f32(s);
    let wanted = Wanted {
        system: system.map(|s| pace(s.sample)),
        gpu: gpu.map(|g| (pace(g.sample), g.device as usize)),
    };
    let start = with(|s| {
        let changed = s.wanted != wanted;
        s.wanted = wanted;
        changed && (wanted.system.is_some() || wanted.gpu.is_some())
    });
    if start {
        CHANGED.notify_all();
        thread();
    }
}

/// A panel shows the details: read them from now, for a while.
pub(super) fn want_details(gpu: bool) {
    with(|s| {
        let now = Some(Instant::now());
        if gpu {
            s.gpu_details = now;
        } else {
            s.system_details = now;
        }
    });
}

fn thread() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| sync::spawn("stats", "the system's and the GPU's figures", gather));
}

fn gather() {
    let model = std::fs::read_to_string("/proc/cpuinfo")
        .map_or_else(|_| String::new(), |t| proc::model(&t));
    with(|s| s.system.model = model);
    // The GPU's source, opened for the device wanted, and which that was.
    let mut source: Option<(usize, Option<gpus::Source>)> = None;
    let (mut next_system, mut next_gpu) = (Instant::now(), Instant::now());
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
                ]
                .into_iter()
                .flatten()
                .min();
                let now = Instant::now();
                match due {
                    Some(at) if at <= now => {
                        let fresh = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < DETAILS);
                        break (s.wanted, (fresh(s.system_details), fresh(s.gpu_details)));
                    }
                    _ => guard = sync::wait(&CHANGED, guard, due.map(|at| at - now)),
                }
            }
        };
        let now = Instant::now();
        if let Some(pace) = wanted.system.filter(|_| next_system <= now) {
            let reading = read_system(details.0);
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
            let figures = (source.as_mut()).and_then(|(_, s)| s.as_mut()?.read(details.1));
            with(|s| s.gpu.feed(figures));
            next_gpu = now + pace;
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
}

/// The GPU's figures so far.
#[derive(Debug, Default)]
struct Gpu {
    now: Option<Figures>,
    tried: bool,
    history: VecDeque<(f32, f32)>,
    /// As the system's.
    taken: u64,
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
}

/// The last `n` of `kept`, `None` before the first.
fn last(kept: &VecDeque<(f32, f32)>, n: usize) -> Vec<Option<(f32, f32)>> {
    let have = kept.len().min(n);
    std::iter::repeat_n(None, n - have)
        .chain(kept.iter().skip(kept.len() - have).copied().map(Some))
        .collect()
}

/// The system's figures now, with the last `n` readings.
pub(super) fn system(n: usize) -> SystemReading {
    with(|s| SystemReading {
        model: s.system.model.clone(),
        history: last(&s.system.history, n),
        taken: s.system.taken,
        ..s.system.now.clone()
    })
}

/// The GPU's figures now, with the last `n` readings.
pub(super) fn gpu(n: usize) -> GpuReading {
    with(|s| GpuReading {
        figures: s.gpu.now.clone(),
        tried: s.gpu.tried,
        history: last(&s.gpu.history, n),
        taken: s.gpu.taken,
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
    fn history_keeps_the_last_readings_and_pads_the_start() {
        let kept: VecDeque<(f32, f32)> = (0..KEPT + 10).map(|i| (i as f32, 0.0)).collect();
        let mut kept = kept;
        while kept.len() > KEPT {
            kept.pop_front();
        }
        let shown = last(&kept, 3);
        assert_eq!(
            shown,
            [
                Some(((KEPT + 7) as f32, 0.0)),
                Some(((KEPT + 8) as f32, 0.0)),
                Some(((KEPT + 9) as f32, 0.0))
            ]
        );
        let few: VecDeque<(f32, f32)> = [(1.0, 2.0)].into();
        assert_eq!(last(&few, 3), [None, None, Some((1.0, 2.0))]);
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
}
