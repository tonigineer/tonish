use engine::Side;

use super::Ctx;
use super::marks::{dashes, ghost, measure};
use super::monitor::{REAL, bar_shot, lay_out, panel, panel_shot, shot, zoom};
use super::motion::sprung;
use crate::liquid;
use crate::motion::smoothstep;
use crate::panel::Orientation;

// ── The bar ──────────────────────────────────────────────────────────────────

pub(super) fn orientation(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, origin) = bar_shot(ctx, z, false);
    // A panel grows out of the bar and folds back, where panels open.
    let a = ctx.c.animation;
    let p = ctx.phase();
    let g = if p < 1.5 {
        sprung(0.0, 1.0, a.popout, p - 0.2)
    } else {
        sprung(1.0, 0.0, a.fold, p - 1.5)
    };
    let depth = 110.0 * g.max(0.0);
    if depth > 2.0 {
        let (w, h) = ctx.size();
        let (start, view) = if l.horizontal {
            (origin.0, w / z)
        } else {
            (origin.1, h / z)
        };
        let along = start.max(if l.horizontal { l.bar[0].x } else { l.bar[0].y }) + 0.35 * view;
        panel(ctx, v, &l, (along, 400.0), depth);
    }
    ctx.say("panels open out of its far side");
}

pub(super) fn thickness(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, origin) = bar_shot(ctx, z, false);
    let [b0, b1] = l.bar;
    let x = b0.x.max(origin.0) + 0.55 * ctx.size().0 / z;
    measure(ctx, v.p(x, b0.y), v.p(x, b1.y));
    ctx.say("windows keep clear of it");
}

pub(super) fn length(ctx: &mut Ctx) {
    // From the monitor's corner to past its middle along the bar, the most
    // the bar's end goes from either: a shorter bar sits in the middle.
    let (w, h) = ctx.size();
    let (sw, sh) = ctx.screen;
    let l = lay_out(&ctx.c, ctx.screen);
    let z = if l.horizontal {
        w / (0.56 * sw)
    } else {
        h / (0.56 * sh)
    };
    let (v, l) = shot(ctx, (0.0, 0.0), z);
    let [b0, b1] = l.bar;
    let middle = ctx.mark(0.55);
    if l.horizontal {
        dashes(ctx, Orientation::Vertical, v.p(sw / 2.0, 0.0).x, middle);
        let y = b1.y + 30.0;
        measure(ctx, v.p(b0.x, y), v.p(sw / 2.0, y));
    } else {
        dashes(ctx, Orientation::Horizontal, v.p(0.0, sh / 2.0).y, middle);
        let x = b1.x + 30.0;
        measure(ctx, v.p(x, b0.y), v.p(x, sh / 2.0));
    }
    ctx.say(if l.spans {
        "to the middle, half of it"
    } else {
        "half of it, in the middle of its edge"
    });
}

pub(super) fn gap(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, origin) = bar_shot(ctx, z, false);
    let [b0, _] = l.bar;
    let inset = if ctx.c.bar.gap > 0.0 { l.frame } else { 0.0 };
    let x = b0.x.max(origin.0) + 0.55 * ctx.size().0 / z;
    measure(ctx, v.p(x, inset), v.p(x, b0.y));
    if ctx.c.bar.gap > 0.0 {
        ctx.say("rounded all round, off its edge");
    }
}

pub(super) fn bar_radius(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, _) = bar_shot(ctx, z, false);
    let r = l.edges.radii[3];
    let [b0, b1] = l.bar;
    ghost(ctx, v.p(b0.x + r, b1.y - r), r * z, (-1.0, 1.0));
    if ctx.number() > ctx.c.bar.thickness / 2.0 + 0.5 {
        ctx.say("no rounder than half its thickness");
    }
}

