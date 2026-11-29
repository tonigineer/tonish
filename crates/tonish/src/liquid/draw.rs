//! The card as one liquid with the edge, from its pose.

use engine::Side;
use renderer::shapes::{Bulge, Neck, Wave};
use renderer::{Fillet, Liquid, Point, Rgba, RoundedRect, Scene, Shape};

use super::edge::Bar;
use super::pose::{BREAKS, GRIP, GRIP_IN};
use super::{Dock, Edge, Pose};
use crate::config::{Config, Ripples};
use crate::hang::{self, Edges};
use crate::motion::smoothstep;
use crate::theme::Theme;

/// What the settings make of every card: its corners, the line round it,
/// and how its neck and the waves it leaves look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Before they are fitted to a card's depth.
    pub edges: Edges,
    /// A multiple of the shipped neck's width.
    pub thickness: f32,
    pub ripples: Ripples,
}

impl Look {
    pub fn new(c: &Config) -> Self {
        Self {
            edges: Edges {
                radii: c.panel.radius,
                inverse_radius: c.panel.inverse_radius,
                border: c.border,
            },
            thickness: c.animation.detaching.thickness,
            ripples: c.animation.ripples,
        }
    }

    /// How wide a neck from a card `length` long along its edge is, at its
    /// ends, `grown` of the way out.
    fn ring(&self, length: f32, grown: f32) -> f32 {
        length * grown * self.thickness * 0.2
    }

    /// Fitted to a card of `size` hanging on `side` of its edge.
    pub fn edges(&self, side: Side, size: (f32, f32)) -> Edges {
        let pose = Pose::hanging(0.0, size, side);
        self.edges.fit(pose.depth(side), side)
    }

    /// Where a card of `size` may hang from `edge`: its middle far enough in
    /// from the ends of the straight edge for its concave corners. Empty,
    /// with its end before its start, if the card is too long for that.
    pub fn dock(&self, edge: Edge, size: (f32, f32)) -> Dock {
        let room = self.edges(edge.side, size).inverse_radius;
        let half = Pose::hanging(0.0, size, edge.side).length(edge.side) / 2.0;
        Dock {
            edge,
            range: (edge.straight.0 + room + half, edge.straight.1 - room - half),
            corners: [None, None],
        }
    }

    /// As [`Look::dock`], from the bar, which `bar` describes where the
    /// card's surface draws it. A card too long for it hangs from the bar's
    /// middle, and the bar stretches to it.
    pub fn bar_dock(&self, edge: Edge, size: (f32, f32), bar: Option<Bar>) -> Dock {
        let edge = Edge { bar, ..edge };
        let dock = self.dock(edge, size);
        let Some(s) = bar.filter(|_| dock.range.0 > dock.range.1) else {
            return Dock {
                range: (dock.range.0, dock.range.1.max(dock.range.0)),
                ..dock
            };
        };
        let ri = self.edges(edge.side, size).inverse_radius;
        let half = Pose::hanging(0.0, size, edge.side).length(edge.side) / 2.0;
        let middle = (s.ends.0 + s.ends.1) / 2.0;
        let past = half - (s.ends.1 - s.ends.0) / 2.0;
        // Longer than the bar, the card stretches it to its own length.
        // Shorter, it squares off the bar's corners, as far as its concave
        // corners need, so that from a card that just fits to one as long as
        // the bar, the corners square off a little at a time.
        let straight = if past > 0.0 {
            (middle - half, middle + half)
        } else {
            let square = |r: f32| (-past - ri).clamp(0.0, r);
            (
                s.ends.0 + square(s.rounded.0),
                s.ends.1 - square(s.rounded.1),
            )
        };
        Dock {
            edge: Edge { straight, ..edge },
            range: (middle, middle),
            corners: [None, None],
        }
    }
}

/// How wide a gap between two parallel sides, as a share of its radius, a
/// round union joins.
const BRIDGE: f32 = 2.0 - std::f32::consts::SQRT_2;

/// The waves the card leaves on the edge, `t` seconds after they
/// started, as on water after a drop falls in, on Vitreus's course: they
/// run apart from 12 pixels out to 102, on a critically damped spring that
/// is all but there by the end, fast at first and slowing, and die away as
/// they go, at their highest, `height`, a sixth of the way out, a ninth of
/// the way through.
pub(crate) fn wave(center: f32, t: f32, r: &Ripples) -> Option<Wave> {
    if t >= r.duration {
        return None;
    }
    let w = 6.64 / r.duration * t;
    let p = 1.0 - (1.0 + w) * (-w).exp();
    Some(Wave {
        center,
        amplitude: r.height * 1.2 * (1.0 - p) * (6.0 * p).min(1.0),
        reach: 12.0 + 90.0 * p,
    })
}

/// How thick a neck of goo `ring` wide is, `det` of the way to where it
/// breaks, and how far it melts. It thins as it stretches, and just before
/// the break, its ends a quarter of the way short of the edge and the card,
/// it no longer reaches them across the blend and hangs between them as a
/// drop.
pub(crate) fn goo(ring: f32, det: f32) -> (f32, f32) {
    (
        ring * mix(0.625, 0.11, (det / 0.95).clamp(0.0, 1.0)),
        0.27 * ring,
    )
}

/// How short of the edge and the card a neck's ends stop.
pub(crate) const SHORT: f32 = 0.25;

/// A card pulled `det` of the way to where it leaves its edge, `attach` of
/// it still the edge's, as [`draw`] has them: how far the edge swells toward
/// it, and how far out of the edge its side there is, from `into` the edge to
/// no further than `own`, the card's own side, both out of the edge.
pub(crate) fn peel(det: f32, into: f32, own: f32, thickness: f32, attach: f32) -> (f32, f32) {
    let pulled = (det / BREAKS).min(1.0);
    let k = 0.7 * pulled;
    let sag = SAG * thickness * 4.0 * k * (1.0 - k) * (1.0 - 0.5 * k) * attach;
    let side = mix(-into, sag + HOLD, smoothstep(0.2, 1.0, pulled)).min(own);
    (sag, side)
}

/// Vitreus's Desk pulled off its frame, in pixels at a `thickness` of 1:
/// the frame swells toward it by up to `SAG` times 0.77, 0.6 of the way to
/// the break, and the drop the break leaves is `STRAY` round. `HOLD` is how
/// far past the swelling the card's side comes out as the neck breaks.
const SAG: f32 = 24.0;
pub(crate) const STRAY: f32 = 10.0;
const HOLD: f32 = 8.0;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The radii of a card off the edge: the corners at the edge, hidden in it
/// while the card hangs, round like the ones across from them.
fn free(side: Side, radii: [f32; 4]) -> [f32; 4] {
    let mut free = radii;
    for (near, far) in hang::near(side).into_iter().zip(hang::far(side)) {
        free[near] = radii[far];
    }
    free
}

