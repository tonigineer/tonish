use engine::Cursor;

use super::{Card, MOVED, SAG, SLIDE, aim};
use crate::liquid::Pose;
use crate::liquid::edge::{rest, within};
use crate::motion::Spring;

impl Card {
    /// The pointer left the card, so that the grip goes dark and the pin
    /// shrinks back. Returns whether that needs a frame.
    pub fn leave(&mut self) -> bool {
        std::mem::take(&mut self.hover) | std::mem::take(&mut self.on_button)
    }

    /// Folds the card back into its edge, or, off it, shrinks it where
    /// it is. It lets go of clicks and the keyboard at once.
    pub fn close(&mut self) {
        self.tucked = false;
        aim(&mut self.grow, 0.0, self.anim.fold);
        self.spec.grab = false;
        self.spec.input.clear();
        self.held = None;
    }

    /// Closes it without folding: it draws nothing from the next frame, for
    /// a card that must not show over what came in front of its edge.
    pub fn vanish(&mut self) {
        self.close();
        self.grow = Spring::new(0.0);
    }

    /// A modal card has no grip to pull it by.
    pub fn on_grip(&self, at: (f32, f32)) -> bool {
        !self.closing()
            && !self.modal
            && !self.passive
            && !self.bare
            && self.pose().on_grip(&self.edge, at)
    }

    pub fn bare(&mut self, bare: bool) {
        self.bare = bare;
    }

    pub fn is_bare(&self) -> bool {
        self.bare
    }

    /// With `true`, it only shows something while the pointer rests on what
    /// it hangs from: it takes no pointer, which stays there to tell when it
    /// leaves, holds no grab and shows no grip. With `false`, as a click
    /// there makes it a panel, it takes the pointer and the grab again, in
    /// the batch of that press, as a grab must start.
    pub fn passive(&mut self, passive: bool) {
        self.passive = passive;
        self.spec.grab = !passive;
        self.step(0.0);
    }

    pub fn is_passive(&self) -> bool {
        self.passive
    }

    /// With `true`, it takes the pointer over the whole monitor, as while
    /// its grip is held, while the shell holds on to a press elsewhere: at
    /// once, in the batch of the press, so that the first motion of a drag
    /// already lands on it.
    pub fn cover(&mut self, cover: bool) {
        self.covers = cover;
        self.step(0.0);
    }

    /// Makes it a modal card, `size` large, resting at once with its middle
    /// at `middle` on the monitor, free of every edge: as it opens, or again
    /// where the room it sits in has changed. The shell draws its zoom from
    /// how far it has grown.
    pub fn modal(&mut self, size: (f32, f32), middle: (f32, f32)) {
        self.modal = true;
        self.held = None;
        self.size = size;
        self.sized = (Spring::new(size.0), Spring::new(size.1));
        self.float(middle, true);
    }

    pub fn is_modal(&self) -> bool {
        self.modal
    }

    /// Over the button that closes it, or its pin while pinned, which
    /// every card has but one that only shows something while the pointer
    /// rests on what it hangs from.
    pub fn on_button(&self, at: (f32, f32)) -> bool {
        !self.closing()
            && !self.passive
            && !self.bare
            && self.pose().on_button(&self.edge, self.button, at)
    }

    /// Whether the pointer is over the button, which lights it.
    pub fn button_lit(&self) -> bool {
        self.on_button
    }

    /// A press on the button, which the release turns into a click if it
    /// is on the button too, as a button takes a click.
    pub fn press_button(&mut self, at: (f32, f32)) -> bool {
        self.button_pressed = self.on_button(at);
        self.button_pressed
    }

    /// Whether this release ends a click on the button.
    pub fn release_button(&mut self, at: (f32, f32)) -> bool {
        std::mem::take(&mut self.button_pressed) && self.on_button(at)
    }

    pub fn on_card(&self, at: (f32, f32)) -> bool {
        let [p0, p1] = self.rect();
        (p0.x..p1.x).contains(&at.0) && (p0.y..p1.y).contains(&at.1)
    }

    pub fn hold(&mut self, at: (f32, f32)) {
        let (along, across) = self.edge.local(at);
        self.held = Some((along - self.along.value, across - self.across.value));
        self.taken = Some(at);
        self.step(0.0);
    }

