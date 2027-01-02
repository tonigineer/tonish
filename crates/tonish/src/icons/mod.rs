//! Apps' icons, as their desktop files name them, found in the icon theme
//! as the freedesktop spec has it: the desktop's theme, the themes it
//! inherits from, hicolor, then the pixmaps, by the folders each theme's
//! index lists. An SVG is drawn with resvg, a PNG scaled, each at the size
//! in physical pixels it shows at, and kept, so that an icon is drawn once
//! however often the launcher's list is.
//!
//! Looking an icon up and drawing it take milliseconds each, so a thread of
//! their own does both, and a list of new icons never holds back a frame.
//! An icon asked for is on its way until the thread has drawn it; the
//! thread then nudges the shell's loop, which draws the list again once
//! [`arrived`] says so, rather than waking on a timer while it waits.
//!
//! The theme is the one the desktop had when the first icon was asked for:
//! a theme changed while tonish runs shows after a restart.
//!
//! The icons tonish draws itself are in [`symbols`], the apps' logos among
//! them in [`logos`], the sets others drew of them in [`sets`], and what a
//! badge on an icon's corner holds in `badge`. They share the SVG drawing
//! here with the apps' icons, so that resvg is set up in one place.

pub(crate) mod badge;
pub mod logos;
pub mod pixels;
pub mod sets;
pub mod symbols;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::sync::{self, lock};
use crate::{desktop, xdg};
use renderer::{Pixmap, Rgba};
use resvg::{tiny_skia, usvg};
use tracing::debug;

/// What there is of an icon now.
pub enum Icon {
    Ready(Arc<Pixmap>),
    /// Asked for, and being drawn.
    Coming,
    /// No theme has it, or it cannot be read.
    Missing,
}

/// The most icons kept drawn, the least recently asked for going first: a
/// few KB each at a row's size, and a desktop has a couple of hundred apps,
/// most of which no one looks for.
const KEPT: usize = 128;

/// How long the thread goes on drawing before it nudges the shell to show
/// what it has, so that a long list fills in as it goes rather than at its
/// end, without a frame for every icon.
const SHOW_EVERY: Duration = Duration::from_millis(50);

/// An icon drawn at one size. One icon may be kept at several, as the OS
/// widget's logo is, on the bar and on its panel's heading, which would
/// otherwise draw it again for each in turn.
struct Drawn {
    /// `None` for one no theme has.
    pixmap: Option<Arc<Pixmap>>,
    asked: u64,
}

#[derive(Default)]
struct Icons {
    drawn: HashMap<(String, u32), Drawn>,
    /// Counts the asks, to tell which icon was asked for least recently.
    asks: u64,
    /// The icons asked for and not drawn yet, the first first, and those
    /// of them on the way, which a second ask doesn't queue again.
    queue: VecDeque<(String, u32)>,
    pending: HashSet<(String, u32)>,
    /// An icon was drawn since [`arrived`] last asked.
    arrived: bool,
}

static ICONS: LazyLock<Mutex<Icons>> = LazyLock::new(Mutex::default);
static WAITING: Condvar = Condvar::new();

fn icons() -> MutexGuard<'static, Icons> {
    lock(&ICONS)
}

/// Icon `name`, as a desktop file's `Icon=` names it, `px` physical pixels
/// square: drawn, on its way, or missing from every theme.
pub fn icon(name: &str, px: u32) -> Icon {
    // The tests read no icon theme of the machine's, as they follow no
    // Hyprland of its: an icon drawn on the thread arrived between two
    // draws a test compared, sooner or later as the machine was loaded,
    // and the themes differ from one machine to the next.
    if name.is_empty() || px == 0 || cfg!(test) {
        return Icon::Missing;
    }
    let mut icons = icons();
    icons.asks += 1;
    let asks = icons.asks;
    let key = (name.to_owned(), px);
    if let Some(d) = icons.drawn.get_mut(&key) {
        d.asked = asks;
        return d.pixmap.clone().map_or(Icon::Missing, Icon::Ready);
    }
    if icons.pending.insert(key.clone()) {
        icons.queue.push_back(key);
        WAITING.notify_one();
        start();
    }
    Icon::Coming
}

/// Whether an icon was drawn since the last ask, which a list showing it
/// is drawn again for.
pub fn arrived() -> bool {
    std::mem::take(&mut icons().arrived)
}

/// As the icons' thread tells of an icon it has drawn, which it never does
/// in the tests, where every icon is missing.
#[cfg(test)]
pub(crate) fn arrive() {
    icons().arrived = true;
}

