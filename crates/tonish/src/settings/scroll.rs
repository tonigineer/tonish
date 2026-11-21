//! A page's sections, one for each of its tabs, folded until unfolded,
//! scroll as one, and the strip of tabs above them follows: the section read
//! now is the one at the top of the room they show in, and its tab is
//! marked. A press on a tab unfolds its section and scrolls it to the top,
//! with room added below the page's end where the page ends too soon for
//! that, which it gives back as it scrolls up again.
//!
//! Everything follows from how far the page is scrolled, one number, so the
//! strip, its marker and the rows can never disagree. A strip wider than
//! its room slides with the marker, keeping it in the middle, but never
//! past either end, so that any number of tabs fits.

use std::time::Instant;

use engine::Scroll as Wheel;
use renderer::Point;

use super::layout::local;
use super::{Changes, Settings};
use crate::motion::smoothstep;

/// How far a wheel's notch scrolls: a row and a half.
pub(super) const NOTCH: f32 = 56.0;
/// How quickly the scroll reaches where it goes: the seconds in which it
/// covers all but a third of the way left.
const EASE: f32 = 0.05;
/// Over how much of a section's end its tab's mark moves on to the next.
const BLEND: f32 = 40.0;

/// How far one page is scrolled, from the top of its sections, where it
/// eases to after a wheel's notch or a press on a tab, and the room below
/// the page's end that a press on a tab added.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Scroll {
    pub(super) at: f32,
    pub(super) to: f32,
    pub(super) slack: f32,
}

impl Scroll {
    /// `dt` seconds on toward where it goes, slowing as it nears it.
    pub(super) fn step(&mut self, dt: f32) {
        let left = self.to - self.at;
        if left.abs() < 0.5 {
            self.at = self.to;
        } else {
            self.at = self.to - left * (-dt / EASE).exp();
        }
    }

    pub(super) fn moving(&self) -> bool {
        self.at != self.to
    }

    /// At `at`, without easing there.
    pub(super) fn jump(&mut self, at: f32) {
        self.at = at;
        self.to = at;
    }

    /// How far the page laid out as `run` scrolls: past its end by the
    /// room a press on a tab added.
    pub(super) fn most(&self, run: &Run) -> f32 {
        run.most() + self.slack
    }

    /// Where to scroll for section `i` of `run` to be at the top, with the
    /// room below the page's end that takes.
    pub(super) fn bring(&mut self, run: &Run, i: usize) -> f32 {
        let to = run.target(i);
        self.slack = (to - run.most()).max(0.0);
        to
    }

    /// Gives back the room below the page's end it no longer needs, and
    /// stays within what is left.
    pub(super) fn settle(&mut self, run: &Run) {
        let reach = self.at.max(self.to);
        self.slack = self.slack.min((reach - run.most()).max(0.0));
        let most = self.most(run);
        self.at = self.at.clamp(0.0, most);
        self.to = self.to.clamp(0.0, most);
    }
}

/// A page's sections as laid out: where each starts down the page, how
/// high they are together, and the height of the room they show in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    pub(super) starts: Vec<f32>,
    pub(super) height: f32,
    pub(super) view: f32,
}

impl Run {
    /// How far the page scrolls.
    pub(super) fn most(&self) -> f32 {
        (self.height - self.view).max(0.0)
    }

    /// The section read when scrolled `at`, with how far its mark has moved
    /// on to the next as a fraction: 1.5 is halfway from the second to the
    /// third.
    pub(super) fn reading(&self, at: f32) -> f32 {
        // Half a pixel's grace, for a scroll to a section that ends a
        // rounding short of it.
        let p = at + 0.5;
        let i = self.starts.iter().rposition(|&s| s <= p).unwrap_or(0);
        let Some(&next) = self.starts.get(i + 1) else {
            return i as f32;
        };
        let blend = BLEND.min((next - self.starts[i]) / 2.0);
        i as f32 + smoothstep(next - blend, next, p)
    }

    /// The section read when scrolled `at`.
    pub(super) fn section(&self, at: f32) -> usize {
        self.reading(at).round() as usize
    }

