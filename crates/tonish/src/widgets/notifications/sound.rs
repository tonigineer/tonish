//! The sound a notification plays as it comes out, or into the bell's open
//! panel: a sound of the freedesktop sound theme by its name, or a file,
//! through PipeWire's `pw-play`, or else PulseAudio's `paplay`, which the
//! sound widget's `pactl` comes with. A player that starts as one comes is
//! enough: a notification's sound needs no latency below a process's start,
//! and a library would play nothing tonish needs otherwise.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use tracing::{debug, warn};

use crate::desktop;
use crate::xdg;

/// Tried in turn, PipeWire's first, whose pulse server answers `paplay`
/// too on a desktop that runs PipeWire.
const PLAYERS: [&str; 2] = ["pw-play", "paplay"];

/// The formats the sound theme's files come in, as the sound theme
/// specification lists them.
const FORMATS: [&str; 3] = ["oga", "ogg", "wav"];

/// Whether neither player was found, which is said once.
static NO_PLAYER: AtomicBool = AtomicBool::new(false);

/// A sound to play: one of the sound theme's by its name, as
/// `message-new-instant`, or a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Sound {
    Named(String),
    File(PathBuf),
}

impl Sound {
    /// As `notifications.sound` names it, none while it is empty: a name of
    /// letters, digits, dashes and underscores, as the sound naming
    /// specification's are, or else a file, relative to the settings'
    /// folder as every setting that names one is.
    pub(crate) fn of_setting(text: &str) -> Option<Sound> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let named = (text.chars()).all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if named {
            Some(Sound::Named(text.into()))
        } else {
            xdg::setting(text).map(Sound::File)
        }
    }

    /// Its file, a named one as `<dir>/sounds/freedesktop/stereo/<name>`
    /// in the first of the data folders `dirs` that has it, none where
    /// there is no such file.
    pub(crate) fn find(&self, dirs: &[PathBuf]) -> Option<PathBuf> {
        match self {
            Sound::File(path) => path.is_file().then(|| path.clone()),
            Sound::Named(name) => (dirs.iter())
                .map(|d| d.join("sounds/freedesktop/stereo"))
                .flat_map(|d| FORMATS.map(|f| d.join(format!("{name}.{f}"))))
                .find(|p| p.is_file()),
        }
    }
}

/// `notifications.sound` as `text` has it, where it finds a file to play
/// in the data folders `dirs`: none while it is empty, or names a sound the
/// theme hasn't got or a file that isn't there. Only then are the apps told
/// that tonish plays sounds, since one told so may stop playing its own.
pub(crate) fn playable(text: &str, dirs: &[PathBuf]) -> Option<Sound> {
    Sound::of_setting(text).filter(|s| s.find(dirs).is_some())
}

/// What a notification from `app` plays of `sounds`, as
/// [`server::sounds`](super::server::sounds) lists them: the first that is
/// found in the data folders `dirs`. Returns whether one started. An
/// app's that can't be found is said at `debug`, since telling the apps
/// tonish plays sounds may stop one playing its own, for a sound tonish
/// hasn't got.
pub(crate) fn play(sounds: &[Sound], app: &str, dirs: &[PathBuf]) -> bool {
    for sound in sounds {
        let Some(path) = sound.find(dirs) else {
            debug!(app = %app, sound = ?sound, "notification sound not found");
            continue;
        };
        debug!(app = %app, sound = %path.display(), "notification sound");
        start(&path);
        return true;
    }
    false
}

/// Plays `notifications.sound` as `text` has it, for the settings' button
/// that tries it.
pub(crate) fn try_setting(text: &str) {
    if let Some(sound) = Sound::of_setting(text) {
        play(&[sound], "tonish", &xdg::data_folders());
    }
}

/// What the settings' field says plays, under `notifications.sound` as
/// `text`, or what is wrong with it, which keeps it from being set.
pub(crate) fn shows(text: &str) -> Result<String, String> {
    plays(text, &xdg::data_folders())
}

/// As [`shows`], with the sound theme in the data folders `dirs`.
fn plays(text: &str, dirs: &[PathBuf]) -> Result<String, String> {
    let Some(sound) = Sound::of_setting(text) else {
        return Ok("nothing: apps play their own sounds".into());
    };
    match (sound.find(dirs), &sound) {
        (Some(_), Sound::Named(name)) => Ok(format!("the sound theme's {name}")),
        (Some(path), Sound::File(_)) => Ok(path.display().to_string()),
        (None, Sound::Named(name)) => Err(format!("the sound theme has no {name}")),
        (None, Sound::File(path)) => Err(format!("{} is no file", path.display())),
    }
}

/// What the tests' notifications played, in place of a player.
#[cfg(test)]
static PLAYED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// The files played since this was last asked, for the tests, which play
/// none on the machine.
#[cfg(test)]
pub(crate) fn played() -> Vec<PathBuf> {
    std::mem::take(&mut crate::sync::lock(&PLAYED))
}