/// The thread that looks the icons up and draws them, started at the
/// first ask, which then waits for the next.
fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| sync::spawn("icons", "apps' icons", draw_all));
}

fn draw_all() {
    let dirs = search_path(&bases(), theme());
    debug!(theme = %theme(), folders = dirs.len(), "icon theme read");
    // Only this thread looks icons up, so what it found needs no lock.
    let mut found: HashMap<String, Option<PathBuf>> = HashMap::new();
    let mut shown = Instant::now();
    loop {
        let (name, px) = {
            let mut icons = icons();
            loop {
                if let Some(key) = icons.queue.pop_front() {
                    break key;
                }
                icons = sync::wait(&WAITING, icons, None);
            }
        };
        let path = (found.entry(name.clone()))
            .or_insert_with(|| {
                let path = find(&dirs, &name);
                debug!(icon = %name, found = ?path, "icon looked up");
                path
            })
            .clone();
        let pixmap = path.and_then(|p| draw(&p, px));
        let mut icons = icons();
        icons.pending.remove(&(name.clone(), px));
        icons.asks += 1;
        let asked = icons.asks;
        icons.drawn.insert((name, px), Drawn { pixmap, asked });
        if icons.drawn.len() > KEPT {
            let oldest = (icons.drawn.iter())
                .min_by_key(|(_, d)| d.asked)
                .map(|(n, _)| n.clone());
            if let Some(n) = oldest {
                icons.drawn.remove(&n);
            }
        }
        icons.arrived = true;
        let done = icons.queue.is_empty();
        drop(icons);
        if done || shown.elapsed() >= SHOW_EVERY {
            shown = Instant::now();
            engine::nudge();
        }
    }
}

/// Where themes are, the user's first: the data folders' and the old
/// `~/.icons`, which the spec still looks in, after the user's own.
fn bases() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = xdg::data_folders()
        .iter()
        .map(|d| d.join("icons"))
        .collect();
    if let Some(home) = xdg::home() {
        out.insert(1.min(out.len()), home.join(".icons"));
    }
    out
}

/// The desktop's icon theme, as GTK's settings name it.
fn theme() -> &'static str {
    static THEME: OnceLock<String> = OnceLock::new();
    THEME.get_or_init(|| desktop::interface("icon-theme").unwrap_or_else(|| "hicolor".into()))
}

/// The folders a theme's index lists, the scalable ones first, then those
/// of the largest icons, and the themes it inherits from.
fn parse_index(text: &str) -> (Vec<String>, Vec<String>) {
    let mut section = "";
    let mut dirs: Vec<String> = Vec::new();
    let mut inherits = Vec::new();
    let mut sizes: HashMap<&str, u32> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = s;
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let list = || v.split(',').map(str::trim).filter(|d| !d.is_empty());
        match (section, k.trim()) {
            ("Icon Theme", "Directories" | "ScaledDirectories") => {
                dirs.extend(list().map(str::to_owned));
            }
            ("Icon Theme", "Inherits") => inherits = list().map(str::to_owned).collect(),
            (dir, "Type") if v.trim() == "Scalable" => {
                sizes.insert(dir, u32::MAX);
            }
            (dir, "Size") => {
                if let Ok(n) = v.trim().parse() {
                    sizes.entry(dir).or_insert(n);
                }
            }
            _ => {}
        }
    }
    // Some themes leave Type out of their scalable folders.
    let size = |d: &String| match sizes.get(d.as_str()) {
        _ if d.contains("scalable") => u32::MAX,
        Some(&n) => n,
        None => 0,
    };
    let mut seen = HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs.sort_by_key(|d| std::cmp::Reverse(size(d)));
    (dirs, inherits)
}

/// The folders an icon is looked for in, in the spec's order: `theme`'s,
/// under every base that has it, then those of the themes it inherits
/// from, then hicolor's. Only folders that are there, since looking in
/// each costs a stat for every icon.
fn search_path(bases: &[PathBuf], theme: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut themes = vec![theme.to_owned()];
    let mut i = 0;
    while i < themes.len() {
        let roots: Vec<PathBuf> = (bases.iter())
            .map(|b| b.join(&themes[i]))
            .filter(|r| r.is_dir())
            .collect();
        let index = roots
            .iter()
            .find_map(|r| std::fs::read_to_string(r.join("index.theme")).ok());
        if let Some(text) = index {
            let (dirs, inherits) = parse_index(&text);
            for d in &dirs {
                out.extend(roots.iter().map(|r| r.join(d)).filter(|p| p.is_dir()));
            }
            for t in inherits {
                if !themes.contains(&t) {
                    themes.push(t);
                }
            }
        }
        i += 1;
        if i == themes.len() && !themes.iter().any(|t| t == "hicolor") {
            themes.push("hicolor".into());
        }
    }
    out
}

