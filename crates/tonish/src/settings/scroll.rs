//! How far what the window shows is scrolled: an area's page, each of
//! which keeps its own while another shows, what the search found, the
//! widgets' index, and the areas in a window too short for them all. A
//! wheel's notch and a tab's click ease there; a touchpad follows the
//! fingers.
//!
//! An area's page scrolls until its last part's heading is under the
//! strip, however short that part is, by empty room after it. Down the
//! column's end a gauge has a stretch for each part, as long as the part's
//! share of the page, and what of the page is in sight is coloured on it,
//! as a scrollbar's thumb is on its track.
//!
//! The strip of tabs over the page marks the part at its top, or the part
//! a tab's click picked, and where it is wider than its room, slides to
//! keep that mark in the room's middle, but never past either end, so that
//! any number of tabs fits.

use std::time::Instant;

use engine::Scroll as Wheel;
use renderer::Point;

use super::layout::{contains, local};
use super::{Changes, Settings};

/// How far a wheel's notch scrolls: a row and a half.
pub(super) const NOTCH: f32 = 56.0;
/// How quickly the scroll reaches where it goes: the seconds in which it
/// covers all but a third of the way left.
const EASE: f32 = 0.05;

/// How far what shows is scrolled, from its top, and where it eases to
/// after a wheel's notch or a tab's click.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Scroll {
    pub(super) at: f32,
    pub(super) to: f32,
    /// A tab's click sent it to its part, whose tab stays marked until a
    /// hand scrolls the page, though another part shows at the top while
    /// the page is on its way there.
    pub(super) picked: bool,
}

/// From `at`, `dt` seconds on toward `to`, slowing as it nears it, and
/// there once it is within half a pixel: the ease of a wheel's notch, of
/// the marker of where a widget dragged would go, and of the find bar.
pub(super) fn ease(at: f32, to: f32, dt: f32) -> f32 {
    let left = to - at;
    if left.abs() < 0.5 {
        to
    } else {
        to - left * (-dt / EASE).exp()
    }
}

impl Scroll {
    /// `dt` seconds on toward where it goes, slowing as it nears it.
    pub(super) fn step(&mut self, dt: f32) {
        self.at = ease(self.at, self.to, dt);
    }

    pub(super) fn moving(&self) -> bool {
        self.at != self.to
    }

    /// At `at`, without easing there.
    pub(super) fn jump(&mut self, at: f32) {
        self.at = at;
        self.to = at;
    }

    /// Stays within how far what is laid out as `run` scrolls, which
    /// shrinks as the window grows or a row goes.
    pub(super) fn settle(&mut self, run: &Run) {
        let most = run.most();
        self.at = self.at.clamp(0.0, most);
        self.to = self.to.clamp(0.0, most);
    }
}

/// What shows as laid out: how high it is, and the height of the room it
/// shows in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub(super) height: f32,
    pub(super) view: f32,
}

impl Run {
    /// How far it scrolls.
    pub(super) fn most(&self) -> f32 {
        (self.height - self.view).max(0.0)
    }
}

/// A scrollbar's thumb, as where it starts and ends along its `track`, for
/// what is `length` long, shown `view` of it at a time, scrolled `at` of the
/// `most` it scrolls; none for what doesn't scroll.
pub(super) fn thumb(
    track: (f32, f32),
    view: f32,
    length: f32,
    at: f32,
    most: f32,
) -> Option<(f32, f32)> {
    if most <= 0.0 || length <= 0.0 {
        return None;
    }
    let (a, b) = track;
    let room = b - a;
    let long = (room * view / length).clamp(room.min(24.0), room);
    let start = a + (room - long) * (at / most).clamp(0.0, 1.0);
    Some((start, start + long))
}

/// Where to scroll for the thumb, `long`, to have its middle at `y` along
/// its `track`.
pub(super) fn dragged(track: (f32, f32), long: f32, y: f32, most: f32) -> f32 {
    let (a, b) = track;
    let room = (b - a - long).max(1.0);
    ((y - long / 2.0 - a) / room).clamp(0.0, 1.0) * most
}

/// The room between two stretches of the gauge, and how long a stretch is
/// at the least, for the shortest part's to be seen and pressed.
pub(super) const STRETCH_GAP: f32 = 4.0;
const STRETCH_LEAST: f32 = 8.0;
/// How far the pointer moves from where it pressed the gauge before the
/// press is a drag: a hand is not that still, and its press glides to a
/// part's start, which a drag would take the page from at once.
const DRAG_SLACK: f32 = 3.0;

