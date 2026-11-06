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
use super::{Collapse, Dock, Edge, Pose};
use crate::config::{Animation, Motion, Wobble};
use crate::motion::Spring;

/// Growing to fill the monitor and back, in about a third of a second, with
/// its side at the edge staying there, which its size and its place moving
/// alike on one motion make sure of, and without overshooting, which would
/// take a card that fills the monitor past its sides.
const RESIZE: Motion = Motion {
    stiffness: 300.0,
    damping: 1.0,
};

/// The drop a broken neck leaves shrinks away, and a neck that reaches out
/// again grows in, in about a quarter of a second, without overshooting,
/// which would grow either back.
const SHRINK: Motion = Motion {
    stiffness: 400.0,
    damping: 1.0,
};

/// How much the card stretches for its speed, and at most, with a wobble
/// amount of 1.
const SQUASH: f32 = 0.0001;
const SQUASH_MAX: f32 = 0.15;

pub(crate) fn squash(speed: f32, wobble: &Wobble) -> f32 {
    (speed.abs() * SQUASH).min(SQUASH_MAX) * wobble.amount
}

/// The necks from the edges across its corners reach out to it, and go, in
/// about a tenth of a second, without overshooting.
const REACHING: Motion = Motion {
    stiffness: 400.0,
    damping: 1.0,
};