    /// Where to scroll for section `i` to be at the top, which past the end
    /// of the page needs room below it, which the panel adds.
    pub(super) fn target(&self, i: usize) -> f32 {
        self.starts.get(i).copied().unwrap_or(0.0)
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
    /// The page eases to where a wheel or a tab sent it.
    pub fn moving(&self) -> bool {
        self.scroll[self.page].moving()
    }

    /// The wheel turned, or fingers moved on a touchpad, with the pointer at
    /// `at` on the card `card`: the list of fonts scrolls while it is open,
    /// and else the page, but not under the looks' picker or a slider held.
    /// Returns whether that needs a frame.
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
            // the page around it.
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
        } else if self.picking.is_some()
            || self.schemes
            || self.painting.is_some()
            || self.held.is_some()
        {
            return false;
        } else {
            let run = self.lay(size).run;
            self.keep = None;
            let s = &mut self.scroll[self.page];
            let before = *s;
            let most = s.most(&run);
            match by {
                Wheel::Steps(n) => {
                    if !s.moving() {
                        self.stepped = Some(Instant::now());
                    }
                    s.to = (s.to + n * NOTCH).clamp(0.0, most);
                }
                Wheel::Pixels(dy) => s.jump((s.at + dy).clamp(0.0, most)),
            }
            s.settle(&run);
            *s != before
        };
        // What is under the pointer moved under it.
        if moved {
            self.hover(Some(at), card, changes);
        }
        moved
    }

    /// A press on tab `tab`: its section unfolds and eases to the top.
    /// Returns whether that changes anything, which it doesn't for the
    /// section at the top already.
    pub(super) fn show_section(&mut self, tab: usize, size: (f32, f32)) -> bool {
        let unfolded = !self.unfolded(tab);
        if unfolded {
            self.flip(tab);
        }
        self.keep = None;
        let run = self.lay(size).run;
        let s = &mut self.scroll[self.page];
        let to = s.bring(&run, tab);
        if !unfolded && s.to == to {
            return false;
        }
        if !s.moving() {
            self.stepped = Some(Instant::now());
        }
        s.to = to;
        self.refocus(tab);
        true
    }

    /// A press on section `tab`'s heading: it folds, or unfolds. The section
    /// read stays where it is, though one above it changes height, and a
    /// section folded as it is read keeps its heading at the top.
    pub(super) fn fold(&mut self, tab: usize, size: (f32, f32)) {
        let before = self.lay(size).run;
        let at = self.scroll[self.page].at;
        let read = before.reading(at).floor() as usize;
        let into = at - before.starts.get(read).copied().unwrap_or(0.0);
        let page = self.page;
        self.flip(tab);
        let unfolded = self.unfolded(tab);
        if unfolded {
            self.refocus(tab);
        }
        let after = self.lay(size).run;
        let s = &mut self.scroll[page];
        let start = after.starts.get(read).copied().unwrap_or(0.0);
        if tab < read {
            s.jump(start + into);
        } else if tab == read && !unfolded {
            s.jump(start);
        }
        s.slack = s.slack.max(s.at - after.most());
        s.settle(&after);
    }

    /// Folds section `tab` of the page, or unfolds it.
    pub(super) fn flip(&mut self, tab: usize) {
        if !self.open.remove(&(self.page, tab)) {
            self.open.insert((self.page, tab));
        }
    }

    /// The page's scrollbar's thumb held at `y` on a card `size` large: the
    /// page follows it. Returns whether it moved.
    pub(super) fn drag_rows(&mut self, y: f32, size: (f32, f32)) -> bool {
        let Some((a, b)) = self.rows_thumb(size) else {
            return false;
        };
        let run = self.lay(size).run;
        let [v0, v1] = self.view(size);
        self.keep = None;
        let s = &mut self.scroll[self.page];
        let at = dragged((v0.y, v1.y), b - a, y, s.most(&run));
        let moved = s.at != at;
        s.jump(at);
        moved
    }

    /// One frame on at `now`, on a card `size` large: the scroll eases on,
    /// or stays at the section it keeps, and within how far the page
    /// scrolls, which shrinks as the card does.
    pub(super) fn advance(&mut self, now: Instant, size: (f32, f32)) {
        if let Some(tab) = self.keep {
            let run = self.lay(size).run;
            let s = &mut self.scroll[self.page];
            let at = s.bring(&run, tab);
            s.jump(at);
        }
        let run = self.lay(size).run;
        let s = &mut self.scroll[self.page];
        if s.moving() {
            let since = self.stepped.unwrap_or(now);
            // A long wait, as for a frame the compositor held back, ends the
            // way rather than leaping most of it in one step.
            s.step(now.saturating_duration_since(since).as_secs_f32().min(0.1));
        }
        s.settle(&run);
        self.stepped = Some(now);
    }
}

/// The mark under the tab read at `reading`, as its start and end from the
/// strip's start, between two tabs while it moves from one to the next.
/// Each tab is its `spans` entry, its start and end.
pub(super) fn mark(spans: &[(f32, f32)], reading: f32) -> (f32, f32) {
    let Some(last) = spans.len().checked_sub(1) else {
        return (0.0, 0.0);
    };
    let i = (reading.max(0.0).floor() as usize).min(last);
    let t = (reading - i as f32).clamp(0.0, 1.0);
    let (a0, b0) = spans[i];
    let (a1, b1) = spans.get(i + 1).copied().unwrap_or(spans[i]);
    (a0 + (a1 - a0) * t, b0 + (b1 - b0) * t)
}