/// The gauge's stretches along its `track`, as where each starts and ends,
/// for parts that take `extents` of the page: each as long as its part's
/// share, but for a least length each has first, with a gap between two.
/// None on a track too short for the gaps.
pub(super) fn stretches(track: (f32, f32), extents: &[f32]) -> Vec<(f32, f32)> {
    let n = extents.len() as f32;
    let free = track.1 - track.0 - STRETCH_GAP * (n - 1.0);
    let whole: f32 = extents.iter().sum();
    if free <= 0.0 || whole <= 0.0 {
        return Vec::new();
    }
    let least = STRETCH_LEAST.min(free / n);
    let spare = free - least * n;
    let mut y = track.0;
    (extents.iter())
        .map(|extent| {
            let span = (y, y + least + spare * extent / whole);
            y = span.1 + STRETCH_GAP;
            span
        })
        .collect()
}

/// The piece of a part's stretch that is coloured, as where it starts and
/// ends along the gauge, with `view` of the page in sight: the stretch,
/// `span`, stands for the part's own `page`, from its heading to its end.
/// None for a part out of sight.
pub(super) fn in_sight(view: (f32, f32), page: (f32, f32), span: (f32, f32)) -> Option<(f32, f32)> {
    let (from, to) = page;
    let (a, b) = (view.0.max(from), view.1.min(to));
    if to <= from || b <= a {
        return None;
    }
    let along = |at: f32| span.0 + (span.1 - span.0) * (at - from) / (to - from);
    Some((along(a), along(b)))
}

/// How far the view is through a part, from 0 to 1, with the page scrolled
/// `at`: from `from`, where the part's heading is at the top, to `to`,
/// where the part's end comes in sight. A part whose end is in sight with
/// its heading at the top is through as it starts.
pub(super) fn through(at: f32, (from, to): (f32, f32)) -> f32 {
    if to <= from {
        return if at >= from { 1.0 } else { 0.0 };
    }
    ((at - from) / (to - from)).clamp(0.0, 1.0)
}

/// How long the tag by the gauge stays once the page has come to rest, in
/// a window without the room for the parts' names, and the last of that
/// in which it fades.
pub(super) const TAG_STAYS: f32 = 0.9;
pub(super) const TAG_FADE: f32 = 0.25;

impl Settings {
    /// What shows eases to where a wheel or a tab sent it, the marker of
    /// where a widget dragged would go eases to its gap, the find bar
    /// comes down or goes up, or the gauge's tag has yet to go.
    pub fn moving(&self) -> bool {
        self.scrolled().moving()
            || self.gliding()
            || self.find_drop != self.find_to()
            || self.tag_left > 0.0
    }

    /// Whether the page itself is on its way somewhere, apart from the
    /// gauge's tag, which outlasts it.
    #[cfg(test)]
    pub(crate) fn easing(&self) -> bool {
        self.scrolled().moving()
    }

    /// The wheel turned, or fingers moved on a touchpad, with the pointer at
    /// `at` on the window `card`: the list of fonts scrolls while it is open,
    /// the areas under the pointer where the window is too short for them,
    /// and else what shows, but not under the looks' picker or a slider
    /// held. Returns whether that needs a frame.
    pub fn scroll(
        &mut self,
        at: (f32, f32),
        card: [Point; 2],
        by: Wheel,
        changes: &Changes,
    ) -> bool {
        let (here, size) = local(at, card);
        let moved = if let Some((i, most)) = self.memory_list_at(here, size).filter(|_| self.live())
        {
            // An opened memory part's list, under the pointer, rather than
            // the part around it.
            let before = self.mem_scroll[i];
            let dy = match by {
                Wheel::Steps(n) => n * 17.0 * self.m.small() / 10.5,
                Wheel::Pixels(dy) => dy,
            };
            self.mem_scroll[i] = (before + dy).clamp(0.0, most);
            self.mem_scroll[i] != before
        } else if let Some(top) = self.font_list {
            let now = self.list(size).scrolled(top, by);
            self.font_list = Some(now);
            now != top
        } else if self.sheet_open() || self.held.is_some() {
            return false;
        } else if self.sidebar(size) && contains(self.side_rect(size), here) {
            let before = self.side_scroll;
            let dy = match by {
                Wheel::Steps(n) => n * NOTCH,
                Wheel::Pixels(dy) => dy,
            };
            self.side_scroll = (before + dy).clamp(0.0, self.areas_most(size));
            self.side_scroll != before
        } else {
            let laid = self.lay(size);
            let most = laid.run.most();
            let s = self.scrolled();
            let mut now = s;
            match by {
                Wheel::Steps(n) => now.to = (s.to + n * NOTCH).clamp(0.0, most),
                Wheel::Pixels(dy) => now.jump((s.at + dy).clamp(0.0, most)),
            }
            now.settle(&laid.run);
            let moved = (now.at, now.to) != (s.at, s.to);
            if now.moving() && !s.moving() {
                self.stepped = Some(Instant::now());
            }
            if moved {
                now.picked = false;
            }
            *self.scrolled_mut() = now;
            if moved {
                self.follow(&laid);
                if self.tags(&laid, size) {
                    self.tag_left = TAG_STAYS;
                }
            }
            moved
        };
        // What is under the pointer moved under it.
        if moved {
            self.hover(Some(at), card, changes);
        }
        moved
    }

