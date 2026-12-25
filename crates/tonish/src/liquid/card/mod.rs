//! A card's life, from opening to folding back: where it is and how it
//! moves, on springs, as pleama's cards do, and what the pointer does to
//! it. The shell routes events here and draws what [`Card::pose`] says.

mod docks;
mod pointer;
#[cfg(test)]
mod tests;

use std::time::Instant;

use engine::{PopupSpec, Side};
use renderer::Point;

use super::edge::along_across;
use super::pose::{BREAKS, held, nearing, wet};
use super::{Dock, Edge, Pose};
use crate::config::{Animation, Motion, Wobble};
use crate::motion::{Spring, smoothstep};

/// Growing or shrinking to a new size, in about a third of a second, with
/// its side at the edge staying there, which its size and its place moving
/// alike on one motion make sure of, and without overshooting, which would
/// show the card larger or smaller than what it holds for a moment.
const RESIZE: Motion = Motion {
    stiffness: 300.0,
    damping: 1.0,
};

/// The liquid follows the card this closely, and its foot on the edge follows
/// a card that moves along it about as closely, on [`FOOT`]: near enough that
/// it never looks left behind, and far enough that it flows rather than is
/// dragged.
pub(crate) const BOND: Motion = Motion {
    stiffness: 700.0,
    damping: 1.0,
};
/// The two drops of a parted bridge draw back a little slower, so that they
/// are seen, and settle without a bounce, which would grow them back.
pub(crate) const RECOIL: Motion = Motion {
    stiffness: 130.0,
    damping: 1.0,
};
const FOOT: Motion = Motion {
    stiffness: 600.0,
    damping: 1.0,
};
/// The bond at which the drop left on the edge has all but fallen back into
/// it: the waves start under what is left of it, which runs out with them.
const FALLEN: f32 = -0.55;
/// How far the liquid leans at the most, along the edge for each pixel out of
/// it: further, it would shear rather than trail.
const LEAN: f32 = 0.25;

/// How far the liquid draws a card's side out at the most, in pixels at a
/// deform of 1, how far on the way to where it lets go it has, and how much of
/// that the two drops do that reach for each other.
const DRAWN: f32 = 22.0;
const DRAWN_BY: f32 = 0.7;
const REACHING_OUT: f32 = 0.7;
/// No more than this share of the gap: further, the liquid in what is left of
/// it would fold over itself.
const DRAWN_MOST: f32 = 0.28;
/// How far what trails its motion does so, for each pixel a second it moves
/// across and down, and at the most.
const SWING: (f32, f32) = (0.02, 14.0);
const SAGS: (f32, f32) = (0.014, 10.0);
/// The springs it gives on count in hundreds of pixels, so that they settle
/// once no one could see them move, rather than after a thousandth of a
/// pixel.
const GIVES: f32 = 100.0;

/// As Vitreus's drawers land, at the same share of the way out: the far
/// side is kicked further out, a few pixels at the most, and springs back
/// on Vitreus's `hang`, critically damped, so that it is one slow hump and
/// never a bounce.
pub(crate) const LANDED: f32 = 0.97;
pub(crate) const HANG: Motion = Motion {
    stiffness: 260.0,
    damping: 0.99,
};
pub(crate) const HANG_KICK: f32 = 220.0;

/// What a card holds arrives a fifth of a second after it began to grow, as
/// in Vitreus, once the drop has come down: with the drop, it would show
/// over the bar while the card is still a sliver under it. It leaves at once
/// as the card folds, so that nothing hangs over the bar as it shuts.
pub(crate) const ARRIVE_AFTER: f32 = 0.2;
pub(crate) const ARRIVE: Motion = Motion::within(0.3);
pub(crate) const LEAVE: Motion = Motion::within(0.08);

/// How far the bar's island has grown when what it holds starts to arrive:
/// out of the bar's row far enough that what shows of it is more than a
/// sliver, and early enough that the island is never empty at its full
/// size, as it would be a fifth of a second after it grew out.
pub(crate) const ISLAND_SHOWS: f32 = 0.35;

/// How far the bar's island is still grown as what the bar holds starts to
/// come back: late enough that nothing shows in a shape still the panel's,
/// and early enough that the bar is never back without its widgets.
const BACK: f32 = 0.25;

/// Vitreus's shakes, in its drawers' `wobble` a second, as [`shake`] takes
/// them.
pub(crate) const LANDING_WOBBLE: f32 = -260.0;
pub(crate) const BREAK_WOBBLE: f32 = -300.0;
const REJOIN_WOBBLE: f32 = 200.0;
const DOCK_WOBBLE: f32 = -120.0;

/// Liquid that meets a free card again kicks the edge out toward it, by this
/// share of the kick at a dock: Vitreus's 80 for its 200.
const REJOIN_KICK: f32 = 0.4;

/// Vitreus's waves run 1.1 seconds where a bridge breaks, and 0.6 where a
/// card docks or folds, which `ripples.duration` sets the first of: the
/// others run through the same waves this much faster.
const QUICK_RIPPLE: f32 = 1.1 / 0.6;

