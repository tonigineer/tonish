//! How far what the window shows is scrolled: an area's page, each of
//! which keeps its own while another shows, what the search found, and the
//! areas in a window too short for them all. A wheel's notch and a tab's
//! click ease there; a touchpad follows the fingers.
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
    /// hand scrolls the page, though another part shows at the top: as a
    /// short last part does, whose heading the page never brings up to the
    /// strip.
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

impl Settings {
    /// What shows eases to where a wheel or a tab sent it, the marker of
    /// where a widget dragged would go eases to its gap, or the find bar
    /// comes down or goes up.
    pub fn moving(&self) -> bool {
        self.scrolled().moving() || self.gliding() || self.find_drop != self.find_to()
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
    /// and the find bar toward its place.
    pub(super) fn advance(&mut self, now: Instant, size: (f32, f32)) {
        let laid = self.lay(size);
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
}
