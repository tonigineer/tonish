//! The user's wallpaper, for the settings window's pictures of the desktop:
//! the sound's previews and the motions' animations. It is the picture
//! `theme.wallpaper` names, or else the one the wallpaper program that runs
//! shows on the window's monitor, as [`find`] asks it. It is decoded, scaled
//! to cover that monitor at half its pixels across and down, and cut into
//! the pieces the pictures show, each at the size in physical pixels it is
//! drawn at, since a bitmap is never resampled.
//!
//! Finding it runs programs, `hyprctl` waiting on Hyprland, and decoding a
//! large JPEG takes a moment, so a thread of its own does both, as the
//! icons' does: a piece asked for is coming until the thread has cut it;
//! the thread then nudges the shell's loop, which draws the window again
//! once [`arrived`] says so.
//!
//! It is found at the first ask after the window opens, and kept until the
//! window closes, when [`forget`] lets it all go. A wallpaper changed while
//! the window is open shows at its next opening: following it would mean
//! watching four programs' state.

mod find;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use renderer::{Pixmap, Point};
use tracing::{debug, warn};

pub use find::Program;

use crate::picture::{Picture, cover, decode, round_corners, scale};
use crate::sync::{self, lock};
use crate::xdg;

/// What the settings window shows the wallpaper for, as the shell last drew
/// it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// The monitor the window is on, by its connector's name, which the
    /// programs name each monitor by; none where the compositor names none.
    pub monitor: Option<String>,
    /// The monitor's size in tonish's pixels, which pieces are asked in,
    /// and in physical pixels, which the kept copy covers at half of them.
    pub screen: (f32, f32),
    pub pixels: (usize, usize),
    /// The picture `theme.wallpaper` names, as [`set_path`] reads it.
    pub set: Option<PathBuf>,
}

/// Where the picture comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// `theme.wallpaper`.
    Set,
    Program(Program),
}

/// What the pictures show, for the Wallpaper row.
#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// The thread has yet to look.
    Looking,
    Picture(Source, PathBuf),
    /// A file that is neither a JPEG nor a PNG, or doesn't decode.
    Unreadable(Source, PathBuf),
    /// No program that runs says, or what it shows is no picture, such as a
    /// video or a colour.
    None,
}

/// What there is of a piece now.
pub enum Piece {
    Ready(Arc<Pixmap>),
    /// Asked for, and being found, decoded or cut.
    Coming,
    /// There is no wallpaper to cut it from.
    None,
}

/// The most pieces kept, the least recently asked for going first. The
/// window shows three at most at once; the rest are of sizes it had before
/// it was resized, which it no longer asks for.
const KEPT: usize = 8;

/// A piece as asked: the part of the monitor, in tonish's pixels, by the
/// bits of its corners; its size, and how round its corners are, in
/// physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    part: [u32; 4],
    size: (usize, usize),
    round: u32,
}

struct Cut {
    pixmap: Arc<Pixmap>,
    asked: u64,
}

#[derive(Default)]
struct State {
    wanted: Option<Wanted>,
    /// Counts the changes of `wanted`, which tells the thread's work for one
    /// from work for another that came too late.
    round: u64,
    /// A piece or the row asked since `wanted` changed, which starts the
    /// finding.
    asked: bool,
    /// What the thread found for `wanted`, once it has looked, and the
    /// picture, as it covers the monitor, where it is one tonish reads.
    found: Option<Found>,
    kept: Option<Arc<Picture>>,
    pieces: HashMap<Key, Cut>,
    /// Counts the asks, to tell which piece was asked for least recently.
    asks: u64,
    /// The pieces asked for and not cut yet, the first first, and those of
    /// them on the way, which a second ask doesn't queue again.
    queue: VecDeque<Key>,
    pending: HashSet<Key>,
    /// The finding or a piece arrived since [`arrived`] last asked.
    arrived: bool,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
static WAITING: Condvar = Condvar::new();

fn state() -> MutexGuard<'static, State> {
    lock(&STATE)
}

/// The picture `text`, as `theme.wallpaper` holds it, names: none where it
/// is blank, the home folder for a leading `~`, and from `folder`, the
/// settings file's, where it is relative.
pub fn set_path(text: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let path = xdg::expand(text)?;
    Some(match folder {
        Some(f) if path.is_relative() => f.join(path),
        _ => path,
    })
}

/// What the window shows the wallpaper for, as the shell draws it.
pub fn aim(wanted: Wanted) {
    state().aim(wanted);
}

