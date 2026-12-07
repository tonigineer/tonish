//! What a drive holds: its folders and the largest entries of each, counted
//! on a thread of its own from when its chart opens until it closes, and
//! kept no longer. A tree out of date would say less than one that takes a
//! moment.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, ReadDir};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use tracing::debug;

use super::disks::{self, Tree};
use crate::sync::{self, lock};

/// How many of a folder's entries are told apart, the largest; the rest are
/// summed. More would make slices too thin to press, and lines that make
/// the panel taller.
pub(super) const LARGEST: usize = 6;
/// A folder smaller than this, in bytes, is kept as its size alone: most
/// are, and what one holds is too little to look into.
const LEAST: u64 = 1 << 20;
/// How often the panel is told what was counted so far, which is also how
/// soon a count ends once its chart closed.
const TELL_EVERY: Duration = Duration::from_millis(100);
/// How many entries are counted between two looks at the clock.
const BETWEEN_LOOKS: u32 = 256;
/// The bytes in a block as `st_blocks` counts them, whatever the
/// filesystem's own are: `stat(3type)`.
const BLOCK: u64 = 512;

/// A folder, as far as it was counted.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Folder {
    /// In bytes, as it takes them on the drive, so that a file with holes
    /// counts for less than its length.
    pub size: u64,
    /// The largest first.
    pub largest: Vec<Entry>,
}

/// A file or a folder in a folder.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entry {
    pub name: String,
    pub size: u64,
    /// Which of the [`LARGEST`] it is, which no other has, and which it keeps
    /// for as long as it is among them, however many come before it, so that
    /// it keeps its colour as the count goes on.
    pub slot: usize,
    /// None for a file, for a folder too small to look into, and for one
    /// still being counted.
    pub folder: Option<Arc<Folder>>,
}

impl Folder {
    /// What is not among the largest, its own blocks too, or none where
    /// that is less than [`LEAST`], as where it is the folder's own blocks
    /// alone, which would read "0 MiB".
    pub fn other(&self) -> u64 {
        let largest: u64 = self.largest.iter().map(|e| e.size).sum();
        Some(self.size.saturating_sub(largest))
            .filter(|&o| o >= LEAST)
            .unwrap_or(0)
    }

    fn add(&mut self, name: &OsStr, size: u64, folder: Option<Arc<Folder>>) {
        self.size += size;
        if size == 0 {
            return;
        }
        let slot = if self.largest.len() < LARGEST {
            (0..LARGEST).find(|&s| self.largest.iter().all(|e| e.slot != s))
        } else if self.largest.last().is_some_and(|e| size > e.size) {
            self.largest.pop().map(|e| e.slot)
        } else {
            None
        };
        let Some(slot) = slot else {
            return;
        };
        let at = self.largest.partition_point(|e| e.size >= size);
        let entry = Entry {
            name: name.to_string_lossy().into_owned(),
            size,
            slot,
            folder,
        };
        self.largest.insert(at, entry);
    }
}

// ── What the panel shows ─────────────────────────────────────────────────────

/// The chart open, if one is. Kept apart from the widget, which is made
/// again for new settings, as the network's page is.
static CHART: Mutex<Option<Chart>> = Mutex::new(None);
/// Whether the chart's lines came or went since the shell last asked, which
/// grows or shrinks the open panel.
static CHANGED: AtomicBool = AtomicBool::new(false);

struct Chart {
    /// By its kernel name.
    drive: String,
    /// The count's thread holds it weakly, so that letting go of it here is
    /// what ends the count.
    found: Arc<Mutex<Found>>,
    /// The folders gone into, each in the one before, with their paths.
    within: Vec<(PathBuf, Arc<Folder>)>,
}

/// What a count has found so far.
#[derive(Debug, Default)]
struct Found {
    /// Where the drive's files are, or nothing where its mount points lie
    /// apart, which are then the entries of `all`, by their paths.
    top: PathBuf,
    all: Arc<Folder>,
    done: bool,
}

/// The folder the chart shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shown {
    /// By its kernel name.
    pub drive: String,
    /// None for the whole drive.
    pub path: Option<PathBuf>,
    pub folder: Arc<Folder>,
    /// How many folders down from the whole drive it is.
    pub deep: usize,
    /// Whether the whole drive was counted.
    pub done: bool,
}

pub(super) fn shown() -> Option<Shown> {
    let chart = lock(&CHART);
    let chart = chart.as_ref()?;
    let found = lock(&chart.found);
    let (path, folder) = match chart.within.last() {
        Some((path, folder)) => (Some(path.clone()), folder.clone()),
        None => (None, found.all.clone()),
    };
    Some(Shown {
        drive: chart.drive.clone(),
        path,
        folder,
        deep: chart.within.len(),
        done: found.done,
    })
}

