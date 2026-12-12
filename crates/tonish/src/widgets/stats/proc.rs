//! The system's figures as the kernel keeps them in `/proc` and `/sys`,
//! read from their text, so that the readings are tested without them.

use std::collections::HashMap;
use std::path::Path;

/// A CPU's time since boot in its states, as `/proc/stat` counts it: the
/// idle part, waiting for disks too, and all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Ticks {
    pub idle: u64,
    pub total: u64,
}

impl Ticks {
    /// The share of the time from `before` to `self` the CPU was busy,
    /// from 0 to 1, or 0 where no time passed.
    pub fn busy_since(self, before: Ticks) -> f32 {
        let total = self.total.saturating_sub(before.total);
        let idle = self.idle.saturating_sub(before.idle);
        if total == 0 {
            0.0
        } else {
            (total.saturating_sub(idle)) as f32 / total as f32
        }
    }
}

/// The CPUs' ticks in `/proc/stat`: all of them together, then each.
pub(super) fn ticks(stat: &str) -> (Ticks, Vec<Ticks>) {
    let mut all = Ticks::default();
    let mut each = Vec::new();
    for line in stat.lines().take_while(|l| l.starts_with("cpu")) {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap_or("");
        let v: Vec<u64> = words.filter_map(|w| w.parse().ok()).collect();
        // user nice system idle iowait irq softirq steal; guest and
        // guest_nice are in user and nice already.
        let total = v.iter().take(8).sum();
        let idle = v.get(3).copied().unwrap_or(0) + v.get(4).copied().unwrap_or(0);
        let t = Ticks { idle, total };
        if name == "cpu" {
            all = t;
        } else {
            each.push(t);
        }
    }
    (all, each)
}

/// The memory as `/proc/meminfo` has it, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Memory {
    pub total: u64,
    /// What programs could take without swapping, the kernel's estimate.
    pub available: u64,
    /// The page cache and the buffers, which the kernel gives back as
    /// programs need it.
    pub cached: u64,
    pub swap_total: u64,
    pub swap_free: u64,
}

impl Memory {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }

    /// The share in use, from 0 to 1.
    pub fn share(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.used() as f32 / self.total as f32
        }
    }

    pub fn swap_used(&self) -> u64 {
        self.swap_total.saturating_sub(self.swap_free)
    }
}

pub(crate) fn memory(meminfo: &str) -> Memory {
    let get = |key: &str| -> u64 {
        (meminfo.lines())
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
            .and_then(|v| v.split_whitespace().next()?.parse().ok())
            .map_or(0, |kib: u64| kib * 1024)
    };
    Memory {
        total: get("MemTotal"),
        available: get("MemAvailable"),
        cached: get("Cached") + get("Buffers"),
        swap_total: get("SwapTotal"),
        swap_free: get("SwapFree"),
    }
}

/// The load averages over 1, 5 and 15 minutes in `/proc/loadavg`, and the
/// tasks running and in all.
pub(super) fn load(loadavg: &str) -> ([f32; 3], (u32, u32)) {
    let w: Vec<&str> = loadavg.split_whitespace().collect();
    let avg = |i: usize| w.get(i).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let tasks = (w.get(3))
        .and_then(|t| t.split_once('/'))
        .and_then(|(r, all)| Some((r.parse().ok()?, all.parse().ok()?)))
        .unwrap_or((0, 0));
    ([avg(0), avg(1), avg(2)], tasks)
}

/// The seconds since boot in `/proc/uptime`.
pub(crate) fn uptime(text: &str) -> u64 {
    (text.split_whitespace().next())
        .and_then(|s| s.parse::<f64>().ok())
        .map_or(0, |s| s as u64)
}

/// The CPU's name, as `/proc/cpuinfo` gives its first.
pub(crate) fn model(cpuinfo: &str) -> String {
    (cpuinfo.lines())
        .find_map(|l| l.strip_prefix("model name")?.split_once(':'))
        .map_or_else(String::new, |(_, name)| {
            name.split_whitespace().collect::<Vec<_>>().join(" ")
        })
}

/// The CPUs' clocks, averaged, in MHz, as each core's cpufreq says, under
/// `root`, `/sys/devices/system/cpu` but in tests. None without cpufreq.
pub(super) fn frequency(root: &Path) -> Option<f32> {
    let entries = std::fs::read_dir(root).ok()?;
    let khz: Vec<f32> = (entries.flatten())
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.strip_prefix("cpu")
                .is_some_and(|n| n.parse::<u32>().is_ok())
        })
        .filter_map(|e| std::fs::read_to_string(e.path().join("cpufreq/scaling_cur_freq")).ok())
        .filter_map(|t| t.trim().parse().ok())
        .collect();
    (!khz.is_empty()).then(|| khz.iter().sum::<f32>() / khz.len() as f32 / 1000.0)
}

