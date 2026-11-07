use renderer::shapes::{Neck, Wave};
use renderer::{Liquid, Point, Rgba};

use super::marks::{dashes, pointer};
use super::{Ctx, View};
use crate::liquid;
use crate::motion::{Spring, smoothstep};
use crate::panel::Orientation;
use crate::settings::layout::rect;
use crate::settings::pages::largest;
use crate::widgets::Align;

/// The panel on its journey, as wide as panels are for their size, which
/// sets how thick its neck of goo is.
const OFF: (f32, f32) = (340.0, 150.0);

/// How long the journey takes, which every motion's demo loops on, and its
/// moments: the panel grows out of the bar at `POP`, the hand pulls it
/// from `PULL` for `PULL_FOR` seconds and lets go at `LET_GO`, and it folds
/// away at `FOLD`.
pub(super) const JOURNEY: f32 = 3.4;
const POP: f32 = 0.15;
const PULL: f32 = 0.9;
const PULL_FOR: f32 = 0.7;
const LET_GO: f32 = 1.9;
const FOLD: f32 = 2.3;
/// How far past the neck's breaking the hand pulls, and the farthest it
/// breaks that the stage has room for: the distance slider's most.
const BEYOND: f32 = 50.0;
const FARTHEST: f32 = 300.0;
const STEP: f32 = 1.0 / 120.0;

/// A panel off the bar, `card` on the stage, and the bar along the top of
/// the stage, `edge` down, drawn as one liquid with `neck` and `wave`, as
/// [`liquid::draw`] draws them: the line, then the fill a border in.
fn goo(
    ctx: &mut Ctx,
    v: View,
    edge: f32,
    card: [Point; 2],
    neck: Option<Neck>,
    wave: Option<Wave>,
) {
    let c = ctx.c.clone();
    let s = v.s;
    let [mut p0, p1] = card;
    let radii = c
        .panel
        .radius
        .map(|r| (r * s).min((p1.x - p0.x).min(p1.y - p0.y) / 2.0));
    // At the edge, its corners there hide in it, as a hanging card's do, so
    // that only its free corners show.
    let off = p0.y - edge;
    let into = largest(radii) + c.border * s + 1.0;
    p0.y -= into * (1.0 - smoothstep(0.0, 12.0, off));
    let b = c.border * s;
    let blend = c.panel.inverse_radius * s;
    let [a, z] = ctx.stage;
    let shape = |inset: f32, color: Rgba| Liquid {
        p0: Point::new(p0.x + inset, p0.y + inset),
        p1: Point::new(p1.x - inset, p1.y - inset),
        radii: radii.map(|r| (r - inset).max(0.0)),
        normal: Point::new(0.0, 1.0),
        offset: edge - inset,
        blend: blend + inset,
        wave,
        bulge: None,
        neck: neck.map(|n| Neck {
            radius: n.radius - inset,
            blend: n.blend + inset,
            ..n
        }),
        extent: Liquid::ENDLESS,
        bounds: [a, z],
        color,
    };
    if b > 0.0 {
        let line = ctx.line();
        ctx.push(shape(0.0, line));
    }
    let fill = ctx.fill();
    ctx.push(shape(b, fill));
}

/// The stage for the motions: the bar, as thick as it is set, along its
/// top, and the room under it for a panel `reach` out of it, in logical
/// pixels on the monitor.
fn track(ctx: &mut Ctx, reach: f32) -> (View, f32) {
    let t = ctx.c.bar.thickness;
    let v = ctx.strip(t + reach + OFF.1 + 24.0, OFF.0 + 120.0);
    ctx.backdrop();
    (v, t)
}

/// A neck of goo from the bar's edge at `edge` to a panel's side at `top`,
/// `x` across, `det` of the way to where it breaks, for a panel `wide`
/// across, as [`liquid::draw`] makes it.
fn neck(ctx: &Ctx, x: f32, (edge, top): (f32, f32), det: f32, wide: f32) -> Neck {
    let ring = wide * 0.2 * ctx.c.animation.detaching.thickness;
    let (radius, blend) = liquid::goo(ring, det);
    Neck {
        from: Point::new(x, edge),
        to: Point::new(x, top),
        radius,
        blend,
        short: liquid::SHORT,
    }
}

