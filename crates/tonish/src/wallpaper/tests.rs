use super::*;
use crate::testing::Folder;

/// A picture `size` large in straight RGBA, `rgba(x, y)` at each pixel.
fn picture(size: (usize, usize), rgba: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
    Picture::from_fn(size, rgba)
}

/// The pixel at `(x, y)` of straight RGBA `bytes`, `width` pixels across.
fn at(bytes: &[u8], width: usize, (x, y): (usize, usize)) -> [u8; 4] {
    let i = (y * width + x) * 4;
    bytes[i..i + 4].try_into().unwrap()
}

/// Whether `a` and `b` are within `by` of each other in every channel.
fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= by)
}

fn key([a, b]: [Point; 2], size: (usize, usize), round: f32) -> Key {
    Key {
        part: [a.x, a.y, b.x, b.y].map(f32::to_bits),
        size,
        round: round.to_bits(),
    }
}

/// What the window wants on a monitor 1920 × 1080 at a scale of 1, with
/// `set` named by `theme.wallpaper`.
fn wanted(monitor: &str, set: Option<PathBuf>) -> Wanted {
    Wanted {
        monitor: Some(monitor.into()),
        screen: (1920.0, 1080.0),
        pixels: (1920, 1080),
        set,
    }
}

const RED: [u8; 4] = [200, 40, 40, 255];
const BLUE: [u8; 4] = [40, 80, 200, 255];

// ── Decoding ────────────────────────────────────────────────────────────────

/// 16 × 8 pixels, the left half red and the right half blue, progressive,
/// as the user's wallpaper is, made by Pillow.
const JPEG: &[u8] = include_bytes!("tiny.jpg");

/// `rgba`, `size` large, as a PNG of `color` whose pixels are `channels`
/// bytes each, the first of every pixel's in `rgba`.
fn png_of(size: (u32, u32), color: png::ColorType, channels: usize, rgba: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size.0, size.1);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    let data: Vec<u8> = (rgba.iter())
        .flat_map(|px| px[..channels].to_vec())
        .collect();
    writer.write_image_data(&data).unwrap();
    drop(writer);
    out
}