pub(super) fn counting() -> bool {
    (lock(&CHART).as_ref()).is_some_and(|c| !lock(&c.found).done)
}

/// Whether the chart's lines came or went since this was last asked.
pub(super) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Counts `drive` from now, in place of any count before.
///
/// Tests count no drive of the machine's. A check at run time rather than
/// another `start` for them, which would leave the rest unused in their
/// build.
pub(super) fn start(drive: &str) {
    let found = Arc::new(Mutex::new(Found::default()));
    let told = Arc::downgrade(&found);
    let before = lock(&CHART).replace(Chart {
        drive: drive.to_owned(),
        found,
        within: Vec::new(),
    });
    if before.is_some() {
        engine::trim();
    }
    if cfg!(test) {
        return;
    }
    let drive = drive.to_owned();
    sync::spawn("count", "what the drive holds", move || {
        run(&drive, &told);
    });
}

/// Goes into the folder `name` of the one shown, if it may be gone into.
pub(super) fn enter(name: &str) {
    let mut chart = lock(&CHART);
    let Some(chart) = chart.as_mut() else {
        return;
    };
    let (path, folder) = (chart.within.last().cloned()).unwrap_or_else(|| {
        let found = lock(&chart.found);
        (found.top.clone(), found.all.clone())
    });
    let entry = folder.largest.iter().find(|e| e.name == name);
    if let Some(inside) = entry.and_then(|e| e.folder.clone()) {
        chart.within.push((path.join(name), inside));
    }
}

/// Goes back up a folder, and from the whole drive back to the drives,
/// which ends the count.
pub(super) fn back() {
    let up = (lock(&CHART).as_mut()).is_some_and(|c| c.within.pop().is_some());
    if !up {
        stop();
    }
}

/// Ends the count and lets go of what it found.
pub(super) fn stop() {
    if lock(&CHART).take().is_some() {
        engine::trim();
    }
}

/// Has the chart show `all` of `drive`, whose files are at `top`, as if a
/// count had found it, for the tests.
#[cfg(test)]
pub(super) fn pretend(drive: &str, top: &str, all: Folder, done: bool) {
    let found = Found {
        top: PathBuf::from(top),
        all: Arc::new(all),
        done,
    };
    *lock(&CHART) = Some(Chart {
        drive: drive.to_owned(),
        found: Arc::new(Mutex::new(found)),
        within: Vec::new(),
    });
}

// ── Counting ─────────────────────────────────────────────────────────────────

/// Counts `drive`, telling `found` what it has so far, until `found` is let
/// go of or the count ends.
fn run(drive: &str, found: &Weak<Mutex<Found>>) {
    let started = Instant::now();
    let tree = disks::tree(Path::new("/"), drive);
    let top = match &tree.tops[..] {
        [top] => top.clone(),
        _ => PathBuf::new(),
    };
    let mut tell = |all: Folder, done: bool| {
        let Some(found) = found.upgrade() else {
            return false;
        };
        let lines = |f: &Folder| (f.largest.len(), f.other() > 0);
        let mut f = lock(&found);
        let before = lines(&f.all);
        *f = Found {
            top: top.clone(),
            all: Arc::new(all),
            done,
        };
        if lines(&f.all) != before || done {
            CHANGED.store(true, Ordering::Relaxed);
        }
        true
    };
    let mut walk = Walk::new(&tree);
    let all = walk.count(&mut tell);
    let (files, unread, took) = (walk.files, walk.unread, started.elapsed());
    match all {
        Some(all) => {
            tell(all, true);
            debug!(drive = %drive, files, unread, took = ?took, "drive counted");
        }
        None => debug!(drive = %drive, files, unread, took = ?took, "drive count stopped"),
    }
    drop(walk);
    drop(tree);
    engine::trim();
}

/// A folder being counted, and what is left of it to read.
struct Open<'t> {
    name: OsString,
    path: PathBuf,
    folder: Folder,
    entries: Entries<'t>,
    /// The names in it of the mount points not to be touched.
    others: Option<&'t HashSet<OsString>>,
}

enum Entries<'t> {
    /// A drive's mount points that lie apart, which stand for its whole.
    Tops(std::slice::Iter<'t, PathBuf>),
    Folder(ReadDir),
}

