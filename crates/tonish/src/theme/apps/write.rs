//! Writing a file of an app's: only where it changes, so that an app that
//! watches it, and the user's dotfiles under git, see nothing for nothing,
//! and whole, through a file beside it and a rename, so that an app never
//! reads half of it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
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
    replace(&path, text.as_bytes()).map(|()| true)
}

/// `path`'s own bytes written back through a rename, as
/// [`write`](fn@write) would write new ones, for an app that watches the
/// file and reads it at each rename over it, where the app needs to read it
/// again though it holds the same.
pub(super) fn again(path: &Path) -> io::Result<()> {
    let path = resolved(path)?;
    let bytes = fs::read(&path)?;
    replace(&path, &bytes)
}

/// `bytes` into `path`, a file that isn't a symlink, through a file beside
/// it and a rename, with the old file's permissions, and its folder made
/// where it is missing.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".tonish-new");
    let new = path.with_file_name(name);
    // Made with the old file's permissions, which the umask can only take
    // from, and then given them exactly, so that the new file never has
    // more, not even for the instant before. A new file gets 0o666 less the
    // umask, as fs::write gives it.
    let old = fs::metadata(path).ok().map(|meta| meta.permissions());
    let mode = old.as_ref().map_or(0o666, |p| p.mode() & 0o777);
    let written = create(&new, mode).and_then(|mut file| file.write_all(bytes));
    let kept = written.and_then(|()| old.map_or(Ok(()), |p| fs::set_permissions(&new, p)));
    let renamed = kept.and_then(|()| fs::rename(&new, path));
    if renamed.is_err() {
        let _ = fs::remove_file(&new);
    }
    renamed
}

/// A file made at `new` for writing, with the permissions `mode` less
/// those the umask takes. One left there, by a crash between a write and
/// its rename, goes first, since an open of it would keep its own.
fn create(new: &Path, mode: u32) -> io::Result<File> {
    match fs::remove_file(new) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    (OpenOptions::new())
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(new)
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

    /// For an app that reads the file it watches at each rename over it,
    /// as Code does the theme it shows: a new file in its place, with the
    /// same bytes and permissions, and nothing left beside it.
    #[test]
    fn again_puts_the_same_bytes_back_through_a_rename() {
        let folder = Folder::new("write-again");
        let path = folder.path().join("themes/tonish-dark.json");
        assert!(write(&path, "{\"name\": \"tonish Dark\"}\n").unwrap());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let inode = fs::metadata(&path).unwrap().ino();
        again(&path).unwrap();
        let meta = fs::metadata(&path).unwrap();
        assert_ne!(meta.ino(), inode);
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "{\"name\": \"tonish Dark\"}\n"
        );
        let left: Vec<_> = fs::read_dir(path.parent().unwrap()).unwrap().collect();
        assert_eq!(left.len(), 1, "no file beside it is left");
        let gone = folder.path().join("themes/gone.json");
        assert!(again(&gone).is_err());
        assert!(!gone.exists());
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

    /// Not even for the instant before the old file's permissions are
    /// given to it, nor where a crash left one there with more.
    #[test]
    fn a_new_file_is_made_with_no_more_permissions_than_the_old() {
        let folder = Folder::new("write-create");
        let new = folder.path().join("config.yml.tonish-new");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        drop(create(&new, 0o600).unwrap());
        assert_eq!(mode(&new), 0o600);
        fs::write(&new, "left by a crash\n").unwrap();
        fs::set_permissions(&new, fs::Permissions::from_mode(0o644)).unwrap();
        drop(create(&new, 0o600).unwrap());
        assert_eq!(mode(&new), 0o600);
        assert_eq!(fs::read_to_string(&new).unwrap(), "");
    }
}
