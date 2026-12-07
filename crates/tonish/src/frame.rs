//! A frame along every edge of the monitor, the bar's body with it, and the
//! monitor's own corners.
//!
//! The frame and the bar are one [`Rim`]: the space between the monitor's
//! edge and a rectangle inside it, with the bar joined into it, so that
//! where they meet they curve into each other and a border runs on round
//! them. Surfaces of their own draw it in tiles, each only its own part, so
//! that no pixel is drawn twice, which a translucent colour would show, and
//! no surface is larger than its part of the frame. The bar's own surface
//! draws its part. They keep no room: thin surfaces of their own keep it for
//! windows along every edge, because a surface that keeps room is moved by
//! the room the others keep, in an order compositors differ on, while one
//! that keeps none stays where it is put. The corners are surfaces of their
//! own, just as large as a corner, on the top layer after the rest, which a
//! fullscreen window covers, or with `corners.over_fullscreen` on the
//! overlay layer, which shows over it. All of these are drawn once, and stay
//! on the CPU. The popup, on the overlay layer and made after them, lies
//! over them on sway and on Hyprland, so it lays them again over whatever it
//! draws into them, with [`corners_over`].

use engine::Side;
use renderer::shapes::Joined;
use renderer::{Fillet, Point, Rgba, Rim, Scene};

use crate::config;
use crate::hang;
use crate::landing;
use crate::liquid;
use crate::panel::Panel;
use crate::theme::Theme;

/// The frame as the settings shape it, with the border every surface
/// shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Inside its line, which lies on the windows' side of it.
    pub width: f32,
    /// Of its inside corners, inside its line.
    pub inverse_radius: f32,
    pub color: Rgba,
    pub border: f32,
    pub border_color: config::Paint,
    /// The logical pixels each of the app's takes, `scale`, at which the
    /// engine lands every surface's edges.
    pub zoom: f32,
}

impl Frame {
    /// `None` where the settings leave it out.
    pub fn new(c: &config::Config) -> Option<Self> {
        let f = c.frame;
        f.shown().then_some(Self {
            width: f.width,
            inverse_radius: f.inverse_radius,
            color: f.color,
            border: c.border,
            border_color: c.border_color,
            zoom: c.scale,
        })
    }

    /// How far its line's outside is from the monitor's edges: where the
    /// windows, the bar beside it and the cards that dock to it keep to.
    /// Without sides, it has no line along the monitor's edges, which
    /// would show as a stripe there, only round its corners, inside them.
    pub fn inner_edge(&self) -> f32 {
        if self.width > 0.0 {
            self.width + self.border
        } else {
            0.0
        }
    }

    /// The radius of its inside corners at its line's outside, which keep
    /// their centres: tighter than its `inverse_radius` by the line's width,
    /// so that the line keeps its width round them.
    pub fn inner_radius(&self) -> f32 {
        let line = self.inner_edge() - self.width;
        (self.inverse_radius - line).max(0.0)
    }
}

/// A part of the frame one surface draws, on the monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub rect: [Point; 2],
    /// In the bar's colour rather than the frame's.
    pub bar: bool,
}

/// The frame and the bar as one shape, and the tiles it is drawn in.
pub struct Layout {
    pub rim: Rim,
    /// Each on a surface of its own.
    pub tiles: Vec<Tile>,
    /// On the bar's own surface.
    pub bar: Vec<Tile>,
}