/// A count of a drive's files, depth first, as `du` counts them.
struct Walk<'t> {
    others: &'t HashMap<PathBuf, HashSet<OsString>>,
    open: Vec<Open<'t>>,
    /// The device and inode of each file with several links seen, which
    /// counts once.
    linked: HashSet<(u64, u64)>,
    files: u64,
    /// The folders it may not read, which are left out.
    unread: u64,
    /// When the panel was last told what was counted so far.
    told: Instant,
}

impl<'t> Walk<'t> {
    fn new(tree: &'t Tree) -> Self {
        let mut walk = Self {
            others: &tree.others,
            open: Vec::new(),
            linked: HashSet::new(),
            files: 0,
            unread: 0,
            told: Instant::now(),
        };
        match &tree.tops[..] {
            [top] => walk.open_top(OsString::new(), top.clone()),
            tops => walk.open.push(Open {
                name: OsString::new(),
                path: PathBuf::new(),
                folder: Folder::default(),
                entries: Entries::Tops(tops.iter()),
                others: None,
            }),
        }
        walk
    }

    /// The whole drive, once it is counted, telling `tell` what it has so
    /// far as it goes; or none, once `tell` says the count is no longer
    /// wanted.
    fn count(&mut self, tell: &mut impl FnMut(Folder, bool) -> bool) -> Option<Folder> {
        let mut looks = 0u32;
        loop {
            looks = looks.wrapping_add(1);
            if looks.is_multiple_of(BETWEEN_LOOKS) && self.told.elapsed() >= TELL_EVERY {
                if !tell(self.so_far(), false) {
                    return None;
                }
                self.told = Instant::now();
            }
            if let Some(all) = self.step() {
                return Some(all);
            }
        }
    }

    /// Counts the next entry of the folder open deepest, or closes it once
    /// it has none left. Returns the whole drive once the last closes.
    fn step(&mut self) -> Option<Folder> {
        let Some(open) = self.open.last_mut() else {
            return Some(Folder::default());
        };
        match &mut open.entries {
            Entries::Tops(tops) => match tops.next() {
                Some(top) => self.open_top(top.clone().into_os_string(), top.clone()),
                None => return self.close(),
            },
            Entries::Folder(entries) => match entries.next() {
                Some(Ok(entry)) => self.take(&entry),
                Some(Err(_)) => {
                    self.unread += 1;
                    return self.close();
                }
                None => return self.close(),
            },
        }
        None
    }

    /// Counts `entry` of the folder open deepest: a file at once, and a
    /// folder by opening it.
    fn take(&mut self, entry: &fs::DirEntry) {
        let Some(open) = self.open.last_mut() else {
            return;
        };
        let name = entry.file_name();
        // Before anything touches it.
        if open.others.is_some_and(|o| o.contains(&name)) {
            return;
        }
        // Gone since it was listed.
        let Ok(meta) = entry.metadata() else {
            return;
        };
        let size = meta.blocks() * BLOCK;
        if meta.is_dir() {
            let path = open.path.join(&name);
            self.open_folder(name, path, size);
            return;
        }
        if meta.nlink() > 1 && !self.linked.insert((meta.dev(), meta.ino())) {
            return;
        }
        self.files += 1;
        open.folder.add(&name, size, None);
    }

    /// Opens the mount point `path`, named `name` in the one it is in.
    fn open_top(&mut self, name: OsString, path: PathBuf) {
        let size = fs::symlink_metadata(&path).map_or(0, |m| m.blocks() * BLOCK);
        self.open_folder(name, path, size);
    }

    /// Opens the folder at `path`, named `name` in the one it is in, which
    /// takes `size` itself, to count what it holds next.
    fn open_folder(&mut self, name: OsString, path: PathBuf, size: u64) {
        match fs::read_dir(&path) {
            Ok(entries) => {
                let others = self.others.get(&path);
                self.open.push(Open {
                    name,
                    path,
                    folder: Folder {
                        size,
                        largest: Vec::new(),
                    },
                    entries: Entries::Folder(entries),
                    others,
                });
            }
            Err(_) => self.unread += 1,
        }
    }

    /// Closes the folder open deepest, which then counts in the one it is
    /// in, or is the whole drive.
    fn close(&mut self) -> Option<Folder> {
        let open = self.open.pop()?;
        let Some(parent) = self.open.last_mut() else {
            return Some(open.folder);
        };
        let size = open.folder.size;
        let inside = (size >= LEAST).then(|| Arc::new(open.folder));
        parent.folder.add(&open.name, size, inside);
        None
    }

