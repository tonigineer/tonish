use super::{Card, RESIZE, aim};
use crate::liquid::edge::within;
use crate::liquid::{Dock, Pose};
use crate::motion::Spring;

impl Card {
    /// Hangs it from where the edges are now, after the settings moved
    /// them. Hanging from the bar, it stays on the bar, wherever the bar
    /// went, another side of the monitor too; otherwise it goes to the
    /// nearest edge on the same side, or with none left there, to the bar.
    /// It keeps its place on the monitor and how it moves there, and
    /// docked, the edge pulls it in from there, as at any dock, rather than
    /// it jumping with the edge.
    pub fn reframe(&mut self, docks: Vec<Dock>, bar: (f32, f32)) {
        if self.covers() {
            // It stays over the monitor, on the bar's edge as it is now,
            // which it lands on again.
            self.docks = docks;
            self.bar = bar;
            self.switch(self.docks[0]);
            let middle = self.edge.local((self.size.0 / 2.0, self.size.1 / 2.0));
            self.aim_middle(middle, RESIZE);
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
        self.docks = docks;
        self.bar = bar;
        if let Some(dock) = to {
            self.switch(dock);
        }
        if !self.out && self.held.is_none() && !self.closing() {
            self.settle(cornered);
        }
        self.step(0.0);
    }

    /// Grows or shrinks to `size`, on `docks` made for that size, as the
    /// settings do to fill the monitor and back: docked again on the bar,
    /// wherever it was, as close to `along` it as it may hang, or else to
    /// where it hangs now.
    pub fn resize(
        &mut self,
        size: (f32, f32),
        docks: Vec<Dock>,
        bar: (f32, f32),
        along: Option<f32>,
    ) {
        self.size = size;
        aim(&mut self.sized.0, size.0, RESIZE);
        aim(&mut self.sized.1, size.1, RESIZE);
        self.docks = docks;
        self.bar = bar;
        let dock = self.docks[0];
        self.switch(dock);
        let along = within(dock.range, along.unwrap_or(self.along.target));
        let hang = Pose::hanging(along, size, self.edge.side);
        self.out = false;
        self.aim_middle((hang.along, hang.across), RESIZE);
        self.step(0.0);
    }

    /// Leaves its edge, joined to none, and grows over all of the monitor,
    /// `screen` large, rounding its corners as the monitor's are, by
    /// `radius`, as the settings do to fill it: no longer a panel of the bar,
    /// though on the bar's edge, which it lands on again.
    pub fn cover(&mut self, screen: (f32, f32), radius: f32) {
        self.screen_radius = radius;
        self.size = screen;
        self.held = None;
        self.switch(self.docks[0]);
        self.out = false;
        aim(&mut self.sized.0, screen.0, RESIZE);
        aim(&mut self.sized.1, screen.1, RESIZE);
        let middle = self.edge.local((screen.0 / 2.0, screen.1 / 2.0));
        self.aim_middle(middle, RESIZE);
        aim(&mut self.covering, 1.0, RESIZE);
        // Landing again, its neck grows in rather than appear.
        self.neck = Spring::new(0.0);
        self.step(0.0);
    }

    /// Shrinks from covering the monitor to `size`, on `docks` made for that
    /// size, and lands on the bar again, as close to `along` as it may hang.
    pub fn uncover(
        &mut self,
        size: (f32, f32),
        docks: Vec<Dock>,
        bar: (f32, f32),
        along: Option<f32>,
    ) {
        aim(&mut self.covering, 0.0, RESIZE);
        self.resize(size, docks, bar, along);
    }

    /// Whether it covers the monitor, or is on its way there.
    pub fn covers(&self) -> bool {
        self.covering.target > 0.5
    }

    /// From 0 while it grows or shrinks to 1 once it is all but its size,
    /// for what it holds to fade in as it gets there, laid out for it.
    pub fn resized(&self) -> f32 {
        let off = (self.sized.0.value - self.size.0).abs();
        let off = off.max((self.sized.1.value - self.size.1).abs());
        1.0 - (off / 120.0).clamp(0.0, 1.0)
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

    /// Free, it belongs to the edge it comes nearest, so that a neck
    /// reaches out to it from there, and it docks there. Only once a neck
    /// could reach it, so that the waves it left stay on the edge it left
    /// while it is far from every edge, and only for an edge clearly
    /// nearer, so that it doesn't flick between two at a corner. `at` is
    /// where its middle is, or is headed, along and across its edge.
    pub(super) fn nearest(&mut self, at: (f32, f32)) {
        let here = self.detached_from(
            &Dock {
                edge: self.edge,
                range: self.dock,
                corners: self.corners,
            },
            at,
        );
        let best = (self.docks.iter())
            .map(|d| (*d, self.detached_from(d, at)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((dock, det)) = best
            && dock.edge != self.edge
            && det < 1.0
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
    /// how it moves there. The waves, the kick and the drop belong to the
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
        for s in [&mut self.bounce, &mut self.shrink] {
            s.value = s.target;
            s.velocity = 0.0;
        }
        self.was = self.pose().detached(to.side);
    }
}
