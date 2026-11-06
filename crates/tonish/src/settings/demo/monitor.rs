use engine::Side;
use renderer::{Circle, Point, Rgba, Shape};

use super::clip::{corner_fillet, fillet, hung, inside, rounded};
use super::{Ctx, View};
use crate::config::Config;
use crate::hang::Edges;
use crate::liquid;
use crate::looks::mix;
use crate::panel::{Orientation, bar_edges, bar_length};
use crate::settings::layout::rect;
use crate::widgets::Align;

/// How much of the monitor every picture of it shows, from top to bottom, in
/// logical pixels, so that one setting's picture is as large as the next
/// one's: the bar, a panel hanging from it, and the room round them. Only a
/// motion that needs more room, or a length, shows more.
pub(super) const REAL: f32 = 170.0;

/// The bar on a monitor as the shell lays it out, in logical pixels on the
/// monitor.
pub(super) struct Laid {
    pub(super) bar: [Point; 2],
    pub(super) side: Side,
    pub(super) horizontal: bool,
    pub(super) hangs: bool,
    pub(super) spans: bool,
    pub(super) edges: Edges,
    /// The frame's width, 0 without a frame, and the room inside it, which
    /// a bar that spans the monitor without a gap takes a side of.
    pub(super) frame: f32,
    pub(super) inside: [Point; 2],
    /// Where windows go: clear of the bar and its gap, inside the frame.
    pub(super) free: [Point; 2],
}

/// As [`panel::layout`](crate::panel::layout) lays out the bar, and
/// [`frame::Layout`](crate::frame::Layout) the frame.
pub(super) fn lay_out(c: &Config, (sw, sh): (f32, f32)) -> Laid {
    let b = c.bar;
    let horizontal = b.orientation == Orientation::Horizontal;
    let along = b.orientation.along((sw, sh));
    let frame = if c.frame.shown() { c.frame.width } else { 0.0 };
    let inset = if b.gap > 0.0 { frame } else { 0.0 };
    let room = along - 2.0 * inset;
    let length = bar_length(&b, along, room);
    let len = length.unwrap_or(room);
    let (a0, a1) = ((along - len) / 2.0, (along + len) / 2.0);
    let (c0, c1) = (inset + b.gap, inset + b.gap + b.thickness);
    let side = if horizontal { Side::Below } else { Side::Right };
    let reserved = c1.max(frame);
    let merged = length.is_none() && b.gap == 0.0;
    let mut inside = rect(frame, frame, sw - frame, sh - frame);
    let (bar, free) = if horizontal {
        if merged {
            inside[0].y = inside[0].y.max(b.thickness);
        }
        (
            rect(a0, c0, a1, c1),
            rect(frame, reserved, sw - frame, sh - frame),
        )
    } else {
        if merged {
            inside[0].x = inside[0].x.max(b.thickness);
        }
        (
            rect(c0, a0, c1, a1),
            rect(reserved, frame, sw - frame, sh - frame),
        )
    };
    Laid {
        bar,
        side,
        horizontal,
        hangs: length.is_some() && b.gap == 0.0 && b.inverse_radius > 0.0,
        spans: length.is_none(),
        edges: bar_edges(c).fit(b.thickness, side),
        frame,
        inside,
        free,
    }
}

/// How large every picture of the monitor is: [`REAL`] from top to bottom,
/// or across on a stage taller than it is wide.
pub(super) fn zoom(ctx: &Ctx) -> f32 {
    let (w, h) = ctx.size();
    w.min(h) / REAL
}

/// Where a picture `z` times as large starts on the monitor to show the
/// bar's start a little in from the stage's side, or from the monitor's
/// corner, where the bar starts there; or with `end`, its end.
fn on_bar(ctx: &Ctx, l: &Laid, z: f32, end: bool) -> (f32, f32) {
    let (w, h) = ctx.size();
    let (sw, sh) = ctx.screen;
    let (along, room, view) = if l.horizontal {
        (if end { l.bar[1].x } else { l.bar[0].x }, sw, w / z)
    } else {
        (if end { l.bar[1].y } else { l.bar[0].y }, sh, h / z)
    };
    let start = if end {
        along - 0.7 * view
    } else {
        along - 0.3 * view
    };
    let start = start.clamp(0.0, (room - view).max(0.0));
    if l.horizontal {
        (start, 0.0)
    } else {
        (0.0, start)
    }
}

/// [`shot`] of the bar's start, or with `end` its end, `z` times as large,
/// from where [`on_bar`] puts it. Returns that place too.
pub(super) fn bar_shot(ctx: &mut Ctx, z: f32, end: bool) -> (View, Laid, (f32, f32)) {
    let l = lay_out(&ctx.c, ctx.screen);
    let origin = on_bar(ctx, &l, z, end);
    let (v, l) = shot(ctx, origin, z);
    (v, l, origin)
}

