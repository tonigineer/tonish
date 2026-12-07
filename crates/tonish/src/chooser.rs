//! The desktop's file chooser, for the settings that name a file or a list
//! of them: xdg-desktop-portal's FileChooser on the session bus, which
//! opens the dialog of the user's own desktop, whatever toolkit that is,
//! rather than one tonish would draw. A press opens it on a thread of its
//! own with a connection of its own, which both go once the dialog is
//! answered, so that nothing waits on the bus while no chooser is open.
//! What was chosen is kept for the shell, which writes it as the setting's
//! text field would, or adds it to the list.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{debug, warn};
use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::sync::{self, lock};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

/// What a setting names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choose {
    /// A still picture, as the wallpaper's decoders read: a PNG or a JPEG.
    Picture,
    /// Pictures to add to a list, stills or GIFs, as many as the user
    /// chooses at once.
    Pictures,
    /// A sound, as pw-play and paplay read: Ogg, WAV or FLAC.
    Sound,
}

impl Choose {
    fn title(self) -> &'static str {
        match self {
            Choose::Picture => "Choose a picture",
            Choose::Pictures => "Add pictures",
            Choose::Sound => "Choose a sound",
        }
    }

    fn accept(self) -> &'static str {
        match self {
            Choose::Picture | Choose::Sound => "Choose",
            Choose::Pictures => "Add",
        }
    }

    /// The word the line under the setting's field starts with, before
    /// what its check says the file does.
    pub(crate) fn does(self) -> &'static str {
        match self {
            Choose::Picture | Choose::Pictures => "Shows",
            Choose::Sound => "Plays",
        }
    }

    /// The filter the dialog offers, by its name and the MIME types it
    /// shows, as the portal takes them.
    fn filter(self) -> (&'static str, Vec<(u32, &'static str)>) {
        let types = match self {
            Choose::Picture => vec!["image/png", "image/jpeg"],
            Choose::Pictures => vec!["image/png", "image/jpeg", "image/gif"],
            Choose::Sound => vec![
                "audio/ogg",
                "audio/x-vorbis+ogg",
                "audio/x-wav",
                "audio/flac",
            ],
        };
        let name = match self {
            Choose::Sound => "Sounds",
            _ => "Pictures",
        };
        (name, types.into_iter().map(|t| (1u32, t)).collect())
    }
}

