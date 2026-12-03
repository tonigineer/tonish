//! Apps' own pixels, which they send rather than an icon's name: the tray's
//! items as ARGB, and notifications' pictures as RGB or RGBA rows, through
//! `image-data`. Both are drawn at the size they show at, and kept, so that
//! a frame draws a pixmap the GPU already has.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use renderer::Pixmap;

use crate::sync::lock;

/// The order of a pixel's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// Alpha first, in network order, as StatusNotifierItem sends.
    Argb,
    Rgb,
    Rgba,
}

impl Format {
    fn channels(self) -> usize {
        match self {
            Format::Rgb => 3,
            Format::Argb | Format::Rgba => 4,
        }
    }

    /// The pixel at the start of `p`, as straight RGBA.
    fn rgba(self, p: &[u8]) -> [u8; 4] {
        match self {
            Format::Argb => [p[1], p[2], p[3], p[0]],
            Format::Rgb => [p[0], p[1], p[2], 255],
            Format::Rgba => [p[0], p[1], p[2], p[3]],
        }
    }
}

/// An app's picture as it sent it, shared rather than copied by every
/// reading of the app that holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    size: (usize, usize),
    /// Bytes from one row's start to the next's, which `image-data` may
    /// pad past the row.
    stride: usize,
    format: Format,
    bytes: Arc<Vec<u8>>,
    /// Of what they hold, by which their drawings are kept.
    hash: u64,
}

impl Pixels {
    /// `size.1` rows of `size.0` pixels, `stride` bytes apart: `None` where
    /// `bytes` can't hold them, or there are none. The last row needs no
    /// padding, as GdkPixbuf leaves it out.
    pub fn new(
        size: (usize, usize),
        stride: usize,
        format: Format,
        bytes: Vec<u8>,
    ) -> Option<Self> {
        let (w, h) = size;
        let row = w.checked_mul(format.channels())?;
        let needed = stride.checked_mul(h.checked_sub(1)?)?.checked_add(row)?;
        if w == 0 || stride < row || bytes.len() < needed {
            return None;
        }
        let mut hasher = DefaultHasher::new();
        (size, stride, format, &bytes).hash(&mut hasher);
        Some(Self {
            size,
            stride,
            format,
            bytes: Arc::new(bytes),
            hash: hasher.finish(),
        })
    }

    /// Scaled to fit `px` square, its middle in the middle, each pixel the
    /// average of those it covers, as straight RGBA.
    pub fn scaled(&self, px: usize) -> Arc<Pixmap> {
        type Kept = HashMap<(u64, usize), Arc<Pixmap>>;
        static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
        let mut kept = lock(&KEPT);
        let kept = kept.get_or_insert_with(HashMap::new);
        if let Some(p) = kept.get(&(self.hash, px)) {
            return p.clone();
        }
        if kept.len() > 64 {
            kept.clear();
        }
        let (w, h) = self.size;
        let channels = self.format.channels();
        let n = px.max(1);
        let long = w.max(h) as f32;
        let step = long / n as f32;
        let (ox, oy) = ((long - w as f32) / 2.0, (long - h as f32) / 2.0);
        let samples = step.ceil().max(1.0) as usize;
        let mut rgba = vec![0u8; n * n * 4];
        for ty in 0..n {
            for tx in 0..n {
                let mut sum = [0.0f32; 4];
                let (x0, y0) = (tx as f32 * step - ox, ty as f32 * step - oy);
                for sy in 0..samples {
                    for sx in 0..samples {
                        let x = (x0 + (sx as f32 + 0.5) * step / samples as f32).floor();
                        let y = (y0 + (sy as f32 + 0.5) * step / samples as f32).floor();
                        if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
                            continue;
                        }
                        let i = y as usize * self.stride + x as usize * channels;
                        let p = self.format.rgba(&self.bytes[i..]);
                        // Premultiplied here so that clear pixels lend the
                        // average no colour.
                        let a = p[3] as f32 / 255.0;
                        sum[0] += p[0] as f32 * a;
                        sum[1] += p[1] as f32 * a;
                        sum[2] += p[2] as f32 * a;
                        sum[3] += a;
                    }
                }
                let o = (ty * n + tx) * 4;
                if sum[3] > 0.0 {
                    rgba[o] = (sum[0] / sum[3]).round() as u8;
                    rgba[o + 1] = (sum[1] / sum[3]).round() as u8;
                    rgba[o + 2] = (sum[2] / sum[3]).round() as u8;
                }
                rgba[o + 3] = (sum[3] / (samples * samples) as f32 * 255.0).round() as u8;
            }
        }
        let p = Pixmap::new((n, n), rgba);
        kept.insert((self.hash, px), p.clone());
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture 2 wide and 2 high: red, green, blue, and white half
    /// clear.
    const PICTURE: [[u8; 4]; 4] = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 255, 128],
    ];

    /// Its pixels as `format` orders them, `pad` bytes after each row.
    fn bytes(format: Format, pad: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for row in PICTURE.chunks(2) {
            for &[r, g, b, a] in row {
                match format {
                    Format::Argb => out.extend([a, r, g, b]),
                    Format::Rgba => out.extend([r, g, b, a]),
                    Format::Rgb => out.extend([r, g, b]),
                }
            }
            out.extend(std::iter::repeat_n(7, pad));
        }
        out
    }

    fn pixels(format: Format, pad: usize) -> Pixels {
        let stride = 2 * format.channels() + pad;
        Pixels::new((2, 2), stride, format, bytes(format, pad)).unwrap()
    }

    #[test]
    fn argb_and_rgba_of_one_picture_give_one_pixmap() {
        let argb = pixels(Format::Argb, 0).scaled(2);
        let rgba = pixels(Format::Rgba, 0).scaled(2);
        assert_eq!(argb.size(), (2, 2));
        assert_eq!(argb.rgba(), PICTURE.as_flattened());
        assert_eq!(rgba.rgba(), argb.rgba());
    }

    /// As `image-data` pads each row, but for the last, which GdkPixbuf
    /// leaves short.
    #[test]
    fn a_stride_longer_than_a_row_is_skipped_over() {
        let mut padded = bytes(Format::Rgba, 3);
        padded.truncate(padded.len() - 3);
        let p = Pixels::new((2, 2), 11, Format::Rgba, padded).unwrap();
        assert_eq!(p.scaled(2).rgba(), PICTURE.as_flattened());
        assert_eq!(
            pixels(Format::Rgba, 3).scaled(2).rgba(),
            PICTURE.as_flattened()
        );
        let short = bytes(Format::Rgba, 3)[..18].to_vec();
        assert_eq!(Pixels::new((2, 2), 11, Format::Rgba, short), None);
        assert_eq!(
            Pixels::new((2, 2), 7, Format::Rgba, bytes(Format::Rgba, 0)),
            None
        );
    }

    #[test]
    fn rgb_without_alpha_is_opaque() {
        let rgb = pixels(Format::Rgb, 1).scaled(2);
        let opaque: Vec<u8> = (PICTURE.iter())
            .flat_map(|&[r, g, b, _]| [r, g, b, 255])
            .collect();
        assert_eq!(rgb.rgba(), opaque);
    }
}