/// How much the card stretches for its speed, and at most, with a wobble
/// amount of 1.
const SQUASH: f32 = 0.0001;
const SQUASH_MAX: f32 = 0.15;

pub(crate) fn squash(speed: f32, wobble: &Wobble) -> f32 {
    (speed.abs() * SQUASH).min(SQUASH_MAX) * wobble.amount
}

/// The speeds along and across that shake a card as Vitreus shakes a
/// drawer by `w` of its `wobble` a second. One of those widens a drawer by
/// 0.3% and flattens it by 0.2%; the squash takes half of what it adds
/// along from across, and the other way round, which these speeds make up
/// for.
pub(crate) fn shake(w: f32, wobble: &Wobble) -> (f32, f32) {
    let w = w * wobble.amount;
    (0.008 / 3.0 * w, -0.002 / 3.0 * w)
}

/// The bridges from the edges across its corners reach out to it, and go, in
/// about a tenth of a second, without overshooting. The bar's island lets
/// go into the bar and a card on the same motion, since a hand on the grip
/// starts both.
pub(crate) const REACHING: Motion = Motion {
    stiffness: 400.0,
    damping: 1.0,
};

/// The pin pops in and out, and grows by a fifth under the pointer, on
/// Vitreus's `pop`, which its toggles' knobs pop past where they land on.
const PIN: Motion = Motion {
    stiffness: 300.0,
    damping: 0.35,
};
const PIN_LIT: f32 = 1.2;

/// How far a hand takes a card by its grip before it counts as moved,
/// which pins it, rather than as a press that wobbled.
const MOVED: f32 = 6.0;

/// Dragged along its edge past where it may dock, the share of the hand's
/// way the card follows along it, and how far it sags off the edge for each
/// pixel of that way.
const SLIDE: f32 = 0.5;
const SAG: f32 = 1.2;

/// A card that hangs from an edge, from growing out of the bar to folding
/// back into the edge it hangs from then. Its surface is the popup, which
/// covers the monitor while the card is open, so that it never has to be
/// resized, however far the card goes.
pub struct Card {
    pub spec: PopupSpec,
    /// The edge it hangs from, or last hung from, or is nearest while it is
    /// free, which its position is along and across.
    pub edge: Edge,
    /// Every edge it may dock to, its own among them, the one it opened from
    /// first: the first `own` those its panel gives it, the rest other
    /// cards' sides.
    docks: Vec<Dock>,
    own: usize,
    /// Tells cards apart, which move about among the shell's.
    id: u64,
    /// While held, where other cards are, on the monitor, which it keeps
    /// off, and how far the cards docked to it reach past its own sides,
    /// left, up, right and down, which move with it.
    keep_off: Vec<[Point; 2]>,
    reach_out: [f32; 4],
    /// Its width and height on the monitor, in logical pixels, which it
    /// grows to, and is as soon as [`Card::resize`] has done.
    pub size: (f32, f32),
    /// Its width and height now.
    sized: (Spring, Spring),
    /// How far its last [`Card::rehang`] had it go, along its edge and in
    /// size, in logical pixels, which [`Card::arrived`] measures from: 0
    /// once it is there, so that a later drag or resize is no move.
    rehung: f32,
    /// Shown while the pointer rests on what it hangs from, it takes no
    /// pointer, which stays on the bar, and has no grip.
    passive: bool,
    /// No grip to pull it off its edge by, and no button: it stays where
    /// it opens, and folds as the widget says.
    bare: bool,
    /// Folded into the bar while it shows nothing, but open still, so that
    /// it keeps the grab and the keyboard, as the launcher's list is before
    /// anything matches.
    tucked: bool,
    /// Never the bar's island, as [`Card::apart`] has it.
    apart: bool,
    /// The whole monitor's input while the shell holds on to a press on a
    /// widget, as a tray icon's that is dragged, for the reason a held grip
    /// has it, and while its widget's panel fills the monitor.
    covers: bool,
    /// The settings' animation section as the game mode plays it, which a
    /// save or a turn of the game mode changes in the middle of a motion.
    pub anim: Animation,
    /// The width of its line, outside what it holds: its shape, the
    /// pointer it takes, and the room it keeps from other cards and the
    /// monitor's edges take it in. A save changes it, as it does `anim`.
    pub border: f32,
    /// Along its edge, where its middle may hang.
    dock: (f32, f32),
    /// As [`Dock::corners`], of its edge.
    corners: [Option<Edge>; 2],
    grow: Spring,
    along: Spring,
    across: Spring,
    bounce: Spring,
    /// How much it stretches along and across: springs that chase its
    /// speed, so that it overshoots into a squash and wobbles once it stops.
    squash: (Spring, Spring),
    /// As [`Pose::bond`], but for what [`wet`] adds near the edge, and
    /// [`Pose::foot`].
    bond: Spring,
    foot: Spring,
    /// Whether the liquid joins it to its edge, from when the two drops meet
    /// until it lets go: it holds on further out than it reaches.
    bonded: bool,
    /// Whether the drop left on the edge has yet to fall back into it, which
    /// sends the waves out: earlier, they would dent it.
    falls: bool,
    /// As [`Pose::lean`] and [`Pose::parted`].
    lean: f32,
    parted: f32,
    /// As [`Pose::drawn`], [`Pose::drawn_by`], [`Pose::swing`] and
    /// [`Pose::sag`], on the wobble's spring, in hundreds of pixels
    /// ([`GIVES`]).
    taut: Spring,
    taut_by: Side,
    swing: Spring,
    sag: Spring,
    /// From 0 to 1 as the pin shows.
    pin: Spring,
    /// As [`Pose::reaching`].
    reaching: Spring,
    /// As [`Pose::landing`], [`Pose::shown`] and [`Pose::island`].
    landing: Spring,
    shown: Spring,
    island: Spring,
    /// Seconds since it last began to grow out, which what it holds waits
    /// for.
    opening: f32,
    /// How far it had grown out at the last frame, to see it land, and at
    /// most.
    grown: f32,
    most: f32,
    /// While the grip is held: where on the card it was taken, from the
    /// card's middle, along and across.
    held: Option<(f32, f32)>,
    /// Where on the monitor the grip was taken, until the hand has gone
    /// [`MOVED`] from there, and the card counts as `moved` from then on.
    taken: Option<(f32, f32)>,
    moved: bool,
    /// Off its edge since its bridge broke, until it docks again: a bridge that
    /// reaches out to it again doesn't bring it back by itself.
    out: bool,
    hover: bool,
    /// The pointer is over the button, and was pressed on it, which a
    /// release on it too makes a click.
    on_button: bool,
    button_pressed: bool,
    /// Where its panel's heading has the button that closes it, which
    /// shows the pin while it is pinned: in from its right side and down
    /// from its top, its middle. On springs, so that it glides to where
    /// another widget's heading has it as the card goes to that panel,
    /// rather than jump there; placed at once until the card is first
    /// drawn, and so by then.
    button: (Spring, Spring),
    button_placed: bool,
    /// As [`Pose::row`], and how deep the bar's row is that it holds
    /// whenever it is the bar's island.
    row: Spring,
    bar_row: f32,
    /// Where waves started on the edge, how far they have run, in seconds
    /// of the waves a broken bridge leaves, and how many of those a second
    /// takes them through: a clock rather than a spring, since
    /// [`wave`](crate::liquid::wave) works out their whole course from it.
    ripple: Option<(f32, f32, f32)>,
    /// Waves have run since it began to fold back, so it leaves only one
    /// set.
    folded: bool,
    /// How far the card had left the edge at the last frame, to see it come
    /// back against the edge, which kicks the edge.
    was: f32,
    /// When its last frame was drawn, which the next one steps from. `None`
    /// while it rests, so that a motion starting after a pause starts with
    /// one frame's step rather than the whole pause.
    pub drawn: Option<Instant>,
}

