use super::{Card, RESIZE, aim};
use engine::Side;

use crate::liquid::edge::{along_across, flush_at, within};
use crate::liquid::pose::REACHES;
use renderer::Point;

use crate::liquid::{Dock, Edge, Pose};
use crate::motion::Spring;

impl Card {
    /// Hangs it from where the edges are now, after the settings moved
    /// them. Hanging from the edge it opened from, the first of `docks`, it
    /// stays on that edge, wherever it went, another side of the monitor
    /// too; otherwise it goes to the nearest edge on the same side, or with
    /// none left there, to the edge it opened from. It keeps its place on
    /// the monitor and how it moves there, and docked, the edge pulls it in
    /// from there, as at any dock, rather than it jumping with the edge.
    pub fn reframe(&mut self, docks: Vec<Dock>) {
        if self.on_another() {
            // Docked to another card, it stays on it: that card's sides are
            // where they were.
            let others = self.docks.split_off(self.own);
            self.own = docks.len();
            self.docks = docks;
            self.docks.extend(others);
            self.step(0.0);
            return;
        }
        let on_bar = !self.out && self.docks.first().is_some_and(|d| d.edge == self.edge);
        let (edge, along) = (self.edge, self.along.value);
        let far = |d: &Dock| {
            let past = (d.range.0 - along).max(along - d.range.1).max(0.0);
            (d.edge.edge - edge.edge).abs() + past
        };
        let same = (docks.iter())
            .filter(|d| d.edge.side == edge.side)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .copied();
        let first = docks.first().copied();
        let to = if on_bar { first } else { same.or(first) };
        let cornered = self.cornered();
        self.own = docks.len();
        self.docks = docks;
        if let Some(dock) = to {
            self.switch(dock);
        }
        if !self.out && self.held.is_none() && !self.closing() {
            self.settle(cornered);
        }
        self.step(0.0);
    }

    /// Grows or shrinks to `size`, on `docks` made for that size, as a
    /// widget's panel does to what it holds: docked again on the edge it
    /// opened from, the first of `docks`, wherever it was, as close to
    /// `along` it as it may hang, or else to where it hangs now.
    pub fn resize(&mut self, size: (f32, f32), docks: Vec<Dock>, along: Option<f32>) {
        let cornered = self.cornered();
        let size = self.with_row(docks[0].edge.side, size);
        self.size = size;
        aim(&mut self.sized.0, size.0, self.anim.paced(RESIZE));
        aim(&mut self.sized.1, size.1, self.anim.paced(RESIZE));
        self.own = docks.len();
        self.docks = docks;
        let dock = self.docks[0];
        self.switch(dock);
        // In the corner it sat in, it stays there, against the edge across at
        // its new length: within its range it would leave the corner at every
        // change of what it holds.
        let half = Pose::hanging(0.0, size, self.edge.side).length(self.edge.side) / 2.0;
        let half = half + self.border;
        let along = match cornered.and_then(|k| flush_at(&dock.corners, half)[k]) {
            Some(f) => f,
            None => within(dock.range, along.unwrap_or(self.along.target)),
        };
        let hang = Pose::hanging(along, size, self.edge.side);
        self.out = false;
        self.aim_middle((hang.along, hang.across), self.anim.paced(RESIZE));
        self.step(0.0);
    }

    /// Whether it may go where `to`, a card just made, hangs, in its place:
    /// it hangs where it opened, unheld, and `to` opens from the same edge
    /// of the same panel, along which it slides there.
    pub fn rehangs_to(&self, to: &Card) -> bool {
        let line = |c: &Card| (c.docks[0].edge.side, c.docks[0].edge.edge);
        !self.out
            && self.held.is_none()
            && self.edge == self.docks[0].edge
            && self.spec.parent == to.spec.parent
            && line(self) == line(to)
    }

    /// Goes where `to` hangs, at its size, on its docks, in its place: along
    /// the edge and to the new size as one motion, the one [`Card::resize`]
    /// takes, without folding, as the open panel does to another widget's
    /// on its bar.
    pub fn rehang(&mut self, to: Card) {
        let along = to.along.target;
        self.bar_row = to.bar_row;
        self.resize(to.content_size(), to.docks, Some(along));
        // Where `to` hangs already takes the corner its widget is in, and
        // the one this card sat in would keep it there.
        let hang = Pose::hanging(along, self.size, self.edge.side);
        self.aim_middle((hang.along, hang.across), self.anim.paced(RESIZE));
        self.bare = to.bare;
        self.rehung = self.left();
    }

