//! A card's life, from opening to folding back: where it is and how it
//! moves, on springs, as pleama's cards do, and what the pointer does to
//! it. The shell routes events here and draws what [`Card::pose`] says.

mod docks;
mod pointer;
#[cfg(test)]
mod tests;

use std::time::Instant;

use engine::PopupSpec;
use renderer::Point;

use super::edge::along_across;
use super::pose::BREAKS;
use super::{Collapse, Dock, Edge, Pose};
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

/// The drop a broken neck leaves shrinks away in the 0.7 seconds of
/// Vitreus's stray drop, long enough to be seen. Neither it nor a neck that
/// reaches out again overshoots, which would grow either back.
const STRAY: Motion = Motion::within(0.7);
const NECK: Motion = Motion {
    stiffness: 400.0,
    damping: 1.0,
};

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

/// A neck reaching a free card again kicks the edge out toward it, by this
/// share of the kick at a dock: Vitreus's 80 for its 200.
const REJOIN_KICK: f32 = 0.4;

/// Vitreus's waves run 1.1 seconds where a neck breaks, and 0.6 where a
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

/// The necks from the edges across its corners reach out to it, and go, in
/// about a tenth of a second, without overshooting. The bar's island lets
/// go into the bar and a card on the same motion, since a hand on the grip
/// starts both.
const REACHING: Motion = Motion {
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
    /// Every edge it may dock to, its own among them, the bar's first: the
    /// first `own` those its panel gives it, the rest other cards' sides.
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
    /// has it.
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
    /// From 0 as the neck breaks to 1 once the drop it left has shrunk
    /// away.
    shrink: Spring,
    /// As [`Pose::neck`].
    neck: Spring,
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
    /// Seconds since the neck last broke.
    since: f32,
    /// While the grip is held: where on the card it was taken, from the
    /// card's middle, along and across.
    held: Option<(f32, f32)>,
    /// Where on the monitor the grip was taken, until the hand has gone
    /// [`MOVED`] from there, and the card counts as `moved` from then on.
    taken: Option<(f32, f32)>,
    moved: bool,
    /// Off its edge since its neck broke, until it docks again: a neck that
    /// reaches out to it again doesn't bring it back by itself.
    out: bool,
    hover: bool,
    /// The pointer is over the button, and was pressed on it, which a
    /// release on it too makes a click.
    on_button: bool,
    button_pressed: bool,
    /// Where its panel's heading has the button that closes it, which
    /// shows the pin while it is pinned: in from its right side and down
    /// from its top, its middle.
    pub button: (f32, f32),
    /// Where waves started on the edge, how far they have run, in seconds
    /// of the waves a broken neck leaves, and how many of those a second
    /// takes them through: a clock rather than a spring, since
    /// [`wave`](crate::liquid::wave) works out their whole course from it.
    ripple: Option<(f32, f32, f32)>,
    /// Waves have run since it began to fold back, so it leaves only one
    /// set.
    folded: bool,
    /// Where the neck last broke: along the edge, and how far out from it
    /// the card's near side was.
    broke: (f32, f32),
    /// How far the card had left the edge at the last frame, to see it cross
    /// the points where the neck breaks and joins.
    was: f32,
    /// When its last frame was drawn, which the next one steps from. `None`
    /// while it rests, so that a motion starting after a pause starts with
    /// one frame's step rather than the whole pause.
    pub drawn: Option<Instant>,
}

