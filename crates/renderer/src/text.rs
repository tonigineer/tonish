//! Text on one line, without shaping: each character is its font's glyph
//! for it, set at its advance. That is right for the Latin figures and
//! labels a panel shows, not for scripts that join or reorder their letters.

use std::collections::HashMap;

use ab_glyph::{Font as _, FontVec, OutlinedGlyph, PxScaleFont, ScaleFont as _, VariableFont as _};

use crate::scene::{Point, Rgba};
use crate::shapes::Text;

/// # Examples
///
/// Sizes are logical pixels to the em, so that a width measured at one
/// places the text at any scale, here flush with the right edge at 40:
///
/// ```
/// use renderer::{Font, Point, Rgba, Shape};
///
/// let sans = std::process::Command::new("fc-match")
///     .args(["-f", "%{file}", "sans"])
///     .output()
///     .unwrap();
/// let file = String::from_utf8(sans.stdout).unwrap();
/// let mut font = Font::from_bytes(std::fs::read(file).unwrap(), 0, 0).unwrap();
/// let width = font.width("12:45", 13.0);
/// let color = Rgba::from_hex(0xcdd6f4, 1.0);
/// let text = font.text("12:45", Point::new(40.0 - width, 4.0), 13.0, 2.0, color);
/// let [_, end] = text.bounds();
/// assert!((end.x - 40.0).abs() <= 1.0);
/// ```
pub struct Font {
    /// Holds the file's bytes and reads a glyph's outline from them only
    /// when the glyph is drawn, so that a face costs its file's size and
    /// loads in about a millisecond on an i9-13900K. The bytes are read
    /// rather than mapped: a map would need `unsafe`, and a face that
    /// refers into the map it lives beside, to save no more than the file's
    /// size.
    font: FontVec,
    /// Rasterised once per character and pixel size, because text that is
    /// drawn again, such as figures that change every second, is mostly the
    /// same characters, and a glyph takes about 2 µs to rasterise from its
    /// outline on an i9-13900K.
    glyphs: HashMap<(char, u32), Glyph>,
}

/// A glyph's coverage, on whole physical pixels.
#[derive(Default)]
struct Glyph {
    /// The left edge of its box, from the pen.
    left: i32,
    /// The top of its box, from the baseline, y down: negative above it.
    top: i32,
    width: usize,
    height: usize,
    coverage: Vec<u8>,
}

impl Font {
    /// `bytes` is a TrueType or OpenType font, or a collection of them, in
    /// which the face is the `face`th: 0 in a file of one face. `instance`
    /// is the named instance of a variable font to draw, counted from 1 in
    /// the order its `fvar` table lists them, and 0 its default, which a
    /// font draws for an instance it lacks too. It fails for a face past
    /// the file's last, or one it can't read.
    pub fn from_bytes(bytes: Vec<u8>, face: u32, instance: u32) -> Result<Self, String> {
        let axes = named_instance(&bytes, face, instance);
        let mut font = FontVec::try_from_vec_and_index(bytes, face)
            .map_err(|_| format!("no face {face} that can be read"))?;
        for (tag, value) in axes {
            font.set_variation(&tag, value);
        }
        // `sized` divides by the line's height, which would make every size
        // and outline not a number.
        if font.height_unscaled() <= 0.0 {
            return Err("the face's lines have no height".into());
        }
        Ok(Self {
            font,
            glyphs: HashMap::new(),
        })
    }

    /// The height of a line of `size`, in logical pixels.
    pub fn line_height(&self, size: f32) -> f32 {
        let font = sized(&self.font, size);
        font.height() + font.line_gap()
    }

    /// Whether it has a glyph for `ch`. For a sign it lacks, it draws its
    /// `.notdef` glyph, a box in most fonts, and nothing in some, such as
    /// Nimbus Sans.
    pub fn has(&self, ch: char) -> bool {
        self.font.glyph_id(ch).0 != 0
    }

