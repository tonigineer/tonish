//! A box melted into an edge, without a card's life: a hover's badge, the
//! layout's tab and the notifications' column under the bar, and the sound's
//! indicator out of the monitor's right edge.

use renderer::{Liquid, Rgba, RoundedRect, Scene, Shape, Window};

use super::Edge;
use crate::config::Shadow;
use crate::hang::{self, Edges, Glow, Line};

/// A badge's box, along and across its edge, rounded `radius`, and the
/// radius of the concave corners that join it to the edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Badge {
    pub along: (f32, f32),
    pub across: (f32, f32),
    pub radius: f32,
    pub blend: f32,
}

impl Badge {
    /// The badge round what lies from `along.0` to `along.1` along its edge
    /// and `deep` out of it, from `near` across it, with the corners `e` of
    /// the whole shape ([`Edges::outside`]): its line round it, and its
    /// concave corners as large as `e` has them. Both are cut to how far it
    /// has come out, the line on its far side no wider than it is deep and
    /// the concave corners no larger than it reaches, so that nothing shows
    /// past the line of what it hangs from before it has depth.
    pub fn lined(e: &Edges, along: (f32, f32), near: f32, deep: f32) -> Badge {
        let (radius, line) = (e.radii[0], e.border);
        let out = out(deep, line);
        Badge {
            along: (along.0 - line, along.1 + line),
            across: (near - into_edge(radius, line), near + out),
            radius,
            blend: e.inverse_radius.min(out),
        }
    }

    /// The badge as one shape with its edge, as a panel's card is with the
    /// bar's (`liquid::draw`): its concave corners are arcs of that shape,
    /// so they go wherever the box goes, and no seam shows where they meet
    /// it, as one does between a box and two fillets laid side by side,
    /// which antialias the same column at a fractional position.
    ///
    /// Moved in by `inset`, it is the fill inside a line that wide, which
    /// keeps its width round the corners and runs on along the edge into
    /// the line of what it hangs from. Nothing of it shows nearer that than
    /// `from`, across the edge, or along it past the corners' far tips.
    pub fn liquid(&self, edge: &Edge, inset: f32, from: f32, color: Rgba) -> Liquid {
        let (a0, a1) = (self.along.0 + inset, self.along.1 - inset);
        let (c0, c1) = (self.across.0 + inset, self.across.1 - inset);
        let most = ((a1 - a0).min(c1 - c0) / 2.0).max(0.0);
        let [p0, p1] = edge.rect((a0, c0), (a1, c1));
        let (normal, offset) = edge.edge();
        let (lo, hi) = (self.along.0 - self.blend, self.along.1 + self.blend);
        // Past its far side by as much as the round union can raise it
        // there, where the side comes within the corners' radius of the
        // edge, and its antialiasing. Never short of `from`, which would
        // turn the bounds round into what it hangs from.
        let out = (self.across.1 + self.blend + 1.0).max(from);
        Liquid {
            p0,
            p1,
            radii: [(self.radius - inset).clamp(0.0, most); 4],
            normal,
            offset: offset - inset,
            blend: self.blend + inset,
            wave: None,
            bulge: None,
            meniscus: None,
            extent: [edge.straight.0 + inset, edge.straight.1 - inset],
            give: None,
            bounds: edge.rect((lo, from), (hi, out)),
            color,
        }
    }

    /// Its line, `line` wide, where it has one, round its fill, which shows
    /// from `cover` across the edge, over the line of what it hangs from.
    /// The line reaches into what it hangs from only as deep as that one's
    /// own line, which it joins at the concave corners: from the fill's
    /// depth, its antialiased edge would show through the fill's where both
    /// stop between two pixels, as a faint line across the badge at a scale
    /// such as 1.35.
    pub fn draw(
        &self,
        scene: &mut Scene,
        edge: &Edge,
        line: f32,
        cover: f32,
        fill: Rgba,
        outline: Line,
    ) {
        if line > 0.0 {
            outline.push(scene, self.liquid(edge, 0.0, -line, outline.color));
        }
        scene.push(self.liquid(edge, line, cover, fill));
    }

