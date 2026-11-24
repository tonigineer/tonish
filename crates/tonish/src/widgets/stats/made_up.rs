//! Made-up readings for the tests, which must not read the machine they
//! run on: they would differ from run to run, and a GPU's library takes
//! long to load. Smooth waves, so that they move as figures do, the same
//! at the same time.

use super::gpus::{Details, Figures};
use super::proc::Memory;
use super::{GpuReading, SystemReading};

const GIB: u64 = 1 << 30;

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
            history: history(t, n, apart, at),
            taken: taken(t, apart),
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
        }
    }
}