    /// How wide `text` is at `size`, in logical pixels: the advances of its
    /// glyphs, as [`Font::text`] sets them.
    pub fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|ch| self.advance(ch, size)).sum()
    }

    /// How high [`Font::text`] makes a line of `size`, from the top of its
    /// tallest letters to the bottom of its lowest, in logical pixels, which
    /// centres a line in a box.
    pub fn height(&self, size: f32) -> f32 {
        sized(&self.font, size).height()
    }

    /// How far below the middle of the line that [`Font::height`] centres
    /// the middle of its capitals is, in logical pixels: above it, below 0,
    /// as the descenders below the capitals take more room than the accents
    /// above them. A mark set beside a line, such as an icon before a label,
    /// lines up with the label there.
    pub fn capitals(&self, size: f32) -> f32 {
        let font = sized(&self.font, size);
        let top = outlined(&self.font, 'H', size).map_or(0.0, |h| -h.px_bounds().min.y);
        (font.ascent() - top / 2.0) - font.height() / 2.0
    }

    /// How far under the top of a line that [`Font::text`] sets at `size`
    /// and `scale` its baseline is, in logical pixels: on the whole
    /// physical pixel it is rasterised on, so that text of two sizes set
    /// apart by the difference stands on one baseline exactly.
    pub fn ascent(&self, size: f32, scale: f32) -> f32 {
        sized(&self.font, size * scale).ascent().round() / scale
    }

    /// `text` with its top-left corner at `at`, `size` logical pixels to the
    /// em, rasterised at `scale` and on whole physical pixels, so that it is
    /// as sharp as the font makes it.
    pub fn text(&mut self, text: &str, at: Point, size: f32, scale: f32, color: Rgba) -> Text {
        let px = size * scale;
        let font = sized(&self.font, px);
        let ascent = font.ascent().round() as i32;
        let height = font.height().ceil() as i32;
        let mut placed = Vec::new();
        let mut pen = 0.0f32;
        for ch in text.chars() {
            let advance = self.advance(ch, px);
            let glyph = self.glyph(ch, px);
            placed.push((ch, pen.round() as i32 + glyph.left, ascent + glyph.top));
            pen += advance;
        }
        let width = (pen.ceil() as i32).max(1) as usize;
        let height = height.max(1) as usize;
        let mut coverage = vec![0u8; width * height];
        for (ch, x0, y0) in placed {
            let glyph = self.glyph(ch, px);
            for gy in 0..glyph.height {
                for gx in 0..glyph.width {
                    let (x, y) = (x0 + gx as i32, y0 + gy as i32);
                    if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                        continue;
                    }
                    let c = &mut coverage[y as usize * width + x as usize];
                    // The larger, where two glyphs overlap, as with a
                    // letter's tail under the next one.
                    *c = (*c).max(glyph.coverage[gy * glyph.width + gx]);
                }
            }
        }
        Text {
            origin: ((at.x * scale).round() as i32, (at.y * scale).round() as i32),
            size: (width, height),
            coverage,
            scale,
            color,
        }
    }

    /// How far `ch` moves the pen at `px` to the em.
    fn advance(&self, ch: char, px: f32) -> f32 {
        let font = sized(&self.font, px);
        font.h_advance(font.glyph_id(ch))
    }

    fn glyph(&mut self, ch: char, px: f32) -> &Glyph {
        let font = &self.font;
        self.glyphs
            .entry((ch, px.to_bits()))
            .or_insert_with(|| rasterise(font, ch, px))
    }
}

/// `font` at `px` pixels to the em, which every size in tonish is. ab_glyph
/// scales by the height of a line instead, from its ascent to its descent:
/// handed tonish's sizes, it would set text smaller by that height over the
/// em, 13% in Monaspace Krypton and 20% in Iosevka, and not at all in Nimbus
/// Sans, where the mistake wouldn't show.
fn sized(font: &FontVec, px: f32) -> PxScaleFont<&FontVec> {
    let em = font
        .units_per_em()
        .expect("ab_glyph reads the units per em of every face it opens");
    font.as_scaled(px * font.height_unscaled() / em)
}

/// The outline of `font`'s glyph for `ch` at `px` to the em, with the pen
/// at the origin, `None` for a glyph without one, such as the space or a
/// glyph that is only a bitmap.
fn outlined(font: &FontVec, ch: char, px: f32) -> Option<OutlinedGlyph> {
    let glyph = font.glyph_id(ch).with_scale(sized(font, px).scale);
    font.outline_glyph(glyph)
}

