//! What there is to update, and what Arch says: the repositories' updates
//! from checkupdates, which reads a copy of the databases rather than the
//! system's, the AUR's from paru or yay, and the news feed, each of the
//! last two where the settings want it. Read at start, every so many
//! minutes as the settings say, after an update, and when asked.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, Once};
use std::time::{Duration, Instant};

use jiff::Zoned;
use tracing::{debug, info};

use crate::children;
use crate::config::UpdatesSettings;
use crate::sync::{self, lock, wait};
use crate::widgets::markup::entities;

const NEWS: &str = "https://archlinux.org/feeds/news/";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Package {
    pub name: String,
    pub old: String,
    pub new: String,
    pub aur: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct News {
    pub title: String,
    /// As "21 Oct".
    pub date: String,
    pub link: String,
    /// What it says, as the feed has it whole.
    pub body: Vec<Block>,
}

/// A part of a news item's text: a paragraph, an item of a list, or code,
/// whose lines and spaces it keeps.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Block {
    Text(String),
    Item(String),
    Code(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Updates {
    pub packages: Vec<Package>,
    pub news: Vec<News>,
    /// When last read, as "10:32".
    pub checked: Option<String>,
    pub checking: bool,
}

static STATE: Mutex<Option<Updates>> = Mutex::new(None);
static CHANGED: AtomicBool = AtomicBool::new(false);
static START: Once = Once::new();
static WAITING: Mutex<Waiting> = Mutex::new(Waiting {
    asked: false,
    wanted: false,
    reads: Reads {
        aur: true,
        news: true,
    },
    every: Duration::from_secs(30 * 60),
});
static WAKE: Condvar = Condvar::new();

/// What the thread waits for: a check asked for, or the next one, `every`
/// after the last, either only while a bar holds the widget; and what a
/// check reads besides the repositories, as that bar's settings say.
struct Waiting {
    asked: bool,
    wanted: bool,
    reads: Reads,
    every: Duration,
}

/// Whether a check asks the AUR's helper and Arch's news too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reads {
    aur: bool,
    news: bool,
}

impl Waiting {
    /// Whether to check now, with the next check due at `next`.
    fn due(&self, now: Instant, next: Instant) -> bool {
        self.wanted && (self.asked || now >= next)
    }

    /// When the check after one that ended at `last` is due: at once
    /// before the first.
    fn next(&self, last: Option<Instant>, now: Instant) -> Instant {
        last.map_or(now, |last| last + self.every)
    }

    /// How long to wait for a check at most: for ever while no bar holds
    /// the widget, whose `follow` with its settings wakes the thread.
    fn timeout(&self, now: Instant, next: Instant) -> Option<Duration> {
        self.wanted.then(|| next.saturating_duration_since(now))
    }

    /// Takes the `settings` of the bar that holds the widget, or keeps the
    /// last while none does. Returns whether what a check reads, or how
    /// often it runs, changed.
    fn follow(&mut self, settings: Option<&UpdatesSettings>) -> bool {
        self.wanted = settings.is_some();
        let Some(settings) = settings else {
            return false;
        };
        let reads = Reads {
            aur: settings.aur,
            news: settings.news,
        };
        let every = Duration::from_secs_f32(settings.every * 60.0);
        let changed = (reads, every) != (self.reads, self.every);
        self.asked |= reads != self.reads;
        (self.reads, self.every) = (reads, every);
        changed
    }
}

pub(super) fn updates() -> Updates {
    lock(&STATE).clone().unwrap_or_default()
}

/// Checks while a bar holds the widget, as the first such bar's
/// `settings` say, from the first time one does. While none does, no
/// check runs: one that came due meanwhile, or was asked for, runs when a
/// bar takes the widget again. A change to whether a check reads the AUR
/// or the news checks again at once, so that the panel follows the
/// switch; a new interval only moves the next check.
pub(crate) fn follow(settings: Option<&UpdatesSettings>) {
    let mut w = lock(&WAITING);
    if w.follow(settings) {
        let (every, aur, news) = (w.every, w.reads.aur, w.reads.news);
        debug!(every = ?every, aur, news, "updates settings changed");
    }
    drop(w);
    WAKE.notify_one();
    if settings.is_some() {
        START.call_once(start);
    }
}

/// Whether a bar holds the widget, without which what was read is stale.
pub(super) fn followed() -> bool {
    lock(&WAITING).wanted
}

/// Whether they or the update's output changed since this was last asked,
/// which the shell asks after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

pub(super) fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

/// Reads them again now, or once a bar holds the widget.
pub(super) fn ask() {
    lock(&WAITING).asked = true;
    WAKE.notify_one();
}

/// Tests draw the widget without the machine's packages. A check at run
/// time rather than another `start` for them, which would leave the rest
/// unused in their build.
fn start() {
    if cfg!(test) {
        return;
    }
    sync::spawn("updates", "checking for updates", || {
        let mut last = None;
        loop {
            let mut w = lock(&WAITING);
            // The next check found again at every wake, as a new interval
            // moves it.
            loop {
                let now = Instant::now();
                let next = w.next(last, now);
                if w.due(now, next) {
                    break;
                }
                let timeout = w.timeout(now, next);
                w = wait(&WAKE, w, timeout);
            }
            w.asked = false;
            let reads = w.reads;
            drop(w);
            check(reads);
            last = Some(Instant::now());
        }
    });
}

fn check(reads: Reads) {
    lock(&STATE).get_or_insert_with(Updates::default).checking = true;
    tell();
    let (packages, news) = gather(reads, run);
    info!(updates = packages.len(), "updates checked");
    *lock(&STATE) = Some(Updates {
        packages,
        news,
        checked: Some(Zoned::now().strftime("%H:%M").to_string()),
        checking: false,
    });
    tell();
}

/// The repositories' updates, and the AUR's and the news as `reads`
/// wants them, from what `run` prints for each command, which the tests
/// stand in for.
fn gather(reads: Reads, mut run: impl FnMut(&str, &[&str]) -> String) -> (Vec<Package>, Vec<News>) {
    let mut packages = parse(&run("checkupdates", &[]), false);
    if reads.aur
        && let Some(aur) = helper(&mut run)
    {
        packages.extend(parse(&run(aur, &["-Qua"]), true));
    }
    let news = if reads.news {
        news(&run("curl", &["-s", "--max-time", "10", NEWS]))
    } else {
        Vec::new()
    };
    (packages, news)
}

/// paru or yay, whichever is here, which the AUR's updates come from.
pub(super) fn aur_helper() -> Option<&'static str> {
    helper(run)
}

