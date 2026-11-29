//! The GPU's figures, from NVIDIA's NVML or amdgpu's files in sysfs.
//!
//! NVML is loaded when the widget first needs it rather than linked, as
//! EGL is, so that tonish runs where there is none, and it is asked
//! directly: `nvidia-smi` would be a process to start at every reading.

use std::ffi::{c_char, c_uint, c_ulonglong, c_void};
use std::path::{Path, PathBuf};

use libloading::Library;
use tracing::debug;

/// What a reading of the GPU gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Figures {
    pub name: String,
    /// The share of the last while the GPU was busy, from 0 to 1.
    pub usage: f32,
    /// Its memory in use and in all, in bytes.
    pub used: u64,
    pub total: u64,
    pub details: Details,
}

/// What a reading gives besides, while the panel shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Details {
    /// In °C.
    pub temperature: Option<f32>,
    /// What it draws and may draw, in watts.
    pub power: Option<f32>,
    pub limit: Option<f32>,
    /// Its cores' and its memory's clocks, in MHz.
    pub clock: Option<u32>,
    pub memory_clock: Option<u32>,
    /// The fan's speed, from 0 to 1.
    pub fan: Option<f32>,
    /// The programs with memory on it, by name, the most first.
    pub processes: Vec<(String, u64)>,
}

/// Where the figures come from.
pub(super) enum Source {
    Nvml(Nvml, *mut c_void),
    Amd(PathBuf),
}

// SAFETY: NVML's handles may be used from any thread, and only the
// sampling thread holds the source.
unsafe impl Send for Source {}

/// GPU number `device`: NVIDIA's, by NVML's count, or else amdgpu's, by
/// their cards' numbers. None where neither has it.
pub(super) fn open(device: usize) -> Option<Source> {
    if let Some(nvml) = Nvml::load() {
        match nvml.device(device) {
            Some(handle) => return Some(Source::Nvml(nvml, handle)),
            None => debug!(device, "NVML has no such GPU"),
        }
    }
    amd_cards(Path::new("/sys/class/drm"))
        .into_iter()
        .nth(device)
        .map(Source::Amd)
}

impl Source {
    /// The figures now, the details too where `details`.
    pub fn read(&mut self, details: bool) -> Option<Figures> {
        match self {
            Source::Nvml(nvml, handle) => nvml.read(*handle, details),
            Source::Amd(dir) => amd(dir, details),
        }
    }
}

// ── NVML ─────────────────────────────────────────────────────────────────────

const SUCCESS: c_uint = 0;
const NOT_FOUND: c_uint = 6;
const INSUFFICIENT_SIZE: c_uint = 7;
const TEMPERATURE_GPU: c_uint = 0;
const CLOCK_GRAPHICS: c_uint = 0;
const CLOCK_MEM: c_uint = 2;

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
#[derive(Default)]
struct Memory {
    total: c_ulonglong,
    free: c_ulonglong,
    used: c_ulonglong,
}

/// nvmlProcessInfo_t, which the `_v3` calls fill.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Process {
    pid: c_uint,
    used: c_ulonglong,
    gpu_instance: c_uint,
    compute_instance: c_uint,
}

/// nvmlProcessUtilizationSample_t: a process's share of the GPU over one
/// of NVML's samples, in percent.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessSample {
    pid: c_uint,
    time: c_ulonglong,
    sm: c_uint,
    mem: c_uint,
    enc: c_uint,
    dec: c_uint,
}

type Device = *mut c_void;

