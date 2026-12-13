//! What was watched of each video, kept in `video-watched` in tonish's
//! state folder ([`crate::xdg::state_file`]), a line each,
//! `at<TAB>position<TAB>length<TAB>f or -<TAB>key`, the newest first: where
//! it was left and how long it is, in seconds, whether it was finished,
//! and when, in seconds since 1970. A video played again starts where it
//! was left, and the recommendations leave out those finished and show how
//! far each started one was watched.
//!
//! Its key is YouTube's id for a YouTube video, which the recommendations'
//! ids match, rather than its link, which comes in several forms; for
//! anything else, the link or the path itself. The record is tonish's own
//! rather than mpv's watch-later files, which mpv names by a hash of the
//! link that the rows couldn't look up, and which would mix with the
//! user's own mpv's.
//!
//! Read the first time it is asked, and kept in memory. Written as a video
//! stops, is replaced, ends or is finished by hand, as its card closes and
//! as tonish ends, and every [`EVERY`] while one plays, so that a crash
//! loses no more than that.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tracing::{debug, warn};

use crate::sync::lock;

const FILE: &str = "video-watched";
/// The most videos kept, the newest: a few tens of kilobytes.
const KEPT: usize = 500;
/// How far in, in seconds, a video starts again where it was left rather
/// than from its beginning, as most players have it.
const RESUME: f64 = 10.0;
/// The share of its length from which it counts as finished: many videos
/// end with credits or a screen of links.
const FINISHED: f64 = 0.95;
/// How often the record is written while a video plays.
pub(super) const EVERY: Duration = Duration::from_secs(30);

/// What was watched of one video.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Watched {
    pub key: String,
    /// Where it was left, in seconds.
    pub position: f64,
    /// In seconds; 0 for one finished by hand before it played.
    pub length: f64,
    pub finished: bool,
    /// When it was last watched, or finished by hand, in seconds since
    /// 1970.
    pub at: i64,
}

/// How much of a video was watched, as a recommendation's row shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Seen {
    Not,
    /// Started, and left this share of the way in, from 0 to 1.
    Partly(f32),
    /// The row is left out.
    Finished,
}

/// The record, newest first, whether it changed since it was last written,
/// and when that was.
struct Record {
    list: Vec<Watched>,
    changed: bool,
    written: Instant,
}

impl Record {
    fn read() -> Self {
        Self {
            list: parse(&crate::xdg::read_state(FILE)),
            changed: false,
            // So that the first write while a video plays comes `EVERY`
            // after it started, not at its first second.
            written: Instant::now(),
        }
    }

    /// The video `key` names, moved to the front as the newest, watched at
    /// `now`: a new one, unwatched, where the record has none.
    fn front(&mut self, key: &str, now: i64) -> &mut Watched {
        match self.list.iter().position(|w| w.key == key) {
            Some(0) => {}
            Some(i) => {
                let w = self.list.remove(i);
                self.list.insert(0, w);
            }
            None => {
                self.list.insert(
                    0,
                    Watched {
                        key: key.to_owned(),
                        position: 0.0,
                        length: 0.0,
                        finished: false,
                        at: now,
                    },
                );
                self.list.truncate(KEPT);
            }
        }
        self.changed = true;
        let w = &mut self.list[0];
        w.at = now;
        w
    }

    fn get(&self, key: &str) -> Option<&Watched> {
        self.list.iter().find(|w| w.key == key)
    }
}

static RECORD: Mutex<Option<Record>> = Mutex::new(None);
/// Set once a write failed, which is warned of once a run.
static WARNED: AtomicBool = AtomicBool::new(false);