/// The part `part` of the monitor, in tonish's pixels, `size` physical
/// pixels large, its corners rounded `round` physical pixels: cut, on its
/// way, or none, where no wallpaper was found or it can't be read.
pub fn piece(part: [Point; 2], size: (usize, usize), round: f32) -> Piece {
    if size.0 == 0 || size.1 == 0 {
        return Piece::None;
    }
    let [a, b] = part;
    let key = Key {
        part: [a.x, a.y, b.x, b.y].map(f32::to_bits),
        size,
        round: round.to_bits(),
    };
    // The tests read no wallpaper of the machine's, as they draw no icon
    // of its theme: a piece cut on the thread would arrive between two
    // draws a test compared. One that wants a wallpaper pretends one,
    // which is cut here at once.
    #[cfg(test)]
    if let Some(pixmap) = PRETENDED.with_borrow(|p| p.kept.as_ref().map(|k| cut(&k.0, k.1, key))) {
        return Piece::Ready(pixmap);
    }
    if cfg!(test) {
        return Piece::None;
    }
    let mut s = state();
    if !s.ask() {
        return Piece::None;
    }
    match (&s.found, &s.kept) {
        (None, _) => return Piece::Coming,
        (Some(_), None) => return Piece::None,
        (Some(_), Some(_)) => {}
    }
    s.asks += 1;
    let asks = s.asks;
    if let Some(cut) = s.pieces.get_mut(&key) {
        cut.asked = asks;
        return Piece::Ready(cut.pixmap.clone());
    }
    if s.pending.insert(key) {
        s.queue.push_back(key);
        WAITING.notify_one();
    }
    Piece::Coming
}

/// What the pictures show, which starts the finding where nothing has
/// asked yet.
pub fn found() -> Found {
    #[cfg(test)]
    if let Some(found) = PRETENDED.with_borrow(|p| p.found.clone()) {
        return found;
    }
    if cfg!(test) {
        return Found::None;
    }
    let mut s = state();
    if !s.ask() {
        return Found::Looking;
    }
    s.found.clone().unwrap_or(Found::Looking)
}

/// What the Wallpaper row says under its field, whatever is typed in it:
/// what the pictures show as the setting is.
pub fn shows(_: &str) -> Result<String, String> {
    Ok(match found() {
        Found::Looking => "your wallpaper, once it is found".into(),
        Found::Picture(Source::Set, path) => short(&path),
        Found::Picture(Source::Program(p), path) => format!("{}, from {}", short(&path), p.name()),
        Found::Unreadable(_, path) => {
            let name = path.file_name().unwrap_or(path.as_os_str());
            format!(
                "plain colours: tonish can't read {}",
                name.to_string_lossy()
            )
        }
        Found::None => "plain colours: no wallpaper found".into(),
    })
}

/// `path` short enough for a line under a field: its first folder and its
/// file's name, where there is more between them.
fn short(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|p| p.to_string_lossy()).collect();
    match parts.as_slice() {
        [root, first, _, .., name] if root == "/" => format!("/{first}/…/{name}"),
        _ => path.display().to_string(),
    }
}

/// Whether the finding or a piece arrived since the last ask, which the
/// window is drawn again for.
pub fn arrived() -> bool {
    std::mem::take(&mut state().arrived)
}

/// Lets go of the wallpaper as the window closes. The thread waits for the
/// next opening.
pub fn forget() {
    state().forget();
    engine::trim();
}

#[cfg(test)]
#[derive(Default)]
struct Pretended {
    found: Option<Found>,
    /// A picture covering a monitor `.1` large, in tonish's pixels.
    kept: Option<(Picture, (f32, f32))>,
}

#[cfg(test)]
thread_local! {
    /// What a test has the wallpaper be, per thread, so that tests running
    /// beside it don't see it.
    static PRETENDED: std::cell::RefCell<Pretended> = std::cell::RefCell::default();
}

/// Has [`found`] give `found` on this thread, as if the thread had looked.
#[cfg(test)]
pub(crate) fn pretend_found(found: Found) {
    PRETENDED.with_borrow_mut(|p| p.found = Some(found));
}

/// Has [`piece`] cut every piece on this thread, at once, from a picture
/// `size` large, whose pixel at `(x, y)` is `rgba(x, y)` in straight RGBA,
/// as if the thread had kept it covering a monitor `screen` large in
/// tonish's pixels.
#[cfg(test)]
pub(crate) fn pretend_picture(
    size: (usize, usize),
    screen: (f32, f32),
    rgba: impl Fn(usize, usize) -> [u8; 4],
) {
    let picture = Picture::from_fn(size, rgba);
    PRETENDED.with_borrow_mut(|p| p.kept = Some((picture, screen)));
}

impl State {
    /// A change, as the window moves to another monitor or the setting
    /// changes, lets go of what was found, which the next ask finds again.
    fn aim(&mut self, wanted: Wanted) {
        if self.wanted.as_ref() != Some(&wanted) {
            self.drop_all();
            self.wanted = Some(wanted);
        }
    }

    /// Lets go of what was found, the kept copy and every piece, and of
    /// what was wanted, which the thread then waits for.
    fn forget(&mut self) {
        self.drop_all();
        self.wanted = None;
    }

    /// Asks for the wallpaper of what is wanted, starting the thread at the
    /// first ask. Returns whether anything is wanted, which nothing is
    /// before the shell has drawn the window.
    fn ask(&mut self) -> bool {
        if self.wanted.is_none() {
            return false;
        }
        if !self.asked {
            self.asked = true;
            WAITING.notify_one();
            start();
        }
        true
    }

