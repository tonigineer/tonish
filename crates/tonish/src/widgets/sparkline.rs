//! A series drawn as a line with a soft fill under it, scaled between its
//! own low and high, as a hover draws a figure's last minute.
//!
//! Written as an SVG and drawn by resvg as two masks, the fill's and the
//! line's, then coloured as the symbols are, rather than as columns of
//! boxes the GPU draws: the smooth line and the soft fill under it are the
//! look the user chose, and resvg brings the round joins they need. A new
//! series draws the masks again, which a series as long as a minute's
//! readings does only when a reading arrives, and only while the line
//! shows.

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Mutex};

use renderer::{Bitmap, Pixmap, Point, Rgba, Scene};

use super::Pen;
use crate::icons;
use crate::sync::lock;

/// The line's width, in logical pixels.
const STROKE: f32 = 1.5;

/// What was drawn last in a box of one size, in physical pixels: the
/// series, the masks of its fill and its line, and the two in the colour
/// they were last laid on in.
struct Drawn {
    values: Vec<f32>,
    masks: [Vec<u8>; 2],
    color: Rgba,
    pixmaps: [Arc<Pixmap>; 2],
}

/// `values`, oldest first, as a line in `color` across the box `[p0, p1]`,
/// in logical pixels, its round caps inside it, and under it to the box's
/// foot a fill in the same colour at `fill` of its alpha. A series that
/// doesn't change draws a level line across the middle; fewer than two
/// values draw nothing.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &Pen,
    values: &[f32],
    [p0, p1]: [Point; 2],
    color: Rgba,
    fill: f32,
) {
    if values.len() < 2 {
        return;
    }
    let scale = pen.scale;
    let size = (
        ((p1.x - p0.x) * scale).round() as u32,
        ((p1.y - p0.y) * scale).round() as u32,
    );
    if size.0 == 0 || size.1 == 0 {
        return;
    }
    // Laid on opaque and faded by the bitmaps, so that a hover fading in
    // or out colours nothing again.
    let Some(pixmaps) = pixmaps(values, size, color.alpha(1.0), STROKE * scale) else {
        return;
    };
    let alpha = f32::from(color.a) / 255.0;
    let [under, line] = pixmaps;
    scene.push(Bitmap::new(under, p0, scale, alpha * fill));
    scene.push(Bitmap::new(line, p0, scale, alpha));
}

/// The fill's and the line's pixmaps for `values` in a box `size` physical
/// pixels, in `color`, kept for the box's size.
fn pixmaps(values: &[f32], size: (u32, u32), color: Rgba, stroke: f32) -> Option<[Arc<Pixmap>; 2]> {
    static KEPT: Mutex<Option<HashMap<(u32, u32), Drawn>>> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    let kept = kept.get_or_insert_with(HashMap::new);
    let whole = (size.0 as usize, size.1 as usize);
    if kept.get(&size).is_none_or(|d| d.values != values) {
        let (under, line) = svg(values, size, stroke);
        let long = size.0.max(size.1) as f32;
        let masks = [
            icons::mask_in(under.as_bytes(), size, long, false)?,
            icons::mask_in(line.as_bytes(), size, long, false)?,
        ];
        let pixmaps = masks.each_ref().map(|m| icons::colour(m, whole, color));
        // A hover's two forms at each monitor's scale, and each
        // `hover.size` the settings try: past a few, they are boxes no
        // longer shown.
        if kept.len() >= 8 {
            kept.clear();
        }
        let drawn = Drawn {
            values: values.to_vec(),
            masks,
            color,
            pixmaps,
        };
        kept.insert(size, drawn);
    }
    let drawn = kept.get_mut(&size)?;
    if drawn.color != color {
        drawn.pixmaps = (drawn.masks.each_ref()).map(|m| icons::colour(m, whole, color));
        drawn.color = color;
    }
    Some(drawn.pixmaps.clone())
}