impl Layout {
    /// The bar is the first of `panels` along an edge; there is no other
    /// yet.
    pub fn new(screen: (f32, f32), f: &Frame, panels: &[Panel]) -> Self {
        let (bar, axes) = Axes::new(screen, panels);
        let Axes {
            side,
            length,
            depth,
        } = axes;
        let (sw, sh) = screen;
        let rect = |a, b| axes.rect(a, b);
        let local = |p| axes.local(p);
        // The whole shape, its line and all, which the fill lies a border
        // inside.
        let (w, ir) = (f.inner_edge(), f.inner_radius());
        let mut tiles = Vec::new();
        let mut parts = Vec::new();
        let mut inner_near = w;
        // Every corner inside the frame curves with its inverse radius:
        // where two of its sides meet, and where it meets a bar that spans
        // it. On the bar's side, a gap may take less.
        let mut near_radius = ir;
        let mut joined = None;
        let mut side_start = w;
        // The frame along the bar's edge and its corners there, unless a
        // bar that spans it takes their place.
        let mut near_side = true;
        // A shorter bar's surface, which draws its own part.
        let mut hole = None;
        if let Some(p) = bar {
            let (g, t) = (p.gap, p.depth());
            let surface = p.rect(screen);
            if p.spans() && g == 0.0 {
                // The bar is the frame along its edge, and the frame's sides
                // curve out of its far side.
                inner_near = t;
                side_start = t;
                near_side = false;
                for (a0, a1) in [(w, w + ir), (length - w - ir, length - w)] {
                    tiles.push(rect((a0, t), (a1, t + ir)));
                }
                parts.push(Tile {
                    rect: surface,
                    bar: true,
                });
            } else if p.spans() {
                // Inside the frame, the gap away from it, curving into its
                // sides at all four corners, with one radius for all of
                // them: no more than half the gap, which the near side
                // shares between the frame's corner and the bar's.
                let (near, far) = (w + g, w + g + t);
                let r = ir.min(g / 2.0);
                near_radius = r;
                near_side = false;
                tiles.push(rect((0.0, 0.0), (length, w)));
                let [p0, p1] = rect((w, near), (length - w, far));
                joined = Some(Joined {
                    p0,
                    p1,
                    radii: [0.0; 4],
                    blend: r,
                });
                // The ends of the gap, with the frame's corner above and
                // the bar's below, and the curves below the bar.
                for (a0, a1) in [(w, w + r), (length - w - r, length - w)] {
                    tiles.push(rect((a0, far), (a1, far + r)));
                    tiles.push(rect((a0, w), (a1, near)));
                }
                parts.push(Tile {
                    rect: surface,
                    bar: true,
                });
            } else {
                // Shorter than its edge: its body joined into the frame,
                // its line outside it, curving into it with its own inverse
                // radius where it hangs, beside it in the frame's colour.
                let room = p.room();
                let fill = p.fill_on(screen);
                let body = hang::grown(fill, side, p.touches(), p.edges.border);
                let outside = p.edges.outside();
                joined = Some(Joined {
                    p0: body[0],
                    p1: body[1],
                    radii: outside.radii,
                    blend: if p.hangs() {
                        outside.inverse_radius
                    } else {
                        0.0
                    },
                });
                // The bar's own colour over its fill, and the frame's beside
                // it.
                let (u0, u1) = (local(fill[0]).0, local(fill[1]).0);
                let (a0, a1) = (u0.min(u1), u0.max(u1));
                let across = [surface[0], surface[1], body[0], body[1]].map(|p| local(p).1);
                let c0 = across.into_iter().fold(f32::INFINITY, f32::min);
                let c1 = across.into_iter().fold(f32::NEG_INFINITY, f32::max);
                hole = Some(rect((a0 - room, c0), (a1 + room, c1)));
                for (from, to, bar) in [
                    (a0 - room, a0, false),
                    (a0, a1, true),
                    (a1, a1 + room, false),
                ] {
                    if to > from {
                        parts.push(Tile {
                            rect: rect((from, c0), (to, c1)),
                            bar,
                        });
                    }
                }
            }
        }
        let ends = [(w, w + ir), (length - w - ir, length - w)];
        if near_side {
            tiles.push(rect((0.0, 0.0), (length, w)));
            for (a0, a1) in ends {
                tiles.push(rect((a0, w), (a1, w + ir)));
            }
        }
        for (a0, a1) in ends {
            tiles.push(rect((a0, depth - w - ir), (a1, depth - w)));
        }
        tiles.push(rect((0.0, depth - w), (length, depth)));
        tiles.push(rect((0.0, side_start), (w, depth - w)));
        tiles.push(rect((length - w, side_start), (length, depth - w)));
        let tiles = tiles
            .into_iter()
            .flat_map(|r| hole.map_or_else(|| vec![r], |hole| minus(r, hole)))
            .map(whole)
            .filter(|[p0, p1]| p1.x > p0.x && p1.y > p0.y)
            .map(|rect| Tile { rect, bar: false })
            .collect();
        let bar = parts
            .into_iter()
            .map(|t| Tile {
                rect: whole(t.rect),
                ..t
            })
            .collect();
        // Past the monitor's edge by more than a border, so that the line
        // round the shape runs only where the frame meets what is inside it.
        let past = f.border + 2.0;
        let mut radii = [ir; 4];
        for i in hang::near(side) {
            radii[i] = near_radius;
        }
        // Its edges where the tiles' surfaces land, which the tiles are
        // clipped to and the cards hang from: an edge between two pixels of
        // the surface it is drawn on would put the line inside it partly
        // past the surface, and a card hung from the landed edge would hang
        // a fraction of a pixel off the shape's, which the line would show
        // as a step.
        let land = |p: Point| landing::point(p, f.zoom);
        let joined = joined.map(|j| Joined {
            p0: land(j.p0),
            p1: land(j.p1),
            ..j
        });
        Self {
            rim: Rim {
                outer: [Point::new(-past, -past), Point::new(sw + past, sh + past)],
                inner: rect((w, inner_near), (length - w, depth - w)).map(land),
                radii,
                joined: joined.map(|j| reach_past(j, screen, past)),
                inset: 0.0,
                stroke: 0.0,
                clip: [Point::new(0.0, 0.0), Point::new(sw, sh)],
                color: f.color,
            },
            tiles,
            bar,
        }
    }
}

