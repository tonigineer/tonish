use std::sync::{Arc, Mutex};

use renderer::{Bitmap, Pixmap, Point, Rgba};

use super::Ctx;
use crate::panel::Orientation;

/// A mouse pointer, its tip at `at`: an arrow, white with a dark edge as
/// cursor themes draw it, from an SVG drawn once for each size.
pub(super) fn pointer(ctx: &mut Ctx, at: Point) {
    // The arrow's box in logical pixels, and its tip in that box, as shares
    // of it.
    const SIDE: f32 = 18.0;
    const TIP: (f32, f32) = (5.0 / 24.0, 2.5 / 24.0);
    let scale = ctx.pen.scale;
    let px = (SIDE * scale).round().max(4.0) as u32;
    let Some(arrow) = arrow(px) else {
        return;
    };
    let side = px as f32 / scale;
    let corner = Point::new(at.x - TIP.0 * side, at.y - TIP.1 * side);
    ctx.push(Bitmap::new(arrow, corner, scale, ctx.fade));
}

/// The arrow `px` square, as an SVG makes it.
fn arrow(px: u32) -> Option<Arc<Pixmap>> {
    static DRAWN: Mutex<Vec<(u32, Arc<Pixmap>)>> = Mutex::new(Vec::new());
    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M5 2.5 L5 19.2 L9.3 15.3 L12.1 21.4 L14.8 20.2 L12 14.2 L17.8 14.2 Z" fill="#ffffff" stroke="#15171c" stroke-width="1.5" stroke-linejoin="round"/></svg>"##;
    let mut drawn = crate::sync::lock(&DRAWN);
    if let Some((_, a)) = drawn.iter().find(|(p, _)| *p == px) {
        return Some(a.clone());
    }
    let rgba = crate::icons::svg(SVG.as_bytes(), px)?;
    let a = Pixmap::new((px as usize, px as usize), rgba);
    drawn.push((px, a.clone()));
    Some(a)
}

/// A dashed line `along` the stage, at `at` across it.
pub(super) fn dashes(ctx: &mut Ctx, along: Orientation, at: f32, color: Rgba) {
    let down = along == Orientation::Vertical;
    let [a, b] = ctx.stage;
    let (mut s, end) = if down {
        (a.y + 4.0, b.y)
    } else {
        (a.x + 4.0, b.x)
    };
    while s + 6.0 < end - 4.0 {
        let (p0, p1) = if down {
            ((at - 0.6, s), (at + 0.6, s + 6.0))
        } else {
            ((s, at - 0.6), (s + 6.0, at + 0.6))
        };
        ctx.rect(p0, p1, color);
        s += 11.0;
    }
}