    /// The scrollbar's thumb held at `y` in a window `size` large: what
    /// shows follows it. Returns whether it moved.
    pub(super) fn drag_rows(&mut self, y: f32, size: (f32, f32)) -> bool {
        let Some((a, b)) = self.rows_thumb(size) else {
            return false;
        };
        let laid = self.lay(size);
        let [v0, v1] = self.view(size);
        let s = self.scrolled_mut();
        let at = dragged((v0.y, v1.y), b - a, y, laid.run.most());
        let moved = (s.at, s.to) != (at, at);
        s.jump(at);
        if moved {
            s.picked = false;
            self.follow(&laid);
        }
        moved
    }

    /// The gauge held at `y` in a window `size` large: the page goes to
    /// where the coloured part starts at `y`, as a press on a stretch
    /// brings its part's heading to the top, once the pointer has left
    /// where it pressed. Returns whether it moved.
    pub(super) fn drag_gauge(&mut self, y: f32, size: (f32, f32)) -> bool {
        if let Some(from) = self.gauge_from {
            if (y - from).abs() < DRAG_SLACK {
                return false;
            }
            self.gauge_from = None;
        }
        let gauge = self.gauge(size);
        // Between two stretches, the end of the one before.
        let Some(s) = (gauge.iter().rfind(|s| s.span.0 <= y)).or(gauge.first()) else {
            return false;
        };
        let (a, b) = s.span;
        let (from, to) = s.page;
        let laid = self.lay(size);
        let at = from + (to - from) * ((y - a) / (b - a).max(1.0)).clamp(0.0, 1.0);
        let at = at.min(laid.run.most());
        let s = self.scrolled_mut();
        let moved = (s.at, s.to) != (at, at);
        s.jump(at);
        if moved {
            s.picked = false;
            self.follow(&laid);
        }
        moved
    }

    /// The page eases to `start`, a tab's part's, as after a wheel's notch,
    /// so that the way it goes shows, and that tab stays marked until a
    /// hand scrolls the page.
    pub(super) fn pick(&mut self, start: f32) {
        let s = self.scrolled_mut();
        let was = s.moving();
        s.to = start;
        s.picked = true;
        if s.moving() && !was {
            self.stepped = Some(Instant::now());
        }
    }

    /// One frame on at `now`, in a window `size` large: the scroll eases
    /// on, within how far what shows scrolls, the marker toward its gap,
    /// and the find bar toward its place, and the gauge's tag nears its
    /// end once the page rests.
    pub(super) fn advance(&mut self, now: Instant, size: (f32, f32)) {
        let laid = self.lay(size);
        let tags = self.tags(&laid, size);
        let part = self.part_index();
        let since = self.stepped.unwrap_or(now);
        // A long wait, as for a frame the compositor held back, ends the
        // way rather than leaping most of it in one step.
        let dt = now.saturating_duration_since(since).as_secs_f32().min(0.1);
        let s = self.scrolled_mut();
        let eased = s.moving();
        if eased {
            s.step(dt);
        }
        s.settle(&laid.run);
        if s.picked {
            // A part picked stays at its heading while the rows above it
            // settle: they are reckoned before they are measured in the
            // font, as they are in an area opened from the bar's editor,
            // and a row that stops applying moves every part under it.
            let start = laid.start(part);
            if s.moving() {
                s.to = start;
            } else {
                s.jump(start);
            }
        } else if eased {
            self.follow(&laid);
        }
        self.tag_left = if tags && self.scrolled().moving() {
            TAG_STAYS
        } else {
            (self.tag_left - dt).max(0.0)
        };
        self.glide(dt);
        let to = self.find_to();
        if self.find_drop != to {
            let dt = if self.find_going { dt } else { 0.0 };
            self.find_drop = ease(self.find_drop, to, dt);
        }
        self.find_going = self.find_drop != to;
        self.stepped = Some(now);
        self.side_scroll = self.side_scroll.clamp(0.0, self.areas_most(size));
    }
}