fn with<T>(f: impl FnOnce(&mut Record) -> T) -> T {
    let mut record = lock(&RECORD);
    f(record.get_or_insert_with(Record::read))
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

/// The key of the video at `link`: YouTube's id for a YouTube video, the
/// link itself otherwise.
pub(super) fn key(link: &str) -> String {
    youtube_id(link).unwrap_or(link.trim()).to_owned()
}

/// YouTube's id of the video at `link`, in every form a link to one takes:
/// `watch?v=`, `youtu.be/` and `shorts/`, on any of YouTube's hosts, with
/// anything after the id, such as a time.
pub(super) fn youtube_id(link: &str) -> Option<&str> {
    let link = link.trim();
    let rest = (link.strip_prefix("https://"))
        .or_else(|| link.strip_prefix("http://"))
        .unwrap_or(link);
    let (host, path) = rest.split_once('/')?;
    let host = ["www.", "m.", "music."]
        .iter()
        .find_map(|sub| host.strip_prefix(sub))
        .unwrap_or(host);
    let id = match host {
        "youtu.be" => path,
        "youtube.com" => match path.strip_prefix("shorts/") {
            Some(id) => id,
            None => (path.strip_prefix("watch?")?.split('&')).find_map(|p| p.strip_prefix("v="))?,
        },
        _ => return None,
    };
    let end = id
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(id.len());
    Some(&id[..end]).filter(|id| !id.is_empty())
}

/// Where the video at `link` starts, in seconds: where it was left, once
/// that was [`RESUME`] or more in and it wasn't finished; none for its
/// beginning.
pub(super) fn start(link: &str) -> Option<f64> {
    let key = key(link);
    with(|r| {
        (r.get(&key))
            .filter(|w| !w.finished && w.position >= RESUME)
            .map(|w| w.position)
    })
}

/// The video at `link` plays at `position` of its `length`, in seconds:
/// kept, and finished once in its last share past [`FINISHED`]. A video
/// without a length, as a live one, keeps nothing. Written once
/// [`EVERY`] has passed since the last write.
pub(super) fn note(link: &str, position: f64, length: Option<f64>) {
    let Some(length) = length.filter(|l| *l > 0.0) else {
        return;
    };
    let key = key(link);
    let due = with(|r| {
        let w = r.front(&key, now());
        w.position = position;
        w.length = length;
        if !w.finished && position >= FINISHED * length {
            w.finished = true;
            debug!(by = "end", key = %key, "video finished");
        }
        r.written.elapsed() >= EVERY
    });
    if due {
        keep();
    }
}

/// The video at `link`, `length` seconds long, played to its end, which
/// finishes it, and is written at once.
pub(super) fn ended(link: &str, length: Option<f64>) {
    let Some(length) = length.filter(|l| *l > 0.0) else {
        return;
    };
    let key = key(link);
    with(|r| {
        let w = r.front(&key, now());
        w.position = length;
        w.length = length;
        if !w.finished {
            w.finished = true;
            debug!(by = "end", key = %key, "video finished");
        }
    });
    keep();
}

/// The video `key` names marked finished by hand, played or not, which is
/// written at once.
pub(super) fn finish(key: &str) {
    with(|r| r.front(key, now()).finished = true);
    debug!(by = "hand", key = %key, "video finished");
    keep();
}

/// How much was watched of each of the videos `keys` name.
pub(super) fn seen<'a>(keys: impl IntoIterator<Item = &'a str>) -> Vec<Seen> {
    with(|r| {
        (keys.into_iter())
            .map(|key| match r.get(key) {
                Some(w) if w.finished => Seen::Finished,
                Some(w) if w.length > 0.0 && w.position > 0.0 => {
                    Seen::Partly((w.position / w.length).clamp(0.0, 1.0) as f32)
                }
                _ => Seen::Not,
            })
            .collect()
    })
}

/// Writes the record, if it changed since it was last written.
pub(crate) fn keep() {
    let mut record = lock(&RECORD);
    let Some(r) = record.as_mut().filter(|r| r.changed) else {
        return;
    };
    r.changed = false;
    r.written = Instant::now();
    // While holding the record, so that a write from the player's thread
    // and one from the shell's can't land in the wrong order.
    if let Err(e) = crate::xdg::write_state(FILE, &lines(&r.list))
        && !WARNED.swap(true, Ordering::Relaxed)
    {
        warn!("video record not written: {e}");
    }
}

/// The record in the file's `lines`. A file broken by hand loses the lines
/// that can't be read, not the rest.
fn parse(lines: &[String]) -> Vec<Watched> {
    let seconds = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
    (lines.iter())
        .filter_map(|line| {
            let mut parts = line.splitn(5, '\t');
            let at = parts.next()?.parse().ok()?;
            let position = seconds(parts.next()?)?;
            let length = seconds(parts.next()?)?;
            let finished = parts.next()? == "f";
            let key = parts.next()?.to_owned();
            (!key.is_empty()).then_some(Watched {
                key,
                position,
                length,
                finished,
                at,
            })
        })
        .take(KEPT)
        .collect()
}

