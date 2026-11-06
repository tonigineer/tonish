use renderer::{Point, RoundedRect};

use super::marks::pointer;
use super::{Ctx, SMALL};
use crate::looks::{self, Ink};
use crate::motion::smoothstep;
use crate::settings::pages::look;
use crate::widgets::Align;

fn label(ctx: &mut Ctx, text: &str, x: f32, y: f32) {
    let ink = ctx.ink(0.85);
    ctx.write(text, Point::new(x, y), Align::Start, 12.0, ink);
}

/// Which beat of `every` seconds it is, for a control that changes at
/// each, as a click changes it, rather than gliding.
fn beat(ctx: &Ctx, every: f32) -> usize {
    (ctx.phase() / every) as usize
}

pub(super) fn family(ctx: &mut Ctx) {
    ctx.ground();
    let l = look(&ctx.at.value).unwrap_or_default();
    let c = Ink::new(&ctx.t, ctx.fade);
    let [a, b] = ctx.stage;
    let half = ((b.x - a.x) / 2.0 - 10.0).min(190.0);
    let (x0, x1) = ((a.x + b.x) / 2.0 - half, (a.x + b.x) / 2.0 + half);
    let y = (a.y + b.y) / 2.0 - 44.0;
    let group = ctx.ink(0.035);
    ctx.push(RoundedRect {
        p0: Point::new(x0, y - 26.0),
        p1: Point::new(x1, y + 3.0 * 34.0 - 8.0),
        radii: [10.0; 4],
        color: group,
    });
    let p = ctx.phase();
    let share = 0.5 + 0.35 * (p * 3.5).sin();
    label(ctx, "Thickness", x0 + 14.0, y);
    looks::slider(
        ctx.scene,
        l,
        Point::new(x0 + 132.0, y - looks::SLIDER / 2.0),
        x1 - x0 - 146.0,
        share,
        true,
        false,
        c,
    );
    let on = beat(ctx, 0.6) % 2 == 1;
    label(ctx, "Show", x0 + 14.0, y + 34.0);
    let (tw, th) = looks::TOGGLE;
    looks::toggle(
        ctx.scene,
        ctx.pen,
        l,
        Point::new(x1 - 14.0 - tw, y + 34.0 - th / 2.0),
        on,
        false,
        c,
    );
    let chosen = beat(ctx, 0.6) % 3;
    label(ctx, "Format", x0 + 14.0, y + 68.0);
    looks::choice(
        ctx.scene,
        ctx.pen,
        l,
        Point::new(x1 - 14.0 - 3.0 * 66.0, y + 68.0 - looks::CHOICE / 2.0),
        3.0 * 66.0,
        &["24 h", "12 h", "Seconds"],
        Some(chosen),
        None,
        c,
    );
    ctx.say("sliders, toggles and choices alike");
}

pub(super) fn slider(ctx: &mut Ctx) {
    ctx.ground();
    let l = look(&ctx.at.value).unwrap_or_default();
    let c = Ink::new(&ctx.t, ctx.fade);
    let [a, b] = ctx.stage;
    let w = ((b.x - a.x) * 0.6).min(360.0);
    let x0 = (a.x + b.x - w) / 2.0;
    let y = (a.y + b.y) / 2.0;
    let p = ctx.phase();
    let share = 0.5 + 0.38 * (p * 3.0).sin();
    let held = p > 0.2;
    looks::slider(
        ctx.scene,
        l,
        Point::new(x0, y - looks::SLIDER / 2.0),
        w,
        share,
        true,
        held,
        c,
    );
    pointer(ctx, Point::new(x0 + w * share, y + 24.0));
}

pub(super) fn toggle(ctx: &mut Ctx) {
    ctx.ground();
    let l = look(&ctx.at.value).unwrap_or_default();
    let c = Ink::new(&ctx.t, ctx.fade);
    let [a, b] = ctx.stage;
    let (tw, th) = looks::TOGGLE;
    let y = (a.y + b.y) / 2.0;
    let x = (a.x + b.x) / 2.0;
    let on = beat(ctx, 0.45) % 2 == 1;
    looks::toggle(
        ctx.scene,
        ctx.pen,
        l,
        Point::new(x - tw / 2.0, y - th / 2.0),
        on,
        true,
        c,
    );
    for (dx, on) in [(-90.0, false), (90.0, true)] {
        looks::toggle(
            ctx.scene,
            ctx.pen,
            l,
            Point::new(x + dx - tw / 2.0, y - th / 2.0),
            on,
            false,
            c,
        );
    }
    let quiet = ctx.ink(0.45);
    ctx.write(
        "off",
        Point::new(x - 90.0, y + 26.0),
        Align::Middle,
        SMALL,
        quiet,
    );
    ctx.write(
        "on",
        Point::new(x + 90.0, y + 26.0),
        Align::Middle,
        SMALL,
        quiet,
    );
    // Down onto the toggle at each beat, and up off it between.
    let lift = 1.0 - (std::f32::consts::PI * ctx.phase() / 0.45).sin().abs();
    pointer(ctx, Point::new(x + 4.0, y + 4.0 + 18.0 * lift));
}

pub(super) fn choice(ctx: &mut Ctx) {
    ctx.ground();
    let l = look(&ctx.at.value).unwrap_or_default();
    let c = Ink::new(&ctx.t, ctx.fade);
    let [a, b] = ctx.stage;
    let w = 3.0 * 78.0;
    let x0 = (a.x + b.x - w) / 2.0;
    let y = (a.y + b.y) / 2.0;
    let chosen = beat(ctx, 0.45) % 3;
    let hover = (chosen + 1) % 3;
    looks::choice(
        ctx.scene,
        ctx.pen,
        l,
        Point::new(x0, y - looks::CHOICE / 2.0),
        w,
        &["24 h", "12 h", "Seconds"],
        Some(chosen),
        Some(hover),
        c,
    );
    // On its way to the next option, which it picks at the beat.
    let k = smoothstep(0.1, 0.4, ctx.phase() % 0.45);
    let along = chosen as f32 + k * (hover as f32 - chosen as f32);
    pointer(ctx, Point::new(x0 + w / 3.0 * (along + 0.5), y + 24.0));
}