impl Card {
    /// A card of `size` that hangs at `home` along the edge of the first of
    /// `docks`, which must not be empty and is the bar's, and may dock to any
    /// of them, with a line `border` wide round it.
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
            shrink: Spring::new(1.0),
            neck: Spring::new(1.0),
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
            since: f32::INFINITY,
            held: None,
            taken: None,
            moved: false,
            out: false,
            hover: false,
            on_button: false,
            button_pressed: false,
            button: (26.0, 36.0),
            ripple: None,
            folded: false,
            broke: (home, 0.0),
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
        let (along, across) = self.edge.local(middle);
        self.out = true;
        self.neck = Spring::new(0.0);
        self.shrink = Spring::new(1.0);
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
        self.apart = true;
        self.island = Spring::new(0.0);
        self.step(0.0);
    }

    /// The edge of the bar it opened from, where its surface draws the bar.
    /// None for a hover, which floats free and never draws the bar.
    pub fn bar(&self) -> Option<Edge> {
        Some(self.docks[0].edge).filter(|e| e.bar.is_some() && !self.passive)
    }

    pub fn out(&self) -> bool {
        self.out
    }

    /// Something moves, so that it needs another frame. Holding the grip
    /// still needs none: the next drag asks for one.
    pub fn moving(&self) -> bool {
        self.springs().iter().any(|s| !s.settled())
            || self
                .ripple
                .is_some_and(|(_, t, _)| t < self.anim.ripples.duration)
            || self.arriving()
    }

    /// Waiting for what it holds to arrive, which takes frames of its own: a
    /// card that came out quicker than [`ARRIVE_AFTER`] would stop drawing
    /// before it arrived.
    fn arriving(&self) -> bool {
        !self.closing() && !self.tucked && self.opening < ARRIVE_AFTER / self.anim.pace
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
    fn springs(&self) -> [&Spring; 15] {
        [
            &self.grow,
            &self.along,
            &self.across,
            &self.bounce,
            &self.squash.0,
            &self.squash.1,
            &self.shrink,
            &self.neck,
            &self.sized.0,
            &self.sized.1,
            &self.pin,
            &self.reaching,
            &self.landing,
            &self.shown,
            &self.island,
        ]
    }

    fn springs_mut(&mut self) -> [&mut Spring; 15] {
        [
            &mut self.grow,
            &mut self.along,
            &mut self.across,
            &mut self.bounce,
            &mut self.squash.0,
            &mut self.squash.1,
            &mut self.shrink,
            &mut self.neck,
            &mut self.sized.0,
            &mut self.sized.1,
            &mut self.pin,
            &mut self.reaching,
            &mut self.landing,
            &mut self.shown,
            &mut self.island,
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
            joined: true,
            collapse: None,
            neck: self.neck.value.clamp(0.0, 1.0),
            handle: if self.passive || self.bare { 0.0 } else { 1.0 },
            landing: self.landing.value,
            shown: self.shown.value.clamp(0.0, 1.0),
            island: self.island.value.clamp(0.0, 1.0),
        };
        // Broken, it reaches for the card again only once the card is well
        // back inside where it would break, and the drop has gone.
        let det = card.detached(self.edge.side);
        card.joined = (!self.out && det < 0.995)
            || (self.out && det < 0.9 && self.since > 0.45 / self.anim.pace);
        let left = (1.0 - self.shrink.value).clamp(0.0, 1.0);
        card.collapse = (!card.joined && left > 0.001).then_some(Collapse {
            along: self.broke.0,
            out: self.broke.1,
            left,
        });
        card
    }

    /// From 0 to 1, how far it hides what the bar it opened from holds. The
    /// bar's island is the bar grown into the panel, so it hides all of it
    /// from its first frame, and gives it back only over the last of its fold
    /// into the bar's box, or as a hand takes it. Closed before it has grown
    /// as far as that, it gives it back over what it had grown, rather than
    /// part of it at once.
    pub fn hides_bar(&self) -> f32 {
        let pose = self.pose();
        let grown = match self.closing() {
            true => smoothstep(0.0, BACK.min(self.most).max(f32::EPSILON), pose.grow),
            false => 1.0,
        };
        pose.island * grown
    }

    /// Its corners once it is open, where it is now, as [`Pose::rect`] has
    /// them.
    pub fn rect(&self) -> [Point; 2] {
        self.pose().rect(&self.edge)
    }

    /// As [`Card::rect`], with its line round it.
    pub fn outline(&self) -> [Point; 2] {
        self.lined(self.rect())
    }

    /// `[p0, p1]`, what it holds, grown by its line.
    pub(super) fn lined(&self, [p0, p1]: [Point; 2]) -> [Point; 2] {
        let b = self.border;
        [
            Point::new(p0.x - b, p0.y - b),
            Point::new(p1.x + b, p1.y + b),
        ]
    }

    /// Advances everything by `dt` seconds, and sees the neck break or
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
        let bar = self.docks[0];
        let island =
            bar.island && !self.apart && self.edge == bar.edge && !self.out && self.held.is_none();
        aim(
            &mut self.island,
            if island { 1.0 } else { 0.0 },
            a.paced(REACHING),
        );
        aim(&mut self.landing, 0.0, a.paced(HANG));
        // At most 0.1 s, as the springs, so that a pause doesn't count as
        // the wait.
        self.opening += dt.min(0.1);
        let (shown, m) = if self.closing() || self.tucked || self.opening < ARRIVE_AFTER / a.pace {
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
        aim(&mut self.squash.0, along, a.wobble.motion());
        aim(&mut self.squash.1, across, a.wobble.motion());
        for s in self.springs_mut() {
            s.step(dt);
        }
        if self.arrived() >= 1.0 {
            self.rehung = 0.0;
        }
        self.stay_off();
        if !self.closing() && !self.tucked && self.grown < LANDED && self.grow.value >= LANDED {
            self.landing.velocity += a.kick(HANG_KICK * a.wobble.amount);
            self.wobble(LANDING_WOBBLE);
        }
        self.grown = self.grow.value;
        self.most = self.most.max(self.grown);
        self.since += dt;
        if self.out && !self.closing() {
            self.nearest((self.along.value, self.across.value));
        }
        if let Some((_, t, rate)) = &mut self.ripple {
            // At most 0.1 s, as the springs, so that the waves resume rather
            // than jump after a pause.
            *t += dt.min(0.1) * *rate;
        }
        if self.neck.target < 1.0 && self.pose().joined {
            aim(&mut self.neck, 1.0, a.paced(NECK));
            self.bounce.velocity += REJOIN_KICK * a.attaching.kick;
            self.wobble(REJOIN_WOBBLE);
        }
        let mut det = self.pose().detached(self.edge.side);
        if self.held.is_some() && !self.out && det > BREAKS {
            // In a corner, the edge across still holds it: it hangs from
            // that one instead, and the neck to this one thins away as one
            // across a corner does.
            if let Some(dock) = self.held_across(det) {
                self.switch(dock);
                det = self.pose().detached(self.edge.side);
            }
        }
        if self.held.is_some() && !self.out && det > BREAKS {
            // The neck breaks: the card is free, the edge is kicked back
            // into what it bounds, which shows only as it springs out again,
            // the card being drawn over that and unable to take from it,
            // and the drop the neck leaves shrinks away where it hung. It lets
            // go of the keyboard and of clicks outside once it is let go: the
            // grab's surface has the held button, and destroyed under it, its
            // release would reach no surface on sway.
            self.out = true;
            self.bounce.velocity -= a.detaching.kick;
            self.wobble(BREAK_WOBBLE);
            self.ripple = Some((self.along.value, 0.0, 1.0));
            let pose = self.pose();
            let near = pose.across - pose.depth(self.edge.side) / 2.0 * pose.grow.max(0.0);
            self.broke = (pose.along, near);
            self.since = 0.0;
            self.neck = Spring::new(0.0);
            self.shrink = Spring::new(0.0);
            aim(&mut self.shrink, 1.0, a.paced(STRAY));
        } else if self.held.is_none() && self.out && !self.closing() && det < 0.995 && !self.passive
        {
            // Let go free, it came near enough for a neck on its way to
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
