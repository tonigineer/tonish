//! The URIs other programs name files by: the portal's file chooser, and
//! the players' covers.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// The path a `file://` URI names, its escapes undone; none for any other.
pub(crate) fn file(uri: &str) -> Option<PathBuf> {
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// As the portal answers, escaped, with an empty host or `localhost`.
    #[test]
    fn a_file_uri_names_a_path() {
        let path = file("file:///srv/My%20Pictures/caf%C3%A9.png").unwrap();
        assert_eq!(path, Path::new("/srv/My Pictures/café.png"));
        assert_eq!(
            file("file://localhost/srv/a.png").unwrap(),
            Path::new("/srv/a.png")
        );
        for wrong in [
            "https://example.org/a.png",
            "file:///a%2",
            "file:///a%zz",
            "/srv/a.png",
        ] {
            assert_eq!(file(wrong), None, "{wrong}");
        }
    }
}
