//! The user's YouTube recommendations, which the card shows with nothing
//! playing: yt-dlp's `:ytrec` feed, read with the login of the browser
//! `video.login` names. The feed loads as the card opens, once
//! [`Feed::due`] says so, and on a refresh, never by itself. A load runs
//! on a thread of its own, which has the first rows resolved ahead, then
//! fetches the thumbnails, and ends.

use std::io;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Zoned};
use serde::Deserialize;
use tracing::{info, warn};

use super::{ahead, thumbs};
use crate::children;
use crate::config::VideoSettings;
use crate::sync::lock;

/// How many videos a load asks for: about 30 remain once those finished
/// are left out, which is what the first page of the feed brought.
const COUNT: usize = 50;

/// How old the last load may be before the card's opening loads again:
/// opened and closed a few times, the card shows what it has rather than
/// run yt-dlp at each opening.
const EVERY: SignedDuration = SignedDuration::from_mins(10);

/// How long yt-dlp may take before it is ended, as where YouTube doesn't
/// answer.
pub(super) const LIMIT: Duration = Duration::from_secs(30);

/// A video in the feed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    /// YouTube's, which names its thumbnail in the cache.
    pub id: String,
    /// What a click on it plays.
    pub link: String,
    pub title: String,
    /// Empty where yt-dlp names none, as for one in 30 when measured.
    pub channel: String,
    /// In seconds; none for a live video, and where YouTube gives none.
    pub length: Option<u32>,
    pub live: bool,
    /// The address of its thumbnail; none for a playlist, which has no
    /// such address.
    pub thumb: Option<String>,
}

/// A load that came back, and when.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loaded {
    pub entries: Arc<[Entry]>,
    pub at: Zoned,
}

/// The feed as the card shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Feed {
    #[default]
    Unloaded,
    /// yt-dlp runs, and the card shows the load before, `last`, until it
    /// ends.
    Loading {
        last: Option<Loaded>,
    },
    Ready(Loaded),
    /// The load that ended at `at` failed, for `reason`, and the card shows
    /// the one before, `last`.
    Failed {
        reason: String,
        at: Zoned,
        last: Option<Loaded>,
    },
    /// yt-dlp isn't there to load with.
    NoYtDlp,
}

impl Feed {
    /// The last load that came back, which the card shows.
    pub fn loaded(&self) -> Option<&Loaded> {
        match self {
            Feed::Ready(l) => Some(l),
            Feed::Loading { last } | Feed::Failed { last, .. } => last.as_ref(),
            Feed::Unloaded | Feed::NoYtDlp => None,
        }
    }

    pub fn entries(&self) -> &[Entry] {
        self.loaded().map_or(&[], |l| &l.entries)
    }

    /// Whether the card's opening at `now` loads it again: once the last
    /// load, which may have failed, is older than [`EVERY`], and while
    /// yt-dlp is missing, which it may no longer be.
    pub fn due(&self, now: &Zoned) -> bool {
        let stale = |at: &Zoned| now.duration_since(at) >= EVERY;
        match self {
            Feed::Unloaded | Feed::NoYtDlp => true,
            Feed::Loading { .. } => false,
            Feed::Ready(l) => stale(&l.at),
            Feed::Failed { at, .. } => stale(at),
        }
    }
}

/// Why a load failed.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Failure {
    /// yt-dlp couldn't start, as it isn't there.
    Missing(String),
    /// yt-dlp failed, as it says, or took too long.
    Said(String),
}

static FEED: Mutex<Feed> = Mutex::new(Feed::Unloaded);

pub(crate) fn feed() -> Feed {
    lock(&FEED).clone()
}

/// `login` as yt-dlp's `--cookies-from-browser` takes it, a `~` at the
/// start of its profile's path the home folder: yt-dlp reads the path as
/// it is (`_extract_firefox_cookies` in its `cookies.py`), and neither it
/// nor mpv has a shell expand it.
pub(super) fn browser(login: &str) -> String {
    let login = login.trim();
    let Some((name, rest)) = login.split_once(':') else {
        return login.to_owned();
    };
    if !rest.starts_with('~') {
        return login.to_owned();
    }
    let (profile, container) = rest.split_at(rest.find("::").unwrap_or(rest.len()));
    match crate::xdg::expand(profile) {
        Some(path) => format!("{name}:{}{container}", path.display()),
        None => login.to_owned(),
    }
}

/// yt-dlp's command line that loads the feed with `login`, as one JSON
/// document, each entry only as the feed names it.
pub(super) fn command(login: &str) -> Command {
    let mut c = Command::new("yt-dlp");
    c.args(["--cookies-from-browser", &browser(login)])
        .args(["--flat-playlist", "--playlist-items", &format!("1:{COUNT}")])
        .args(["-J", ":ytrec"]);
    c
}

/// What yt-dlp's `-J` prints of a feed.
#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    entries: Vec<Option<Raw>>,
}

/// An entry as yt-dlp prints it (`_extract_video` and
/// `_extract_lockup_view_model` in its `youtube/_tab.py`), any field of
/// which may be missing or null.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Raw {
    id: Option<String>,
    url: Option<String>,
    title: Option<String>,
    channel: Option<String>,
    duration: Option<f64>,
    live_status: Option<String>,
    /// `Youtube` for a video, `YoutubeTab` for a playlist.
    ie_key: Option<String>,
}

