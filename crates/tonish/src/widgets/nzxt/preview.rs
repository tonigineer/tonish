//! The settings' preview of the GIF under the pointer, larger than its
//! cell: its frames are made on a thread of its own, started as the GIF is
//! pointed at and ended as another is or none is, so that nothing runs and
//! no frame is held while no GIF is pointed at. A GIF whose frames would
//! take more than [`KEPT`] is made as it plays, a few frames ahead, rather
//! than held whole.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use renderer::{Pixmap, Reel};
use tracing::debug;

use super::reader::ROUND;
use crate::sync::{self, lock, wait};

/// The most bytes a GIF's frames held whole take. A recording of 550
/// frames, a GIF a user keeps for the screen, would take 88 MB at 200
/// pixels square, the preview's side at a scale of 1.25.
const KEPT: usize = 32 << 20;
/// How many frames a GIF made as it plays is made ahead of the one shown.
const AHEAD: usize = 4;

/// Every preview's frames, of every GIF, which the GPU then keeps in one
/// texture. A 550-frame GIF otherwise left 256 textures in its cache, about
/// 100 MB at a scale of 2, for as long as the window then rested.
static REEL: LazyLock<Reel> = LazyLock::new(Reel::new);

struct Preview {
    /// The GIF pointed at, as `nzxt.pictures` writes it, and the side in
    /// pixels its frames are made at.
    wanted: Option<(String, usize)>,
    /// Which pointing it is, at whose change a thread making the frames of
    /// the one before stops.
    n: u64,
    /// The frames made and not yet passed, each with how long it shows.
    frames: VecDeque<(Arc<Pixmap>, Duration)>,
    /// What the frames take, in bytes.
    bytes: usize,
    /// Every frame is made and held, and they loop.
    whole: bool,
    /// The frames are made as the GIF plays, and go once passed.
    playing_out: bool,
    /// The frame shown, of `frames`, and since when; none before the
    /// first is made.
    shown: Option<(usize, Instant)>,
    /// A frame was made while none was shown, since the shell last asked.
    /// The window may have drawn its last frame as the first was made: a
    /// GIF of one frame stops playing as that frame is made, and would
    /// never show otherwise.
    arrived: bool,
}

impl Preview {
    const NONE: Preview = Preview {
        wanted: None,
        n: 0,
        frames: VecDeque::new(),
        bytes: 0,
        whole: false,
        playing_out: false,
        shown: None,
        arrived: false,
    };

    /// Lets the frames go, for `wanted` or for none.
    fn start(&mut self, wanted: Option<(String, usize)>) {
        *self = Preview {
            wanted,
            n: self.n + 1,
            ..Preview::NONE
        };
    }

    /// Moves the frame shown on by the delays passed at `now`: past the
    /// last, to the first where every frame is held, and else it stays
    /// until the next is made.
    fn advance(&mut self, now: Instant) {
        if self.frames.is_empty() {
            return;
        }
        let Some((mut i, mut since)) = self.shown else {
            self.shown = Some((0, now));
            return;
        };
        loop {
            let delay = self.frames[i].1;
            if now.duration_since(since) < delay {
                break;
            }
            if i + 1 < self.frames.len() {
                i += 1;
                since += delay;
            } else if self.whole {
                i = 0;
                since += delay;
            } else {
                // The next shows as soon as it is made, rather than its
                // delay after.
                since = now.checked_sub(delay).unwrap_or(since);
                break;
            }
        }
        if self.playing_out && i > 0 {
            for (frame, _) in self.frames.drain(..i) {
                self.bytes -= frame.rgba().len();
            }
            i = 0;
            MORE.notify_all();
        }
        self.shown = Some((i, since));
    }
}

static PREVIEW: Mutex<Preview> = Mutex::new(Preview::NONE);
/// A frame was passed, or another GIF pointed at: the thread making the
/// frames as the GIF plays waits on it while it is far enough ahead.
static MORE: Condvar = Condvar::new();