impl Card {
    /// A card of `size` that hangs at `home` along the edge of the first of
    /// `docks`, which must not be empty and is the edge it opens from, the
    /// bar's or another its panel opens at, and may dock to any of them,
    /// with a line `border` wide round it.
    pub fn new(
        spec: PopupSpec,
        docks: Vec<Dock>,
        size: (f32, f32),
        home: f32,
        anim: Animation,
        border: f32,
    ) -> Self {
        let Dock {
            edge,
            range: dock,
            corners,
            island,
        } = docks[0];
        let card = Pose::hanging(home, size, edge.side);
        let mut grow = Spring::new(0.0);
        aim(&mut grow, 1.0, anim.popout);
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self {
            spec,
            edge,
            own: docks.len(),
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            keep_off: Vec::new(),
            reach_out: [0.0; 4],
            docks,
            size,
            sized: (Spring::new(size.0), Spring::new(size.1)),
            rehung: 0.0,
            passive: false,
            bare: false,
            tucked: false,
            apart: false,
            covers: false,
            anim,
            border,
            dock,
            corners,
            grow,
            along: Spring::new(card.along),
            across: Spring::new(card.across),
            bounce: Spring::new(0.0),
            squash: (Spring::new(0.0), Spring::new(0.0)),
            bond: Spring::new(1.0),
            foot: Spring::new(card.along),
            bonded: true,
            falls: false,
            lean: 0.0,
            parted: f32::INFINITY,
            taut: Spring::new(0.0),
            taut_by: edge.side,
            swing: Spring::new(0.0),
            sag: Spring::new(0.0),
            pin: Spring::new(0.0),
            reaching: Spring::new(0.0),
            landing: Spring::new(0.0),
            shown: Spring::new(0.0),
            // The bar's island from the start, which grows out of the bar's
            // box.
            island: Spring::new(if island { 1.0 } else { 0.0 }),
            opening: 0.0,
            grown: 0.0,
            most: 0.0,
            held: None,
            taken: None,
            moved: false,
            out: false,
            hover: false,
            on_button: false,
            button_pressed: false,
            button: (Spring::new(26.0), Spring::new(36.0)),
            button_placed: false,
            row: Spring::new(0.0),
            bar_row: 0.0,
            ripple: None,
            folded: false,
            was: 0.0,
            drawn: None,
        }
    }

