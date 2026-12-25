//! Positions along and across an edge a card hangs from: the bar's, the
//! frame's, or the monitor's own.

use engine::Side;
use renderer::{Point, Rgba, Window};

/// Positions on the monitor by how far along the edge, as the monitor
/// counts along it, and how far away from the edge, so that one piece of
/// geometry serves every side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// The side of the edge the card is on.
    pub side: Side,
    /// Where the edge is across: the monitor's y for an edge along the top
    /// or bottom, its x for one down a side.
    pub edge: f32,
    /// How far the card reaches over the edge's border, which it covers
    /// where they meet, so that no line runs between them.
    pub overlap: f32,
    /// The monitor's size, which clips everything.
    pub screen: (f32, f32),
    /// Where the edge runs straight, along it, before the corners at its
    /// ends round off.
    pub straight: (f32, f32),
    /// Set on the bar's edge, where the card's surface draws the bar.
    pub bar: Option<Bar>,
}

/// The bar, as the card's surface draws it while the card is out, together
/// with the card as one liquid, so that the two move as one and meet without
/// a seam, which two surfaces drawn apart never quite do. The bar's own
/// surface draws nothing meanwhile. The bar becomes a card longer than it, as
/// [`Dock::island`] has it, and stretches to one that isn't the island, such
/// as one a hand took by its grip: its ends run on along the edge until its
/// sides are the card's, and draw back as the card folds or leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Along the edge, the bar's ends.
    pub ends: (f32, f32),
    /// The radii of its corners at those ends, on the edge, and on its back,
    /// along what it is anchored to.
    pub rounded: (f32, f32),
    pub back: (f32, f32),
    /// How far its back reaches past what it is anchored to, which cuts
    /// off its line there, as [`Panel::back_past`](crate::panel::Panel::back_past)
    /// says.
    pub past: f32,
    /// How far its back is from the edge, across.
    pub thickness: f32,
    /// What it hangs from, if no gap keeps it off that: how far that is from
    /// the edge, short of its back where a frame runs along the monitor's
    /// edge, and the radius of the concave corners its back curves out into
    /// it with, 0 where its own corners lie on it.
    pub hangs: Option<(f32, f32)>,
    /// The colour of those corners, where they belong to the frame, which
    /// may have its own.
    pub curves: Option<Rgba>,
    /// Along the edge, how far its straight part runs on at each end past
    /// its own, toward the edge across it there, while a card is in the
    /// corner between the two: a bar shorter than its edge, the edge across
    /// and the card would close off a pocket of wallpaper between them. Its
    /// corner on the edge squares off over the first pixels, and its end
    /// runs on from there. 0 at rest.
    pub reach: (f32, f32),
    /// Along the edge, where the edges across its ends are, as
    /// [`Edge::across_end`] finds them, for a bar that hangs: as far as its
    /// ends run on. An end that gets there runs on into that edge over its
    /// line, one border wide, so that no line shows between the two. With
    /// each, the radius of the frame's curve from what the bar hangs from
    /// into it, and 0 without a frame.
    pub sides: [Option<(f32, f32)>; 2],
    /// Whether it casts its shadow, as on its own surface: not inside a
    /// frame, whose tiles draw its body under its surface.
    pub casts: bool,
}

impl Bar {
    /// Along the edge, where its edge runs straight, between its corners.
    pub fn straight(&self) -> (f32, f32) {
        (self.ends.0 + self.rounded.0, self.ends.1 - self.rounded.1)
    }

    /// How far behind its edge its island starts: at what it hangs from, the
    /// frame's inside or the monitor's edge, or at its own back where it
    /// floats.
    pub(crate) fn behind(&self) -> f32 {
        self.hangs.map_or(self.thickness, |(from, _)| from)
    }

    /// How far something `length` long along the edge, its line included,
    /// reaches past each of the bar's ends from the bar's middle. Past them,
    /// the bar becomes it, as [`Dock::island`] has it for a card.
    pub fn overhang(&self, length: f32) -> f32 {
        (length - (self.ends.1 - self.ends.0)) / 2.0
    }