pub(super) struct Nvml {
    // Holds the library the functions below are in.
    _lib: Library,
    shutdown: unsafe extern "C" fn() -> c_uint,
    count: unsafe extern "C" fn(*mut c_uint) -> c_uint,
    handle: unsafe extern "C" fn(c_uint, *mut Device) -> c_uint,
    name: unsafe extern "C" fn(Device, *mut c_char, c_uint) -> c_uint,
    utilization: unsafe extern "C" fn(Device, *mut Utilization) -> c_uint,
    memory: unsafe extern "C" fn(Device, *mut Memory) -> c_uint,
    temperature: unsafe extern "C" fn(Device, c_uint, *mut c_uint) -> c_uint,
    power: unsafe extern "C" fn(Device, *mut c_uint) -> c_uint,
    limit: unsafe extern "C" fn(Device, *mut c_uint) -> c_uint,
    clock: unsafe extern "C" fn(Device, c_uint, *mut c_uint) -> c_uint,
    fan: unsafe extern "C" fn(Device, *mut c_uint) -> c_uint,
    graphics: unsafe extern "C" fn(Device, *mut c_uint, *mut Process) -> c_uint,
    compute: unsafe extern "C" fn(Device, *mut c_uint, *mut Process) -> c_uint,
    /// Each process's share, which older drivers lack.
    shares: Option<
        unsafe extern "C" fn(Device, *mut ProcessSample, *mut c_uint, c_ulonglong) -> c_uint,
    >,
}

impl Nvml {
    /// NVML started, or None where its library or its driver is missing.
    fn load() -> Option<Self> {
        // SAFETY: loading NVML runs no code of its own beyond what the
        // driver's library does to load.
        let lib = unsafe { Library::new("libnvidia-ml.so.1") }
            .inspect_err(|e| debug!("no NVML: {e}"))
            .ok()?;
        macro_rules! get {
            ($name:literal) => {
                // SAFETY: each symbol has the type NVML's header gives it.
                *unsafe { lib.get($name) }.ok()?
            };
        }
        let init: unsafe extern "C" fn() -> c_uint = get!(b"nvmlInit_v2\0");
        let nvml = Self {
            shutdown: get!(b"nvmlShutdown\0"),
            count: get!(b"nvmlDeviceGetCount_v2\0"),
            handle: get!(b"nvmlDeviceGetHandleByIndex_v2\0"),
            name: get!(b"nvmlDeviceGetName\0"),
            utilization: get!(b"nvmlDeviceGetUtilizationRates\0"),
            memory: get!(b"nvmlDeviceGetMemoryInfo\0"),
            temperature: get!(b"nvmlDeviceGetTemperature\0"),
            power: get!(b"nvmlDeviceGetPowerUsage\0"),
            limit: get!(b"nvmlDeviceGetEnforcedPowerLimit\0"),
            clock: get!(b"nvmlDeviceGetClockInfo\0"),
            fan: get!(b"nvmlDeviceGetFanSpeed\0"),
            graphics: get!(b"nvmlDeviceGetGraphicsRunningProcesses_v3\0"),
            compute: get!(b"nvmlDeviceGetComputeRunningProcesses_v3\0"),
            // SAFETY: as each above.
            shares: unsafe { lib.get(b"nvmlDeviceGetProcessUtilization\0") }
                .ok()
                .map(|f| *f),
            _lib: lib,
        };
        // SAFETY: as declared; NVML counts its inits, which `Drop` ends.
        let ok = unsafe { init() } == SUCCESS;
        if !ok {
            // Dropped, it shuts down an NVML that did not start, which NVML
            // takes as nothing to do.
            debug!("NVML does not start, as without NVIDIA's driver");
            return None;
        }
        Some(nvml)
    }

    fn device(&self, index: usize) -> Option<Device> {
        let mut n = 0;
        // SAFETY: NVML writes one count.
        if unsafe { (self.count)(&mut n) } != SUCCESS || index >= n as usize {
            return None;
        }
        let mut handle = std::ptr::null_mut();
        // SAFETY: NVML writes one handle for an index below its count.
        (unsafe { (self.handle)(index as c_uint, &mut handle) } == SUCCESS).then_some(handle)
    }