struct State {
    /// The setting a chooser is open for, and which opening it is: an
    /// answer to one opened before it is let go.
    open: Option<(&'static str, u64)>,
    opened: u64,
    /// What was chosen for a setting, each file as its field would have it
    /// typed, for the shell to write.
    chosen: Option<(&'static str, Vec<String>)>,
    /// Why the last chooser for a setting failed, until the next opens or
    /// what showed it closes.
    failed: Option<(&'static str, String)>,
    /// The settings window as the portal names a parent, `wayland:` and its
    /// handle from xdg-foreign, empty without one, as the portal takes it.
    parent: String,
}

static STATE: Mutex<State> = Mutex::new(State {
    open: None,
    opened: 0,
    chosen: None,
    failed: None,
    parent: String::new(),
});
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Opens the chooser for setting `path`, which names `choose`, in the
/// folder of `text`, the setting as it is now. A chooser still open for a
/// setting is left to the user, and its answer let go: a portal whose
/// backend died would never answer it.
pub(crate) fn open(path: &'static str, choose: Choose, text: &str) {
    let start = start(text);
    let (n, parent) = {
        let mut s = lock(&STATE);
        s.opened += 1;
        s.open = Some((path, s.opened));
        s.failed = None;
        (s.opened, s.parent.clone())
    };
    // The tests open no dialog on the machine's desktop.
    if cfg!(test) {
        return;
    }
    sync::spawn("chooser", "the file chooser", move || {
        let answer = ask(choose, start.as_deref(), &parent, n);
        let mut s = lock(&STATE);
        if s.open != Some((path, n)) {
            return;
        }
        s.open = None;
        match answer {
            Ok(texts) if !texts.is_empty() => {
                for text in &texts {
                    debug!(setting = %path, chosen = %text, "file chosen");
                }
                s.chosen = Some((path, texts));
            }
            Ok(_) => debug!(setting = %path, "file chooser cancelled"),
            Err(why) => {
                warn!(setting = %path, "no file chooser: {why}");
                s.failed = Some((path, why));
            }
        }
        drop(s);
        CHANGED.store(true, Ordering::Relaxed);
        engine::nudge();
    });
}

/// The settings window was exported with xdg-foreign under `handle`, or
/// with none has gone: a dialog the portal stacks above its parent window,
/// where it would otherwise open wherever the compositor puts a new window.
pub(crate) fn parent(handle: Option<&str>) {
    lock(&STATE).parent = handle.map_or_else(String::new, |h| format!("wayland:{h}"));
}

/// Whether a chooser is open for setting `path`.
pub(crate) fn choosing(path: &str) -> bool {
    lock(&STATE).open.is_some_and(|(p, _)| p == path)
}

/// Why the last chooser for setting `path` failed, or why what it chose
/// was refused.
pub(crate) fn failed(path: &str) -> Option<String> {
    let s = lock(&STATE);
    (s.failed.as_ref())
        .filter(|(p, _)| *p == path)
        .map(|(_, why)| why.clone())
}

/// Whether a chooser was answered since this was last asked, which the
/// shell asks after each nudge, to write what was chosen and draw what
/// shows the button again.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// What was chosen, and for which setting, once: the files in the order
/// the portal gave them.
pub(crate) fn chosen() -> Option<(&'static str, Vec<String>)> {
    lock(&STATE).chosen.take()
}

/// The setting's check refused what was chosen for it, with why, which
/// shows as a failure does.
pub(crate) fn refuse(path: &'static str, why: String) {
    lock(&STATE).failed = Some((path, why));
}

/// What showed the button closed: the failures go with it. A chooser still
/// open writes its answer all the same.
pub(crate) fn forget() {
    lock(&STATE).failed = None;
}

/// The folder a chooser opens in for a setting whose text is `text`: the
/// one it names, or the nearest one round what it names that exists. None
/// for a blank or relative path, which leaves the portal its own.
fn start(text: &str) -> Option<PathBuf> {
    let named = crate::xdg::expand(text.trim()).filter(|p| p.is_absolute())?;
    named
        .ancestors()
        .find(|p| p.is_dir())
        .map(Path::to_path_buf)
}

/// Asks the portal for what `choose` names, from `start`, above window
/// `parent`, as opening `n`, and waits for the user's answer: what was
/// chosen, each file as its setting writes it, none where the dialog was
/// cancelled, or why there is no chooser.
fn ask(choose: Choose, start: Option<&Path>, parent: &str, n: u64) -> Result<Vec<String>, String> {
    let c = Connection::session().map_err(|e| format!("no session bus: {e}"))?;
    // The portal answers on a request named after the caller and this
    // token, which is followed before the call, as the portal's
    // documentation asks: the answer may come before the call returns.
    let token = format!("tonish{}_{n}", std::process::id());
    let sender = (c.unique_name())
        .map(|u| u.trim_start_matches(':').replace('.', "_"))
        .ok_or("no name on the session bus")?;
    let handle = format!("{PATH}/request/{sender}/{token}");
    let answers = answers(&c, &handle)?;
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    options.insert("accept_label", Value::from(choose.accept()));
    if choose == Choose::Pictures {
        options.insert("multiple", Value::from(true));
    }
    let filter = choose.filter();
    options.insert("filters", Value::from(vec![filter.clone()]));
    options.insert("current_filter", Value::from(filter));
    if let Some(folder) = start {
        // A path in the file system's bytes, ended by a nul, as the portal
        // takes it.
        let mut bytes = folder.as_os_str().as_bytes().to_vec();
        bytes.push(0);
        options.insert("current_folder", Value::from(bytes));
    }
    let body = (parent, choose.title(), options);
    let reply = (c.call_method(Some(PORTAL), PATH, Some(CHOOSER), "OpenFile", &body))
        .map_err(|e| why(&e))?;
    let request: OwnedObjectPath = reply.body().deserialize().map_err(|e| e.to_string())?;
    // A portal from before the token names a request of its own.
    let answers = if request.as_str() == handle {
        answers
    } else {
        self::answers(&c, request.as_str())?
    };
    let message = (answers.into_iter().next())
        .ok_or("the session bus went away")?
        .map_err(|e| e.to_string())?;
    let (response, results): (u32, HashMap<String, OwnedValue>) =
        message.body().deserialize().map_err(|e| e.to_string())?;
    match response {
        0 => {
            let uris = (results.get("uris"))
                .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
                .unwrap_or_default();
            files(&uris)
        }
        1 => Ok(Vec::new()),
        _ => Err("the chooser ended without an answer".into()),
    }
}

/// The files the portal's `uris` name, in their order, each as its setting
/// writes it; a URI that names no file here is left out.
fn files(uris: &[String]) -> Result<Vec<String>, String> {
    (uris.iter().filter_map(|u| from_uri(u)))
        .map(|p| written(&p))
        .collect()
}

/// The portal's answers on request `handle`.
fn answers(c: &Connection, handle: &str) -> Result<MessageIterator, String> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)
        .and_then(|b| b.path(handle.to_owned()))
        .and_then(|b| b.interface(REQUEST))
        .and_then(|b| b.member("Response"))
        .map(|b| b.build())
        .map_err(|e| e.to_string())?;
    MessageIterator::for_match_rule(rule, c, Some(1)).map_err(|e| e.to_string())
}

/// Why a call to the portal failed, in words for the line under the
/// setting.
fn why(e: &zbus::Error) -> String {
    let zbus::Error::MethodError(name, text, _) = e else {
        return e.to_string();
    };
    match name.as_str() {
        "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner" => "no xdg-desktop-portal".into(),
        "org.freedesktop.DBus.Error.UnknownMethod"
        | "org.freedesktop.DBus.Error.UnknownInterface"
        | "org.freedesktop.DBus.Error.UnknownObject" => "the portal has no file chooser".into(),
        other => text.clone().unwrap_or_else(|| other.to_owned()),
    }
}

/// The path a `file://` URI names, its escapes undone; none for any other.
fn from_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    // The host, empty or `localhost` for a file here.
    let path = &rest[rest.find('/')?..];
    let mut bytes = Vec::with_capacity(path.len());
    let mut it = path.bytes();
    while let Some(b) = it.next() {
        if b != b'%' {
            bytes.push(b);
            continue;
        }
        let hex = [it.next()?, it.next()?];
        let hex = std::str::from_utf8(&hex).ok()?;
        bytes.push(u8::from_str_radix(hex, 16).ok()?);
    }
    Some(PathBuf::from(OsStr::from_bytes(&bytes)))
}