    /// Moved `by` along its edge, as its edge's `straight` moves on a
    /// surface whose corner is `by` along the monitor.
    pub fn along(&self, by: f32) -> Bar {
        Bar {
            ends: (self.ends.0 + by, self.ends.1 + by),
            sides: self.sides.map(|s| s.map(|(x, r)| (x + by, r))),
            ..*self
        }
    }
}

/// An edge a card can hang from, and where along it its middle may hang:
/// far enough in from the ends of the straight edge for its concave
/// corners, which past them would curve out of nothing. Where another edge
/// meets it across an end, as two sides of the frame do, the card may sit
/// in the corner instead, against both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    pub edge: Edge,
    pub range: (f32, f32),
    /// The edges across its start and its end, as [`Edge::across_end`]
    /// finds them.
    pub corners: [Option<Edge>; 2],
    /// The card is longer than the bar, which becomes the card rather than
    /// stretching to it with the card below: one shape, hung from what the
    /// bar hangs from, or floating where a gap has the bar float, as
    /// [`Pose::island`](super::Pose::island) has it.
    pub island: bool,
}

/// How far apart two edges may end and still meet in a corner: round the
/// frame's curve inside, or the monitor's round corner, between them.
const CORNER: f32 = 96.0;

/// How far past a side's start an edge across it may lie and still meet it
/// there. The bar's edge lands on a whole logical pixel
/// ([`landing::landed`](crate::landing::landed)), up to half a logical
/// pixel from where the shell put it, while the sides start where the
/// shell put them: at a `scale` of 1.25, a bar 22 thick lands at 22.4, and
/// the side below it starts at 22. Half a logical pixel is at most 1 of
/// tonish's pixels, at the smallest `scale`, 0.5.
const LANDED: f32 = 1.0;

impl Edge {
    pub fn at(&self, along: f32, across: f32) -> Point {
        let e = self.edge;
        match self.side {
            Side::Below => Point::new(along, e + across),
            Side::Above => Point::new(along, e - across),
            Side::Right => Point::new(e + across, along),
            Side::Left => Point::new(e - across, along),
        }
    }

    /// Along and across, of a point on the monitor.
    pub fn local(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let e = self.edge;
        match self.side {
            Side::Below => (x, y - e),
            Side::Above => (x, e - y),
            Side::Right => (y, x - e),
            Side::Left => (y, e - x),
        }
    }

    /// A motion along and across, on the monitor.
    pub fn vector(&self, v: (f32, f32)) -> (f32, f32) {
        vector(self.side, v)
    }

    /// Along and across, of a motion on the monitor.
    pub fn local_vector(&self, (x, y): (f32, f32)) -> (f32, f32) {
        match self.side {
            Side::Below => (x, y),
            Side::Above => (x, -y),
            Side::Right => (y, x),
            Side::Left => (y, -x),
        }
    }

    /// Whether along on this edge is across on `other`.
    pub fn turned(&self, other: &Edge) -> bool {
        let flat = |s: Side| matches!(s, Side::Above | Side::Below);
        flat(self.side) != flat(other.side)
    }

    /// The one of `others` that meets this edge across the start of its
    /// straight part, at `end` 0, or across its end, at 1: square to it,
    /// facing back along it, and with its own straight part starting near
    /// this edge, as two sides of a frame meet round the curve between
    /// them. It may lie up to `LANDED` past that end, inside the straight
    /// part, where a landed edge comes to lie.
    pub fn across_end(&self, end: usize, others: &[Edge]) -> Option<Edge> {
        let (at, back) = if end == 0 {
            (self.straight.0, 1.0)
        } else {
            (self.straight.1, -1.0)
        };
        let along = |(x, y): (f32, f32)| match self.side {
            Side::Above | Side::Below => x,
            Side::Left | Side::Right => y,
        };
        let gap = |o: &Edge| (o.edge - at) * back;
        (others.iter().copied())
            .filter(|o| self.turned(o) && along(o.vector((0.0, 1.0))) * back > 0.0)
            .filter(|o| {
                let near = (o.straight.0 - self.edge).abs();
                let near = near.min((o.straight.1 - self.edge).abs());
                (-CORNER..=LANDED).contains(&gap(o)) && near <= CORNER
            })
            .min_by(|a, b| gap(b).total_cmp(&gap(a)))
    }