    fn read(&self, d: Device, details: bool) -> Option<Figures> {
        // SAFETY for every call below: `d` is a handle NVML gave, and each
        // writes only what its pointer is to, as declared.
        let mut u = Utilization::default();
        let mut m = Memory::default();
        unsafe {
            if (self.utilization)(d, &mut u) != SUCCESS || (self.memory)(d, &mut m) != SUCCESS {
                return None;
            }
        }
        let mut name = [0 as c_char; 96];
        // SAFETY: as above, at most the buffer's length, ended by a nul.
        let named = unsafe { (self.name)(d, name.as_mut_ptr(), name.len() as c_uint) } == SUCCESS;
        let name = if named {
            let bytes: Vec<u8> = name
                .iter()
                .take_while(|&&c| c != 0)
                .map(|&c| c as u8)
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            "NVIDIA GPU".into()
        };
        let one = |f: &dyn Fn(&mut c_uint) -> c_uint| {
            let mut v = 0;
            (f(&mut v) == SUCCESS).then_some(v)
        };
        let details = if details {
            Details {
                temperature: one(&|v| unsafe { (self.temperature)(d, TEMPERATURE_GPU, v) })
                    .map(|c| c as f32),
                power: one(&|v| unsafe { (self.power)(d, v) }).map(|mw| mw as f32 / 1000.0),
                limit: one(&|v| unsafe { (self.limit)(d, v) }).map(|mw| mw as f32 / 1000.0),
                clock: one(&|v| unsafe { (self.clock)(d, CLOCK_GRAPHICS, v) }),
                memory_clock: one(&|v| unsafe { (self.clock)(d, CLOCK_MEM, v) }),
                fan: one(&|v| unsafe { (self.fan)(d, v) }).map(|p| p as f32 / 100.0),
                processes: named_processes(&self.processes(d)),
            }
        } else {
            Details::default()
        };
        Some(Figures {
            name,
            usage: u.gpu as f32 / 100.0,
            used: m.used,
            total: m.total,
            details,
        })
    }

    /// The processes with memory on the GPU, for graphics or compute, each
    /// once, with its memory.
    fn processes(&self, d: Device) -> Vec<(u32, u64)> {
        let mut all: Vec<(u32, u64)> = Vec::new();
        for list in [self.graphics, self.compute] {
            // Asked with no room first, which says how much it needs; a
            // few more, for processes that start in between.
            let mut n: c_uint = 0;
            // SAFETY: with a count of 0, NVML writes only the count.
            let first = unsafe { list(d, &mut n, std::ptr::null_mut()) };
            if first != INSUFFICIENT_SIZE && first != SUCCESS {
                continue;
            }
            let mut infos = vec![Process::default(); n as usize + 8];
            let mut n = infos.len() as c_uint;
            // SAFETY: NVML writes at most `n` infos into room for `n`.
            if unsafe { list(d, &mut n, infos.as_mut_ptr()) } != SUCCESS {
                continue;
            }
            for p in &infos[..(n as usize).min(infos.len())] {
                match all.iter_mut().find(|(pid, _)| *pid == p.pid) {
                    Some((_, used)) => *used = (*used).max(p.used),
                    None => all.push((p.pid, p.used)),
                }
            }
        }
        all
    }
}

impl Nvml {
    /// Process `pid`'s share of the GPU over NVML's samples since `since`,
    /// in its microseconds, and when the newest of them was. None where
    /// the driver can't tell.
    fn share(&self, d: Device, pid: u32, since: u64) -> Option<(f32, u64)> {
        let shares = self.shares?;
        let mut n: c_uint = 0;
        // SAFETY: with no room, NVML writes only the count.
        let first = unsafe { shares(d, std::ptr::null_mut(), &mut n, since) };
        match first {
            // No process used the GPU since: none of it is tonish's.
            NOT_FOUND => return Some((0.0, since)),
            SUCCESS | INSUFFICIENT_SIZE => {}
            _ => return None,
        }
        // Room for the samples NVML takes between the two calls, as for
        // the processes.
        let mut samples = vec![ProcessSample::default(); n as usize + 8];
        let mut n = samples.len() as c_uint;
        // SAFETY: NVML writes at most `n` samples into room for `n`.
        if unsafe { shares(d, samples.as_mut_ptr(), &mut n, since) } != SUCCESS {
            return Some((0.0, since));
        }
        let samples = &samples[..(n as usize).min(samples.len())];
        let newest = samples.iter().map(|s| s.time).max().unwrap_or(since);
        let mine: Vec<f32> = (samples.iter())
            .filter(|s| s.pid == pid)
            .map(|s| s.sm as f32)
            .collect();
        let share = if mine.is_empty() {
            0.0
        } else {
            mine.iter().sum::<f32>() / mine.len() as f32 / 100.0
        };
        Some((share, newest))
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        // SAFETY: as declared, once for the one init.
        unsafe { (self.shutdown)() };
    }
}