/// The straight edges a card may dock to besides the bar's: the frame's
/// inside edges, or without a frame, the monitor's own, each between the
/// corners at its ends, and on the bar's side, beside the bar. The bar is
/// the first of `panels` along an edge, as for [`Layout::new`].
pub fn edges(
    screen: (f32, f32),
    f: Option<&Frame>,
    corners: f32,
    panels: &[Panel],
) -> Vec<liquid::Edge> {
    let (bar, axes) = Axes::new(screen, panels);
    let Axes { length, depth, .. } = axes;
    let at = |along, across| axes.at(along, across);
    let (w, ir, overlap) = f.map_or((0.0, 0.0, 0.0), |f| {
        (f.inner_edge(), f.inner_radius(), f.border.ceil())
    });
    let cut = cut(f, corners);
    // Where the sides across the bar's edge start, at either end of it,
    // and the stretches along the bar's side, beside the bar.
    let mut start = (cut, cut);
    let mut near = vec![(cut, length - cut)];
    if let Some(p) = bar {
        let (g, t) = (p.gap, p.depth());
        if p.spans() {
            near.clear();
            let below = match f {
                Some(_) if g > 0.0 => w + g + t + ir.min(g / 2.0),
                Some(_) => t + ir,
                None => g + t,
            };
            start = (below.max(corners), below.max(corners));
        } else {
            let [p0, p1] = p.rect(screen);
            let (u, v) = (axes.local(p0), axes.local(p1));
            let (a0, a1, reach) = (u.0.min(v.0), u.0.max(v.0), u.1.max(v.1));
            // A bar its edge runs on into is part of that one dock.
            near = if p.merges() {
                Vec::new()
            } else {
                vec![(cut, a0 - g), (a1 + g, length - cut)]
            };
            // A bar that reaches into a corner: the side starts below it.
            if a0 < cut {
                start.0 = start.0.max(reach + ir);
            }
            if a1 > length - cut {
                start.1 = start.1.max(reach + ir);
            }
        }
    }
    let edge = |from: (f32, f32), to: (f32, f32), inward: (f32, f32)| {
        let (p, q) = (at(from.0, from.1), at(to.0, to.1));
        let o = at(from.0 + inward.0, from.1 + inward.1);
        let (side, edge, straight) = if p.y == q.y {
            let side = if o.y > p.y { Side::Below } else { Side::Above };
            (side, p.y, (p.x.min(q.x), p.x.max(q.x)))
        } else {
            let side = if o.x > p.x { Side::Right } else { Side::Left };
            (side, p.x, (p.y.min(q.y), p.y.max(q.y)))
        };
        // Where the frame's shape has its edge, as `Layout` lands it.
        let edge = f.map_or(edge, |f| landing::landed(edge, f.zoom));
        liquid::Edge {
            side,
            edge,
            overlap,
            screen,
            straight,
            bar: None,
        }
    };
    let mut edges: Vec<_> = (near.into_iter())
        .map(|(a0, a1)| edge((a0, w), (a1, w), (0.0, 1.0)))
        .collect();
    edges.push(edge(
        (cut, depth - w),
        (length - cut, depth - w),
        (0.0, -1.0),
    ));
    edges.push(edge((w, start.0), (w, depth - cut), (1.0, 0.0)));
    edges.push(edge(
        (length - w, start.1),
        (length - w, depth - cut),
        (-1.0, 0.0),
    ));
    edges.retain(|e| e.straight.1 > e.straight.0);
    edges
}