    /// How far behind it the island of the bar it describes starts, as
    /// [`Bar::behind`] has it, and 0 where it describes no bar.
    pub(super) fn behind(&self) -> f32 {
        self.bar.map_or(0.0, |s| s.behind())
    }

    /// Moved `by` out toward the card.
    pub fn moved(&self, by: f32) -> Edge {
        let edge = match self.side {
            Side::Below | Side::Right => self.edge + by,
            Side::Above | Side::Left => self.edge - by,
        };
        Edge { edge, ..*self }
    }

    /// The box between two corners given along and across, in either order.
    pub fn rect(&self, (a0, c0): (f32, f32), (a1, c1): (f32, f32)) -> [Point; 2] {
        let (p, q) = (self.at(a0, c0), self.at(a1, c1));
        [
            Point::new(p.x.min(q.x), p.y.min(q.y)),
            Point::new(p.x.max(q.x), p.y.max(q.y)),
        ]
    }

    /// Cut to the monitor, for the bounds of a [`Liquid`](renderer::Liquid),
    /// past which the CPU computes nothing, and for the box of a surface,
    /// which can't lie past it.
    pub(crate) fn clip(&self, [p0, p1]: [Point; 2]) -> [Point; 2] {
        [
            Point::new(p0.x.max(0.0), p0.y.max(0.0)),
            Point::new(p1.x.min(self.screen.0), p1.y.min(self.screen.1)),
        ]
    }

    /// The monitor on the card's side of the edge, which what a card casts
    /// is cut to, fading in over `fade` from the edge.
    pub(super) fn beyond(&self, fade: f32) -> Window {
        let rect = self.rect((0.0, 0.0), (self.along_screen(), self.across_screen()));
        Window {
            rect,
            fade: match self.side {
                Side::Right => [fade, 0.0, 0.0, 0.0],
                Side::Below => [0.0, fade, 0.0, 0.0],
                Side::Left => [0.0, 0.0, fade, 0.0],
                Side::Above => [0.0, 0.0, 0.0, fade],
            },
        }
    }

    /// The side of the edge away from the card, as a
    /// [`Liquid`](renderer::Liquid) takes it.
    pub fn edge(&self) -> (Point, f32) {
        let e = self.edge;
        match self.side {
            Side::Below => (Point::new(0.0, 1.0), e),
            Side::Above => (Point::new(0.0, -1.0), -e),
            Side::Right => (Point::new(1.0, 0.0), e),
            Side::Left => (Point::new(-1.0, 0.0), -e),
        }
    }

    fn along_screen(&self) -> f32 {
        along_across(self.side, self.screen).0
    }

    fn across_screen(&self) -> f32 {
        match self.side {
            Side::Below => self.screen.1 - self.edge,
            Side::Above => self.edge,
            Side::Right => self.screen.0 - self.edge,
            Side::Left => self.edge,
        }
    }

    /// Where the middle of a card `half` its length and depth from it may
    /// go: whole on the monitor with its line `line` wide round it, and no
    /// nearer the edge than where it hangs.
    pub fn keep(&self, (l, a): (f32, f32), line: f32, (along, across): (f32, f32)) -> (f32, f32) {
        let l = l + line;
        let along_max = (self.along_screen() - l).max(l);
        let across_max = (self.across_screen() - a - line).max(a);
        (along.clamp(l, along_max), across.clamp(a, across_max))
    }
}

/// As [`Edge::vector`], for any edge on `side`.
pub(super) fn vector(side: Side, (along, across): (f32, f32)) -> (f32, f32) {
    match side {
        Side::Below => (along, across),
        Side::Above => (along, -across),
        Side::Right => (across, along),
        Side::Left => (-across, along),
    }
}

/// Of a width and a height on the monitor, the one along an edge on `side`
/// and the one across it.
pub(crate) fn along_across(side: Side, (w, h): (f32, f32)) -> (f32, f32) {
    match side {
        Side::Above | Side::Below => (w, h),
        Side::Left | Side::Right => (h, w),
    }
}