/// The CPU's temperature in °C, from the hwmon under `root`,
/// `/sys/class/hwmon` but in tests, of AMD's k10temp or Intel's coretemp:
/// their first input, Tctl or the package's.
pub(crate) fn temperature(root: &Path) -> Option<f32> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter()
        .find(|d| {
            std::fs::read_to_string(d.join("name"))
                .is_ok_and(|n| matches!(n.trim(), "k10temp" | "coretemp" | "zenpower"))
        })
        .and_then(|d| std::fs::read_to_string(d.join("temp1_input")).ok())
        .and_then(|t| t.trim().parse::<f32>().ok())
        .map(|milli| milli / 1000.0)
}

/// A process's name and its time on the CPUs since it started, in clock
/// ticks, as its `/proc/<pid>/stat` has them: the name in parentheses as
/// field 2, which may hold spaces and parentheses itself, and so ends at
/// the last `)`; and the time in user and kernel mode, `utime` and `stime`,
/// as fields 14 and 15 (`proc_pid_stat(5)`). The name is the one `comm`
/// holds, cut to 15 bytes alike.
pub(super) fn process_ticks(stat: &str) -> Option<(&str, u64)> {
    let (front, rest) = stat.rsplit_once(')')?;
    let (_, name) = front.split_once('(')?;
    // From field 3, the state, on.
    let mut fields = rest.split_whitespace().skip(14 - 3);
    let mut next = || fields.next()?.parse::<u64>().ok();
    let (user, kernel) = (next()?, next()?);
    Some((name, user + kernel))
}

/// Each process under `proc`, `/proc` but in tests, by its pid, with its
/// name and its ticks as [`process_ticks`] reads them. Every process's
/// `stat` can be read, whoever runs it, unlike its `io`.
pub(super) fn processes(proc: &Path) -> HashMap<u32, (String, u64)> {
    let entries = std::fs::read_dir(proc).into_iter().flatten().flatten();
    (entries.filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok()))
        .filter_map(|pid| {
            let text = std::fs::read_to_string(proc.join(pid.to_string()).join("stat")).ok()?;
            let (name, ticks) = process_ticks(&text)?;
            Some((pid, (name.to_owned(), ticks)))
        })
        .collect()
}