    fn drop_all(&mut self) {
        self.round += 1;
        self.asked = false;
        self.found = None;
        self.kept = None;
        self.pieces.clear();
        self.queue.clear();
        self.pending.clear();
    }

    /// The thread's next work: finding what is wanted, once asked, then
    /// the pieces asked for.
    fn next(&mut self) -> Option<Work> {
        let wanted = self.wanted.clone().filter(|_| self.asked)?;
        let round = self.round;
        if self.found.is_none() {
            return Some(Work::Find(round, wanted));
        }
        let kept = self.kept.clone()?;
        let key = self.queue.pop_front()?;
        Some(Work::Cut(round, key, kept, wanted.screen))
    }
}

enum Work {
    Find(u64, Wanted),
    Cut(u64, Key, Arc<Picture>, (f32, f32)),
}

fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| sync::spawn("wallpaper", "the settings' wallpaper", work));
}

fn work() {
    loop {
        let next = {
            let mut s = state();
            loop {
                if let Some(next) = s.next() {
                    break next;
                }
                s = sync::wait(&WAITING, s, None);
            }
        };
        match next {
            Work::Find(round, wanted) => {
                let (found, kept) = load(&wanted);
                let mut s = state();
                if s.round == round {
                    (s.found, s.kept) = (Some(found), kept.map(Arc::new));
                    s.arrived = true;
                }
            }
            Work::Cut(round, key, kept, screen) => {
                let pixmap = cut(&kept, screen, key);
                drop(kept);
                let mut s = state();
                if s.round == round {
                    s.pending.remove(&key);
                    s.asks += 1;
                    let asked = s.asks;
                    s.pieces.insert(key, Cut { pixmap, asked });
                    if s.pieces.len() > KEPT {
                        let oldest = (s.pieces.iter())
                            .min_by_key(|(_, c)| c.asked)
                            .map(|(k, _)| *k);
                        if let Some(k) = oldest {
                            s.pieces.remove(&k);
                        }
                    }
                    s.arrived = true;
                }
            }
        }
        // Work for a window closed meanwhile was let go of on this thread,
        // whose memory glibc keeps in this thread's arena.
        if state().wanted.is_none() {
            engine::trim();
        }
        engine::nudge();
    }
}

/// What the pictures show for `wanted`, and the picture covering its
/// monitor where it is one tonish reads.
fn load(wanted: &Wanted) -> (Found, Option<Picture>) {
    let monitor = wanted.monitor.as_deref().unwrap_or("");
    let (source, path) = match &wanted.set {
        Some(path) => (Source::Set, path.clone()),
        None => match find::running(wanted.monitor.as_deref()) {
            Some((program, Some(path))) => (Source::Program(program), path),
            _ => {
                debug!(monitor = %monitor, "no wallpaper found");
                return (Found::None, None);
            }
        },
    };
    let name = match source {
        Source::Set => "theme.wallpaper",
        Source::Program(p) => p.name(),
    };
    debug!(source = name, path = %path.display(), monitor = %monitor, "wallpaper found");
    let start = Instant::now();
    match decode(&path) {
        // Cut from the middle, as every program fills by default: a fill
        // set otherwise would have to be read from each program's own
        // settings. The decoded picture goes once this copy is made, which
        // at 1920 × 1080 is 8 MB, where a JPEG of 4096 × 2404 is 30 MB
        // decoded.
        Ok(picture) => {
            let kept = cover(&picture, half(wanted.pixels));
            let ms = start.elapsed().as_millis();
            debug!(path = %path.display(), ms, "wallpaper loaded");
            (Found::Picture(source, path), Some(kept))
        }
        Err(e) => {
            if source == Source::Set {
                warn!(path = %path.display(), "the wallpaper can't be read: {e}");
            } else {
                debug!(source = name, path = %path.display(), "the wallpaper can't be read: {e}");
            }
            (Found::Unreadable(source, path), None)
        }
    }
}

/// The size of the kept copy for a monitor `pixels` large: half across and
/// down, since it is held as long as the window is open, 8 MB on a 4K
/// monitor where the whole would take 33 MB. The Indicator's preview, which
/// shows it at 1:1, doubles each of its pixels for it.
fn half((w, h): (usize, usize)) -> (usize, usize) {
    (w.div_ceil(2), h.div_ceil(2))
}

/// Piece `key` of `kept`, which covers a monitor `screen` large in tonish's
/// pixels.
fn cut(kept: &Picture, screen: (f32, f32), key: Key) -> Arc<Pixmap> {
    let [x0, y0, x1, y1] = key.part.map(f32::from_bits);
    let (kx, ky) = (
        kept.size.0 as f32 / screen.0.max(1.0),
        kept.size.1 as f32 / screen.1.max(1.0),
    );
    let mut rgba = scale(kept, [x0 * kx, y0 * ky, x1 * kx, y1 * ky], key.size);
    round_corners(&mut rgba, key.size, f32::from_bits(key.round));
    Pixmap::new(key.size, rgba)
}
