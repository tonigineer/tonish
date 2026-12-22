//! Where a card is and what its liquid is doing, at one moment.

use engine::Side;
use renderer::Point;

use super::Edge;
use super::edge::along_across;
use crate::motion::smoothstep;

/// The grip: its width and height, how far down from the card's top it
/// sits, and the larger stretch that takes the pointer, as pleama's. It is
/// along the top whatever edge the card hangs from, where a hand looks for
/// it.
pub(super) const GRIP: (f32, f32) = (30.0, 3.0);
pub(super) const GRIP_IN: f32 = 9.0;
const GRIP_HIT: (f32, f32) = (132.0, 18.0);

/// The square round the card's button that takes the pointer, larger than
/// the button, which a hand finds more easily.
const BUTTON_HIT: f32 = 26.0;

/// Where the card starts to leave its edge: its middle this many pixels
/// further out than where it hangs, as pleama's.
const LEAVE: f32 = 14.0;

/// How far a held card has left its edge, as [`Pose::detached`] counts it,
/// when the liquid lets go of it: just short of all the way, where the bridge
/// has all but closed on its own.
pub(crate) const BREAKS: f32 = 0.95;

/// How far off a card the liquid has let go of, the edge and the card begin to
/// reach for each other, and where the two drops have met, as shares of the
/// way to where it lets go: so much nearer than that, as two drops hold on
/// longer than they reach, that a card near either never flickers.
pub(super) const REACHES: f32 = 0.85;
const MEETS: f32 = 0.45;

/// Closer than this to its edge, in pixels, a card's side is wet the further
/// along the nearer it is, whatever the bond says, and all along within 2
/// pixels: the last of the gap closes from the bridge outward, rather than
/// stand as a slit until the bond has caught up.
const WETS: f32 = 26.0;

/// The same for a card at rest beside an edge across from its own, which
/// hangs from its own alone unless it all but touches the other.
const CLINGS: f32 = 12.0;

/// How wide the bridge is, as a [`Pose::bond`], `det` of the way to where it
/// lets go, `thickness` as [`Look::thickness`](super::Look::thickness): its
/// volume stays, so it narrows fast at first and then slower, and a thicker
/// one later.
pub(crate) fn held(det: f32, thickness: f32) -> f32 {
    (1.0 - det.clamp(0.0, 1.0)).powf(1.8 / thickness.max(0.1))
}

/// The bond of a card the liquid has let go of, `det` of the way out: the
/// drops rise as it nears, and meet.
pub(crate) fn nearing(det: f32, thickness: f32) -> f32 {
    let near = smoothstep(REACHES, MEETS, det);
    -1.0 + near * (1.0 + held(det.min(MEETS), thickness))
}

/// `bond` for a card whose side is `gap` out of an edge, wet as [`WETS`] has
/// it while `held`, as 1, and as [`CLINGS`] has it at rest, as 0.
pub(crate) fn wet(bond: f32, gap: f32, held: f32) -> f32 {
    let within = CLINGS + (WETS - CLINGS) * held;
    bond + (1.0 - bond) * smoothstep(within, 2.0, gap)
}

/// A bridge reaches the card while its foot, under the card's middle, is at
/// least `BRIDGE_ROOM` and `OFF_BAR` in from the ends of the straight edge,
/// and thins away to nothing over `OFF_BAR` closer to them, so that it never
/// hangs from the very end of a bar, or from nothing.
const BRIDGE_ROOM: f32 = 40.0;
const OFF_BAR: f32 = 40.0;