/// The card, the neck of goo that joins it to its edge while it is pulled
/// off and the drop it leaves as it breaks, the edge with its kick and
/// waves, and the grip, in the bar's colour and melted into the edge, so
/// that they read as one liquid, with the body of `bar`, the bar's edge,
/// where it has one. Early in its opening the card is narrow along the edge
/// and reaches out like a drop leaving it, as pleama-rs's cards do; pulled
/// off, it peels out of the edge, which swells toward it, and the neck
/// carries the join until it parts.
pub fn draw(
    scene: &mut Scene,
    edge: &Edge,
    bar: Option<&Edge>,
    look: &Look,
    card: &Pose,
    t: &Theme,
) {
    let mut layers = Layers::default();
    add(&mut layers, edge, bar, look, card, t);
    layers.draw(scene);
}

/// Several cards drawn on one surface, as the surface draws them: every
/// line, then every fill, so that where cards melt together, as one docked
/// to another, no card's line crosses another's fill, and then every grip
/// and pin, over them all.
#[derive(Default)]
pub struct Layers {
    lines: Vec<Box<dyn Shape>>,
    fills: Vec<Box<dyn Shape>>,
    marks: Scene,
}

impl Layers {
    pub fn draw(self, scene: &mut Scene) {
        scene.shapes.extend(self.lines);
        scene.shapes.extend(self.fills);
        scene.shapes.extend(self.marks.shapes);
    }
}

/// As [`draw`], into `layers`, among other cards. Two cards drawn with the
/// same `bar` would draw its body twice, the second's line over the first's
/// fill where the first melts into the bar: one card of those hanging from
/// a bar draws it.
pub fn add(
    layers: &mut Layers,
    edge: &Edge,
    bar: Option<&Edge>,
    look: &Look,
    card: &Pose,
    t: &Theme,
) {
    let Laid {
        e,
        b,
        g,
        det,
        into,
        l,
        ends,
        straight,
        shown,
        joined,
        sag,
        own_near,
        near,
        far,
        pulled,
        card_box,
    } = laid(edge, look, card);
    // Forming again, the neck grows out of both, its ends reaching them until
    // it has its thickness, so that it never shows in the air first. Broken,
    // it leaves Vitreus's stray drop on the edge where it hung, rather than
    // following the card, a round one partly sunk in it.
    let ring = look.ring(l, g.min(1.0));
    let neck = if joined && det > 0.001 {
        Some(Bridge::neck((card.along, near), ring, det, card.neck))
    } else {
        card.collapse.filter(|_| shown).map(|c| {
            let r = STRAY * c.left;
            Bridge {
                from: (c.along, 0.7 * r),
                to: (c.along, 0.7 * r),
                radius: r,
                blend: 7.0 * (r / 3.0).min(1.0),
                short: 0.0,
            }
        })
    };
    // The edge kicked as the neck breaks or joins shows only as it springs
    // out.
    let height = (sag + card.bounce).max(0.0);
    let bulge = (shown && height > 0.05).then_some(Bulge {
        center: card.collapse.map_or(card.along, |c| c.along),
        height,
    });
    let wave = card.ripple.and_then(|(at, s)| wave(at, s, &look.ripples));
    // The card's own corners at the edge, no wider than the straight edge
    // reaches past its sides; the neck brings its own blend. Toward a
    // corner, the edge across cuts off what would curve into nothing.
    let room = |end: f32, corner: Option<Edge>| corner.map_or(end.max(0.0), |_| f32::INFINITY);
    let space =
        room(ends.0 - straight.0, card.corners[0]).min(room(straight.1 - ends.1, card.corners[1]));
    let curve = e.inverse_radius * smoothstep(0.0, 0.3, g);
    let blend = (curve * (1.0 - smoothstep(-into, 0.0, near))).min(space);
    // Liquid takes each edge as straight up to where its straight part
    // ends, which leaves out the frame's body round the curve between two
    // edges: the card would melt toward the ends of the edges there, and
    // draw lines over that body. Reaching into a corner, it melts into both
    // edges as if they ran straight on to each other's line instead, and
    // the curve is drawn over what that leaves on the frame's side of it.
    let cornered = [0, 1]
        .map(|end| joined && card.corners[end].is_some_and(|c| reaches(edge, &c, end, &card_box)));
    let extent = [0, 1].map(|end| match (cornered[end], card.corners[end]) {
        (true, Some(c)) => c.edge,
        _ => [straight.0, straight.1][end],
    });
    let joins: Vec<_> = (0..2)
        .filter(|_| joined)
        .filter_map(|end| {
            let c = card.corners[end]?;
            join(&c, edge, &card_box, card, look, into, cornered[end])
        })
        .collect();

    let body = bar.and_then(|be| {
        let s = be.bar?;
        let along = if be == edge {
            straight
        } else {
            (s.ends.0 + s.rounded.0, s.ends.1 - s.rounded.1)
        };
        Some((be, s, along))
    });

    let layer = |inset: f32, color: Rgba, fill: bool, shapes: &mut Vec<Box<dyn Shape>>| {
        if let Some((be, s, along)) = body {
            // Its curves in their own colour, and the bar's over the rest:
            // two parts meeting along a cut would leave a seam there.
            match s.curves.filter(|&c| fill && c != color) {
                Some(curves) => {
                    shapes.push(Box::new(bar_body(be, &s, along, inset, None, curves)));
                    let ends = bar_ends(&s, along);
                    shapes.push(Box::new(bar_body(be, &s, along, inset, Some(ends), color)));
                }
                None => shapes.push(Box::new(bar_body(be, &s, along, inset, None, color))),
            }
        }
        // The fill's concave corners grow by the inset, but only where
        // there is room for a corner at all: where the edge's straight part
        // ends at the card's side, the round union would bulge the two out
        // over the line where they lie side by side.
        let deep = if fill { f32::INFINITY } else { b };
        let shore = EdgeLiquid {
            edge,
            inset,
            blend: blend + inset * smoothstep(0.0, 1.0, space),
            straight: (extent[0], extent[1]),
            wave,
            bulge,
            corners: card.corners,
            deep,
        };
        if joined {
            // One liquid: the card, its neck, and the edge.
            let reach = shore.reach(Some(&card_box), neck.as_ref());
            shapes.push(Box::new(shore.liquid(&card_box, neck, reach, color)));
            // And with each edge across a corner it is near.
            for j in &joins {
                let s = j.edge.straight;
                let shore = EdgeLiquid {
                    edge: &j.edge,
                    inset,
                    blend: curve + inset,
                    straight: match (j.cornered, j.corners) {
                        (true, [Some(own), _]) => (own.edge, s.1),
                        (true, [_, Some(own)]) => (s.0, own.edge),
                        _ => s,
                    },
                    wave: None,
                    bulge: None,
                    corners: j.corners,
                    deep,
                };
                let reach = shore.reach(Some(&j.card), j.neck.as_ref());
                shapes.push(Box::new(shore.liquid(&j.card, j.neck, reach, color)));
            }
            if inset >= b {
                for (end, (&reaches, c)) in cornered.iter().zip(card.corners).enumerate() {
                    if let (true, Some(c)) = (reaches, c) {
                        shapes.push(Box::new(frame_curve(edge, &c, end, b, color)));
                    }
                }
            }
        } else {
            // The card on its own, round on every side, and the edge
            // only where it moves.
            if shown {
                shapes.push(Box::new(card_box.rounded(edge, inset, color)));
            }
            if wave.is_some() || bulge.is_some() || neck.is_some() {
                let sunk = Blob {
                    along: (card.along, card.along),
                    across: (-into, -into),
                    radii: [0.0; 4],
                };
                let reach = shore.reach(None, neck.as_ref());
                shapes.push(Box::new(shore.liquid(&sunk, neck, reach, color)));
            }
        }
    };
    if b > 0.0 {
        layer(0.0, t.outline, false, &mut layers.lines);
    }
    layer(b, t.surface, true, &mut layers.fills);

    // The grip, along the middle of the card's top as it shows, out of
    // the edge it hangs from, once it is open. Pulled off the edge, it is
    // on the card's own top, where the hand holds it, rather than on the
    // side stretched back to the edge.
    let fade = smoothstep(0.7, 1.0, g) * card.handle;
    if fade > 0.0 {
        let top = mix(near, own_near, smoothstep(0.0, 0.2, pulled)).max(0.0);
        let [p0, p1] = edge.rect((ends.0, top), (ends.1, far));
        let (x, y) = ((p0.x + p1.x) / 2.0, p0.y + GRIP_IN);
        let scene = &mut layers.marks;
        scene.push(RoundedRect {
            p0: Point::new(x - GRIP.0 / 2.0, y - GRIP.1 / 2.0),
            p1: Point::new(x + GRIP.0 / 2.0, y + GRIP.1 / 2.0),
            radii: [GRIP.1 / 2.0; 4],
            color: t.on_surface.alpha(fade * (0.25 + 0.35 * card.grip)),
        });
    }
}