    /// The whole drive as far as it was counted, with the entry still being
    /// counted as far as it was, which can't be gone into yet.
    fn so_far(&self) -> Folder {
        let Some(top) = self.open.first() else {
            return Folder::default();
        };
        let mut all = top.folder.clone();
        if let Some(counting) = self.open.get(1) {
            let size = self.open[1..].iter().map(|o| o.folder.size).sum();
            all.add(&counting.name, size, None);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;
    use std::os::unix::fs::{FileExt, symlink};

    use super::*;
    use crate::testing;

    /// A file at `path` of `mib` MiB written, which takes as much on the
    /// drive, unlike one of the same length left empty.
    fn written(path: &Path, mib: u64) {
        let mut file = File::create(path).unwrap();
        file.write_all(&vec![1u8; (mib << 20) as usize]).unwrap();
        file.sync_all().unwrap();
    }

    /// What `path` takes on the drive, as `du` counts it.
    fn takes(path: &Path) -> u64 {
        fs::symlink_metadata(path).unwrap().blocks() * BLOCK
    }

    /// The count of `top` alone, apart from `others`, to its end.
    fn counted(top: &Path, others: HashMap<PathBuf, HashSet<OsString>>) -> Folder {
        let tree = Tree {
            tops: vec![top.to_owned()],
            others,
        };
        Walk::new(&tree).count(&mut |_, _| true).unwrap()
    }

    fn entry<'f>(f: &'f Folder, name: &str) -> Option<&'f Entry> {
        f.largest.iter().find(|e| e.name == name)
    }

    /// The blocks it takes, its own and its files', so that a file with holes
    /// counts for what it holds rather than its length.
    #[test]
    fn a_folder_s_size_is_what_its_files_take() {
        let dir = testing::Folder::new("count-size");
        let (top, inner) = (dir.path(), dir.path().join("inner"));
        fs::create_dir(&inner).unwrap();
        written(&top.join("film"), 3);
        written(&inner.join("song"), 2);
        let sparse = File::create(top.join("sparse")).unwrap();
        sparse.write_all_at(&vec![1u8; 1 << 20], 0).unwrap();
        sparse.set_len(64 << 20).unwrap();
        sparse.sync_all().unwrap();
        let f = counted(top, HashMap::new());
        let parts = [top, &inner, &top.join("film"), &inner.join("song")];
        let all = parts.iter().map(|p| takes(p)).sum::<u64>() + takes(&top.join("sparse"));
        assert_eq!(f.size, all);
        let sparse = entry(&f, "sparse").unwrap();
        assert_eq!(sparse.size, takes(&top.join("sparse")));
        assert!(sparse.size < 64 << 20, "{} for its holes", sparse.size);
        let inner_size = takes(&inner) + takes(&inner.join("song"));
        assert_eq!(entry(&f, "inner").map(|e| e.size), Some(inner_size));
    }

    /// As `du` counts it, by its device and inode.
    #[test]
    fn a_file_with_two_links_counts_once() {
        let dir = testing::Folder::new("count-links");
        let top = dir.path();
        written(&top.join("one"), 2);
        fs::hard_link(top.join("one"), top.join("two")).unwrap();
        let f = counted(top, HashMap::new());
        assert_eq!(f.size, takes(top) + takes(&top.join("one")));
        let names: Vec<&str> = f.largest.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// Neither to a file nor to a folder, which may be on another drive, or
    /// lead back up into the count.
    #[test]
    fn a_link_is_not_followed() {
        let (dir, elsewhere) = (
            testing::Folder::new("count-symlink"),
            testing::Folder::new("count-symlink-elsewhere"),
        );
        let top = dir.path();
        written(&elsewhere.path().join("big"), 4);
        symlink(elsewhere.path().join("big"), top.join("to-file")).unwrap();
        symlink(elsewhere.path(), top.join("to-folder")).unwrap();
        symlink(top, top.join("up")).unwrap();
        let f = counted(top, HashMap::new());
        let links = ["to-file", "to-folder", "up"].map(|l| takes(&top.join(l)));
        assert_eq!(f.size, takes(top) + links.iter().sum::<u64>());
        assert!(f.largest.iter().all(|e| e.folder.is_none()));
    }

    /// The largest first, each with a slot of its own, those that may be
    /// gone into with what they hold, and the rest summed as Other.
    #[test]
    fn the_largest_are_kept_and_the_rest_are_summed() {
        let dir = testing::Folder::new("count-largest");
        let top = dir.path();
        for (name, mib) in [("a", 1), ("b", 8), ("c", 3), ("d", 7), ("e", 2), ("f", 6)] {
            written(&top.join(name), mib);
        }
        let big = top.join("big");
        fs::create_dir(&big).unwrap();
        written(&big.join("inside"), 5);
        let small = top.join("small");
        fs::create_dir(&small).unwrap();
        written(&small.join("inside"), 4);
        fs::write(top.join("tiny"), "x").unwrap();
        let f = counted(top, HashMap::new());
        let names: Vec<&str> = f.largest.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["b", "d", "f", "big", "small", "c"]);
        let mut slots: Vec<usize> = f.largest.iter().map(|e| e.slot).collect();
        slots.sort();
        assert_eq!(slots, [0, 1, 2, 3, 4, 5]);
        let rest = takes(top)
            + ["a", "e", "tiny"]
                .map(|n| takes(&top.join(n)))
                .iter()
                .sum::<u64>();
        assert_eq!(f.other(), rest);
        let inside = entry(&f, "big").and_then(|e| e.folder.clone()).unwrap();
        assert_eq!(inside.largest[0].name, "inside");
        assert!(entry(&f, "b").unwrap().folder.is_none(), "a file");
        // A folder under a MiB is kept as its size alone.
        let few = testing::Folder::new("count-few");
        fs::create_dir(few.path().join("notes")).unwrap();
        fs::write(few.path().join("notes/todo"), "x".repeat(10_000)).unwrap();
        let f = counted(few.path(), HashMap::new());
        let notes = entry(&f, "notes").unwrap();
        assert!(notes.size > 0 && notes.folder.is_none());
        assert_eq!(f.other(), 0, "too little to show");
    }

