//! Made-up readings for the tests, which must not read the machine they
//! run on: they would differ from run to run, and a GPU's library takes
//! long to load. Smooth waves, so that they move as figures do, the same
//! at the same time.

use super::disks::Space;
use super::gpus::{Details, Figures};
use super::proc::Memory;
use super::sample::{Drive, Filesystem, Program};
use super::{DisksReading, GpuReading, SystemReading};

const GIB: u64 = 1 << 30;
const MIB: f32 = (1 << 20) as f32;

/// A share between `low` and `high`, waving with time `t` at `rate`.
fn wave(t: f32, rate: f32, low: f32, high: f32) -> f32 {
    let s = (t * rate).sin() * 0.5 + 0.5;
    low + (high - low) * s
}

/// `n` readings up to `t`, `apart` seconds apart, of `at`.
fn history(
    t: f32,
    n: usize,
    apart: f32,
    at: impl Fn(f32) -> (f32, f32),
) -> Vec<Option<(f32, f32)>> {
    (0..n)
        .map(|i| Some(at(t - (n - 1 - i) as f32 * apart)))
        .collect()
}

/// The readings taken by `t`, `apart` seconds apart, the first at 0.
fn taken(t: f32, apart: f32) -> u64 {
    (t / apart).floor().max(0.0) as u64 + 1
}

impl SystemReading {
    /// The figures `t` seconds in, with `n` readings `apart` seconds apart.
    pub(crate) fn made_up(t: f32, n: usize, apart: f32) -> Self {
        let at = |t: f32| (wave(t, 0.9, 0.08, 0.62), wave(t, 0.15, 0.34, 0.42));
        let (cpu, mem) = at(t);
        let total = 32 * GIB;
        Self {
            read: true,
            model: "AMD Ryzen 9 7950X 16-Core Processor".into(),
            cpu,
            cores: (0..16)
                .map(|k| wave(t + k as f32 * 0.7, 1.3, 0.02, 0.95))
                .collect(),
            memory: Memory {
                total,
                available: total - (total as f32 * mem) as u64,
                cached: 9 * GIB,
                swap_total: 8 * GIB,
                swap_free: 7 * GIB,
            },
            load: [cpu * 16.0, 4.2, 3.9],
            frequency: Some(wave(t, 0.8, 3600.0, 5200.0)),
            temperature: Some(wave(t, 0.4, 48.0, 71.0)),
            busiest: Some(("strata-host".into(), cpu * 0.4)),
            history: history(t, n, apart, at),
            taken: taken(t, apart),
            at: None,
        }
    }
}

impl GpuReading {
    pub(crate) fn made_up(t: f32, n: usize, apart: f32) -> Self {
        let at = |t: f32| (wave(t, 0.7, 0.05, 0.88), wave(t, 0.12, 0.30, 0.38));
        let (usage, mem) = at(t);
        let total = 24 * GIB;
        Self {
            figures: Some(Figures {
                name: "NVIDIA GeForce RTX 4090".into(),
                usage,
                used: (total as f32 * mem) as u64,
                total,
                details: Details {
                    temperature: Some(wave(t, 0.4, 41.0, 66.0)),
                    power: Some(wave(t, 0.7, 30.0, 310.0)),
                    limit: Some(450.0),
                    clock: Some(wave(t, 0.7, 210.0, 2520.0) as u32),
                    memory_clock: Some(10501),
                    fan: Some(wave(t, 0.3, 0.0, 0.45)),
                    processes: vec![
                        ("firefox".into(), 1_610_612_736),
                        ("Hyprland".into(), 402_653_184),
                        ("tonish".into(), 104_857_600),
                    ],
                },
            }),
            tried: true,
            history: history(t, n, apart, at),
            taken: taken(t, apart),
            at: None,
        }
    }
}

impl DisksReading {
    /// This machine's three drives as they were when the widget was
    /// planned, `/` on the first 91% full, with a build's burst of reads
    /// and writes every half minute, which cargo reads and writes the most
    /// of, and the browser the rest.
    pub(crate) fn made_up(t: f32, n: usize, apart: f32) -> Self {
        let burst = |t: f32| (wave(t, 0.21, -8.0, 1.0)).max(0.0);
        let at = |t: f32| {
            let b = burst(t);
            (
                b * 180.0 * MIB + 40_000.0,
                b * 90.0 * MIB + wave(t, 1.7, 8_000.0, 60_000.0),
            )
        };
        let (read, written) = at(t);
        let history = history(t, n, apart, at);
        let top = |read: f32, written: f32| {
            let name = if read > 8.0 * MIB { "cargo" } else { "zen" };
            Program {
                name: name.into(),
                read: read * 0.7,
                written: written * 0.6,
            }
        };
        let space = |used: u64, available: u64| Space {
            used: used << 20,
            available: available << 20,
        };
        let filesystem = |point: &str, drive: &str, space| Filesystem {
            point: point.into(),
            drive: drive.into(),
            space,
        };
        let drive = |name: &str, model: &str, size: u64, share: f32, temperature: f32| Drive {
            name: name.into(),
            model: Some(model.into()),
            size,
            read: read * share,
            written: written * share,
            busy: (burst(t) * 0.8 + 0.01) * share,
            temperature: Some(temperature),
            limit: Some(80.85),
        };
        Self {
            read: true,
            tried: true,
            // In the order a reading has them: the drive holding `/` first,
            // and each drive's filesystems as they lie on it.
            filesystems: vec![
                filesystem("/boot", "nvme2n1", space(356, 4_753)),
                filesystem("/home", "nvme2n1", space(337_550, 139_700)),
                filesystem("/", "nvme2n1", space(1_183_550, 112_490)),
                filesystem("/data", "nvme0n1", space(460_350, 429_740)),
                filesystem("/scratch", "nvme1n1", space(432_150, 926_300)),
            ],
            drives: vec![
                drive(
                    "nvme2n1",
                    "Samsung SSD 990 EVO Plus 2TB",
                    2_000_398_934_016,
                    0.5,
                    37.85,
                ),
                Drive {
                    limit: None,
                    ..drive(
                        "nvme0n1",
                        "Samsung SSD 990 PRO 1TB",
                        1_000_204_886_016,
                        0.2,
                        36.85,
                    )
                },
                drive(
                    "nvme1n1",
                    "Samsung SSD 980 PRO 2TB",
                    2_000_398_934_016,
                    0.3,
                    46.85,
                ),
            ],
            programs: Some(
                [
                    ("cargo", 0.6, 0.7),
                    ("zen", 0.1, 0.2),
                    ("rust-analyzer", 0.05, 0.03),
                    ("vesktop", 0.02, 0.04),
                    ("nextcloud", 0.002, 0.01),
                    ("steam", 0.0, 0.008),
                ]
                .map(|(name, r, w)| Program {
                    name: name.into(),
                    read: read * r,
                    written: written * w,
                })
                .to_vec(),
            ),
            top_programs: (history.iter())
                .map(|h| h.map(|(read, written)| top(read, written)))
                .collect(),
            history,
            taken: taken(t, apart),
            at: None,
        }
    }
}