/// Starts the first player there is on `path`, and leaves it to play: it
/// ends by itself with the sound.
fn start(path: &Path) {
    // A test never sounds on the machine: it reads what would have played.
    // A check at run time, as the server's thread makes, which leaves the
    // players used in the tests' build.
    if cfg!(test) {
        #[cfg(test)]
        crate::sync::lock(&PLAYED).push(path.to_owned());
        return;
    }
    for player in PLAYERS {
        let mut command = desktop::detached(player);
        command.arg(path);
        match desktop::start(&mut command) {
            Ok(()) => return,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => {
                warn!(player, "cannot play the notification sound: {e}");
                return;
            }
        }
    }
    if !NO_PLAYER.swap(true, Ordering::Relaxed) {
        warn!(players = ?PLAYERS, "no player for the notification sound");
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::Folder;

    /// `name` under `dir`'s sound theme, made.
    fn theme_sound(dir: &Path, name: &str) -> PathBuf {
        let stereo = dir.join("sounds/freedesktop/stereo");
        fs::create_dir_all(&stereo).unwrap();
        let path = stereo.join(name);
        fs::write(&path, b"").unwrap();
        path
    }

    /// In the first data folder that has it, in any of the theme's formats,
    /// and nowhere else; a file where it is.
    #[test]
    fn a_theme_sound_is_found_over_xdg_data_dirs() {
        let folder = Folder::new("sound-theme");
        let (home, system) = (folder.path().join("home"), folder.path().join("system"));
        let dirs = [home.clone(), system.clone()];
        let bell = theme_sound(&home, "bell.oga");
        theme_sound(&system, "bell.oga");
        let complete = theme_sound(&system, "complete.wav");
        let named = |name: &str| Sound::Named(name.into()).find(&dirs);
        assert_eq!(named("bell"), Some(bell.clone()));
        assert_eq!(named("complete"), Some(complete));
        assert_eq!(named("message"), None);
        assert_eq!(Sound::File(bell.clone()).find(&[]), Some(bell));
        assert_eq!(Sound::File(home.join("gone.oga")).find(&dirs), None);
        assert_eq!(Sound::File(home).find(&dirs), None, "a folder");
    }

    /// Letters, digits, dashes and underscores are a name, as the sound
    /// naming specification's are; anything else a file; nothing blank.
    #[test]
    fn the_setting_names_a_theme_sound_or_a_file() {
        assert_eq!(Sound::of_setting(""), None);
        assert_eq!(Sound::of_setting("  "), None);
        let named = Sound::Named("message-new-instant".into());
        assert_eq!(Sound::of_setting(" message-new-instant "), Some(named));
        let named = Sound::Named("dialog_warning2".into());
        assert_eq!(Sound::of_setting("dialog_warning2"), Some(named));
        let file = Sound::File("/srv/ding.oga".into());
        assert_eq!(Sound::of_setting("/srv/ding.oga"), Some(file));
        assert!(matches!(
            Sound::of_setting("sounds/ding.oga"),
            Some(Sound::File(_))
        ));
    }

    /// What the field says under the setting: what plays, or why it can't.
    #[test]
    fn the_field_says_what_plays_or_that_it_is_missing() {
        let folder = Folder::new("sound-field");
        let dirs = [folder.path().to_owned()];
        let file = theme_sound(folder.path(), "bell.oga");
        let file = file.display().to_string();
        assert_eq!(
            plays("", &dirs),
            Ok("nothing: apps play their own sounds".into())
        );
        assert_eq!(plays("bell", &dirs), Ok("the sound theme's bell".into()));
        assert_eq!(
            plays("complete", &dirs),
            Err("the sound theme has no complete".into())
        );
        assert_eq!(plays(&file, &dirs), Ok(file.clone()));
        let gone = folder.path().join("gone.oga").display().to_string();
        assert_eq!(plays(&gone, &dirs), Err(format!("{gone} is no file")));
    }

    /// A sound of the theme while the theme has it, a file while it is
    /// there, and nothing else, which the apps are then not told of.
    #[test]
    fn the_setting_plays_only_a_sound_that_is_found() {
        let folder = Folder::new("sound-playable");
        let dirs = [folder.path().to_owned()];
        theme_sound(folder.path(), "bell.oga");
        let file = folder.path().join("ding.oga");
        fs::write(&file, b"").unwrap();
        let file = file.display().to_string();
        assert_eq!(playable("bell", &dirs), Some(Sound::Named("bell".into())));
        assert_eq!(playable("complete", &dirs), None);
        assert_eq!(playable("bell", &[]), None, "no theme");
        assert_eq!(playable(&file, &dirs), Some(Sound::File(file.into())));
        let gone = folder.path().join("gone.oga").display().to_string();
        assert_eq!(playable(&gone, &dirs), None);
        assert_eq!(playable("", &dirs), None);
    }

    /// The first sound that is found, and only that one, in the data
    /// folders given.
    #[test]
    fn the_first_sound_found_plays() {
        let folder = Folder::new("sound-play");
        let file = theme_sound(folder.path(), "ding.oga");
        let gone = Sound::File(folder.path().join("gone.oga"));
        let sounds = [gone, Sound::File(file.clone()), Sound::File(file.clone())];
        assert!(play(&sounds, "Chat", &[]));
        assert_eq!(played(), std::slice::from_ref(&file));
        assert!(!play(&sounds[..1], "Chat", &[]));
        assert_eq!(played(), Vec::<PathBuf>::new());
        let ding = [Sound::Named("ding".into())];
        assert!(play(&ding, "Chat", &[folder.path().to_owned()]));
        assert_eq!(played(), [file]);
    }
}