/// A panel pulled `off` out of the bar on the stage of [`track`], its box
/// `card` on the monitor, its middle `x` across, with a neck while it is
/// `held` and waves `since` seconds after the neck broke. Returns where its
/// grip is.
fn off_bar(
    ctx: &mut Ctx,
    (v, t): (View, f32),
    (x, card): (f32, [Point; 2]),
    off: f32,
    held: bool,
    since: Option<f32>,
) -> Point {
    let edge = v.p(0.0, t).y;
    let card = v.rect(card);
    let distance = ctx.c.animation.detaching.distance;
    let neck = (held && off > 1.0).then(|| {
        neck(
            ctx,
            v.p(x, 0.0).x,
            (edge, card[0].y),
            off / distance,
            OFF.0 * v.s,
        )
    });
    let r = ctx.c.animation.ripples;
    let wave = since.and_then(|since| {
        liquid::wave(v.p(x, 0.0).x, since, &r).map(|w| Wave {
            amplitude: w.amplitude * v.s,
            ..w
        })
    });
    goo(ctx, v, edge, card, neck, wave);
    v.p(x, t + off + 9.0)
}

/// Where the journey is: how far the panel has grown out, how much it is
/// stretched, how far off the bar it is, where the hand is, and when the
/// neck broke.
struct Journey {
    grown: f32,
    squash: f32,
    off: f32,
    hand: f32,
    broke: Option<f32>,
}

/// The journey `p` seconds in, with every spring as the settings have it,
/// stepped as the shell steps a card. The bar holds the panel back from
/// the hand, the less the more the neck has stretched, until it breaks.
fn journey(ctx: &Ctx, p: f32) -> Journey {
    let a = ctx.c.animation;
    let d = a.detaching.distance.min(FARTHEST);
    let reach = d + BEYOND;
    let hand = |time: f32| reach * smoothstep(PULL, PULL + PULL_FOR, time);
    let (mut grow, mut off, mut squash) = (Spring::new(0.0), Spring::new(0.0), Spring::new(0.0));
    let mut broke = None;
    let mut time = 0.0;
    while time < p {
        if time >= POP {
            let (to, m) = if time < FOLD {
                (1.0, a.popout)
            } else {
                (0.0, a.fold)
            };
            grow.aim(to, m.stiffness, m.damping);
        }
        if broke.is_none() && off.value >= d {
            broke = Some(time);
        }
        let h = hand(time);
        let to = match broke {
            Some(_) => h,
            None => h - h * a.detaching.pull * (1.0 - (h / d).min(1.0)),
        };
        off.aim(to, a.drag.stiffness, a.drag.damping);
        let k = liquid::squash(off.velocity, &a.wobble);
        squash.aim(k, a.wobble.stiffness, a.wobble.damping);
        for s in [&mut grow, &mut off, &mut squash] {
            s.step(STEP);
        }
        time += STEP;
    }
    Journey {
        grown: grow.value.max(0.0),
        squash: squash.value,
        off: off.value,
        hand: hand(p),
        broke,
    }
}

/// The journey drawn as it is `p` seconds in: the bar along the stage's
/// top, the dashes where the neck breaks if `marked`, the panel, and the
/// hand pulling it, a thread from its grip while the bar holds it back.
fn draw_journey(ctx: &mut Ctx, p: f32, marked: bool) {
    let (v, t) = track(ctx, ctx.farthest.min(FARTHEST) + BEYOND);
    if marked {
        let d = ctx.c.animation.detaching.distance.min(FARTHEST);
        let line = ctx.mark(0.55);
        dashes(ctx, Orientation::Horizontal, v.p(0.0, t + d).y, line);
    }
    let j = journey(ctx, p);
    let x = ctx.size().0 / v.s / 2.0;
    // As the shell grows a card: wider as it gets deeper, and stretched
    // along its way, deeper and narrower.
    let (g, k) = (j.grown, j.squash);
    let wide = OFF.0
        * (0.3 + 0.7 * smoothstep(0.0, 0.9, g))
        * (1.0 + (g - 1.0).max(0.0) * 0.5)
        * (1.0 - 0.5 * k);
    let deep = OFF.1 * (1.0 + k) * g;
    let card = if g < 0.002 {
        // Folded away it is gone, but the waves along the bar's edge run
        // on, and only the liquid draws them: a card far up inside the bar
        // melts into it without a trace.
        rect(
            x - wide / 2.0,
            t - 3.0 * OFF.1,
            x + wide / 2.0,
            t - 2.0 * OFF.1,
        )
    } else if j.broke.is_some() {
        let mid = t + j.off + OFF.1 / 2.0;
        rect(
            x - wide / 2.0,
            mid - deep / 2.0,
            x + wide / 2.0,
            mid + deep / 2.0,
        )
    } else {
        rect(x - wide / 2.0, t + j.off, x + wide / 2.0, t + j.off + deep)
    };
    let held = j.broke.is_none() && g >= 0.002;
    let since = j.broke.map(|b| p - b);
    let grip = off_bar(ctx, (v, t), (x, card), j.off, held, since);
    contents(ctx, v.rect(card), smoothstep(0.5, 1.0, g), p);
    if (PULL..LET_GO).contains(&p) {
        let at = Point::new(grip.x, v.p(0.0, t + j.hand + 9.0).y.max(grip.y));
        if at.y > grip.y + 1.0 {
            let thread = ctx.ink(0.35);
            ctx.rect((grip.x - 0.6, grip.y), (grip.x + 0.6, at.y), thread);
        }
        pointer(ctx, at);
    }
}

