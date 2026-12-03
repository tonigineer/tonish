//! A panel graph's zoom: how much of what its widget keeps the graph shows,
//! which the wheel narrows and widens round the moment under the pointer,
//! and where that ends, at the newest reading, which it then follows, or at
//! one in the past, where it stays as readings come.

use std::time::Instant;

use tracing::debug;

use crate::motion::Spring;

/// How much a notch of the wheel narrows or widens the span, and the
/// springs' stiffness, critically damped: the sketch's, which the user
/// tried.
const NOTCH: f32 = 1.35;
const STIFFNESS: f32 = 260.0;
/// The narrowest a graph zooms in to, in seconds.
const LEAST: f32 = 30.0;
/// How near the newest reading an end comes, in readings, to follow it
/// again: the half reading that rounds to it.
const NEAR: f32 = 0.5;

/// Which reading a graph's window ends at.
///
/// One in the past ends at a reading's count since the readings started
/// rather than at a place back from the newest, so that it keeps the same
/// readings, and its columns stand, as new ones come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// So many readings before the newest, which it follows: 0 once it
    /// has sprung back to it.
    Behind(u64),
    /// The reading counted so far.
    At(u64),
}

impl End {
    /// The count of the reading it ends at, the newest being the `taken`th.
    pub(crate) fn of(self, taken: u64) -> u64 {
        match self {
            End::Behind(behind) => taken.saturating_sub(behind),
            End::At(count) => count.min(taken),
        }
    }
}

/// Where a graph's window is in what its widget keeps, as it draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    /// From its oldest reading to its newest, as shares of what is kept,
    /// 0 the oldest kept and 1 the newest.
    pub within: [f32; 2],
    /// Whether it follows the newest reading, or springs back to it, as
    /// it slides along; one that doesn't has the Live button.
    pub live: bool,
    /// Whether it is other than the one the panel opened with: the strip
    /// shows only then, since at the opening span it would say the same
    /// on every panel.
    pub moved: bool,
}

/// The readings a zoomed graph spans now, and how it shows them. Not
/// `Window`, which is the renderer's clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Span {
    /// The readings it spans, and the one it ends at.
    pub places: usize,
    pub end: End,
    pub view: View,
}