    pub fn closing(&self) -> bool {
        self.grow.target <= 0.0 && !self.tucked
    }

    /// Free of every edge, its middle at `middle` on the monitor, as a card
    /// let go there: at once, as it opens, or moving there.
    pub fn float(&mut self, middle: (f32, f32), at_once: bool) {
        if at_once {
            self.follow_row(false, true);
        }
        let (along, across) = self.edge.local(middle);
        self.out = true;
        self.dry();
        if at_once {
            self.along = Spring::new(along);
            self.across = Spring::new(across);
            // Free from the start, it never grew out of the bar.
            self.island = Spring::new(0.0);
        } else {
            self.aim_middle((along, across), self.anim.paced(RESIZE));
        }
        self.step(0.0);
    }

    /// Grows or shrinks to `size` where it is, on the edge it hangs from,
    /// or free, about its middle.
    pub fn regrow(&mut self, size: (f32, f32)) {
        let size = self.with_row(self.edge.side, size);
        self.size = size;
        aim(&mut self.sized.0, size.0, self.anim.paced(RESIZE));
        aim(&mut self.sized.1, size.1, self.anim.paced(RESIZE));
        if !self.out {
            let hang = Pose::hanging(self.along.target, size, self.edge.side);
            self.aim_middle((hang.along, hang.across), self.anim.paced(RESIZE));
        }
        self.step(0.0);
    }

    /// Folds into the bar, or grows out of it again, staying open.
    pub fn tuck(&mut self, tucked: bool) {
        if tucked == self.tucked || self.closing() {
            return;
        }
        self.tucked = tucked;
        let (target, m) = if tucked {
            (0.0, self.anim.fold)
        } else {
            self.opening = 0.0;
            (1.0, self.anim.popout)
        };
        aim(&mut self.grow, target, m);
        self.step(0.0);
    }

    /// Never the bar's island, for a card that folds into the bar a way of
    /// its own, as the launcher's does under its field on the bar
    /// ([`Card::tuck`]): the island's growth out of the bar's box would fight
    /// that fold.
    pub fn apart(&mut self) {
        self.bar_row = 0.0;
        self.follow_row(false, true);
        self.apart = true;
        self.island = Spring::new(0.0);
        self.step(0.0);
    }

    /// The edge of the bar it opened from, where its surface draws the bar.
    /// None for a hover, which floats free and never draws the bar, but one
    /// the bar grows into.
    pub fn bar(&self) -> Option<Edge> {
        Some(self.bar_dock().edge)
            .filter(|e| e.bar.is_some() && (!self.passive || self.grows_bar()))
    }

    /// The dock of the bar it opened from: the one whose edge describes the
    /// bar, which is the first unless it opened from another edge. A bar
    /// that draws itself describes none, and has no island either.
    fn bar_dock(&self) -> Dock {
        let own = &self.docks[..self.own];
        (own.iter().find(|d| d.edge.bar.is_some())).map_or(self.docks[0], |d| *d)
    }

    /// The edge it opened from, which it goes back to as it grows or
    /// shrinks.
    pub fn home(&self) -> Edge {
        self.docks[0].edge
    }

    /// A hover the bar grows into, as its island, for a hover too long for
    /// the bar: a passive card that the shell draws as the bar's liquid,
    /// rather than as a badge of its own.
    pub fn grows_bar(&self) -> bool {
        self.passive && self.bar_dock().island && !self.apart
    }

    pub fn out(&self) -> bool {
        self.out
    }

    /// Something moves, so that it needs another frame. Holding the grip
    /// still needs none: the next drag asks for one.
    pub fn moving(&self) -> bool {
        self.springs().iter().any(|s| !s.settled()) || self.rippling() || self.arriving()
    }

    /// Waves run on its edge.
    fn rippling(&self) -> bool {
        self.ripple
            .is_some_and(|(_, t, _)| t < self.anim.ripples.duration)
    }

    /// Waiting for what it holds to arrive, which takes frames of its own: a
    /// card that came out quicker than [`ARRIVE_AFTER`] would stop drawing
    /// before it arrived.
    fn arriving(&self) -> bool {
        !self.closing() && !self.tucked && self.waits()
    }

    /// Whether what it holds has yet to arrive: as the bar's island, until
    /// it has grown far enough for what it holds to show in it, clipped to
    /// it as it grows on, so that it never stands empty at its full size;
    /// otherwise for [`ARRIVE_AFTER`].
    fn waits(&self) -> bool {
        match self.island.target > 0.0 {
            true => self.grow.value < ISLAND_SHOWS,
            false => self.opening < ARRIVE_AFTER / self.anim.pace,
        }
    }