/// A preset: every spring at once.
pub(super) fn feel(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), false);
    ctx.say("grows out, is pulled off the bar and folds away");
}

pub(super) fn wobble(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), false);
    if ctx.c.animation.wobble.amount == 0.0 {
        ctx.say("rigid as it moves");
    } else {
        ctx.say("stretches as it speeds, wobbles as it stops");
    }
}

pub(super) fn distance(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), true);
    ctx.say("the neck breaks at the dashes");
}

pub(super) fn hold(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), false);
    ctx.say("the bar holds it back from the hand");
}

pub(super) fn ripples(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), false);
    ctx.say("waves run along the bar as it breaks away");
}

/// What the panel holds on its journey, so that it reads as a panel: the
/// traffic's, its title, the rates down and up, and a graph of the last
/// while that moves on with `p`, faded in by `shown` as it grows out, and
/// stretched with it.
fn contents(ctx: &mut Ctx, [p0, p1]: [Point; 2], shown: f32, p: f32) {
    let (w, h) = (p1.x - p0.x, p1.y - p0.y);
    if shown <= 0.0 || w < 30.0 || h < 20.0 {
        return;
    }
    // One of the panel's pixels at its full size.
    let u = h / OFF.1;
    let pad = 16.0 * u;
    let (down, up) = (ctx.t.primary, ctx.t.secondary);
    let a = shown * ctx.fade;
    // Its text no smaller than can be read, however far the picture is
    // zoomed out, on lines that make room for it.
    let (title, rate) = ((11.0 * u).max(6.0), (17.0 * u).max(7.0));
    let mut y = p0.y + pad * 0.7;
    if h >= title + rate + 12.0 {
        y += title / 2.0;
        let at = Point::new(p0.x + pad, y);
        ctx.write(
            "Network",
            at,
            Align::Start,
            title,
            ctx.t.on_surface.alpha(0.55 * a),
        );
        let at = Point::new(p1.x - pad, y);
        ctx.write(
            "12 ms",
            at,
            Align::End,
            title,
            ctx.t.on_surface.alpha(0.4 * a),
        );
        y += title / 2.0 + 3.0 + rate / 2.0;
        let at = Point::new(p0.x + pad, y);
        ctx.write("↓ 2.4 MB/s", at, Align::Start, rate, down.alpha(a));
        let at = Point::new(p0.x + w / 2.0 + pad / 2.0, y);
        ctx.write("↑ 310 KB/s", at, Align::Start, rate, up.alpha(a));
        y += rate / 2.0 + 4.0;
    }
    let (g0, g1) = (y, p1.y - pad * 0.7);
    if g1 - g0 < 4.0 {
        return;
    }
    let n = 30;
    let step = (w - 2.0 * pad) / n as f32;
    let col = (step - 1.0).max(1.0);
    for k in 0..n {
        let f = k as f32 * 0.55 + p * 2.5;
        let d = 0.15 + 0.8 * (0.5 + 0.5 * f.sin()).powi(2);
        let u_ = 0.08 + 0.3 * (0.5 + 0.5 * (f * 1.7 + 1.0).cos());
        let x = p0.x + pad + k as f32 * step;
        let top = g1 - (g1 - g0) * d;
        ctx.rect((x, top), (x + col, g1), down.alpha(0.55 * a));
        let top = g1 - (g1 - g0) * u_;
        ctx.rect((x, top), (x + col, g1), up.alpha(0.75 * a));
    }
}