/// Without an outline, an empty box, which draws nothing and keeps its
/// advance.
fn rasterise(font: &FontVec, ch: char, px: f32) -> Glyph {
    let Some(outline) = outlined(font, ch, px) else {
        return Glyph::default();
    };
    let bounds = outline.px_bounds();
    let (width, height) = (bounds.width() as usize, bounds.height() as usize);
    let mut coverage = vec![0u8; width * height];
    outline.draw(|x, y, c| {
        if let Some(pixel) = coverage.get_mut(y as usize * width + x as usize) {
            *pixel = (c.min(1.0) * 255.0).round() as u8;
        }
    });
    Glyph {
        left: bounds.min.x as i32,
        top: bounds.min.y as i32,
        width,
        height,
        coverage,
    }
}

/// The coordinates of the face's named instance `instance`, counted from 1,
/// by axis, in the user's scale, which ab_glyph's `set_variation` takes:
/// none for 0, the default, and none where the face has no such instance or
/// its `fvar` table is too short for it.
fn named_instance(bytes: &[u8], face: u32, instance: u32) -> Vec<([u8; 4], f32)> {
    let Some(nth) = instance.checked_sub(1) else {
        return Vec::new();
    };
    let fvar = ttf_parser::RawFace::parse(bytes, face)
        .ok()
        .and_then(|raw| raw.table(ttf_parser::Tag::from_bytes(b"fvar")));
    fvar.and_then(|fvar| coordinates(fvar, nth as usize))
        .unwrap_or_default()
}

