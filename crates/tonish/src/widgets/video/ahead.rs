//! Links resolved ahead, so that a click on a recommendation starts it at
//! once: yt-dlp runs on it before the click, as mpv's ytdl hook would run
//! it, which takes 2 to 5 s, and its answer waits in tonish's memory. A
//! shim, which the hook runs in place of yt-dlp, prints it. That took
//! 0.25 s from the hook's start to the first frame, against 0.56 s with
//! yt-dlp's own `--load-info-json`, which starts Python (mpv on the command
//! line, Big Buck Bunny, 3 runs each, December 2026). Handing mpv the
//! stream's addresses instead would leave tonish to rebuild what the hook
//! makes of the answer: its tracks, subtitles, headers, chapters and title.
//!
//! A row the pointer rests on is resolved, and the first [`TOP`] rows the
//! card shows, as it opens with nothing playing and as the feed loads. A
//! resolve takes the login exactly when a load would ([`login::takes`]),
//! and one the bot check refuses without it goes again at once with it, as
//! YouTube then wants it from this machine for a while.
//!
//! An answer made with the login holds the browser's cookies, so no answer
//! is ever written to a file. Each load given a shim gets a named pipe of
//! its own, which a thread writes the answer into once the shim opens it
//! and the answer is there: a click on a row still resolving has the shim
//! wait on the pipe, rather than run yt-dlp a second time.
//!
//! An answer is kept [`KEEP`], well within the 6 h that YouTube's stream
//! addresses in it last (their `expire=`). The pipes and shims go as tonish
//! ends, and at the first resolve after it starts, for those a crash left.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use rustix::fs::{Mode, OFlags};
use tracing::debug;

use super::feed::{self, Entry};
use super::login::{self, Asked};
use super::{player, watched};
use crate::children;
use crate::config::{Quality, VideoSettings};
use crate::sync::{self, lock};

/// How many rows the card's opening and a load resolve: those that show
/// above the fold.
const TOP: usize = 3;

/// How many resolves run at once, each a yt-dlp of 2 to 5 s of a core.
const AT_ONCE: usize = 2;

/// How long an answer is used, and a failed resolve isn't tried again.
const KEEP: Duration = Duration::from_secs(60 * 60);

/// How long a pipe's writer waits for the resolve it hands on to end: a
/// run, and one again with the login after the bot check, each ended
/// within [`feed::LIMIT`].
const ANSWER_WAIT: Duration = feed::LIMIT.saturating_mul(2);

/// How long a pipe's writer waits for its shim to open it, as a load that
/// ended first never does: a resolve's limit. Short under test, which
/// waits for it to pass.
#[cfg(not(test))]
const SHIM_WAIT: Duration = feed::LIMIT;
#[cfg(test)]
const SHIM_WAIT: Duration = Duration::from_secs(2);

/// The line a pipe starts with where an answer follows, which the shim
/// looks for: a pipe closed with nothing has the shim run yt-dlp.
const MARK: &str = "answer";

/// An answer, as yt-dlp printed it. Its `Debug` gives its size alone, as
/// one made with the login holds the browser's cookies.
#[derive(Clone)]
struct Answer(Arc<[u8]>);

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Answer({} bytes)", self.0.len())
    }
}

/// What became of a link asked for.
#[derive(Clone, Debug)]
enum Outcome {
    /// Waiting for one of the [`AT_ONCE`] runs.
    Queued,
    Running,
    Answered(Answer),
    Failed,
}

/// A link asked for, with the format yt-dlp is asked for, the login of
/// the settings it was asked with, and since when its outcome is what it
/// is.
struct Resolve {
    link: String,
    format: String,
    login: String,
    outcome: Outcome,
    at: Instant,
}

impl Resolve {
    /// Whether an answer or a failure is older than [`KEEP`], and goes.
    fn stale(&self) -> bool {
        matches!(self.outcome, Outcome::Answered(_) | Outcome::Failed) && self.at.elapsed() >= KEEP
    }
}

/// The links asked for, by `<id>-<quality>`, and those queued, the next
/// first.
struct Ahead {
    resolves: BTreeMap<String, Resolve>,
    queue: VecDeque<String>,
    running: usize,
    /// Whether the folder was cleared of what a tonish before left.
    swept: bool,
}

static AHEAD: Mutex<Ahead> = Mutex::new(Ahead {
    resolves: BTreeMap::new(),
    queue: VecDeque::new(),
    running: 0,
    swept: false,
});

/// Woken as a resolve ends or goes, for the writers that wait for it.
static ENDED: Condvar = Condvar::new();

/// The loads given a shim, which name their pipes apart.
static HANDED: AtomicU64 = AtomicU64::new(0);

/// A load's shim, which mpv's ytdl hook runs in place of yt-dlp. It goes
/// once the last copy is dropped, with the core that may run it: the load
/// again with the login runs it a second time, after its pipe went, which
/// has it run yt-dlp with the login.
#[derive(Debug, PartialEq)]
pub(super) struct Shim {
    script: PathBuf,
}