/// The fill's SVG and the line's, `w` by `h` pixels, in white, so that
/// their alpha alone is their mask: the line `stroke` pixels wide and kept
/// half of that inside the box, so that its caps stay in it too.
fn svg(values: &[f32], (w, h): (u32, u32), stroke: f32) -> (String, String) {
    let (low, high) = (values.iter()).fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), &v| {
        (l.min(v), h.max(v))
    });
    let (w, h) = (w as f32, h as f32);
    let inset = stroke / 2.0;
    let last = (values.len() - 1) as f32;
    let mut points = String::new();
    for (i, &v) in values.iter().enumerate() {
        let level = if high > low {
            (v - low) / (high - low)
        } else {
            0.5
        };
        let x = inset + i as f32 / last * (w - stroke);
        let y = inset + (1.0 - level) * (h - stroke);
        let _ = write!(points, "{x:.2},{y:.2} ");
    }
    let document = |body: String| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>"#
        )
    };
    let (start, end) = (inset, w - inset);
    let under = document(format!(
        r##"<polygon points="{start:.2},{h} {points}{end:.2},{h}" fill="#fff"/>"##
    ));
    let line = document(format!(
        r##"<polyline points="{points}" fill="none" stroke="#fff" stroke-width="{stroke:.2}" stroke-linejoin="round" stroke-linecap="round"/>"##
    ));
    (under, line)
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
    use crate::testing::with_pen;

    /// 60 by 20, a little way in from the corner.
    const BOX: [Point; 2] = [Point { x: 10.0, y: 4.0 }, Point { x: 70.0, y: 24.0 }];

    fn white() -> Rgba {
        Rgba::from_rgb(255, 255, 255, 1.0)
    }

    /// A layer of the drawing: where it is, its pixels' colours and alphas,
    /// and its opacity.
    struct Layer {
        bounds: [Point; 2],
        size: (usize, usize),
        rgba: Vec<[u8; 4]>,
        opacity: f32,
    }

    fn drawn(values: &[f32], color: Rgba, fill: f32) -> Vec<Layer> {
        let mut scene = Scene::new();
        with_pen(|pen| draw(&mut scene, pen, values, BOX, color, fill));
        (scene.shapes.iter())
            .map(|s| {
                let p = s.pixels().unwrap();
                Layer {
                    bounds: s.bounds(),
                    size: p.size,
                    rgba: p.rgba.as_chunks::<4>().0.to_vec(),
                    opacity: p.opacity,
                }
            })
            .collect()
    }

    impl Layer {
        fn alpha(&self, x: usize, y: usize) -> u8 {
            self.rgba[y * self.size.0 + x][3]
        }

        /// The middle of its ink down columns `xs`, from the top.
        fn ink_at(&self, xs: Range<usize>) -> f32 {
            let (mut sum, mut weight) = (0.0, 0.0);
            for x in xs {
                for y in 0..self.size.1 {
                    let a = f32::from(self.alpha(x, y));
                    sum += a * (y as f32 + 0.5);
                    weight += a;
                }
            }
            sum / weight
        }
    }

    #[test]
    fn a_rising_series_draws_higher_at_its_end() {
        let layers = drawn(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], white(), 0.2);
        let line = &layers[1];
        let (w, h) = (line.size.0, line.size.1 as f32);
        let (start, end) = (line.ink_at(0..4), line.ink_at(w - 4..w));
        assert!(start > 0.8 * h && end < 0.2 * h, "{start} {end}");
    }

    /// The fill under the line in its colour at the share of its opacity
    /// given, down to the box's foot, which the line reaches only at its
    /// low.
    #[test]
    fn the_fill_is_fainter_than_the_line() {
        let color = Rgba::from_rgb(40, 120, 200, 0.8);
        let layers = drawn(&[0.0, 2.0, 1.0, 3.0], color, 0.18);
        let [under, line] = layers.as_slice() else {
            panic!("{} layers", layers.len());
        };
        assert!((line.opacity - 0.8).abs() < 0.01, "{}", line.opacity);
        assert!(
            (under.opacity - 0.8 * 0.18).abs() < 0.01,
            "{}",
            under.opacity
        );
        for layer in [under, line] {
            let inked = layer.rgba.iter().filter(|p| p[3] > 0);
            assert!(inked.clone().count() > 0);
            assert!(inked.into_iter().all(|p| p[..3] == [40, 120, 200]));
        }
        let (w, h) = under.size;
        assert_eq!(under.alpha(w / 2, h - 1), 255);
        assert_eq!(line.alpha(w / 2, h - 1), 0);
    }

    #[test]
    fn fewer_than_two_values_draw_nothing() {
        assert!(drawn(&[], white(), 0.2).is_empty());
        assert!(drawn(&[3.0], white(), 0.2).is_empty());
    }

    /// Level across the box's middle, the box filled to its edges.
    #[test]
    fn a_flat_series_draws_a_level_line_in_the_middle() {
        let layers = drawn(&[3.0; 8], white(), 0.2);
        assert!(layers.iter().all(|l| l.bounds == BOX));
        let line = &layers[1];
        let (w, h) = (line.size.0, line.size.1 as f32);
        for xs in [0..4, w / 2 - 2..w / 2 + 2, w - 4..w] {
            let y = line.ink_at(xs.clone());
            assert!((y - h / 2.0).abs() < 0.5, "{xs:?}: {y}");
        }
    }
}