/// The coordinates of `fvar`'s instance record `nth`, counted from 0, read
/// from the table's bytes, since ttf-parser reads only its axes. The layout
/// is the OpenType spec's
/// (<https://learn.microsoft.com/en-us/typography/opentype/spec/fvar>): the
/// instance records follow the axis records, each `instanceSize` long, a
/// name ID and flags, then a 16.16 coordinate for each axis, and an
/// optional PostScript name ID. Both records are stepped by the sizes the
/// header gives, which a later minor version of the table may grow; a
/// major version other than 1 may lay it out otherwise.
fn coordinates(fvar: &[u8], nth: usize) -> Option<Vec<([u8; 4], f32)>> {
    let u16_at = |at: usize| Some(u16::from_be_bytes(fvar.get(at..at + 2)?.try_into().ok()?));
    if u16_at(0)? != 1 {
        return None;
    }
    let axes_at = usize::from(u16_at(4)?);
    let count = usize::from(u16_at(8)?);
    let axis_size = usize::from(u16_at(10)?);
    let instance_size = usize::from(u16_at(14)?);
    if nth >= usize::from(u16_at(12)?) || instance_size < 4 + 4 * count {
        return None;
    }
    let record = axes_at + count * axis_size + nth * instance_size;
    (0..count)
        .map(|axis| {
            let tag = fvar.get(axes_at + axis * axis_size..)?.get(..4)?;
            let at = record + 4 + 4 * axis;
            let fixed = i32::from_be_bytes(fvar.get(at..at + 4)?.try_into().ok()?);
            Some((tag.try_into().ok()?, fixed as f32 / 65536.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use ab_glyph::GlyphId;

    use super::*;

    /// The file fontconfig names for `family`, where it runs.
    fn file(family: &str) -> Option<String> {
        let out = Command::new("fc-match")
            .args(["--format=%{file}", family])
            .output()
            .ok()?;
        let path = String::from_utf8_lossy(&out.stdout).into_owned();
        (out.status.success() && !path.is_empty()).then_some(path)
    }

    /// `fc-list`'s answer for the faces that match `pattern`, a line for
    /// each in `format`, sorted so that a test picks the same font on every
    /// run. Empty where fontconfig doesn't run.
    fn listed(pattern: &str, format: &str) -> Vec<String> {
        let Ok(out) = Command::new("fc-list")
            .args([pattern, &format!("--format={format}\n")])
            .output()
        else {
            return Vec::new();
        };
        let mut lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_owned)
            .collect();
        lines.sort();
        lines.dedup();
        lines
    }

    fn open(path: &str, instance: u32) -> Option<Font> {
        Font::from_bytes(std::fs::read(path).ok()?, 0, instance).ok()
    }

    /// The first of the system's fonts that `wanted` holds for, for a test
    /// that would pass on a font without it whatever the code did.
    fn font_where(wanted: impl Fn(&Font) -> bool) -> Option<Font> {
        listed(":", "%{file}")
            .iter()
            .filter_map(|path| open(path, 0))
            .find(|font| wanted(font))
    }

    fn em(font: &Font) -> f32 {
        font.font.units_per_em().unwrap()
    }

    fn line_is_not_an_em(font: &Font) -> bool {
        (font.font.height_unscaled() / em(font) - 1.0).abs() > 0.05
    }

    fn ink(text: &Text) -> u32 {
        text.coverage.iter().map(|&c| u32::from(c)).sum()
    }

    fn white() -> Rgba {
        Rgba::from_hex(0xffffff, 1.0)
    }

    /// On a font whose line isn't one em high: on one whose is, such as
    /// Nimbus Sans, the two sizes are the same, and the test couldn't fail.
    #[test]
    fn the_size_is_pixels_to_the_em_not_the_line_s_height() {
        let Some(font) = font_where(|font| line_is_not_an_em(font) && font.has('M')) else {
            return;
        };
        let advance = font.font.h_advance_unscaled(font.font.glyph_id('M'));
        let width = font.width("M", 100.0);
        assert!(
            (width - advance * 100.0 / em(&font)).abs() < 0.01,
            "{width}"
        );
    }

    /// On a font with a gap between its lines, and whose line isn't one em
    /// high, so that neither the gap left out nor a size taken for the
    /// line's height passes.
    #[test]
    fn a_line_is_as_high_as_the_font_s_ascent_and_descent() {
        let Some(font) =
            font_where(|font| line_is_not_an_em(font) && font.font.line_gap_unscaled() > 0.0)
        else {
            return;
        };
        let to_px = 100.0 / em(&font);
        let inked = font.font.ascent_unscaled() - font.font.descent_unscaled();
        let gap = font.font.line_gap_unscaled();
        assert!((font.height(100.0) - inked * to_px).abs() < 0.01);
        assert!((font.line_height(100.0) - (inked + gap) * to_px).abs() < 0.01);
    }

    /// The H stands on the baseline, which lies the font's ascent below the
    /// top of the line, so its lowest inked row is the one just above.
    #[test]
    fn a_glyph_sits_on_the_baseline_by_its_box() {
        let Some(mut font) = file("sans-serif").and_then(|path| open(&path, 0)) else {
            return;
        };
        for size in [11.0, 13.0, 16.0, 26.0, 32.0] {
            let text = font.text("H", Point::new(0.0, 0.0), size, 1.0, white());
            let (width, height) = text.size;
            let lowest = (0..height)
                .rev()
                .find(|y| {
                    text.coverage[y * width..(y + 1) * width]
                        .iter()
                        .any(|&c| c > 0)
                })
                .expect("the H is inked");
            let ascent = font.font.ascent_unscaled() * size / em(&font);
            assert_eq!(lowest + 1, ascent.round() as usize, "at {size} px");
        }
    }

    /// As a unit is set smaller against its number: an H's lowest inked row
    /// is the one above its line's baseline, so the two lines end on one
    /// row once the smaller is set lower by the ascents' difference, which
    /// is whole physical pixels at a scale that leaves no size's ascent a
    /// whole logical one.
    #[test]
    fn text_of_two_sizes_set_apart_by_their_ascents_stands_on_one_baseline() {
        let Some(mut font) = file("sans-serif").and_then(|path| open(&path, 0)) else {
            return;
        };
        for scale in [1.0, 1.25, 2.0] {
            for size in [9.0, 13.0, 17.0f32] {
                let small = 0.8 * size;
                let mut lowest = |size: f32| {
                    let text = font.text("H", Point::new(0.0, 0.0), size, scale, white());
                    let (width, height) = text.size;
                    (0..height)
                        .rev()
                        .find(|y| {
                            text.coverage[y * width..(y + 1) * width]
                                .iter()
                                .any(|&c| c > 0)
                        })
                        .expect("the H is inked") as f32
                };
                let (large, little) = (lowest(size), lowest(small));
                let lower = (font.ascent(size, scale) - font.ascent(small, scale)) * scale;
                assert!((lower - lower.round()).abs() < 1e-3, "{lower} at {size}");
                assert_eq!(large, little + lower.round(), "{size} at {scale}");
            }
        }
    }

    /// On a Latin face that fontconfig lists without 一, and whose
    /// `.notdef`, the glyph a face draws for every sign it lacks, has an
    /// outline: in some, such as Nimbus Sans, it is empty, and the test
    /// couldn't fail.
    #[test]
    fn a_sign_the_face_lacks_draws_its_box_and_has_says_so() {
        let chinese = listed(":charset=4e00", "%{file}");
        let Some(mut font) = (listed(":lang=en", "%{file}").iter())
            .filter(|path| !chinese.contains(path))
            .filter_map(|path| open(path, 0))
            .find(|font| font.font.outline(GlyphId(0)).is_some())
        else {
            return;
        };
        assert!(font.has('H') && !font.has('一'));
        let text = font.text("一", Point::new(0.0, 0.0), 32.0, 1.0, white());
        assert!(ink(&text) > 0);
    }

    #[test]
    fn a_face_past_the_file_s_last_is_an_error() {
        let Some(path) = file("sans-serif") else {
            return;
        };
        if path.ends_with(".ttc") || path.ends_with(".otc") {
            return;
        }
        let bytes = std::fs::read(&path).unwrap();
        assert!(Font::from_bytes(bytes.clone(), 0, 0).is_ok());
        assert!(Font::from_bytes(bytes, 5, 0).is_err());
    }

    /// An `fvar` table of `axes`, each a tag and its default, and of
    /// `instances`, each a coordinate per axis, with the instance records
    /// `instance_size` long and every axis record `axis_size` long, behind
    /// a gap after the header, so that the axes' offset is read rather than
    /// taken to be the header's end.
    fn fvar(
        axes: &[(&[u8; 4], f32)],
        instances: &[&[f32]],
        axis_size: u16,
        instance_size: u16,
    ) -> Vec<u8> {
        let fixed = |v: f32| ((v * 65536.0) as i32).to_be_bytes();
        let mut out = Vec::new();
        for field in [1, 0, 20, 2, axes.len() as u16, axis_size] {
            out.extend(field.to_be_bytes());
        }
        out.extend((instances.len() as u16).to_be_bytes());
        out.extend(instance_size.to_be_bytes());
        out.extend([0xEE; 4]);
        for (tag, default) in axes {
            let start = out.len();
            out.extend(*tag);
            for value in [default - 100.0, *default, default + 100.0] {
                out.extend(fixed(value));
            }
            out.extend([0, 0, 1, 0]);
            out.resize(start + usize::from(axis_size), 0xEE);
        }
        for (nth, coordinates) in instances.iter().enumerate() {
            let start = out.len();
            out.extend((256 + nth as u16).to_be_bytes());
            out.extend(0u16.to_be_bytes());
            for &value in *coordinates {
                out.extend(fixed(value));
            }
            out.resize(start + usize::from(instance_size), 0xEE);
        }
        out
    }

    /// With a PostScript name ID after each record's coordinates and
    /// without, axis records grown past the 20 bytes of version 1.0, and
    /// bytes after the last record, which aren't one more.
    #[test]
    fn an_instance_record_is_read_by_the_sizes_the_table_gives() {
        let axes = [(b"wght", 400.0), (b"slnt", 0.0)];
        let instances: [&[f32]; 2] = [&[300.0, -12.5], &[700.0, 0.0]];
        for instance_size in [12, 14] {
            let mut table = fvar(&axes, &instances, 24, instance_size);
            table.extend([0x11; 16]);
            assert_eq!(
                coordinates(&table, 0),
                Some(vec![(*b"wght", 300.0), (*b"slnt", -12.5)]),
                "{instance_size} bytes to an instance"
            );
            assert_eq!(
                coordinates(&table, 1),
                Some(vec![(*b"wght", 700.0), (*b"slnt", 0.0)]),
                "{instance_size} bytes to an instance"
            );
            assert_eq!(coordinates(&table, 2), None);
        }
        let table = fvar(&axes, &instances, 20, 12);
        assert_eq!(coordinates(&table[..table.len() - 1], 1), None, "cut short");
        assert_eq!(coordinates(&table, 0).unwrap()[1], (*b"slnt", -12.5));
    }

    /// The lightest and the boldest named instance of the first variable
    /// font fontconfig lists with instances of different weights, and an
    /// H, by their numbers in its `fvar`, counted from 1.
    fn lightest_and_boldest() -> Option<(String, u32, u32)> {
        let mut weights: HashMap<String, Vec<(f32, u32)>> = HashMap::new();
        for line in listed(":", "%{file}\t%{index}\t%{weight}") {
            let mut fields = line.split('\t');
            let (Some(path), Some(Ok(index)), Some(Ok(weight))) = (
                fields.next(),
                fields.next().map(str::parse::<u32>),
                fields.next().map(str::parse::<f32>),
            ) else {
                continue;
            };
            if index & 0xFFFF == 0 && index >> 16 > 0 {
                let weights = weights.entry(path.to_owned()).or_default();
                weights.push((weight, index >> 16));
            }
        }
        let mut paths: Vec<_> = weights.into_iter().collect();
        paths.sort_by(|a, b| a.0.cmp(&b.0));
        paths.into_iter().find_map(|(path, mut weights)| {
            weights.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (lightest, boldest) = (weights.first()?, weights.last()?);
            let has_h = open(&path, 0).is_some_and(|font| font.has('H'));
            (lightest.0 < boldest.0 && has_h).then_some((path, lightest.1, boldest.1))
        })
    }

    fn inked_h(path: &str, instance: u32) -> u32 {
        let mut font = open(path, instance).expect("the font opens at any instance");
        ink(&font.text("H", Point::new(0.0, 0.0), 32.0, 1.0, white()))
    }

    #[test]
    fn a_named_instance_draws_at_its_coordinates() {
        let Some((path, lightest, boldest)) = lightest_and_boldest() else {
            return;
        };
        let (light, bold) = (inked_h(&path, lightest), inked_h(&path, boldest));
        assert!(
            light < bold,
            "{path}: {light} inked at {lightest}, {bold} at {boldest}"
        );
    }

    /// Neither a variable font asked for an instance past its last, the
    /// most fontconfig's index can name, nor a font without `fvar` asked
    /// for any fails to open: both draw what they draw at 0.
    #[test]
    fn an_instance_the_font_lacks_draws_its_default() {
        let variable = lightest_and_boldest().map(|(path, ..)| path);
        for path in variable.into_iter().chain(file("sans-serif")) {
            assert_eq!(inked_h(&path, 0x7FFF), inked_h(&path, 0), "{path}");
        }
    }

    /// `fonts`, each a font of one face, as one collection: in a `.ttc`, a
    /// table's offset counts from the start of the collection's file
    /// rather than from its face's.
    fn collection(fonts: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"ttcf".to_vec();
        out.extend(1u16.to_be_bytes());
        out.extend(0u16.to_be_bytes());
        out.extend((fonts.len() as u32).to_be_bytes());
        let mut at = out.len() + 4 * fonts.len();
        let mut places = Vec::new();
        for font in fonts {
            places.push(at);
            out.extend((at as u32).to_be_bytes());
            at += font.len().next_multiple_of(4);
        }
        for (font, place) in fonts.iter().zip(places) {
            let mut font = font.clone();
            let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
            for t in 0..tables {
                let field = 12 + 16 * t + 8;
                let offset = u32::from_be_bytes(font[field..field + 4].try_into().unwrap());
                font[field..field + 4].copy_from_slice(&(offset + place as u32).to_be_bytes());
            }
            out.resize(place, 0);
            out.extend(font);
        }
        out
    }

    /// Built of the files of sans-serif and monospace, which fontconfig
    /// names on any system with fonts, rather than a collection the system
    /// has: the faces of one, such as Noto Sans CJK's, may measure alike,
    /// and then the test couldn't fail.
    #[test]
    fn a_collection_gives_the_face_at_its_index() {
        let (Some(sans), Some(mono)) = (file("sans-serif"), file("monospace")) else {
            return;
        };
        if sans == mono || [&sans, &mono].iter().any(|f| f.ends_with(".ttc")) {
            return;
        }
        let bytes = [std::fs::read(&sans).unwrap(), std::fs::read(&mono).unwrap()];
        let measured = |font: &Font| (font.width("Illumination", 100.0), font.line_height(100.0));
        let alone: Vec<_> = (bytes.iter())
            .map(|b| measured(&Font::from_bytes(b.clone(), 0, 0).unwrap()))
            .collect();
        assert_ne!(alone[0], alone[1], "{sans} and {mono} measure alike");
        let both = collection(&bytes);
        for (face, alone) in alone.iter().enumerate() {
            let font = Font::from_bytes(both.clone(), face as u32, 0).unwrap();
            assert_eq!(measured(&font), *alone, "face {face}");
        }
    }
}