/// The pin grows in, and shrinks away, in about a quarter of a second, a
/// little past its size, and grows by a fifth under the pointer.
const PIN: Motion = Motion {
    stiffness: 260.0,
    damping: 0.55,
};
const PIN_LIT: f32 = 1.2;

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
    /// Every edge it may dock to, its own among them, the bar's first.
    docks: Vec<Dock>,
    /// Along the first edge, where the bar itself runs straight, which the
    /// edge may run on past, into the frame's.
    bar: (f32, f32),
    /// Its width and height on the monitor, in logical pixels, which it
    /// grows to, and is as soon as [`Card::resize`] has done.
    pub size: (f32, f32),
    /// Its width and height now.
    sized: (Spring, Spring),
    /// As [`Pose::covering`], and the radius it rounds its corners by then.
    covering: Spring,
    screen_radius: f32,
    /// Shown while the pointer rests on what it hangs from, it takes no
    /// pointer, which stays on the bar, and has no grip.
    passive: bool,
    /// Folded into the bar while it shows nothing, but open still, so that
    /// it keeps the grab and the keyboard, as the launcher's list is before
    /// anything matches.
    tucked: bool,
    /// The settings' animation section, which a save changes in the middle
    /// of a motion.
    pub anim: Animation,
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
    /// Seconds since the neck last broke.
    since: f32,
    /// While the grip is held: where on the card it was taken, from the
    /// card's middle, along and across.
    held: Option<(f32, f32)>,
    /// Off its edge since its neck broke, until it docks again: a neck that
    /// reaches out to it again doesn't bring it back by itself.
    out: bool,
    hover: bool,
    /// The pointer is over the pin, and was pressed on it, which a release
    /// on it too makes a click.
    on_pin: bool,
    pin_pressed: bool,
    /// Where waves started on the edge, and seconds since: a clock
    /// rather than a spring, since waves run at a steady speed.
    ripple: Option<(f32, f32)>,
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
    /// of them. `bar` is where along that edge the bar itself runs.
    pub fn new(
        spec: PopupSpec,
        docks: Vec<Dock>,
        bar: (f32, f32),
        size: (f32, f32),
        home: f32,
        anim: Animation,
    ) -> Self {
        let Dock {
            edge,
            range: dock,
            corners,
        } = docks[0];
        let card = Pose::hanging(home, size, edge.side);
        let mut grow = Spring::new(0.0);
        aim(&mut grow, 1.0, anim.popout);
        Self {
            spec,
            edge,
            docks,
            bar,
            size,
            sized: (Spring::new(size.0), Spring::new(size.1)),
            covering: Spring::new(0.0),
            screen_radius: 0.0,
            passive: false,
            tucked: false,
            anim,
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
            since: f32::INFINITY,
            held: None,
            out: false,
            hover: false,
            on_pin: false,
            pin_pressed: false,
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
        } else {
            self.aim_middle((along, across), RESIZE);
        }
        self.step(0.0);
    }

    /// Grows or shrinks to `size` where it is, on the edge it hangs from,
    /// or free, about its middle.
    pub fn regrow(&mut self, size: (f32, f32)) {
        self.size = size;
        aim(&mut self.sized.0, size.0, RESIZE);
        aim(&mut self.sized.1, size.1, RESIZE);
        if !self.out {
            let hang = Pose::hanging(self.along.target, size, self.edge.side);
            self.aim_middle((hang.along, hang.across), RESIZE);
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
            (1.0, self.anim.popout)
        };
        aim(&mut self.grow, target, m);
        self.step(0.0);
    }

    /// The edge of the bar it opened from, where its surface draws the bar.
    pub fn bar(&self) -> Option<Edge> {
        Some(self.docks[0].edge).filter(|e| e.bar.is_some())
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
                .is_some_and(|(_, t)| t < self.anim.ripples.duration)
    }

    pub fn gone(&self) -> bool {
        self.closing() && !self.moving()
    }

    /// Docked anywhere but under the bar it opened from, where it shows a
    /// pin: it stays there, as a free card stays where it is let go, and
    /// takes neither the keyboard nor clicks outside, which would fold it
    /// away at the next click elsewhere.
    pub fn pinned(&self) -> bool {
        let on_bar = self.edge == self.docks[0].edge
            && (self.bar.0..=self.bar.1).contains(&self.along.target);
        !self.out && self.held.is_none() && !self.closing() && !on_bar
    }

    /// Every spring, for what each of them is asked alike.
    fn springs(&self) -> [&Spring; 13] {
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
            &self.covering,
            &self.pin,
            &self.reaching,
        ]
    }

    fn springs_mut(&mut self) -> [&mut Spring; 13] {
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
            &mut self.covering,
            &mut self.pin,
            &mut self.reaching,
        ]
    }

    pub fn pose(&self) -> Pose {
        let mut card = Pose {
            along: self.along.value,
            across: self.across.value,
            size: (self.sized.0.value, self.sized.1.value),
            grow: self.grow.value,
            stretch: (self.squash.0.value, self.squash.1.value),
            bounce: self.bounce.value,
            ripple: self.ripple,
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
            covering: self.covering.value.clamp(0.0, 1.0),
            screen_radius: self.screen_radius,
            handle: if self.passive { 0.0 } else { 1.0 },
        };
        // Broken, it reaches for the card again only once the card is well
        // back inside where it would break, and the drop has gone.
        let det = card.detached(self.edge.side);
        // Covering the monitor, it is no edge's, and lands on its own again
        // before a neck joins it.
        card.joined = ((!self.out && det < 0.995) || (self.out && det < 0.9 && self.since > 0.45))
            && self.covering.value < 0.4;
        let left = (1.0 - self.shrink.value).clamp(0.0, 1.0);
        card.collapse = (!card.joined && left > 0.001).then_some(Collapse {
            along: self.broke.0,
            out: self.broke.1,
            left,
        });
        card
    }

    /// Its corners once it is open, where it is now, as [`Pose::rect`] has
    /// them.
    pub fn rect(&self) -> [Point; 2] {
        self.pose().rect(&self.edge)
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
        let size = match (pinned, self.on_pin) {
            (false, _) => 0.0,
            (true, false) => 1.0,
            (true, true) => PIN_LIT,
        };
        aim(&mut self.pin, size, PIN);
        let held = if self.held.is_some() { 1.0 } else { 0.0 };
        aim(&mut self.reaching, held, REACHING);
        if pinned {
            self.spec.grab = false;
        }
        // Growing, its middle moves out with half its depth, as its side at
        // the edge stays there, which is no motion of its own to squash it.
        let sized = (self.sized.0.velocity, self.sized.1.velocity);
        let growing = along_across(self.edge.side, sized).1 / 2.0;
        let (along, across) = (
            squash(self.along.velocity, &a.wobble),
            squash(self.across.velocity - growing, &a.wobble),
        );
        aim(&mut self.squash.0, along, a.wobble.motion());
        aim(&mut self.squash.1, across, a.wobble.motion());
        for s in self.springs_mut() {
            s.step(dt);
        }
        self.since += dt;
        if self.out && !self.closing() {
            self.nearest((self.along.value, self.across.value));
        }
        if let Some((_, t)) = &mut self.ripple {
            // At most 0.1 s, as the springs, so that the waves resume rather
            // than jump after a pause.
            *t += dt.min(0.1);
        }
        if self.neck.target < 1.0 && self.pose().joined {
            aim(&mut self.neck, 1.0, SHRINK);
        }
        let mut det = self.pose().detached(self.edge.side);
        if self.held.is_some() && !self.out && det > 0.95 {
            // In a corner, the edge across still holds it: it hangs from
            // that one instead, and the neck to this one thins away as one
            // across a corner does.
            if let Some(dock) = self.held_across(det) {
                self.switch(dock);
                det = self.pose().detached(self.edge.side);
            }
        }
        if self.held.is_some() && !self.out && det > 0.95 {
            // The neck breaks: the card is free, the edge is kicked back
            // into what it bounds, which shows only as it springs out again,
            // the card being drawn over that and unable to take from it,
            // and the drop the neck leaves shrinks away where it hung. It lets
            // go of the keyboard and of clicks outside once it is let go: the
            // grab's surface has the held button, and destroyed under it, its
            // release would reach no surface on sway.
            self.out = true;
            self.bounce.velocity -= a.detaching.kick;
            self.ripple = Some((self.along.value, 0.0));
            let pose = self.pose();
            let near = pose.across - pose.depth(self.edge.side) / 2.0 * pose.grow.max(0.0);
            self.broke = (pose.along, near);
            self.since = 0.0;
            self.neck = Spring::new(0.0);
            self.shrink = Spring::new(0.0);
            aim(&mut self.shrink, 1.0, SHRINK);
        } else if self.held.is_none() && self.out && !self.closing() && det < 0.995 {
            // Let go free, it came near enough for a neck on its way to
            // rest: the edge pulls it in.
            self.dock();
        }
        if !self.closing() && self.was >= 0.05 && det < 0.05 {
            self.bounce.velocity += a.attaching.kick;
            self.ripple = Some((self.along.value, 0.0));
        }
        self.was = det;
        if self.closing() && !self.folded && det < 0.5 && self.grow.value < 0.06 {
            // All but back in the edge: it leaves waves where it went in.
            self.folded = true;
            self.ripple = Some((self.along.value, 0.0));
        }
        self.spec.input = if self.closing() || self.passive || self.tucked {
            None
        } else if self.held.is_some() {
            // The whole monitor while the grip is held, so that the pointer
            // can't leave the popup during the drag: during the grab sway
            // holds on to no surface for a held button.
            let (w, h) = self.edge.screen;
            Some((0, 0, w as i32, h as i32))
        } else {
            let [p0, p1] = self.rect();
            let (x0, y0) = (p0.x.floor() as i32, p0.y.floor() as i32);
            Some((x0, y0, p1.x.ceil() as i32 - x0, p1.y.ceil() as i32 - y0))
        };
    }

    fn aim_middle(&mut self, (along, across): (f32, f32), m: Motion) {
        aim(&mut self.along, along, m);
        aim(&mut self.across, across, m);
    }
}

fn aim(spring: &mut Spring, target: f32, m: Motion) {
    spring.aim(target, m.stiffness, m.damping);
}