impl Shim {
    pub fn path(&self) -> &Path {
        &self.script
    }

    /// The script, and `pipe`, which only the user may open.
    fn make(&self, pipe: &Path) -> io::Result<()> {
        let text = script(pipe).ok_or_else(|| io::Error::other("a path that isn't UTF-8"))?;
        fs::create_dir_all(pipe.parent().unwrap_or(Path::new(".")))?;
        rustix::fs::mkfifoat(rustix::fs::CWD, pipe, Mode::RUSR | Mode::WUSR)?;
        // Closed before mpv gets its path: a script still open to write
        // can't run (ETXTBSY).
        let mut file = (fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true))
        .mode(0o700)
        .open(&self.script)?;
        file.write_all(text.as_bytes())
    }
}

impl Drop for Shim {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.script);
    }
}

/// `video` in tonish's runtime folder, for the shims and their pipes; none
/// where its path isn't UTF-8 or holds a `:` or a `,`, where the hook would
/// split the shim's path. Under test, the folder the test gave, or none,
/// which keeps out of the user's.
fn folder() -> Option<PathBuf> {
    #[cfg(test)]
    let folder = super::stand_in::ahead_folder()?;
    #[cfg(not(test))]
    let folder = crate::xdg::runtime_folder().join("video");
    let plain = (folder.to_str()).is_some_and(|f| !f.contains([':', ',']));
    plain.then_some(folder)
}

/// The name of video `id`'s answer at `quality`, which an answer for
/// another quality doesn't serve.
fn stem(id: &str, quality: Quality) -> String {
    match quality.height() {
        Some(height) => format!("{id}-{height}"),
        None => format!("{id}-best"),
    }
}

/// The shim's text, which mpv's ytdl hook runs in place of yt-dlp: it
/// waits on `pipe` and prints the answer that follows [`MARK`], or else
/// runs yt-dlp with the hook's own arguments, as after a resolve that
/// failed, and where the pipe went. sh's `read` takes a pipe a byte at a
/// time, which leaves the answer to `cat`: holding it in a variable took
/// 25 ms for 676 kB, against 1.7 ms (bash as sh, 15 runs each, December
/// 2026). None for a path that isn't UTF-8.
pub(super) fn script(pipe: &Path) -> Option<String> {
    let pipe = quoted(pipe)?;
    Some(format!(
        "#!/bin/sh\n\
         # mpv's ytdl hook runs this in place of yt-dlp: tonish resolved the link ahead,\n\
         # and writes its answer into the pipe, or nothing, which leaves it to yt-dlp.\n\
         {{ IFS= read -r first && [ \"$first\" = {MARK} ] && exec cat; }} 2>/dev/null < {pipe}\n\
         exec yt-dlp \"$@\"\n"
    ))
}

/// `path` in single quotes, as sh takes it whole.
fn quoted(path: &Path) -> Option<String> {
    Some(format!("'{}'", path.to_str()?.replace('\'', r"'\''")))
}

/// yt-dlp's command line that mpv's ytdl hook runs for `link`, asking for
/// `format`, with the YouTube clients and the browser's `login` where
/// there is one, as [`player::raw_options`] gives them to
/// `ytdl-raw-options` (`run_ytdl_hook` in mpv's ytdl_hook.lua, libmpv
/// 0.42.0), whose answer the hook takes as its own.
pub(super) fn command(link: &str, format: &str, login: Option<&str>) -> Command {
    let mut c = Command::new("yt-dlp");
    c.args(["--no-warnings", "-J", "--flat-playlist"])
        .args(["--sub-format", "ass/srt/best"])
        .args(["--format", format])
        .args(["--extractor-args", player::CLIENTS]);
    if let Some(login) = login {
        c.args(["--cookies-from-browser", &feed::browser(login)]);
    }
    c.args([
        "--sub-langs",
        "all",
        "--write-srt",
        "--no-playlist",
        "--",
        link,
    ]);
    c
}

/// A shim that hands mpv's ytdl hook the answer for `link` at `quality`,
/// for one load, where the answer is there or its resolve runs. Its pipe
/// is the load's own, and a thread of its own writes into it. An answer
/// older than [`KEEP`] goes.
pub(super) fn shim(link: &str, quality: Quality) -> Option<Arc<Shim>> {
    let id = watched::youtube_id(link)?;
    let folder = folder()?;
    let stem = stem(id, quality);
    {
        let mut ahead = lock(&AHEAD);
        let resolve = ahead.resolves.get(&stem).filter(|r| r.link == link)?;
        let (stale, serves) = (
            resolve.stale(),
            matches!(resolve.outcome, Outcome::Running | Outcome::Answered(_)),
        );
        if stale {
            ahead.resolves.remove(&stem);
        }
        if stale || !serves {
            return None;
        }
    }
    let name = format!("{stem}.{}", HANDED.fetch_add(1, Ordering::Relaxed));
    let pipe = folder.join(format!("{name}.pipe"));
    let shim = Shim {
        script: folder.join(format!("{name}.sh")),
    };
    if let Err(e) = shim.make(&pipe) {
        debug!(link = %link, reason = %e, "video could not be handed over as resolved ahead");
        let _ = fs::remove_file(&pipe);
        return None;
    }
    let started = std::thread::Builder::new()
        .name("video pipe".into())
        .spawn({
            let (link, pipe) = (link.to_owned(), pipe.clone());
            move || hand(&link, &stem, &pipe)
        });
    if let Err(e) = started {
        debug!(link = %link, reason = %e, "video could not be handed over as resolved ahead");
        let _ = fs::remove_file(&pipe);
        return None;
    }
    Some(Arc::new(shim))
}