/// How far in from the monitor's corners an edge along it runs straight:
/// past the frame's curved corners inside, or without a frame, past the
/// monitor's own round corners.
pub fn cut(f: Option<&Frame>, corners: f32) -> f32 {
    f.map_or(0.0, |f| f.inner_edge() + f.inner_radius())
        .max(corners)
}

/// On whole logical pixels, as surfaces are placed, the same way for every
/// edge two tiles share, so that they meet without a gap or an overlap.
fn whole([p0, p1]: [Point; 2]) -> [Point; 2] {
    [
        Point::new(p0.x.round(), p0.y.round()),
        Point::new(p1.x.round(), p1.y.round()),
    ]
}

/// What of `r` lies outside `hole`, in up to four rectangles, some of them
/// empty.
fn minus(r: [Point; 2], hole: [Point; 2]) -> Vec<[Point; 2]> {
    let ([p0, p1], [h0, h1]) = (r, hole);
    if h0.x >= p1.x || h1.x <= p0.x || h0.y >= p1.y || h1.y <= p0.y {
        return vec![r];
    }
    let (x0, x1) = (h0.x.max(p0.x), h1.x.min(p1.x));
    vec![
        [p0, Point::new(x0, p1.y)],
        [Point::new(x1, p0.y), p1],
        [Point::new(x0, p0.y), Point::new(x1, h0.y)],
        [Point::new(x0, h1.y), Point::new(x1, p1.y)],
    ]
}

/// A joined box that touches the monitor's edge reaches past it as the rim
/// does, so that no line runs along it there.
fn reach_past(mut j: Joined, (sw, sh): (f32, f32), past: f32) -> Joined {
    if j.p0.x <= 0.0 {
        j.p0.x = -past;
    }
    if j.p0.y <= 0.0 {
        j.p0.y = -past;
    }
    if j.p1.x >= sw {
        j.p1.x = sw + past;
    }
    if j.p1.y >= sh {
        j.p1.y = sh + past;
    }
    j
}

/// Along the bar's edge and across it, away from the edge, so that one
/// piece of geometry serves every side.
#[derive(Clone, Copy)]
struct Axes {
    side: Side,
    length: f32,
    depth: f32,
}

impl Axes {
    fn new(screen: (f32, f32), panels: &[Panel]) -> (Option<&Panel>, Self) {
        let bar = panels.iter().find(|p| p.along_edge());
        let side = bar.map_or(Side::Below, |p| p.side());
        let (length, depth) = liquid::along_across(side, screen);
        (
            bar,
            Self {
                side,
                length,
                depth,
            },
        )
    }

