use renderer::{Circle, Point, Rgba, Shape};

use super::Ctx;
use crate::panel::Orientation;

/// A measure from `a` to `b`, across or down, with ticks at its ends.
pub(super) fn measure(ctx: &mut Ctx, a: Point, b: Point) {
    let color = ctx.mark(1.0);
    let w = 1.5;
    let across = (b.x - a.x).abs() >= (b.y - a.y).abs();
    if (b.x - a.x).abs().max((b.y - a.y).abs()) < 1.0 {
        return;
    }
    let (s0, s1, c) = if across {
        (a.x.min(b.x), a.x.max(b.x), a.y)
    } else {
        (a.y.min(b.y), a.y.max(b.y), a.x)
    };
    let at = |along: f32, off: f32| if across { (along, off) } else { (off, along) };
    ctx.rect(at(s0, c - w / 2.0), at(s1, c + w / 2.0), color);
    for s in [s0, s1] {
        ctx.rect(at(s - w / 2.0, c - 5.0), at(s + w / 2.0, c + 5.0), color);
    }
}

/// The circle a corner `r` round follows, centred at `center`, with its
/// radius dotted toward `toward`.
pub(super) fn ghost(ctx: &mut Ctx, center: Point, r: f32, toward: (f32, f32)) {
    if r < 2.0 {
        return;
    }
    let color = ctx.mark(0.6);
    ctx.push(Circle { center, r, color }.outline(1.2, color));
    let l = toward.0.hypot(toward.1).max(1e-3);
    let (dx, dy) = (toward.0 / l, toward.1 / l);
    let n = (r / 5.0).floor() as usize;
    for k in 0..=n {
        let d = r * k as f32 / n.max(1) as f32;
        ctx.push(Circle {
            center: Point::new(center.x + dx * d, center.y + dy * d),
            r: if k == 0 { 2.2 } else { 1.0 },
            color,
        });
    }
}

/// The pointer, as a ring, while it holds what is at `at`.
pub(super) fn pointer(ctx: &mut Ctx, at: Point) {
    let color = ctx.ink(0.9);
    let ring = Circle {
        center: at,
        r: 7.0,
        color,
    };
    ctx.push(ring.outline(1.5, color));
    ctx.push(Circle {
        center: at,
        r: 2.0,
        color,
    });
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