/// What a card's shape is worked out from at one moment: its corners and
/// line, how far it has grown and come off its edge, and its box along and
/// across the edge, which [`add`] draws and [`drawn_box`] gives the shell.
struct Laid {
    e: Edges,
    b: f32,
    g: f32,
    det: f32,
    into: f32,
    l: f32,
    ends: (f32, f32),
    straight: (f32, f32),
    shown: bool,
    joined: bool,
    sag: f32,
    own_near: f32,
    near: f32,
    far: f32,
    pulled: f32,
    card_box: Blob,
}

/// The card's box on the monitor as it is drawn now, out of `edge` as far
/// as it has grown, rather than its box at rest: what hangs beside it, as
/// the sound's indicator does beside the power menu, moves with it as it
/// opens and folds.
pub(crate) fn drawn_box(edge: &Edge, look: &Look, card: &Pose) -> [Point; 2] {
    laid(edge, look, card).card_box.rect(edge)
}

fn laid(edge: &Edge, look: &Look, card: &Pose) -> Laid {
    let side = edge.side;
    let e = look.edges(side, card.size);
    let b = e.border;
    let g = card.grow.max(0.0);
    let det = card.detached(side);
    // Deep enough into the edge that its corners there hide in it, and that
    // its fill, a border's width in, reaches past the edge's line, which
    // only a concave corner would bridge otherwise, and a card exactly as
    // long as the edge runs straight has none.
    let into = e.radii.iter().fold(b, |m, &r| m.max(r)) + b + 1.0;
    let (l, a) = (card.length(side), card.depth(side));
    let bell = 4.0 * g.min(1.0) * (1.0 - g.min(1.0));
    let (sa, sc) = card.stretch;

    let length = l
        * (0.3 + 0.7 * smoothstep(0.0, 0.9, g))
        * (1.0 + (g - 1.0).max(0.0) * 0.5)
        * (1.0 + sa - 0.5 * sc);
    let ends = (card.along - length / 2.0, card.along + length / 2.0);
    // A bar too short for the card stretches out with it as it widens past
    // where its concave corners need more of the bar's edge than there is,
    // as far as it has widened toward its full length, which leaves those
    // corners room to shrink to nothing at the card's sides; and draws back
    // as it narrows, or as the card leaves the bar.
    let leave = (2.5 * det).min(1.0);
    let straight = match edge.bar {
        Some(s) => {
            let ri = e.inverse_radius;
            let bar = (s.ends.0 + s.rounded.0, s.ends.1 - s.rounded.1);
            let full = ((l + 2.0 * ri - (bar.1 - bar.0)) / 2.0).max(1.0);
            let reach = (ends.1 + ri - bar.1).max(bar.0 - ends.0 + ri);
            let k = (reach / full).clamp(0.0, 1.0) * (1.0 - leave);
            let straight = (
                mix(bar.0, edge.straight.0, k),
                mix(bar.1, edge.straight.1, k),
            );
            // Stretched, its ends follow the card's sides out as far as the
            // card overshoots, so that the two keep one side, rather than
            // the card's sticking out below the bar's.
            if edge.straight == bar {
                straight
            } else {
                let w = 1.0 - leave;
                (
                    straight.0.min(mix(straight.0, ends.0, w)),
                    straight.1.max(mix(straight.1, ends.1, w)),
                )
            }
        }
        None => edge.straight,
    };
    // Across: hanging, from inside the edge out to the card's far side,
    // grown out of the edge by `g`; free, its own box, grown about its
    // middle. In between, its near side slides from one to the other. Past
    // an end of the straight edge it is its own box at once, round at its
    // corners there: the part of it in the edge's row past its end would be
    // cut off square. Toward a corner, the edge across clips it and melts
    // it in instead, however far it stretches into it: lifted out of its own
    // edge there, it would bare that edge's line.
    let past = |end: f32, corner: Option<Edge>| corner.map_or(end, |_| f32::NEG_INFINITY);
    let over =
        past(straight.0 - ends.0, card.corners[0]).max(past(ends.1 - straight.1, card.corners[1]));
    let shown = g >= 0.002;
    let joined = shown && card.joined && det < 0.995;
    // Pulled off its edge, it is the edge's as Vitreus's Desk is its
    // frame's: its side at the edge stays in the edge and peels out of it,
    // the card stretching to it, and the edge swells toward it, Vitreus's
    // way, of which its break is 0.7. A short neck of goo joins the swelling
    // to the side, which comes out no further than `HOLD` past the swelling,
    // so that the neck is all there is of the join, thinning as it
    // stretches. The side stays in the edge for the first fifth of the pull,
    // the card stretching with its corners curving into the edge, and the
    // curves flatten as the side rises to the edge's line: a curve that
    // bridged the two once apart would leave them about as far apart as it
    // bridges, all along the card, where the distance runs flat and blurs.
    // Broken, the edge springs back and the side follows the card, as the
    // drop the neck left shrinks away.
    let attach = if card.joined && det < 0.995 {
        card.neck
    } else {
        card.collapse.map_or(0.0, |c| c.left)
    };
    let pulled = (det / BREAKS).min(1.0);
    let own_near = card.across - a / 2.0 * g;
    let (sag, peeled) = peel(det, into, own_near, look.thickness, attach);
    let off = smoothstep(0.0, 8.0, over);
    let own = (1.0 - attach * (1.0 - pulled)).max(off);
    let hang_far = -into + (card.across + a / 2.0 + into) * g + card.landing.max(0.0);
    let near = mix(peeled, own_near, (1.0 - attach).max(off));
    let far = mix(hang_far, card.across + a / 2.0 * g, own);
    // Squashed and stretched about its middle while free, and while it
    // hangs, about its side in the edge, which stays there, its far side
    // moving as far as before: lifted out of the edge, the side would bare
    // the edge's line beside it where no concave corner bridges the gap,
    // as toward a corner, past where the edge runs straight.
    let squash = 1.0 + sc - 0.5 * sa - 0.06 * bell;
    let anchor = mix(near, (near + far) / 2.0, own);
    let squash = mix(1.0 + (squash - 1.0) / 2.0, squash, own);
    let radii = free(side, e.radii);
    let card_box = Blob {
        along: ends,
        across: (
            anchor + (near - anchor) * squash,
            anchor + (far - anchor) * squash,
        ),
        radii,
    };
    Laid {
        e,
        b,
        g,
        det,
        into,
        l,
        ends,
        straight,
        shown,
        joined,
        sag,
        own_near,
        near,
        far,
        pulled,
        card_box,
    }
}