    /// Its shadow, the whole shape's, its line and concave corners
    /// included, as a card's shadow pass casts it: from the edge out, and
    /// cut past the edge, so that none falls on what it hangs from, which
    /// casts its own. Drawn before the badge, which covers its middle.
    ///
    /// Cut at the edge alone, rather than to the monitor past it as a
    /// card's is ([`Edge::beyond`]): on a surface of its own, whose edge's
    /// screen is the box, the shadow falls into the band round the box,
    /// before its origin.
    pub fn shadow(&self, scene: &mut Scene, edge: &Edge, shadow: &Shadow) {
        if !shadow.casts() {
            return;
        }
        let color = shadow.color();
        let cast =
            (self.liquid(edge, 0.0, 0.0, color)).shadow(shadow.offset(), shadow.softness, color);
        let [a, b] = cast.bounds().map(|p| edge.local((p.x, p.y)));
        let past = edge.rect((a.0, 0.0), (b.0, a.1.max(b.1).max(0.0)));
        scene.push(cast.clip(Window::new(past)));
    }

    /// The glow round its line, round the whole shape as its shadow is
    /// cast from it, and cut at the edge as its shadow is: what it hangs
    /// from glows along that edge itself. Drawn before the badge.
    pub fn glow(&self, scene: &mut Scene, edge: &Edge, glow: &Glow) {
        let whole = self.liquid(edge, 0.0, 0.0, glow.line.color);
        let [a, b] = whole.bounds().map(|p| edge.local((p.x, p.y)));
        let (w, far) = (glow.width, a.1.max(b.1).max(0.0));
        let past = edge.rect((a.0 - w, 0.0), (b.0 + w, far + w));
        glow.push(scene, whole.clip(Window::new(past)));
    }
}

/// A badge in a corner, as a badge on each of the two edges it lies
/// against, its own first, as [`joined`] has them.
pub(crate) type Joined = [(Badge, Edge); 2];

/// `badge` on `own`, lying against the edge `c` across `own`'s `end`, 0 for
/// its start, with a line `line` wide, as a badge on each of the two edges:
/// one box, which reaches into both edges, so that the two badges together
/// are it melted into both, curving out into its own edge at its side away
/// from `c` and into `c` at its far side. Each edge runs on straight past
/// the corner, where a frame's turns in a curve the box takes the place of.
pub(crate) fn joined(badge: &Badge, own: &Edge, end: usize, c: &Edge, line: f32) -> Joined {
    // Into the edge across as deep as that one's line, which may be wider
    // than its own.
    let into = into_edge(badge.radius, line.max(c.overlap));
    let past = own.screen.0 + own.screen.1;
    let (along, straight) = if end == 0 {
        (
            (c.edge - into, badge.along.1),
            (c.edge - past, own.straight.1),
        )
    } else {
        (
            (badge.along.0, c.edge + into),
            (own.straight.0, c.edge + past),
        )
    };
    let [p0, p1] = own.rect((along.0, badge.across.0), (along.1, badge.across.1));
    let (u, v) = (c.local((p0.x, p0.y)), c.local((p1.x, p1.y)));
    let c_straight = if own.edge < (c.straight.0 + c.straight.1) / 2.0 {
        (own.edge - past, c.straight.1)
    } else {
        (c.straight.0, own.edge + past)
    };
    [
        (Badge { along, ..*badge }, Edge { straight, ..*own }),
        (
            Badge {
                along: (u.0.min(v.0), u.0.max(v.0)),
                across: (u.1.min(v.1), u.1.max(v.1)),
                ..*badge
            },
            Edge {
                straight: c_straight,
                ..*c
            },
        ),
    ]
}

/// Cuts what is pushed from now on at `edge`, `deep` into it, as well as to
/// the window set already. Returns the window before, to set again after.
/// Each badge of a [`Joined`] is cut so at the other's edge, as deep into it
/// as that badge shows there: past it, its box and the concave corner at
/// its hidden end would lie over what the edge belongs to.
fn within(scene: &mut Scene, edge: &Edge, deep: f32) -> Option<Window> {
    let far = edge.screen.0 + edge.screen.1;
    let window = Window::new(edge.rect((-far, -deep), (far, far)));
    let before = scene.set_window(None);
    scene.set_window(Some(before.map_or(window, |b| window.within(b))));
    before
}

/// The shadow of a badge in a corner: its own badge's alone, since the two
/// hold the same box, whose shadow both would cast, one over the other.
pub(crate) fn joined_shadow(scene: &mut Scene, joined: &Joined, shadow: &Shadow) {
    let [(badge, edge), (_, other)] = joined;
    let before = within(scene, other, 0.0);
    badge.shadow(scene, edge, shadow);
    scene.set_window(before);
}