    fn at(&self, along: f32, across: f32) -> Point {
        let depth = self.depth;
        match self.side {
            Side::Below => Point::new(along, across),
            Side::Above => Point::new(along, depth - across),
            Side::Right => Point::new(across, along),
            Side::Left => Point::new(depth - across, along),
        }
    }

    fn rect(&self, (a0, c0): (f32, f32), (a1, c1): (f32, f32)) -> [Point; 2] {
        let (u, v) = (self.at(a0, c0), self.at(a1, c1));
        [
            Point::new(u.x.min(v.x), u.y.min(v.y)),
            Point::new(u.x.max(v.x), u.y.max(v.y)),
        ]
    }

    /// Along and across, of a point on the monitor.
    fn local(&self, p: Point) -> (f32, f32) {
        let depth = self.depth;
        match self.side {
            Side::Below => (p.x, p.y),
            Side::Above => (p.x, depth - p.y),
            Side::Right => (p.y, p.x),
            Side::Left => (p.y, depth - p.x),
        }
    }
}

/// The parts of `rim` within `tiles`, on a surface whose top-left corner
/// is `origin` on the monitor. With a border, a line inside the shape's edge
/// and the fill inside that.
pub fn draw(scene: &mut Scene, rim: &Rim, tiles: &[Tile], origin: Point, f: &Frame, t: &Theme) {
    // Each tile is clipped where its surface's edges land rather than
    // where the shell asked for them, which differ at a zoom: clipped at
    // the shell's edges, a sliver of each surface would stay bare, and what
    // is under it would show through as a line where two surfaces meet.
    let land = |p: Point| landing::point(p, f.zoom);
    let origin = land(origin);
    let shift = |p: Point| Point::new(p.x - origin.x, p.y - origin.y);
    let joined = rim.joined.map(|j| Joined {
        p0: shift(j.p0),
        p1: shift(j.p1),
        ..j
    });
    let base = Rim {
        outer: rim.outer.map(shift),
        inner: rim.inner.map(shift),
        joined,
        ..*rim
    };
    let (b, line) = (f.border, hang::line_color(f.border_color, t));
    for tile in tiles {
        let clip = tile.rect.map(land).map(shift);
        let color = if tile.bar {
            t.surface
        } else {
            t.or_surface(f.color)
        };
        if b > 0.0 {
            // Under an opaque fill, the line is the whole shape, which the
            // fill covers but for the line, as round a card: a band inside
            // the edge and the fill inside that would share an antialiased
            // edge, through which what is under both would show, a pixel's
            // row darker than either. A translucent fill keeps the band,
            // which would show through it otherwise.
            let (inset, stroke) = if color.a == 255 {
                (0.0, 0.0)
            } else {
                (b / 2.0, b)
            };
            scene.push(Rim {
                inset,
                stroke,
                clip,
                color: line,
                ..base
            });
        }
        scene.push(Rim {
            inset: b,
            stroke: 0.0,
            clip,
            color,
            ..base
        });
    }
}

/// The monitor's four corners, each by the way into the monitor from it.
pub const CORNERS: [(f32, f32); 4] = [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)];

/// One of the monitor's corners, on a surface `radius` square: what lies
/// outside the curve, in `color`. `toward` points from the corner into the
/// monitor.
pub fn corner(scene: &mut Scene, toward: (f32, f32), radius: f32, color: Rgba) {
    let at = corner_at(toward, (radius, radius));
    let (square, _) = corner_square(at, toward, radius);
    lay_corner(scene, at, toward, radius, square, color);
}