/// A progressive JPEG, an RGBA PNG and a grey one each decode to their
/// size and colours, the JPEG's to within its loss; a GIF, a JPEG cut
/// short and a file that isn't there don't.
#[test]
fn a_jpeg_and_a_png_decode_and_anything_else_is_none() {
    let folder = Folder::new("wallpaper-decode");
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

// ── Scaling ─────────────────────────────────────────────────────────────────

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

/// A picture wider than the monitor loses its sides, and one taller its
/// top and bottom, as much of each, and fills the monitor at its size.
#[test]
fn the_kept_copy_covers_the_monitor_cut_from_the_middle() {
    // Red across and green down, each from 0 to 255.
    let shade = |w: usize, h: usize| {
        picture((w, h), move |x, y| {
            [(x * 255 / (w - 1)) as u8, (y * 255 / (h - 1)) as u8, 0, 255]
        })
    };
    let monitor = (160, 90);
    // 400 × 100 at 160 × 90: the middle 178 across, the whole height.
    let kept = cover(&shade(400, 100), monitor);
    assert_eq!((kept.size, kept.channels), (monitor, 4));
    let (first, last) = (
        at(&kept.bytes, 160, (0, 45)),
        at(&kept.bytes, 160, (159, 45)),
    );
    assert!(
        first[0].abs_diff(71) <= 2 && last[0].abs_diff(184) <= 2,
        "{first:?} {last:?}"
    );
    let (top, bottom) = (
        at(&kept.bytes, 160, (80, 0)),
        at(&kept.bytes, 160, (80, 89)),
    );
    assert!(top[1] <= 3 && bottom[1] >= 252, "{top:?} {bottom:?}");
    // 100 × 400: the whole width, the middle 56 down.
    let kept = cover(&shade(100, 400), monitor);
    let (first, last) = (
        at(&kept.bytes, 160, (0, 45)),
        at(&kept.bytes, 160, (159, 45)),
    );
    assert!(first[0] <= 3 && last[0] >= 252, "{first:?} {last:?}");
    let (top, bottom) = (
        at(&kept.bytes, 160, (80, 0)),
        at(&kept.bytes, 160, (80, 89)),
    );
    assert!(
        top[1].abs_diff(110) <= 2 && bottom[1].abs_diff(145) <= 2,
        "{top:?} {bottom:?}"
    );
}

/// From a copy a tenth of a monitor 1920 × 1080, in quarters of four
/// colours: the top right quarter, all of its colour, and the middle, the
/// four meeting in it, each at the size asked; round, its corners clear.
#[test]
fn a_piece_is_the_part_of_the_monitor_asked_for_at_the_size_asked() {
    let quarters = [[RED, BLUE], [[30, 160, 60, 255], [240, 240, 240, 255]]];
    let kept = picture((192, 108), |x, y| {
        quarters[usize::from(y >= 54)][usize::from(x >= 96)]
    });
    let screen = (1920.0, 1080.0);
    let part = [Point::new(960.0, 0.0), Point::new(1920.0, 540.0)];
    let piece = cut(&kept, screen, key(part, (48, 27), 0.0));
    assert_eq!(piece.size(), (48, 27));
    assert!(piece.rgba().chunks(4).all(|px| px == BLUE));
    let part = [Point::new(480.0, 270.0), Point::new(1440.0, 810.0)];
    let piece = cut(&kept, screen, key(part, (20, 20), 6.0));
    assert_eq!(piece.size(), (20, 20));
    let px = |x, y| at(piece.rgba(), 20, (x, y));
    assert_eq!([px(4, 4), px(15, 4)], quarters[0]);
    assert_eq!([px(4, 15), px(15, 15)], quarters[1]);
    assert_eq!(
        [px(0, 0)[3], px(19, 0)[3], px(0, 19)[3], px(19, 19)[3]],
        [0; 4]
    );
    assert_eq!([px(10, 0)[3], px(0, 10)[3]], [255; 2], "its sides");
}

// ── Finding ─────────────────────────────────────────────────────────────────

/// Blank is none, which the programs then answer; `~` is the home folder;
/// a relative path is from the settings file's folder, and an absolute
/// one stays.
#[test]
fn the_set_path_is_read_as_the_shipped_file_s_other_paths() {
    let folder = Path::new("/home/someone/.config/tonish");
    assert_eq!(set_path("", Some(folder)), None);
    assert_eq!(set_path("  ", Some(folder)), None);
    let home = xdg::home().unwrap();
    assert_eq!(
        set_path("~/walls/a.jpg", Some(folder)),
        Some(home.join("walls/a.jpg"))
    );
    assert_eq!(
        set_path("walls/a.jpg", Some(folder)),
        Some(folder.join("walls/a.jpg"))
    );
    assert_eq!(
        set_path("walls/a.jpg", None),
        Some(PathBuf::from("walls/a.jpg"))
    );
    let path = Some(PathBuf::from("/data/walls/a.jpg"));
    assert_eq!(set_path("/data/walls/a.jpg", Some(folder)), path);
}

/// A picture set is what the pictures show, kept at half the monitor's
/// pixels across and down; one that isn't a picture tonish reads is said to
/// be so; without one, the programs are asked, and under test none runs.
#[test]
fn the_set_path_comes_before_any_program_and_a_blank_one_finds_it() {
    let folder = Folder::new("wallpaper-set");
    let path = folder.path().join("wall.png");
    let pixels = [RED, BLUE, RED, BLUE];
    std::fs::write(&path, png_of((2, 2), png::ColorType::Rgba, 4, &pixels)).unwrap();
    let (found, kept) = load(&wanted("DP-1", Some(path.clone())));
    assert_eq!(found, Found::Picture(Source::Set, path));
    assert_eq!(kept.map(|k| k.size), Some((960, 540)));
    let text = folder.path().join("notes.txt");
    std::fs::write(&text, "not a picture").unwrap();
    let (found, kept) = load(&wanted("DP-1", Some(text.clone())));
    assert_eq!(found, Found::Unreadable(Source::Set, text));
    assert!(kept.is_none());
    let (found, kept) = load(&wanted("DP-1", None));
    assert_eq!(found, Found::None);
    assert!(kept.is_none());
}

/// A monitor of an odd number of pixels keeps a copy rounded up, so that
/// the copy still reaches its last row and column.
#[test]
fn the_kept_copy_is_half_the_monitor_rounded_up() {
    assert_eq!(half((3840, 2160)), (1920, 1080));
    assert_eq!(half((1365, 767)), (683, 384));
}

/// No program is looked for, and without a picture pretended, nothing is
/// found and no piece comes.
#[test]
fn under_test_nothing_of_the_machine_is_read() {
    assert_eq!(find::running(Some("DP-1")), None);
    assert_eq!(found(), Found::None);
    let part = [Point::new(0.0, 0.0), Point::new(100.0, 100.0)];
    assert!(matches!(piece(part, (100, 100), 0.0), Piece::None));
}

// ── The thread ──────────────────────────────────────────────────────────────

/// Nothing until a piece or the row asks; then the finding; then the
/// pieces asked for, the first first.
#[test]
fn the_thread_finds_the_wallpaper_once_asked_then_cuts_the_pieces_asked_for() {
    let mut s = State::default();
    s.aim(wanted("DP-1", None));
    assert!(s.next().is_none(), "before an ask");
    s.asked = true;
    assert!(matches!(s.next(), Some(Work::Find(1, w)) if w.monitor.as_deref() == Some("DP-1")));
    s.found = Some(Found::None);
    assert!(s.next().is_none(), "nothing to cut from");
    s.kept = Some(Arc::new(picture((4, 4), |_, _| RED)));
    let part = |x: f32| [Point::new(x, 0.0), Point::new(x + 10.0, 10.0)];
    let (a, b) = (
        key(part(0.0), (10, 10), 0.0),
        key(part(20.0), (10, 10), 0.0),
    );
    s.queue.extend([a, b]);
    assert!(matches!(s.next(), Some(Work::Cut(1, k, ..)) if k == a));
    assert!(matches!(s.next(), Some(Work::Cut(1, k, ..)) if k == b));
    assert!(s.next().is_none());
}

/// What the window wants again changes nothing; another monitor, and the
/// window closing, let go of what was found, the copy, every piece and
/// every piece on its way, and the work done for them.
#[test]
fn forget_drops_the_copy_and_every_piece() {
    let filled = || {
        let mut s = State::default();
        s.aim(wanted("DP-1", None));
        s.asked = true;
        s.found = Some(Found::Picture(Source::Set, "/data/a.jpg".into()));
        s.kept = Some(Arc::new(picture((4, 4), |_, _| RED)));
        let part = [Point::new(0.0, 0.0), Point::new(10.0, 10.0)];
        let k = key(part, (10, 10), 0.0);
        let pixmap = Pixmap::new((1, 1), RED.to_vec());
        s.pieces.insert(k, Cut { pixmap, asked: 1 });
        s.queue.push_back(k);
        s.pending.insert(k);
        s
    };
    let emptied = |s: &State| {
        s.found.is_none()
            && s.kept.is_none()
            && s.pieces.is_empty()
            && s.queue.is_empty()
            && s.pending.is_empty()
            && !s.asked
    };
    let mut s = filled();
    s.aim(wanted("DP-1", None));
    assert!(!emptied(&s) && s.round == 1, "the same");
    s.aim(wanted("DP-3", None));
    assert!(emptied(&s) && s.round == 2, "another monitor");
    let mut s = filled();
    s.forget();
    assert!(emptied(&s) && s.wanted.is_none() && s.round == 2);
    assert!(s.next().is_none(), "the thread waits");
}
