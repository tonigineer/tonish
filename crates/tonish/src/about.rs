//! What the settings' About area shows of tonish as it runs: how it was
//! built, its frames and its memory, and the switches for drawing always
//! and the CPU alone. They live in statics, as the command line, the shell,
//! the launcher and the area all set or read them.

use std::collections::VecDeque;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::sync::lock;
use jiff::Timestamp;
use jiff::tz::TimeZone;

static DRAW_ALWAYS: AtomicBool = AtomicBool::new(false);
static CPU_ONLY: AtomicBool = AtomicBool::new(false);
static STARTED: OnceLock<Instant> = OnceLock::new();

/// Called once at the start with the command line's options. It also
/// starts the clock that [`running_for`] counts from.
pub fn set_options(options: engine::Options) {
    DRAW_ALWAYS.store(options.draw_always, Ordering::Relaxed);
    CPU_ONLY.store(options.gpu == engine::Gpu::Disabled, Ordering::Relaxed);
    started();
}

pub fn started() -> Instant {
    *STARTED.get_or_init(Instant::now)
}

pub fn draw_always() -> bool {
    DRAW_ALWAYS.load(Ordering::Relaxed)
}

pub fn cpu_only() -> bool {
    CPU_ONLY.load(Ordering::Relaxed)
}

pub fn set_draw_always(on: bool) {
    DRAW_ALWAYS.store(on, Ordering::Relaxed);
}

pub fn set_cpu_only(on: bool) {
    CPU_ONLY.store(on, Ordering::Relaxed);
}

#[derive(Clone, Debug, Default)]
pub struct Figures {
    pub fps: usize,
    pub frame_ms: f64,
    pub max_ms: f64,
    pub on: &'static str,
    pub gpu: Option<String>,
    /// tonish's own share of the GPU, from 0 to 1, and its bytes there.
    pub gpu_own: Option<(f32, u64)>,
    pub monitors: Vec<String>,
    pub mem: Mem,
}

/// Kibibytes, as /proc/self/status gives them. `tops` holds what makes up
/// the heap, the files and the shared memory, in that order, by name and
/// largest first.
#[derive(Clone, Debug, Default)]
pub struct Mem {
    pub rss: u64,
    pub anon: u64,
    pub file: u64,
    pub shmem: u64,
    pub peak: u64,
    pub virt: u64,
    pub swap: u64,
    pub tops: [Vec<(String, u64)>; 3],
}

impl Mem {
    pub fn read() -> Self {
        let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
        let smaps = fs::read_to_string("/proc/self/smaps").unwrap_or_default();
        Self::of(&status, &smaps)
    }

    fn of(status: &str, smaps: &str) -> Self {
        let get = |key: &str| {
            (status.lines())
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
                .unwrap_or(0)
        };
        Self {
            rss: get("VmRSS:"),
            anon: get("RssAnon:"),
            file: get("RssFile:"),
            shmem: get("RssShmem:"),
            peak: get("VmHWM:"),
            virt: get("VmSize:"),
            swap: get("VmSwap:"),
            tops: tops(smaps),
        }
    }
}

/// The kernel counts the pages written in a file's mapping as anonymous, so
/// each mapping's anonymous pages go to the heap, a file's under its name
/// with "(written)", and only the rest to the part [`classify`] gives it.
/// The sums come close to the parts /proc/self/status counts, not to the
/// byte, which is enough to name what is largest in each.
fn tops(text: &str) -> [Vec<(String, u64)>; 3] {
    use std::collections::HashMap;
    let mut parts: [HashMap<String, u64>; 3] = Default::default();
    let mut add = |part: usize, name: &str, kib: u64| {
        if kib > 0 {
            *parts[part].entry(name.to_owned()).or_default() += kib;
        }
    };
    let (mut path, mut rss, mut anon) = (String::new(), 0u64, 0u64);
    let flush = |path: &str, rss: u64, anon: u64, add: &mut dyn FnMut(usize, &str, u64)| {
        let (name, part) = classify(path);
        let heap = if path.is_empty() || path.starts_with('[') {
            name.clone()
        } else {
            format!("{name} (written)")
        };
        add(0, &heap, anon);
        if part != 0 {
            add(part, &name, rss.saturating_sub(anon));
        } else {
            add(0, &name, rss.saturating_sub(anon));
        }
    };
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or("");
        if first.contains('-') && first.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            flush(&path, rss, anon, &mut add);
            path = line
                .split_whitespace()
                .skip(5)
                .collect::<Vec<_>>()
                .join(" ");
            (rss, anon) = (0, 0);
        } else if first == "Rss:" {
            rss = words.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if first == "Anonymous:" {
            anon = words.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        }
    }
    flush(&path, rss, anon, &mut add);
    parts.map(|p| {
        let mut v: Vec<_> = p.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    })
}

