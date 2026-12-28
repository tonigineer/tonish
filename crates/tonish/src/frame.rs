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

use engine::{Side, SurfaceSpec};
use renderer::shapes::Joined;
use renderer::{Fillet, Point, Rgba, Rim, Scene, Shape, Window};

use crate::config;
use crate::hang::{self, Glow, Line, Place};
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
    pub glow: config::BorderGlow,
    pub gradient: config::BorderGradient,
    pub pulse: hang::Pulse,
    /// How far past its line anything round it shows, as
    /// [`config::Config::line_reach`] gives it, which the tiles beside it
    /// have room for.
    pub reach: f32,
    /// The logical pixels each of the app's takes, `scale`, at which the
    /// engine lands every surface's edges.
    pub zoom: f32,
    /// The physical pixels of its monitor to a logical one, exactly.
    pub scale: f32,
    /// How many logical pixels lie between the edges that land on a whole
    /// physical pixel of its monitor, which the edges its surfaces share
    /// keep to: 4 at a monitor's scale of 1.25, where a logical pixel in
    /// between ends inside a physical one, which both surfaces then cover
    /// in part, and what lies under them shows through as a line. 1 where
    /// every logical pixel lands so, and where none up to `FARTHEST`, 8,
    /// does. In logical pixels whatever the `zoom`, since the app's own
    /// land on only some of them, so that its surfaces are then asked for
    /// in logical pixels ([`engine::SurfaceSpec::logical`]).
    pub grid: u32,
}

/// The widest [`Frame::grid`]: past it the surfaces would grow further than
/// a seam is worth.
const FARTHEST: u32 = 8;

impl Frame {
    /// `None` where the settings leave it out. On a monitor at `scale`
    /// physical pixels to a logical one, exactly, a fraction and all.
    pub fn new(c: &config::Config, scale: f32) -> Option<Self> {
        let f = c.frame;
        f.shown().then_some(Self {
            width: f.width,
            inverse_radius: f.inverse_radius,
            color: f.color,
            border: c.border,
            border_color: c.border_color,
            glow: c.border_glow,
            gradient: c.border_gradient,
            pulse: hang::Pulse::of(&c.border_pulse),
            reach: c.line_reach() as f32,
            zoom: c.scale,
            scale,
            grid: grid(scale),
        })
    }

    /// Lit by its line's pulse as far as `lit`, as
    /// [`Edges::lit`](hang::Edges::lit) is.
    pub fn lit(self, lit: f32) -> Self {
        Self {
            pulse: hang::Pulse { lit, ..self.pulse },
            ..self
        }
    }

    /// Whether its surfaces keep to a [grid](Self::grid) coarser than the
    /// logical pixels.
    pub fn gridded(&self) -> bool {
        self.grid > 1
    }

    /// The box of the surface `spec` asks for, without a band, as it lands
    /// on a monitor `screen` large in the app's pixels, and that box with
    /// its edges moved out onto the [grid](Self::grid), so that it never
    /// covers less: both in logical pixels, as left, top, right and bottom.
    /// An edge on the monitor's own stays there, which is a whole physical
    /// pixel whatever the scale.
    fn boxes(&self, spec: &SurfaceSpec, (sw, sh): (f32, f32)) -> ([i32; 4], [i32; 4]) {
        let screen = ((sw * self.zoom).round(), (sh * self.zoom).round());
        let l = engine::lands(spec, screen, self.zoom);
        let (x, y) = (l.at.0 + l.band.0, l.at.1 + l.band.1);
        let g = self.grid as i32;
        let low = |v: i32| if v <= 0 { v } else { v / g * g };
        let high = |v: i32, end: f32| {
            let end = end as i32;
            if v >= end {
                v
            } else {
                ((v + g - 1) / g * g).min(end)
            }
        };
        let (x1, y1) = (x + l.size.0, y + l.size.1);
        (
            [x, y, x1, y1],
            [low(x), low(y), high(x1, screen.0), high(y1, screen.1)],
        )
    }