/// As [`aur_helper`], from what `run` prints for `which`: a program's path
/// where it is here, and nothing where it isn't.
fn helper(mut run: impl FnMut(&str, &[&str]) -> String) -> Option<&'static str> {
    ["paru", "yay"]
        .into_iter()
        .find(|h| !run("which", &[h]).trim().is_empty())
}

/// What `program` prints; nothing where it fails, as checkupdates does
/// with no updates at all.
fn run(program: &str, args: &[&str]) -> String {
    match children::output(Command::new(program).args(args)) {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(e) => {
            debug!(program, "cannot check for updates: {e}");
            String::new()
        }
    }
}

/// For the settings' pictures of the widget: three updates, one of them
/// the AUR's, and a news item.
pub(super) fn sample() -> Updates {
    let package = |name: &str, old: &str, new: &str, aur| Package {
        name: name.into(),
        old: old.into(),
        new: new.into(),
        aur,
    };
    Updates {
        packages: vec![
            package("linux", "6.17.8.arch1-1", "6.17.9.arch1-1", false),
            package("mesa", "1:25.2.6-1", "1:25.2.7-1", false),
            package("zen-browser-bin", "1.17.8b-1", "1.17.9b-1", true),
        ],
        news: vec![News {
            title: "Arch Linux news".into(),
            date: "21 Nov".into(),
            link: String::new(),
            body: vec![Block::Text("What the news says.".into())],
        }],
        checked: Some("10:32".into()),
        checking: false,
    }
}

/// Tests' updates in place of the machine's, as a check leaves them.
#[cfg(test)]
pub(super) fn stand_in(updates: Updates) {
    *lock(&STATE) = Some(updates);
}

/// Lines such as "zen-browser-bin 1.24b-1 -> 1.24.1b-1".
fn parse(text: &str, aur: bool) -> Vec<Package> {
    (text.lines())
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let (name, old, arrow, new) =
                (words.next()?, words.next()?, words.next()?, words.next()?);
            (arrow == "->").then(|| Package {
                name: name.into(),
                old: old.into(),
                new: new.into(),
                aur,
            })
        })
        .collect()
}