/// The frame of the GIF `path`, as `nzxt.pictures` writes it, to show at
/// `now`, `side` pixels square, none before the first is made. Another GIF
/// or side than before starts the frames anew.
pub(crate) fn frame(path: &str, side: usize, now: Instant) -> Option<Arc<Pixmap>> {
    let mut p = lock(&PREVIEW);
    if p.wanted
        .as_ref()
        .is_none_or(|(w, s)| w != path || *s != side)
    {
        p.start(Some((path.to_owned(), side)));
        let n = p.n;
        drop(p);
        MORE.notify_all();
        // The tests open no file through a thread they don't wait for.
        if !cfg!(test) {
            let path = path.to_owned();
            sync::spawn("nzxt preview", "the GIF's preview", move || {
                make(&path, side, n);
            });
        }
        return None;
    }
    p.advance(now);
    let (i, _) = p.shown?;
    Some(p.frames[i].0.clone())
}

/// Whether the preview moves: a GIF is pointed at whose frames are still
/// to come, or that has more than one.
pub(crate) fn playing() -> bool {
    let p = lock(&PREVIEW);
    p.wanted.is_some() && !(p.whole && p.frames.len() <= 1)
}

/// Whether a frame arrived to show where none was shown, since this was
/// last asked, which the window is drawn again for.
pub(crate) fn arrived() -> bool {
    std::mem::take(&mut lock(&PREVIEW).arrived)
}

/// No GIF is pointed at any more: its thread stops, and its frames go.
pub(crate) fn end() {
    let mut p = lock(&PREVIEW);
    if p.wanted.is_none() {
        return;
    }
    let held = p.bytes > 0;
    p.start(None);
    drop(p);
    MORE.notify_all();
    if held {
        engine::trim();
    }
}

/// How long a frame shows that a GIF gives `delay` hundredths of a second:
/// under 0.02 s, 0.1 s, as browsers show it, since many GIFs give 0 and
/// mean no such speed.
fn shown_for(delay: u16) -> Duration {
    Duration::from_millis(if delay < 2 {
        100
    } else {
        u64::from(delay) * 10
    })
}