/// Where the card is and how it moves, in the terms of the [`Edge`] it
/// hangs from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The middle of the card, along the edge and away from it. It hangs
    /// from the edge with its middle half its depth out.
    pub along: f32,
    pub across: f32,
    /// Its width and height on the monitor, in logical pixels: what it
    /// holds, inside its line.
    pub size: (f32, f32),
    /// The width of its line, outside what it holds, as
    /// [`Card::border`](super::Card::border) has it.
    pub line: f32,
    /// 0 shut, 1 open, past 1 while it bounces.
    pub grow: f32,
    /// How much it stretches along and across, from how fast it moves.
    pub stretch: (f32, f32),
    /// The edge kicked when the bridge breaks or joins, or the card docks, in
    /// pixels out of it.
    pub bounce: f32,
    /// Waves on the edge: where they started along it, and seconds
    /// since.
    pub ripple: Option<(f32, f32)>,
    /// 0 to 1, as the pointer is over the grip or holds it.
    pub grip: f32,
    /// How far its middle goes out from where it hangs before the bridge
    /// breaks.
    pub reach: f32,
    /// 0 to 1, as the pin shows that it is docked away from the bar, and
    /// more while the pointer is over it.
    pub pin: f32,
    /// Along the edge, where its middle may hang.
    pub dock: (f32, f32),
    /// As [`Edge::straight`].
    pub straight: (f32, f32),
    /// As [`Dock::corners`](super::Dock::corners).
    pub corners: [Option<Edge>; 2],
    /// 0 to 1, as the edges across its corners reach out to it with bridges
    /// of their own: only while it is held, since only a hand takes it into
    /// a corner, and resting beside one, it hangs from its own edge alone.
    pub reaching: f32,
    /// What the liquid between it and the edge is doing: one value for all of
    /// it, so that nothing about it ever switches. At 1 it is as wide as the
    /// card, from there to 0 a bridge that narrows, at 0 the two sides of the
    /// bridge meet and it parts, and from there to -1 the two drops it leaves
    /// draw back into the edge and the card. Reaching for each other again,
    /// the edge and the card go the same way back.
    pub bond: f32,
    /// Along the edge, where the liquid stands on it, a little behind a card
    /// that moves along it.
    pub foot: f32,
    /// How much further along the liquid is for each pixel out of the edge.
    pub lean: f32,
    /// How high the two drops stood as the bridge parted: half the gap then.
    /// Infinite while they reach for each other, over half the gap there is.
    pub parted: f32,
    /// How far the liquid has drawn its side at `drawn_by` out, below 0 as
    /// that springs back in, and how far what trails its motion across and
    /// down does so, as [`Give`](renderer::shapes::Give) has them: which part
    /// of it trails is its form's.
    pub drawn: f32,
    pub drawn_by: Side,
    pub swing: f32,
    pub sag: f32,
    /// 1 shows the grip, 0 leaves it out, on a card no hand takes, which only
    /// shows something while the pointer rests on what it hangs from.
    pub handle: f32,
    /// How far its far side hangs past its depth, in pixels, as it lands
    /// out of the edge and springs back, as a drop does.
    pub landing: f32,
    /// How far what it holds shows, from 0 to 1.
    pub shown: f32,
    /// 0 to 1, as it is the bar's island ([`Dock::island`](super::Dock::island)):
    /// the bar grown into it, out of the bar's box rather than out of its
    /// edge, and its box where the bar was, hung from what the bar hangs
    /// from or floating as it does, rather than hung from the bar's edge. At
    /// 0 it hangs from the bar's edge as any card, and the bar stretches to
    /// it.
    pub island: f32,
    /// How deep the bar's row is at its near side, as the island of a
    /// widget's panel, which holds the bar's widgets there above what it
    /// holds, so that they keep their place and take their presses: 0
    /// elsewhere.
    pub row: f32,
}

impl Pose {
    /// How much of it the liquid can reach from the straight part of its
    /// edge, from 1 to 0 as its middle goes out past an end of that.
    pub(crate) fn over(&self, side: Side) -> f32 {
        let pulled = self.pulled(side);
        let off = self.detached(side) - pulled;
        1.0 - (off / (1.0 - pulled).max(1e-3)).clamp(0.0, 1.0)
    }

    /// Its length along the edge.
    pub fn length(&self, side: Side) -> f32 {
        along_across(side, self.size).0
    }

    /// Its depth away from the edge.
    pub fn depth(&self, side: Side) -> f32 {
        along_across(side, self.size).1
    }

    /// Half its length and depth, as [`Edge::keep`] takes them.
    pub fn half(&self, side: Side) -> (f32, f32) {
        (self.length(side) / 2.0, self.depth(side) / 2.0)
    }

    /// Where a card of `size` hangs from the edge, `along` it.
    pub fn hanging(along: f32, size: (f32, f32), side: Side) -> Self {
        Self {
            along,
            across: along_across(side, size).1 / 2.0,
            size,
            line: 0.0,
            grow: 0.0,
            stretch: (0.0, 0.0),
            bounce: 0.0,
            ripple: None,
            grip: 0.0,
            reach: 140.0,
            pin: 0.0,
            dock: (f32::NEG_INFINITY, f32::INFINITY),
            straight: (f32::NEG_INFINITY, f32::INFINITY),
            corners: [None, None],
            reaching: 0.0,
            bond: 1.0,
            foot: along,
            lean: 0.0,
            parted: f32::INFINITY,
            drawn: 0.0,
            drawn_by: side,
            swing: 0.0,
            sag: 0.0,
            handle: 1.0,
            landing: 0.0,
            shown: 0.0,
            island: 0.0,
            row: 0.0,
        }
    }