/// The mark under the tab of part `part`, as its start and end from the
/// strip's start. Each tab is its `spans` entry, its start and end.
pub(super) fn mark(spans: &[(f32, f32)], part: usize) -> (f32, f32) {
    let last = spans.len().saturating_sub(1);
    spans.get(part.min(last)).copied().unwrap_or((0.0, 0.0))
}

/// How far a strip of tabs wider than its `room` is moved toward its
/// start, for the mark to stay in the room's middle, but no further than
/// either end of the strip allows.
pub(super) fn slide(spans: &[(f32, f32)], part: usize, room: f32) -> f32 {
    let total = spans.last().map_or(0.0, |s| s.1);
    if total <= room {
        return 0.0;
    }
    let (a, b) = mark(spans, part);
    ((a + b) / 2.0 - room / 2.0).clamp(0.0, total - room)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_shows_scrolls_as_far_as_it_is_higher_than_its_room() {
        let run = Run {
            height: 800.0,
            view: 200.0,
        };
        assert_eq!(run.most(), 600.0);
        let fits = Run {
            height: 150.0,
            view: 200.0,
        };
        assert_eq!(fits.most(), 0.0);
    }

    #[test]
    fn a_scroll_stays_within_what_is_left_as_the_window_grows() {
        let mut s = Scroll::default();
        s.jump(500.0);
        s.to = 600.0;
        // The window grew, or a row went: less is left to scroll.
        let run = Run {
            height: 800.0,
            view: 450.0,
        };
        s.settle(&run);
        assert_eq!((s.at, s.to), (350.0, 350.0));
        assert!(!s.moving());
    }

    #[test]
    fn the_mark_is_under_the_tab_of_the_part_marked() {
        let spans = [(0.0, 40.0), (44.0, 64.0)];
        assert_eq!(mark(&spans, 0), (0.0, 40.0));
        assert_eq!(mark(&spans, 1), (44.0, 64.0));
        assert_eq!(mark(&spans, 7), (44.0, 64.0));
        assert_eq!(mark(&[], 0), (0.0, 0.0));
    }

    #[test]
    fn a_strip_too_wide_for_its_room_slides_to_keep_the_mark_in_its_middle() {
        let spans: Vec<_> = (0..12)
            .map(|i| (i as f32 * 60.0, i as f32 * 60.0 + 56.0))
            .collect();
        let room = 200.0;
        assert_eq!(slide(&spans, 0, room), 0.0);
        // Tab 5, from 300 to 356, in the middle of the room.
        assert_eq!(slide(&spans, 5, room), 328.0 - 100.0);
        // The last tab ends the strip at the room's end.
        assert_eq!(slide(&spans, 11, room), 716.0 - room);
        // A strip that fits stays.
        assert_eq!(slide(&spans[..3], 2, room), 0.0);
    }

    #[test]
    fn a_scrollbar_s_thumb_is_the_share_shown_at_the_share_scrolled() {
        assert_eq!(
            thumb((100.0, 300.0), 200.0, 800.0, 0.0, 600.0),
            Some((100.0, 150.0))
        );
        assert_eq!(
            thumb((100.0, 300.0), 200.0, 800.0, 600.0, 600.0),
            Some((250.0, 300.0))
        );
        // Never shorter than a hand can take, and none where nothing scrolls.
        assert_eq!(
            thumb((0.0, 200.0), 200.0, 100_000.0, 0.0, 99_800.0),
            Some((0.0, 24.0))
        );
        assert_eq!(thumb((0.0, 200.0), 200.0, 150.0, 0.0, 0.0), None);
        // Dragged to its middle at the track's middle, it is halfway.
        assert_eq!(dragged((100.0, 300.0), 50.0, 200.0, 600.0), 300.0);
        assert_eq!(dragged((100.0, 300.0), 50.0, 0.0, 600.0), 0.0);
    }

    #[test]
    fn a_scroll_eases_to_where_it_goes_and_stops_there() {
        let mut s = Scroll {
            at: 0.0,
            to: 300.0,
            picked: false,
        };
        s.step(EASE);
        assert!((s.at - 300.0 * (1.0 - (-1.0f32).exp())).abs() < 1e-3);
        for _ in 0..40 {
            s.step(1.0 / 60.0);
        }
        assert_eq!(s.at, 300.0);
        assert!(!s.moving());
    }

    /// Two parts, of a quarter and three quarters of the page, on a track
    /// of 100: a gap of 4 between them, each 8 long before the rest is
    /// shared out, and the last ends where the track does.
    #[test]
    fn the_gauge_s_stretches_share_the_track_as_their_parts_the_page() {
        let spans = stretches((0.0, 100.0), &[10.0, 30.0]);
        assert_eq!(spans, [(0.0, 28.0), (32.0, 100.0)]);
        let (a, b) = (spans[0].1 - spans[0].0, spans[1].1 - spans[1].0);
        assert_eq!((a - STRETCH_LEAST) * 3.0, b - STRETCH_LEAST);
        // Along a track that starts down the window.
        let down = stretches((50.0, 150.0), &[10.0, 30.0]);
        assert_eq!(down, [(50.0, 78.0), (82.0, 150.0)]);
        assert_eq!(stretches((0.0, 100.0), &[]), []);
        assert_eq!(stretches((0.0, 100.0), &[0.0, 0.0]), []);
    }

    #[test]
    fn a_short_part_s_stretch_is_never_under_the_least() {
        let spans = stretches((0.0, 200.0), &[1.0, 1000.0, 0.0]);
        for (a, b) in &spans {
            assert!(b - a >= STRETCH_LEAST, "{a} to {b}");
        }
        assert_eq!(spans[2].1 - spans[2].0, STRETCH_LEAST);
        assert!((spans[2].1 - 200.0).abs() < 0.01, "to the track's end");
        // On a track too short for that, each as long as the track has,
        // and none on one too short for the gaps.
        let short = stretches((0.0, 16.0), &[1.0, 1.0, 1.0]);
        assert_eq!(short.len(), 3);
        assert!(short.iter().all(|(a, b)| b - a < STRETCH_LEAST && b > a));
        assert_eq!(stretches((0.0, 8.0), &[1.0, 1.0, 1.0]), []);
    }

    /// A part of 200 on a stretch from 10 to 110, half as long.
    #[test]
    fn what_is_in_sight_is_coloured_from_the_view_s_start_to_its_end() {
        let (page, span) = ((0.0, 200.0), (10.0, 110.0));
        assert_eq!(in_sight((0.0, 100.0), page, span), Some((10.0, 60.0)));
        assert_eq!(in_sight((50.0, 150.0), page, span), Some((35.0, 85.0)));
        // A view that runs on into the next part ends at the stretch's
        // end, and one that started in the part before, at its start.
        assert_eq!(in_sight((150.0, 400.0), page, span), Some((85.0, 110.0)));
        let later = (300.0, 500.0);
        assert_eq!(in_sight((250.0, 350.0), later, span), Some((10.0, 35.0)));
    }

    #[test]
    fn a_part_out_of_sight_has_nothing_coloured() {
        let (page, span) = ((100.0, 200.0), (10.0, 110.0));
        assert_eq!(in_sight((0.0, 100.0), page, span), None);
        assert_eq!(in_sight((200.0, 300.0), page, span), None);
        // Nor has a part none of whose rows shows, which takes none of
        // the page.
        assert_eq!(in_sight((0.0, 300.0), (100.0, 100.0), span), None);
    }

    /// From its heading at the top to where its end comes in sight.
    #[test]
    fn a_part_is_through_once_its_end_is_in_sight() {
        let part = (100.0, 300.0);
        assert_eq!(through(0.0, part), 0.0);
        assert_eq!(through(100.0, part), 0.0);
        assert_eq!(through(150.0, part), 0.25);
        assert_eq!(through(300.0, part), 1.0);
        assert_eq!(through(900.0, part), 1.0);
    }

    /// Its end in sight with its heading at the top, or before.
    #[test]
    fn a_part_that_fits_the_room_is_through_at_its_heading() {
        for fits in [(100.0, 100.0), (100.0, 40.0)] {
            assert_eq!(through(100.0, fits), 1.0);
            assert_eq!(through(99.0, fits), 0.0);
            assert_eq!(through(500.0, fits), 1.0);
        }
    }
}
