//! What the tests of several modules share.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use engine::{Output, OutputId};
use jiff::Zoned;
use renderer::{Point, Scene};

use crate::config::Config;
use crate::fonts::{Face, Family, Fonts};
use crate::icons::symbols::Symbols;
use crate::theme::Theme;
use crate::widgets::{Align, Pen};

/// How far past the end of its advance a text's coverage may reach, in
/// logical pixels at a scale of 1: its whole pixels and its last glyph's
/// overhang, which differ with the fonts the machine has.
pub(crate) const OVERHANG: f32 = 2.0;

/// A folder of one test's own under the system's temp dir, so that tests
/// running in parallel never share one, which goes when the test ends,
/// failed too.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tonish-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Waits for `done`, as for what a thread brings, such as a face loaded
/// ahead, for ten seconds at most, and says whether it came.
pub(crate) fn until(mut done: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !done() {
        if std::time::Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    true
}

/// 1920 × 1080 at a scale of 1.
pub(crate) fn output(id: u32, name: &str) -> Output {
    Output {
        id: OutputId(id),
        name: Some(name.into()),
        size: (1920.0, 1080.0),
        scale: 1,
        mode: None,
    }
}

/// The pixel at `(x, y)` of RGBA `bytes`, straight or premultiplied,
/// `width` pixels across.
pub(crate) fn at(bytes: &[u8], width: usize, (x, y): (usize, usize)) -> [u8; 4] {
    let i = (y * width + x) * 4;
    bytes[i..i + 4].try_into().unwrap()
}

/// Whether `a` and `b` are within `by` of each other in every channel.
pub(crate) fn near(a: [u8; 4], b: [u8; 4], by: u8) -> bool {
    a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) <= by)
}