/// Makes the frames of the GIF `path` at `side` pixels square for pointing
/// `n`, until another is pointed at: all of them once, or, past [`KEPT`],
/// over and over as it plays.
fn make(path: &str, side: usize, n: u64) {
    let Some(file) = crate::xdg::setting(path) else {
        return;
    };
    let name = super::picture_name(path);
    let mut first = true;
    loop {
        let mut made = 0;
        // The time the frames took to make, without the waits of a GIF made
        // as it plays.
        let mut took = Duration::ZERO;
        let mut since = Instant::now();
        let decoded = crate::picture::gif(&file, |frame, delay| {
            let mut bytes = crate::picture::cover(&frame, (side, side)).bytes;
            crate::picture::round_corners(&mut bytes, (side, side), side as f32 * ROUND);
            let pixmap = Pixmap::in_reel(*REEL, (side, side), bytes);
            took += since.elapsed();
            let mut p = lock(&PREVIEW);
            while p.n == n && p.playing_out && p.frames.len() >= AHEAD {
                p = wait(&MORE, p, None);
            }
            if p.n != n {
                return false;
            }
            p.bytes += pixmap.rgba().len();
            p.frames.push_back((pixmap, shown_for(delay)));
            p.playing_out |= p.bytes > KEPT;
            let first = p.shown.is_none() && !p.arrived;
            p.arrived |= first;
            drop(p);
            if first {
                engine::nudge();
            }
            made += 1;
            since = Instant::now();
            true
        });
        let mut p = lock(&PREVIEW);
        if p.n != n {
            return;
        }
        if let Err(e) = decoded {
            debug!(picture = %name, "no preview: {e}");
            p.whole = true;
            return;
        }
        if first {
            let ms = took.as_millis();
            debug!(picture = %name, frames = made, ms, "nzxt preview frames made");
            first = false;
        }
        if !p.playing_out {
            p.whole = true;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, gif_of};

    const RED: [u8; 3] = [200, 40, 40];
    const GREEN: [u8; 3] = [40, 200, 40];
    const BLUE: [u8; 3] = [40, 40, 200];

    /// A GIF of 4 by 2 pixels in `folder`, a frame in each colour of
    /// `frames` with its delay in hundredths of a second, by its path.
    fn gif(folder: &Folder, name: &str, frames: &[([u8; 3], u16)]) -> String {
        let palette: Vec<[u8; 3]> = frames.iter().map(|&(c, _)| c).collect();
        let frames: Vec<(Vec<u8>, u16)> = (0..frames.len())
            .map(|i| (vec![i as u8; 8], frames[i].1))
            .collect();
        let path = folder.path().join(name);
        std::fs::write(&path, gif_of((4, 2), &palette, None, &frames)).unwrap();
        path.display().to_string()
    }

    /// Points at `path`, `side` pixels square, and makes its frames as its
    /// thread would, which the tests never start.
    fn pointed(path: &str, side: usize, now: Instant) {
        assert_eq!(frame(path, side, now), None, "none before the first");
        let n = lock(&PREVIEW).n;
        make(path, side, n);
    }

    /// The colour in the middle of `frame`.
    fn middle(frame: &Pixmap) -> [u8; 3] {
        let (w, h) = frame.size();
        let i = (h / 2 * w + w / 2) * 4;
        frame.rgba()[i..i + 3].try_into().unwrap()
    }

    /// Covering the square, as the thumbnails do, with the delays the GIF
    /// gives, and held whole while they are few.
    #[test]
    fn a_gif_s_frames_are_made_at_the_preview_s_size() {
        let folder = Folder::new("nzxt-preview-size");
        let path = gif(&folder, "three.gif", &[(RED, 4), (GREEN, 20), (BLUE, 0)]);
        pointed(&path, 16, Instant::now());
        let p = lock(&PREVIEW);
        assert!(p.whole);
        let made: Vec<_> = (p.frames.iter())
            .map(|(f, delay)| (f.size(), middle(f), *delay))
            .collect();
        let ms = Duration::from_millis;
        assert_eq!(
            made,
            [
                ((16, 16), RED, ms(40)),
                ((16, 16), GREEN, ms(200)),
                ((16, 16), BLUE, ms(100))
            ]
        );
        assert_eq!(p.bytes, 3 * 16 * 16 * 4);
    }

    /// Its one frame stops it playing as it is made, after which the
    /// window draws again only for its arrival.
    #[test]
    fn a_gif_of_one_frame_arrives_once() {
        let folder = Folder::new("nzxt-preview-one");
        let path = gif(&folder, "one.gif", &[(RED, 10)]);
        let t = Instant::now();
        pointed(&path, 8, t);
        assert!(!playing());
        assert!(arrived());
        assert!(!arrived(), "once");
        assert_eq!(frame(&path, 8, t).map(|f| middle(&f)), Some(RED));
    }

    /// Each for as long as its delay, from when the first shows, and the
    /// first again after the last.
    #[test]
    fn the_frame_for_now_follows_the_gif_s_delays() {
        let folder = Folder::new("nzxt-preview-delays");
        let path = gif(&folder, "three.gif", &[(RED, 10), (GREEN, 20), (BLUE, 10)]);
        let t = Instant::now();
        pointed(&path, 8, t);
        let at = |ms: u64| {
            let now = t + Duration::from_millis(ms);
            middle(&frame(&path, 8, now).expect("a frame"))
        };
        assert_eq!(at(0), RED);
        assert_eq!(at(99), RED);
        assert_eq!(at(100), GREEN);
        assert_eq!(at(299), GREEN);
        assert_eq!(at(300), BLUE);
        assert_eq!(at(400), RED, "again");
        assert!(playing());
    }

    /// The frames of the GIF before go, and its thread, still making them,
    /// adds none to the new one's; with none pointed at, nothing plays.
    #[test]
    fn pointing_at_another_gif_starts_over() {
        let folder = Folder::new("nzxt-preview-another");
        let red = gif(&folder, "red.gif", &[(RED, 10), (RED, 10)]);
        let blue = gif(&folder, "blue.gif", &[(BLUE, 10), (BLUE, 10)]);
        let t = Instant::now();
        pointed(&red, 8, t);
        let before = lock(&PREVIEW).n;
        assert_eq!(frame(&blue, 8, t), None);
        assert!(lock(&PREVIEW).frames.is_empty(), "the red frames go");
        make(&red, 8, before);
        assert!(lock(&PREVIEW).frames.is_empty(), "none from the red thread");
        assert!(playing(), "until the first is made");
        let n = lock(&PREVIEW).n;
        make(&blue, 8, n);
        assert_eq!(frame(&blue, 8, t).map(|f| middle(&f)), Some(BLUE));
        assert_eq!(frame(&blue, 16, t), None, "another side starts over too");
        end();
        assert!(!playing());
        assert_eq!(lock(&PREVIEW).bytes, 0);
    }
}
