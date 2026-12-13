//! The XDG base directories, read the same way everywhere, as the spec has
//! them: a variable set to an absolute path, or else its default under
//! HOME. A relative path counts as unset, as the spec says, and as sway
//! and waybar take it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// `text` as a path, a leading `~` the home folder, as the shell would
/// have it: none for a `~` without a home.
pub(crate) fn expand(text: &str) -> Option<PathBuf> {
    match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            Some(home()?.join(rest.trim_start_matches('/')))
        }
        _ => Some(PathBuf::from(text)),
    }
}

/// The settings file's folder, which every relative path a setting names
/// is read from. The shell sets it once, as it reads the file, because the
/// NZXT thread and the settings' window read such paths and aren't told
/// where the file is.
static SETTINGS_FOLDER: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn settings_read_from(file: &Path) {
    if let Some(folder) = file.parent() {
        let _ = SETTINGS_FOLDER.set(folder.to_owned());
    }
}

/// `text` as a setting names a path: a leading `~` the home folder, and a
/// relative path from `folder`, the settings file's, so that it means the
/// same whichever folder tonish was started in.
pub(crate) fn in_folder(text: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let path = expand(text.trim())?;
    Some(match folder {
        Some(f) if path.is_relative() => f.join(path),
        _ => path,
    })
}

/// [`in_folder`], from the settings file tonish read.
pub(crate) fn setting(text: &str) -> Option<PathBuf> {
    in_folder(text, SETTINGS_FOLDER.get().map(PathBuf::as_path))
}

pub(crate) fn config_home() -> Option<PathBuf> {
    base(
        std::env::var_os("XDG_CONFIG_HOME"),
        home().as_deref(),
        ".config",
    )
}

pub(crate) fn data_home() -> Option<PathBuf> {
    base(
        std::env::var_os("XDG_DATA_HOME"),
        home().as_deref(),
        ".local/share",
    )
}

pub(crate) fn state_home() -> Option<PathBuf> {
    base(
        std::env::var_os("XDG_STATE_HOME"),
        home().as_deref(),
        ".local/state",
    )
}

/// File `name` in tonish's folder of the state folder. None in tests, which
/// keep out of the user's.
pub(crate) fn state_file(name: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(state_home()?.join("tonish").join(name))
}

/// The lines of state file `name`, but the empty ones; none where it is
/// missing or unreadable.
pub(crate) fn read_state(name: &str) -> Vec<String> {
    state_file(name).map_or_else(Vec::new, |f| read_lines(&f))
}

/// `lines` in state file `name`, a line each, its folder made where it is
/// missing.
pub(crate) fn write_state(name: &str, lines: &[String]) -> std::io::Result<()> {
    state_file(name).map_or(Ok(()), |f| write_lines(&f, lines))
}