/// A mapping's name as the area shows it, and its part: 0 the heap, 1 the
/// files, 2 shared.
fn classify(path: &str) -> (String, usize) {
    let path = path.trim_end_matches(" (deleted)");
    if path.is_empty() {
        return ("anonymous".into(), 0);
    }
    if let Some(inner) = path.strip_prefix('[').and_then(|p| p.strip_suffix(']')) {
        let name = inner.strip_prefix("anon:").unwrap_or(inner);
        return (name.into(), 0);
    }
    if let Some(name) = path.strip_prefix("/memfd:") {
        return (name.trim().into(), 2);
    }
    if path.starts_with("/dev/dri/") {
        return ("GPU buffers".into(), 2);
    }
    if path.starts_with("/dev/shm/") || path.starts_with("/SYSV") {
        return ("shared memory".into(), 2);
    }
    let base = path.rsplit('/').next().unwrap_or(path);
    // Libraries carry their version after .so, as libLLVM.so.21.1, or
    // before it after a dash, as libgallium-26.2.6-arch1.1.so, and the area
    // names them without it.
    let name = match base.find(".so") {
        Some(i) if base.starts_with("lib") => &base[..i],
        _ => base,
    };
    let name = (name.char_indices())
        .find(|&(i, c)| c == '-' && name[i + 1..].starts_with(|d: char| d.is_ascii_digit()))
        .map_or(name, |(i, _)| &name[..i]);
    (name.into(), 1)
}

static FIGURES: Mutex<Option<Figures>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub fps: f32,
    pub frame_ms: f32,
}

/// How often a sample is taken while the figures show, and how many are
/// kept: five minutes of them.
pub const EVERY: Duration = Duration::from_millis(500);
pub const KEPT: usize = 600;

/// The samples so far, kept as a reader keeps its readings, for the graphs
/// of the settings' About area.
#[derive(Clone, Debug, Default)]
pub struct Readings {
    /// Oldest first, [`KEPT`] at the most.
    pub kept: VecDeque<Sample>,
    /// The samples taken since tonish started, those let go of too, the
    /// newest the last of `kept`: a graph puts each in its column by its
    /// count.
    pub taken: u64,
    /// When the newest was taken, which a sliding graph slides its columns
    /// along from.
    pub at: Option<Instant>,
}

static READINGS: Mutex<Readings> = Mutex::new(Readings {
    kept: VecDeque::new(),
    taken: 0,
    at: None,
});

pub fn set_figures(f: Figures) {
    {
        let mut r = lock(&READINGS);
        r.kept.push_back(Sample {
            fps: f.fps as f32,
            frame_ms: if f.fps > 0 { f.frame_ms as f32 } else { 0.0 },
        });
        r.taken += 1;
        r.at = Some(Instant::now());
        while r.kept.len() > KEPT {
            r.kept.pop_front();
        }
    }
    *lock(&FIGURES) = Some(f);
}

pub fn readings() -> Readings {
    lock(&READINGS).clone()
}

pub fn figures() -> Figures {
    lock(&FIGURES).clone().unwrap_or_default()
}

/// A bit for each memory part the area shows opened. It is a static rather
/// than state of the settings' window, as the layout reads it where it has
/// a row alone to lay out.
static MEM_OPEN: AtomicU8 = AtomicU8::new(0);

pub fn mem_open(part: usize) -> bool {
    MEM_OPEN.load(Ordering::Relaxed) & (1 << part) != 0
}

pub fn toggle_mem(part: usize) {
    MEM_OPEN.fetch_xor(1 << part, Ordering::Relaxed);
}

pub fn piece_counts() -> [usize; 3] {
    let f = lock(&FIGURES);
    f.as_ref()
        .map_or([0; 3], |f| f.mem.tops.each_ref().map(Vec::len))
}

// ── Build ────────────────────────────────────────────────────────────────────

/// The commit tonish was built from, empty where git could not tell, and
/// whether the tracked files had changes on top of it.
pub fn commit_hash() -> (&'static str, bool) {
    (env!("TONISH_COMMIT"), env!("TONISH_DIRTY") == "true")
}

pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

pub fn commit() -> String {
    let commit = env!("TONISH_COMMIT");
    match (commit.is_empty(), env!("TONISH_DIRTY") == "true") {
        (true, _) => "unknown".into(),
        (false, true) => format!("{commit}, with changes"),
        (false, false) => commit.into(),
    }
}