// ── tonish's own use ─────────────────────────────────────────────────────────

/// What tonish's own process takes of the GPU, for the figures it shows
/// of itself: its share of the GPU's time since the last reading, and its
/// memory there.
pub(crate) struct Own {
    nvml: Option<(Nvml, Device)>,
    /// The time of the newest of NVML's samples read, in its
    /// microseconds.
    since: u64,
    /// When the kernel's counters were read last, and the GPU's time in
    /// nanoseconds they gave then.
    counted: Option<(std::time::Instant, u64)>,
}

// SAFETY: as for `Source`: NVML's handles may be used from any thread.
unsafe impl Send for Own {}

impl Own {
    /// NVIDIA's NVML where it starts, or else the kernel's counters.
    pub(crate) fn open() -> Self {
        let nvml = Nvml::load().and_then(|n| n.device(0).map(|d| (n, d)));
        Self {
            nvml,
            since: 0,
            counted: None,
        }
    }

    /// The share, from 0 to 1, and the bytes; none where neither NVML nor
    /// the kernel counts the process's use.
    pub(crate) fn read(&mut self) -> Option<(f32, u64)> {
        let pid = std::process::id();
        if let Some((nvml, d)) = &self.nvml {
            let (share, newest) = nvml.share(*d, pid, self.since)?;
            self.since = newest;
            let memory = (nvml.processes(*d).into_iter())
                .find(|(p, _)| *p == pid)
                .map_or(0, |(_, used)| if used == u64::MAX { 0 } else { used });
            return Some((share, memory));
        }
        // amdgpu's, i915's and others': the GPU's time each of the
        // process's files has taken, and its memory, in /proc.
        let (busy, memory) = fdinfo(Path::new("/proc/self/fdinfo"))?;
        let now = std::time::Instant::now();
        let share = match self.counted {
            Some((then, before)) => {
                let ns = now.duration_since(then).as_nanos().max(1) as f32;
                ((busy.saturating_sub(before)) as f32 / ns).clamp(0.0, 1.0)
            }
            None => 0.0,
        };
        self.counted = Some((now, busy));
        Some((share, memory))
    }
}

/// The GPU's time in nanoseconds, every engine and client together, and
/// the bytes in video memory, that the process's files in `dir` count by
/// the kernel's DRM usage stats; none without any.
fn fdinfo(dir: &Path) -> Option<(u64, u64)> {
    // A file opened again counts for the client it was opened for, once.
    let mut clients = std::collections::HashMap::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        if let Some((client, usage)) = drm_usage(&text) {
            clients.insert(client, usage);
        }
    }
    (!clients.is_empty())
        .then(|| (clients.values()).fold((0, 0), |(busy, memory), (b, m)| (busy + b, memory + m)))
}

/// What one file's fdinfo says of the GPU: the client it counts for, the
/// GPU's time on every engine, and the bytes in video memory. Drivers that
/// write both keys for memory count it once, as resident.
fn drm_usage(text: &str) -> Option<(u64, (u64, u64))> {
    let (mut client, mut busy) = (None, 0);
    let (mut resident, mut memory) = (None::<u64>, None::<u64>);
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let mut words = value.split_whitespace();
        let Some(n) = words.next().and_then(|n| n.parse::<u64>().ok()) else {
            continue;
        };
        let bytes = n * match words.next() {
            Some("KiB") => 1 << 10,
            Some("MiB") => 1 << 20,
            _ => 1,
        };
        match key {
            "drm-client-id" => client = Some(n),
            "drm-memory-vram" => *memory.get_or_insert(0) += bytes,
            k if k.starts_with("drm-engine-") && !k.starts_with("drm-engine-capacity-") => {
                busy += n;
            }
            k if k.starts_with("drm-resident-vram") => *resident.get_or_insert(0) += bytes,
            _ => {}
        }
    }
    Some((client?, (busy, resident.or(memory).unwrap_or(0))))
}