    /// How far it has pulled away from the edge: 0 hanging, 1 as the bridge
    /// breaks.
    pub fn pulled(&self, side: Side) -> f32 {
        let pulled = self.across - self.depth(side) / 2.0;
        ((pulled - LEAVE) / (self.reach - LEAVE)).clamp(0.0, 1.0)
    }

    /// From 1 to 0, how much it still gives near the edges across its corners:
    /// none at all by where they reach for it, since two shapes make up the
    /// card there. By how far off they are alone, so that it is the same from
    /// either edge as the card changes from one to the other.
    pub(crate) fn gives(&self, edge: &Edge) -> f32 {
        let m = edge.at(self.along, self.across);
        (self.corners.iter().flatten()).fold(1.0, |least, c| {
            let out = c.local((m.x, m.y)).1 - self.depth(c.side) / 2.0;
            let far = (out - LEAVE) / (self.reach - LEAVE);
            least.min(smoothstep(1.0, 1.3, far))
        })
    }

    /// Along the edge, where its middle is when it sits in the corner at
    /// its start and at its end, its line against the edge across it there.
    pub fn flush(&self, side: Side) -> [Option<f32>; 2] {
        super::edge::flush_at(&self.corners, self.length(side) / 2.0 + self.line)
    }

    /// How far it has left the edge: as [`Pose::pulled`], and free too
    /// where no bridge could reach it from the straight edge, which reaches
    /// into a corner, where the edge across holds the card too.
    pub fn detached(&self, side: Side) -> f32 {
        let [f0, f1] = self.flush(side);
        // Anywhere it may dock, it is fully joined, however short it is:
        // nearer the ends than `BRIDGE_ROOM` and `OFF_BAR` would leave a
        // small card docked by an end hanging by a thinning bridge.
        let lo = (self.straight.0 + BRIDGE_ROOM + OFF_BAR).min(self.dock.0);
        let hi = (self.straight.1 - BRIDGE_ROOM - OFF_BAR).max(self.dock.1);
        let (lo, hi) = (f0.map_or(lo, |f| f.min(lo)), f1.map_or(hi, |f| f.max(hi)));
        // A straight edge too short for that, as a short bar's is, holds it
        // from its middle.
        let (lo, hi) = if lo > hi {
            let middle = (lo + hi) / 2.0;
            (middle, middle)
        } else {
            (lo, hi)
        };
        let off = (lo - self.along).max(self.along - hi).max(0.0);
        self.pulled(side).max(smoothstep(0.0, OFF_BAR, off))
    }

    pub fn opened(&self) -> f32 {
        self.shown
    }

    /// Its corners once it is open, where it is now, inside its line, which
    /// takes the pointer too ([`Card::outline`](super::Card::outline)).
    /// As the bar's island, they are where its box is drawn, up over the
    /// bar, so that what it holds, the pointer and its button stay on it.
    pub fn rect(&self, edge: &Edge) -> [Point; 2] {
        let (l, a) = self.half(edge.side);
        let across = self.across - self.island * edge.behind();
        edge.rect((self.along - l, across - a), (self.along + l, across + a))
    }

    /// As [`Pose::rect`], without the bar's row it holds as an island: what
    /// it holds, its heading and its grip below the bar's widgets.
    pub fn content(&self, edge: &Edge) -> [Point; 2] {
        let (l, a) = self.half(edge.side);
        let across = self.across - self.island * edge.behind();
        edge.rect(
            (self.along - l, across - a + self.row),
            (self.along + l, across + a),
        )
    }

    /// Whether `at`, on the monitor, is on the bar's row it holds, rather
    /// than on what it holds.
    pub fn on_row(&self, edge: &Edge, at: (f32, f32)) -> bool {
        let across = self.across - self.island * edge.behind() - self.depth(edge.side) / 2.0;
        self.row > 0.0 && edge.local(at).1 < across + self.row
    }

    /// Whether `at`, on the monitor, is on its button, `button` in from its
    /// right side and down from its top.
    pub fn on_button(&self, edge: &Edge, button: (f32, f32), (x, y): (f32, f32)) -> bool {
        let [p0, p1] = self.content(edge);
        let (cx, cy) = (p1.x - button.0, p0.y + button.1);
        (x - cx).abs() <= BUTTON_HIT / 2.0 && (y - cy).abs() <= BUTTON_HIT / 2.0
    }

