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

/// A picture as decoded: `size.1` rows of `size.0` pixels from the top,
/// each `channels` bytes, grey, grey and alpha, RGB or straight RGBA.
struct Picture {
    size: (usize, usize),
    channels: usize,
    bytes: Vec<u8>,
}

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
    let path = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            xdg::home()?.join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(text),
    };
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
        Found::Looking => "your wallpaper, once tonish has found it".into(),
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

#[cfg(test)]
impl Picture {
    fn from_fn(size: (usize, usize), rgba: impl Fn(usize, usize) -> [u8; 4]) -> Self {
        let bytes = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .flat_map(|(x, y)| rgba(x, y))
            .collect();
        Self {
            size,
            channels: 4,
            bytes,
        }
    }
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

/// The picture in the file at `path`, a JPEG or a PNG by its first bytes.
/// Wallpapers are nearly always one or the other, and WebP, BMP, SVG and
/// GIF would each need another decoder.
fn decode(path: &Path) -> Result<Picture, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    match data.as_slice() {
        [0xff, 0xd8, 0xff, ..] => jpeg(data),
        [0x89, b'P', b'N', b'G', ..] => png(&data),
        _ => Err("it is neither a JPEG nor a PNG".into()),
    }
}

fn jpeg(data: Vec<u8>) -> Result<Picture, String> {
    use zune_jpeg::zune_core::bytestream::ZCursor;
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(data), options);
    let bytes = decoder.decode().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("the JPEG has no size")?;
    let size = (usize::from(info.width), usize::from(info.height));
    let channels = bytes.len() / (size.0 * size.1).max(1);
    if channels != 3 {
        return Err(format!("the JPEG decoded to {channels} bytes a pixel"));
    }
    Ok(Picture {
        size,
        channels,
        bytes,
    })
}

fn png(data: &[u8]) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("the PNG is too large")?];
    let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        // EXPAND makes indexed colours RGB or RGBA.
        png::ColorType::Indexed => return Err("the PNG's colours stayed indexed".into()),
    };
    bytes.truncate(info.buffer_size());
    Ok(Picture {
        size: (info.width as usize, info.height as usize),
        channels,
        bytes,
    })
}

/// The size of the kept copy for a monitor `pixels` large: half across and
/// down, since it is held as long as the window is open, 8 MB on a 4K
/// monitor where the whole would take 33 MB. The Indicator's preview, which
/// shows it at 1:1, doubles each of its pixels for it.
fn half((w, h): (usize, usize)) -> (usize, usize) {
    (w.div_ceil(2), h.div_ceil(2))
}

/// `picture` scaled to cover a monitor `pixels` large, cut to its
/// proportions from the middle, as every program fills by default: a fill
/// set otherwise would have to be read from each program's own settings.
/// The decoded picture goes once this copy is made, which at 1920 × 1080 is
/// 8 MB, where a JPEG of 4096 × 2404 is 30 MB decoded.
fn cover(picture: &Picture, pixels: (usize, usize)) -> Picture {
    let (w, h) = (picture.size.0 as f32, picture.size.1 as f32);
    let (mw, mh) = (pixels.0.max(1) as f32, pixels.1.max(1) as f32);
    let k = (mw / w).max(mh / h);
    let (cw, ch) = (mw / k, mh / k);
    let from = [
        (w - cw) / 2.0,
        (h - ch) / 2.0,
        (w + cw) / 2.0,
        (h + ch) / 2.0,
    ];
    Picture {
        size: pixels,
        channels: 4,
        bytes: scale(picture, from, pixels),
    }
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

/// The part `from` of `picture`, its corners in its pixels, scaled to
/// `size` as straight RGBA, each pixel the average of those it covers,
/// which keeps a large picture's detail where picking one of them would
/// lose it. What lies outside the picture is clear.
fn scale(picture: &Picture, [x0, y0, x1, y1]: [f32; 4], size: (usize, usize)) -> Vec<u8> {
    let (w, h) = picture.size;
    let channels = picture.channels;
    let (n, m) = (size.0.max(1), size.1.max(1));
    let (sx, sy) = ((x1 - x0) / n as f32, (y1 - y0) / m as f32);
    let (steps_x, steps_y) = (
        sx.abs().ceil().max(1.0) as usize,
        sy.abs().ceil().max(1.0) as usize,
    );
    let count = (steps_x * steps_y) as f32;
    let at = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w + x) * channels;
        let b = &picture.bytes[i..i + channels];
        let [r, g, bl, a] = match channels {
            4 => [b[0], b[1], b[2], b[3]],
            3 => [b[0], b[1], b[2], 255],
            2 => [b[0], b[0], b[0], b[1]],
            _ => [b[0], b[0], b[0], 255],
        };
        // Premultiplied, so that clear pixels lend the average no colour.
        let a = f32::from(a) / 255.0;
        [f32::from(r) * a, f32::from(g) * a, f32::from(bl) * a, a]
    };
    let mut out = vec![0u8; n * m * 4];
    for ty in 0..m {
        for tx in 0..n {
            let mut sum = [0.0f32; 4];
            for j in 0..steps_y {
                let y = (y0 + (ty as f32 + (j as f32 + 0.5) / steps_y as f32) * sy).floor();
                if y < 0.0 || y as usize >= h {
                    continue;
                }
                for i in 0..steps_x {
                    let x = (x0 + (tx as f32 + (i as f32 + 0.5) / steps_x as f32) * sx).floor();
                    if x < 0.0 || x as usize >= w {
                        continue;
                    }
                    for (s, v) in sum.iter_mut().zip(at(x as usize, y as usize)) {
                        *s += v;
                    }
                }
            }
            let a = sum[3] / count;
            if a > 0.0 {
                let o = (ty * n + tx) * 4;
                for (c, s) in out[o..o + 3].iter_mut().zip(sum) {
                    *c = (s / count / a).round().clamp(0.0, 255.0) as u8;
                }
                out[o + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    out
}

/// Clears straight RGBA `rgba`, `size` large, outside its corners rounded
/// `round` pixels, each pixel at its corner as far as the round covers it:
/// a bitmap is cut by a window's straight sides alone.
fn round_corners(rgba: &mut [u8], (w, h): (usize, usize), round: f32) {
    let r = round.min(w as f32 / 2.0).min(h as f32 / 2.0);
    if r <= 0.0 {
        return;
    }
    let reach = r.ceil() as usize;
    for y in (0..reach).chain(h.saturating_sub(reach).max(reach)..h) {
        for x in (0..reach).chain(w.saturating_sub(reach).max(reach)..w) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = px.clamp(r, w as f32 - r);
            let cy = py.clamp(r, h as f32 - r);
            let out = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r;
            let cover = (0.5 - out).clamp(0.0, 1.0);
            let a = &mut rgba[(y * w + x) * 4 + 3];
            *a = (f32::from(*a) * cover).round() as u8;
        }
    }
}
