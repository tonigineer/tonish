//! Writing a file of an app's: only where it changes, so that an app that
//! watches it, and the user's dotfiles under git, see nothing for nothing,
//! and whole, through a file beside it and a rename, so that an app never
//! reads half of it.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// `text` into `path`, unless it holds it already. A symlink stays one:
/// the file it points to is written, as the user's configs are links into
/// their dotfiles. The file keeps its permissions, as lazygit's config is
/// the user's alone, and its folder is made where it is missing. Returns
/// whether it wrote.
pub(super) fn write(path: &Path, text: &str) -> io::Result<bool> {
    let path = resolved(path)?;
    match fs::read(&path) {
        Ok(old) if old == text.as_bytes() => return Ok(false),
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".tonish-new");
    let new = path.with_file_name(name);
    fs::write(&new, text)?;
    let kept = match fs::metadata(&path) {
        Ok(meta) => fs::set_permissions(&new, meta.permissions()),
        Err(_) => Ok(()),
    };
    let renamed = kept.and_then(|()| fs::rename(&new, &path));
    if renamed.is_err() {
        let _ = fs::remove_file(&new);
    }
    renamed.map(|()| true)
}

/// The file `path` stands for: where it is a symlink, the file it points
/// to, even one that isn't there yet; else `path` itself.
fn resolved(path: &Path) -> io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => match fs::canonicalize(path) {
            Ok(target) => Ok(target),
            Err(_) => {
                let target = fs::read_link(path)?;
                Ok(path.parent().map_or(target.clone(), |p| p.join(target)))
            }
        },
        _ => Ok(path.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    use super::*;
    use crate::testing::Folder;

    /// Not even through a rename onto it, which an app watching it would
    /// take for a change.
    #[test]
    fn an_unchanged_file_is_not_written_again() {
        let folder = Folder::new("write-unchanged");
        let path = folder.path().join("themes/tonish.conf");
        assert!(write(&path, "background #2e3440\n").unwrap());
        let inode = fs::metadata(&path).unwrap().ino();
        assert!(!write(&path, "background #2e3440\n").unwrap());
        assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
        assert!(write(&path, "background #eceff4\n").unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "background #eceff4\n");
        let left: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().collect();
        assert_eq!(left.len(), 1, "no file beside it is left");
    }

    /// And one whose file isn't there yet makes it there.
    #[test]
    fn a_symlinked_config_is_edited_where_it_points() {
        let folder = Folder::new("write-symlink");
        let (dotfiles, config) = (folder.path().join("dotfiles"), folder.path().join("config"));
        fs::create_dir_all(&dotfiles).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::write(dotfiles.join("kitty.conf"), "font_size 11\n").unwrap();
        let link = config.join("kitty.conf");
        symlink("../dotfiles/kitty.conf", &link).unwrap();
        assert!(write(&link, "font_size 12\n").unwrap());
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(dotfiles.join("kitty.conf")).unwrap(),
            "font_size 12\n"
        );
        let dangling = config.join("theme.toml");
        symlink("../dotfiles/theme.toml", &dangling).unwrap();
        assert!(write(&dangling, "[flavor]\n").unwrap());
        assert!(
            fs::symlink_metadata(&dangling)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_to_string(dotfiles.join("theme.toml")).unwrap(),
            "[flavor]\n"
        );
    }

    #[test]
    fn a_written_file_keeps_its_permissions() {
        let folder = Folder::new("write-permissions");
        let path = folder.path().join("config.yml");
        fs::write(&path, "gui:\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(write(&path, "gui:\n  theme:\n").unwrap());
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