/// Resolves `entry` ahead, the row the pointer rested on, before those
/// queued.
pub(super) fn resolve(entry: &Entry, settings: &VideoSettings) {
    ask(entry, settings, true);
}

/// Resolves the first [`TOP`] rows the card shows of `entries` ahead,
/// those finished left out, after those asked for before; while a card
/// shows the video, as a load that came back after it closed asks for
/// none.
pub(super) fn queue(entries: &[Entry], settings: &VideoSettings) {
    if !player::card_open() {
        return;
    }
    for (entry, _) in super::recommended(entries).into_iter().take(TOP) {
        ask(entry, settings, false);
    }
}

/// No card shows the video any more: the rows queued aren't resolved.
/// Those running end, and keep their answers.
pub(super) fn card_closed() {
    let mut ahead = lock(&AHEAD);
    for stem in std::mem::take(&mut ahead.queue) {
        ahead.resolves.remove(&stem);
    }
    drop(ahead);
    ENDED.notify_all();
}

/// Deletes every shim and pipe, as tonish ends, as no mpv of its own runs
/// them after.
pub(super) fn forget() {
    if let Some(folder) = folder() {
        let _ = fs::remove_dir_all(folder);
    }
}

/// Resolves `entry` as the video's `settings` say, `first` before those
/// queued, unless its answer is there, its resolve runs or is queued, or
/// its id is other than its link's, as one of other characters than
/// YouTube's is, which could name a file elsewhere.
fn ask(entry: &Entry, settings: &VideoSettings, first: bool) {
    let Some(folder) = folder() else {
        return;
    };
    if watched::youtube_id(&entry.link) != Some(entry.id.as_str()) {
        return;
    }
    let stem = stem(&entry.id, settings.quality);
    let mut ahead = lock(&AHEAD);
    if !ahead.swept {
        let _ = fs::remove_dir_all(&folder);
        ahead.swept = true;
    }
    ahead.resolves.retain(|_, r| !r.stale());
    match ahead.resolves.get(&stem) {
        Some(r) if first && matches!(r.outcome, Outcome::Queued) => {
            ahead.queue.retain(|s| *s != stem);
            ahead.queue.push_front(stem);
            return;
        }
        Some(_) => return,
        None => {}
    }
    let resolve = Resolve {
        link: entry.link.clone(),
        format: player::format(settings.quality),
        login: settings.login.clone(),
        outcome: Outcome::Queued,
        at: Instant::now(),
    };
    ahead.resolves.insert(stem.clone(), resolve);
    match first {
        true => ahead.queue.push_front(stem),
        false => ahead.queue.push_back(stem),
    }
    ahead.next();
}

impl Ahead {
    /// Starts the resolves queued, while fewer than [`AT_ONCE`] run.
    fn next(&mut self) {
        while self.running < AT_ONCE
            && let Some(stem) = self.queue.pop_front()
        {
            self.start(stem);
        }
    }

    /// Starts the resolve of `stem` on a thread of its own, with the login
    /// where a load would take it as it starts.
    fn start(&mut self, stem: String) {
        let Some(resolve) = self.resolves.get_mut(&stem) else {
            return;
        };
        let login = login::takes(&resolve.login).then(|| resolve.login.clone());
        let (link, format) = (resolve.link.clone(), resolve.format.clone());
        #[cfg(test)]
        let login_taken = login.is_some();
        let started = std::thread::Builder::new()
            .name("video ahead".into())
            .spawn({
                let (link, stem) = (link.clone(), stem.clone());
                move || {
                    let started = Instant::now();
                    let answer = run(&link, &format, login.as_deref());
                    ended(&link, &stem, login.is_some(), answer, started.elapsed());
                }
            });
        match started {
            Ok(_) => {
                #[cfg(test)]
                super::stand_in::started(&link, login_taken);
                resolve.outcome = Outcome::Running;
                self.running += 1;
            }
            Err(e) => {
                debug!(link = %link, reason = %e, "video could not be resolved ahead");
                resolve.outcome = Outcome::Failed;
                resolve.at = Instant::now();
            }
        }
    }
}