pub fn built() -> String {
    let secs: i64 = env!("TONISH_BUILT").parse().unwrap_or(0);
    Timestamp::from_second(secs)
        .map(|t| t.to_zoned(TimeZone::system()))
        .map_or_else(
            |_| "unknown".into(),
            |z| z.strftime("%Y-%m-%d %H:%M").to_string(),
        )
}

pub fn profile() -> String {
    match env!("TONISH_PROFILE") {
        "release" => "release, optimised".into(),
        "debug" => "debug, unoptimised".into(),
        other => other.into(),
    }
}

pub fn running_for() -> String {
    crate::units::duration(started().elapsed().as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = "\
Name:\ttonish
VmHWM:\t   40000 kB
VmRSS:\t   30000 kB
RssAnon:\t   20000 kB
RssFile:\t    8000 kB
RssShmem:\t    2000 kB
VmSize:\t  900000 kB
";

    const SMAPS: &str = "\
55d0c0000000-55d0c0021000 rw-p 00000000 00:00 0                          [heap]
Rss:                 132 kB
Anonymous:           132 kB
7f0000000000-7f0000400000 r-xp 00000000 103:02 1234                     /usr/lib/libLLVM.so.21.1
Rss:                4000 kB
Anonymous:             0 kB
7f1000000000-7f1000100000 rw-p 00000000 103:02 1234                     /usr/lib/libLLVM.so.21.1
Rss:                1000 kB
Anonymous:           600 kB
7f2000000000-7f2000200000 rw-s 00000000 00:01 77                         /memfd:wayland-shm (deleted)
Rss:                2048 kB
Anonymous:             0 kB
7f3000000000-7f3000010000 rw-s 00000000 00:05 88                         /dev/dri/renderD128
Rss:                  64 kB
Anonymous:             0 kB
";

    #[test]
    fn the_memory_s_parts_come_from_status_and_its_pieces_from_smaps() {
        let m = Mem::of(STATUS, SMAPS);
        assert_eq!((m.rss, m.anon, m.file, m.shmem), (30000, 20000, 8000, 2000));
        assert_eq!((m.peak, m.virt, m.swap), (40000, 900000, 0));
        let [heap, files, shared] = m.tops;
        // A library's pages written in its mapping are counted as the heap's.
        assert_eq!(
            heap,
            [
                ("libLLVM (written)".to_owned(), 600),
                ("heap".to_owned(), 132)
            ]
        );
        assert_eq!(files, [("libLLVM".to_owned(), 4400)]);
        let shared_expected = [
            ("wayland-shm".to_owned(), 2048),
            ("GPU buffers".to_owned(), 64),
        ];
        assert_eq!(shared, shared_expected);
    }

    #[test]
    fn a_mapping_is_named_as_the_page_shows_it() {
        assert_eq!(classify(""), ("anonymous".into(), 0));
        assert_eq!(classify("[stack]"), ("stack".into(), 0));
        assert_eq!(classify("[anon:glibc malloc]"), ("glibc malloc".into(), 0));
        assert_eq!(classify("/memfd:pool (deleted)"), ("pool".into(), 2));
        assert_eq!(classify("/dev/dri/card1"), ("GPU buffers".into(), 2));
        assert_eq!(classify("/dev/shm/x"), ("shared memory".into(), 2));
        let gallium = "/usr/lib/libgallium-26.2.6-arch1.1.so";
        assert_eq!(classify(gallium), ("libgallium".into(), 1));
        assert_eq!(classify("/usr/bin/tonish"), ("tonish".into(), 1));
    }

    /// Counted from wherever the tests before left the count, which share
    /// the samples where they run in one process.
    #[test]
    fn the_samples_are_counted_and_the_oldest_go() {
        let before = readings().taken;
        for fps in 0..KEPT + 5 {
            set_figures(Figures {
                fps,
                frame_ms: 2.5,
                ..Figures::default()
            });
        }
        let r = readings();
        assert_eq!(r.taken, before + (KEPT + 5) as u64);
        assert_eq!(r.kept.len(), KEPT);
        let (oldest, newest) = (r.kept[0], r.kept[KEPT - 1]);
        assert_eq!((oldest.fps, newest.fps), (5.0, (KEPT + 4) as f32));
        assert_eq!(newest.frame_ms, 2.5);
        assert!(r.at.is_some_and(|at| at.elapsed() < Duration::from_secs(10)));
    }
}