    pub fn gone(&self) -> bool {
        self.closing() && !self.moving()
    }

    /// Moved by a hand and docked to any edge, under the bar too, or to
    /// another card, where its button shows a pin: it stays there, as a
    /// free card stays where it is let go, and takes neither the keyboard
    /// nor clicks outside, which would fold it away at the next click
    /// elsewhere. Only a card that hangs where it opened, unmoved, does.
    pub fn pinned(&self) -> bool {
        self.moved && !self.out && self.held.is_none() && !self.closing()
    }

    /// Every spring, for what each of them is asked alike.
    fn springs(&self) -> [&Spring; 21] {
        [
            &self.grow,
            &self.along,
            &self.across,
            &self.bounce,
            &self.squash.0,
            &self.squash.1,
            &self.bond,
            &self.foot,
            &self.sized.0,
            &self.sized.1,
            &self.pin,
            &self.reaching,
            &self.landing,
            &self.shown,
            &self.island,
            &self.taut,
            &self.swing,
            &self.sag,
            &self.button.0,
            &self.button.1,
            &self.row,
        ]
    }

    fn springs_mut(&mut self) -> [&mut Spring; 21] {
        [
            &mut self.grow,
            &mut self.along,
            &mut self.across,
            &mut self.bounce,
            &mut self.squash.0,
            &mut self.squash.1,
            &mut self.bond,
            &mut self.foot,
            &mut self.sized.0,
            &mut self.sized.1,
            &mut self.pin,
            &mut self.reaching,
            &mut self.landing,
            &mut self.shown,
            &mut self.island,
            &mut self.taut,
            &mut self.swing,
            &mut self.sag,
            &mut self.button.0,
            &mut self.button.1,
            &mut self.row,
        ]
    }

    pub fn pose(&self) -> Pose {
        let mut card = Pose {
            along: self.along.value,
            across: self.across.value,
            size: (self.sized.0.value, self.sized.1.value),
            line: self.border,
            grow: self.grow.value,
            stretch: (self.squash.0.value, self.squash.1.value),
            bounce: self.bounce.value,
            ripple: self.ripple.map(|(at, t, _)| (at, t)),
            grip: if self.held.is_some() {
                1.0
            } else if self.hover {
                0.5
            } else {
                0.0
            },
            reach: self.anim.detaching.distance,
            pin: self.pin.value,
            reaching: self.reaching.value.clamp(0.0, 1.0),
            dock: self.dock,
            straight: self.edge.straight,
            corners: self.corners,
            bond: self.bond.value.clamp(-1.0, 1.0),
            foot: self.foot.value,
            lean: self.lean,
            parted: self.parted,
            drawn: {
                let most = DRAWN_MOST * self.gap().max(0.0);
                (self.taut.value * GIVES).clamp(-most, most)
            },
            drawn_by: self.taut_by,
            swing: self.swing.value * GIVES,
            sag: self.sag.value * GIVES,
            handle: if self.passive || self.bare { 0.0 } else { 1.0 },
            landing: self.landing.value,
            shown: self.shown.value.clamp(0.0, 1.0),
            island: self.island.value.clamp(0.0, 1.0),
            row: self.row.value.max(0.0),
        };
        card.bond = match self.passive && self.out {
            true => -1.0,
            false => {
                let wet = wet(card.bond, self.gap(), 1.0);
                card.bond + (wet - card.bond) * card.over(self.edge.side)
            }
        };
        card
    }

    /// How far out of its edge its side there is.
    fn gap(&self) -> f32 {
        let depth = along_across(self.edge.side, (self.sized.0.value, self.sized.1.value)).1;
        self.across.value - depth / 2.0
    }

    /// No liquid between it and its edge, nor any drop left of it.
    fn dry(&mut self) {
        self.bonded = false;
        self.falls = false;
        self.bond = Spring::new(-1.0);
        self.foot = Spring::new(self.along.value);
        self.lean = 0.0;
        self.parted = f32::INFINITY;
    }