    /// Where the surface `spec` asks for reaches on the monitor once it is
    /// [on the grid](Self::on_grid), in the app's pixels.
    pub fn grown(&self, spec: &SurfaceSpec, screen: (f32, f32)) -> [Point; 2] {
        let (_, [x0, y0, x1, y1]) = self.boxes(spec, screen);
        let app = |v: i32| v as f32 / self.zoom;
        [Point::new(app(x0), app(y0)), Point::new(app(x1), app(y1))]
    }

    /// `spec`, which has no band, in logical pixels, with a band that takes
    /// its surface out onto the [grid](Self::grid), where the tiles beside
    /// it start: the surface draws what of the frame lies on the band. The
    /// band is worked out from where the box lands, in logical pixels,
    /// rather than zoomed as a band of the app's pixels, which rounds by
    /// itself and would end up to a logical pixel off the grid.
    pub fn on_grid(&self, spec: SurfaceSpec, screen: (f32, f32)) -> SurfaceSpec {
        let ([x0, y0, x1, y1], [g0x, g0y, g1x, g1y]) = self.boxes(&spec, screen);
        let band = |v: i32| v.max(0) as u32;
        SurfaceSpec {
            shade: (
                band(y0 - g0y),
                band(g1x - x1),
                band(g1y - y1),
                band(x0 - g0x),
            ),
            ..engine::logical(spec, self.zoom)
        }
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

    /// Where an edge of its shape at `v`, in the app's pixels, lies: where
    /// a surface's edge there lands (`landing::landed`), and on a
    /// [grid](Self::grid), on the whole physical pixel nearest that. A
    /// whole logical pixel ends inside a physical one there, at 1.25 three
    /// times in four, and an edge drawn at it would cover a part of that
    /// pixel's row all along the frame, through which the window under it
    /// shows as a line. The surfaces reach on to the grid past the edge, so
    /// they cover it wherever it goes. Half a pixel goes away from the
    /// monitor's start, as Hyprland rounds a window's box.
    pub fn lands(&self, v: f32) -> f32 {
        self.on_pixel(landing::landed(v, self.zoom))
    }

    /// `v`, in the app's pixels, on the whole physical pixel nearest it
    /// where its surfaces keep to a [grid](Self::grid), as its shape's
    /// edges are ([`Frame::lands`]).
    pub fn on_pixel(&self, v: f32) -> f32 {
        if !self.gridded() {
            return v;
        }
        let pixel = self.scale * self.zoom;
        (v * pixel).round() / pixel
    }

    /// The radius of its inside corners at its line's outside, which keep
    /// their centres: tighter than its `inverse_radius` by the line's width,
    /// so that the line keeps its width round them.
    pub fn inner_radius(&self) -> f32 {
        let line = self.inner_edge() - self.width;
        (self.inverse_radius - line).max(0.0)
    }
}

/// The fewest logical pixels that are whole physical ones at `scale`, or 1
/// where up to [`FARTHEST`] none are.
fn grid(scale: f32) -> u32 {
    let whole = |v: f32| (v - v.round()).abs() < 1e-3;
    (1..=FARTHEST)
        .find(|&n| whole(n as f32 * scale))
        .unwrap_or(1)
}

/// A part of the frame one surface draws, on the monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub rect: [Point; 2],
    /// In the bar's colour rather than the frame's.
    pub bar: bool,
    /// On the frame's [grid](Frame::grid), the logical pixels to one of the
    /// app's: its edges are then whole logical pixels, where its surface is
    /// asked for, rather than whole pixels of the app's, which the engine
    /// lands.
    pub logical: Option<f32>,
    /// Beside the frame rather than a part of it: it holds only the glow
    /// round the frame's line, which falls past the tiles the frame is
    /// drawn in.
    pub glow: bool,
}