/// [`shot`] of where a panel hangs in the pictures of the panels: from the
/// middle of the bar, as the settings do from a click there, its start a
/// third of the way into the stage. Returns where along the monitor the
/// panel starts.
pub(super) fn panel_shot(ctx: &mut Ctx, z: f32) -> (View, Laid, f32) {
    let l = lay_out(&ctx.c, ctx.screen);
    let (w, _) = ctx.size();
    let [b0, b1] = l.bar;
    let along = (b0.x + b1.x) / 2.0 - 120.0;
    let (v, l) = shot(ctx, (along - 0.35 * w / z, 0.0), z);
    (v, l, along)
}

/// The monitor as the settings lay it out, `z` times as large from
/// `origin` on it at the stage's top-left corner, and cut to the stage: the
/// windows in the room the bar and the frame leave them, the frame, the bar
/// with its logo and its clock, the figures in their own demo, and the
/// monitor's round corners.
pub(super) fn shot(ctx: &mut Ctx, origin: (f32, f32), z: f32) -> (View, Laid) {
    let a = ctx.stage[0];
    let v = View {
        o: Point::new(a.x - origin.0 * z, a.y - origin.1 * z),
        s: z,
    };
    let c = ctx.c.clone();
    let (sw, sh) = ctx.screen;
    let l = lay_out(&c, ctx.screen);
    let clip = ctx.stage;
    let monitor = v.rect(rect(0.0, 0.0, sw, sh));
    let b = c.border * z;
    let (desk, fill, line) = (ctx.desk(), ctx.fill(), ctx.line());
    let shown = c.frame.shown();
    // The frame is the monitor in its colour with its inside cut out as a
    // rounded box, which gives the inside its curved corners, over its line
    // a border wider.
    if shown {
        rounded(ctx.scene, clip, monitor, [0.0; 4], ctx.faded(c.frame.color));
        let [i0, i1] = v.rect(l.inside);
        let r = (c.frame.inverse_radius * z).min((i1.x - i0.x).min(i1.y - i0.y) / 2.0);
        if b > 0.0 {
            let ring = [
                Point::new(i0.x - b, i0.y - b),
                Point::new(i1.x + b, i1.y + b),
            ];
            rounded(ctx.scene, clip, ring, [r + b; 4], line);
        }
        rounded(ctx.scene, clip, [i0, i1], [r; 4], desk);
    } else {
        rounded(ctx.scene, clip, monitor, [0.0; 4], desk);
    }
    // Windows tiled in what the bar and the frame leave them show how much
    // room those take, where that is what the setting changes; elsewhere
    // they would only crowd the picture.
    let room = matches!(
        ctx.path,
        "frame.width" | "bar.gap" | "bar.thickness" | "bar.orientation"
    );
    let [f0, f1] = if room {
        l.free
    } else {
        [Point::new(0.0, 0.0); 2]
    };
    let (dx, dy) = ctx.windows;
    let (f0, f1) = (
        Point::new(f0.x + dx, f0.y + dy),
        Point::new(f1.x + dx, f1.y + dy),
    );
    let split = f0.x + (f1.x - f0.x) * 0.58;
    let (window, title) = (ctx.window(), mix(ctx.t.surface, ctx.t.on_surface, 0.25));
    let tiles = [
        rect(f0.x + 12.0, f0.y + 12.0, split - 6.0, f1.y - 12.0),
        rect(split + 6.0, f0.y + 12.0, f1.x - 12.0, f1.y - 12.0),
    ];
    for tile in tiles.into_iter().filter(|_| room) {
        let [w0, w1] = v.rect(tile);
        let r = 10.0 * z;
        rounded(ctx.scene, clip, [w0, w1], [r; 4], window);
        let t1 = (w0.y + 28.0 * z).min(w1.y);
        let title = title.alpha(ctx.fade);
        rounded(
            ctx.scene,
            clip,
            [w0, Point::new(w1.x, t1)],
            [r, r, 0.0, 0.0],
            title,
        );
    }
    let merged = shown && l.spans && c.bar.gap == 0.0;
    let [p0, p1] = v.rect(l.bar);
    if !merged {
        let e = v.edges(l.edges);
        if shown && c.bar.gap == 0.0 {
            // In the frame's place, the bar shows where it is deeper than
            // the frame, hanging from the frame's inside edge.
            let q0 = if l.horizontal {
                Point::new(p0.x, p0.y + l.frame * z)
            } else {
                Point::new(p0.x + l.frame * z, p0.y)
            };
            if p1.x - q0.x > 0.5 && p1.y - q0.y > 0.5 {
                let e = Edges {
                    radii: e.radii.map(|r| r.min((p1.x - q0.x).min(p1.y - q0.y) / 2.0)),
                    ..e
                };
                hung(
                    ctx.scene,
                    clip,
                    [q0, p1],
                    l.side,
                    l.hangs,
                    e,
                    b,
                    (fill, line),
                );
            }
        } else {
            // As the shell draws it: past the monitor's edges by its line's
            // width where it lies on them, which cuts the line off there.
            let past = e.border;
            let (mut p0, mut p1) = (p0, p1);
            if l.spans {
                if l.horizontal {
                    (p0.x, p1.x) = (p0.x - past, p1.x + past);
                } else {
                    (p0.y, p1.y) = (p0.y - past, p1.y + past);
                }
            }
            if c.bar.gap == 0.0 && !l.hangs {
                if l.horizontal {
                    p0.y -= past;
                } else {
                    p0.x -= past;
                }
            }
            hung(
                ctx.scene,
                clip,
                [p0, p1],
                l.side,
                l.hangs,
                e,
                0.0,
                (fill, line),
            );
        }
    }
    let (logo, clock) = if l.horizontal {
        let y = (p0.y + p1.y) / 2.0;
        (
            Point::new(p0.x + 24.0 * z, y),
            Point::new(p1.x - 16.0 * z, y),
        )
    } else {
        let x = (p0.x + p1.x) / 2.0;
        (
            Point::new(x, p0.y + 24.0 * z),
            Point::new(x, p1.y - 16.0 * z),
        )
    };
    if inside(clip, logo, 10.0 * z) {
        ring_logo(ctx, logo, z);
    }
    if l.horizontal {
        let text = ctx.clock(&c.clock.format);
        let ink = ctx.ink(0.9);
        ctx.write_inside(&text, clock, Align::End, c.font.size * z, ink);
    }
    if c.hud.show && ctx.path == "hud.show" {
        figures(ctx, v, ctx.phase());
    }
    let r = c.corners.radius * z;
    if r > 0.0 {
        let color = ctx.faded(c.corners.color);
        let [m0, m1] = monitor;
        for (corner, toward) in [
            (m0, (1.0, 1.0)),
            (Point::new(m1.x, m0.y), (-1.0, 1.0)),
            (m1, (-1.0, -1.0)),
            (Point::new(m0.x, m1.y), (1.0, -1.0)),
        ] {
            fillet(ctx.scene, clip, corner_fillet(corner, toward, r, color));
        }
    }
    (v, l)
}