/// The newest of Arch's news, from its `feed`.
fn news(feed: &str) -> Vec<News> {
    let between = |text: &str, open: &str, close: &str| -> Option<String> {
        let start = text.find(open)? + open.len();
        let end = text[start..].find(close)? + start;
        Some(text[start..end].to_owned())
    };
    (feed.split("<item>").skip(1))
        .filter_map(|item| {
            let title = unescape(&between(item, "<title>", "</title>")?);
            let link = between(item, "<link>", "</link>").unwrap_or_default();
            // "Wed, 21 Oct 2026 19:29:36 +0000" to "21 Oct".
            let date = between(item, "<pubDate>", "</pubDate>").unwrap_or_default();
            let date: Vec<&str> = date.split_whitespace().skip(1).take(2).collect();
            let html =
                unescape(&between(item, "<description>", "</description>").unwrap_or_default());
            Some(News {
                title,
                date: date.join(" "),
                link,
                body: blocks(&html),
            })
        })
        .take(8)
        .collect()
}

/// The text of an item's HTML in blocks, without its tags; a link keeps
/// its words.
fn blocks(html: &str) -> Vec<Block> {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Text,
        Item,
        Code,
    }
    let mut out = Vec::new();
    let mut text = String::new();
    let mut kind = Kind::Text;
    let flush = |out: &mut Vec<Block>, text: &mut String, kind: Kind| {
        let words = entities(&std::mem::take(text));
        match kind {
            Kind::Code => {
                let code = words.trim_matches('\n').to_owned();
                if !code.trim().is_empty() {
                    out.push(Block::Code(code));
                }
            }
            _ => {
                let joined = words.split_whitespace().collect::<Vec<_>>().join(" ");
                if !joined.is_empty() {
                    out.push(match kind {
                        Kind::Item => Block::Item(joined),
                        _ => Block::Text(joined),
                    });
                }
            }
        }
    };
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        text.push_str(&rest[..lt]);
        let Some(gt) = rest[lt..].find('>') else {
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        let closing = tag.starts_with('/');
        let name = (tag.trim_start_matches('/'))
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default()
            .to_lowercase();
        match name.as_str() {
            "p" | "div" | "ul" | "ol" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "br" => {
                flush(&mut out, &mut text, kind);
                if kind != Kind::Code {
                    kind = Kind::Text;
                }
            }
            "li" => {
                flush(&mut out, &mut text, kind);
                kind = if closing { Kind::Text } else { Kind::Item };
            }
            "pre" => {
                flush(&mut out, &mut text, kind);
                kind = if closing { Kind::Text } else { Kind::Code };
            }
            _ => {}
        }
    }
    text.push_str(rest);
    flush(&mut out, &mut text, kind);
    out
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

// ── Kept ─────────────────────────────────────────────────────────────────────

