//! Pictures decoded, scaled, rounded and read frame by frame.

use std::path::PathBuf;

use super::*;
use crate::testing::{Folder, at, gif_of, near, png_of};

const RED: [u8; 4] = [200, 40, 40, 255];
const BLUE: [u8; 4] = [40, 80, 200, 255];

/// A picture `size` large in straight RGBA, `rgba(x, y)` at each pixel.
fn picture(size: (usize, usize), rgba: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
    Picture::from_fn(size, rgba)
}

// ── Decoding ─────────────────────────────────────────────────────────────────

/// 16 × 8 pixels, the left half red and the right half blue, progressive,
/// as the user's wallpaper is, made by Pillow.
const JPEG: &[u8] = include_bytes!("tiny.jpg");

/// A progressive JPEG, an RGBA PNG and a grey one each decode to their
/// size and colours, the JPEG's to within its loss; a GIF, a JPEG cut
/// short and a file that isn't there don't.
#[test]
fn a_jpeg_and_a_png_decode_and_anything_else_is_none() {
    let folder = Folder::new("picture-decode");
    let file = |name: &str, bytes: &[u8]| {
        let path = folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let jpeg = decode(&file("wall.jpg", JPEG)).unwrap();
    assert_eq!((jpeg.size, jpeg.channels), ((16, 8), 3));
    let rgb = |x: usize, y: usize| {
        let i = (y * 16 + x) * 3;
        [jpeg.bytes[i], jpeg.bytes[i + 1], jpeg.bytes[i + 2], 255]
    };
    assert!(near(rgb(2, 3), RED, 4), "{:?}", rgb(2, 3));
    assert!(near(rgb(13, 3), BLUE, 4), "{:?}", rgb(13, 3));
    let pixels = [RED, BLUE, [10, 20, 30, 128], [0, 0, 0, 0], RED, BLUE];
    let rgba = png_of((3, 2), png::ColorType::Rgba, 4, &pixels);
    let png = decode(&file("wall.png", &rgba)).unwrap();
    assert_eq!((png.size, png.channels), ((3, 2), 4));
    assert_eq!(png.bytes, pixels.concat());
    let grey = png_of((2, 1), png::ColorType::Grayscale, 1, &[[7; 4], [250; 4]]);
    let grey = decode(&file("grey.png", &grey)).unwrap();
    assert_eq!(
        (grey.size, grey.channels, grey.bytes),
        ((2, 1), 1, vec![7, 250])
    );
    assert!(decode(&file("wall.gif", b"GIF89a\x01\x00\x01\x00")).is_err());
    assert!(decode(&file("cut.jpg", &JPEG[..JPEG.len() / 3])).is_err());
    assert!(decode(&folder.path().join("none.jpg")).is_err());
}

/// As what curl fetches is, which never was in a file.
#[test]
fn bytes_decode_as_their_file_does() {
    let folder = Folder::new("picture-bytes");
    let path = folder.path().join("wall.jpg");
    std::fs::write(&path, JPEG).unwrap();
    let (file, bytes) = (decode(&path).unwrap(), decode_bytes(JPEG.to_vec()).unwrap());
    assert_eq!((file.size, file.bytes), (bytes.size, bytes.bytes));
    assert!(decode_bytes(Vec::new()).is_err());
}

// ── Scaling ──────────────────────────────────────────────────────────────────

/// A flat colour stays that colour at any size; a checkerboard of black
/// and white pixels scaled to a quarter is the grey half way between, and
/// one of red and clear blue pixels is red at half its opacity, the clear
/// ones lending it none of their colour.
#[test]
fn the_box_filter_keeps_a_flat_colour_flat_and_averages_a_checkerboard() {
    let flat = picture((40, 30), |_, _| RED);
    let out = scale(&flat, [0.0, 0.0, 40.0, 30.0], (7, 5));
    assert!(out.chunks(4).all(|px| px == RED), "{out:?}");
    let checks = |a: [u8; 4], b: [u8; 4]| picture((32, 32), move |x, y| [a, b][(x + y) % 2]);
    let out = scale(
        &checks([0, 0, 0, 255], [255; 4]),
        [0.0, 0.0, 32.0, 32.0],
        (8, 8),
    );
    assert!(
        out.chunks(4)
            .all(|px| near(px.try_into().unwrap(), [128, 128, 128, 255], 1)),
        "{out:?}"
    );
    let out = scale(
        &checks(RED, [40, 80, 200, 0]),
        [0.0, 0.0, 32.0, 32.0],
        (8, 8),
    );
    assert!(
        out.chunks(4)
            .all(|px| near(px.try_into().unwrap(), [200, 40, 40, 128], 1)),
        "{out:?}"
    );
    // Past the picture's right side, nothing.
    let out = scale(&flat, [20.0, 0.0, 60.0, 30.0], (4, 1));
    assert_eq!(at(&out, 4, (0, 0)), RED);
    assert_eq!(at(&out, 4, (3, 0))[3], 0);
}

// ── GIFs ─────────────────────────────────────────────────────────────────────

/// Red, blue, and a clear index.
const PALETTE: [[u8; 3]; 3] = [[200, 40, 40], [40, 80, 200], [0, 0, 0]];

/// Two frames 2 × 1: red then blue, and blue then clear, which leaves
/// the first frame's blue showing through.
fn two_frames(folder: &Folder) -> PathBuf {
    let path = folder.path().join("two.gif");
    let frames = [(vec![0, 1], 10), (vec![1, 2], 25)];
    std::fs::write(&path, gif_of((2, 1), &PALETTE, Some(2), &frames)).unwrap();
    path
}

/// Each frame whole, over what the one before it left, with its delay;
/// and none after the first where no more are wanted.
#[test]
fn a_gif_is_read_frame_by_frame_as_it_shows() {
    let folder = Folder::new("picture-gif");
    let path = two_frames(&folder);
    assert!(is_gif(&path));
    let mut shown = Vec::new();
    gif(&path, |p, delay| {
        assert_eq!((p.size, p.channels), ((2, 1), 4));
        shown.push((p.bytes, delay));
        true
    })
    .unwrap();
    let want = [([RED, BLUE].concat(), 10), ([BLUE, BLUE].concat(), 25)];
    assert_eq!(shown, want);
    let mut seen = 0;
    gif(&path, |_, _| {
        seen += 1;
        false
    })
    .unwrap();
    assert_eq!(seen, 1);
}

#[test]
fn a_gif_s_first_frame_is_its_thumbnail() {
    let folder = Folder::new("picture-first");
    let path = two_frames(&folder);
    let first = first_frame(&path).unwrap();
    assert_eq!((first.size, first.bytes), ((2, 1), [RED, BLUE].concat()));
    let png = folder.path().join("still.png");
    std::fs::write(&png, png_of((1, 1), png::ColorType::Rgba, 4, &[BLUE])).unwrap();
    assert!(!is_gif(&png));
    assert_eq!(first_frame(&png).unwrap().bytes, BLUE);
    let broken = folder.path().join("broken.gif");
    std::fs::write(&broken, b"GIF89a").unwrap();
    assert!(is_gif(&broken));
    assert!(first_frame(&broken).is_err());
}

/// Before its canvas is made, which at the largest size a GIF's header
/// can say would take 17 GB: one pixel in a GIF that says it is that
/// large.
#[test]
fn a_gif_too_large_to_read_says_so() {
    let folder = Folder::new("picture-huge");
    let path = folder.path().join("huge.gif");
    let mut bytes = Vec::new();
    let mut encoder = gif::Encoder::new(&mut bytes, 65535, 65535, &PALETTE.concat()).unwrap();
    let pixel = gif::Frame::from_indexed_pixels(1, 1, vec![0], None);
    encoder.write_frame(&pixel).unwrap();
    drop(encoder);
    std::fs::write(&path, bytes).unwrap();
    let read = gif(&path, |_, _| true);
    assert_eq!(
        read,
        Err("the GIF is 65535 × 65535, too large to read".into())
    );
}

// ── Corners ──────────────────────────────────────────────────────────────────

/// Clear outside the round, whole inside it and along the sides, and
/// partly at the round's edge.
#[test]
fn round_corners_clear_what_lies_outside_them() {
    let (w, h) = (20, 10);
    let mut rgba = picture((w, h), |_, _| RED).bytes;
    round_corners(&mut rgba, (w, h), 4.0);
    let alpha = |x, y| at(&rgba, w, (x, y))[3];
    assert_eq!(
        [alpha(0, 0), alpha(19, 0), alpha(0, 9), alpha(19, 9)],
        [0; 4]
    );
    assert_eq!([alpha(10, 0), alpha(0, 5), alpha(10, 5)], [255; 3]);
    assert!((1..255).contains(&alpha(1, 1)), "{}", alpha(1, 1));
}
