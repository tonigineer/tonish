//! The user's picture on the OS panel, round, from the file
//! [`Info`](super::info::Info) names.
//!
//! A photo straight from a camera takes a tenth of a second to decode, so a
//! thread of its own makes each picture, once for each file, time it was
//! written and size, and the panel draws the user's initial until it has.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use renderer::Pixmap;
use tracing::debug;

use crate::picture::{self, Picture};
use crate::sync::{self, lock};

/// A picture as far as it is made.
#[derive(Clone)]
pub(super) enum Face {
    Ready(Arc<Pixmap>),
    Coming,
    Missing,
}

/// The pictures kept: the small one and the large one the panel shows, at
/// a few monitors' scales, or those before them while a new file takes
/// their place.
const KEPT: usize = 6;

type Key = (PathBuf, SystemTime, usize);

/// Each picture asked for, as far as its thread has made it.
static MADE: Mutex<Vec<(Key, Face)>> = Mutex::new(Vec::new());

/// The picture in the file at `path`, written at `written`, round and `px`
/// physical pixels across.
pub(super) fn face(path: &Path, written: SystemTime, px: usize) -> Face {
    let key = (path.to_owned(), written, px);
    let mut made = lock(&MADE);
    if let Some((_, face)) = made.iter().find(|(k, _)| *k == key) {
        return face.clone();
    }
    if made.len() >= KEPT {
        made.remove(0);
    }
    made.push((key.clone(), Face::Coming));
    sync::spawn("face", "the user's picture", move || {
        let face = match picture::decode(&key.0) {
            Ok(picture) => Face::Ready(round(&picture, key.2)),
            Err(e) => {
                debug!(file = %key.0.display(), "the user's picture could not be read: {e}");
                Face::Missing
            }
        };
        if let Some(entry) = lock(&MADE).iter_mut().find(|(k, _)| *k == key) {
            entry.1 = face;
        }
    });
    Face::Coming
}

/// Keeps `pixmap` as the picture made from the file at `path`, so that a
/// test draws it without a file or a thread.
#[cfg(test)]
pub(super) fn made(path: &Path, written: SystemTime, px: usize, pixmap: Arc<Pixmap>) {
    let key = (path.to_owned(), written, px);
    let mut made = lock(&MADE);
    made.retain(|(k, _)| *k != key);
    made.push((key, Face::Ready(pixmap)));
}

/// `picture` cut to a square from its middle, `px` pixels across, and
/// that to a circle.
fn round(picture: &Picture, px: usize) -> Arc<Pixmap> {
    let px = px.max(1);
    let mut covered = picture::cover(picture, (px, px));
    picture::round_corners(&mut covered.bytes, (px, px), px as f32 / 2.0);
    Pixmap::new((px, px), covered.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture wider than high gives up its sides, and the circle clears
    /// the square's corners and keeps its middle.
    #[test]
    fn a_picture_is_cut_to_a_circle_from_its_middle() {
        let picture = Picture::from_fn((40, 20), |x, _| {
            if (10..30).contains(&x) {
                [200, 0, 0, 255]
            } else {
                [0, 0, 200, 255]
            }
        });
        let pixmap = round(&picture, 10);
        assert_eq!(pixmap.size(), (10, 10));
        let at = |x: usize, y: usize| {
            let i = (y * 10 + x) * 4;
            <[u8; 4]>::try_from(&pixmap.rgba()[i..i + 4]).unwrap()
        };
        assert_eq!(at(5, 5), [200, 0, 0, 255]);
        assert_eq!(at(0, 5)[..3], [200, 0, 0], "the sides are cut off");
        for corner in [(0, 0), (9, 0), (0, 9), (9, 9)] {
            assert_eq!(at(corner.0, corner.1)[3], 0, "{corner:?}");
        }
    }
}