/// The monitor's corners over what `scene` draws into them, on a surface
/// whose top left lies at `origin` on a monitor `screen` large, both in
/// logical pixels, at `scale` physical pixels to one: at the monitor's top
/// left for the popup, which covers it, and at its bottom or its top edge
/// for the sound's line along it.
///
/// Each corner is laid over the box of what reaches into it alone: one in a
/// translucent `color` laid where the surface shows nothing would lie over
/// the corner's own surface, twice as dark. It still lies twice where what
/// the surface draws is translucent, at its soft edges: laying it once
/// there needs a blend that draws only over what is drawn already, which
/// neither the CPU rasteriser nor the GPU has.
pub fn corners_over(
    scene: &mut Scene,
    screen: (f32, f32),
    origin: (f32, f32),
    radius: f32,
    scale: f32,
    color: Rgba,
) {
    let laid: Vec<_> = (CORNERS.iter())
        .filter_map(|&toward| {
            let at = corner_at(toward, screen);
            let at = Point::new(at.x - origin.0, at.y - origin.1);
            let ([s0, s1], _) = corner_square(at, toward, radius);
            let [r0, r1] = (scene.shapes.iter())
                .map(|shape| shape.bounds())
                .filter(|[b0, b1]| b0.x < s1.x && s0.x < b1.x && b0.y < s1.y && s0.y < b1.y)
                .reduce(|[a0, a1], [b0, b1]| {
                    [
                        Point::new(a0.x.min(b0.x), a0.y.min(b0.y)),
                        Point::new(a1.x.max(b1.x), a1.y.max(b1.y)),
                    ]
                })?;
            // Out to whole pixels: an edge inside one would cover it in
            // part, and what lies under it would show through as a seam.
            let (down, up) = (
                |v: f32| (v * scale).floor() / scale,
                |v: f32| (v * scale).ceil() / scale,
            );
            let over = [
                Point::new(down(r0.x), down(r0.y)),
                Point::new(up(r1.x), up(r1.y)),
            ];
            Some((at, toward, over))
        })
        .collect();
    for (at, toward, over) in laid {
        lay_corner(scene, at, toward, radius, over, color);
    }
}

/// Where the monitor's corner that `toward` points from lies on a surface
/// `size` large that covers it from its top left.
fn corner_at(toward: (f32, f32), size: (f32, f32)) -> Point {
    Point::new(
        if toward.0 > 0.0 { 0.0 } else { size.0 },
        if toward.1 > 0.0 { 0.0 } else { size.1 },
    )
}

/// The square `radius` on a side in the monitor's corner at `at`, and its
/// far corner, the centre of the corner's curve.
fn corner_square(at: Point, toward: (f32, f32), radius: f32) -> ([Point; 2], Point) {
    let far = Point::new(at.x + toward.0 * radius, at.y + toward.1 * radius);
    let square = [
        Point::new(at.x.min(far.x), at.y.min(far.y)),
        Point::new(at.x.max(far.x), at.y.max(far.y)),
    ];
    (square, far)
}

/// What lies outside the curve of the monitor's corner at `at`, within
/// `over`, in `color`.
fn lay_corner(
    scene: &mut Scene,
    at: Point,
    toward: (f32, f32),
    radius: f32,
    over: [Point; 2],
    color: Rgba,
) {
    let ([s0, s1], center) = corner_square(at, toward, radius);
    let p0 = Point::new(s0.x.max(over[0].x), s0.y.max(over[0].y));
    let p1 = Point::new(s1.x.min(over[1].x), s1.y.min(over[1].y));
    if p0.x >= p1.x || p0.y >= p1.y {
        return;
    }
    scene.push(Fillet {
        p0,
        p1,
        center,
        r: radius,
        color,
    });
}

#[cfg(test)]
mod tests {
    use renderer::{Rect, Shape};

    use super::*;

    const BLACK: Rgba = Rgba {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };

    /// `shapes` drawn by the CPU rasteriser on a surface `size` large, in
    /// its BGRA, and the surface's width in physical pixels.
    fn pixels(shapes: &[Box<dyn Shape>], size: (f32, f32), scale: f32) -> (Vec<u8>, usize) {
        let (w, h) = ((size.0 * scale) as usize, (size.1 * scale) as usize);
        let mut px = vec![0; w * h * 4];
        renderer::cpu::draw(&mut px, w, h, scale, shapes);
        (px, w)
    }