/// The square of the curve the frame turns in between `edge` and `c` across
/// its `end`, 0 at its start: as far along `edge` from `c` as the curve's
/// radius, which is how far that end of `edge`'s straight part is from
/// `c`, and the sign of the way from `c` into it.
fn square(edge: &Edge, c: &Edge, end: usize) -> Option<(f32, f32)> {
    let (r, toward) = if end == 0 {
        (edge.straight.0 - c.edge, 1.0)
    } else {
        (c.edge - edge.straight.1, -1.0)
    };
    (r > 0.0).then_some((r, toward))
}

/// Whether `card` on `edge` reaches into the square of the curve between it
/// and `c`.
fn reaches(edge: &Edge, c: &Edge, end: usize, card: &Blob) -> bool {
    square(edge, c, end).is_some_and(|(r, toward)| {
        let far = c.edge + toward * r;
        let (lo, hi) = (c.edge.min(far), c.edge.max(far));
        card.along.1 >= lo && card.along.0 <= hi && card.across.0 <= r
    })
}

/// The frame's body round its curve between `edge` and `c`, inside its line
/// `border` wide, out over both edges' lines as far as the card reaches over
/// them, which covers whatever the card draws there.
fn frame_curve(edge: &Edge, c: &Edge, end: usize, border: f32, color: Rgba) -> Fillet {
    let (r, toward) = square(edge, c, end).unwrap_or((0.0, 1.0));
    let far = c.edge + toward * r;
    let [p0, p1] = edge.rect((c.edge - toward * c.overlap, -edge.overlap), (far, r));
    Fillet {
        p0,
        p1,
        center: edge.at(far, r),
        r: r + border,
        color,
    }
}

/// Along the edge, the ends of the bar `s` with its edge running straight
/// along `straight`, which runs on past the bar's own as a card stretches it.
fn bar_ends(s: &Bar, straight: (f32, f32)) -> (f32, f32) {
    (straight.0.min(s.ends.0), straight.1.max(s.ends.1))
}

/// The bar `s`, whose edge is `edge`, with that edge running straight along
/// `straight`: past an end of the bar's own, it runs on to there, square at
/// its corner on the edge, and short of one, rounds that corner only as far
/// as it leaves room for, so that the card's side and its concave corner run
/// on from the bar's. Its back curves out into what it hangs from, or is
/// rounded as its own corners there are. The layer `inset` in, and only as
/// far along as `only` reaches, where given.
fn bar_body(
    edge: &Edge,
    s: &Bar,
    straight: (f32, f32),
    inset: f32,
    only: Option<(f32, f32)>,
    color: Rgba,
) -> Liquid {
    let ends = bar_ends(s, straight);
    let rounded = (
        (straight.0 - s.ends.0).clamp(0.0, s.rounded.0),
        (s.ends.1 - straight.1).clamp(0.0, s.rounded.1),
    );
    let t = s.thickness;
    // Hanging, out past what it hangs from, where its corners hide.
    let (back, back_radii) = match s.hangs {
        Some(_) => (-t - 2.0, (0.0, 0.0)),
        None => (-t - s.past + inset, s.back),
    };
    let [p0, p1] = edge.rect((ends.0 + inset, back), (ends.1 - inset, -inset));
    // Across the edge from the card, its corners on the edge are those
    // `far` gives for a box on the card's side, and its back's are `near`'s.
    let ([f0, f1], [n0, n1]) = (hang::far(edge.side), hang::near(edge.side));
    let mut radii = [0.0; 4];
    for (i, r) in [
        (f0, rounded.0),
        (f1, rounded.1),
        (n0, back_radii.0),
        (n1, back_radii.1),
    ] {
        radii[i] = (r - inset).max(0.0);
    }
    let (normal, offset, blend) = match s.hangs {
        Some((from, r)) => {
            let (normal, offset) = edge.moved(-from).edge();
            (normal, offset - inset, r + inset)
        }
        None => (edge.edge().0, -1e6, 0.0),
    };
    let curve = s.hangs.map_or(0.0, |(_, r)| r) + 1.0;
    let (lo, hi) = only.unwrap_or((ends.0 - curve, ends.1 + curve));
    let bounds = edge.rect((lo, -t - 1.0), (hi, 1.0));
    Liquid {
        p0,
        p1,
        radii,
        normal,
        offset,
        blend,
        wave: None,
        bulge: None,
        neck: None,
        extent: Liquid::ENDLESS,
        bounds: edge.clip(bounds),
        color,
    }
}

/// The card's join to an edge across a corner of the one it hangs from,
/// as one more liquid: the card melted into that edge where it is near, and
/// further off, on a neck from it, which thins away as the card goes out of
/// its reach. The union with the card's own liquid melts it into both.
struct Join {
    edge: Edge,
    card: Blob,
    neck: Option<Bridge>,
    /// Toward the card's own edge, which hides what reaches past it.
    corners: [Option<Edge>; 2],
    /// The card reaches into the corner, where the edge runs on straight to
    /// the card's own.
    cornered: bool,
}