/// A line each, but for a key with a newline in it, as a file's path may
/// have, which would read back as two.
fn lines(list: &[Watched]) -> Vec<String> {
    (list.iter())
        .filter(|w| !w.key.contains('\n'))
        .map(|w| {
            let f = if w.finished { "f" } else { "-" };
            format!(
                "{}\t{:.1}\t{:.1}\t{f}\t{}",
                w.at, w.position, w.length, w.key
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

    /// The share a recommendation's row shows of the video at `link`.
    fn seen_of(link: &str) -> Seen {
        seen([key(link).as_str()])[0]
    }

    /// On every host YouTube has, with a time, a playlist or a tracker after
    /// it; and for anything else, the link or the path as it is.
    #[test]
    fn a_youtube_link_s_key_is_its_id_in_every_form() {
        for link in [
            LINK,
            "http://youtube.com/watch?v=dQw4w9WgXcQ",
            "www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://m.youtube.com/watch?feature=share&v=dQw4w9WgXcQ&t=42s",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RD",
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            " https://youtu.be/dQw4w9WgXcQ#t=10 ",
        ] {
            assert_eq!(key(link), "dQw4w9WgXcQ", "{link}");
        }
        for other in [
            "https://www.youtube.com/playlist?list=PL0123",
            "https://www.youtube.com/watch?list=PL0123",
            "https://www.youtube.com/watch?v=",
            "https://vimeo.com/76979871",
            "https://notyoutube.com/watch?v=dQw4w9WgXcQ",
            "/home/me/A clip.mkv",
        ] {
            assert_eq!(youtube_id(other), None, "{other}");
            assert_eq!(key(other), other, "{other}");
        }
    }

    #[test]
    fn a_video_left_in_its_first_ten_seconds_starts_from_the_beginning() {
        note(LINK, 9.9, Some(365.0));
        assert_eq!(start(LINK), None);
        note(LINK, 10.0, Some(365.0));
        assert_eq!(start(LINK), Some(10.0));
    }

    /// Played into it, or to its end, and the row goes from the
    /// recommendations.
    #[test]
    fn the_last_five_percent_counts_as_finished() {
        let other = "https://youtu.be/abcdefghijk";
        note(LINK, 0.95 * 200.0 - 0.5, Some(200.0));
        assert!(matches!(seen_of(LINK), Seen::Partly(s) if (s - 0.9475).abs() < 1e-4));
        note(LINK, 0.95 * 200.0, Some(200.0));
        assert_eq!(seen_of(LINK), Seen::Finished);
        // Seeking back after keeps it finished.
        note(LINK, 20.0, Some(200.0));
        assert_eq!(seen_of(LINK), Seen::Finished);
        note(other, 30.0, Some(200.0));
        ended(other, Some(200.0));
        assert_eq!(seen_of(other), Seen::Finished);
    }

    /// Finished at its end or by hand, played or not.
    #[test]
    fn a_finished_video_starts_from_the_beginning() {
        note(LINK, 360.0, Some(365.0));
        assert_eq!(start(LINK), None);
        let other = "https://youtu.be/abcdefghijk";
        note(other, 120.0, Some(365.0));
        assert_eq!(start(other), Some(120.0));
        finish(&key(other));
        assert_eq!(start(other), None);
        finish("neverplayed");
        assert_eq!(seen(["neverplayed"]), [Seen::Finished]);
    }

    /// The newest first: a video played again moves to the front, and the
    /// 501st newest goes.
    #[test]
    fn the_record_keeps_the_newest_500() {
        let link = |i: usize| format!("/home/me/clip {i}.mkv");
        for i in 0..=KEPT {
            note(&link(i), 60.0, Some(120.0));
        }
        let keys = || with(|r| r.list.iter().map(|w| w.key.clone()).collect::<Vec<_>>());
        assert_eq!(keys().len(), KEPT);
        assert_eq!(keys()[0], link(KEPT));
        assert_eq!(start(&link(0)), None, "the oldest went");
        assert_eq!(start(&link(1)), Some(60.0));
        note(&link(1), 61.0, Some(120.0));
        assert_eq!((keys()[0].clone(), keys().len()), (link(1), KEPT));
    }

    /// With no length, as a live stream has, there is no place to come back
    /// to, and its row shows nothing.
    #[test]
    fn a_live_video_keeps_no_record() {
        note(LINK, 120.0, None);
        ended(LINK, None);
        note(LINK, 120.0, Some(0.0));
        assert_eq!(start(LINK), None);
        assert_eq!(seen_of(LINK), Seen::Not);
        assert!(with(|r| r.list.is_empty()));
    }

    /// As tonish started again reads it; a line broken by hand is lost
    /// alone, and a key with a newline isn't written.
    #[test]
    fn the_record_reads_back_what_it_wrote_and_skips_a_broken_line() {
        let watched = |key: &str, position, finished| Watched {
            key: key.into(),
            position,
            length: 365.0,
            finished,
            at: 1_765_000_000,
        };
        let list = [
            watched("dQw4w9WgXcQ", 102.5, false),
            watched("/home/me/A clip\twith a tab.mkv", 365.0, true),
            watched("/home/me/two\nlines.mkv", 1.0, false),
        ];
        let mut lines = lines(&list);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "1765000000\t102.5\t365.0\t-\tdQw4w9WgXcQ");
        lines.insert(1, "1765000000\tlots\t365.0\t-\tbroken".into());
        lines.push("1765000000\t-1.0\t365.0\t-\tbefore its start".into());
        lines.push("1765000000\t1.0\t365.0\t-\t".into());
        assert_eq!(parse(&lines), list[..2]);
    }
}
