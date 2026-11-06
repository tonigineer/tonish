use engine::Side;
use renderer::shapes::{Neck, Wave};
use renderer::{Liquid, Point, Rgba, RoundedRect, Shape};

use super::clip::hung;
use super::marks::{dashes, pointer};
use super::monitor::zoom;
use super::{Ctx, View};
use crate::config::Motion;
use crate::hang::Edges;
use crate::liquid;
use crate::motion::{Spring, smoothstep};
use crate::panel::Orientation;
use crate::settings::layout::rect;
use crate::settings::pages::largest;

/// A panel to wobble, and one pulled off the bar, as wide as panels are for
/// their size, which sets how thick their neck of goo is.
const CARD: (f32, f32) = (112.0, 96.0);
const OFF: (f32, f32) = (360.0, 110.0);

/// A spring from `from` to `to` with `motion`, `t` seconds after it set
/// off, stepped as a frame steps the shell's.
pub(super) fn sprung(from: f32, to: f32, motion: Motion, t: f32) -> f32 {
    let mut s = Spring::new(from);
    s.aim(to, motion.stiffness, motion.damping);
    let mut left = t.max(0.0);
    while left > 0.0 {
        s.step(STEP.min(left));
        left -= STEP;
    }
    s.value
}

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

/// A panel pulled `off` out of the bar on the stage of [`track`], with a
/// neck while it holds and waves `since` seconds after it broke.
fn pulled(ctx: &mut Ctx, v: View, t: f32, off: f32, held: bool, since: Option<f32>) -> Point {
    let x = ctx.size().0 / v.s / 2.0;
    let card = rect(x - OFF.0 / 2.0, t + off, x + OFF.0 / 2.0, t + off + OFF.1);
    off_bar(ctx, (v, t), (x, card), off, held, since)
}

/// As [`pulled`], with the panel's box `card` on the monitor, its middle
/// `x` across. Returns where its grip is.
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

/// How far a pull `p` seconds in has gone: from 0 at `start` out to
/// `reach` over `out` seconds, resting there until `back`, and home again
/// over `home` seconds.
fn out_and_back(p: f32, reach: f32, (start, out, back, home): (f32, f32, f32, f32)) -> f32 {
    if p < start {
        0.0
    } else if p < start + out {
        reach * smoothstep(start, start + out, p)
    } else if p < back {
        reach
    } else {
        reach * (1.0 - smoothstep(back, back + home, p))
    }
}

/// Whether the neck joins the panel to the bar: until it breaks, and again
/// as the panel is let go back into the bar.
fn holds(unbroken: bool, p: f32, back: f32, off: f32) -> bool {
    unbroken || (p >= back && off < 8.0)
}