impl Span {
    /// In readings, how far its newest reading is behind the newest, the
    /// `taken`th, and how long before now that reading was, `shift` of the
    /// way into the next reading's while: a window that follows now slides
    /// that while along, and one in the past stands still and counts it,
    /// so that its times count from now.
    pub(crate) fn behind(&self, taken: u64, shift: f32) -> (f32, f32) {
        let behind = (taken - self.end.of(taken)) as f32;
        let ago = if self.view.live {
            behind
        } else {
            behind + shift
        };
        (behind, ago)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zoom {
    /// Its widget's name and every how many seconds it reads, for the log.
    widget: &'static str,
    every: f32,
    /// In readings: the span the panel opens with, the narrowest and the
    /// widest, which is everything kept.
    opening: f32,
    least: f32,
    most: f32,
    /// The span's logarithm, in readings, so that each notch, the same
    /// factor in or out, takes as long and looks alike whatever the span.
    span: Spring,
    /// Where the window ends: `end` readings after the `from`th counted, or
    /// while `from` is none, after the newest, which it then follows. The
    /// spring is kept apart from the count, near 0: an f32 holds the count
    /// of a day's readings only to a reading or two, and a spring that far
    /// from 0 counts as settled up to readings short of its target.
    from: Option<u64>,
    end: Spring,
    /// The newest reading's count and where the plot lies across, as last
    /// drawn, by which a notch finds the moment under the pointer.
    taken: u64,
    across: [f32; 2],
    /// When the springs were last stepped, none while they rest.
    stepped: Option<Instant>,
}

impl Zoom {
    /// For widget `widget`'s graph, which opens with `opening` readings,
    /// read every `every` seconds, of the `kept` the widget keeps.
    pub(crate) fn new(widget: &'static str, opening: usize, every: f32, kept: usize) -> Self {
        let opening = opening.max(2) as f32;
        Self {
            widget,
            every,
            opening,
            least: (LEAST / every).round().min(opening),
            most: (kept as f32).max(opening),
            span: Spring::new(opening.ln()),
            from: None,
            end: Spring::new(0.0),
            taken: 0,
            across: [0.0; 2],
            stepped: None,
        }
    }

    /// The wheel's `notches` at `x` across, in the pixels of the plot
    /// [`Zoom::drawn`] was last given, down being positive, which widens
    /// it: the reading under the pointer stays under it. An end that
    /// reaches the newest reading follows it again.
    pub(crate) fn wheel(&mut self, notches: f32, x: f32) {
        let [left, right] = self.across;
        let share = if right > left {
            ((x - left) / (right - left)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let span = self.span.target.exp();
        let wider = (span * NOTCH.powf(notches)).clamp(self.least, self.most);
        let under = self.behind_aimed() + (1.0 - share) * span;
        let have = (self.taken as f32).min(self.most);
        let behind = (under - (1.0 - share) * wider).clamp(0.0, (have - wider).max(0.0));
        self.start();
        self.span.aim(wider.ln(), STIFFNESS, 1.0);
        self.aim_end(behind);
        let seconds = wider * self.every;
        debug!(widget = %self.widget, span = ?seconds, live = ?self.following(), "graph zoomed");
    }

    /// Back to the span it opened with, following now, as the panel opens.
    pub(crate) fn reset(&mut self) {
        self.span = Spring::new(self.opening.ln());
        self.from = None;
        self.end = Spring::new(0.0);
        self.stepped = None;
    }

    /// Whether its end follows the newest reading, or springs back to it.
    pub(crate) fn following(&self) -> bool {
        self.from.is_none()
    }

    /// Back to the newest reading at the same span, following it from then.
    pub(crate) fn live(&mut self) {
        self.start();
        self.aim_end(0.0);
    }

    /// The window to draw at `now`, the springs stepped to it.
    pub(crate) fn window(&mut self, now: Instant) -> Span {
        if let Some(then) = self.stepped {
            let dt = now.saturating_duration_since(then).as_secs_f32();
            self.span.step(dt);
            self.end.step(dt);
        }
        self.stepped = self.moving().then_some(now);
        let span = self.span.value.exp();
        let end = match self.from {
            None => End::Behind((-self.end.value).round().max(0.0) as u64),
            Some(from) => End::At((from as i64 + self.end.value.round() as i64).max(0) as u64),
        };
        let behind = self.behind_now().max(0.0);
        let within = [behind + span, behind].map(|b| 1.0 - b / self.most);
        let moved = end != End::Behind(0) || (span - self.opening).abs() >= 0.5;
        Span {
            places: span.round().max(2.0) as usize,
            end,
            view: View {
                within,
                live: self.following(),
                moved,
            },
        }
    }

    /// The window was drawn with the newest reading the `taken`th and the
    /// plot from `across[0]` to `across[1]`, for the next notch.
    pub(crate) fn drawn(&mut self, taken: u64, across: [f32; 2]) {
        self.taken = taken;
        self.across = across;
    }

    /// Whether either spring is on its way, which has the panel drawn at
    /// every frame.
    pub(crate) fn moving(&self) -> bool {
        !self.span.settled() || !self.end.settled()
    }

    /// How many readings before the newest the end is now.
    fn behind_now(&self) -> f32 {
        match self.from {
            None => -self.end.value,
            Some(from) => (self.taken as i64 - from as i64) as f32 - self.end.value,
        }
    }

    /// How many readings before the newest the end is on its way to.
    fn behind_aimed(&self) -> f32 {
        self.from
            .map_or(0.0, |from| (self.taken as i64 - from as i64) as f32)
    }

    /// Has the end spring to `behind` readings before the newest: from
    /// there on following it where that is the newest, or staying at that
    /// reading.
    fn aim_end(&mut self, behind: f32) {
        let now = self.behind_now();
        if behind < NEAR {
            self.from = None;
            self.end.value = -now;
        } else {
            let at = self.taken.saturating_sub(behind.round() as u64);
            self.from = Some(at);
            self.end.value = (self.taken as i64 - at as i64) as f32 - now;
        }
        self.end.aim(0.0, STIFFNESS, 1.0);
    }

    /// Springs that rested start their motion at the next draw, rather
    /// than with the time since the last.
    fn start(&mut self) {
        if !self.moving() {
            self.stepped = None;
        }
    }

    /// The window once the springs have come to rest, stepped at 60 frames
    /// a second of made-up time, for the tests.
    #[cfg(test)]
    pub(crate) fn rest(&mut self) -> Span {
        let mut at = Instant::now();
        for _ in 0..600 {
            let window = self.window(at);
            if !self.moving() {
                return window;
            }
            at += std::time::Duration::from_secs_f32(1.0 / 60.0);
        }
        panic!("the zoom still moves after 10 s: {self:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Following now, its newest reading slides in over the next one's
    /// while, which its age leaves out; standing in the past, it counts
    /// that while, so that its times count from now.
    #[test]
    fn a_window_s_age_counts_the_slide_only_in_the_past() {
        let span = |end, live| Span {
            places: 60,
            end,
            view: View {
                within: [0.0, 1.0],
                live,
                moved: false,
            },
        };
        assert_eq!(span(End::Behind(0), true).behind(500, 0.25), (0.0, 0.0));
        assert_eq!(span(End::At(490), false).behind(500, 0.25), (10.0, 10.25));
    }

    /// The newest reading's count in the tests.
    const TAKEN: u64 = 1000;

    /// The system's graph at a reading a second, which opens with the last
    /// minute of the 7200 readings kept, drawn on a plot from 0 to 300
    /// across with the newest reading the [`TAKEN`]th.
    fn zoom() -> Zoom {
        let mut z = Zoom::new("system", 60, 1.0, 7200);
        z.drawn(TAKEN, [0.0, 300.0]);
        z
    }

    /// The count of the reading at `x` on the plot in `w`.
    fn under(w: &Span, x: f32) -> f32 {
        w.end.of(TAKEN) as f32 - (1.0 - x / 300.0) * w.places as f32
    }

    /// Each notch takes the span a step of 1.35 in or out, and the reading
    /// under the pointer stays there, to within the reading the end and
    /// the span are rounded to.
    #[test]
    fn a_notch_zooms_round_the_reading_under_the_pointer() {
        let mut z = zoom();
        let mut w = z.rest();
        assert_eq!((w.places, w.end), (60, End::Behind(0)));
        for (notches, x, places) in [(-2.0, 60.0, 33), (1.0, 240.0, 44), (-1.0, 150.0, 33)] {
            let before = under(&w, x);
            z.wheel(notches, x);
            w = z.rest();
            assert_eq!(w.places, places);
            let after = under(&w, x);
            assert!(
                (after - before).abs() <= 1.0,
                "{notches} at {x}: {before} {after}"
            );
        }
    }

    /// Zoomed in round the newest reading, it still follows it.
    #[test]
    fn zooming_into_the_past_stops_following_now() {
        let mut z = zoom();
        z.wheel(-1.0, 300.0);
        assert!(z.following());
        let w = z.rest();
        assert_eq!(w.end, End::Behind(0));
        assert!(w.view.live && w.view.moved);
        z.wheel(-1.0, 150.0);
        assert!(!z.following());
        let w = z.rest();
        assert!(matches!(w.end, End::At(_)) && !w.view.live, "{w:?}");
    }

    #[test]
    fn an_end_that_reaches_the_newest_reading_follows_now_again() {
        let mut z = zoom();
        z.wheel(-1.0, 150.0);
        z.rest();
        assert!(!z.following());
        z.wheel(1.0, 150.0);
        assert!(z.following());
        let w = z.rest();
        assert_eq!((w.places, w.end), (60, End::Behind(0)));
        assert!(w.view.live && !w.view.moved, "as the panel opened");
        // As far out as it goes, from anywhere.
        z.wheel(-3.0, 30.0);
        z.rest();
        assert!(!z.following());
        z.wheel(20.0, 30.0);
        assert!(z.following());
    }

    /// At a reading a second and at two, and never wider than what is
    /// kept, however many notches.
    #[test]
    fn the_span_stays_between_thirty_seconds_and_everything_kept() {
        let mut z = zoom();
        z.wheel(-20.0, 300.0);
        assert_eq!(z.rest().places, 30);
        z.wheel(40.0, 300.0);
        let w = z.rest();
        assert_eq!(w.places, 7200);
        let [oldest, newest] = w.view.within;
        assert!(oldest.abs() < 1e-5 && newest == 1.0, "{w:?}");
        let mut z = Zoom::new("gpu", 120, 0.5, 7200);
        z.drawn(TAKEN, [0.0, 300.0]);
        z.wheel(-20.0, 300.0);
        assert_eq!(z.rest().places, 60, "30 s at two readings a second");
        // A graph that opens at fewer than 30 s zooms in no further.
        let mut z = Zoom::new("net", 20, 1.0, 3600);
        z.drawn(TAKEN, [0.0, 300.0]);
        z.wheel(-1.0, 300.0);
        assert_eq!(z.rest().places, 20);
    }

    #[test]
    fn live_goes_back_to_now_at_the_same_span() {
        let mut z = zoom();
        z.wheel(-1.0, 150.0);
        let past = z.rest();
        assert!(!past.view.live);
        z.live();
        assert!(z.following() && z.moving());
        let w = z.rest();
        assert_eq!((w.places, w.end), (past.places, End::Behind(0)));
        assert!(
            w.view.live && w.view.moved,
            "at another span than it opened"
        );
    }

    /// Its window ends at the same reading, its columns stand, and the
    /// strip moves along what is kept toward its oldest.
    #[test]
    fn a_window_in_the_past_keeps_its_moments_as_readings_come() {
        let mut z = zoom();
        z.wheel(-1.0, 150.0);
        let w = z.rest();
        let End::At(end) = w.end else {
            panic!("{w:?}");
        };
        z.drawn(TAKEN + 100, [0.0, 300.0]);
        let later = z.window(Instant::now());
        assert_eq!((later.places, later.end), (w.places, End::At(end)));
        assert!(!z.moving());
        let moved = |a: [f32; 2], b: [f32; 2]| (0..2).map(|k| a[k] - b[k]).collect::<Vec<_>>();
        for d in moved(w.view.within, later.view.within) {
            assert!((d - 100.0 / 7200.0).abs() < 1e-4, "{w:?} {later:?}");
        }
        // A notch there keeps the reading under the pointer as it was.
        let before = end as f32 - 0.5 * w.places as f32;
        z.wheel(-1.0, 150.0);
        let w = z.rest();
        let after = w.end.of(TAKEN + 100) as f32 - 0.5 * w.places as f32;
        assert!((after - before).abs() <= 1.0, "{before} {after}");
    }
}