/// Icon `name`: a path as it is, or in `dirs`, an SVG before a PNG in
/// each, then in the pixmaps.
fn find(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    if Path::new(name).is_absolute() {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    let pixmaps = PathBuf::from("/usr/share/pixmaps");
    (dirs.iter().chain([&pixmaps]))
        .flat_map(|d| ["svg", "png"].map(|ext| d.join(format!("{name}.{ext}"))))
        .find(|p| p.is_file())
}

fn draw(path: &Path, px: u32) -> Option<Arc<Pixmap>> {
    let data = std::fs::read(path).ok()?;
    let rgba = match path.extension().and_then(|e| e.to_str()) {
        Some("svg" | "svgz") => svg(&data, px),
        Some("png") => png(&data, px),
        _ => None,
    };
    if rgba.is_none() {
        debug!(file = %path.display(), "icon cannot be drawn");
    }
    let side = px as usize;
    Some(Pixmap::new((side, side), rgba?))
}

/// An SVG drawn `px` square, its longer side across it, centred.
pub(crate) fn svg(data: &[u8], px: u32) -> Option<Vec<u8>> {
    svg_within(data, px, px as f32)
}

/// An SVG drawn `px` square, its longer side `long` pixels across the
/// square's middle.
pub(crate) fn svg_within(data: &[u8], px: u32, long: f32) -> Option<Vec<u8>> {
    // tiny-skia's pixels are premultiplied; a pixmap's are straight.
    Some(
        (rendered(data, (px, px), long, false)?.pixels().iter())
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect(),
    )
}

/// An SVG drawn as [`svg_within`] draws it, each pixel's alpha alone, for
/// one drawn in a single colour that is laid on later. `crisp` leaves its
/// edges unsmoothed, unless it says otherwise itself.
pub(crate) fn mask(data: &[u8], px: u32, long: f32, crisp: bool) -> Option<Vec<u8>> {
    Some(
        (rendered(data, (px, px), long, crisp)?.pixels().iter())
            .map(|p| p.alpha())
            .collect(),
    )
}

/// `mask`, `size` pixels across and down, laid on in `color`: each pixel
/// in it, at the mask's share of its alpha.
pub(crate) fn colour(mask: &[u8], size: (usize, usize), color: Rgba) -> Arc<Pixmap> {
    let mut rgba = vec![0; mask.len() * 4];
    for (p, &a) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(mask) {
        let a = (u16::from(a) * u16::from(color.a) / 255) as u8;
        *p = [color.r, color.g, color.b, a];
    }
    Pixmap::new(size, rgba)
}

fn rendered(data: &[u8], (w, h): (u32, u32), long: f32, crisp: bool) -> Option<tiny_skia::Pixmap> {
    let options = usvg::Options {
        shape_rendering: if crisp {
            usvg::ShapeRendering::CrispEdges
        } else {
            usvg::ShapeRendering::default()
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_data(&without_auto_size(data), &options).ok()?;
    let size = tree.size();
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    let k = long / size.width().max(size.height());
    let (dx, dy) = (
        (w as f32 - size.width() * k) / 2.0,
        (h as f32 - size.height() * k) / 2.0,
    );
    let transform = tiny_skia::Transform::from_scale(k, k).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// `data` without a width or a height of `auto` on its outermost element,
/// as Proton's flags have them. SVG 2 allows `auto` there, where it means
/// what leaving the attribute out means. usvg keeps to SVG 1.1: it reads a
/// value it can't parse as left out too, but warns of it in the log first,
/// a few times for each flag drawn. They go here, where every SVG tonish
/// draws passes, rather than through a filter on the log, which would hide
/// usvg's other warnings too, and which a `TONISH_LOG` would replace.
fn without_auto_size(data: &[u8]) -> Cow<'_, [u8]> {
    let Some(start) = data.windows(4).position(|w| w == b"<svg") else {
        return Cow::Borrowed(data);
    };
    let Some(end) = data[start..].iter().position(|&b| b == b'>') else {
        return Cow::Borrowed(data);
    };
    let Ok(tag) = std::str::from_utf8(&data[start..start + end]) else {
        return Cow::Borrowed(data);
    };
    let bare = tag
        .replace(" width=\"auto\"", "")
        .replace(" height=\"auto\"", "");
    if bare.len() == tag.len() {
        return Cow::Borrowed(data);
    }
    Cow::Owned([&data[..start], bare.as_bytes(), &data[start + end..]].concat())
}

/// A PNG scaled to `px` square, its longer side across it, centred, each
/// pixel the average of those it covers, which keeps a large icon's detail
/// where picking one of them would lose it.
fn png(data: &[u8], px: u32) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        // EXPAND makes indexed colours RGB or RGBA.
        png::ColorType::Indexed => return None,
    };
    let at = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w + x) * channels;
        let b = &buf[i..i + channels];
        let [r, g, bl, a] = match channels {
            4 => [b[0], b[1], b[2], b[3]],
            3 => [b[0], b[1], b[2], 255],
            2 => [b[0], b[0], b[0], b[1]],
            _ => [b[0], b[0], b[0], 255],
        };
        // Premultiplied, so that clear pixels lend the average no colour.
        let a = a as f32 / 255.0;
        [r as f32 * a, g as f32 * a, bl as f32 * a, a]
    };
    let n = px as usize;
    let long = w.max(h);
    let side = long as f32 / n as f32;
    let (ox, oy) = ((long - w) as f32 / 2.0, (long - h) as f32 / 2.0);
    let steps = side.ceil().max(1.0) as usize;
    let count = (steps * steps) as f32;
    let mut out = vec![0u8; n * n * 4];
    for ty in 0..n {
        for tx in 0..n {
            let (x0, y0) = (tx as f32 * side - ox, ty as f32 * side - oy);
            let mut sum = [0.0f32; 4];
            for sy in 0..steps {
                for sx in 0..steps {
                    let x = (x0 + (sx as f32 + 0.5) * side / steps as f32).floor();
                    let y = (y0 + (sy as f32 + 0.5) * side / steps as f32).floor();
                    if x < 0.0 || y < 0.0 || x as usize >= w || y as usize >= h {
                        continue;
                    }
                    for (s, v) in sum.iter_mut().zip(at(x as usize, y as usize)) {
                        *s += v;
                    }
                }
            }
            let a = sum[3] / count;
            if a > 0.0 {
                let i = (ty * n + tx) * 4;
                for (o, s) in out[i..i + 3].iter_mut().zip(sum) {
                    *o = (s / count / a).round().clamp(0.0, 255.0) as u8;
                }
                out[i + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::Folder;

    /// As some themes ship theirs, such as Win11's for GNOME's Disks: an SVG
    /// that is nothing but a picture.
    #[test]
    fn an_svg_icon_shows_the_picture_embedded_in_it() {
        // Four pixels of one colour, as a PNG.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEElEQVR42mM4ocEFRAwQCgAeXgPp/0XpfQAAAABJRU5ErkJggg==";
        let icon = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><image width="8" height="8" href="data:image/png;base64,{png}"/></svg>"#
        );
        let drawn = svg(icon.as_bytes(), 8).unwrap();
        let middle = (4 * 8 + 4) * 4;
        assert_eq!(drawn[middle..middle + 4], [200, 40, 10, 255]);
    }

    #[test]
    fn an_index_lists_the_scalable_folders_first_then_the_largest() {
        let index = "\
[Icon Theme]
Name=Mine
Inherits=Base
Directories=16x16/apps,48x48/apps,scalable/apps,odd,16x16/apps

[16x16/apps]
Size=16

[48x48/apps]
Size=48

[scalable/apps]
Size=48

[odd]
Size=32
Type=Scalable
";
        let (dirs, inherits) = parse_index(index);
        assert_eq!(dirs, ["scalable/apps", "odd", "48x48/apps", "16x16/apps"]);
        assert_eq!(inherits, ["Base"]);
    }

    fn theme_at(base: &Path, name: &str, index: &str, icons: &[&str]) {
        fs::create_dir_all(base.join(name)).unwrap();
        fs::write(base.join(name).join("index.theme"), index).unwrap();
        for icon in icons {
            let path = base.join(name).join(icon);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
    }

    #[test]
    fn an_icon_is_looked_for_in_the_theme_then_what_it_inherits_then_hicolor() {
        let folder = Folder::new("icon-themes");
        let base = folder.path();
        let mine = "[Icon Theme]\nInherits=Base\nDirectories=48/apps\n[48/apps]\nSize=48\n";
        theme_at(base, "Mine", mine, &["48/apps/editor.png"]);
        let parent = "[Icon Theme]\nDirectories=apps\n[apps]\nSize=32\n";
        theme_at(base, "Base", parent, &["apps/editor.svg", "apps/files.svg"]);
        let hicolor = "[Icon Theme]\nDirectories=apps,empty\n[apps]\nSize=16\n";
        theme_at(base, "hicolor", hicolor, &["apps/terminal.png"]);
        let dirs = search_path(&[base.to_owned()], "Mine");
        // A folder the index lists that isn't there is left out.
        let expected = ["Mine/48/apps", "Base/apps", "hicolor/apps"].map(|d| base.join(d));
        assert_eq!(dirs, expected);
        let found = |name| find(&dirs, name);
        assert_eq!(found("editor"), Some(base.join("Mine/48/apps/editor.png")));
        assert_eq!(found("files"), Some(base.join("Base/apps/files.svg")));
        assert_eq!(
            found("terminal"),
            Some(base.join("hicolor/apps/terminal.png"))
        );
        assert_eq!(found("no-such-app-anywhere"), None);
    }

    #[test]
    fn a_theme_that_inherits_from_itself_is_read_once() {
        let folder = Folder::new("icon-loop");
        let base = folder.path();
        let index = "[Icon Theme]\nInherits=Loop,hicolor\nDirectories=apps\n[apps]\nSize=16\n";
        theme_at(base, "Loop", index, &["apps/a.png"]);
        let dirs = search_path(&[base.to_owned()], "Loop");
        assert_eq!(dirs, [base.join("Loop/apps")]);
    }

    #[test]
    fn an_svg_is_drawn_square_with_its_longer_side_across() {
        // Twice as wide as tall, so it fills the middle half of the rows.
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10">
            <rect width="20" height="10" fill="#ff0000"/></svg>"##;
        let rgba = super::svg(svg, 8).unwrap();
        assert_eq!(rgba.len(), 8 * 8 * 4);
        let px = |x: usize, y: usize| rgba[(y * 8 + x) * 4..][..4].to_vec();
        assert_eq!(px(0, 0), [0, 0, 0, 0]);
        assert_eq!(px(0, 2), [255, 0, 0, 255]);
        assert_eq!(px(7, 5), [255, 0, 0, 255]);
        assert_eq!(px(7, 6), [0, 0, 0, 0]);
    }

    /// As Proton's flags have it: SVG 2's `auto` on the outermost element,
    /// which usvg warns of, and an inner element's, which is left to it.
    #[test]
    fn an_svg_s_auto_size_is_dropped_from_its_outermost_element_alone() {
        let flag = br##"<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" width="auto" height="auto" viewBox="0 0 24 16">
<svg width="auto" viewBox="0 0 24 16"><rect width="24" height="16" fill="#dd0000"/></svg>
</svg>"##;
        let bare = br##"<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 16">
<svg width="auto" viewBox="0 0 24 16"><rect width="24" height="16" fill="#dd0000"/></svg>
</svg>"##;
        assert_eq!(*without_auto_size(flag), bare[..]);
        assert!(matches!(without_auto_size(bare), Cow::Borrowed(_)));
        let drawn = super::svg(flag, 24).unwrap();
        assert_eq!(drawn, super::svg(bare, 24).unwrap());
        assert_eq!(drawn[(12 * 24 + 12) * 4..][..4], [221, 0, 0, 255]);
    }

    fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(rgba).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn a_png_is_scaled_to_the_average_of_what_each_pixel_covers() {
        // Clear pixels lend the average no colour, only less alpha.
        let (white, clear) = ([255u8; 4], [0u8; 4]);
        let data = encode(2, 2, &[white, clear, white, clear].concat());
        assert_eq!(png(&data, 1).unwrap(), [255, 255, 255, 128]);
    }

    #[test]
    fn a_png_taller_than_wide_is_centred() {
        let data = encode(2, 4, &[[0, 0, 255, 255]; 8].concat());
        let rgba = png(&data, 2).unwrap();
        // Each column of the two covers half a column of the picture.
        assert_eq!(rgba, [[0, 0, 255, 128]; 4].concat());
    }

    #[test]
    fn what_is_not_a_picture_is_missing() {
        let folder = Folder::new("icon-broken");
        let path = folder.path().join("broken.svg");
        fs::write(&path, "not an svg").unwrap();
        assert!(draw(&path, 16).is_none());
        assert!(draw(&folder.path().join("none.png"), 16).is_none());
    }
}