/// When a pull that eases from 0 out to `reach` over `secs` seconds first
/// gets `to` out.
fn reaching(reach: f32, secs: f32, to: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if reach * smoothstep(0.0, 1.0, mid) < to {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi * secs
}

pub(super) fn distance(ctx: &mut Ctx) {
    let d = ctx.c.animation.detaching.distance;
    let (v, t) = track(ctx, 300.0 + 40.0);
    let reach = d + 40.0;
    let p = ctx.phase();
    let (start, out, back) = (0.3, 1.6, 2.6);
    let off = out_and_back(p, reach, (start, out, back, 0.8));
    let broke = start + reaching(reach, out, d);
    let held = holds(p < broke, p, back, off);
    let since = (p >= broke && p < back + 0.8).then_some(p - broke);
    let line = ctx.mark(0.55);
    dashes(ctx, Orientation::Horizontal, v.p(0.0, t + d).y, line);
    let grip = pulled(ctx, v, t, off, held, since);
    if (start..back).contains(&p) {
        pointer(ctx, grip);
    }
    ctx.say("the neck breaks at the dashes");
}

pub(super) fn hold(ctx: &mut Ctx) {
    let a = ctx.c.animation.detaching;
    let d = a.distance.min(220.0);
    let (v, t) = track(ctx, 260.0);
    let reach = d + 40.0;
    let p = ctx.phase();
    let (start, out, back) = (0.3, 1.8, 2.5);
    let hand = if (start..start + out).contains(&p) {
        reach * (p - start) / out
    } else {
        out_and_back(p, reach, (start, out, back, 0.6))
    };
    // The bar holds it back as it holds a card, the less the more the neck
    // has stretched.
    let broke = hand >= d || p >= start + out;
    let off = if broke {
        hand
    } else {
        hand - hand * a.pull * (1.0 - (hand / d).min(1.0))
    };
    let held = holds(!broke, p, back, off);
    let since = (p >= start && broke && p < back).then(|| p - (start + out * d / reach));
    let grip = pulled(ctx, v, t, off, held, since);
    if (start..back).contains(&p) {
        let hand = v.p(0.0, t + hand + 9.0);
        let at = Point::new(grip.x, hand.y);
        let band = ctx.ink(0.35);
        if at.y > grip.y + 1.0 {
            ctx.rect((grip.x - 0.6, grip.y), (grip.x + 0.6, at.y), band);
        }
        pointer(ctx, at);
    }
    ctx.say("the bar holds the panel back");
}

pub(super) fn ripples(ctx: &mut Ctx) {
    let d = ctx.c.animation.detaching.distance.min(160.0);
    let (v, t) = track(ctx, 200.0);
    let p = ctx.phase();
    let (start, out, back) = (0.2, 0.35, 2.0);
    let reach = d + 30.0;
    let off = out_and_back(p, reach, (start, out, back, 0.5));
    let broke = start + reaching(reach, out, d);
    let held = holds(p < broke, p, back, off);
    let since = (p >= broke).then_some(p - broke);
    pulled(ctx, v, t, off, held, since);
    ctx.say("as it leaves the bar");
}

/// A panel's whole way with every spring as a preset sets them: it grows
/// out of the bar, is pulled off it, stretching as it goes and wobbling as
/// it stops, and folds away, stepped as the shell steps a card.
pub(super) fn feel(ctx: &mut Ctx) {
    let a = ctx.c.animation;
    let d = a.detaching.distance.min(250.0);
    let reach = d + 50.0;
    let (v, t) = track(ctx, 300.0);
    let p = ctx.phase();
    let (pop, pull, letgo, fold) = (0.15, 1.0, 1.9, 2.3);
    let hand = |time: f32| reach * smoothstep(pull, pull + 0.5, time);
    let (mut grow, mut off, mut squash) = (Spring::new(0.0), Spring::new(0.0), Spring::new(0.0));
    let mut broke = None;
    let mut time = 0.0;
    while time < p {
        if time >= pop {
            let (to, m) = if time < fold {
                (1.0, a.popout)
            } else {
                (0.0, a.fold)
            };
            grow.aim(to, m.stiffness, m.damping);
        }
        if broke.is_none() && off.value >= d {
            broke = Some(time);
        }
        // Held back by the bar until the neck breaks, as in [`hold`].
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
    let (g, k, off) = (grow.value.max(0.0), squash.value, off.value);
    let x = ctx.size().0 / v.s / 2.0;
    // As the shell grows a card: wider as it gets deeper, and stretched
    // along its way, deeper and narrower.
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
    } else if broke.is_some() {
        let mid = t + off + OFF.1 / 2.0;
        rect(
            x - wide / 2.0,
            mid - deep / 2.0,
            x + wide / 2.0,
            mid + deep / 2.0,
        )
    } else {
        rect(x - wide / 2.0, t + off, x + wide / 2.0, t + off + deep)
    };
    let held = broke.is_none() && g >= 0.002;
    let grip = off_bar(ctx, (v, t), (x, card), off, held, broke.map(|b| p - b));
    if (pull..letgo).contains(&p) {
        pointer(ctx, grip);
    }
    ctx.say("grows out, is pulled off and folds away");
}

/// The bar along the stage's top, running on past both its sides, for the
/// motions, which happen under it. Returns how thick it is, on the monitor.
fn top_bar(ctx: &mut Ctx, v: View) -> f32 {
    let t = ctx.c.bar.thickness;
    let (w, _) = ctx.size();
    let e = Edges {
        radii: [0.0; 4],
        inverse_radius: 0.0,
        border: ctx.c.border * v.s,
    };
    let r = [
        Point::new(v.o.x - 10.0, v.o.y),
        Point::new(v.o.x + w + 10.0, v.o.y + t * v.s),
    ];
    let colors = (ctx.fill(), ctx.line());
    hung(ctx.scene, ctx.stage, r, Side::Below, false, e, 0.0, colors);
    t
}

pub(super) fn wobble(ctx: &mut Ctx) {
    let a = ctx.c.animation;
    let (w, _) = ctx.size();
    let v = ctx.strip(360.0, 2.0 * (60.0 + 1.3 * CARD.0) + 120.0);
    ctx.backdrop();
    let t = top_bar(ctx, v);
    let real_w = w / v.s;
    let (left, right) = (40.0 + CARD.0, real_w - 40.0 - CARD.0);
    // Dragged one way and back, as the shell steps it: its squash follows
    // its speed on the wobble's spring.
    let mut x = Spring::new(left);
    let mut sq = Spring::new(0.0);
    let mut time = 0.0;
    while time < ctx.phase() {
        let to = if time < 1.2 { right } else { left };
        x.aim(to, a.drag.stiffness, a.drag.damping);
        let squash = liquid::squash(x.velocity, &a.wobble);
        sq.aim(squash, a.wobble.stiffness, a.wobble.damping);
        x.step(STEP);
        sq.step(STEP);
        time += STEP;
    }
    let k = sq.value;
    let (cw, ch) = (CARD.0 * 1.3 * (1.0 + k), CARD.1 * 1.3 * (1.0 - 0.5 * k));
    let y = (t + 360.0) / 2.0 + 6.0;
    let card = v.rect(rect(
        x.value - cw / 2.0,
        y - ch / 2.0,
        x.value + cw / 2.0,
        y + ch / 2.0,
    ));
    let c = ctx.c.clone();
    let radii = c
        .panel
        .radius
        .map(|r| (r * v.s).min((card[1].y - card[0].y) / 2.0));
    let b = c.border * v.s;
    let (fill, line) = (ctx.fill(), ctx.line());
    if b > 0.0 {
        ctx.push(RoundedRect {
            p0: card[0],
            p1: card[1],
            radii,
            color: line,
        });
    }
    ctx.push(RoundedRect {
        p0: Point::new(card[0].x + b, card[0].y + b),
        p1: Point::new(card[1].x - b, card[1].y - b),
        radii: radii.map(|r| (r - b).max(0.0)),
        color: fill,
    });
    let grip = Point::new((card[0].x + card[1].x) / 2.0, card[0].y + 9.0 * v.s);
    let bar = ctx.ink(0.45);
    ctx.push(RoundedRect {
        p0: Point::new(grip.x - 15.0 * v.s, grip.y - 1.5 * v.s),
        p1: Point::new(grip.x + 15.0 * v.s, grip.y + 1.5 * v.s),
        radii: [1.5 * v.s; 4],
        color: bar,
    });
    pointer(ctx, grip);
    if c.animation.wobble.amount == 0.0 {
        ctx.say("rigid");
    } else {
        ctx.say("stretched as it speeds, wobbling as it stops");
    }
}

pub(super) fn fps(ctx: &mut Ctx) {
    ctx.backdrop();
    let (w, h) = ctx.size();
    let [a, _] = ctx.stage;
    let z = zoom(ctx);
    let t = top_bar(ctx, View { o: a, s: z }) * z;
    // Eight times slower than life, so that every frame shows.
    const SLOW: f32 = 8.0;
    let fps = ctx.number();
    let swing = 0.4 * SLOW;
    let at = |t: f32| 0.5 - 0.5 * (std::f32::consts::PI * (t / swing).min(1.0)).cos();
    let p = ctx.phase();
    let frame = if fps > 0.0 { SLOW / fps } else { 0.0 };
    let shown = |t: f32| {
        if frame > 0.0 {
            (t / frame).floor() * frame
        } else {
            t
        }
    };
    let (x0, x1) = (a.x + 50.0, a.x + w - 50.0);
    let y = a.y + (t + h) / 2.0 - 12.0;
    let ticks = ctx.ink(0.18);
    if frame > 0.0 {
        let mut t = 0.0;
        while t <= swing {
            let x = x0 + (x1 - x0) * at(t);
            ctx.rect((x - 0.6, y + 34.0), (x + 0.6, y + 46.0), ticks);
            t += frame;
        }
    } else {
        ctx.rect((x0, y + 39.4), (x1, y + 40.6), ticks);
    }
    let (fill, line) = (ctx.fill(), ctx.line());
    for (k, ghost) in [(3.0, 0.12), (2.0, 0.2), (1.0, 0.32)] {
        if frame <= 0.0 {
            break;
        }
        let x = x0 + (x1 - x0) * at(shown(p) - k * frame);
        let color = line.alpha(ghost * ctx.fade);
        let r = RoundedRect {
            p0: Point::new(x - 30.0, y - 20.0),
            p1: Point::new(x + 30.0, y + 20.0),
            radii: [8.0; 4],
            color,
        };
        ctx.push(r.outline(1.2, color));
    }
    let x = x0 + (x1 - x0) * at(shown(p));
    ctx.push(RoundedRect {
        p0: Point::new(x - 31.0, y - 21.0),
        p1: Point::new(x + 31.0, y + 21.0),
        radii: [9.0; 4],
        color: line,
    });
    ctx.push(RoundedRect {
        p0: Point::new(x - 30.0, y - 20.0),
        p1: Point::new(x + 30.0, y + 20.0),
        radii: [8.0; 4],
        color: fill,
    });
    ctx.say("eight times slower than life");
}