    /// Aims the liquid between it and its edge, `det` of the way to where it
    /// lets go, as wide as [`held`] has it while the two are joined, and once
    /// they have parted, drawn back as far as they don't reach for each other.
    fn flow(&mut self, det: f32, dt: f32) {
        let a = self.anim;
        let (gap, thickness) = (self.gap().max(0.0), a.detaching.thickness);
        if self.passive && self.out || self.closing() && self.out {
            self.bonded = false;
        } else if !self.bonded && self.pose().bond >= 0.0 && nearing(det, thickness) > 0.0 {
            // The two drops meet.
            self.bonded = true;
            self.falls = false;
            self.bounce.velocity += REJOIN_KICK * a.attaching.kick;
            self.wobble(REJOIN_WOBBLE);
        }
        if self.bonded && det > BREAKS {
            self.bonded = false;
        }
        let target = match self.bonded {
            true => held(det, thickness),
            false if self.passive || self.closing() && self.out => -1.0,
            false => nearing(det, thickness),
        };
        // The liquid pulls at the card as it is drawn out, and lets go of it at
        // once, so that it springs back past where it was.
        let pulls = match self.bonded {
            true => smoothstep(0.0, DRAWN_BY, det),
            false if target > -1.0 => REACHING_OUT * (1.0 + target).min(1.0),
            false => 0.0,
        };
        if self.taut_by != self.edge.side
            && (self.taut.value.abs() * GIVES < 0.3 || self.pose().gives(&self.edge) < 0.02)
        {
            self.taut = Spring::new(0.0);
            self.taut_by = self.edge.side;
        }
        let pulls = if self.taut_by == self.edge.side {
            pulls
        } else {
            0.0
        };
        aim(
            &mut self.taut,
            DRAWN / GIVES * a.wobble.deform * pulls,
            a.wobble.motion(),
        );
        let receding = !self.bonded && target < self.bond.value;
        aim(
            &mut self.bond,
            target,
            a.flowing(if receding { RECOIL } else { BOND }),
        );
        if self.falls && self.bond.value < FALLEN {
            self.falls = false;
            self.ripple = Some((self.foot.value, 0.0, 1.0));
        }
        let along = self.along.value;
        if self.bond.value <= -0.999 || gap < 0.5 {
            // Nothing stands on the edge, or nothing is between the two.
            self.foot = Spring::new(along);
            self.lean = 0.0;
            self.parted = f32::INFINITY;
        } else if self.bond.value >= 0.0 || !receding {
            aim(&mut self.foot, along, a.flowing(FOOT));
            let most = LEAN * gap;
            self.foot.value = self.foot.value.clamp(along - most, along + most);
            self.lean = (along - self.foot.value) / gap;
            self.parted = match self.bond.value >= 0.0 {
                true => gap / 2.0,
                // Reaching again before they had drawn back, the drops rise
                // to half the gap there is by now.
                false => self.parted + 600.0 * dt,
            };
        } else {
            // Parted, the edge's drop stays where it stood.
            let here = self.foot.value;
            aim(&mut self.foot, here, a.flowing(FOOT));
            self.foot.velocity = 0.0;
        }
    }

    /// From 0 to 1, how far it hides what the bar it opened from holds. The
    /// bar's island is the bar grown into the panel, so it hides all of it
    /// from its first frame, and gives it back only over the last of its fold
    /// into the bar's box, or as a hand takes it. Closed before it has grown
    /// as far as that, it gives it back over what it had grown, rather than
    /// part of it at once. A hover hides none of it: it says more about the
    /// widget under the pointer, which stays where it is.
    pub fn hides_bar(&self) -> f32 {
        if self.passive || self.keeps_row() {
            return 0.0;
        }
        let pose = self.pose();
        let grown = match self.closing() {
            true => smoothstep(0.0, BACK.min(self.most).max(f32::EPSILON), pose.grow),
            false => 1.0,
        };
        pose.island * grown
    }

    /// Where what it holds is once it is open, where it is now, as
    /// [`Pose::content`] has it: its widget's panel is laid out there, and
    /// takes the pointer there.
    pub fn rect(&self) -> [Point; 2] {
        self.pose().content(&self.edge)
    }

    /// The size of what it holds once it has grown, without the bar's row.
    pub fn content_size(&self) -> (f32, f32) {
        let (length, depth) = along_across(self.edge.side, self.size);
        along_across(self.edge.side, (length, depth - self.row.target))
    }

    /// Whether `at`, on the monitor, is on the bar's row it holds.
    pub fn on_row(&self, at: (f32, f32)) -> bool {
        self.on_card(at) && self.pose().on_row(&self.edge, at)
    }

    /// Holds the bar's row, `row` deep, at its near side, above what it
    /// holds, whenever it is the bar's island, as the island of a widget's
    /// panel does ([`Pose::row`]): at once, for a card yet to grow out.
    pub fn keep_row(&mut self, row: f32) {
        self.bar_row = row;
        let bar = self.bar_dock();
        let island =
            bar.island && !self.apart && self.edge == bar.edge && !self.out && self.held.is_none();
        self.follow_row(island, true);
        self.step(0.0);
    }

    /// Whether it holds the bar's row, or still lets go of it: it hides
    /// none of what the bar holds then, which stays on the row.
    fn keeps_row(&self) -> bool {
        self.row.target > 0.0 || self.row.value > 0.5
    }

    /// `size`, what it holds, with the bar's row it holds now.
    fn with_row(&self, side: Side, size: (f32, f32)) -> (f32, f32) {
        let (length, depth) = along_across(side, size);
        along_across(side, (length, depth + self.row.target))
    }