/// `path` as the settings write it: from `~` where it is in the home
/// folder, which keeps the settings file good for another user's home.
fn written(path: &Path) -> Result<String, String> {
    let home = crate::xdg::home();
    let rest = home.as_deref().and_then(|h| path.strip_prefix(h).ok());
    let text = match rest {
        Some(rest) if rest.as_os_str().is_empty() => Some("~".to_owned()),
        Some(rest) => rest.to_str().map(|r| format!("~/{r}")),
        None => path.to_str().map(str::to_owned),
    };
    text.ok_or_else(|| {
        format!(
            "{} isn't UTF-8, which the settings can't hold",
            path.display()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the portal answers, escaped, with an empty host or `localhost`;
    /// written from `~` where it is in the home folder.
    #[test]
    fn a_file_uri_becomes_a_path_from_the_home_folder() {
        let path = from_uri("file:///srv/My%20Pictures/caf%C3%A9.png").unwrap();
        assert_eq!(path, Path::new("/srv/My Pictures/café.png"));
        assert_eq!(
            from_uri("file://localhost/srv/a.png").unwrap(),
            Path::new("/srv/a.png")
        );
        for wrong in [
            "https://example.org/a.png",
            "file:///a%2",
            "file:///a%zz",
            "/srv/a.png",
        ] {
            assert_eq!(from_uri(wrong), None, "{wrong}");
        }
        let home = crate::xdg::home().expect("a home folder");
        assert_eq!(
            written(&home.join("Pictures/nzxt")),
            Ok("~/Pictures/nzxt".into())
        );
        assert_eq!(written(&home), Ok("~".into()));
        let elsewhere = Path::new("/nowhere/tonish/walls");
        assert_eq!(written(elsewhere), Ok("/nowhere/tonish/walls".into()));
        let latin1 = PathBuf::from(OsStr::from_bytes(b"/srv/caf\xe9"));
        assert!(
            written(&latin1)
                .unwrap_err()
                .ends_with("isn't UTF-8, which the settings can't hold")
        );
    }

    /// Every file, for a list that takes several at once, in the order the
    /// portal gave them; what isn't a file here is left out.
    #[test]
    fn several_files_chosen_are_handed_back_in_order() {
        let home = crate::xdg::home().expect("a home folder");
        let uri = |path: &Path| format!("file://{}", path.display());
        let uris = [
            "file:///srv/z.gif".to_owned(),
            "https://example.org/a.png".to_owned(),
            uri(&home.join("Pictures/a.png")),
        ];
        assert_eq!(
            files(&uris),
            Ok(vec!["/srv/z.gif".into(), "~/Pictures/a.png".into()])
        );
        assert_eq!(files(&[]), Ok(Vec::new()), "cancelled");
    }

    /// In the folder the setting names, or the nearest one round it that
    /// exists; the portal's own for a blank or relative setting.
    #[test]
    fn the_chooser_opens_in_the_folder_the_setting_names() {
        let folder = crate::testing::Folder::new("chooser-start");
        let named = folder.path().join("gone/deeper/wall.png");
        assert_eq!(
            start(&named.display().to_string()),
            Some(folder.path().to_owned())
        );
        assert_eq!(
            start(&folder.path().display().to_string()),
            Some(folder.path().to_owned())
        );
        assert_eq!(start("  "), None);
        assert_eq!(start("walls/a.png"), None);
    }

    /// Sounds in the formats the players read, and pictures in those tonish
    /// reads, GIFs only for a list, which can show them moving.
    #[test]
    fn each_chooser_offers_its_own_kind_of_file() {
        let (name, types) = Choose::Sound.filter();
        assert_eq!(name, "Sounds");
        assert!(
            types.iter().all(|(_, t)| t.starts_with("audio/")),
            "{types:?}"
        );
        let gif = (1, "image/gif");
        let (name, types) = Choose::Picture.filter();
        assert_eq!((name, types.contains(&gif)), ("Pictures", false));
        let (name, types) = Choose::Pictures.filter();
        assert_eq!((name, types.contains(&gif)), ("Pictures", true));
    }

    /// A chooser open for one setting, and a failure, go as the next opens.
    #[test]
    fn a_new_chooser_lets_the_last_one_s_failure_go() {
        refuse("theme.wallpaper", "no xdg-desktop-portal".into());
        assert_eq!(
            failed("theme.wallpaper").as_deref(),
            Some("no xdg-desktop-portal")
        );
        open("nzxt.pictures", Choose::Pictures, "");
        assert!(choosing("nzxt.pictures") && !choosing("theme.wallpaper"));
        assert_eq!(failed("theme.wallpaper"), None);
        refuse("nzxt.pictures", "that makes 65 pictures".into());
        forget();
        assert_eq!(failed("nzxt.pictures"), None);
    }
}