impl Tile {
    /// Its box where its surface's edges land at `zoom`.
    pub fn landed(&self, zoom: f32) -> [Point; 2] {
        match self.logical {
            Some(_) => self.rect,
            None => self.rect.map(|p| landing::point(p, zoom)),
        }
    }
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
        let logical = f.gridded().then_some(f.zoom);
        let snap = Snap {
            grid: logical.map(|zoom| (f.grid as f32, zoom)),
            screen,
            bar: bar
                .filter(|_| f.gridded())
                .map(|p| (p.rect(screen), f.grown(&p.boxed(screen), screen))),
        };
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
                    logical,
                    glow: false,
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
                    logical,
                    glow: false,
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
                            logical,
                            glow: false,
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
            .flat_map(|r| snap.tiles(r))
            .filter(|[p0, p1]| p1.x > p0.x && p1.y > p0.y)
            .map(|rect| Tile {
                rect,
                bar: false,
                logical,
                glow: false,
            })
            .collect();
        let bar = parts
            .into_iter()
            .map(|t| Tile {
                rect: snap.part(t.rect),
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
        // Its edges where the tiles' surfaces land, or on a grid, on the
        // physical pixel nearest that ([`Frame::lands`]), which the tiles
        // are clipped to and the cards hang from: an edge between two
        // pixels of the surface it is drawn on would put the line inside it
        // partly past the surface, and a card hung from the landed edge
        // would hang a fraction of a pixel off the shape's, which the line
        // would show as a step.
        let land = |p: Point| Point::new(f.lands(p.x), f.lands(p.y));
        let joined = joined.map(|j| Joined {
            p0: land(j.p0),
            p1: land(j.p1),
            ..j
        });
        let rim = Rim {
            outer: [Point::new(-past, -past), Point::new(sw + past, sh + past)],
            inner: rect((w, inner_near), (length - w, depth - w)).map(land),
            radii,
            joined: joined.map(|j| reach_past(j, screen, past)),
            inset: 0.0,
            stroke: 0.0,
            soft: 0.0,
            clip: [Point::new(0.0, 0.0), Point::new(sw, sh)],
            color: f.color,
        };
        let mut tiles: Vec<Tile> = tiles;
        let bar: Vec<Tile> = bar;
        let beside = glow_tiles(f, &rim, &snap, tiles.iter().chain(&bar));
        tiles.extend(beside.into_iter().map(|rect| Tile {
            rect,
            bar: false,
            logical,
            glow: true,
        }));
        Self { rim, tiles, bar }
    }
}

/// Where the glow round the line of `rim` falls past the tiles `frame` is
/// drawn in, as more tiles, each a surface of its own as they are: what lies
/// within the glow's reach of a tile, in no tile, and near enough to the
/// frame's shape for any of the glow to fall there. None overlap, since a
/// glow drawn twice would show twice as strong there. Without a glow, a
/// pulse or a light, none: they reach as far as the furthest of the three,
/// which the pulse and the lights draw into as the glow does.
fn glow_tiles<'a>(
    f: &Frame,
    rim: &Rim,
    snap: &Snap,
    frame: impl Iterator<Item = &'a Tile>,
) -> Vec<[Point; 2]> {
    if f.border <= 0.0 || f.reach <= 0.0 {
        return Vec::new();
    }
    let width = f.reach;
    let band = Band::new(f, *rim, rim.clip, width);
    // Out to the frame's grid, where it has one, as every tile's edges are.
    let reach = match snap.grid {
        Some(_) => snap.onto(width, To::Up),
        None => width.ceil(),
    };
    let [s0, s1] = rim.clip;
    let solid: Vec<[Point; 2]> = frame.map(|t| t.rect).collect();
    let mut beside: Vec<[Point; 2]> = Vec::new();
    for tile in &solid {
        let [p0, p1] = hang::around(*tile, reach);
        let mut left = vec![[
            Point::new(p0.x.max(s0.x), p0.y.max(s0.y)),
            Point::new(p1.x.min(s1.x), p1.y.min(s1.y)),
        ]];
        for taken in solid.iter().chain(&beside) {
            left = (left.into_iter())
                .flat_map(|r| minus(r, *taken))
                .filter(|[p0, p1]| p1.x > p0.x && p1.y > p0.y)
                .collect();
        }
        beside.extend(left.into_iter().filter(|r| glows(&band, *r)));
    }
    beside
}

