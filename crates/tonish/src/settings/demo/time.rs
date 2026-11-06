use renderer::Point;

use super::marks::pointer;
use super::monitor::{Laid, bar_shot, panel, shot, zoom};
use super::motion::sprung;
use super::{Ctx, View};
use crate::fonts;
use crate::motion::smoothstep;
use crate::widgets::{Align, clock};

pub(super) fn clock(ctx: &mut Ctx) {
    // The clock's end of the bar, a little larger than the others.
    let z = 1.4 * zoom(ctx);
    bar_shot(ctx, z, true);
    ctx.say(ctx.c.clock.format.clone());
}

/// The clock's end of the bar, as [`clock()`] shows it, as much larger or
/// smaller than on the panel as the scale shown makes it.
pub(super) fn scale(ctx: &mut Ctx) {
    let z = 1.4 * zoom(ctx) * ctx.grown;
    bar_shot(ctx, z, true);
    let t = ctx.c.bar.thickness;
    let px = (t * ctx.c.scale).round();
    ctx.say(format!("the bar's {t} pixels take {px} on the monitor"));
}

/// The clock's end of the bar, as [`clock()`] shows it, in the font shown.
pub(super) fn font(ctx: &mut Ctx) {
    let z = 1.4 * zoom(ctx);
    bar_shot(ctx, z, true);
    let f = &ctx.c.font;
    let family = fonts::shows(&f.family).unwrap_or_else(|_| f.family.clone());
    ctx.say(format!("{family}, {} px, weight {}", f.size, f.weight));
}

/// Where the clock is on the bar of `l`, on the monitor, as [`shot`]
/// draws it, and how long its text is now.
fn clock_at(ctx: &mut Ctx, l: &Laid) -> (Point, f32) {
    let text = ctx.clock(&ctx.c.clock.format.clone());
    let w = ctx.pen.width(&text, ctx.c.font.size);
    let [_, b1] = l.bar;
    let middle = Point::new(b1.x - 16.0 - w / 2.0, (l.bar[0].y + b1.y) / 2.0);
    (middle, w)
}

/// A click on the clock, which a panel grows out of under it, `size` large
/// on the monitor, with `lines` of `template` in it, the first large: the
/// panel cut by the stage, or the hover's small card.
fn clock_card(ctx: &mut Ctx, (v, l): (View, &Laid), size: (f32, f32), template: &str, grow: f32) {
    let (clock, _) = clock_at(ctx, l);
    let along = (clock.x - size.0 / 2.0).min(l.bar[1].x - size.0 - 8.0);
    let depth = size.1 * grow.max(0.0);
    if depth < 2.0 {
        return;
    }
    let card = panel(ctx, v, l, (along, size.0), depth);
    let text = ctx.clock(template);
    let fade = smoothstep(0.6, 1.0, grow);
    let x = v.p((card[0].x + card[1].x) / 2.0, 0.0).x;
    let mut y = card[0].y;
    let big = template.contains('\n');
    for (k, line) in text.lines().enumerate() {
        let em = ctx.c.font.size;
        let size = if big && k == 0 {
            30.0 * em / crate::fonts::SHIPPED
        } else {
            em
        };
        y += if k == 0 {
            size / 2.0 + 12.0
        } else {
            size / 2.0 + 14.0
        };
        let at = Point::new(x, v.p(0.0, y).y);
        let ink = ctx.ink(if k == 0 { 0.95 } else { 0.7 } * fade);
        ctx.write_inside(line, at, Align::Middle, size * v.s, ink);
        y += size / 2.0;
    }
}

pub(super) fn clock_panel(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, _) = bar_shot(ctx, z, true);
    // Clicked a moment in, the panel grows out of the bar.
    let p = ctx.phase();
    let grow = sprung(0.0, 1.0, ctx.c.animation.popout, p - 0.3);
    let (clock, _) = clock_at(ctx, &l);
    if p < 0.6 {
        pointer(ctx, v.p(clock.x, clock.y));
    }
    let template = ctx.c.clock.panel.clone();
    clock_card(ctx, (v, &l), clock::PANEL, &template, grow);
    ctx.say("above the month");
}

pub(super) fn clock_hover(ctx: &mut Ctx) {
    let z = zoom(ctx);
    let (v, l, _) = bar_shot(ctx, z, true);
    // The pointer comes onto the clock and rests there, and the hover drops
    // out of the bar half a second later, and folds as the pointer leaves.
    let p = ctx.phase();
    let a = ctx.c.animation;
    let (clock, _) = clock_at(ctx, &l);
    let come = smoothstep(0.0, 0.4, p);
    let leave = smoothstep(1.8, 2.1, p);
    // From the left, where the bar's middle is, and back that way.
    let at = Point::new(
        clock.x - 70.0 * (1.0 - come) - 70.0 * leave,
        clock.y + 20.0 * (1.0 - come) + 20.0 * leave,
    );
    let template = ctx.c.clock.hover.clone();
    if template.trim().is_empty() {
        ctx.say("nothing");
    } else {
        let grow = if p < 1.8 {
            sprung(0.0, 1.0, a.popout, p - 0.9)
        } else {
            sprung(1.0, 0.0, a.fold, p - 1.8)
        };
        let text = ctx.clock(&template);
        let w = ctx.pen.width(&text, ctx.c.font.size);
        clock_card(ctx, (v, &l), (w + 32.0, 35.0), &template, grow);
    }
    pointer(ctx, v.p(at.x, at.y));
}

pub(super) fn hud(ctx: &mut Ctx) {
    let z = zoom(ctx);
    shot(ctx, (0.0, 0.0), z);
    if ctx.c.hud.show {
        ctx.say("frames a second, frame times, CPU and memory");
    }
}
