//! The video in the card, kept in the state folder so that tonish started
//! again, as after an install, loads it at the card's next opening as it
//! was: where it was, whether it was paused, its volume, mute and speed. A
//! line, `position<TAB>p or -<TAB>volume<TAB>m or -<TAB>speed<TAB>link`,
//! its position `-` for one played from its beginning or live.
//!
//! Its own file rather than a field of the record of what was watched,
//! which holds every video, finished or not: this is the one the card
//! shows, until it is stopped or marked finished.
//!
//! Read the first time it is asked, and kept in memory. Written as the card
//! closes, as the video's core stops, as tonish ends, and every
//! [`EVERY`] while it plays, as the record is.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use tracing::warn;

use super::player::SPEEDS;
use super::watched::EVERY;
use crate::sync::lock;

const FILE: &str = "video-current";

/// The video in the card, and how it plays.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Current {
    pub link: String,
    /// Where it is, in seconds; none from its beginning, as for a live
    /// one, which has no place to come back to.
    pub position: Option<f64>,
    /// As the user left it: a video the card's closing paused plays on.
    pub paused: bool,
    /// mpv's, from 0 to 100.
    pub volume: f64,
    pub muted: bool,
    /// As a factor of the video's own.
    pub speed: f64,
}

impl Current {
    /// `link` played anew, from `position`, at `volume`, unmuted and at
    /// its own speed.
    pub fn new(link: &str, position: Option<f64>, volume: f64) -> Self {
        Self {
            link: link.to_owned(),
            position,
            paused: false,
            volume,
            muted: false,
            speed: 1.0,
        }
    }
}

/// The video in the card, none once it was stopped, whether it changed
/// since it was last written, and when that was.
struct Kept {
    current: Option<Current>,
    changed: bool,
    written: Instant,
}

impl Kept {
    fn read() -> Self {
        Self {
            current: parse(&crate::xdg::read_state(FILE)),
            changed: false,
            written: Instant::now(),
        }
    }
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// Set once a write failed, which is warned of once a run.
static WARNED: AtomicBool = AtomicBool::new(false);

fn with<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    let mut kept = lock(&KEPT);
    f(kept.get_or_insert_with(Kept::read))
}

/// The video in the card, playing or kept to load at its next opening.
pub(super) fn get() -> Option<Current> {
    with(|k| k.current.clone())
}

/// `current` in place of what was in the card.
pub(super) fn start(current: Current) {
    with(|k| {
        k.current = Some(current);
        k.changed = true;
    });
}

/// The video at `link` plays on, changed as `change` changes it; written
/// once [`EVERY`] has passed since the last write. Nothing where `link`
/// is no longer the one in the card, as after a stop, which a late word
/// from its core would otherwise bring back.
pub(super) fn note(link: &str, change: impl FnOnce(&mut Current)) {
    let due = with(|k| {
        let Some(c) = k.current.as_mut().filter(|c| c.link == link) else {
            return false;
        };
        let before = c.clone();
        change(c);
        k.changed |= *c != before;
        k.written.elapsed() >= EVERY
    });
    if due {
        keep();
    }
}

/// No video in the card any more, as after a stop: written at once, so
/// that a restart brings back none.
pub(super) fn forget() {
    let gone = with(|k| {
        let gone = k.current.take().is_some();
        k.changed |= gone;
        gone
    });
    if gone {
        keep();
    }
}

/// Writes it, if it changed since it was last written.
pub(super) fn keep() {
    let mut kept = lock(&KEPT);
    let Some(k) = kept.as_mut().filter(|k| k.changed) else {
        return;
    };
    k.changed = false;
    k.written = Instant::now();
    let lines: Vec<String> = k.current.iter().filter_map(line).collect();
    if let Err(e) = crate::xdg::write_state(FILE, &lines)
        && !WARNED.swap(true, Ordering::Relaxed)
    {
        warn!("current video not written: {e}");
    }
}

/// The file's line, unless it has none it can be read back from: a file
/// whose path holds a newline would read back as two.
fn line(c: &Current) -> Option<String> {
    if c.link.contains('\n') {
        return None;
    }
    let flag = |on: bool, mark: &'static str| if on { mark } else { "-" };
    let position = c
        .position
        .map_or_else(|| "-".to_owned(), |p| format!("{p:.1}"));
    Some(format!(
        "{position}\t{}\t{:.1}\t{}\t{}\t{}",
        flag(c.paused, "p"),
        c.volume,
        flag(c.muted, "m"),
        c.speed,
        c.link
    ))
}

/// The video in the file's first line, if it reads: a line broken by a
/// hand, or with a value out of its range, keeps none.
fn parse(lines: &[String]) -> Option<Current> {
    let number = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
    let mut parts = lines.first()?.splitn(6, '\t');
    let position = match parts.next()? {
        "-" => None,
        p => Some(number(p).filter(|p| *p >= 0.0)?),
    };
    let paused = parts.next()? == "p";
    let volume = number(parts.next()?).filter(|v| (0.0..=100.0).contains(v))?;
    let muted = parts.next()? == "m";
    let (least, most) = (SPEEDS[0], SPEEDS[SPEEDS.len() - 1]);
    let speed = number(parts.next()?).filter(|s| (least..=most).contains(s))?;
    let link = parts.next()?.to_owned();
    (!link.is_empty()).then_some(Current {
        link,
        position,
        paused,
        volume,
        muted,
        speed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As tonish started again reads it, a link with tabs and spaces too;
    /// a line a hand broke, or with a value out of its range, keeps none.
    #[test]
    fn the_current_video_s_line_reads_back_and_a_broken_one_keeps_none() {
        let current = Current {
            link: "/home/me/A clip\twith a tab.mkv".into(),
            position: Some(102.5),
            paused: true,
            volume: 40.0,
            muted: true,
            speed: 1.5,
        };
        let line = line(&current).unwrap();
        assert_eq!(
            line,
            "102.5\tp\t40.0\tm\t1.5\t/home/me/A clip\twith a tab.mkv"
        );
        assert_eq!(parse(&[line]), Some(current.clone()));
        let fresh = Current::new("https://youtu.be/dQw4w9WgXcQ", None, 70.0);
        assert_eq!(parse(&[super::line(&fresh).unwrap()]), Some(fresh));
        assert_eq!(parse(&[]), None);
        for broken in [
            "-1.0\t-\t70.0\t-\t1\tlink",
            "NaN\t-\t70.0\t-\t1\tlink",
            "1.0\t-\t170.0\t-\t1\tlink",
            "1.0\t-\t70.0\t-\t5\tlink",
            "1.0\t-\t70.0\t-\t0.1\tlink",
            "1.0\t-\tloud\t-\t1\tlink",
            "1.0\t-\t70.0\t-\t1\t",
            "1.0\t-\t70.0\t-\t1",
        ] {
            assert_eq!(parse(&[broken.to_owned()]), None, "{broken}");
        }
        let two_lines = Current {
            link: "/home/me/two\nlines.mkv".into(),
            ..current
        };
        assert_eq!(super::line(&two_lines), None);
    }
}