/// The join of a card `card_box` along `edge` to `c`, if it is within
/// reach of it.
fn join(
    c: &Edge,
    edge: &Edge,
    card_box: &Blob,
    card: &Pose,
    look: &Look,
    into: f32,
    cornered: bool,
) -> Option<Join> {
    // The card along and across `c`, into its own edge as far as it reaches
    // into it: in the corner, where that edge's straight part has ended,
    // the part in it fills the corner between the two edges' lines, which
    // neither liquid's fill would reach otherwise.
    let [p0, p1] = edge.rect(
        (card_box.along.0, card_box.across.0),
        (card_box.along.1, card_box.across.1),
    );
    let (u, v) = (c.local((p0.x, p0.y)), c.local((p1.x, p1.y)));
    let along = (u.0.min(v.0), u.0.max(v.0));
    let (gap, out) = (u.1.min(v.1), u.1.max(v.1));
    let middle = edge.at(card.along, card.across);
    let (m_along, m_across) = c.local((middle.x, middle.y));
    let det = Pose {
        along: m_along,
        across: m_across,
        ..*card
    }
    .pulled(c.side);
    if det >= 0.995 {
        return None;
    }
    // Against it, its box runs on into it, which hides its corners there.
    // Further off, it reaches only for a hand that holds the card.
    let reach = card.reaching;
    if reach < 0.001 && gap >= 12.0 {
        return None;
    }
    let near = mix(gap, -into, smoothstep(12.0, 2.0, gap));
    let ring = look.ring(card.length(c.side), card.grow.clamp(0.0, 1.0));
    // Gone by the time the card leaves its reach, rather than breaking.
    let fade = 1.0 - smoothstep(0.95, 0.995, det);
    let neck = (det > 0.001 && reach > 0.001)
        .then(|| Bridge::neck((m_along, near), ring, det, fade * reach));
    let toward = if edge.edge < (c.straight.0 + c.straight.1) / 2.0 {
        [Some(*edge), None]
    } else {
        [None, Some(*edge)]
    };
    Some(Join {
        edge: *c,
        card: Blob {
            along,
            across: (near, out),
            radii: card_box.radii,
        },
        neck,
        corners: toward,
        cornered,
    })
}

/// The neck between the edge and a card pulled off it, along and across.
#[derive(Clone, Copy)]
struct Bridge {
    from: (f32, f32),
    to: (f32, f32),
    radius: f32,
    blend: f32,
    short: f32,
}

impl Bridge {
    /// From the edge out to the card's near side, `(along, near)`, as
    /// [`goo`] has a neck `det` of the way to where it breaks, `formed` of
    /// the way to its thickness.
    fn neck((along, near): (f32, f32), ring: f32, det: f32, formed: f32) -> Self {
        let (radius, blend) = goo(ring, det);
        Bridge {
            from: (along, -2.0),
            to: (along, near + 2.0),
            radius: radius * formed,
            blend: blend * formed,
            short: SHORT * formed,
        }
    }
}

/// A box by its extent along the edge and across it, with its corner radii
/// in the monitor's order.
struct Blob {
    along: (f32, f32),
    across: (f32, f32),
    radii: [f32; 4],
}

impl Blob {
    /// Moved in by `inset`, as the fill inside a border.
    fn inset(&self, inset: f32) -> Blob {
        let mid = (self.along.0 + self.along.1) / 2.0;
        let half = ((self.along.1 - self.along.0) / 2.0 - inset).max(0.0);
        let across = (
            self.across.0 + inset,
            (self.across.1 - inset).max(self.across.0 + inset),
        );
        let most = half.min((across.1 - across.0) / 2.0).max(0.0);
        Blob {
            along: (mid - half, mid + half),
            across,
            radii: self.radii.map(|r| (r - inset).clamp(0.0, most)),
        }
    }

    fn rect(&self, edge: &Edge) -> [Point; 2] {
        edge.rect((self.along.0, self.across.0), (self.along.1, self.across.1))
    }

    fn rounded(&self, edge: &Edge, inset: f32, color: Rgba) -> RoundedRect {
        let blob = self.inset(inset);
        let [p0, p1] = blob.rect(edge);
        RoundedRect {
            p0,
            p1,
            radii: blob.radii,
            color,
        }
    }
}

/// The edge as a [`Liquid`] melts things into it, moved in by `inset`
/// as the fill inside a border: the concave corners keep their centres and
/// grow by as much, so that the line keeps its width round them and runs on
/// into the edge's.
struct EdgeLiquid<'a> {
    edge: &'a Edge,
    inset: f32,
    blend: f32,
    /// As [`Edge::straight`], as the card has it now: run on to the edge
    /// across a corner it reaches into, or as far as a bar stretches.
    straight: (f32, f32),
    wave: Option<Wave>,
    bulge: Option<Bulge>,
    /// The edges across its ends, past which nothing of it shows but over
    /// their borders.
    corners: [Option<Edge>; 2],
    /// How far into the edge it shows at most. The fill reaches as far as
    /// the edge's overlap, over the edge's line where the card joins it;
    /// the line only as far as the edge's own, which it runs on into at the
    /// concave corners. From the fill's depth, the line's antialiased side
    /// showed through the fill's where both stop between two pixels, as a
    /// faint line across the card at a scale such as 1.35.
    deep: f32,
}

