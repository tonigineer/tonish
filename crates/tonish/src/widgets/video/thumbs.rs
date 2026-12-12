//! The feed's thumbnails: after each load, one curl fetches those the
//! cache folder lacks, and the folder keeps the feed's alone. The card
//! draws each from a pixmap made once for it and the size it shows at,
//! which all go once the card has gone.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use renderer::Pixmap;
use tracing::{debug, warn};

use super::feed::Entry;
use crate::children;
use crate::picture;
use crate::sync::lock;

/// How many thumbnails curl fetches at once, and how long it may take for
/// each, in seconds, so that a stuck fetch ends and its row keeps its
/// tile.
const AT_ONCE: &str = "6";
const EACH: &str = "15";

/// The thumbnails' files a running curl writes, which the card leaves as
/// tiles until it ends, rather than read one half written.
static FETCHING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Held through a fetch, so that a refresh while curl runs fetches after
/// it: two at once would each set and clear [`FETCHING`], and the card
/// would read the other's files half written.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The pixmaps made, by id and size in physical pixels; none for a file
/// that didn't decode.
type Made = BTreeMap<(String, (usize, usize)), Option<Arc<Pixmap>>>;
static PIXMAPS: Mutex<Made> = Mutex::new(BTreeMap::new());

/// `$XDG_CACHE_HOME/tonish/video`. None in tests, which keep out of the
/// user's.
pub(super) fn folder() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(crate::xdg::cache_home()?.join("tonish/video"))
}

/// The file of `id`'s thumbnail in `folder`; none for an id other than
/// YouTube's letters, digits, `-` and `_`, which could name a file
/// elsewhere.
pub(super) fn file(folder: &Path, id: &str) -> Option<PathBuf> {
    let plain = (id.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    (plain && !id.is_empty()).then(|| folder.join(format!("{id}.jpg")))
}

/// The thumbnails of `entries` that `folder` lacks: each one's address,
/// and the file it goes to.
pub(super) fn missing(entries: &[Entry], folder: &Path) -> Vec<(String, PathBuf)> {
    (entries.iter())
        .filter_map(|e| Some((e.thumb.clone()?, file(folder, &e.id)?)))
        .filter(|(_, file)| !file.exists())
        .collect()
}

/// curl's command line that fetches `missing`, [`AT_ONCE`] at a time. A
/// fetch that fails leaves no file, half written or empty, which would
/// stay in the cache as the thumbnail.
pub(super) fn command(missing: &[(String, PathBuf)]) -> Command {
    let mut c = Command::new("curl");
    c.args(["--silent", "--show-error", "--fail", "--remove-on-error"])
        .args(["--parallel", "--parallel-max", AT_ONCE, "--max-time", EACH]);
    for (url, file) in missing {
        c.arg("-o").arg(file).arg(url);
    }
    c
}

/// Deletes every file in `folder` but the thumbnails of `entries`.
pub(super) fn prune(entries: &[Entry], folder: &Path) {
    let keep: HashSet<PathBuf> = (entries.iter())
        .filter_map(|e| file(folder, &e.id))
        .collect();
    let Ok(listed) = std::fs::read_dir(folder) else {
        return;
    };
    for path in listed.flatten().map(|f| f.path()) {
        if !keep.contains(&path) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Fetches the thumbnails of `entries` the cache lacks, on the feed's
/// thread, and prunes the rest.
pub(super) fn fetch(entries: &[Entry]) {
    let Some(folder) = folder() else {
        return;
    };
    let _one = lock(&ONE_AT_A_TIME);
    if let Err(e) = std::fs::create_dir_all(&folder) {
        warn!(folder = %folder.display(), "thumbnails could not load: {e}");
        return;
    }
    let missing = missing(entries, &folder);
    if !missing.is_empty() {
        *lock(&FETCHING) = missing.iter().map(|(_, f)| f.clone()).collect();
        let fetched = children::output(&mut command(&missing));
        lock(&FETCHING).clear();
        let count = missing.iter().filter(|(_, f)| f.exists()).count();
        debug!(count, "thumbnails fetched");
        match fetched {
            Ok(out) if !out.status.success() => {
                let errors = String::from_utf8_lossy(&out.stderr);
                let first = errors.lines().find(|l| !l.trim().is_empty());
                let first = first.map_or_else(|| format!("curl {}", out.status), str::to_owned);
                warn!(
                    missing = missing.len() - count,
                    "thumbnails could not load: {first}"
                );
            }
            Ok(_) => {}
            Err(e) => warn!("thumbnails could not load: {e}"),
        }
    }
    prune(entries, &folder);
}

/// The thumbnail in `file`, covered to `size` physical pixels, cut from
/// its middle, its corners rounded `round` pixels; none where it doesn't
/// decode.
pub(super) fn make(file: &Path, size: (usize, usize), round: f32) -> Option<Arc<Pixmap>> {
    let picture = match picture::decode(file) {
        Ok(p) => p,
        Err(e) => {
            debug!(file = %file.display(), "a thumbnail could not be read: {e}");
            return None;
        }
    };
    let mut covered = picture::cover(&picture, size);
    picture::round_corners(&mut covered.bytes, size, round);
    Some(Pixmap::new(size, covered.bytes))
}

/// The pixmap of `id`'s thumbnail, as [`make`] makes it, once for each
/// size; none while its file isn't there to read, which a later draw
/// tries again.
pub(super) fn pixmap(id: &str, size: (usize, usize), round: f32) -> Option<Arc<Pixmap>> {
    let key = (id.to_owned(), size);
    if let Some(made) = lock(&PIXMAPS).get(&key) {
        return made.clone();
    }
    let file = file(&folder()?, id)?;
    if lock(&FETCHING).contains(&file) || !file.exists() {
        return None;
    }
    let made = make(&file, size, round);
    lock(&PIXMAPS).insert(key, made.clone());
    made
}

/// Lets go of every pixmap, once the card has gone.
pub(super) fn forget() {
    #[cfg(test)]
    FORGOTTEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    lock(&PIXMAPS).clear();
}

/// How many times [`forget`] ran, for the tests, which make no pixmaps:
/// they have no cache folder.
#[cfg(test)]
static FORGOTTEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(test)]
pub(crate) fn forgotten() -> usize {
    FORGOTTEN.load(std::sync::atomic::Ordering::Relaxed)
}