    /// While the grip is held, the card follows the pointer, a little
    /// behind. Returns whether that needs a frame: while it is held, or as
    /// the pointer comes onto the grip or leaves it, which lights it.
    pub fn drag(&mut self, at: (f32, f32)) -> bool {
        let (hover, on_button) = (self.on_grip(at), self.on_button(at));
        let lit = hover != self.hover || on_button != self.on_button;
        (self.hover, self.on_button) = (hover, on_button);
        let Some((da, dc)) = self.held else {
            return lit;
        };
        if let Some(from) = self.taken
            && (at.0 - from.0).hypot(at.1 - from.1) > MOVED
        {
            self.taken = None;
            self.moved = true;
        }
        let (along, across) = self.edge.local(at);
        let (mut along, mut across) = (along - da, across - dc);
        if !self.out {
            // Past where it may dock, it slides on at half the hand's pace
            // and sags off the edge, as liquid off the end of a ledge, until
            // the neck breaks, rather than stopping as against a wall. Into
            // a corner, it goes as far as the edge across, which stops it.
            let side = self.edge.side;
            let [f0, f1] = self.pose().flush(side);
            let (lo, hi) = (self.dock.0, self.dock.1.max(self.dock.0));
            let (lo, hi) = (f0.unwrap_or(lo), f1.unwrap_or(hi).max(lo));
            let docked = along.clamp(lo, hi);
            if (along < lo && f0.is_none()) || (along > hi && f1.is_none()) {
                across += (along - docked).abs() * SAG;
                along = docked + (along - docked) * SLIDE;
            } else {
                along = docked;
            }
            // Near a corner, the edge across pulls it in as its own edge
            // does.
            let snap = self.snap();
            for f in [f0, f1].into_iter().flatten() {
                let gap = (along - f).abs();
                if gap < snap {
                    along -= (along - f) * self.anim.detaching.pull * (1.0 - gap / snap);
                }
            }
        }
        let half = self.pose().half(self.edge.side);
        let (along, mut across) = self.edge.keep(half, (along, across));
        if !self.out {
            // Pulled by the edge while the neck holds, less as it stretches.
            let hang = Pose::hanging(along, self.size, self.edge.side).across;
            let stretched = Pose {
                across,
                ..self.pose()
            }
            .detached(self.edge.side);
            across -= (across - hang) * self.anim.detaching.pull * (1.0 - stretched);
        }
        let to = self.clear((along, across));
        self.aim_middle(to, self.anim.drag);
        true
    }

    /// Let go while a neck joins it to an edge, the edge pulls it in, and it
    /// docks where it is along the edge, as far as the edge runs straight.
    /// Free, it stays where it was let go.
    pub fn release(&mut self) {
        if self.held.take().is_none() {
            return;
        }
        // Where it is drawn trails the hand, so the edge it is headed for
        // is the one it docks to.
        if self.out {
            self.nearest((self.along.target, self.across.target));
        }
        let side = self.edge.side;
        let card = self.pose();
        let bound = Pose {
            along: self.along.target,
            across: self.across.target,
            ..card
        };
        // Where it is drawn trails the hand, so where it was headed counts
        // too: brought back fast, it is let go further out than it comes to
        // rest.
        if card.detached(side) < 0.995 || bound.detached(side) < 0.995 {
            self.dock();
        } else {
            self.spec.grab = false;
            let headed = (self.along.target, self.across.target);
            self.aim_middle(headed, self.anim.drag);
        }
        self.step(0.0);
    }

    /// How near the edge across a corner pulls the card into it: as far as
    /// a neck from it reaches, so that no card comes to rest with a neck
    /// stretched to it.
    fn snap(&self) -> f32 {
        self.anim.detaching.distance
    }

    /// Docks where it is headed along its edge, within where it may, or
    /// near a corner, in the corner, against the edge across too.
    pub(super) fn dock(&mut self) {
        let flush = self.pose().flush(self.edge.side);
        let along = rest(self.along.target, self.dock, flush, self.snap());
        self.hang_at(along);
    }

    /// Which end's corner it sits in, against the edge across, if it does.
    pub(super) fn cornered(&self) -> Option<usize> {
        let along = self.along.target;
        let flush = self.pose().flush(self.edge.side);
        (0..2).find(|&k| flush[k].is_some_and(|f| (along - f).abs() < 1.0))
    }

    /// Docks where it is along its edge, within where it may, without the
    /// pull of a corner it is near, which is for the hand: in the corner
    /// only if it sat in one.
    pub(super) fn settle(&mut self, cornered: Option<usize>) {
        let along = self.along.target;
        let flush = self.pose().flush(self.edge.side);
        let along = match cornered.and_then(|k| flush[k]) {
            Some(f) => f,
            None => within(self.dock, along),
        };
        self.hang_at(along);
    }

    pub(super) fn hang_at(&mut self, along: f32) {
        self.out = false;
        let hang = Pose::hanging(along, self.size, self.edge.side);
        self.aim_middle((hang.along, hang.across), self.anim.attaching.motion());
    }

    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    pub fn cursor(&self, at: (f32, f32)) -> Cursor {
        if self.held.is_some() {
            Cursor::Grabbing
        } else if self.on_grip(at) {
            Cursor::Grab
        } else if self.on_button(at) {
            Cursor::Pointer
        } else {
            Cursor::Default
        }
    }
}