    /// Grows by the bar's row as it becomes the bar's island, and shrinks by
    /// it as it stops being one, under a hand: at once, or on the motion the
    /// island takes, which its size and the row's own keep in step with, so
    /// that the row goes back to the bar as the island draws back, and what
    /// it holds stays its size and in its place below the row. On a resize's
    /// slower motion, the row would lag behind the card being pulled off,
    /// and what it holds would slide up as the row caught up.
    fn follow_row(&mut self, island: bool, at_once: bool) {
        let row = if island { self.bar_row } else { 0.0 };
        let by = row - self.row.target;
        if by == 0.0 {
            return;
        }
        let side = self.edge.side;
        let (length, depth) = along_across(side, self.size);
        self.size = along_across(side, (length, depth + by));
        let hang = Pose::hanging(self.along.target, self.size, side);
        let docked = !self.out && self.held.is_none();
        if at_once {
            self.sized = (Spring::new(self.size.0), Spring::new(self.size.1));
            self.row = Spring::new(row);
            if docked {
                self.across = Spring::new(hang.across);
            }
            return;
        }
        let m = self.anim.paced(REACHING);
        aim(&mut self.sized.0, self.size.0, m);
        aim(&mut self.sized.1, self.size.1, m);
        aim(&mut self.row, row, m);
        if docked {
            aim(&mut self.across, hang.across, m);
        }
    }

    /// Where its button is, as [`Card::place_button`] put it.
    pub fn button(&self) -> (f32, f32) {
        (self.button.0.value, self.button.1.value)
    }

    /// Its button goes to `at`, from its top right corner, where its
    /// heading has it now.
    pub fn place_button(&mut self, at: (f32, f32)) {
        if !self.button_placed || self.drawn.is_none() && self.grow.value <= 0.0 {
            self.button = (Spring::new(at.0), Spring::new(at.1));
            self.button_placed = true;
            return;
        }
        let m = self.anim.paced(RESIZE);
        aim(&mut self.button.0, at.0, m);
        aim(&mut self.button.1, at.1, m);
    }

    /// Its corners once it is open, where it is now, as [`Pose::rect`] has
    /// them, the bar's row it holds included, with its line round it.
    pub fn outline(&self) -> [Point; 2] {
        self.lined(self.pose().rect(&self.edge))
    }

    /// `[p0, p1]`, what it holds, grown by its line.
    pub(super) fn lined(&self, rect: [Point; 2]) -> [Point; 2] {
        crate::hang::around(rect, self.border)
    }