/// Runs yt-dlp on `link` to its end, or for [`feed::LIMIT`] at the most:
/// its answer, or its stderr or why it didn't run.
fn run(link: &str, format: &str, login: Option<&str>) -> Result<Vec<u8>, String> {
    #[cfg(test)]
    if let Some(answer) = super::stand_in::resolve(link, login.is_some()) {
        return answer;
    }
    let out = children::output_within(&mut command(link, format, login), feed::LIMIT)
        .map_err(|e| e.to_string())?;
    match out.status.success() && !out.stdout.is_empty() {
        true => Ok(out.stdout),
        false => Err(String::from_utf8_lossy(&out.stderr).into_owned()),
    }
}

/// The resolve of `link`, by `stem`, `with_login` or not, ended after
/// `took` with `answer`, and the next queued starts. One the bot check
/// refused without the login goes again with it, first, where one is set:
/// the check wants it from this machine, not for this video.
fn ended(
    link: &str,
    stem: &str,
    with_login: bool,
    answer: Result<Vec<u8>, String>,
    took: Duration,
) {
    let mut again = false;
    let outcome = match answer {
        Ok(json) => {
            debug!(link = %link, took = ?took, "video resolved ahead");
            Outcome::Answered(Answer(json.into()))
        }
        Err(said) => {
            again = login::heard(&said) == Asked::Bot && !with_login;
            let reason = feed::said(said.as_bytes()).unwrap_or_default();
            debug!(link = %link, reason = %reason, "video could not be resolved ahead");
            Outcome::Failed
        }
    };
    let mut ahead = lock(&AHEAD);
    ahead.running = ahead.running.saturating_sub(1);
    if let Some(resolve) = ahead.resolves.get_mut(stem) {
        resolve.at = Instant::now();
        resolve.outcome = match again && login::takes(&resolve.login) {
            true => {
                debug!(link = %link, "video resolved ahead again with the login");
                Outcome::Queued
            }
            false => outcome,
        };
        if matches!(resolve.outcome, Outcome::Queued) {
            ahead.queue.push_front(stem.to_owned());
        }
    }
    ahead.next();
    drop(ahead);
    ENDED.notify_all();
}

/// Hands the answer of `stem`'s resolve to the shim that reads `pipe`, for
/// a load of `link`: once the shim opens it and the answer is there, after
/// [`MARK`]; or nothing, after which the shim runs yt-dlp. The pipe goes
/// before it closes, so that no shim opens it after, to wait for good.
fn hand(link: &str, stem: &str, pipe: &Path) {
    let file = opened(pipe);
    if let Some(mut file) = file.as_ref()
        && let Some(answer) = answer(stem)
    {
        let mark = format!("{MARK}\n");
        let written = (file.write_all(mark.as_bytes())).and_then(|()| file.write_all(&answer.0));
        if let Err(e) = written {
            debug!(link = %link, reason = %e, "video could not be handed over as resolved ahead");
        }
    }
    let _ = fs::remove_file(pipe);
    drop(file);
}

/// `pipe`, open to write into once its shim opens it to read, which a
/// FIFO's open waits for; none where no shim came within [`SHIM_WAIT`],
/// as for a load that ended first, or that the card's closing held back.
fn opened(pipe: &Path) -> Option<fs::File> {
    let (open, done) = mpsc::channel::<()>();
    std::thread::scope(|s| {
        // A FIFO's open takes no time limit, so the watch lets it go on.
        let watch = std::thread::Builder::new()
            .name("video pipe".into())
            .spawn_scoped(s, move || {
                let late = done.recv_timeout(SHIM_WAIT) == Err(RecvTimeoutError::Timeout);
                if late {
                    close_off(pipe);
                }
                late
            });
        let watch = match watch {
            Ok(watch) => watch,
            Err(e) => {
                debug!(reason = %e, "video could not be handed over as resolved ahead");
                close_off(pipe);
                return None;
            }
        };
        let file = fs::OpenOptions::new().write(true).open(pipe);
        drop(open);
        let late = watch.join().unwrap_or(false);
        file.ok().filter(|_| !late)
    })
}

/// Removes `pipe`, letting go of the opens that wait on it, the shim's to
/// read and the writer's: open at both ends, a FIFO waits for neither
/// (fifo(7), on Linux). A shim that opens it in between reads nothing, and
/// none finds it after, to wait for good.
fn close_off(pipe: &Path) {
    let flags = OFlags::RDWR | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let both = rustix::fs::open(pipe, flags, Mode::empty());
    let _ = fs::remove_file(pipe);
    drop(both);
}