/// A list of lines kept in tonish's state, by `name`: the news read, by
/// their links, and the packages left out of the update.
fn kept(name: &str) -> Vec<String> {
    let Some(path) = crate::xdg::state_home().map(|d| d.join("tonish").join(name)) else {
        return Vec::new();
    };
    (std::fs::read_to_string(path).unwrap_or_default().lines())
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

fn keep(name: &str, lines: &[String]) {
    let Some(dir) = crate::xdg::state_home().map(|d| d.join("tonish")) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    if let Err(e) = std::fs::write(dir.join(name), lines.join("\n") + "\n") {
        debug!(name, "cannot keep the updater's state: {e}");
    }
}

static READ: Mutex<Option<Vec<String>>> = Mutex::new(None);
static IGNORED: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// Whether the news at `link` was read, which tests leave to themselves.
pub(super) fn read(link: &str) -> bool {
    let mut read = lock(&READ);
    let read = read.get_or_insert_with(|| {
        if cfg!(test) {
            Vec::new()
        } else {
            kept("news-read")
        }
    });
    read.iter().any(|l| l == link)
}

/// The news shown now, read, as their page was seen.
pub(super) fn mark_read(news: &[News]) {
    let mut read = lock(&READ);
    let read = read.get_or_insert_with(|| kept("news-read"));
    let before = read.len();
    for n in news {
        if !read.contains(&n.link) {
            read.push(n.link.clone());
        }
    }
    if read.len() != before && !cfg!(test) {
        keep("news-read", read);
    }
}

/// The packages left out of the update, by name.
pub(super) fn ignored() -> Vec<String> {
    let mut ignored = lock(&IGNORED);
    (ignored.get_or_insert_with(|| {
        if cfg!(test) {
            Vec::new()
        } else {
            kept("updates-ignored")
        }
    }))
    .clone()
}

/// Leaves package `name` out of the update, or takes it in again.
pub(super) fn toggle_ignored(name: &str) {
    let mut list = ignored();
    match list.iter().position(|n| n == name) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(name.to_owned()),
    }
    if !cfg!(test) {
        keep("updates-ignored", &list);
    }
    *lock(&IGNORED) = Some(list);
    tell();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    const EVERY: Duration = Duration::from_secs(30 * 60);

    /// The thread's state as at start: nothing asked for, no bar holding
    /// the widget, and the shipped settings.
    fn waiting() -> Waiting {
        Waiting {
            asked: false,
            wanted: false,
            reads: Reads {
                aur: true,
                news: true,
            },
            every: EVERY,
        }
    }

    #[test]
    fn no_update_check_runs_while_unwanted() {
        let now = Instant::now();
        let past = now - Duration::from_secs(1);
        let unwanted = Waiting {
            asked: true,
            ..waiting()
        };
        assert!(!unwanted.due(now, past), "asked for, and due");
        assert_eq!(unwanted.timeout(now, past), None, "nor wakes for one");
        let wanted = Waiting {
            wanted: true,
            ..waiting()
        };
        assert!(wanted.due(now, past), "one that came due runs once wanted");
        assert!(!wanted.due(now, now + EVERY));
        assert_eq!(wanted.timeout(now, now + EVERY), Some(EVERY));
        let asked = Waiting {
            asked: true,
            wanted: true,
            ..waiting()
        };
        assert!(asked.due(now, now + EVERY));
    }

    /// The first check runs at once; each after it `every` minutes after
    /// the one before ended, which a new interval moves without a check.
    #[test]
    fn the_next_check_is_every_minutes_after_the_last() {
        let mut settings = Config::default().updates;
        let mut w = waiting();
        w.follow(Some(&settings));
        let now = Instant::now();
        assert_eq!(w.next(None, now), now, "the first at once");
        let last = now - Duration::from_secs(20 * 60);
        assert_eq!(w.next(Some(last), now), last + EVERY);
        assert!(!w.due(now, w.next(Some(last), now)));
        settings.every = 15.0;
        assert!(w.follow(Some(&settings)), "a change of interval");
        assert!(!w.asked, "only moves the next check");
        assert_eq!(w.next(Some(last), now), last + Duration::from_secs(15 * 60));
        assert!(w.due(now, w.next(Some(last), now)), "already past");
    }

    /// Turning the AUR or the news on or off asks for a check at once, so
    /// that the count and the panel follow the switch; the same settings
    /// again, or the bar letting go of the widget, ask for none.
    #[test]
    fn a_change_of_aur_or_news_checks_again_at_once() {
        let mut settings = Config::default().updates;
        let mut w = waiting();
        assert!(!w.follow(Some(&settings)), "the shipped settings");
        assert!(!w.asked);
        let changes: [fn(&mut UpdatesSettings); 2] = [|s| s.aur = false, |s| s.news = false];
        for change in changes {
            let mut w = waiting();
            let mut changed = settings.clone();
            change(&mut changed);
            assert!(w.follow(Some(&changed)));
            assert!(w.asked, "{changed:?}");
        }
        settings.news = false;
        w.follow(Some(&settings));
        w.asked = false;
        assert!(!w.follow(Some(&settings)));
        assert!(!w.follow(None));
        assert!(!w.asked);
        assert!(!w.wanted);
        assert!(!w.reads.news, "kept while no bar holds the widget");
    }

    /// The commands a check runs with `reads`, with paru installed and
    /// one update of each source.
    fn ran(reads: Reads) -> (Vec<String>, usize, usize) {
        let mut ran = Vec::new();
        let (packages, news) = gather(reads, |program, args| {
            ran.push(
                format!("{program} {}", args.join(" "))
                    .trim_end()
                    .to_owned(),
            );
            match program {
                "checkupdates" => "mesa 1:25.2.6-1 -> 1:25.2.7-1\n".into(),
                "which" if args == ["paru"] => "/usr/bin/paru\n".into(),
                "paru" => "zen-browser-bin 1.17.8b-1 -> 1.17.9b-1\n".into(),
                "curl" => "<item><title>News</title></item>".into(),
                _ => String::new(),
            }
        });
        (ran, packages.len(), news.len())
    }

    /// Without the AUR, a check asks for no helper and runs none; without
    /// the news, it fetches no feed.
    #[test]
    fn without_the_aur_no_helper_runs() {
        let curl = format!("curl -s --max-time 10 {NEWS}");
        let both = ran(Reads {
            aur: true,
            news: true,
        });
        let want = ["checkupdates", "which paru", "paru -Qua", curl.as_str()];
        assert_eq!(both, (want.map(String::from).to_vec(), 2, 1));
        let repositories = ran(Reads {
            aur: false,
            news: true,
        });
        assert_eq!(repositories, (vec!["checkupdates".into(), curl], 1, 1));
        let quiet = ran(Reads {
            aur: false,
            news: false,
        });
        assert_eq!(quiet, (vec!["checkupdates".into()], 1, 0));
    }
}