/// As [`read_state`], from `file`.
pub(crate) fn read_lines(file: &Path) -> Vec<String> {
    (std::fs::read_to_string(file).unwrap_or_default().lines())
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// As [`write_state`], to `file`.
pub(crate) fn write_lines(file: &Path, lines: &[String]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    std::fs::write(file, text)
}

pub(crate) fn cache_home() -> Option<PathBuf> {
    base(
        std::env::var_os("XDG_CACHE_HOME"),
        home().as_deref(),
        ".cache",
    )
}

/// The data folders to look in, the user's first: `XDG_DATA_HOME`, those
/// `XDG_DATA_DIRS` lists, and Flatpak's exports, which a session started
/// without Flatpak's profile leaves out of `XDG_DATA_DIRS`.
pub(crate) fn data_folders() -> Vec<PathBuf> {
    let home = home();
    let flatpak = [
        home.as_ref()
            .map(|h| h.join(".local/share/flatpak/exports/share")),
        Some("/var/lib/flatpak/exports/share".into()),
    ];
    let mut all: Vec<PathBuf> = (data_home().into_iter())
        .chain(dirs(std::env::var_os("XDG_DATA_DIRS")))
        .chain(flatpak.into_iter().flatten())
        .collect();
    let mut seen = std::collections::HashSet::new();
    all.retain(|d| seen.insert(d.clone()));
    all
}

/// tonish's folder in `XDG_RUNTIME_DIR`, made where it is missing, for the
/// files it hands other programs: the user's alone, and gone at logout.
/// Without the variable, the system's temporary folder stands in.
pub(crate) fn runtime_folder() -> PathBuf {
    let dir = (std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
        .filter(|p| p.is_absolute())
        .unwrap_or_else(std::env::temp_dir)
        .join("tonish");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// The folder `var` names, where it is absolute, or else `default` under
/// `home`. The values come in, rather than being read here, so that tests
/// try any: changing the real environment is unsafe since Rust 2024, and
/// races with tests running in parallel.
pub(crate) fn base(var: Option<OsString>, home: Option<&Path>, default: &str) -> Option<PathBuf> {
    (var.map(PathBuf::from))
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(default)))
}

/// The system's config folders, those `XDG_CONFIG_DIRS` lists, which an
/// app reads where the user has no config of their own.
pub(crate) fn config_dirs() -> Vec<PathBuf> {
    listed(std::env::var_os("XDG_CONFIG_DIRS"), &["/etc/xdg"])
}

/// The folders `var`, `XDG_DATA_DIRS`, lists, as [`listed`] has them.
fn dirs(var: Option<OsString>) -> Vec<PathBuf> {
    listed(var, &["/usr/local/share", "/usr/share"])
}

/// The absolute folders of a list such as `XDG_DATA_DIRS`, or `default`,
/// the spec's for that list, where it has none.
fn listed(var: Option<OsString>, default: &[&str]) -> Vec<PathBuf> {
    let listed: Vec<PathBuf> = (var.as_ref().and_then(|v| v.to_str()))
        .unwrap_or("")
        .split(':')
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect();
    if listed.is_empty() {
        default.iter().map(PathBuf::from).collect()
    } else {
        listed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_the_variable_s_where_absolute_or_else_under_home() {
        let home = Some(Path::new("/home/u"));
        let at = |var: Option<&str>| base(var.map(Into::into), home, ".config");
        assert_eq!(at(Some("/x/conf")), Some("/x/conf".into()));
        assert_eq!(at(Some("relative")), Some("/home/u/.config".into()));
        assert_eq!(at(Some("")), Some("/home/u/.config".into()));
        assert_eq!(at(None), Some("/home/u/.config".into()));
        assert_eq!(base(None, None, ".config"), None);
    }

    #[test]
    fn a_list_keeps_its_absolute_folders_or_has_the_spec_s() {
        let list = |v: &str| dirs(Some(v.into()));
        assert_eq!(list("/a:rel:/b"), [PathBuf::from("/a"), "/b".into()]);
        let spec = [PathBuf::from("/usr/local/share"), "/usr/share".into()];
        assert_eq!(list(""), spec);
        assert_eq!(dirs(None), spec);
    }

    /// So that it means the same whichever folder tonish was started in,
    /// as the wallpaper's does; `~` and an absolute path stay as they are.
    #[test]
    fn a_relative_path_in_a_setting_is_from_the_settings_folder() {
        let folder = Path::new("/home/u/.config/tonish");
        let pictures = Some(folder.join("pictures"));
        assert_eq!(in_folder("pictures", Some(folder)), pictures);
        let home = home().unwrap().join("Pictures/nzxt");
        assert_eq!(in_folder(" ~/Pictures/nzxt ", Some(folder)), Some(home));
        let absolute = Some(PathBuf::from("/data/nzxt"));
        assert_eq!(in_folder("/data/nzxt", Some(folder)), absolute);
        let unread = Some(PathBuf::from("pictures"));
        assert_eq!(in_folder("pictures", None), unread, "no settings file");
        settings_read_from(&folder.join("config.luau"));
        assert_eq!(setting("pictures"), pictures);
    }

    #[test]
    fn a_state_file_s_lines_read_back_as_written() {
        let folder = crate::testing::Folder::new("xdg-state");
        let file = folder.path().join("tonish").join("kept");
        assert_eq!(read_lines(&file), Vec::<String>::new(), "before any");
        let lines = ["DE\t3\t1764000000", "NL\t1\t1763000000"].map(String::from);
        write_lines(&file, &lines).unwrap();
        assert_eq!(read_lines(&file), lines, "its folder made");
        std::fs::write(&file, "a\n\nb\n").unwrap();
        assert_eq!(read_lines(&file), ["a", "b"], "an empty line skipped");
        assert_eq!(state_file("kept"), None, "never the user's in a test");
        assert_eq!(read_state("kept"), Vec::<String>::new());
        assert!(write_state("kept", &lines).is_ok());
    }
}
