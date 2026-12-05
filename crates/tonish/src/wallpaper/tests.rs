use super::*;
use crate::testing::{Folder, at, png_of};

/// A picture `size` large in straight RGBA, `rgba(x, y)` at each pixel.
fn picture(size: (usize, usize), rgba: impl Fn(usize, usize) -> [u8; 4]) -> Picture {
    Picture::from_fn(size, rgba)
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

// ── Covering ─────────────────────────────────────────────────────────────────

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

// ── Finding ──────────────────────────────────────────────────────────────────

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

// ── The thread ───────────────────────────────────────────────────────────────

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