/// Whether any of the glow `band` falls in `r`, by its distance on a
/// lattice of points over it: at most [`LATTICE`] a side, which the
/// stretches of a frame's edge, each far longer than the glow is wide,
/// never fall between. The lattice starts half a pixel inside `r`, at the
/// middle of its outermost pixels: on its very edge lies the centre of a
/// corner's curve, from which every place on the curve is as near, though
/// no pixel past it glows.
fn glows(band: &Band, [p0, p1]: [Point; 2]) -> bool {
    let inside = |from: f32, to: f32| {
        let half = 0.5f32.min((to - from) / 2.0);
        (from + half, to - half)
    };
    let ((x0, x1), (y0, y1)) = (inside(p0.x, p1.x), inside(p0.y, p1.y));
    let steps = |length: f32| ((length / 2.0).ceil() as usize).clamp(1, LATTICE);
    let (nx, ny) = (steps(p1.x - p0.x), steps(p1.y - p0.y));
    (0..=ny).any(|j| {
        let y = y0 + (y1 - y0) * j as f32 / ny as f32;
        (0..=nx).any(|i| {
            let x = x0 + (x1 - x0) * i as f32 / nx as f32;
            band.distance(Point::new(x, y)) < band.rim.soft / 2.0
        })
    })
}

/// The most steps along a side of a rectangle that [`glows`] looks at.
const LATTICE: usize = 8;

/// The glow round the frame's line: a band along the shape's edge that
/// fades out on either side of it, as [`Glow::round`] lays it round any
/// other shape, and that ends with the line where the line leaves the
/// monitor.
///
/// A frame without sides has its edge on the monitor's own, and its line
/// past it: only the curves in its corners, and a bar joined into it, bring
/// the line onto the monitor, and each curve runs out into the monitor's
/// edge, the line thinner and thinner on the way. The band round the edge
/// alone would run on along the monitor's edge, round a line that isn't
/// there, so it is held to how much of the line's width is on the monitor
/// at the nearest place on the edge: whole where the line is whole, and
/// nothing where the line is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    rim: Rim,
    /// The line's width and the monitor it may leave, where the `rim` has
    /// it, for a frame without sides. One with sides keeps its line on the
    /// monitor everywhere.
    ends: Option<(f32, [Point; 2])>,
}

/// How far inside the monitor's edge the line counts as on it, in the
/// app's pixels. The nearest place on the edge is worked out from the
/// distance's slope, which comes back a rounding error off, and would put
/// a trace of a line that lies along the monitor's edge onto it.
const ON_MONITOR: f32 = 1.0 / 16.0;

/// How much further from a point than the shape's edge is a place on the
/// edge may be and still count as the nearest to it, in the app's pixels.
const NEAREST: f32 = 1.0 / 16.0;

impl Band {
    /// The band `width` wide round `rim`, which `f` draws, within the rim's
    /// own clip, `screen` being the monitor where the `rim` has it.
    fn new(f: &Frame, rim: Rim, screen: [Point; 2], width: f32) -> Self {
        Self {
            rim: Rim {
                inset: 0.0,
                stroke: width,
                soft: width,
                ..rim
            },
            ends: (f.inner_edge() <= 0.0).then_some((f.border, screen)),
        }
    }

    /// The shape the band lies round: soft, it is not clipped, and without
    /// a stroke it is the whole shape.
    fn edge(&self) -> Rim {
        Rim {
            stroke: 0.0,
            ..self.rim
        }
    }

    /// The place on the shape's edge down the slope from `p`, and the way
    /// out of the shape there.
    fn foot(&self, p: Point) -> (Point, (f32, f32)) {
        let edge = self.edge();
        // The distance at a point and the way it rises there, by half a
        // pixel either way: a shorter step would be lost in the rounding
        // of a distance worked out thousands of pixels from the monitor's
        // far corner.
        let rise = |p: Point| {
            let slope = |dx: f32, dy: f32| {
                edge.distance(Point::new(p.x + dx, p.y + dy))
                    - edge.distance(Point::new(p.x - dx, p.y - dy))
            };
            let (gx, gy) = (slope(0.5, 0.0), slope(0.0, 0.5));
            let length = gx.hypot(gy).max(1e-3);
            (edge.distance(p), gx / length, gy / length)
        };
        // Once more from where the first step ends, which is beside the
        // edge rather than on it where the slope is taken across a curve.
        let (d, gx, gy) = rise(p);
        let near = Point::new(p.x - d * gx, p.y - d * gy);
        let (d, gx, gy) = rise(near);
        (Point::new(near.x - d * gx, near.y - d * gy), (gx, gy))
    }