/// The glow of a badge in a corner: its own badge's alone, as its shadow
/// is ([`joined_shadow`]).
pub(crate) fn joined_glow(scene: &mut Scene, joined: &Joined, glow: &Glow) {
    let [(badge, edge), (_, other)] = joined;
    let before = within(scene, other, 0.0);
    badge.glow(scene, edge, glow);
    scene.set_window(before);
}

/// The whole shape of a badge in a corner in its line's colours, which
/// shows `reach` into both edges, under its fill ([`joined_fill`]).
pub(crate) fn joined_line(scene: &mut Scene, joined: &Joined, reach: f32, line: Line) {
    let others = [&joined[1].1, &joined[0].1];
    for ((badge, edge), other) in joined.iter().zip(others) {
        let before = within(scene, other, reach);
        line.push(scene, badge.liquid(edge, 0.0, -reach, line.color));
        scene.set_window(before);
    }
}

/// The fill of a badge in a corner, inside a line `line` wide, over both
/// edges' lines.
///
/// It is cut a pixel deeper into the other's edge than its shadow and its
/// line are, as far as its box runs straight there ([`into_edge`]). The cut
/// is antialiased, and falls inside a physical pixel wherever the badge's
/// surface, on whole logical pixels with a band that rounds by itself, lies
/// off the frame's grid, as at a scale of 1.25: cut where they are, the
/// fill would cover a part of that pixel alone, and its shadow, its line or
/// what lies under the surface would show as a line along the frame.
pub(crate) fn joined_fill(scene: &mut Scene, joined: &Joined, line: f32, color: Rgba) {
    let others = [&joined[1].1, &joined[0].1];
    for ((badge, edge), other) in joined.iter().zip(others) {
        let before = within(scene, other, other.overlap + 1.0);
        scene.push(badge.liquid(edge, line, -edge.overlap, color));
        scene.set_window(before);
    }
}

/// How far a badge `deep` out of its edge reaches with its line `line`
/// wide: the line on its far side is no wider than the badge is deep, so
/// that nothing shows past the line of what it hangs from before it has
/// depth.
pub(crate) fn out(deep: f32, line: f32) -> f32 {
    deep + line.min(deep)
}

/// How far past its sides along its edge a badge whose whole shape has the
/// corners `e` ([`Edges::outside`]) takes room: its line, and the concave
/// corners that curve out of the line's outside. Whatever hangs a badge
/// keeps it this far from the ends of its edge's straight part, where the
/// concave corners have room.
pub(crate) fn beside(e: &Edges) -> f32 {
    e.border + e.inverse_radius
}

/// How deep a badge rounded `radius`, with a line `line` wide, reaches into
/// what it hangs from: deep enough that its corners there hide in it, and
/// that the fill a line's width in still reaches past that one's line, which
/// it covers where they join, as a panel's card reaches into the bar.
pub(crate) fn into_edge(radius: f32, line: f32) -> f32 {
    radius.max(line) + line + 1.0
}

/// An underlined badge's line, a pixel in from its sides, from the edge to
/// its far side, under its fill with its far side drawn in. What the fill
/// leaves of it is a line along the far side that thins round the far
/// corners to nothing at the sides. As wide as the fill, the line's colour
/// would show along their antialiased sides. At the end `against` names, 0
/// for its start, the badge lies against an edge across, there along the
/// edge, and the line runs on square to it.
pub(crate) fn underline(
    scene: &mut Scene,
    edge: &Edge,
    badge: &Badge,
    color: Rgba,
    against: Option<(usize, f32)>,
) {
    let far = badge.across.1;
    if far <= 0.0 {
        return;
    }
    // Square at the edge, where the surface of what it hangs from meets it.
    let mut radii = [0.0; 4];
    for corner in hang::far(edge.side) {
        radii[corner] = (badge.radius - 1.0).clamp(0.0, far / 2.0);
    }
    let mut ends = [badge.along.0 + 1.0, badge.along.1 - 1.0];
    if let Some((end, at)) = against {
        ends[end] = at;
        radii[hang::far(edge.side)[end]] = 0.0;
    }
    let [p0, p1] = edge.rect((ends[0], 0.0), (ends[1], far));
    scene.push(RoundedRect {
        p0,
        p1,
        radii,
        color,
    });
}
