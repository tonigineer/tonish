//! Text on one line, without shaping: each character is its font's glyph
//! for it, set at its advance. That is right for the Latin figures and
//! labels a panel shows, not for scripts that join or reorder their letters.

use std::collections::HashMap;

use crate::scene::{Point, Rgba};
use crate::shapes::Text;

pub struct Font {
    font: fontdue::Font,
    /// Rasterised once per character and pixel size, because text that is
    /// drawn again, such as figures that change every second, is mostly the
    /// same characters.
    glyphs: HashMap<(char, u32), (fontdue::Metrics, Vec<u8>)>,
}

impl Font {
    /// `bytes` is a TrueType or OpenType font, or a collection of them, in
    /// which the face is the `index`th: 0 in a file of one face.
    pub fn from_bytes(bytes: &[u8], index: u32) -> Result<Self, String> {
        let settings = fontdue::FontSettings {
            collection_index: index,
            ..fontdue::FontSettings::default()
        };
        let font = fontdue::Font::from_bytes(bytes, settings)?;
        Ok(Self {
            font,
            glyphs: HashMap::new(),
        })
    }

    /// The height of a line of `size`, in logical pixels.
    pub fn line_height(&self, size: f32) -> f32 {
        self.font
            .horizontal_line_metrics(size)
            .map_or(size * 1.2, |m| m.new_line_size)
    }

    /// Whether it has a glyph for `ch`, rather than the box it draws for a
    /// sign it lacks.
    pub fn has(&self, ch: char) -> bool {
        self.font.has_glyph(ch)
    }

    /// How wide `text` is at `size`, in logical pixels: the advances of its
    /// glyphs, as [`Font::text`] sets them.
    pub fn width(&self, text: &str, size: f32) -> f32 {
        text.chars()
            .map(|ch| self.font.metrics(ch, size).advance_width)
            .sum()
    }

    /// How high [`Font::text`] makes a line of `size`, from the top of its
    /// tallest letters to the bottom of its lowest, in logical pixels, which
    /// centres a line in a box.
    pub fn height(&self, size: f32) -> f32 {
        self.font
            .horizontal_line_metrics(size)
            .map_or(size * 1.2, |m| m.ascent - m.descent)
    }

    /// How far below the middle of the line that [`Font::height`] centres
    /// the middle of its capitals is, in logical pixels: above it, below 0,
    /// as the descenders below the capitals take more room than the accents
    /// above them. A mark set beside a line, such as an icon before a label,
    /// lines up with the label there.
    pub fn capitals(&self, size: f32) -> f32 {
        let Some(m) = self.font.horizontal_line_metrics(size) else {
            return 0.0;
        };
        let h = self.font.metrics('H', size);
        let top = h.ymin as f32 + h.height as f32;
        (m.ascent - top / 2.0) - (m.ascent - m.descent) / 2.0
    }

    /// `text` with its top-left corner at `at`, `size` logical pixels to the
    /// em, rasterised at `scale` and on whole physical pixels, so that it is
    /// as sharp as the font makes it.
    pub fn text(&mut self, text: &str, at: Point, size: f32, scale: f32, color: Rgba) -> Text {
        let px = size * scale;
        let (ascent, height) = match self.font.horizontal_line_metrics(px) {
            Some(m) => (
                m.ascent.round() as i32,
                (m.ascent - m.descent).ceil() as i32,
            ),
            None => (px.round() as i32, (px * 1.2).ceil() as i32),
        };
        let mut placed = Vec::new();
        let mut pen = 0.0f32;
        for ch in text.chars() {
            let (metrics, _) = self.glyph(ch, px);
            let x = pen.round() as i32 + metrics.xmin;
            let y = ascent - metrics.ymin - metrics.height as i32;
            placed.push((ch, x, y));
            pen += metrics.advance_width;
        }
        let width = (pen.ceil() as i32).max(1) as usize;
        let height = height.max(1) as usize;
        let mut coverage = vec![0u8; width * height];
        for (ch, x0, y0) in placed {
            let (metrics, bitmap) = self.glyph(ch, px);
            for gy in 0..metrics.height {
                for gx in 0..metrics.width {
                    let (x, y) = (x0 + gx as i32, y0 + gy as i32);
                    if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                        continue;
                    }
                    let c = &mut coverage[y as usize * width + x as usize];
                    // The larger, where two glyphs overlap, as with a
                    // letter's tail under the next one.
                    *c = (*c).max(bitmap[gy * metrics.width + gx]);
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

    fn glyph(&mut self, ch: char, px: f32) -> &(fontdue::Metrics, Vec<u8>) {
        let font = &self.font;
        self.glyphs
            .entry((ch, px.to_bits()))
            .or_insert_with(|| font.rasterize(ch, px))
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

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
            .map(|b| measured(&Font::from_bytes(b, 0).unwrap()))
            .collect();
        assert_ne!(alone[0], alone[1], "{sans} and {mono} measure alike");
        let both = collection(&bytes);
        for (face, alone) in alone.iter().enumerate() {
            let font = Font::from_bytes(&both, face as u32).unwrap();
            assert_eq!(measured(&font), *alone, "face {face}");
        }
    }
}