    /// From 0 as it starts to go where [`Card::rehang`] sent it to 1 once
    /// it is there, by what is left of the way, for what it held to fade
    /// out and what it holds now to fade in. 1 while it goes nowhere.
    pub fn arrived(&self) -> f32 {
        if self.rehung <= 0.0 {
            return 1.0;
        }
        1.0 - (self.left() / self.rehung).clamp(0.0, 1.0)
    }

    /// How far it has yet to go, along its edge and in size.
    fn left(&self) -> f32 {
        (self.along.value - self.along.target).abs()
            + (self.sized.0.value - self.size.0).abs()
            + (self.sized.1.value - self.size.1).abs()
    }

    /// Its sides, but the one it hangs by, as edges another card may dock
    /// to, where it is now: its line's outside, running straight between
    /// its corners, which are `round` at the most inside its line, and
    /// covering a line of `overlap` along them, as a frame's edges do.
    pub fn sides(&self, round: f32, overlap: f32) -> Vec<Edge> {
        let [p0, p1] = self.outline();
        let round = round + self.border;
        let screen = self.edge.screen;
        let side = |side, edge, straight: (f32, f32)| Edge {
            side,
            edge,
            overlap,
            screen,
            straight: (straight.0 + round, straight.1 - round),
            bar: None,
        };
        let across = (p0.x, p1.x);
        let down = (p0.y, p1.y);
        [
            side(Side::Above, p0.y, across),
            side(Side::Below, p1.y, across),
            side(Side::Left, p0.x, down),
            side(Side::Right, p1.x, down),
        ]
        .into_iter()
        .filter(|e| e.side != opposite(self.edge.side))
        .collect()
    }

    /// Other cards' sides it may dock to too, `docks`, in place of those it
    /// had, beside the edges its panel gives it.
    pub fn others(&mut self, docks: Vec<Dock>) {
        self.docks.truncate(self.own);
        self.docks.extend(docks);
    }

    /// Whether it hangs from another card's side.
    pub fn on_another(&self) -> bool {
        !self.out && (self.docks[self.own..].iter()).any(|d| d.edge == self.edge)
    }

    /// Free, it hangs from no edge, though it is placed along the one it
    /// came nearest.
    pub fn hangs_from(&self, edge: &Edge) -> bool {
        !self.out && self.edge == *edge
    }