    /// Whether `at`, on the monitor, is on its grip.
    pub fn on_grip(&self, edge: &Edge, (x, y): (f32, f32)) -> bool {
        let [p0, p1] = self.content(edge);
        (x - (p0.x + p1.x) / 2.0).abs() <= GRIP_HIT.0 / 2.0
            && (p0.y..p0.y + GRIP_HIT.1).contains(&y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liquid::fixtures::{SIZE, bar, bottom, left};

    #[test]
    fn a_bridge_reaches_a_card_only_from_under_the_bar() {
        // A bar from 100 to 800; the bridge's foot reaches to 720 whole, and
        // thins away by 760.
        let mut card = Pose {
            dock: (254.0, 646.0),
            straight: (100.0, 800.0),
            ..Pose::hanging(400.0, SIZE, Side::Below)
        };
        assert_eq!(card.detached(Side::Below), 0.0);
        // Past where it docks, but under the bar.
        card.along = 720.0;
        assert_eq!(card.detached(Side::Below), 0.0);
        card.along = 740.0;
        assert!(card.detached(Side::Below) > 0.0);
        card.along = 760.0;
        assert_eq!(card.detached(Side::Below), 1.0);
    }

    /// A card 100 long, docked by the start of an edge from 100 to 800, its
    /// middle 50 in, nearer than a bridge's room.
    #[test]
    fn docked_anywhere_it_may_a_small_card_is_fully_joined() {
        let card = Pose {
            dock: (150.0, 750.0),
            straight: (100.0, 800.0),
            ..Pose::hanging(150.0, (100.0, 60.0), Side::Below)
        };
        assert_eq!(card.detached(Side::Below), 0.0);
        // Past where it may dock, it leaves the edge's end as before.
        let past = Pose {
            along: 110.0,
            ..card
        };
        assert!(past.detached(Side::Below) > 0.0);
    }

    #[test]
    fn a_straight_edge_too_short_for_a_bridge_s_room_holds_it_from_its_middle() {
        // Docked at its middle alone, as a short bar has it.
        let at = |along| {
            Pose {
                straight: (900.0, 1020.0),
                dock: (960.0, 960.0),
                ..Pose::hanging(along, SIZE, Side::Below)
            }
            .detached(Side::Below)
        };
        assert_eq!(at(960.0), 0.0);
        assert!(at(1000.0) > 0.5, "{}", at(1000.0));
    }

    #[test]
    fn in_a_corner_a_bridge_still_reaches_it() {
        // Hanging from the left side of a frame 8 wide, against its bottom
        // at 1072.
        let card = Pose {
            straight: (60.0, 1056.0),
            corners: [None, Some(bottom())],
            ..Pose::hanging(982.0, SIZE, Side::Right)
        };
        assert_eq!(card.flush(Side::Right), [None, Some(982.0)]);
        assert_eq!(card.detached(Side::Right), 0.0);
    }

    #[test]
    fn the_grip_is_along_the_top_whatever_the_card_hangs_from() {
        let left = left();
        // From 8 to 288, and from 400 to 580.
        let card = Pose::hanging(490.0, SIZE, Side::Right);
        assert!(card.on_grip(&left, (148.0, 400.0 + 9.0)));
        assert!(!card.on_grip(&left, (8.0 + 9.0, 490.0)));
        let bottom = Edge {
            edge: 1080.0,
            ..bottom()
        };
        let card = Pose::hanging(400.0, SIZE, Side::Above);
        assert!(card.on_grip(&bottom, (400.0, 1080.0 - 180.0 + 9.0)));
        assert!(!card.on_grip(&bottom, (400.0, 1080.0 - 9.0)));
    }

    #[test]
    fn a_card_of_any_size_hangs_as_deep_as_it_is() {
        let card = Pose::hanging(400.0, (200.0, 120.0), Side::Below);
        assert_eq!(card.across, 60.0);
        let [p0, p1] = card.rect(&bar());
        assert_eq!(
            (p0, p1),
            (Point::new(300.0, 44.0), Point::new(500.0, 164.0))
        );
        let across = Pose::hanging(400.0, (200.0, 120.0), Side::Right);
        assert_eq!(across.across, 100.0);
    }

    #[test]
    fn a_card_leaves_the_bar_between_14_and_140_pixels_out() {
        let mut card = Pose::hanging(400.0, SIZE, Side::Below);
        assert_eq!(card.detached(Side::Below), 0.0);
        card.across += 14.0 + 63.0;
        assert_eq!(card.detached(Side::Below), 0.5);
        card.across += 100.0;
        assert_eq!(card.detached(Side::Below), 1.0);
    }

    #[test]
    fn the_grip_is_in_the_middle_of_the_cards_edge_at_the_bar() {
        let card = Pose::hanging(400.0, SIZE, Side::Below);
        assert!(card.on_grip(&bar(), (400.0, 44.0 + 9.0)));
        assert!(card.on_grip(&bar(), (340.0, 44.0 + 2.0)));
        assert!(!card.on_grip(&bar(), (400.0, 44.0 + 40.0)));
        assert!(!card.on_grip(&bar(), (200.0, 44.0 + 9.0)));
    }
}