/// `rgba`, `size` large, as a PNG of `color` whose pixels are `channels`
/// bytes each, the first of every pixel's in `rgba`.
pub(crate) fn png_of(
    size: (u32, u32),
    color: png::ColorType,
    channels: usize,
    rgba: &[[u8; 4]],
) -> Vec<u8> {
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

/// A GIF `size` large that shows `frames` in turn, each the whole of it
/// as indices into `palette`, with how long it shows in hundredths of a
/// second; index `clear` is transparent, where it is given.
pub(crate) fn gif_of(
    size: (u16, u16),
    palette: &[[u8; 3]],
    clear: Option<u8>,
    frames: &[(Vec<u8>, u16)],
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = gif::Encoder::new(&mut out, size.0, size.1, &palette.concat()).unwrap();
    for (pixels, delay) in frames {
        let mut frame = gif::Frame::from_indexed_pixels(size.0, size.1, pixels.clone(), clear);
        frame.delay = *delay;
        encoder.write_frame(&frame).unwrap();
    }
    drop(encoder);
    out
}

pub(crate) fn covered(scene: &Scene, x: f32, y: f32) -> bool {
    (scene.shapes.iter()).any(|s| s.distance(Point::new(x, y)) < 0.0)
}

/// How the shapes in `scene` that are melted into an edge melt, as the GPU
/// draws them, without their shadows, which are melted as what casts them
/// is but soft.
pub(crate) fn melted(scene: &Scene) -> Vec<renderer::shapes::Melt> {
    (scene.shapes.iter())
        .filter(|s| s.soft() == 0.0)
        .filter_map(|s| s.sdf()?.melt)
        .collect()
}

/// Whether `px` is a shadow over nothing and nothing else: black, neither
/// clear nor opaque.
pub(crate) fn shaded(px: [u8; 4]) -> bool {
    px[..3] == [0, 0, 0] && px[3] > 0 && px[3] < 255
}

/// What the CPU draws of `scene` at a scale of 1 on the surface `spec`
/// asks for, its band included, as the engine draws it: from the box's
/// corner, the band's width in. Its pixels, and how many there are across.
pub(crate) fn banded(spec: &engine::SurfaceSpec, scene: &Scene) -> (Vec<u8>, usize) {
    let (top, right, bottom, left) = spec.shade;
    let w = (left + spec.size.0 + right) as usize;
    let h = (top + spec.size.1 + bottom) as usize;
    let mut px = vec![0; w * h * 4];
    let origin = (left as i32, top as i32);
    renderer::cpu::draw_at(&mut px, w, h, 1.0, origin, &scene.shapes);
    (px, w)
}

/// The first pixel wholly outside `rect` that the CPU draws anything of
/// `scene` on, in a picture with as much room past `rect`'s far sides as
/// before its near ones.
pub(crate) fn spilled(scene: &Scene, [p0, p1]: [Point; 2]) -> Option<(usize, usize)> {
    let (w, h) = ((p1.x + p0.x).ceil() as usize, (p1.y + p0.y).ceil() as usize);
    let mut px = vec![0; w * h * 4];
    renderer::cpu::draw(&mut px, w, h, 1.0, &scene.shapes);
    let off = |x: usize, y: usize| {
        let (x, y) = (x as f32, y as f32);
        x + 1.0 <= p0.x || x >= p1.x || y + 1.0 <= p0.y || y >= p1.y
    };
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .find(|&(x, y)| off(x, y) && at(&px, w, (x, y)) != [0; 4])
}

/// The readings the widgets show in the tests in place of their readers',
/// whose threads never start there: Hyprland's sample desktop, the sound
/// and the brightness of DP-1, Wi-Fi, BlueZ's sample devices,
/// power-profiles-daemon at balanced, a battery on its own, and a paused
/// song.
pub(crate) fn stand_in_readings() {
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    crate::widgets::sound::stand_in((0.62, false), (0.8, false));
    crate::widgets::brightness::stand_in(&[("DP-1", Some(50))]);
    crate::widgets::network::show_wifi(70);
    crate::widgets::bluetooth::stand_in();
    crate::widgets::powermode::stand_in();
    crate::widgets::battery::stand_in();
    crate::widgets::player::stand_in_paused();
}

thread_local! {
    /// Loaded once a thread, since fontconfig runs as a program of its own.
    static FONTS: RefCell<Fonts> = RefCell::new(Fonts::default());
    /// Once a thread, since the shipped file runs in Luau.
    static SHIPPED: (Symbols, crate::config::Shadow) = {
        let shipped = Config::default();
        (Symbols::from_config(&shipped), shipped.shadow)
    };
}

/// `draw` with a pen in the built-in theme at the time now, in the fonts of
/// the tests on its thread, which a test that chooses a font leaves chosen,
/// and with the shipped badges and shadow.
pub(crate) fn with_pen<R>(draw: impl FnOnce(&mut Pen) -> R) -> R {
    let (shipped, shadow) = SHIPPED.with(Clone::clone);
    FONTS.with_borrow_mut(|fonts| {
        let theme = Theme::builtin();
        let now = Zoned::now();
        draw(&mut Pen {
            fonts,
            theme: &theme,
            scale: 1.0,
            now: &now,
            controls: crate::config::Controls {
                slider: crate::looks::Look::Soft,
                toggle: crate::looks::Look::Soft,
                choice: crate::looks::Look::Soft,
            },
            icons: Symbols {
                set: crate::icons::sets::IconSet::Tonish,
                style: crate::icons::symbols::IconStyle::Line,
                side: crate::fonts::SHIPPED,
                color: "text".into(),
                ..shipped
            },
            shadow,
            place: None,
            pulse: 0.0,
        })
    })
}

/// The pattern of the font `sign` shows in where the settings' font lacks
/// it, `None` where that has it, or no font on the machine does.
pub(crate) fn elsewhere(fonts: &mut Fonts, sign: char) -> Option<String> {
    if fonts.get(Family::Sans)?.has(sign) {
        return None;
    }
    let pattern = crate::fonts::charset(sign);
    let has = fonts.face(Face::Named(&pattern))?.has(sign);
    has.then_some(pattern)
}

/// Where `text` is written in `scene` in `face` at `size`, in whatever
/// colour: the box of each line whose glyphs are the pen's for it, which
/// they are wherever the line stands. None without a font to write in.
pub(crate) fn written_in<'f>(
    scene: &Scene,
    face: impl Into<Face<'f>>,
    text: &str,
    size: f32,
) -> Option<Vec<[Point; 2]>> {
    let mut want = Scene::new();
    with_pen(|pen| {
        let at = Point::new(0.0, 0.0);
        pen.write_in(
            face,
            &mut want,
            text,
            at,
            Align::Start,
            size,
            pen.theme.on_surface,
        );
    });
    let want = want.shapes.first()?.coverage()?;
    let same = |shape: &dyn renderer::Shape| {
        shape
            .coverage()
            .is_some_and(|c| c.size == want.size && c.data == want.data)
    };
    Some(
        scene
            .shapes
            .iter()
            .filter(|s| same(s.as_ref()))
            .map(|s| s.bounds())
            .collect(),
    )
}
