//! The songs' covers: each read once, as its player names it, since a
//! cover's file may be gone once its song is, and kept in memory alone, as
//! a cache on the disk would be a record of what was played.

use std::process::Command;
use std::sync::{Arc, Mutex};

use renderer::{Bitmap, Pixmap, Point, RoundedRect, Scene};
use tracing::debug;

use super::players;
use crate::children;
use crate::picture::{self, Picture};
use crate::sync::{self, lock};
use crate::uri;
use crate::widgets::Pen;

/// The longest side a picture is kept at, in pixels: more than the panel
/// shows it at on any usual monitor, where some covers come 3000 across,
/// 27 MB once decoded.
const LARGEST: usize = 512;

/// The most sizes a cover is kept made for: on the bar, at the top of the
/// panel and in its rows, at a few monitors' scales.
const SIZES: usize = 8;

/// A cover as far as it is read.
#[derive(Clone)]
enum Read {
    Coming,
    /// Nothing that can be read, or no picture tonish decodes.
    Missing,
    Ready(Arc<Picture>),
}

struct Cover {
    address: String,
    read: Read,
    /// The pixmaps made of it, by their side and how round their corners
    /// are, in physical pixels.
    made: Vec<((usize, usize), Arc<Pixmap>)>,
}

/// Those of the players that show.
static COVERS: Mutex<Vec<Cover>> = Mutex::new(Vec::new());

/// Keeps the covers at `addresses` and no others, and reads those that are
/// new.
pub(super) fn keep(addresses: &[String]) {
    let mut covers = lock(&COVERS);
    covers.retain(|c| addresses.contains(&c.address));
    for address in addresses {
        if covers.iter().any(|c| c.address == *address) {
            continue;
        }
        covers.push(Cover {
            address: address.clone(),
            read: Read::Coming,
            made: Vec::new(),
        });
        let address = address.clone();
        sync::spawn("player cover", "a song's cover", move || {
            let read = match read(&address) {
                Ok(picture) => Read::Ready(Arc::new(picture)),
                Err(e) => {
                    debug!("a cover could not be read: {e}");
                    Read::Missing
                }
            };
            // Gone where the song went meanwhile.
            if let Some(c) = (lock(&COVERS).iter_mut()).find(|c| c.address == address) {
                c.read = read;
            }
            players::tell();
        });
    }
}

/// The picture at `address`, a file's or the web's. No error names the
/// address, as they go to the log.
pub(super) fn read(address: &str) -> Result<Picture, String> {
    let picture = if let Some(path) = uri::file(address) {
        picture::decode(&path)?
    } else if address.starts_with("http://") || address.starts_with("https://") {
        let out = children::output(&mut fetch(address)).map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("curl: {}", out.status));
        }
        picture::decode_bytes(out.stdout)?
    } else {
        return Err("its address is neither a file's nor the web's".into());
    };
    let side = picture.size.0.min(picture.size.1);
    Ok(match side {
        0 => return Err("it is empty".into()),
        1..=LARGEST => picture,
        _ => picture::cover(&picture, (LARGEST, LARGEST)),
    })
}

/// curl's command line that writes what is at `address` to its output:
/// nothing but the web, whatever the address says, and not for long.
/// `--globoff`, as curl takes brackets in an address for a range of
/// addresses otherwise.
pub(super) fn fetch(address: &str) -> Command {
    let mut c = Command::new("curl");
    c.args(["--silent", "--fail", "--globoff", "--proto", "=http,https"])
        .args(["--max-time", "10", "--max-filesize", "8M"])
        .args(["--url", address]);
    c
}

/// Draws the cover at `address` in the square `side` across from `at`, its
/// corners `round`, or a faint tile until it is read. Returns whether it
/// did: without an address or a picture there, the caller has a note.
///
/// `at` is to be on a whole physical pixel, as a bitmap is never
/// resampled, so that what is drawn beside it lines up with it.
pub(super) fn draw(
    scene: &mut Scene,
    pen: &Pen,
    address: Option<&str>,
    at: Point,
    side: f32,
    round: f32,
    opacity: f32,
) -> bool {
    let scale = pen.scale;
    let pixels = |v: f32| (v * scale).round() as usize;
    let mut covers = lock(&COVERS);
    let Some(cover) = address.and_then(|a| covers.iter_mut().find(|c| c.address == a)) else {
        return false;
    };
    match &cover.read {
        Read::Missing => return false,
        Read::Coming => scene.push(RoundedRect {
            p0: at,
            p1: Point::new(at.x + side, at.y + side),
            radii: [round; 4],
            color: pen.theme.on_surface.alpha(0.1 * opacity),
        }),
        Read::Ready(picture) => {
            let size = (pixels(side).max(1), pixels(round));
            let made = cover.made.iter().find(|(s, _)| *s == size);
            let pixmap = made.map(|(_, p)| p.clone()).unwrap_or_else(|| {
                let pixmap = make(picture, size);
                if cover.made.len() >= SIZES {
                    cover.made.remove(0);
                }
                cover.made.push((size, pixmap.clone()));
                pixmap
            });
            scene.push(Bitmap::new(pixmap, at, scale, opacity));
        }
    }
    true
}

/// `picture` cut to a square from its middle, `side` pixels across, its
/// corners rounded `round` pixels.
pub(super) fn make(picture: &Picture, (side, round): (usize, usize)) -> Arc<Pixmap> {
    let mut covered = picture::cover(picture, (side, side));
    picture::round_corners(&mut covered.bytes, (side, side), round as f32);
    Pixmap::new((side, side), covered.bytes)
}