/// A panel hanging from the bar of `l`, from `along` on the monitor for
/// `length`, `depth` deep, cut to the stage, drawn as [`shot`] draws the bar.
pub(super) fn panel(
    ctx: &mut Ctx,
    v: View,
    l: &Laid,
    (along, length): (f32, f32),
    depth: f32,
) -> [Point; 2] {
    let c = ctx.c.clone();
    let [_, b1] = l.bar;
    let card = if l.horizontal {
        rect(along, b1.y, along + length, b1.y + depth)
    } else {
        rect(b1.x, along, b1.x + depth, along + length)
    };
    let e = liquid::Look::new(&c).edges.fit(depth, l.side);
    let colors = (ctx.fill(), ctx.line());
    let b = c.border * v.s;
    hung(
        ctx.scene,
        ctx.stage,
        v.rect(card),
        l.side,
        true,
        v.edges(e),
        b,
        colors,
    );
    card
}

/// The logo at the bar's start, `s` times its size, as the shell draws it.
fn ring_logo(ctx: &mut Ctx, center: Point, s: f32) {
    let color = ctx.mark(1.0);
    let dot = Circle {
        center,
        r: 2.6 * s,
        color,
    };
    ctx.push(Circle { r: 8.0 * s, ..dot }.outline(2.2 * s, color));
    ctx.push(dot);
}

/// The figures in the monitor's top-left corner, where `hud` draws them,
/// their graph running on with `time`.
fn figures(ctx: &mut Ctx, v: View, time: f32) {
    let clip = ctx.stage;
    let [a, b] = v.rect(rect(8.0, 8.0, 308.0, 100.0));
    let back = Rgba::from_rgb(0, 0, 0, 0.6 * ctx.fade);
    rounded(ctx.scene, clip, [a, b], [6.0 * v.s; 4], back);
    let ink = ctx.ink(0.75);
    for (k, w) in [0.55, 0.4, 0.62].into_iter().enumerate() {
        let y = a.y + (16.0 + 22.0 * k as f32) * v.s;
        let r = [
            Point::new(a.x + 10.0 * v.s, y),
            Point::new(a.x + (10.0 + 150.0 * w) * v.s, y + 7.0 * v.s),
        ];
        rounded(ctx.scene, clip, r, [0.0; 4], ink);
    }
    let mark = ctx.mark(0.9);
    for k in 0..12 {
        let x = a.x + (200.0 + 8.0 * k as f32) * v.s;
        let h = 10.0 + 9.0 * ((time * 5.0 + k as f32 * 0.9).sin() + 1.0);
        let r = [
            Point::new(x, b.y - (8.0 + h) * v.s),
            Point::new(x + 5.0 * v.s, b.y - 8.0 * v.s),
        ];
        rounded(ctx.scene, clip, r, [0.0; 4], mark);
    }
}