    /// How much of the `line`'s width lies on the monitor `[s0, s1]` at the
    /// place on the shape's edge nearest `p`, from 0 to 1.
    fn on_monitor(&self, p: Point, line: f32, [s0, s1]: [Point; 2]) -> f32 {
        // The line runs from the edge into the shape.
        let shown = |(at, (gx, gy)): (Point, (f32, f32))| {
            let (mut from, mut to) = (0.0f32, 1.0f32);
            for (at, step, low, high) in [
                (at.x, -line * gx, s0.x, s1.x),
                (at.y, -line * gy, s0.y, s1.y),
            ] {
                let (low, high) = (low + ON_MONITOR, high - ON_MONITOR);
                if step.abs() < 1e-6 {
                    if at < low || at > high {
                        return 0.0;
                    }
                    continue;
                }
                let (a, b) = ((low - at) / step, (high - at) / step);
                from = from.max(a.min(b));
                to = to.min(a.max(b));
            }
            (to - from).max(0.0)
        };
        let apart = |(at, _): (Point, (f32, f32))| (at.x - p.x).hypot(at.y - p.y);
        let own = self.foot(p);
        if apart(own) <= self.edge().distance(p).abs() + NEAREST {
            return shown(own);
        }
        // Midway between two stretches of the edge the slope points at
        // neither, and the place down it is further than both. The points
        // beside it each lie nearer one of them: the nearest of theirs,
        // and of two as near, the one with less of the line, so that a
        // stretch off the monitor draws no glow from one on it.
        let beside = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .map(|(dx, dy)| self.foot(Point::new(p.x + dx, p.y + dy)));
        let nearest = beside.into_iter().map(apart).fold(f32::INFINITY, f32::min);
        (beside.into_iter())
            .filter(|&foot| apart(foot) <= nearest + NEAREST)
            .map(shown)
            .fold(1.0, f32::min)
    }
}

impl Shape for Band {
    fn bounds(&self) -> [Point; 2] {
        self.rim.bounds()
    }

    fn color(&self) -> Rgba {
        self.rim.color()
    }

    /// The fade across a soft edge is whole half its width inside and
    /// nothing half its width outside, so a distance that falls from the
    /// one to the other as the line leaves the monitor fades the glow out
    /// with it, and the greater of the two distances shows the lesser of
    /// the two fades.
    fn distance(&self, p: Point) -> f32 {
        let d = self.rim.distance(p);
        let soft = self.rim.soft;
        let Some((line, screen)) = self.ends else {
            return d;
        };
        // Where the band shows, the edge is no further than the band's
        // width, and the line no further than its own beyond that: deeper
        // into the monitor than both, all of the line is on it, which
        // leaves the slope to the pixels along the monitor's edges.
        let [s0, s1] = screen;
        let depth = (p.x - s0.x).min(s1.x - p.x).min(p.y - s0.y).min(s1.y - p.y);
        if d >= soft / 2.0 || depth > soft + line + 1.0 {
            return d;
        }
        // The line's width on the monitor grows with the square of the way
        // along a curve from where the curve touches the monitor's edge,
        // so its root fades evenly along the curve.
        d.max(soft * (0.5 - self.on_monitor(p, line, screen).sqrt()))
    }

    fn hole(&self, y: f32, depth: f32) -> Option<[f32; 2]> {
        self.rim.hole(y, depth)
    }

    fn soft(&self) -> f32 {
        self.rim.soft()
    }