/// How far a strip of tabs wider than its `room` is moved toward its
/// start, for the mark to stay in the room's middle, but no further than
/// either end of the strip allows.
pub(super) fn slide(spans: &[(f32, f32)], reading: f32, room: f32) -> f32 {
    let total = spans.last().map_or(0.0, |s| s.1);
    if total <= room {
        return 0.0;
    }
    let (a, b) = mark(spans, reading);
    ((a + b) / 2.0 - room / 2.0).clamp(0.0, total - room)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sections 300, 300, 120 and 80 high, shown 200 at a time.
    fn run() -> Run {
        Run {
            starts: vec![0.0, 300.0, 600.0, 720.0],
            height: 800.0,
            view: 200.0,
        }
    }

    #[test]
    fn the_section_read_is_the_one_at_the_top() {
        let r = run();
        assert_eq!(r.most(), 600.0);
        assert_eq!(r.section(0.0), 0);
        assert_eq!(r.section(299.0), 1, "its mark has all but moved on");
        assert_eq!(r.section(300.0), 1);
        assert_eq!(r.section(600.0), 2);
        let order: Vec<_> = (0..=800)
            .step_by(10)
            .map(|at| r.section(at as f32))
            .collect();
        assert!(order.is_sorted(), "{order:?}");
    }

    #[test]
    fn a_press_on_a_tab_brings_its_section_to_the_top_with_room_below_where_needed() {
        let r = run();
        for i in 0..4 {
            let mut s = Scroll::default();
            let at = s.bring(&r, i);
            s.jump(at);
            s.settle(&r);
            assert_eq!(s.at, r.starts[i], "section {i}");
            assert_eq!(r.reading(s.at), i as f32, "the mark is under tab {i}");
            // Past the page's end by what that takes, and no more.
            assert_eq!(s.slack, (r.starts[i] - r.most()).max(0.0));
            assert_eq!(s.most(&r), r.most().max(r.starts[i]));
        }
    }

    #[test]
    fn the_room_below_the_end_goes_as_the_page_scrolls_up_again() {
        let r = run();
        let mut s = Scroll::default();
        let at = s.bring(&r, 3);
        s.jump(at);
        assert_eq!(s.slack, 120.0);
        s.jump(680.0);
        s.settle(&r);
        assert_eq!(s.slack, 80.0);
        // Scrolled back down, it does not come back.
        s.jump(720.0);
        s.settle(&r);
        assert_eq!((s.at, s.slack), (680.0, 80.0));
        s.jump(100.0);
        s.settle(&r);
        assert_eq!(s.slack, 0.0);
    }

    #[test]
    fn a_page_that_does_not_scroll_reads_its_first_section_until_a_tab_is_pressed() {
        let r = Run {
            starts: vec![0.0, 50.0],
            height: 100.0,
            view: 200.0,
        };
        assert_eq!((r.most(), r.section(0.0)), (0.0, 0));
        let mut s = Scroll::default();
        let at = s.bring(&r, 1);
        assert_eq!((at, s.slack), (50.0, 50.0));
    }

    #[test]
    fn the_mark_moves_on_to_the_next_tab_over_the_end_of_a_section() {
        let r = run();
        assert_eq!(r.reading(200.0), 0.0);
        let half = r.reading(279.5);
        assert!((half - 0.5).abs() < 1e-3, "{half}");
        let spans = [(0.0, 40.0), (44.0, 64.0)];
        assert_eq!(mark(&spans, 0.5), (22.0, 52.0));
        assert_eq!(mark(&spans, 1.0), (44.0, 64.0));
        assert_eq!(mark(&spans, 7.0), (44.0, 64.0));
    }

    #[test]
    fn a_strip_too_wide_for_its_room_slides_to_keep_the_mark_in_its_middle() {
        let spans: Vec<_> = (0..12)
            .map(|i| (i as f32 * 60.0, i as f32 * 60.0 + 56.0))
            .collect();
        let room = 200.0;
        assert_eq!(slide(&spans, 0.0, room), 0.0);
        // Tab 5, from 300 to 356, in the middle of the room.
        assert_eq!(slide(&spans, 5.0, room), 328.0 - 100.0);
        // The last tab ends the strip at the room's end.
        assert_eq!(slide(&spans, 11.0, room), 716.0 - room);
        let between = slide(&spans, 5.5, room);
        assert!(between > 228.0 && between < 288.0);
        // A strip that fits stays.
        assert_eq!(slide(&spans[..3], 2.0, room), 0.0);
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
            slack: 0.0,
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
