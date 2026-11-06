//! The colours' demo: the bar and a panel hanging from it in the scheme and
//! the side, light or dark, an example has.

use renderer::{Point, RoundedRect};

use super::Ctx;
use super::monitor::{REAL, panel, panel_shot, zoom};
use crate::config::Mode;
use crate::theme::schemes;
use crate::widgets::Align;

pub(super) fn scheme(ctx: &mut Ctx) {
    let light = match ctx.c.theme.mode {
        Mode::Light => true,
        Mode::Dark => false,
        Mode::Auto => ctx.t.light,
    };
    let s = schemes::named(&ctx.c.theme.scheme);
    ctx.t = s.side(light).theme.clone();
    let z = zoom(ctx);
    let (v, l, along) = panel_shot(ctx, z);
    let depth = REAL - ctx.c.bar.thickness.min(REAL / 2.0) - 40.0;
    let [c0, c1] = panel(ctx, v, &l, (along, 300.0), depth);
    let p0 = v.p(c0.x, c0.y);
    // The panel runs past a narrow stage's side, so the lines are as long
    // as what shows of it.
    let p1 = Point::new(v.p(c1.x, c1.y).x.min(ctx.stage[1].x), 0.0);
    let pad = 16.0 * z;
    let ink = ctx.ink(0.9);
    let at = Point::new(p0.x + pad, p0.y + pad + 6.0 * z);
    ctx.write_inside(&s.name, at, Align::Start, 13.0 * z, ink);
    let y = p0.y + pad + 22.0 * z;
    let (accent, faint) = (ctx.mark(1.0), ctx.ink(0.35));
    for (k, (w, color)) in [(0.55, faint), (0.35, faint)].into_iter().enumerate() {
        let y = y + k as f32 * 9.0 * z;
        ctx.push(RoundedRect {
            p0: Point::new(p0.x + pad, y),
            p1: Point::new(p0.x + pad + (p1.x - p0.x - 2.0 * pad) * w, y + 4.0 * z),
            radii: [2.0 * z; 4],
            color,
        });
    }
    ctx.push(RoundedRect {
        p0: Point::new(p0.x + pad, y + 22.0 * z),
        p1: Point::new(p0.x + pad + 40.0 * z, y + 34.0 * z),
        radii: [6.0 * z; 4],
        color: accent,
    });
    let side = if light { "light" } else { "dark" };
    ctx.say(format!("{}, its {side} side", s.name));
}