    fn rect(p0: (f32, f32), p1: (f32, f32)) -> Rect {
        Rect {
            p0: Point::new(p0.0, p0.1),
            p1: Point::new(p1.0, p1.1),
            color: Rgba::from_hex(0xffffff, 1.0),
        }
    }

    #[test]
    fn a_corner_over_part_of_its_square_covers_only_that_part() {
        let mut scene = Scene::new();
        scene.push(rect((0.0, 0.0), (5.5, 3.2)));
        corners_over(&mut scene, (64.0, 48.0), (0.0, 0.0), 12.0, 1.0, BLACK);
        assert_eq!(scene.shapes.len(), 2, "the one corner it reaches");
        let laid = &scene.shapes[1..];
        // Out to whole pixels.
        let bounds = [Point::new(0.0, 0.0), Point::new(6.0, 4.0)];
        assert_eq!(laid[0].bounds(), bounds);
        let (px, w) = pixels(laid, (64.0, 48.0), 1.0);
        let at = |x: usize, y: usize| &px[(y * w + x) * 4..][..4];
        assert_eq!(at(1, 1), [0, 0, 0, 255]);
        for (x, y) in [(8, 1), (1, 6)] {
            assert_eq!(at(x, y)[3], 0, "({x}, {y}) in the square, past the box");
        }
    }

    /// A surface 9 deep along the bottom of a monitor 64 × 48, as the
    /// sound's line is: the bottom corners over its ends, where they lie
    /// on the monitor, and nothing of the top ones.
    #[test]
    fn the_corners_over_a_surface_off_the_monitor_s_top_follow_its_origin() {
        let (screen, depth, radius) = ((64.0, 48.0), 9.0, 12.0);
        let mut scene = Scene::new();
        scene.push(rect((0.0, 0.0), (64.0, depth)));
        let origin = (0.0, screen.1 - depth);
        corners_over(&mut scene, screen, origin, radius, 1.0, BLACK);
        assert_eq!(scene.shapes.len(), 3, "the two bottom corners");
        let (px, w) = pixels(&scene.shapes[1..], (64.0, depth), 1.0);
        let at = |x: usize, y: usize| &px[(y * w + x) * 4..][..4];
        for (x, inside) in [(0, 10), (63, 53)] {
            assert_eq!(at(x, 8), [0, 0, 0, 255], "the corner at the bottom, at {x}");
            assert_eq!(at(inside, 0)[3], 0, "inside its curve, 9 above the bottom");
        }
        assert_eq!(at(32, 8)[3], 0, "between the corners");
    }

    #[test]
    fn a_corner_over_its_whole_square_draws_what_the_corner_surface_draws() {
        let (size, radius) = ((64.0, 48.0), 12.0);
        for scale in [1.0, 2.0] {
            let mut scene = Scene::new();
            scene.push(rect((0.0, 0.0), size));
            corners_over(&mut scene, size, (0.0, 0.0), radius, scale, BLACK);
            let (px, w) = pixels(&scene.shapes[1..], size, scale);
            for toward in CORNERS {
                let mut own = Scene::new();
                corner(&mut own, toward, radius, BLACK);
                let (want, side) = pixels(&own.shapes, (radius, radius), scale);
                let at = corner_at(toward, size);
                let [s0, _] = corner_square(at, toward, radius).0;
                let (x0, y0) = ((s0.x * scale) as usize, (s0.y * scale) as usize);
                for y in 0..side {
                    let row = &px[((y0 + y) * w + x0) * 4..][..side * 4];
                    assert_eq!(
                        row,
                        &want[y * side * 4..][..side * 4],
                        "{toward:?} at {scale}"
                    );
                }
            }
        }
    }
}