    /// Not even looked at, as an automount would be mounted by a look, and
    /// a network filesystem whose server is gone would hang it.
    #[test]
    fn another_drive_s_mount_is_never_entered() {
        let dir = testing::Folder::new("count-mounts");
        let top = dir.path();
        fs::create_dir(top.join("mnt")).unwrap();
        written(&top.join("mnt/elsewhere"), 3);
        written(&top.join("here"), 1);
        let others = HashMap::from([(top.to_owned(), HashSet::from([OsString::from("mnt")]))]);
        let f = counted(top, others);
        assert_eq!(f.size, takes(top) + takes(&top.join("here")));
        assert!(entry(&f, "mnt").is_none());
    }

    /// Once its chart closes: the panel lets go of what it found, which the
    /// thread holds only weakly, and the walk ends at the next word it has
    /// for the panel.
    #[test]
    fn a_stopped_count_ends_and_lets_go() {
        start("nvme0n1");
        assert!(counting());
        let found = Arc::downgrade(&lock(&CHART).as_ref().unwrap().found);
        stop();
        assert!(!counting() && shown().is_none());
        assert!(found.upgrade().is_none());
        let dir = testing::Folder::new("count-stopped");
        for k in 0..2 * BETWEEN_LOOKS {
            fs::write(dir.path().join(k.to_string()), "x").unwrap();
        }
        let tree = Tree {
            tops: vec![dir.path().to_owned()],
            others: HashMap::new(),
        };
        let mut walk = Walk::new(&tree);
        walk.told -= TELL_EVERY;
        let mut told = 0;
        let mut tell = |_: Folder, _| {
            told += 1;
            found.upgrade().is_some()
        };
        assert_eq!(walk.count(&mut tell), None);
        assert_eq!(told, 1);
        assert!(
            walk.files < 2 * BETWEEN_LOOKS as u64,
            "{} counted",
            walk.files
        );
    }

    /// The slot it was given stays its own while it stays among the largest,
    /// however many larger come after it, and its colour with it; one that
    /// falls out gives its slot to the one that took its place.
    #[test]
    fn a_folder_keeps_its_colour_as_the_count_goes_on() {
        let mut f = Folder::default();
        let slot = |f: &Folder, name: &str| entry(f, name).map(|e| e.slot);
        f.add(OsStr::new("music"), 5 << 20, None);
        f.add(OsStr::new("films"), 3 << 20, None);
        assert_eq!((slot(&f, "music"), slot(&f, "films")), (Some(0), Some(1)));
        for (k, name) in ["a", "b", "c", "d"].iter().enumerate() {
            f.add(OsStr::new(name), (10 + k as u64) << 20, None);
        }
        assert_eq!(f.largest[4].name, "music");
        assert_eq!((slot(&f, "music"), slot(&f, "films")), (Some(0), Some(1)));
        f.add(OsStr::new("games"), 20 << 20, None);
        assert_eq!(slot(&f, "films"), None, "the smallest gave way");
        assert_eq!(slot(&f, "games"), Some(1));
        assert_eq!(slot(&f, "music"), Some(0));
    }
}