/// The process whose ticks grew the most from `before` to `now`, each a
/// reading of [`processes`], by its name, with its share of `total`, the
/// ticks every CPU counted between the two, as the CPU's share busy is of
/// them. A process new since `before` counts from its next reading, and
/// none that took no time is the busiest.
pub(super) fn busiest(
    now: &HashMap<u32, (String, u64)>,
    before: &HashMap<u32, (String, u64)>,
    total: u64,
) -> Option<(String, f32)> {
    let (name, grew) = (now.iter())
        .filter_map(|(pid, (name, ticks))| {
            let (_, was) = before.get(pid)?;
            Some((name, ticks.saturating_sub(*was)))
        })
        .filter(|&(_, grew)| grew > 0)
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))?;
    let share = if total == 0 {
        0.0
    } else {
        (grew as f32 / total as f32).min(1.0)
    };
    Some((name.clone(), share))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::Folder;

    const STAT: &str = "\
cpu  100 0 50 800 50 0 0 0 0 0
cpu0 60 0 20 400 20 0 0 0 0 0
cpu1 40 0 30 400 30 0 0 0 0 0
intr 12345
";

    #[test]
    fn the_cpus_ticks_count_waiting_for_disks_as_idle() {
        let (all, each) = ticks(STAT);
        assert_eq!(
            all,
            Ticks {
                idle: 850,
                total: 1000
            }
        );
        assert_eq!(each.len(), 2);
        assert_eq!(
            each[1],
            Ticks {
                idle: 430,
                total: 500
            }
        );
        let later = Ticks {
            idle: 900,
            total: 1200,
        };
        assert_eq!(later.busy_since(all), 0.75);
        assert_eq!(all.busy_since(all), 0.0, "no time passed");
    }

    #[test]
    fn the_memory_in_use_is_what_programs_could_not_take() {
        let m = memory(
            "MemTotal:       32000 kB\nMemFree:  1000 kB\nMemAvailable:   24000 kB\n\
             Buffers:  500 kB\nCached:   7500 kB\nSwapCached: 9 kB\n\
             SwapTotal:  8000 kB\nSwapFree:  6000 kB\n",
        );
        assert_eq!(m.total, 32000 * 1024);
        assert_eq!(m.used(), 8000 * 1024);
        assert_eq!(m.share(), 0.25);
        assert_eq!(m.cached, 8000 * 1024, "the cache, not SwapCached");
        assert_eq!(m.swap_used(), 2000 * 1024);
        assert_eq!(memory("").share(), 0.0);
    }

    #[test]
    fn the_load_and_the_tasks_come_from_loadavg() {
        let (avg, tasks) = load("1.25 0.90 0.80 3/1234 56789\n");
        assert_eq!(avg, [1.25, 0.9, 0.8]);
        assert_eq!(tasks, (3, 1234));
        assert_eq!(load(""), ([0.0; 3], (0, 0)));
        assert_eq!(uptime("12345.67 99999.00\n"), 12345);
    }

    #[test]
    fn the_model_is_the_first_cpu_s_without_its_padding() {
        let info = "processor\t: 0\nmodel name\t: AMD Ryzen 9  7950X 16-Core Processor\n";
        assert_eq!(model(info), "AMD Ryzen 9 7950X 16-Core Processor");
        assert_eq!(model(""), "");
    }

    #[test]
    fn the_clock_averages_every_core_and_the_temperature_is_the_cpu_s() {
        let folder = Folder::new("stats-sys");
        let cpus = folder.path().join("cpu");
        for (core, khz) in [("cpu0", "3000000"), ("cpu1", "5000000")] {
            fs::create_dir_all(cpus.join(core).join("cpufreq")).unwrap();
            fs::write(cpus.join(core).join("cpufreq/scaling_cur_freq"), khz).unwrap();
        }
        fs::create_dir_all(cpus.join("cpufreq")).unwrap();
        assert_eq!(frequency(&cpus), Some(4000.0));
        assert_eq!(frequency(&folder.path().join("none")), None);
        let hwmon = folder.path().join("hwmon");
        for (dir, name, milli) in [("hwmon0", "nvme", "40000"), ("hwmon1", "k10temp", "61500")] {
            fs::create_dir_all(hwmon.join(dir)).unwrap();
            fs::write(hwmon.join(dir).join("name"), format!("{name}\n")).unwrap();
            fs::write(hwmon.join(dir).join("temp1_input"), milli).unwrap();
        }
        assert_eq!(temperature(&hwmon), Some(61.5));
    }

    /// A process's `stat` line as the kernel writes it, with `user` and
    /// `kernel` ticks as fields 14 and 15, and its children's after them,
    /// which the busiest process leaves out.
    fn stat(pid: u32, name: &str, user: u64, kernel: u64) -> String {
        format!(
            "{pid} ({name}) S 1 {pid} {pid} 0 -1 4194560 812 0 0 0 {user} {kernel} 999 999 20 0 1 0 4410 1 2\n"
        )
    }

    /// Its name ends at the last parenthesis, past those and the spaces
    /// it holds itself.
    #[test]
    fn a_process_s_name_may_hold_parentheses_and_its_ticks_are_user_and_kernel() {
        let text = stat(42, "Web Content (x) y", 150, 30);
        assert_eq!(process_ticks(&text), Some(("Web Content (x) y", 180)));
        assert_eq!(process_ticks("42 (cut short) S 1 2"), None);
        assert_eq!(process_ticks("no name at all"), None);
    }

    /// Of every process under the folder, by the ticks it took between two
    /// readings, of the ticks every CPU counted: not a process that only
    /// started since the first, nor one that took no time.
    #[test]
    fn the_busiest_process_is_the_one_whose_ticks_grew_most_as_a_share_of_the_cpu() {
        let folder = Folder::new("stats-processes");
        let write = |listed: &[(u32, &str, u64, u64)]| {
            for &(pid, name, user, kernel) in listed {
                let dir = folder.path().join(pid.to_string());
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("stat"), stat(pid, name, user, kernel)).unwrap();
            }
            processes(folder.path())
        };
        fs::create_dir_all(folder.path().join("self")).unwrap();
        let before = write(&[
            (1, "systemd", 50, 50),
            (7, "strata-host", 1000, 200),
            (9, "idle", 5, 5),
        ]);
        assert_eq!(before.len(), 3, "the pids alone");
        let now = write(&[
            (1, "systemd", 51, 50),
            (7, "strata-host", 1200, 270),
            (9, "idle", 5, 5),
            (12, "new", 9000, 0),
        ]);
        assert_eq!(
            busiest(&now, &before, 1000),
            Some(("strata-host".into(), 0.27))
        );
        assert_eq!(busiest(&now, &now, 1000), None, "none took any time");
        assert_eq!(busiest(&now, &before, 0), Some(("strata-host".into(), 0.0)));
    }
}