    /// Advances everything by `dt` seconds, and sees the bridge break or
    /// join.
    pub fn step(&mut self, dt: f32) {
        let a = self.anim;
        // Aimed again at every step, so that a save takes effect at once.
        let grow = if self.closing() || self.tucked {
            a.fold
        } else {
            a.popout
        };
        let target = self.grow.target;
        aim(&mut self.grow, target, grow);
        aim(&mut self.bounce, 0.0, a.ripples.motion());
        let pinned = self.pinned();
        let size = match (pinned, self.on_button) {
            (false, _) => 0.0,
            (true, false) => 1.0,
            (true, true) => PIN_LIT,
        };
        aim(&mut self.pin, size, a.paced(PIN));
        let held = if self.held.is_some() { 1.0 } else { 0.0 };
        aim(&mut self.reaching, held, a.paced(REACHING));
        // The bar's island while it hangs at its dock; under a hand, the bar
        // and a card again, which the hand pulls off as any card, until it
        // hangs there again.
        let bar = self.bar_dock();
        let island =
            bar.island && !self.apart && self.edge == bar.edge && !self.out && self.held.is_none();
        aim(
            &mut self.island,
            if island { 1.0 } else { 0.0 },
            a.paced(REACHING),
        );
        self.follow_row(island, false);
        aim(&mut self.landing, 0.0, a.paced(HANG));
        // At most 0.1 s, as the springs, so that a pause doesn't count as
        // the wait.
        self.opening += dt.min(0.1);
        let (shown, m) = if self.closing() || self.tucked || self.waits() {
            (0.0, LEAVE)
        } else {
            (1.0, ARRIVE)
        };
        aim(&mut self.shown, shown, a.paced(m));
        if pinned {
            self.spec.grab = false;
        }
        // Growing, its middle moves out with half its depth, as its side at
        // the edge stays there, which is no motion of its own to squash it.
        let sized = (self.sized.0.velocity, self.sized.1.velocity);
        let growing = along_across(self.edge.side, sized).1 / 2.0;
        // Measured at the speed it would have as set: played faster, it
        // would stretch further, rather than as far in less time.
        let (along, across) = (
            squash(self.along.velocity / a.pace, &a.wobble),
            squash((self.across.velocity - growing) / a.pace, &a.wobble),
        );
        // What it does on the monitor, whichever edge it is along: its bottom
        // trails its top, which a hand holds, and its ends its middle. Growing
        // out of the bar, its far side is what moves.
        let trails = a.wobble.deform / GIVES;
        let o = self.edge.at(0.0, 0.0);
        let v = self
            .edge
            .at(self.along.velocity, self.across.velocity - growing);
        let grows = match self.edge.side {
            Side::Below => self.grow.velocity * self.sized.1.value,
            Side::Above => -self.grow.velocity * self.sized.1.value,
            _ => 0.0,
        };
        let at_most = |v: f32, (each, most): (f32, f32)| most * (v / a.pace * each / most).tanh();
        let swing = trails * at_most(v.x - o.x, SWING);
        let sag = trails * at_most(v.y - o.y + grows, SAGS);
        aim(&mut self.swing, swing, a.wobble.motion());
        aim(&mut self.sag, sag, a.wobble.motion());
        aim(&mut self.squash.0, along, a.wobble.motion());
        aim(&mut self.squash.1, across, a.wobble.motion());
        let row = self.row.value;
        for s in self.springs_mut() {
            s.step(dt);
        }
        // Under a hand, as the bar's row leaves it, its middle moves by half
        // of what the row gives up, as its size does by all of it, and the
        // hold's offset from the middle by as much the other way, so that
        // the hand keeps its hold. Its near side then stays put, and its far
        // side comes in by the row's depth.
        if let Some((_, from)) = &mut self.held {
            let by = (self.row.value - row) / 2.0;
            *from -= by;
            self.across.value += by;
            self.across.target += by;
        }
        if self.arrived() >= 1.0 {
            self.rehung = 0.0;
        }
        self.stay_off();
        // A hover lands without a shake: it shows only while the pointer
        // rests, and a wobble under the bar's widgets would draw the eye
        // from them.
        if !self.closing()
            && !self.tucked
            && !self.passive
            && self.grown < LANDED
            && self.grow.value >= LANDED
        {
            self.landing.velocity += a.kick(HANG_KICK * a.wobble.amount);
            self.wobble(LANDING_WOBBLE);
        }
        self.grown = self.grow.value;
        self.most = self.most.max(self.grown);
        if self.out && !self.closing() {
            self.nearest((self.along.value, self.across.value));
        }
        if let Some((_, t, rate)) = &mut self.ripple {
            // At most 0.1 s, as the springs, so that the waves resume rather
            // than jump after a pause.
            *t += dt.min(0.1) * *rate;
        }
        let mut det = self.pose().detached(self.edge.side);
        if self.held.is_some() && !self.out && det > BREAKS {
            // In a corner, the edge across still holds it: it hangs from
            // that one instead.
            if let Some(dock) = self.held_across(det) {
                self.switch(dock);
                det = self.pose().detached(self.edge.side);
            }
        }
        if self.held.is_some() && !self.out && det > BREAKS {
            // The liquid lets go: the card is free, and the edge is kicked
            // back into what it bounds, which shows only as it springs out
            // again, the card being drawn over that and unable to take from
            // it. It lets go of the keyboard and of clicks outside once it is
            // let go: the grab's surface has the held button, and destroyed
            // under it, its release would reach no surface on sway.
            self.out = true;
            self.bounce.velocity -= a.detaching.kick;
            self.wobble(BREAK_WOBBLE);
            self.falls = true;
        } else if self.held.is_none() && self.out && !self.closing() && det < 0.995 && !self.passive
        {
            // Let go free, it came near enough for a bridge on its way to
            // rest: the edge pulls it in. A hover floats against its edge
            // on purpose, and stays.
            self.dock();
        }
        if !self.closing() && self.was >= 0.05 && det < 0.05 {
            // Back against the edge, it kicks the edge back into what it
            // bounds, as Vitreus's drawers do, which shows only as the edge
            // springs out again, as at a break.
            self.bounce.velocity -= a.attaching.kick;
            self.wobble(DOCK_WOBBLE);
            self.ripple = Some((self.along.value, 0.0, QUICK_RIPPLE));
        }
        self.was = det;
        self.flow(det, dt);
        if self.closing() && !self.folded && det < 0.5 && self.grow.value < 0.06 {
            // All but back in the edge: it leaves waves where it went in.
            self.folded = true;
            self.ripple = Some((self.along.value, 0.0, QUICK_RIPPLE));
        }
        self.spec.input = if self.closing() || self.passive || self.tucked {
            Vec::new()
        } else if self.held.is_some() || self.covers {
            // The whole monitor while the grip is held, so that the pointer
            // can't leave the popup during the drag: during the grab sway
            // holds on to no surface for a held button.
            let (w, h) = self.edge.screen;
            vec![(0, 0, w as i32, h as i32)]
        } else {
            let [p0, p1] = self.outline();
            let (x0, y0) = (p0.x.floor() as i32, p0.y.floor() as i32);
            vec![(x0, y0, p1.x.ceil() as i32 - x0, p1.y.ceil() as i32 - y0)]
        };
    }

    fn aim_middle(&mut self, (along, across): (f32, f32), m: Motion) {
        aim(&mut self.along, along, m);
        aim(&mut self.across, across, m);
    }

    /// Shakes it by `w`, as [`shake`] takes it.
    fn wobble(&mut self, w: f32) {
        let (along, across) = shake(self.anim.kick(w), &self.anim.wobble);
        self.squash.0.velocity += along;
        self.squash.1.velocity += across;
    }
}

fn aim(spring: &mut Spring, target: f32, m: Motion) {
    spring.aim(target, m.stiffness, m.damping);
}