    fn window(&self) -> Option<Window> {
        self.rim.window()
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
    let (w, ir) = f.map_or((0.0, 0.0), |f| (f.inner_edge(), f.inner_radius()));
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
        let edge = f.map_or(edge, |f| f.lands(edge));
        // Over the frame's line, and without one, back to where the
        // physical pixel the edge lands in starts, which is the edge
        // itself on a grid. Without one, at a monitor's scale such as 1.1,
        // the edge lands on a whole logical pixel, which ends inside a
        // physical one. The frame's own surface covers a part of that
        // pixel, and a fill that began at the edge would cover the rest of
        // it over that, so that what lies under both would show through
        // the two, as a line between the frame and the card. Under a line,
        // the frame's surface is opaque where the fill begins.
        let overlap = f.map_or(0.0, |f| {
            let pixel = f.scale * f.zoom;
            let to_whole = match side {
                Side::Below | Side::Right => edge - (edge * pixel + ON_PIXEL).floor() / pixel,
                Side::Above | Side::Left => (edge * pixel - ON_PIXEL).ceil() / pixel - edge,
            };
            f.border.ceil().max(to_whole)
        });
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

/// Where the edges of the frame's surfaces go: on whole pixels, as surfaces
/// are placed, or on the frame's [grid](Frame::grid), each the same way
/// wherever two surfaces share it, so that they meet without a gap or an
/// overlap.
struct Snap {
    /// The frame's grid where it has one, with the logical pixels to one
    /// of the app's.
    grid: Option<(f32, f32)>,
    screen: (f32, f32),
    /// With a grid, the bar's surface on the monitor, as its panel places
    /// it and as [`Frame::grown`] has it.
    bar: Option<([Point; 2], [Point; 2])>,
}

/// How far from the grid, in logical pixels, an edge counts as on it: one
/// worked out in the app's pixels comes back a rounding error off, and would
/// otherwise move a whole step.
const ON_GRID: f32 = 1e-3;

/// How far from a whole physical pixel, in physical pixels, an edge counts
/// as on it: one that lands on it comes back a rounding error off, and its
/// overlap would otherwise reach a whole pixel further.
pub(crate) const ON_PIXEL: f32 = 1e-3;

/// Which way an edge goes onto the grid.
#[derive(Clone, Copy)]
enum To {
    Up,
    Down,
    Nearest,
}

impl Snap {
    /// What a tile at `r` becomes, in up to four. Its edges move toward the
    /// monitor's middle, away from the frame, so that a tile whose part of
    /// the frame ends at one still covers it, and one that starts there
    /// leaves what it loses to the tile before it. What then lies on the
    /// bar's surface, which only grows, is the bar's to draw.
    fn tiles(&self, r: [Point; 2]) -> Vec<[Point; 2]> {
        let r = self.each(r, |v, length, _| {
            let to = if v < length / 2.0 { To::Up } else { To::Down };
            self.onto(v, to)
        });
        match self.bar {
            Some((_, grown)) => minus(r, grown),
            None => vec![r],
        }
    }

    /// `v`, in the app's pixels, on the grid.
    fn onto(&self, v: f32, to: To) -> f32 {
        let Some((g, zoom)) = self.grid else {
            return v.round();
        };
        let steps = v * zoom / g;
        let steps = match to {
            To::Up => (steps - ON_GRID / g).ceil(),
            To::Down => (steps + ON_GRID / g).floor(),
            To::Nearest => steps.round(),
        };
        steps * g / zoom
    }

    /// A part of the bar's surface at `r`: its edges on the surface's own go
    /// where the surface grows to, and those inside it stay inside it.
    fn part(&self, r: [Point; 2]) -> [Point; 2] {
        self.each(r, |v, _, bar| match bar {
            Some(((b0, _), (g0, _))) if v <= b0 => g0,
            Some(((_, b1), (_, g1))) if v >= b1 => g1,
            Some((_, (g0, g1))) => self.onto(v, To::Nearest).clamp(g0, g1),
            None => self.onto(v, To::Nearest),
        })
    }

    /// Every edge of `r` through `on_grid`, which takes it with the length
    /// of the monitor along its axis and the bar's surface there, as placed
    /// and as grown. Without a grid an edge rounds instead, to a whole
    /// pixel of the app's, and so do the monitor's far edges, which are a
    /// fraction at some scales that the tiles' surfaces round the same
    /// way. With one, an edge on the monitor's own stays there, a whole
    /// logical pixel.
    fn each(
        &self,
        [p0, p1]: [Point; 2],
        on_grid: impl Fn(f32, f32, Option<((f32, f32), (f32, f32))>) -> f32,
    ) -> [Point; 2] {
        let (sw, sh) = self.screen;
        let bar = |pick: fn(Point) -> f32| {
            (self.bar).map(|([b0, b1], [g0, g1])| ((pick(b0), pick(b1)), (pick(g0), pick(g1))))
        };
        let (across, down) = (bar(|p| p.x), bar(|p| p.y));
        let edge = |v: f32, length: f32, bar| match self.grid {
            None => v.round(),
            Some(_) if v <= 0.0 => 0.0,
            Some(_) if v >= length => length,
            Some(_) => on_grid(v, length, bar),
        };
        [
            Point::new(edge(p0.x, sw, across), edge(p0.y, sh, down)),
            Point::new(edge(p1.x, sw, across), edge(p1.y, sh, down)),
        ]
    }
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
/// lands at `origin` on the monitor. With a border, a line inside the
/// shape's edge and the fill inside that.
pub fn draw(scene: &mut Scene, rim: &Rim, tiles: &[Tile], origin: Point, f: &Frame, t: &Theme) {
    // The rim is clipped to its monitor, which the line's gradient is laid
    // across.
    let place = Place {
        origin,
        screen: (rim.clip[1].x, rim.clip[1].y),
    };
    // Each tile is clipped where its surface's edges land rather than
    // where the shell asked for them, which differ at a zoom: clipped at
    // the shell's edges, a sliver of each surface would stay bare, and what
    // is under it would show through as a line where two surfaces meet.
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
    let b = f.border;
    let screen = rim.clip.map(shift);
    let line = (f.pulse).line(Line::of(f.border_color, f.gradient, t, Some(place)), t);
    let glow = (f.pulse).glow(b, Glow::of(b, f.glow, line, t), t);
    for tile in tiles {
        let clip = tile.landed(f.zoom).map(shift);
        // Under the line and the fill.
        if let Some(glow) = &glow {
            let within = Rim {
                clip,
                color: glow.line.color,
                ..base
            };
            glow.line
                .push(scene, Band::new(f, within, screen, glow.width));
        }
        if tile.glow {
            continue;
        }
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
            let band = Rim {
                inset,
                stroke,
                clip,
                color: line.color,
                ..base
            };
            line.push(scene, band);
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

    /// At 1.25 every fourth logical pixel is a fifth physical one. At 1.1
    /// the first is the tenth, too far to grow a surface for.
    #[test]
    fn the_grid_is_the_fewest_logical_pixels_that_are_whole_physical_ones() {
        for (scale, step) in [
            (1.0, 1),
            (2.0, 1),
            (1.25, 4),
            (1.5, 2),
            (1.75, 4),
            (1.2, 5),
            (4.0 / 3.0, 3),
            (1.875, 8),
            (1.1, 1),
        ] {
            assert_eq!(grid(scale), step, "at {scale}");
        }
    }

    /// A frame 10 wide at tonish's `scale` on a monitor at `monitor`.
    fn frame(scale: f32, monitor: f32) -> Frame {
        let shipped = config::Config::default();
        let c = config::Config {
            scale,
            frame: config::Frame {
                width: 10.0,
                ..shipped.frame
            },
            ..shipped
        };
        Frame::new(&c, monitor).expect("a frame 10 wide shows")
    }

    /// At 1.25 on a monitor at 1.25, a physical pixel is 1.5625 of
    /// tonish's: an edge at 10 lands at 16.25 of them and lies on 16, and
    /// one at 40 lands at 62.5 and lies on 63, where Hyprland's
    /// `std::round` puts a window's edge there. At 1.1 the monitor has no
    /// grid, and the edge stays where a surface's lands.
    #[test]
    fn on_a_grid_an_edge_lies_on_the_nearest_whole_physical_pixel_and_a_half_goes_up() {
        let f = frame(1.25, 1.25);
        for (v, pixel) in [(10.0, 16.0), (40.0, 63.0), (0.0, 0.0)] {
            assert_eq!(f.lands(v) * 1.5625, pixel, "an edge at {v}");
            assert_eq!(f.on_pixel(v) * 1.5625, pixel, "an edge landed at {v}");
        }
        let f = frame(1.25, 1.1);
        assert_eq!(f.lands(18.0), landing::landed(18.0, 1.25));
        assert_eq!(f.on_pixel(18.4), 18.4);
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
