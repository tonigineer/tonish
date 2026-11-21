//! What there is to update, and what Arch says: the repositories' updates
//! from checkupdates, which reads a copy of the databases rather than the
//! system's, the AUR's from paru or yay, and the news feed. Read at start,
//! every half hour, after an update, and when asked.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, Once};
use std::time::Duration;

use jiff::Zoned;
use tracing::{debug, info};

use crate::sync::{self, lock, wait};

const EVERY: Duration = Duration::from_secs(30 * 60);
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
static ASKED: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();

pub(super) fn updates() -> Updates {
    START.call_once(start);
    lock(&STATE).clone().unwrap_or_default()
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

/// Reads them again now.
pub(super) fn ask() {
    *lock(&ASKED) = true;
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
        loop {
            check();
            let mut asked = lock(&ASKED);
            if !*asked {
                asked = wait(&WAKE, asked, Some(EVERY));
            }
            *asked = false;
        }
    });
}

fn check() {
    lock(&STATE).get_or_insert_with(Updates::default).checking = true;
    tell();
    let mut packages = parse(&run("checkupdates", &[]), false);
    if let Some(aur) = aur_helper() {
        packages.extend(parse(&run(aur, &["-Qua"]), true));
    }
    let news = news();
    info!(updates = packages.len(), "updates checked");
    *lock(&STATE) = Some(Updates {
        packages,
        news,
        checked: Some(Zoned::now().strftime("%H:%M").to_string()),
        checking: false,
    });
    tell();
}

/// paru or yay, whichever is here, which the AUR's updates come from.
pub(super) fn aur_helper() -> Option<&'static str> {
    ["paru", "yay"].into_iter().find(|h| {
        Command::new("which")
            .arg(h)
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

/// What `program` prints; nothing where it fails, as checkupdates does
/// with no updates at all.
fn run(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(e) => {
            debug!(program, "cannot check for updates: {e}");
            String::new()
        }
    }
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

/// The newest of Arch's news, from its feed.
fn news() -> Vec<News> {
    let feed = run("curl", &["-s", "--max-time", "10", NEWS]);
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

/// HTML's entities in `text`, by name for the usual ones and by number.
fn entities(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let Some(semi) = after.find(';').filter(|&s| s <= 10) else {
            out.push('&');
            rest = &after[1..];
            continue;
        };
        let name = &after[1..semi];
        let c = match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16)
                .ok()
                .and_then(char::from_u32),
            n if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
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
