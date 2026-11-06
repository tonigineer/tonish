use engine::Side;
use renderer::{Fillet, Point, Rgba, RoundedRect, Scene};

use crate::hang::{self, Edges};

/// `r` cut to `clip`, with which of its sides the cut moved: left, top,
/// right, bottom.
fn cut([a, b]: [Point; 2], [c0, c1]: [Point; 2]) -> Option<([Point; 2], [bool; 4])> {
    let q = [
        Point::new(a.x.max(c0.x), a.y.max(c0.y)),
        Point::new(b.x.min(c1.x), b.y.min(c1.y)),
    ];
    (q[1].x - q[0].x > 0.01 && q[1].y - q[0].y > 0.01)
        .then_some((q, [a.x < c0.x, a.y < c0.y, b.x > c1.x, b.y > c1.y]))
}

/// A rounded box cut to `clip`, square where it is cut, as a surface's edge
/// cuts what runs on past it. Only the stage clips the pictures, and the
/// renderer has no clip of its own for these shapes.
pub(super) fn rounded(
    scene: &mut Scene,
    clip: [Point; 2],
    r: [Point; 2],
    radii: [f32; 4],
    color: Rgba,
) {
    let Some(([p0, p1], [left, top, right, bottom])) = cut(r, clip) else {
        return;
    };
    let mut radii = radii;
    for (cut, corners) in [
        (left, [0, 3]),
        (top, [0, 1]),
        (right, [1, 2]),
        (bottom, [2, 3]),
    ] {
        if cut {
            for i in corners {
                radii[i] = 0.0;
            }
        }
    }
    let most = (p1.x - p0.x).min(p1.y - p0.y) / 2.0;
    scene.push(RoundedRect {
        p0,
        p1,
        radii: radii.map(|r| r.min(most)),
        color,
    });
}

/// A concave corner cut to `clip`, which is exact: it is a box with a
/// circle taken out.
pub(super) fn fillet(scene: &mut Scene, clip: [Point; 2], f: Fillet) {
    if let Some(([p0, p1], _)) = cut([f.p0, f.p1], clip) {
        scene.push(Fillet { p0, p1, ..f });
    }
}

/// Whether a circle `r` round at `at` lies inside `clip`.
pub(super) fn inside([c0, c1]: [Point; 2], at: Point, r: f32) -> bool {
    at.x - r >= c0.x && at.y - r >= c0.y && at.x + r <= c1.x && at.y + r <= c1.y
}

pub(super) fn contains_box([c0, c1]: [Point; 2], [a, b]: [Point; 2]) -> bool {
    a.x >= c0.x && a.y >= c0.y && b.x <= c1.x && b.y <= c1.y
}

/// As [`hang::draw`] draws the bar and the panels, but
/// square at its edge rather than reaching past it, which a surface clips
/// on the monitor, and cut to `clip`: the fill reaches `cover` past the
/// edge, over the line of what the rectangle hangs from, and no further.
pub(super) fn hung(
    scene: &mut Scene,
    clip: [Point; 2],
    [p0, p1]: [Point; 2],
    side: Side,
    hangs: bool,
    e: Edges,
    cover: f32,
    (fill, line): (Rgba, Rgba),
) {
    let mut radii = e.radii;
    if hangs {
        for i in hang::near(side) {
            radii[i] = 0.0;
        }
    }
    let b = e.border;
    let (mut q0, mut q1) = (
        Point::new(p0.x + b, p0.y + b),
        Point::new(p1.x - b, p1.y - b),
    );
    if hangs {
        match side {
            Side::Below => q0.y = p0.y - cover,
            Side::Above => q1.y = p1.y + cover,
            Side::Right => q0.x = p0.x - cover,
            Side::Left => q1.x = p1.x + cover,
        }
    }
    // Where the stage cuts it, the line goes with what runs on past it.
    let [c0, c1] = clip;
    let (q0, q1) = (
        Point::new(
            if p0.x < c0.x { p0.x } else { q0.x },
            if p0.y < c0.y { p0.y } else { q0.y },
        ),
        Point::new(
            if p1.x > c1.x { p1.x } else { q1.x },
            if p1.y > c1.y { p1.y } else { q1.y },
        ),
    );
    let curved = hangs && e.inverse_radius > 0.0;
    if b > 0.0 {
        rounded(scene, clip, [p0, p1], radii, line);
        if curved {
            curves(
                scene,
                clip,
                [p0, p1],
                side,
                (e.inverse_radius, 0.0, 0.0),
                line,
            );
        }
    }
    if q1.x > q0.x && q1.y > q0.y {
        rounded(scene, clip, [q0, q1], radii.map(|r| (r - b).max(0.0)), fill);
    }
    if curved {
        curves(
            scene,
            clip,
            [p0, p1],
            side,
            (e.inverse_radius, b, cover),
            fill,
        );
    }
}

/// The concave corners of [`hung`] `r` round, as `hang` draws them, grown
/// by `grow` for the fill and reaching no more than `past` beyond the edge,
/// cut to `clip`.
fn curves(
    scene: &mut Scene,
    clip: [Point; 2],
    [p0, p1]: [Point; 2],
    side: Side,
    (r, grow, past): (f32, f32, f32),
    color: Rgba,
) {
    let (edge, start, end) = match side {
        Side::Below => (p0.y, p0.x, p1.x),
        Side::Above => (p1.y, p0.x, p1.x),
        Side::Right => (p0.x, p0.y, p1.y),
        Side::Left => (p1.x, p0.y, p1.y),
    };
    let at = |along: f32, across: f32| match side {
        Side::Below => Point::new(along, edge + across),
        Side::Above => Point::new(along, edge - across),
        Side::Right => Point::new(edge + across, along),
        Side::Left => Point::new(edge - across, along),
    };
    let reach = grow.min(past);
    for (from, to, centre) in [
        (start - r, start + grow, start - r),
        (end - grow, end + r, end + r),
    ] {
        let (a, b) = (at(from, -reach), at(to, r));
        let f = Fillet {
            p0: Point::new(a.x.min(b.x), a.y.min(b.y)),
            p1: Point::new(a.x.max(b.x), a.y.max(b.y)),
            center: at(centre, r),
            r: r + grow,
            color,
        };
        fillet(scene, clip, f);
    }
}

/// What lies outside the curve of a corner `r` round at `corner`, `toward`
/// pointing into the monitor, as [`frame::corner`](crate::frame::corner).
pub(super) fn corner_fillet(corner: Point, toward: (f32, f32), r: f32, color: Rgba) -> Fillet {
    let far = Point::new(corner.x + toward.0 * r, corner.y + toward.1 * r);
    Fillet {
        p0: Point::new(corner.x.min(far.x), corner.y.min(far.y)),
        p1: Point::new(corner.x.max(far.x), corner.y.max(far.y)),
        center: far,
        r,
        color,
    }
}