pub(super) fn bar_inverse_radius(ctx: &mut Ctx) {
    // Only a bar shorter than the monitor, without a gap, has these
    // corners, so the picture shows one.
    let (sw, _) = ctx.screen;
    let spans = lay_out(&ctx.c, ctx.screen).spans;
    if spans || ctx.c.bar.gap > 0.0 {
        ctx.c.bar.length = 0.6 * sw;
        ctx.c.bar.gap = 0.0;
    }
    let z = zoom(ctx);
    let (v, l, _) = bar_shot(ctx, z, false);
    let r = l.edges.inverse_radius;
    let [b0, _] = l.bar;
    // From the frame's inside edge, where the bar takes the frame's place.
    let edge = if ctx.c.frame.shown() { l.frame } else { 0.0 };
    if ctx.c.bar.inverse_radius > 0.0 {
        ghost(ctx, v.p(b0.x - r, edge + r), r * z, (1.0, -1.0));
    }
    if spans {
        ctx.say("as on a bar shorter than the monitor");
    } else if ctx.c.bar.inverse_radius == 0.0 {
        ctx.say("0 rounds those corners like the others");
    } else if ctx.number() > r + 0.5 {
        ctx.say("no more than the bar has room for");
    }
}

pub(super) fn panel_radius(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, along) = panel_shot(ctx, z);
    let depth = REAL - ctx.c.bar.thickness.min(REAL / 2.0) - 14.0;
    let [c0, c1] = panel(ctx, v, &l, (along, 400.0), depth);
    let r = ctx.c.panel.radius[3].min(depth / 2.0);
    ghost(ctx, v.p(c0.x + r, c1.y - r), r * z, (-1.0, 1.0));
}

pub(super) fn panel_inverse_radius(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, along) = panel_shot(ctx, z);
    let depth = REAL * 2.0;
    let [c0, _] = panel(ctx, v, &l, (along, 400.0), depth);
    let r = (liquid::Look::new(&ctx.c).edges)
        .fit(depth, Side::Below)
        .inverse_radius;
    ghost(ctx, v.p(c0.x - r, l.bar[1].y + r), r * z, (1.0, -1.0));
    if ctx.c.border > 0.0 {
        ctx.say("the bar's line turns into the panel's");
    }
}

pub(super) fn border(ctx: &mut Ctx) {
    // Twice as large as the others: the line is a few pixels wide.
    let z = 2.0 * zoom(ctx);
    let (v, l, along) = panel_shot(ctx, z);
    let [c0, c1] = panel(ctx, v, &l, (along, 400.0), REAL * 2.0);
    let b = ctx.c.border;
    if b > 0.0 {
        let y = c0.y + (c1.y - c0.y).min(REAL / 2.0 - c0.y) / 2.0;
        measure(ctx, v.p(c0.x, y), v.p(c0.x + b, y));
    } else {
        ctx.say("none");
    }
}

// ── The frame ────────────────────────────────────────────────────────────────

pub(super) fn frame_width(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l) = shot(ctx, (0.0, 0.0), z);
    if l.frame > 0.0 {
        measure(ctx, v.p(0.0, REAL * 0.75), v.p(l.frame, REAL * 0.75));
    }
    if ctx.c.frame.width == 0.0 {
        ctx.say(if ctx.c.frame.inverse_radius > 0.0 {
            "only its curved corners show"
        } else {
            "no frame"
        });
    }
}

pub(super) fn frame_inverse_radius(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l) = shot(ctx, (0.0, 0.0), z);
    let [i0, i1] = l.inside;
    let r = ctx
        .c
        .frame
        .inverse_radius
        .min((i1.x - i0.x).min(i1.y - i0.y) / 2.0);
    ghost(ctx, v.p(i0.x + r, i0.y + r), r * z, (-1.0, -1.0));
    if !ctx.c.frame.shown() {
        ctx.say("no frame");
    }
}

pub(super) fn corner_color(ctx: &mut Ctx) {
    // The colour shows only round a curve, so the picture has one.
    let square = ctx.c.corners.radius == 0.0;
    if square {
        ctx.c.corners.radius = 28.0;
    }
    // The bottom-left corner, which the bar leaves free, and a window
    // dragged into it, under the colour, which is over everything on the
    // monitor.
    let k = smoothstep(0.0, 1.0, ctx.phase() / 1.4);
    let into = 10.0 + 50.0 * (1.0 - k);
    ctx.windows = (into - 30.0, 30.0 - into);
    let z = 2.0 * zoom(ctx);
    let (_, sh) = ctx.screen;
    let origin = (0.0, sh - ctx.size().1 / z);
    shot(ctx, origin, z);
    if square {
        ctx.say("as round corners show it");
    }
}

pub(super) fn corners(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, _) = shot(ctx, (0.0, 0.0), z);
    let r = ctx.c.corners.radius;
    ghost(ctx, v.p(r, r), r * z, (-1.0, -1.0));
    ctx.say("over everything on the monitor");
}