/// The answer of `stem`'s resolve, once it ended: none where it failed or
/// went, or still runs after [`ANSWER_WAIT`].
fn answer(stem: &str) -> Option<Answer> {
    let until = Instant::now() + ANSWER_WAIT;
    let mut ahead = lock(&AHEAD);
    loop {
        match ahead.resolves.get(stem).map(|r| &r.outcome) {
            Some(Outcome::Answered(answer)) => return Some(answer.clone()),
            Some(Outcome::Queued | Outcome::Running) => {}
            Some(Outcome::Failed) | None => return None,
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        ahead = sync::wait(&ENDED, ahead, Some(left));
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::process::{Child, Stdio};

    use super::*;
    use crate::config::Config;
    use crate::testing::{Folder, until};
    use crate::widgets::video::stand_in::{
        self, COOKIES, fails_without_login, hold_resolves, resolve_into, resolved, ways,
    };
    use crate::widgets::video::tests::logged_in;

    /// YouTube's bot check, as yt-dlp says it without the login.
    const BOT: &str = "ERROR: [youtube] made-up-0: Sign in to confirm you’re not a bot. Use \
        --cookies-from-browser or --cookies for the authentication.";

    /// A failure no login cures.
    const GONE: &str = "ERROR: [youtube] made-up-0: Video unavailable";

    /// What the hook would give yt-dlp, in short.
    const HOOK: [&str; 4] = ["--no-warnings", "-J", "--flat-playlist", "--"];

    /// A test's own folder: `video` in it the one the shims and pipes go
    /// into, which the first resolve sweeps, and beside it `bin`, which
    /// holds a fake yt-dlp that prints what it was given.
    struct Place {
        _folder: Folder,
        video: PathBuf,
        bin: PathBuf,
    }

    fn place(name: &str) -> Place {
        let folder = Folder::new(name);
        let (video, bin) = (folder.path().join("video"), folder.path().join("bin"));
        resolve_into(&video);
        fs::create_dir_all(&bin).unwrap();
        let fake = bin.join("yt-dlp");
        fs::write(
            &fake,
            "#!/bin/sh\nprintf 'yt-dlp ran:'\nprintf ' %s' \"$@\"\necho\n",
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        Place {
            _folder: folder,
            video,
            bin,
        }
    }

    fn entry(i: usize) -> Entry {
        stand_in::entries()[i].clone()
    }

    fn outcome(entry: &Entry, quality: Quality) -> Option<Outcome> {
        let stem = stem(&entry.id, quality);
        (lock(&AHEAD).resolves.get(&stem)).map(|r| r.outcome.clone())
    }

    /// The answer for `entry` at the shipped quality, once its resolve
    /// ended with one.
    fn answer_of(entry: &Entry) -> Option<Vec<u8>> {
        match outcome(entry, Config::default().video.quality) {
            Some(Outcome::Answered(a)) => Some(a.0.to_vec()),
            _ => None,
        }
    }

    fn answered(entry: &Entry) -> bool {
        until(|| answer_of(entry).is_some())
    }

    /// What the yt-dlp the fake stands in for prints, given `args`.
    fn ran(args: &[&str]) -> String {
        format!("yt-dlp ran: {}\n", args.join(" "))
    }

    /// `shim` run as mpv's ytdl hook runs it, with `args`, the fake yt-dlp
    /// first on its `PATH`.
    fn run(shim: &Path, place: &Place, args: &[&str]) -> Child {
        let path = std::env::var("PATH").unwrap_or_default();
        Command::new(shim)
            .args(args)
            .env("PATH", format!("{}:{path}", place.bin.display()))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    fn printed(child: Child) -> Vec<u8> {
        child.wait_with_output().unwrap().stdout
    }

    /// The shim of the last load, as the player handed it to mpv.
    fn last_shim() -> Option<Arc<Shim>> {
        ways().last().and_then(|w| w.shim.clone())
    }

    /// The files in the shims' folder, by name, and whether each is a pipe.
    fn files(folder: &Path) -> Vec<(String, bool)> {
        let mut all: Vec<_> = (fs::read_dir(folder).into_iter().flatten().flatten())
            .map(|f| {
                let name = f.file_name().to_string_lossy().into_owned();
                (name, f.file_type().unwrap().is_fifo())
            })
            .collect();
        all.sort();
        all
    }

    /// Whether a plain file in `folder` holds `text`: a pipe isn't read,
    /// which would wait for a writer.
    fn any_file_holds(folder: &Path, text: &str) -> bool {
        (fs::read_dir(folder).into_iter().flatten().flatten())
            .filter(|f| f.file_type().unwrap().is_file())
            .any(|f| String::from_utf8_lossy(&fs::read(f.path()).unwrap()).contains(text))
    }

    // ── The shim ─────────────────────────────────────────────────────────────

    /// The answer whole, past the first line sh's `read` takes a byte at a
    /// time; and with a pipe closed with nothing, or gone, or another first
    /// line, yt-dlp with the hook's arguments as they came.
    #[test]
    fn the_shim_prints_the_answer_or_runs_yt_dlp_with_the_hook_s_arguments() {
        let place = place("ahead-shim");
        // A quote in the path, which the script's quoting keeps whole.
        let dir = place.video.join("it's here");
        fs::create_dir_all(&dir).unwrap();
        let shim = dir.join("shim.sh");
        let pipe = dir.join("shim.pipe");
        fs::write(&shim, script(&pipe).unwrap()).unwrap();
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o700)).unwrap();
        let args = ["--format", "best video", "--", "https://youtu.be/a'b"];
        let fed = |written: Option<Vec<u8>>| {
            rustix::fs::mkfifoat(rustix::fs::CWD, pipe.as_path(), Mode::RUSR | Mode::WUSR).unwrap();
            let writer = std::thread::spawn({
                let pipe = pipe.clone();
                move || {
                    let mut file = fs::OpenOptions::new().write(true).open(&pipe).unwrap();
                    fs::remove_file(&pipe).unwrap();
                    if let Some(bytes) = written {
                        file.write_all(&bytes).unwrap();
                    }
                }
            });
            let out = printed(run(&shim, &place, &args));
            writer.join().unwrap();
            out
        };
        // As large as an answer for a long video with every subtitle.
        let answer = format!("{{\"id\": \"x\", \"pad\": \"{}\"}}\n", "a".repeat(700_000));
        let mut marked = format!("{MARK}\n").into_bytes();
        marked.extend_from_slice(answer.as_bytes());
        assert!(fed(Some(marked)) == answer.as_bytes(), "not the answer");
        assert_eq!(fed(None), ran(&args).as_bytes());
        assert_eq!(fed(Some(b"other\n{}".to_vec())), ran(&args).as_bytes());
        assert!(!pipe.exists());
        assert_eq!(printed(run(&shim, &place, &args)), ran(&args).as_bytes());
        // A path that isn't UTF-8 has no script.
        assert_eq!(
            script(Path::new(OsStr::from_bytes(b"/run/\xff.pipe"))),
            None
        );
    }

    // ── A load through its shim ──────────────────────────────────────────────

    /// mpv's hook gets the answer from the shim, and yt-dlp doesn't run; a
    /// link not resolved has no shim, and mpv's hook runs yt-dlp itself.
    #[test]
    fn a_resolved_row_plays_through_its_shim() {
        let place = place("ahead-plays");
        let (first, settings) = (entry(0), logged_in(""));
        resolve(&first, &settings);
        assert!(answered(&first));
        player::play(&first.link, &settings);
        let shim = last_shim().expect("no shim");
        assert!(shim.path().starts_with(&place.video));
        let args = [&HOOK[..], &[first.link.as_str()]].concat();
        assert_eq!(
            printed(run(shim.path(), &place, &args)),
            answer_of(&first).unwrap()
        );
        assert_eq!(resolved().len(), 1);
        player::play(&entry(1).link, &settings);
        assert_eq!(last_shim(), None);
        // A file, or a link that isn't YouTube's.
        player::play("/home/me/A clip.mkv", &settings);
        assert_eq!(last_shim(), None);
    }

    /// Rather than run yt-dlp a second time: it reads once the resolve ends.
    #[test]
    fn a_click_while_resolving_waits_on_the_pipe() {
        let place = place("ahead-waits");
        let (first, settings) = (entry(0), logged_in(""));
        hold_resolves(true);
        resolve(&first, &settings);
        assert!(until(|| resolved().len() == 1));
        player::play(&first.link, &settings);
        let shim = last_shim().expect("no shim while it resolves");
        let mut child = run(shim.path(), &place, &HOOK);
        std::thread::sleep(Duration::from_millis(300));
        assert!(child.try_wait().unwrap().is_none(), "the shim didn't wait");
        hold_resolves(false);
        assert!(answered(&first));
        assert_eq!(printed(child), answer_of(&first).unwrap());
        assert_eq!(resolved().len(), 1);
    }

    /// The browser's cookies, which an answer made with the login holds,
    /// reach the shim through its pipe, a FIFO only the user may open, and
    /// rest in no file of the folder, before the shim reads or after.
    #[test]
    fn an_answer_reaches_the_shim_through_a_pipe_and_no_file_holds_it() {
        let place = place("ahead-no-file");
        login::bot_checked_at(Some(Instant::now()));
        let (first, settings) = (entry(0), logged_in("firefox"));
        resolve(&first, &settings);
        assert!(answered(&first));
        assert_eq!(resolved(), [(first.link.clone(), true)]);
        assert!(String::from_utf8_lossy(&answer_of(&first).unwrap()).contains(COOKIES));
        player::play(&first.link, &settings);
        let shim = last_shim().expect("no shim");
        let name = |end: &str| {
            let stem = shim.path().file_stem().unwrap().to_string_lossy();
            format!("{stem}.{end}")
        };
        assert_eq!(
            files(&place.video),
            [(name("pipe"), true), (name("sh"), false)]
        );
        let mode = |file: &str| {
            let meta = fs::metadata(place.video.join(file)).unwrap();
            meta.permissions().mode() & 0o777
        };
        assert_eq!((mode(&name("pipe")), mode(&name("sh"))), (0o600, 0o700));
        assert!(!any_file_holds(&place.video, COOKIES));
        let out = printed(run(shim.path(), &place, &HOOK));
        assert!(String::from_utf8_lossy(&out).contains(COOKIES));
        // The pipe goes once the answer is through; the shim stays with
        // the load, for its load again with the login.
        assert!(until(|| files(&place.video) == [(name("sh"), false)]));
        assert!(!any_file_holds(&place.video, COOKIES));
    }

    /// The writer hands nothing, and the shim runs yt-dlp with the hook's
    /// arguments; and the next load of the link has no shim.
    #[test]
    fn a_failed_resolve_leaves_the_shim_running_yt_dlp() {
        let place = place("ahead-failed");
        let (first, settings) = (entry(0), logged_in(""));
        hold_resolves(true);
        resolve(&first, &settings);
        assert!(until(|| resolved().len() == 1));
        player::play(&first.link, &settings);
        let shim = last_shim().expect("no shim while it resolves");
        fails_without_login(GONE);
        let child = run(shim.path(), &place, &HOOK);
        hold_resolves(false);
        assert_eq!(printed(child), ran(&HOOK).as_bytes());
        let failed = || matches!(outcome(&first, settings.quality), Some(Outcome::Failed));
        assert!(until(failed));
        player::play(&first.link, &settings);
        assert_eq!(last_shim(), None);
    }

    /// Unopened, as for a load that ended before its hook ran, the pipe
    /// goes after [`SHIM_WAIT`], which lets its writer go; the shim run
    /// after it runs yt-dlp.
    #[test]
    fn a_pipe_nobody_reads_goes_after_its_wait() {
        let place = place("ahead-unread");
        let (first, settings) = (entry(0), logged_in(""));
        resolve(&first, &settings);
        assert!(answered(&first));
        let started = Instant::now();
        player::play(&first.link, &settings);
        let shim = last_shim().expect("no shim");
        let pipe = shim.path().with_extension("pipe");
        assert!(fs::metadata(&pipe).unwrap().file_type().is_fifo());
        assert!(until(|| !pipe.exists()));
        assert!(started.elapsed() >= SHIM_WAIT);
        assert_eq!(
            printed(run(shim.path(), &place, &HOOK)),
            ran(&HOOK).as_bytes()
        );
    }

    // ── What is resolved, and how ────────────────────────────────────────────

    /// With the login exactly when a load would take it: while YouTube
    /// wants it from this machine, and one is set.
    #[test]
    fn during_the_login_hour_rows_are_resolved_with_the_login() {
        let _place = place("ahead-hour");
        let resolved_as = |i: usize, settings: &VideoSettings| {
            resolve(&entry(i), settings);
            assert!(answered(&entry(i)), "row {i}");
            resolved().last().unwrap().1
        };
        let firefox = logged_in("firefox");
        assert!(!resolved_as(0, &firefox));
        login::bot_checked_at(Some(Instant::now()));
        assert!(resolved_as(1, &firefox));
        assert!(String::from_utf8_lossy(&answer_of(&entry(1)).unwrap()).contains(COOKIES));
        assert!(!resolved_as(2, &logged_in("")));
    }

    /// The check wants the login from this machine, not for the video: the
    /// row goes again at once with it, and the hour starts. Without a login
    /// set, it fails.
    #[test]
    fn a_resolve_the_bot_check_refuses_is_queued_again_with_the_login() {
        let _place = place("ahead-bot");
        fails_without_login(BOT);
        let (first, second) = (entry(0), entry(1));
        resolve(&first, &logged_in("firefox"));
        assert!(answered(&first));
        assert_eq!(
            resolved(),
            [(first.link.clone(), false), (first.link.clone(), true)]
        );
        assert!(String::from_utf8_lossy(&answer_of(&first).unwrap()).contains(COOKIES));
        assert!(login::takes("firefox"));
        login::bot_checked_at(None);
        let settings = logged_in("");
        resolve(&second, &settings);
        let failed = || matches!(outcome(&second, settings.quality), Some(Outcome::Failed));
        assert!(until(failed));
        assert_eq!(resolved()[2..], [(second.link.clone(), false)]);
    }

    #[test]
    fn an_answer_for_another_quality_is_not_used() {
        let _place = place("ahead-quality");
        let (first, settings) = (entry(0), logged_in(""));
        resolve(&first, &settings);
        assert!(answered(&first));
        for quality in Quality::ALL {
            let mut other = settings.clone();
            other.quality = quality;
            player::play(&first.link, &other);
            assert_eq!(
                last_shim().is_some(),
                quality == settings.quality,
                "{quality:?}"
            );
        }
    }

    /// Nor kept: it goes as it is looked at, for a load, or as any other
    /// row is asked for; and the row asked for again resolves again.
    #[test]
    fn an_answer_older_than_an_hour_is_not_used_and_goes() {
        let _place = place("ahead-old");
        let settings = logged_in("");
        let (first, second) = (entry(0), entry(1));
        for e in [&first, &second] {
            resolve(e, &settings);
            assert!(answered(e));
        }
        // The monotonic clock counts from the machine's start, which a CI
        // machine may be less than an hour past.
        let Some(old) = Instant::now().checked_sub(KEEP) else {
            return;
        };
        for r in lock(&AHEAD).resolves.values_mut() {
            r.at = old;
        }
        player::play(&first.link, &settings);
        assert_eq!(last_shim(), None);
        assert!(outcome(&first, settings.quality).is_none());
        resolve(&entry(2), &settings);
        assert!(outcome(&second, settings.quality).is_none());
        resolve(&first, &settings);
        assert!(answered(&first));
        let firsts = resolved().iter().filter(|(l, _)| *l == first.link).count();
        assert_eq!(firsts, 2);
    }

    /// The others wait their turn, the last hovered first.
    #[test]
    fn no_more_than_two_resolve_at_once() {
        let _place = place("ahead-two");
        let settings = logged_in("");
        hold_resolves(true);
        for i in 0..4 {
            resolve(&entry(i), &settings);
        }
        assert!(until(|| resolved().len() == 2));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(resolved().len(), 2);
        {
            let ahead = lock(&AHEAD);
            assert_eq!(ahead.running, 2);
            let queued: Vec<_> = ahead.queue.iter().cloned().collect();
            let stem = |i: usize| stem(&entry(i).id, settings.quality);
            assert_eq!(queued, [stem(3), stem(2)]);
        }
        hold_resolves(false);
        assert!((0..4).all(|i| answered(&entry(i))));
        assert_eq!(resolved().len(), 4);
        assert_eq!(lock(&AHEAD).running, 0);
    }

    /// One whose id has other characters than YouTube's could name a file
    /// elsewhere, and one whose id isn't its link's would hand another
    /// video's answer.
    #[test]
    fn an_id_with_other_characters_is_not_resolved() {
        let place = place("ahead-ids");
        let settings = logged_in("");
        let odd = |id: &str, link: &str| Entry {
            id: id.into(),
            link: link.into(),
            ..entry(0)
        };
        for e in [
            odd("../../x", "https://www.youtube.com/watch?v=../../x"),
            odd("a b", "https://www.youtube.com/watch?v=a b"),
            odd("abc", "https://www.youtube.com/watch?v=xyz"),
            odd("PL0123", "https://www.youtube.com/playlist?list=PL0123"),
        ] {
            resolve(&e, &settings);
        }
        assert!(lock(&AHEAD).resolves.is_empty());
        assert_eq!(resolved(), []);
        assert!(!place.video.exists());
    }

    // ── The top rows ─────────────────────────────────────────────────────────

    /// While a card shows the video, as a load that came back after it
    /// closed asks for none.
    #[test]
    fn the_feed_s_top_three_rows_are_resolved_as_it_loads() {
        let _place = place("ahead-top");
        let settings = logged_in("firefox");
        assert!(feed::refresh(&settings));
        assert_eq!(resolved(), []);
        player::card_opened(&settings);
        assert!(feed::refresh(&settings));
        assert!((0..3).all(|i| answered(&entry(i))));
        let mut links: Vec<_> = resolved().into_iter().map(|(l, _)| l).collect();
        links.sort();
        assert_eq!(links, [entry(0).link, entry(1).link, entry(2).link]);
    }

    /// Those whose answers are kept aren't asked for again.
    #[test]
    fn an_opening_resolves_the_top_rows_not_yet_resolved() {
        let _place = place("ahead-opening");
        let settings = logged_in("firefox");
        player::card_opened(&settings);
        assert!(feed::refresh(&settings));
        assert!((0..3).all(|i| answered(&entry(i))));
        feed::opened(&settings);
        assert_eq!(resolved().len(), 3);
        let gone = stem(&entry(1).id, settings.quality);
        lock(&AHEAD).resolves.remove(&gone);
        feed::opened(&settings);
        assert!(answered(&entry(1)));
        assert_eq!(resolved().len(), 4);
        assert_eq!(resolved()[3].0, entry(1).link);
    }

    /// As the card leaves it out: the next row takes its place.
    #[test]
    fn a_finished_video_is_not_among_the_top_rows() {
        let _place = place("ahead-finished");
        let settings = logged_in("firefox");
        watched::finish(&entry(1).id);
        player::card_opened(&settings);
        assert!(feed::refresh(&settings));
        assert!([0, 2, 3].iter().all(|&i| answered(&entry(i))));
        let mut links: Vec<_> = resolved().into_iter().map(|(l, _)| l).collect();
        links.sort();
        assert_eq!(links, [entry(0).link, entry(2).link, entry(3).link]);
    }

    /// The row queued isn't resolved; those running end, and a load of
    /// theirs plays through its shim.
    #[test]
    fn closing_the_card_drops_the_queue_and_keeps_the_answers() {
        let _place = place("ahead-closing");
        let settings = logged_in("firefox");
        hold_resolves(true);
        player::card_opened(&settings);
        assert!(feed::refresh(&settings));
        assert!(until(|| resolved().len() == 2));
        let third = entry(2);
        assert!(matches!(
            outcome(&third, settings.quality),
            Some(Outcome::Queued)
        ));
        card_closed();
        assert!(outcome(&third, settings.quality).is_none());
        hold_resolves(false);
        let running: Vec<_> = resolved().into_iter().map(|(l, _)| l).collect();
        let row = |link: &str| (0..3).map(entry).find(|e| e.link == link).unwrap();
        assert!(running.iter().all(|l| answered(&row(l))));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(resolved().len(), 2);
        player::play(&running[0], &settings);
        assert!(last_shim().is_some());
    }
}