/// `along` moved into `range`, where a card's middle may hang, or to its
/// start where the card is too long for it and it ends before it starts.
pub(super) fn within(range: (f32, f32), along: f32) -> f32 {
    along.clamp(range.0, range.1.max(range.0))
}

/// Along an edge whose `corners` are the edges across its ends, where the
/// middle of a card `half` long either side of it sits in the corner at
/// the start and at the end, against the edge across.
pub(crate) fn flush_at(corners: &[Option<Edge>; 2], half: f32) -> [Option<f32>; 2] {
    [
        corners[0].map(|c| c.edge + half),
        corners[1].map(|c| c.edge - half),
    ]
}

/// Where a card's middle comes to rest headed for `along`: in a corner,
/// against the edge across too, from within `snap` of where it sits there,
/// `flush`; else as near as `range` lets it hang. The same for a card let
/// go near a corner and for a panel that opens near one, so that the two
/// never come to rest apart.
pub(crate) fn rest(along: f32, range: (f32, f32), flush: [Option<f32>; 2], snap: f32) -> f32 {
    match flush {
        [Some(f), _] if along - f <= snap => f,
        [_, Some(f)] if f - along <= snap => f,
        _ => within(range, along),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liquid::fixtures::{bar, bottom, left};

    #[test]
    fn the_frame_s_sides_meet_in_its_corners() {
        let bar = Edge {
            straight: (24.0, 1896.0),
            ..bar()
        };
        let (bottom, left) = (bottom(), left());
        let right = Edge {
            side: Side::Left,
            edge: 1912.0,
            ..left
        };
        let all = [bar, bottom, left, right];
        assert_eq!(left.across_end(0, &all), Some(bar));
        assert_eq!(left.across_end(1, &all), Some(bottom));
        assert_eq!(bottom.across_end(0, &all), Some(left));
        assert_eq!(bottom.across_end(1, &all), Some(right));
        // A shorter bar, far from the corners, meets no side.
        let short = Edge {
            straight: (460.0, 1460.0),
            ..bar
        };
        assert_eq!(short.across_end(0, &[short, left, right]), None);
    }

    /// At a `scale` of 1.25, a bar 22 thick lands its edge at 22.4, while
    /// the monitor's side below it starts at 22.
    #[test]
    fn a_side_meets_a_bar_whose_edge_landed_just_past_its_start() {
        let side = Edge {
            edge: 0.0,
            straight: (22.0, 1080.0),
            ..left()
        };
        let landed = Edge {
            edge: 22.4,
            ..bar()
        };
        assert_eq!(side.across_end(0, &[landed, side]), Some(landed));
        // Further in than a landing moves an edge, it is no corner.
        let further = Edge {
            edge: 24.0,
            ..bar()
        };
        assert_eq!(side.across_end(0, &[further, side]), None);
    }

    #[test]
    fn a_motion_turns_with_the_edge() {
        for side in [Side::Below, Side::Above, Side::Right, Side::Left] {
            let e = Edge {
                side,
                edge: 30.0,
                straight: (0.0, 1080.0),
                ..bar()
            };
            assert_eq!(e.moved(5.0).at(100.0, 0.0), e.at(100.0, 5.0), "{side:?}");
            let p = e.at(100.0, 40.0);
            let q = e.at(103.0, 44.0);
            assert_eq!(e.vector((3.0, 4.0)), (q.x - p.x, q.y - p.y), "{side:?}");
            assert_eq!(e.local_vector(e.vector((3.0, 4.0))), (3.0, 4.0));
            assert_eq!(e.local((p.x, p.y)), (100.0, 40.0));
        }
    }

    #[test]
    fn the_card_stays_whole_on_the_monitor() {
        let f = bar();
        assert_eq!(
            f.keep((140.0, 90.0), 0.0, (0.0, 5000.0)),
            (140.0, 1080.0 - 44.0 - 90.0)
        );
        assert_eq!(f.keep((140.0, 90.0), 0.0, (900.0, 0.0)), (900.0, 90.0));
    }
}