impl Raw {
    /// The entry, none without an id or a title, which a row can't show.
    fn entry(self) -> Option<Entry> {
        let id = self.id.filter(|id| !id.is_empty())?;
        let title = self.title.map(|t| t.trim().to_owned());
        let title = title.filter(|t| !t.is_empty())?;
        let live = self.live_status.as_deref() == Some("is_live");
        let link = (self.url.filter(|u| !u.is_empty()))
            .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={id}"));
        let length = (self.duration)
            .filter(|d| !live && *d > 0.0)
            .map(|d| d.round() as u32);
        // YouTube's own 480 × 360 JPEG, rather than the thumbnails yt-dlp
        // lists, which are WebP whatever their names say, and which
        // `picture::decode` can't read. Its picture, between black bars
        // above and below, is the 16:9 that `picture::cover` cuts out of
        // it, 480 wide, which covers a row's at every scale up to 4.
        let video = self.ie_key.as_deref().is_none_or(|k| k == "Youtube");
        let thumb = video.then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        Some(Entry {
            id,
            link,
            title,
            channel: self.channel.unwrap_or_default(),
            length,
            live,
            thumb,
        })
    }
}

/// The entries in yt-dlp's `json`, but those without an id or a title.
pub(super) fn entries(json: &str) -> Result<Vec<Entry>, String> {
    let page: Page = serde_json::from_str(json).map_err(|e| format!("yt-dlp's answer: {e}"))?;
    Ok((page.entries.into_iter().flatten())
        .filter_map(Raw::entry)
        .collect())
}

/// What yt-dlp says went wrong: its last error, without its `ERROR: `, or
/// else the last line it wrote.
pub(super) fn said(errors: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(errors);
    let lines = || text.lines().rev().map(str::trim).filter(|l| !l.is_empty());
    let line = lines()
        .find(|l| l.starts_with("ERROR:"))
        .or_else(|| lines().next())?;
    Some(line.trim_start_matches("ERROR:").trim().to_owned())
}

/// The card opened with nothing playing: the feed loads with `video.login`
/// of the video's `settings`, if it is due to, or else its first rows are
/// resolved ahead, those that aren't, as the load's would be. Without a
/// login, nothing loads.
pub(crate) fn opened(settings: &VideoSettings) {
    if settings.login.trim().is_empty() {
        return;
    }
    let feed = lock(&FEED);
    if feed.due(&Zoned::now()) {
        drop(feed);
        return load(settings);
    }
    let shown = feed.loaded().map(|l| Arc::clone(&l.entries));
    drop(feed);
    if let Some(entries) = shown {
        ahead::queue(&entries, settings);
    }
}

/// Loads the feed with `video.login` of the video's `settings` whatever
/// its age, unless a load runs. False without a login, where nothing
/// loads.
pub(crate) fn refresh(settings: &VideoSettings) -> bool {
    if settings.login.trim().is_empty() {
        return false;
    }
    load(settings);
    true
}

fn load(settings: &VideoSettings) {
    {
        let mut feed = lock(&FEED);
        if matches!(*feed, Feed::Loading { .. }) {
            return;
        }
        let last = feed.loaded().cloned();
        *feed = Feed::Loading { last };
    }
    super::tell();
    #[cfg(test)]
    if let Some(loaded) = super::stand_in::load_feed() {
        if let Some(entries) = ended(loaded, Duration::ZERO) {
            ahead::queue(&entries, settings);
        }
        return;
    }
    let settings = settings.clone();
    let started = std::thread::Builder::new()
        .name("video feed".into())
        .spawn(move || {
            let started = Instant::now();
            let loaded = run(&settings.login);
            if let Some(entries) = ended(loaded, started.elapsed()) {
                ahead::queue(&entries, &settings);
                thumbs::fetch(&entries);
                super::tell();
            }
        });
    if let Err(e) = started {
        let reason = format!("no thread to load on: {e}");
        ended(Err(Failure::Said(reason)), Duration::ZERO);
    }
}

/// Runs yt-dlp to its end, or for [`LIMIT`] at the most.
fn run(login: &str) -> Result<Vec<Entry>, Failure> {
    let out = children::output_within(&mut command(login), LIMIT).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Failure::Missing(e.to_string()),
        _ => Failure::Said(e.to_string()),
    })?;
    if !out.status.success() {
        let reason = said(&out.stderr).unwrap_or_else(|| format!("yt-dlp {}", out.status));
        return Err(Failure::Said(reason));
    }
    entries(&String::from_utf8_lossy(&out.stdout)).map_err(Failure::Said)
}

/// The feed after a load that took `took` came back with `loaded`, and
/// its entries where it worked.
fn ended(loaded: Result<Vec<Entry>, Failure>, took: Duration) -> Option<Arc<[Entry]>> {
    let mut feed = lock(&FEED);
    let last = feed.loaded().cloned();
    let (after, entries) = match loaded {
        Ok(entries) => {
            info!(count = entries.len(), took = ?took, "recommendations loaded");
            let entries: Arc<[Entry]> = entries.into();
            let ready = Feed::Ready(Loaded {
                entries: Arc::clone(&entries),
                at: Zoned::now(),
            });
            (ready, Some(entries))
        }
        Err(Failure::Missing(e)) => {
            warn!("recommendations need yt-dlp: {e}");
            (Feed::NoYtDlp, None)
        }
        Err(Failure::Said(reason)) => {
            warn!("recommendations could not load: {reason}");
            let at = Zoned::now();
            (Feed::Failed { reason, at, last }, None)
        }
    };
    *feed = after;
    drop(feed);
    super::tell();
    entries
}