/// The processes `pids` by their names in /proc, the most memory first;
/// what NVML can't tell the memory of counts as none.
fn named_processes(pids: &[(u32, u64)]) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = (pids.iter())
        .map(|&(pid, used)| {
            let name = std::fs::read_to_string(format!("/proc/{pid}/comm"))
                .map_or_else(|_| format!("pid {pid}"), |n| n.trim().to_owned());
            // NVML's "not available".
            let used = if used == u64::MAX { 0 } else { used };
            (name, used)
        })
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

// ── amdgpu ───────────────────────────────────────────────────────────────────

/// The devices of amdgpu's cards under `drm`, `/sys/class/drm` but in
/// tests, in the order of their cards' numbers: those whose driver counts
/// how busy they are.
fn amd_cards(drm: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return Vec::new();
    };
    let mut cards: Vec<(u32, PathBuf)> = (entries.flatten())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let n = name.strip_prefix("card")?.parse().ok()?;
            let device = e.path().join("device");
            device
                .join("gpu_busy_percent")
                .is_file()
                .then_some((n, device))
        })
        .collect();
    cards.sort();
    cards.into_iter().map(|(_, d)| d).collect()
}

fn amd(dir: &Path, details: bool) -> Option<Figures> {
    let read = |name: &str| -> Option<u64> {
        std::fs::read_to_string(dir.join(name))
            .ok()?
            .trim()
            .parse()
            .ok()
    };
    let usage = read("gpu_busy_percent")? as f32 / 100.0;
    let name = std::fs::read_to_string(dir.join("product_name"))
        .map(|n| n.trim().to_owned())
        .ok()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "AMD GPU".into());
    let details = if details {
        let hwmon = (std::fs::read_dir(dir.join("hwmon")).ok())
            .and_then(|mut e| e.next())
            .and_then(Result::ok)
            .map(|e| e.path());
        let mon = |name: &str| -> Option<f32> {
            let text = std::fs::read_to_string(hwmon.as_ref()?.join(name)).ok()?;
            text.trim().parse().ok()
        };
        let power = mon("power1_average").or_else(|| mon("power1_input"));
        let fan = (mon("pwm1"))
            .zip(mon("pwm1_max"))
            .filter(|(_, most)| *most > 0.0)
            .map(|(pwm, most)| pwm / most);
        Details {
            temperature: mon("temp1_input").map(|m| m / 1000.0),
            power: power.map(|uw| uw / 1_000_000.0),
            limit: mon("power1_cap").map(|uw| uw / 1_000_000.0),
            clock: mon("freq1_input").map(|hz| (hz / 1_000_000.0).round() as u32),
            memory_clock: mon("freq2_input").map(|hz| (hz / 1_000_000.0).round() as u32),
            fan,
            processes: Vec::new(),
        }
    } else {
        Details::default()
    };
    Some(Figures {
        name,
        usage,
        used: read("mem_info_vram_used").unwrap_or(0),
        total: read("mem_info_vram_total").unwrap_or(0),
        details,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::Folder;

    fn card(drm: &Path, n: u32, files: &[(&str, &str)]) -> PathBuf {
        let device = drm.join(format!("card{n}/device"));
        fs::create_dir_all(device.join("hwmon/hwmon3")).unwrap();
        for (name, text) in files {
            fs::write(device.join(name), text).unwrap();
        }
        device
    }

    #[test]
    fn amdgpu_s_cards_are_those_that_count_how_busy_they_are_in_order() {
        let folder = Folder::new("gpus-drm");
        let drm = folder.path();
        let busy = [("gpu_busy_percent", "5")];
        let second = card(drm, 10, &busy);
        let first = card(drm, 2, &busy);
        card(drm, 1, &[("vendor", "0x10de")]);
        fs::create_dir_all(drm.join("card2-DP-1")).unwrap();
        assert_eq!(amd_cards(drm), [first, second]);
    }

    #[test]
    fn an_amd_card_s_figures_and_details_come_from_its_files() {
        let folder = Folder::new("gpus-amd");
        let dir = card(
            folder.path(),
            0,
            &[
                ("gpu_busy_percent", "42\n"),
                ("mem_info_vram_used", "2147483648\n"),
                ("mem_info_vram_total", "8589934592\n"),
                ("product_name", "Radeon RX 7800 XT\n"),
                ("hwmon/hwmon3/temp1_input", "55000\n"),
                ("hwmon/hwmon3/power1_average", "120500000\n"),
                ("hwmon/hwmon3/power1_cap", "263000000\n"),
                ("hwmon/hwmon3/freq1_input", "2400000000\n"),
                ("hwmon/hwmon3/pwm1", "102\n"),
                ("hwmon/hwmon3/pwm1_max", "255\n"),
            ],
        );
        let quick = amd(&dir, false).unwrap();
        assert_eq!(quick.name, "Radeon RX 7800 XT");
        assert_eq!(quick.usage, 0.42);
        assert_eq!((quick.used, quick.total), (2 << 30, 8 << 30));
        assert_eq!(quick.details, Details::default(), "no details unasked");
        let d = amd(&dir, true).unwrap().details;
        assert_eq!(d.temperature, Some(55.0));
        assert_eq!((d.power, d.limit), (Some(120.5), Some(263.0)));
        assert_eq!((d.clock, d.memory_clock), (Some(2400), None));
        assert_eq!(d.fan, Some(0.4));
    }

    #[test]
    fn a_card_without_its_figures_gives_none() {
        let folder = Folder::new("gpus-none");
        assert_eq!(amd(folder.path(), true), None);
    }

    #[test]
    fn processes_are_named_and_the_most_memory_first() {
        let me = std::process::id();
        let named = named_processes(&[(4_000_000, 10), (me, 20), (4_000_001, u64::MAX)]);
        assert_eq!(named[0].1, 20);
        assert!(!named[0].0.starts_with("pid"), "{named:?}");
        assert!(
            named
                .iter()
                .any(|(n, used)| n == "pid 4000001" && *used == 0)
        );
    }

    #[test]
    fn the_process_s_gpu_use_counts_each_client_once_and_its_memory_resident() {
        let folder = Folder::new("gpus-fdinfo");
        let dir = folder.path();
        let amd = "pos:\t0\ndrm-driver:\tamdgpu\ndrm-client-id:\t7\n\
                   drm-engine-gfx:\t1500 ns\ndrm-engine-compute:\t500 ns\n\
                   drm-engine-capacity-gfx:\t2\n\
                   drm-memory-vram:\t4096 KiB\ndrm-resident-vram:\t2 MiB\n";
        let intel = "drm-client-id: 9\ndrm-engine-render: 300 ns\n";
        // The same client's file opened again, and a file that is no GPU's.
        for (name, text) in [
            ("3", amd),
            ("4", amd),
            ("5", intel),
            ("6", "pos: 0\nflags: 02\n"),
        ] {
            fs::write(dir.join(name), text).unwrap();
        }
        assert_eq!(fdinfo(dir), Some((2300, 2 << 20)));
        assert_eq!(drm_usage(intel), Some((9, (300, 0))));
        let older = "drm-client-id: 1\ndrm-memory-vram: 8 KiB\n";
        assert_eq!(drm_usage(older), Some((1, (0, 8 << 10))));
        assert_eq!(fdinfo(&dir.join("none")), None);
        fs::remove_file(dir.join("3")).unwrap();
        fs::remove_file(dir.join("4")).unwrap();
        fs::remove_file(dir.join("5")).unwrap();
        assert_eq!(fdinfo(dir), None, "no GPU's files");
    }
}