impl EdgeLiquid<'_> {
    /// What the liquid covers, along the edge and out from it: the
    /// card, the waves and the bulge, so that the CPU never works through
    /// the empty rest of the monitor.
    fn reach(&self, card: Option<&Blob>, neck: Option<&Bridge>) -> ((f32, f32), f32) {
        let (mut lo, mut hi, mut out) = (f32::INFINITY, f32::NEG_INFINITY, 2.0f32);
        if let Some(c) = card {
            lo = lo.min(c.along.0);
            hi = hi.max(c.along.1);
            out = out.max(c.across.1);
        }
        if let Some(n) = neck {
            let r = n.radius;
            lo = lo.min(n.from.0.min(n.to.0) - r);
            hi = hi.max(n.from.0.max(n.to.0) + r);
            out = out.max(n.to.1);
        }
        // A crest on the bulge rises as high as the two together.
        let mut rise = 0.0;
        if let Some(w) = self.wave {
            let r = w.reach + 3.0 * Wave::WIDTH;
            lo = lo.min(w.center - r);
            hi = hi.max(w.center + r);
            rise += w.amplitude.max(0.0);
        }
        if let Some(b) = self.bulge {
            let r = 3.0 * Bulge::SPREAD;
            lo = lo.min(b.center - r);
            hi = hi.max(b.center + r);
            rise += b.height.max(0.0);
        }
        out = out.max(rise);
        let pad = self.blend + 2.0;
        ((lo - pad, hi + pad), out + pad)
    }

    /// How much nearer the edge the fill brings what is `gap` from it, which
    /// the round union joins to it with `radius`. Across a gap between the
    /// card and the edge, the round union joins the two once the gap is at
    /// most (2 - √2) times its radius, and the fill's, moved in by the inset
    /// with its radius grown by as much, only at √2 times the inset less: in
    /// between, the line would bridge the gap as a band the fill doesn't
    /// cover. Brought nearer the edge by that much, and a pixel for the
    /// line's antialiasing, which shows its bridge from √2 / 2 pixels wider,
    /// as the line comes to join them, the fill joins them too. A card in
    /// its edge or against it has no gap to bridge.
    fn nearer(&self, radius: f32, gap: f32) -> f32 {
        let bridged = smoothstep(BRIDGE * radius + 3.0, BRIDGE * radius + 0.75, gap)
            * smoothstep(0.0, 2.0, gap);
        (std::f32::consts::SQRT_2 * self.inset + 1.0) * bridged
    }

    fn liquid(
        &self,
        card: &Blob,
        neck: Option<Bridge>,
        (along, out): ((f32, f32), f32),
        color: Rgba,
    ) -> Liquid {
        let f = self.edge;
        let mut blob = card.inset(self.inset);
        let nearer = self.nearer(self.blend - self.inset, card.across.0);
        if self.inset > 0.0 {
            blob.across.0 -= nearer;
        }
        let [p0, p1] = blob.rect(f);
        let (normal, offset) = f.edge();
        // The neck's ends join the edge and the card across a gap as the
        // card's side does, so the fill's are brought nearer them by as
        // much while they do: a bridge thinner than two borders would show
        // as all line, round the fill of the tube it joins.
        let neck = neck.map(|n| {
            let rise = n.to.1 - n.from.1;
            let nearer = self.nearer(n.blend, n.short * rise - 2.0 - n.radius);
            Neck {
                from: f.at(n.from.0, n.from.1),
                to: f.at(n.to.0, n.to.1),
                radius: n.radius - self.inset,
                blend: n.blend + self.inset,
                short: if self.inset > 0.0 && rise > 0.0 {
                    (n.short - nearer / rise).max(0.0)
                } else {
                    n.short
                },
            }
        });
        let [lo, hi] = self.corners;
        let along = (
            lo.map_or(along.0, |c| along.0.max(c.edge - c.overlap)),
            hi.map_or(along.1, |c| along.1.min(c.edge + c.overlap)),
        );
        let bounds = f.rect((along.0, -self.deep.min(f.overlap)), (along.1, out));
        Liquid {
            p0,
            p1,
            radii: blob.radii,
            normal,
            offset: offset - self.inset,
            blend: self.blend,
            wave: self.wave,
            bulge: self.bulge,
            neck,
            extent: [self.straight.0 + self.inset, self.straight.1 - self.inset],
            bounds: f.clip(bounds),
            color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liquid::fixtures::{SIZE, bar, bottom, left};
    use crate::testing::covered;

    /// What hangs beside a card follows its box as drawn, rather than its
    /// box at rest: in the edge as it starts to open, narrow early in its
    /// opening, and out as far as it is deep once open.
    #[test]
    fn a_card_s_drawn_box_grows_out_of_its_edge_as_it_opens() {
        let (edge, look) = (bar(), Look::new(&Config::default()));
        let at = |grow: f32| {
            let card = Pose {
                grow,
                ..Pose::hanging(960.0, SIZE, edge.side)
            };
            drawn_box(&edge, &look, &card)
        };
        let [_, shut] = at(0.0);
        assert!(shut.y <= edge.edge, "{shut:?}");
        let [o0, o1] = at(1.0);
        assert!((o1.y - (edge.edge + SIZE.1)).abs() < 1.0, "{o1:?}");
        assert!(((o1.x - o0.x) - SIZE.0).abs() < 1.0, "{o0:?} {o1:?}");
        let [e0, e1] = at(0.2);
        assert!(e1.x - e0.x < 0.6 * SIZE.0 && e1.y < o1.y, "{e0:?} {e1:?}");
    }

    #[test]
    fn the_waves_rise_run_apart_and_die_away() {
        let r = Config::default().animation.ripples;
        let at = |share: f32| wave(100.0, share * r.duration, &r).unwrap();
        let (rising, highest, late) = (at(0.05), at(0.11), at(0.9));
        assert!(rising.amplitude < highest.amplitude);
        assert!(
            (highest.amplitude - r.height).abs() < 0.01 * r.height,
            "{highest:?}"
        );
        assert!(late.amplitude < highest.amplitude / 20.0, "{late:?}");
        // Fast at first, more than their share of the way, then slowing,
        // all but 102 out by the end.
        assert!(highest.reach - 12.0 > 0.11 * 90.0 * 1.4, "{highest:?}");
        assert!(late.reach > 100.0 && late.reach < 102.0, "{late:?}");
        assert_eq!(late.center, 100.0);
        assert_eq!(wave(100.0, r.duration, &r), None);
    }

    #[test]
    fn the_neck_thins_as_it_stretches_and_hangs_free_before_it_breaks() {
        let ring = 112.0;
        let (radius, blend) = goo(ring, 0.0);
        assert!((radius - 70.0).abs() < 0.1 && blend > 30.0);
        for i in 0..19 {
            let (a, b) = (i as f32 / 20.0, (i + 1) as f32 / 20.0);
            assert!(goo(ring, b).0 < goo(ring, a).0, "at {b}");
        }
        // Of a neck `det` of the way to 140 out: how far its end is from
        // the edge, and the farthest the blend joins across.
        let gap = |det: f32| {
            let (radius, blend) = goo(ring, det);
            (SHORT * (140.0 * det + 4.0) - 2.0 - radius, BRIDGE * blend)
        };
        for det in [0.5, 0.8, 0.9] {
            let (g, joins) = gap(det);
            assert!(g < joins, "at {det}: {g} {joins}");
        }
        let (g, joins) = gap(0.95);
        assert!(g > joins, "{g} {joins}");
    }

    fn draw_at(card: &Pose) -> Scene {
        let mut scene = Scene::new();
        draw(
            &mut scene,
            &bar(),
            None,
            &Look::new(&Config::default()),
            card,
            &Theme::builtin(),
        );
        scene
    }

    /// Two cards on the bar, one far along it, with lines, as one surface
    /// draws them: lines, then fills, then the grips.
    #[test]
    fn cards_drawn_together_draw_every_line_before_every_fill() {
        let config = Config {
            border: 2.0,
            ..Config::default()
        };
        let (look, t) = (Look::new(&config), Theme::builtin());
        let mut layers = Layers::default();
        for along in [400.0, 1200.0] {
            let card = Pose {
                grow: 1.0,
                ..Pose::hanging(along, SIZE, Side::Below)
            };
            add(&mut layers, &bar(), None, &look, &card, &t);
        }
        let mut scene = Scene::new();
        layers.draw(&mut scene);
        let colors: Vec<_> = scene.shapes.iter().map(|s| s.color()).collect();
        let last_line = colors.iter().rposition(|&c| c == t.outline).unwrap();
        let first_fill = colors.iter().position(|&c| c == t.surface).unwrap();
        assert!(last_line < first_fill, "{colors:?}");
        assert_eq!(colors.iter().filter(|&&c| c == t.outline).count(), 2);
    }

    #[test]
    fn hanging_the_card_is_one_liquid_with_the_bar() {
        let card = Pose {
            grow: 1.0,
            ..Pose::hanging(400.0, SIZE, Side::Below)
        };
        let scene = draw_at(&card);
        // The liquid, and the grip.
        assert_eq!(scene.shapes.len(), 2);
        let liquid = &scene.shapes[0];
        assert!(liquid.distance(Point::new(400.0, 44.0 + 90.0)) < 0.0);
        assert!(liquid.distance(Point::new(400.0, 44.0 + 181.0)) > 0.0);
    }

    /// A bar from 760 to 1160 along the top of the monitor, 44 thick, with
    /// corners of `r` at either end of it, on the edge and on its back, and
    /// a card of `size` docked to it.
    fn short_bar(r: f32, size: (f32, f32)) -> Dock {
        short_bar_with(r, size, &Config::default())
    }

    fn short_bar_with(r: f32, size: (f32, f32), config: &Config) -> Dock {
        let edge = Edge {
            straight: (760.0 + r, 1160.0 - r),
            overlap: config.border.ceil(),
            ..bar()
        };
        let shape = Bar {
            ends: (760.0, 1160.0),
            rounded: (r, r),
            back: (r, r),
            past: 0.0,
            thickness: 44.0,
            hangs: None,
            curves: None,
        };
        Look::new(config).bar_dock(edge, size, Some(shape))
    }

    /// The card of `dock`, open, `pulled` out from where it hangs.
    fn stretched_to(dock: &Dock, size: (f32, f32), pulled: f32) -> Scene {
        stretched_with(dock, size, pulled, &Config::default())
    }

    fn stretched_with(dock: &Dock, size: (f32, f32), pulled: f32, config: &Config) -> Scene {
        let card = Pose {
            grow: 1.0,
            straight: dock.edge.straight,
            dock: dock.range,
            ..Pose::hanging(dock.range.0, size, Side::Below)
        };
        let card = Pose {
            across: card.across + pulled,
            ..card
        };
        let mut scene = Scene::new();
        let look = Look::new(config);
        let bar = Some(&dock.edge);
        draw(&mut scene, &dock.edge, bar, &look, &card, &Theme::builtin());
        scene
    }

    #[test]
    fn a_card_too_long_for_its_bar_hangs_from_its_middle_and_stretches_it() {
        let dock = short_bar(0.0, (560.0, 400.0));
        assert_eq!(dock.range, (960.0, 960.0));
        assert_eq!((dock.edge.edge, dock.edge.overlap), (44.0, 0.0));
        assert_eq!(dock.edge.straight, (680.0, 1240.0));
        // One that fits hangs where it may, as from any edge.
        let fits = short_bar(0.0, SIZE);
        assert_eq!(fits.range, (760.0 + 14.0 + 140.0, 1160.0 - 14.0 - 140.0));
        assert_eq!(fits.edge.straight, (760.0, 1160.0));
    }

    #[test]
    fn the_bar_s_corners_square_off_a_little_at_a_time_as_the_card_grows() {
        // A card of 348 just fits between corners of 12 with its own of 14.
        let fits = short_bar(12.0, (348.0, 180.0));
        assert_eq!(
            (fits.range, fits.edge.straight),
            ((960.0, 960.0), (772.0, 1148.0))
        );
        let square = |length| short_bar(12.0, (length, 180.0)).edge.straight.0 - 760.0;
        assert!((square(349.0) - 11.5).abs() < 1e-4);
        assert!((square(360.0) - 6.0).abs() < 1e-4);
        assert_eq!(square(380.0), 0.0);
        // And as long as the bar, its sides are the bar's.
        assert_eq!(square(400.0), 0.0);
    }

    #[test]
    fn the_card_s_surface_draws_the_bar_with_it() {
        let scene = stretched_to(&short_bar(16.0, SIZE), SIZE, 0.0);
        // The bar from 760 to 1160, round at its corners, with the card
        // hanging from its middle.
        for (x, y) in [(761.0, 22.0), (960.0, 1.0), (1159.0, 22.0), (960.0, 60.0)] {
            assert!(covered(&scene, x, y), "{x}, {y}");
        }
        for (x, y) in [(759.0, 22.0), (761.0, 1.0), (1159.0, 43.0), (1161.0, 22.0)] {
            assert!(!covered(&scene, x, y), "{x}, {y}");
        }
    }

    #[test]
    fn stretched_the_bar_runs_on_to_the_card_s_sides() {
        let size = (560.0, 400.0);
        let scene = stretched_to(&short_bar(16.0, size), size, 0.0);
        // The bar's row out to the card's sides at 680 and 1240, and not
        // beyond them, round at its back corners as the bar is, and square
        // where the card hangs from it.
        for (x, y) in [(690.0, 22.0), (1230.0, 22.0), (681.0, 22.0), (1239.0, 43.0)] {
            assert!(covered(&scene, x, y), "{x}, {y}");
        }
        for (x, y) in [(679.0, 22.0), (1241.0, 22.0), (681.0, 1.0), (1239.0, 1.0)] {
            assert!(!covered(&scene, x, y), "{x}, {y}");
        }
        // The card's sides run straight on down from there.
        assert!(covered(&scene, 681.0, 60.0) && !covered(&scene, 679.0, 60.0));
    }

    #[test]
    fn stretched_no_line_runs_between_the_bar_and_the_card() {
        // A thick border and square corners, which leave the card's fill
        // the least room to reach the bar's.
        let mut config = Config {
            border: 3.5,
            ..Config::default()
        };
        config.panel.radius = [0.0; 4];
        let size = (560.0, 400.0);
        let scene = stretched_with(&short_bar_with(16.0, size, &config), size, 0.0, &config);
        let surface = Theme::builtin().surface;
        for x in [700.0, 960.0, 1220.0] {
            for y in [39.5, 41.0, 42.5, 44.0, 45.5] {
                assert_eq!(top(&scene, x, y), Some(surface), "{x}, {y}");
            }
        }
    }

    #[test]
    fn pulled_off_the_card_lets_the_bar_draw_back() {
        let size = (560.0, 400.0);
        let scene = stretched_to(&short_bar(16.0, size), size, 120.0);
        assert!(!covered(&scene, 1200.0, 22.0) && !covered(&scene, 1158.0, 42.0));
    }

    #[test]
    fn across_a_gap_the_fill_joins_the_card_to_the_edge_as_its_line_does() {
        let e = bar();
        for tenth in 60..200 {
            let gap = tenth as f32 / 10.0;
            let card = Blob {
                along: (300.0, 500.0),
                across: (gap, 180.0),
                radii: [14.0; 4],
            };
            let layer = |inset: f32| {
                let shore = EdgeLiquid {
                    edge: &e,
                    inset,
                    blend: 25.0 + inset,
                    straight: e.straight,
                    wave: None,
                    bulge: None,
                    corners: [None, None],
                    deep: f32::INFINITY,
                };
                let reach = shore.reach(Some(&card), None);
                shore.liquid(&card, None, reach, Rgba::from_hex(0, 1.0))
            };
            // Wherever the line shows across the gap, the fill covers it.
            let middle = Point::new(400.0, 44.0 + gap / 2.0);
            if layer(0.0).distance(middle) < 0.5 {
                assert!(layer(3.0).distance(middle) < 0.0, "a gap of {gap}");
            }
        }
    }

    #[test]
    fn across_a_gap_the_fill_joins_the_neck_to_the_edge_as_its_line_does() {
        let e = bar();
        let card = Blob {
            along: (300.0, 500.0),
            across: (200.0, 400.0),
            radii: [14.0; 4],
        };
        for tenth in 0..250 {
            // A tube thinning on a neck 204 long, its end 51 along it.
            let radius = tenth as f32 / 10.0;
            let neck = Bridge {
                from: (400.0, -2.0),
                to: (400.0, 202.0),
                radius,
                blend: 60.0,
                short: 0.25,
            };
            let layer = |inset: f32| {
                let shore = EdgeLiquid {
                    edge: &e,
                    inset,
                    blend: 25.0 + inset,
                    straight: e.straight,
                    wave: None,
                    bulge: None,
                    corners: [None, None],
                    deep: f32::INFINITY,
                };
                let reach = shore.reach(Some(&card), Some(&neck));
                shore.liquid(&card, Some(neck), reach, Rgba::from_hex(0, 1.0))
            };
            // Wherever the line shows between the edge and the tube's end,
            // the fill covers it.
            let middle = Point::new(400.0, 44.0 + (49.0 - radius) / 2.0);
            if layer(0.0).distance(middle) < 0.5 {
                assert!(layer(3.0).distance(middle) < 0.0, "a radius of {radius}");
            }
        }
    }

    /// The card hanging from the bar, pulled `det` of the way to where it
    /// leaves it, out of 140 pixels.
    fn pulled(det: f32) -> Pose {
        Pose {
            grow: 1.0,
            across: 90.0 + 14.0 + 126.0 * det,
            ..Pose::hanging(400.0, SIZE, Side::Below)
        }
    }

    #[test]
    fn pulled_halfway_the_card_stretches_back_into_the_bar() {
        let liquid = &draw_at(&pulled(0.5)).shapes[0];
        // Its side, 63 out, reaches back toward the bar all along it.
        assert!(liquid.distance(Point::new(400.0, 44.0 + 20.0)) < 0.0);
        assert!(liquid.distance(Point::new(290.0, 44.0 + 20.0)) < 0.0);
        assert!(liquid.distance(Point::new(240.0, 44.0 + 20.0)) > 0.0);
    }

    #[test]
    fn near_the_break_the_bar_swells_to_the_card_under_its_middle_alone() {
        // The bar 14 out under the card's middle, the card's side 20 out.
        let liquid = &draw_at(&pulled(0.89)).shapes[0];
        assert!(liquid.distance(Point::new(400.0, 44.0 + 17.0)) < 0.0);
        assert!(liquid.distance(Point::new(300.0, 44.0 + 17.0)) > 0.0);
        assert!(liquid.distance(Point::new(400.0, 44.0 + 30.0)) < 0.0);
    }

    /// A card hanging from the left side of a frame 8 wide, its middle at
    /// `along`, whose bottom at 1072 meets it in a corner, held as
    /// `reaching` says, with lines `border` wide round the card and the
    /// frame, squashed by `stretch`.
    fn by_the_corner(along: f32, reaching: f32, border: f32, stretch: (f32, f32)) -> Scene {
        let left = Edge {
            overlap: border,
            ..left()
        };
        let bottom = Edge {
            overlap: border,
            ..bottom()
        };
        let card = Pose {
            grow: 1.0,
            straight: left.straight,
            corners: [None, Some(bottom)],
            reaching,
            stretch,
            ..Pose::hanging(along, SIZE, Side::Right)
        };
        let mut scene = Scene::new();
        let config = Config {
            border,
            ..Config::default()
        };
        draw(
            &mut scene,
            &left,
            None,
            &Look::new(&config),
            &card,
            &Theme::builtin(),
        );
        scene
    }

    /// The colour the last shape over `x`, `y` gives it.
    fn top(scene: &Scene, x: f32, y: f32) -> Option<Rgba> {
        (scene.shapes.iter().rev())
            .find(|s| s.distance(Point::new(x, y)) < 0.0)
            .map(|s| s.color())
    }

    #[test]
    fn in_a_corner_the_card_melts_into_both_edges() {
        // From 8 to 288 and from 892 down to the bottom at 1072: curving
        // into the bottom beside its right side, and into the left side
        // above its top.
        let scene = by_the_corner(982.0, 0.0, 0.0, (0.0, 0.0));
        assert!(covered(&scene, 291.0, 1071.0) && !covered(&scene, 308.0, 1060.0));
        assert!(covered(&scene, 9.0, 889.0) && !covered(&scene, 20.0, 878.0));
    }

    #[test]
    fn in_a_corner_the_card_covers_the_lines_where_both_edges_meet() {
        let surface = Theme::builtin().surface;
        let scene = by_the_corner(982.0, 0.0, 3.0, (0.0, 0.0));
        // In both edges' lines, and in the card's corner, inside its own.
        assert_eq!(top(&scene, 6.5, 1073.5), Some(surface));
        assert_eq!(top(&scene, 9.5, 1070.5), Some(surface));
    }

    #[test]
    fn stretched_into_a_corner_the_card_stays_in_its_edge() {
        let surface = Theme::builtin().surface;
        // As far as twice the shipped wobble stretches it along its edge,
        // which takes it past the bottom's line, and squashes it across.
        let scene = by_the_corner(982.0, 0.0, 3.0, (0.3, 0.0));
        // In the left side's line, past where the side runs straight.
        assert_eq!(top(&scene, 6.5, 1064.0), Some(surface));
    }

    #[test]
    fn near_a_corner_a_neck_joins_the_card_to_the_edge_across() {
        // Held, its bottom 82 above the frame's: a neck from there under
        // its middle, and none beside it.
        let scene = by_the_corner(900.0, 1.0, 0.0, (0.0, 0.0));
        assert!(covered(&scene, 148.0, 1030.0));
        assert!(!covered(&scene, 260.0, 1030.0));
        // Resting there, it hangs from its own edge alone.
        let scene = by_the_corner(900.0, 0.0, 0.0, (0.0, 0.0));
        assert!(!covered(&scene, 148.0, 1030.0));
        // Out of its reach, nothing joins them.
        let scene = by_the_corner(700.0, 1.0, 0.0, (0.0, 0.0));
        assert!(!covered(&scene, 148.0, 1000.0));
    }

    #[test]
    fn free_the_card_is_a_rounded_box_of_its_own() {
        let card = Pose {
            grow: 1.0,
            across: 600.0,
            ..Pose::hanging(400.0, SIZE, Side::Below)
        };
        let scene = draw_at(&card);
        // The card, and the grip: the bar's edge is still.
        assert_eq!(scene.shapes.len(), 2);
        let card = &scene.shapes[0];
        assert!(card.distance(Point::new(400.0, 44.0 + 600.0)) < 0.0);
        assert!(card.distance(Point::new(400.0, 44.0 + 300.0)) > 0.0);
    }
}
