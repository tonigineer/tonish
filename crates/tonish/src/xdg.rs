//! The XDG base directories, read the same way everywhere, as the spec has
//! them: a variable set to an absolute path, or else its default under
//! HOME. A relative path counts as unset, as the spec says, and as sway
//! and waybar take it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(crate) fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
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

// Only the launcher's history keeps state, which tests keep out of the
// user's.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn state_home() -> Option<PathBuf> {
    base(
        std::env::var_os("XDG_STATE_HOME"),
        home().as_deref(),
        ".local/state",
    )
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

/// The absolute folders of a list such as `XDG_DATA_DIRS`, or the spec's
/// default where it has none.
fn dirs(var: Option<OsString>) -> Vec<PathBuf> {
    let listed: Vec<PathBuf> = (var.as_ref().and_then(|v| v.to_str()))
        .unwrap_or("")
        .split(':')
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect();
    if listed.is_empty() {
        vec!["/usr/local/share".into(), "/usr/share".into()]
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
}