    /// Moves it with the side of another card it hangs from, which is `to`
    /// now: at once rather than on a spring, as one piece with that card.
    pub fn carry(&mut self, to: Edge) {
        let d = to.straight.0 - self.edge.straight.0;
        self.edge = to;
        self.along.value += d;
        self.along.target += d;
        self.dock = (self.dock.0 + d, self.dock.1 + d);
        self.foot.value += d;
        self.foot.target += d;
        if let Some((at, _, _)) = &mut self.ripple {
            *at += d;
        }
        self.step(0.0);
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// While held, the other cards it keeps off, `others`, and how far the
    /// cards docked to it reach past its sides, `reach`, left, up, right
    /// and down.
    pub fn keep_off(&mut self, others: Vec<[Point; 2]>, reach: [f32; 4]) {
        self.keep_off = others;
        self.reach_out = reach;
    }

    /// Where it lies at its middle `at`, along and across, with its line and
    /// the cards docked to it.
    fn reach(&self, (along, across): (f32, f32)) -> [Point; 2] {
        let [p0, p1] = self.lined(
            Pose {
                along,
                across,
                size: self.size,
                ..self.pose()
            }
            .rect(&self.edge),
        );
        let [l, u, r, d] = self.reach_out;
        [
            Point::new(p0.x - l, p0.y - u),
            Point::new(p1.x + r, p1.y + d),
        ]
    }

    /// Headed for `to`, along and across, it gets only as far as the cards
    /// it keeps off let it from where it is headed now, sliding along them
    /// rather than into them.
    pub(super) fn clear(&self, to: (f32, f32)) -> (f32, f32) {
        if self.keep_off.is_empty() {
            return to;
        }
        let from = (self.along.target, self.across.target);
        let (a, b) = (self.reach(from), self.reach(to));
        let (dx, dy) = sweep(&a, (b[0].x - a[0].x, b[0].y - a[0].y), &self.keep_off);
        let p = self.edge.at(from.0, from.1);
        self.edge.local((p.x + dx, p.y + dy))
    }

    /// Held, it doesn't spring into the cards it keeps off past where its
    /// hand stopped: the least way back out of any, and no speed on toward
    /// it.
    pub(super) fn stay_off(&mut self) {
        if self.held.is_none() || self.keep_off.is_empty() {
            return;
        }
        let r = self.reach((self.along.value, self.across.value));
        for o in &self.keep_off {
            if !overlaps(&r, o) {
                continue;
            }
            let x = if r[1].x - o[0].x < o[1].x - r[0].x {
                o[0].x - r[1].x
            } else {
                o[1].x - r[0].x
            };
            let y = if r[1].y - o[0].y < o[1].y - r[0].y {
                o[0].y - r[1].y
            } else {
                o[1].y - r[0].y
            };
            let push = if x.abs() < y.abs() {
                (x, 0.0)
            } else {
                (0.0, y)
            };
            let (along, across) = self.edge.local_vector(push);
            self.along.value += along;
            self.across.value += across;
            if along != 0.0 {
                self.along.velocity = 0.0;
            }
            if across != 0.0 {
                self.across.velocity = 0.0;
            }
            return;
        }
    }

    /// Its corners where it comes to rest, as it is headed now.
    pub fn rest_rect(&self) -> [Point; 2] {
        Pose {
            along: self.along.target,
            across: self.across.target,
            size: self.size,
            ..self.pose()
        }
        .rect(&self.edge)
    }

    /// As [`Card::rest_rect`], with its line round it.
    pub fn rest_outline(&self) -> [Point; 2] {
        self.lined(self.rest_rect())
    }

    /// Along its edge, where its middle may hang, and where it is headed.
    pub fn along(&self) -> ((f32, f32), f32) {
        (self.dock, self.along.target)
    }

    /// Hangs `by` further along its edge than it is headed: at once, as a
    /// card that has yet to grow out, or else docking there as it would.
    pub fn slide(&mut self, by: f32, at_once: bool) {
        let along = self.along.target + by;
        if at_once {
            let hang = Pose::hanging(along, self.size, self.edge.side);
            self.along = Spring::new(hang.along);
            self.across = Spring::new(hang.across);
            self.step(0.0);
        } else {
            self.hang_at(along);
        }
    }

    /// From 0 while it grows or shrinks to 1 once it is all but its size,
    /// for what it holds to fade in as it gets there, laid out for it.
    pub fn resized(&self) -> f32 {
        // The bar's row it takes or gives back is no resize of what it holds,
        // which stays its size below the row.
        let off = (
            self.sized.0.value - self.size.0,
            self.sized.1.value - self.size.1,
        );
        let (along, across) = along_across(self.edge.side, off);
        let across = across - (self.row.value - self.row.target);
        1.0 - (along.abs().max(across.abs()) / 120.0).clamp(0.0, 1.0)
    }

    /// How far it has left `dock`'s edge with its middle at `at`, along
    /// and across its own edge, as [`Pose::detached`] counts it.
    fn detached_from(&self, dock: &Dock, at: (f32, f32)) -> f32 {
        let p = self.edge.at(at.0, at.1);
        let (along, across) = dock.edge.local((p.x, p.y));
        Pose {
            along,
            across,
            dock: dock.range,
            straight: dock.edge.straight,
            corners: dock.corners,
            ..self.pose()
        }
        .detached(dock.edge.side)
    }

    /// Free, it belongs to the edge it comes nearest, so that a bridge
    /// reaches out to it from there, and it docks there. Only once a bridge
    /// could reach it, so that the waves it left stay on the edge it left
    /// while it is far from every edge, and only for an edge clearly
    /// nearer, so that it doesn't flick between two at a corner. While a hand
    /// still holds it and the edge it left still moves, the other waits until
    /// its liquid reaches out, so that the waves run out where they are. `at`
    /// is where its middle is, or is headed, along and across its edge.
    pub(super) fn nearest(&mut self, at: (f32, f32)) {
        let here = self.detached_from(
            &Dock {
                edge: self.edge,
                range: self.dock,
                corners: self.corners,
                island: false,
            },
            at,
        );
        // Over another card, it is behind that card's side, out of which it
        // would count as not pulled at all.
        let p = self.edge.at(at.0, at.1);
        let before = |i: usize, d: &Dock| i < self.own || d.edge.local((p.x, p.y)).1 >= 0.0;
        let best = (self.docks.iter().enumerate())
            .filter(|(i, d)| before(*i, d))
            .map(|(_, d)| (*d, self.detached_from(d, at)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let near = match self.held.is_some() && (self.rippling() || self.bond.value > -0.999) {
            true => REACHES,
            false => 1.0,
        };
        if let Some((dock, det)) = best
            && dock.edge != self.edge
            && det < near
            && det < here - 0.02
        {
            self.switch(dock);
        }
    }

    /// The dock of an edge across one of its corners that holds it more
    /// than its own edge does, `det` out of it.
    pub(super) fn held_across(&self, det: f32) -> Option<Dock> {
        let at = (self.along.value, self.across.value);
        (self.corners.iter().flatten())
            .filter_map(|c| self.docks.iter().find(|d| d.edge == *c))
            .map(|d| (*d, self.detached_from(d, at)))
            .filter(|(_, across)| *across < det)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(d, _)| d)
    }

    /// Moves it onto `dock`'s edge, keeping where it is on the monitor and
    /// how it moves there. The waves, the kick and the liquid belong to the
    /// edge it leaves, and go.
    pub(super) fn switch(&mut self, dock: Dock) {
        let (from, to) = (self.edge, dock.edge);
        let place = |along: f32, across: f32| {
            let p = from.at(along, across);
            to.local((p.x, p.y))
        };
        let (a, c) = (self.along, self.across);
        let value = place(a.value, c.value);
        let target = place(a.target, c.target);
        let velocity = to.local_vector(from.vector((a.velocity, c.velocity)));
        // Turned, each spring keeps its stiffness on the axis it moves on.
        if from.turned(&to) {
            std::mem::swap(&mut self.along, &mut self.across);
            let (s0, s1) = self.squash;
            self.squash = (s1, s0);
        }
        for (s, v, t, w) in [
            (&mut self.along, value.0, target.0, velocity.0),
            (&mut self.across, value.1, target.1, velocity.1),
        ] {
            s.value = v;
            s.target = t;
            s.velocity = w;
        }
        if let Some(h) = &mut self.held {
            *h = to.local_vector(from.vector(*h));
        }
        self.edge = to;
        self.dock = dock.range;
        self.corners = dock.corners;
        self.ripple = None;
        self.bounce.value = self.bounce.target;
        self.bounce.velocity = 0.0;
        self.was = self.pose().detached(to.side);
        // The liquid is the edge's: what stood on the one it leaves goes, and
        // on one far off there is none yet.
        if self.out || self.was >= 0.995 {
            self.dry();
        }
        self.foot = Spring::new(self.along.value);
        self.lean = 0.0;
    }
}

/// The side across: a card on the `side` of its edge hangs by its side
/// facing the edge, from which another card would hang on the side across.
fn opposite(side: Side) -> Side {
    match side {
        Side::Above => Side::Below,
        Side::Below => Side::Above,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

fn overlaps(a: &[Point; 2], b: &[Point; 2]) -> bool {
    a[0].x < b[1].x && b[0].x < a[1].x && a[0].y < b[1].y && b[0].y < a[1].y
}

/// How far `a` moves of `(dx, dy)` before it runs into any of `others`,
/// sliding along what blocks it one way on the other: across then up or
/// down, or the other way round, twice over, whichever gets nearer, so that
/// a long move gets round a corner rather than stopping at it. One it
/// overlaps already doesn't hold it, so that it can get out.
fn sweep(a: &[Point; 2], d: (f32, f32), others: &[[Point; 2]]) -> (f32, f32) {
    let free: Vec<_> = others.iter().filter(|o| !overlaps(a, o)).collect();
    let shift = |r: &[Point; 2], (x, y): (f32, f32)| {
        [
            Point::new(r[0].x + x, r[0].y + y),
            Point::new(r[1].x + x, r[1].y + y),
        ]
    };
    // As far as `r` goes `by` along one axis, `across` saying which.
    let go = |r: &[Point; 2], by: f32, across: bool| {
        let mut by = by;
        for o in &free {
            let (lo, hi, olo, ohi, side) = if across {
                (
                    r[0].x,
                    r[1].x,
                    o[0].x,
                    o[1].x,
                    r[0].y < o[1].y && o[0].y < r[1].y,
                )
            } else {
                (
                    r[0].y,
                    r[1].y,
                    o[0].y,
                    o[1].y,
                    r[0].x < o[1].x && o[0].x < r[1].x,
                )
            };
            if !side {
                continue;
            }
            if by > 0.0 && hi <= olo {
                by = by.min(olo - hi);
            } else if by < 0.0 && lo >= ohi {
                by = by.max(ohi - lo);
            }
        }
        by
    };
    let tries = [true, false].map(|first| {
        let (mut r, mut moved) = (*a, (0.0, 0.0));
        for _ in 0..2 {
            for across in [first, !first] {
                let left = if across { d.0 - moved.0 } else { d.1 - moved.1 };
                let by = go(&r, left, across);
                let step = if across { (by, 0.0) } else { (0.0, by) };
                r = shift(&r, step);
                moved = (moved.0 + step.0, moved.1 + step.1);
            }
        }
        moved
    });
    let short = |m: &(f32, f32)| (d.0 - m.0).hypot(d.1 - m.1);
    if short(&tries[0]) <= short(&tries[1]) {
        tries[0]
    } else {
        tries[1]
    }
}
