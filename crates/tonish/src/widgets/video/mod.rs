//! The video on the bar: a screen with a play mark, lit while a video
//! plays, and a card that plays it. The card's top is the video, 16:9, cut
//! out of the card so that the inlay under it, which mpv draws into, shows
//! through; under it, its controls, then the title and the time. A click
//! on the video pauses or resumes it. `tonish msg video play <link>`
//! starts one. Closing the card pauses it, and opening it again plays on,
//! a video that played; the current video comes back at the card's opening
//! after tonish started again. With nothing playing and `video.login` set,
//! the box shows the user's YouTube recommendations as rows, which a click
//! plays, but for those finished, which `watched` keeps.
//!
//! The video shows through the card only once the card is fully open: the
//! inlay is square to the monitor and knows nothing of the card's shape,
//! so while the card grows, folds or moves to another widget, a dark box
//! stands in for it, which the popup draws.
//!
//! In fullscreen, the same inlay fills the card's monitor, over every
//! window and the bar, from the same player, so that nothing loads again:
//! the popup covers the monitor already, and the shell draws the video's
//! [`Widget::draw_fullscreen`] over everything on it. The card stays open
//! under it, a dark box in place of its cutout, as the inlay shows in one
//! place at a time.

mod ahead;
mod current;
mod feed;
mod login;
mod mpv;
mod painter;
mod player;
#[cfg(test)]
pub(crate) mod stand_in;
#[cfg(test)]
mod tests;
mod thumbs;
mod watched;

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use engine::renderer::InlayId;
use jiff::Zoned;
use renderer::{Bitmap, Circle, Cutout, Point, Rect, Rgba, RoundedRect, Scene};
use tracing::debug;

use super::hover::{Mark, Tone};
use super::sheet::{self, INSET, Scroll, Sheet};
use super::{Align, Facts, Fit, Pen, Pressed, Widget};
use crate::config::VideoSettings;
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::sync::lock;
use crate::theme::Theme;
use crate::units::{play_speed, playtime};
use feed::{Entry, Feed};
use watched::Seen;

pub(crate) use feed::refresh;
#[cfg(test)]
pub(crate) use player::{Playing, stand_in_let_go_after};
pub(crate) use player::{
    SPEEDS, State, Status, card_open, card_opened, faster, let_go, let_go_at, painter, pause, play,
    resumable, seek, slower, sound_only, speed, status, stop, toggle_pause, volume,
};
use player::{mute, seek_to, toggle_mute};
#[cfg(test)]
pub(crate) use thumbs::forgotten as thumbnails_forgotten;

pub const NAME: &str = "video";

/// Writes the record of what was watched and the current video, as tonish
/// ends, so that the video it ends on comes back where it was then, and
/// removes the shims and pipes that hand mpv the answers resolved ahead.
pub fn ending() {
    player::keep();
    ahead::forget();
}

/// Set where what the card shows changed, by the player's thread or the
/// feed's, for the shell to draw it again.
static CHANGED: AtomicBool = AtomicBool::new(false);

/// Whether what the card shows changed since this was last asked.
pub(crate) fn changed() -> bool {
    CHANGED.swap(false, Ordering::Relaxed)
}

/// Has the shell draw the card again, from any thread.
fn tell() {
    CHANGED.store(true, Ordering::Relaxed);
    engine::nudge();
}

// ── Fullscreen ───────────────────────────────────────────────────────────────

/// The video that fills its card's monitor, by the inlay it shows in, and
/// since when, until it goes back to its card: another played after it,
/// or it played again, starts in the card.
static FULLSCREEN: Mutex<Option<(InlayId, Instant)>> = Mutex::new(None);

/// Since when the video `status` names has filled its monitor, while it
/// shows.
fn filled_since(status: &Status) -> Option<Instant> {
    let Status::Playing(p) = status else {
        return None;
    };
    let full = (*lock(&FULLSCREEN)).filter(|&(id, _)| id == p.id);
    full.filter(|_| showing(status)).map(|(_, since)| since)
}

fn full(status: &Status) -> bool {
    filled_since(status).is_some()
}

/// The video that shows fills its card's monitor, or with `on` false, goes
/// back to its card.
fn set_fullscreen(on: bool) {
    let status = status();
    let id = match &status {
        Status::Playing(p) if on && showing(&status) => Some(p.id),
        _ => None,
    };
    let mut full = lock(&FULLSCREEN);
    if full.map(|(id, _)| id) == id {
        return;
    }
    *full = id.map(|id| (id, Instant::now()));
    drop(full);
    debug!(on = id.is_some(), "video fullscreen");
    tell();
}

/// No card shows the video any more, which pauses it
/// ([`player::card_closed`]) and takes it back to its card: a card dropped
/// with its monitor tells its widget nothing, and the next opening would
/// fill its monitor at once.
pub(crate) fn card_closed() {
    set_fullscreen(false);
    player::card_closed();
}

/// Fills the card's monitor with the video that shows, or takes it back
/// to its card. Returns whether it fills the monitor now; none while no
/// video shows.
pub(crate) fn toggle_fullscreen() -> Option<bool> {
    let status = status();
    if !showing(&status) {
        return None;
    }
    let on = !full(&status);
    set_fullscreen(on);
    Some(on)
}

// ── Sizes and times ──────────────────────────────────────────────────────────

/// Along the bar at the shipped size, at either end of the symbol.
const ROOM: f32 = 6.0;

/// At the shipped size, down from the controls' bottom: the middles of the
/// title's line and the time's, and the card's bottom.
const TITLE: f32 = 24.0;
const TIME: f32 = 44.0;
const BOTTOM: f32 = 64.0;
/// At the shipped size, down from the video's bottom: the middles of the
/// timeline and of the buttons' line, and the room the controls take, which
/// the box reaches down over while there is nothing to control, so that the
/// card keeps its size as a video starts and stops.
const TIMELINE: f32 = 14.0;
const BUTTONS: f32 = 42.0;
const CONTROLS: f32 = 56.0;
/// At the shipped size, across: a button's width and the room between two.
const BUTTON_WIDE: f32 = 40.0;
const BUTTON_GAP: f32 = 6.0;
/// The buttons' slots along the row, which the volume starts after; and
/// at the shipped size, from the right: the volume's track at its longest,
/// which a narrow card shortens to the room the slots leave it, the room
/// before it, and the speaker's square before that, as the sound's panel
/// has it.
const SLOTS: f32 = Control::ALL.len() as f32;
const VOLUME: f32 = 110.0;
const VOLUME_GAP: f32 = 10.0;
const SPEAKER: f32 = 26.0;
/// How far an arrow or a notch of the wheel over the timeline seeks, in
/// seconds, as most players have it; and how far a notch over the volume,
/// or an arrow, turns it, of 100.
const NUDGE: f64 = 5.0;
const VOLUME_STEP: f64 = 5.0;
/// The size of the title and of the time and the notes, at the shipped
/// size.
const TITLE_SIZE: f32 = 12.0;
const SMALL: f32 = 10.0;
/// The room the title keeps at its right for the card's button, which
/// sits on its line, level with it.
const BUTTON_ROOM: f32 = 30.0;
/// The tiles' radius, which the video's corners keep at the least, as the
/// one family the cards' boxes are.
const TILE_RADIUS: f32 = 10.0;
/// How far left of the close button's middle the refresh button's is, at
/// the shipped size.
const REFRESH: f32 = 26.0;

/// At the shipped size, a recommendation's row: its thumbnail's size, the
/// room above and below it and between it and the text, and its corners;
/// the title's size and the room each of its two lines at most takes; and
/// the channel's size, and how far under the title's lines its middle is.
/// Under the thumbnail's bottom right corner, the badge with the length:
/// its text's size, its height, the room either side of its text, and how
/// far in from the corner it is.
const THUMB: (f32, f32) = (112.0, 63.0);
const ROW_GAP: f32 = 5.0;
const TEXT_GAP: f32 = 10.0;
const THUMB_RADIUS: f32 = 6.0;
const ROW_TITLE: (f32, f32) = (11.5, 15.0);
const CHANNEL: (f32, f32) = (10.0, 9.5);
const BADGE: (f32, f32, f32, f32) = (9.0, 13.0, 4.0, 4.0);
/// The height of the line along the thumbnail's bottom that shows how far
/// a started video was watched, at the shipped size, under the badge.
const SEEN: f32 = 3.0;

/// At the shipped size, over the video filling its monitor: the dark
/// shade over its bottom that the controls lie on, how far down from its
/// top it fades in, the room left and right of the controls, and under
/// them.
const FULL_SHADE: f32 = 96.0;
const FULL_FADE: f32 = 56.0;
const FULL_MARGIN: f32 = 24.0;
const FULL_BOTTOM: f32 = 16.0;
/// How long the controls over the video filling its monitor show after
/// the pointer last moved, and how long they then take to fade.
const SHOWN: Duration = Duration::from_secs(2);
const FADE: Duration = Duration::from_millis(300);
/// The longest between two presses on the video that make a double click,
/// which fills the monitor with it or takes it back to its card.
const DOUBLE: Duration = Duration::from_millis(400);
/// The row's height, at the shipped size, which a notch of the wheel
/// scrolls.
const ROW: f32 = THUMB.1 + 2.0 * ROW_GAP;
/// How long the pointer rests on a row before its video is resolved ahead:
/// long enough that a pointer crossing rows asks for none, and short
/// against the 2 to 5 s a resolve takes.
const REST: Duration = Duration::from_millis(250);
/// How far the rows fade at the box's top and bottom, where more lie
/// beyond, at the shipped size.
const EDGE: f32 = 14.0;

// ── Layout and the pointer ───────────────────────────────────────────────────

/// The buttons under the video, left to right.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Control {
    /// Marks it finished, and stops it, for the recommendations.
    Check,
    /// Pauses or resumes, or plays it again from its start at its end.
    Toggle,
    Stop,
    /// Fills the monitor with the video, or takes it back to its card.
    Fullscreen,
}

impl Control {
    const ALL: [Control; 4] = [
        Control::Check,
        Control::Toggle,
        Control::Stop,
        Control::Fullscreen,
    ];
}

/// What a press, the wheel or the pointer is on, on the card with
/// something to control.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Video,
    /// The timeline, at a share of the video's length.
    Timeline(f32),
    Button(Control),
    Speaker,
    /// The volume's track, at a share of the most.
    Volume(f32),
}

/// The row the pointer is on, by its place among those shown, since when,
/// and whether it was asked to be resolved ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rest {
    row: usize,
    since: Instant,
    asked: bool,
}

/// What a press on a track holds until the release, at the share it set
/// last, so that a draw with the pointer where it was sets nothing again.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Timeline(f32),
    Volume(f32),
}

/// Where the card's parts are, on the card, which drawing it and finding
/// what a press is on both read, so that the two can't drift apart, as the
/// settings' layout is read.
struct Layout {
    /// The video's box, 16:9; or with nothing to control, the box reaching
    /// down over the controls' room, which the recommendations or a note
    /// fill.
    screen: [Point; 2],
    /// A track's ends across and its middle down, as
    /// [`looks::slider`](crate::looks::slider) draws it.
    timeline: ([f32; 2], f32),
    /// Each of [`Control::ALL`]'s boxes, a choice's height whatever the
    /// card's size, as every control keeps its own.
    buttons: [[Point; 2]; Control::ALL.len()],
    speaker: [Point; 2],
    volume: ([f32; 2], f32),
    /// The middles of the title's line and the time's.
    title: f32,
    time: f32,
}

/// The buttons' boxes, the speaker's and the volume's track along a row of
/// the controls.
type ControlRow = (
    [[Point; 2]; Control::ALL.len()],
    [Point; 2],
    ([f32; 2], f32),
);

impl Layout {
    /// What `at` is on, of the controls and the video.
    fn hit(&self, at: Point) -> Option<Hit> {
        if sheet::inside(self.screen, at) {
            return Some(Hit::Video);
        }
        self.on_controls(at)
    }

    /// What `at` is on, of the controls alone, which lie over the video
    /// filling its monitor.
    fn on_controls(&self, at: Point) -> Option<Hit> {
        if let Some(share) = along(self.timeline, at) {
            return Some(Hit::Timeline(share));
        }
        let button = (Control::ALL.iter().zip(&self.buttons)).find(|(_, b)| sheet::inside(**b, at));
        if let Some((&control, _)) = button {
            return Some(Hit::Button(control));
        }
        if sheet::inside(self.speaker, at) {
            return Some(Hit::Speaker);
        }
        along(self.volume, at).map(Hit::Volume)
    }
}

/// The share of the way along the track that `at` is, if it is on the
/// track: within half a slider's height of its middle and 2 more, and a
/// knob's half past either end, which a press there takes to the end.
fn along(([x0, x1], middle): ([f32; 2], f32), at: Point) -> Option<f32> {
    let reach = crate::looks::SLIDER / 2.0 + 2.0;
    let on = (at.y - middle).abs() <= reach && at.x >= x0 - 7.0 && at.x <= x1 + 7.0;
    on.then(|| ((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0))
}

/// The volume `share` of the way along its track sets, as a whole number,
/// which is all a pointer on it can tell apart.
fn whole(share: f32) -> f64 {
    (f64::from(share) * 100.0).round()
}

/// The share of the way along the track that `at` is, wherever it is: a
/// held track follows the pointer anywhere, and stops at its ends.
fn along_held(([x0, x1], _): ([f32; 2], f32), at: Point) -> f32 {
    ((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0)
}

// ── The card ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    size: f32,
    k: f32,
    /// The icons' box, which its symbol on the bar fills.
    side: f32,
    /// The card's corners' radius, the largest of `panel.radius`.
    radius: f32,
    /// `video`'s, which a video plays with, its login trimmed: it loads the
    /// recommendations, and empty shows none.
    settings: VideoSettings,
    /// Set as the card opens, and taken at its first draw with nothing
    /// playing, which loads the recommendations, if they are due to: a video
    /// stopped on the open card shows them too.
    opening: Cell<bool>,
    /// How far the recommendations are scrolled.
    scroll: Scroll,
    /// The row under the pointer, at the last draw.
    rested: Cell<Option<Rest>>,
    /// The track a press holds, until the release.
    drag: Cell<Option<Drag>>,
    /// The fraction of a notch the wheel over the timeline has turned
    /// since its last whole notch, for a wheel that turns finely.
    wheel: Cell<f64>,
    /// When a press on the video last came, which a second within
    /// [`DOUBLE`] makes a double click.
    pressed_video: Cell<Option<Instant>>,
    /// The popup the video last filled, its monitor, which a press and the
    /// wheel there are found on.
    filled: Cell<Option<[Point; 2]>>,
    /// Where the pointer was at the last draw filling the monitor, and
    /// when it last moved there or pressed, which shows the controls.
    pointer: Cell<Option<Point>>,
    moved: Cell<Option<Instant>>,
}

impl Video {
    /// Of its `settings`, the bar gives it its capsule and its look, and
    /// it keeps the rest; `radius` is the cards' corners', which the
    /// video's follow.
    pub fn new(
        settings: &VideoSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        radius: [f32; 4],
    ) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            radius: radius.iter().fold(0.0f32, |a, &r| a.max(r)),
            settings: VideoSettings {
                login: settings.login.trim().to_owned(),
                ..settings.clone()
            },
            opening: Cell::new(false),
            scroll: Scroll::default(),
            rested: Cell::new(None),
            drag: Cell::new(None),
            wheel: Cell::new(0.0),
            pressed_video: Cell::new(None),
            filled: Cell::new(None),
            pointer: Cell::new(None),
            moved: Cell::new(None),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    /// The card's width at the shipped size, `video.width`.
    fn width(&self) -> f32 {
        self.settings.width
    }

    fn g(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// The video's box on the card `rect`: 16:9, as wide as the card less
    /// its insets, at its top.
    fn screen(&self, [p0, _]: [Point; 2]) -> [Point; 2] {
        let (x0, x1) = (p0.x + self.g(INSET), p0.x + self.g(self.width() - INSET));
        let y0 = p0.y + self.g(INSET);
        [
            Point::new(x0, y0),
            Point::new(x1, y0 + (x1 - x0) * 9.0 / 16.0),
        ]
    }

    /// Down from the card's top, at the shipped size, where the video ends.
    fn screen_bottom(&self) -> f32 {
        INSET + self.screen_height()
    }

    /// The video's height at the shipped size.
    fn screen_height(&self) -> f32 {
        (self.width() - 2.0 * INSET) * 9.0 / 16.0
    }

    /// The box's height at the shipped size with nothing to control, as
    /// the recommendations have it.
    fn feed_height(&self) -> f32 {
        self.screen_height() + CONTROLS
    }

    /// Down from the card's top, at the shipped size, where the controls
    /// end, and the title's and the time's lines start.
    fn lines(&self) -> f32 {
        self.screen_bottom() + CONTROLS
    }

    /// The card's parts on the card `rect`, with the `controls` showing or
    /// the box over their room.
    fn layout(&self, rect: [Point; 2], controls: bool) -> Layout {
        let [p0, _] = rect;
        let [v0, v1] = self.screen(rect);
        let screen = match controls {
            true => [v0, v1],
            false => [v0, Point::new(v1.x, v1.y + self.g(CONTROLS))],
        };
        let down = |v: f32| v1.y + self.g(v);
        let across = [p0.x + self.g(INSET), p0.x + self.g(self.width() - INSET)];
        let (buttons, speaker, volume) = self.row(across, down(BUTTONS));
        let lines = p0.y + self.g(self.lines());
        Layout {
            screen,
            timeline: ([v0.x, v1.x], down(TIMELINE)),
            buttons,
            speaker,
            volume,
            title: lines + self.g(TITLE),
            time: lines + self.g(TIME),
        }
    }

    /// The controls' parts over the video filling the monitor `rect`, its
    /// whole box the video: across its bottom, as under the video on the
    /// card, and the time on the buttons' line, which has the room, where
    /// no title is written.
    fn full_layout(&self, rect: [Point; 2]) -> Layout {
        let [p0, p1] = rect;
        let across = [p0.x + self.g(FULL_MARGIN), p1.x - self.g(FULL_MARGIN)];
        let top = p1.y - self.g(FULL_BOTTOM + CONTROLS);
        let middle = top + self.g(BUTTONS);
        let (buttons, speaker, volume) = self.row(across, middle);
        Layout {
            screen: rect,
            timeline: (across, top + self.g(TIMELINE)),
            buttons,
            speaker,
            volume,
            title: middle,
            time: middle,
        }
    }

    /// The row of the controls `across` from where to where, its middle
    /// `middle` down: the buttons from its start, each a choice's height
    /// whatever the card's size, as every control keeps its own; and from
    /// its end, the volume's track, [`VOLUME`] long but no longer than the
    /// room the buttons' [`SLOTS`] leave it, and the speaker's square before
    /// it, as the sound's panel has it.
    fn row(&self, [x0, x1]: [f32; 2], middle: f32) -> ControlRow {
        let buttons = std::array::from_fn(|i| {
            let left = x0 + self.g(i as f32 * (BUTTON_WIDE + BUTTON_GAP));
            let top = middle - crate::looks::CHOICE / 2.0;
            [
                Point::new(left, top),
                Point::new(left + self.g(BUTTON_WIDE), top + crate::looks::CHOICE),
            ]
        });
        let slots = SLOTS * BUTTON_WIDE + (SLOTS - 1.0) * BUTTON_GAP;
        let room = x1 - x0 - self.g(slots + 2.0 * VOLUME_GAP + SPEAKER);
        let volume = x1 - self.g(VOLUME).min(room);
        let speaker = volume - self.g(VOLUME_GAP + SPEAKER);
        let side = self.g(SPEAKER);
        let speaker = [
            Point::new(speaker, middle - side / 2.0),
            Point::new(speaker + side, middle + side / 2.0),
        ];
        (buttons, speaker, ([volume, x1], middle))
    }

    /// Whether the box shows the recommendations, as it does with nothing
    /// playing and a login.
    fn feeds(&self, status: &Status) -> bool {
        *status == Status::Idle && !self.settings.login.is_empty()
    }

    /// How far the `count` rows are scrolled now, no further than their
    /// end, which a load may have moved.
    fn scrolled(&self, count: usize) -> f32 {
        let most = count as f32 * ROW - self.feed_height();
        self.scroll.now().clamp(0.0, most.max(0.0))
    }

    /// Which of `count` rows `at` is on, on the card `rect`.
    fn row_at(&self, at: Point, rect: [Point; 2], count: usize) -> Option<usize> {
        let [v0, v1] = self.layout(rect, false).screen;
        if !sheet::inside([v0, v1], at) {
            return None;
        }
        let down = at.y - v0.y + self.g(self.scrolled(count));
        let i = (down / self.g(ROW)).floor();
        (i >= 0.0 && (i as usize) < count).then_some(i as usize)
    }

    /// The refresh button's middle on the card `rect`, left of the close
    /// button's, and the side of the box round it that takes a press.
    fn refresh_button(&self, [p0, _]: [Point; 2]) -> (Point, f32) {
        let (from_right, down) = self.panel_button();
        let x = p0.x + self.g(self.width()) - from_right - self.g(REFRESH);
        (Point::new(x, p0.y + down), self.g(24.0))
    }

    fn on_refresh(&self, at: Point, rect: [Point; 2]) -> bool {
        let (c, side) = self.refresh_button(rect);
        (at.x - c.x).abs() <= side / 2.0 && (at.y - c.y).abs() <= side / 2.0
    }

    /// The row `lit` under the pointer, of the rows shown, and the one it
    /// was on at the draw before, `rested`: once it has rested on one row
    /// for [`REST`], that row's video is resolved ahead, once.
    fn rest_on(&self, rested: Option<Rest>, lit: Option<(usize, &Entry)>) -> Option<Rest> {
        let (row, entry) = lit?;
        let now = Instant::now();
        let mut rest = (rested.filter(|r| r.row == row)).unwrap_or(Rest {
            row,
            since: now,
            asked: false,
        });
        if !rest.asked && now.duration_since(rest.since) >= REST {
            ahead::resolve(entry, &self.settings);
            rest.asked = true;
        }
        Some(rest)
    }

    /// The recommendations in the box, `rows` as [`recommended`] gives
    /// them, scrolled, the row `lit` under the pointer.
    fn draw_rows(&self, s: &mut Sheet, rows: &[Row], lit: Option<usize>) {
        let view = self.feed_height();
        let content = rows.len() as f32 * ROW;
        let scroll = self.scrolled(rows.len());
        sheet::draw_list(s, INSET, (content, view), scroll, (EDGE, EDGE), |s| {
            for (i, &(entry, seen)) in rows.iter().enumerate() {
                let top = INSET + i as f32 * ROW - scroll;
                if top > INSET + view || top + ROW < INSET {
                    continue;
                }
                draw_row(s, entry, seen, top, lit == Some(i));
            }
        });
    }

    /// Whether a press at `at` on the card `rect` does something while a
    /// video plays: on the video, unless its sound plays alone; on the
    /// timeline, once its length is known; or on any other control.
    fn pressable_with(&self, status: &Status, at: Point, rect: [Point; 2]) -> bool {
        let Some(state) = controlled(status) else {
            return false;
        };
        match self.layout(rect, true).hit(at) {
            Some(Hit::Video) => showing(status),
            Some(Hit::Timeline(_)) => state.length.is_some(),
            Some(_) => true,
            None => false,
        }
    }

    /// Follows the pointer at `at` with the track `drag` holds, setting it
    /// only where it moved to another share.
    fn follow(&self, drag: Drag, at: Point, layout: &Layout) {
        match drag {
            Drag::Timeline(last) => {
                let share = along_held(layout.timeline, at);
                if share != last {
                    seek_to(f64::from(share), false);
                    self.drag.set(Some(Drag::Timeline(share)));
                }
            }
            Drag::Volume(last) => {
                let share = along_held(layout.volume, at);
                if share != last {
                    volume(whole(share));
                    self.drag.set(Some(Drag::Volume(share)));
                }
            }
        }
    }

    /// The controls under the video, from what mpv tells of `state`, `lit`
    /// under the pointer: the timeline, its knob where it plays or where a
    /// drag holds it; the buttons, the toggle's picture what a press on it
    /// does; and the volume, greyed while muted, as the sound's are.
    fn draw_controls(&self, s: &mut Sheet, layout: &Layout, state: &State, lit: Option<Hit>) {
        use crate::looks;
        let theme = s.pen.theme;
        let drag = self.drag.get();
        let ink = looks::Ink::new(theme, s.fade);
        let slider = s.pen.controls.slider;
        let ([x0, x1], middle) = layout.timeline;
        let share = match (drag, state.length) {
            (Some(Drag::Timeline(share)), _) => share,
            (_, Some(length)) if length > 0.0 => (state.position / length) as f32,
            _ => 0.0,
        };
        let held = matches!(drag, Some(Drag::Timeline(_)));
        let hover = matches!(lit, Some(Hit::Timeline(_)));
        let at = Point::new(x0, middle - looks::SLIDER / 2.0);
        looks::slider(s.scene, slider, at, x1 - x0, share, hover, held, ink);

        let choice = s.pen.controls.choice;
        let filled = full(&status());
        for (&control, &[b0, b1]) in Control::ALL.iter().zip(&layout.buttons) {
            let symbol = match control {
                Control::Check => Symbol::Check,
                Control::Toggle if state.ended => Symbol::Restart,
                Control::Toggle if state.paused => Symbol::Play,
                Control::Toggle => Symbol::Pause,
                Control::Stop => Symbol::Stop,
                Control::Fullscreen if filled => Symbol::Windowed,
                Control::Fullscreen => Symbol::Fullscreen,
            };
            let lit = lit == Some(Hit::Button(control));
            looks::symbol_button(s.scene, s.pen, choice, b0, b1.x - b0.x, symbol, lit, ink);
        }

        let [q0, q1] = layout.speaker;
        let shade = if lit == Some(Hit::Speaker) { 0.1 } else { 0.05 };
        s.scene.push(RoundedRect {
            p0: q0,
            p1: q1,
            radii: [s.g(8.0); 4],
            color: s.ink(shade),
        });
        let share = (state.volume / 100.0) as f32;
        let color = if state.muted {
            theme.alert
        } else {
            theme.primary
        };
        let c = Point::new((q0.x + q1.x) / 2.0, (q0.y + q1.y) / 2.0);
        let symbol = Symbol::speaker(share, state.muted);
        s.pen.icon(s.scene, symbol, c, s.g(16.0), s.faded(color));
        let mut tinted = theme.clone();
        if state.muted {
            tinted.primary = theme.on_surface.alpha(0.35);
        }
        let ink = looks::Ink::new(&tinted, s.fade);
        let ([t0, t1], middle) = layout.volume;
        let share = match drag {
            Some(Drag::Volume(share)) => share,
            _ => share,
        };
        let held = matches!(drag, Some(Drag::Volume(_)));
        let hover = matches!(lit, Some(Hit::Volume(_)));
        let at = Point::new(t0, middle - looks::SLIDER / 2.0);
        looks::slider(s.scene, slider, at, t1 - t0, share, hover, held, ink);
    }

    /// The whole notches of `notches` over the timeline, with the fractions
    /// left over from before, which keeps what is left: each fraction a
    /// finely turning wheel gives would seek to a keyframe of its own,
    /// which takes a notch far past [`NUDGE`]. A turn the other way starts
    /// again from none.
    fn whole_notches(&self, notches: f64) -> f64 {
        let mut turned = self.wheel.get();
        if turned * notches < 0.0 {
            turned = 0.0;
        }
        turned += notches;
        // Short of a whole by a float's noise, as thirds of a notch add up
        // to, it is one.
        let whole = (turned.abs() + 1e-6).floor().copysign(turned);
        self.wheel.set(turned - whole);
        whole
    }

    /// Does what a press on `hit` asks of the video `state` tells of: on a
    /// track, sets it there and holds it until the release; on a button,
    /// what it says.
    fn press_on(&self, hit: Hit, state: &State) {
        match hit {
            Hit::Video => self.press_video(),
            Hit::Timeline(share) => {
                seek_to(f64::from(share), true);
                self.drag.set(Some(Drag::Timeline(share)));
            }
            Hit::Button(Control::Check) => {
                watched::finish(&watched::key(&state.link));
                stop();
            }
            Hit::Button(Control::Toggle) => toggle_pause(),
            Hit::Button(Control::Stop) => stop(),
            Hit::Button(Control::Fullscreen) => _ = toggle_fullscreen(),
            Hit::Speaker => mute(!state.muted),
            Hit::Volume(share) => {
                volume(whole(share));
                self.drag.set(Some(Drag::Volume(share)));
            }
        }
    }

    /// A click on the video pauses or resumes it. A second within
    /// [`DOUBLE`], a double click, undoes that, and fills the monitor with
    /// it or takes it back to its card, as players have it.
    fn press_video(&self) {
        let now = Instant::now();
        toggle_pause();
        match self.pressed_video.take() {
            Some(first) if now.duration_since(first) <= DOUBLE => _ = toggle_fullscreen(),
            _ => self.pressed_video.set(Some(now)),
        }
    }

    /// When the pointer last moved over the video filling its monitor, or
    /// pressed there, or else since when it has filled it, so that the
    /// controls show as it starts to.
    fn last_moved(&self) -> Option<Instant> {
        self.moved.get().max(filled_since(&status()))
    }

    /// How much the controls over the video filling its monitor show at
    /// `now`, from 1 while the pointer moved in the last [`SHOWN`] or holds
    /// a track, to 0 once they have faded over [`FADE`] after that.
    fn controls_shown(&self, now: Instant) -> f32 {
        if self.drag.get().is_some() {
            return 1.0;
        }
        let Some(moved) = self.last_moved() else {
            return 0.0;
        };
        match now.saturating_duration_since(moved).checked_sub(SHOWN) {
            None => 1.0,
            Some(fading) => 1.0 - (fading.as_secs_f32() / FADE.as_secs_f32()).min(1.0),
        }
    }

    /// The video's corners: the card's, less its inset, so that the two
    /// curves run alike, but never squarer than a tile's.
    fn corners(&self) -> f32 {
        (self.radius - self.g(INSET)).max(self.g(TILE_RADIUS))
    }
}

// ── What the card shows ──────────────────────────────────────────────────────

/// What the card says in place of the video, where it can't show one.
fn note(status: &Status) -> Option<&'static str> {
    match status {
        Status::Idle => Some("tonish msg video play <link>"),
        Status::NoMpv => Some("needs mpv (libmpv)"),
        Status::Playing(p) if p.state.error.is_some() => Some("could not play the link"),
        Status::Playing(p) if p.sound_only => Some("needs the GPU, playing the sound only"),
        Status::Playing(_) => None,
    }
}

/// A recommendation the box shows, and the share of it watched, where it
/// was started.
type Row<'a> = (&'a Entry, Option<f32>);

/// The recommendations the box shows, of the feed's `entries`: all but
/// those finished.
fn recommended(entries: &[Entry]) -> Vec<Row<'_>> {
    let seen = watched::seen(entries.iter().map(|e| e.id.as_str()));
    (entries.iter().zip(seen))
        .filter_map(|(entry, seen)| match seen {
            Seen::Finished => None,
            Seen::Partly(share) => Some((entry, Some(share))),
            Seen::Not => Some((entry, None)),
        })
        .collect()
}

/// What the box says in place of the recommendations, where it has none
/// to show.
fn feed_note(feed: &Feed) -> Option<&'static str> {
    if !feed.entries().is_empty() {
        return None;
    }
    Some(match feed {
        Feed::Unloaded | Feed::Loading { .. } => "loading your recommendations…",
        Feed::NoYtDlp => "needs yt-dlp",
        Feed::Ready(_) => "no recommendations: log in to YouTube in that browser",
        Feed::Failed { .. } => "could not load your recommendations",
    })
}

/// What the line under "Recommended" says: how many show and when they
/// loaded, as `30 videos · loaded 18:52`, or that they load, or why they
/// didn't.
fn feed_line(feed: &Feed) -> String {
    match feed {
        Feed::Unloaded | Feed::Loading { .. } => "loading…".into(),
        Feed::Ready(l) => {
            let count = recommended(&l.entries).len();
            let videos = if count == 1 { "video" } else { "videos" };
            format!("{count} {videos} · loaded {}", l.at.strftime("%H:%M"))
        }
        Feed::Failed { reason, .. } => format!("could not load: {reason}"),
        Feed::NoYtDlp => String::new(),
    }
}

/// A recommendation's row, from `top` down the card at the shipped size:
/// its thumbnail, or a tile until it is there, its length on it, the share
/// `seen` of it watched along its bottom, and beside it its title on two
/// lines at the most and its channel; lit under the pointer.
fn draw_row(s: &mut Sheet, entry: &Entry, seen: Option<f32>, top: f32, lit: bool) {
    let (x0, x1) = (s.left(), s.right());
    let (y0, unit) = (s.p0.y + s.g(top), s.g(1.0));
    let y = |v: f32| y0 + unit * v;
    if lit {
        s.scene.push(RoundedRect {
            p0: Point::new(x0, y(0.0)),
            p1: Point::new(x1, y(ROW)),
            radii: [s.g(8.0); 4],
            color: s.ink(0.06),
        });
    }
    let t0 = Point::new(x0, y(ROW_GAP));
    let t1 = Point::new(x0 + s.g(THUMB.0), y(ROW_GAP + THUMB.1));
    let scale = s.pen.scale;
    let pixels = (
        ((t1.x - t0.x) * scale).round() as usize,
        ((t1.y - t0.y) * scale).round() as usize,
    );
    let round = s.g(THUMB_RADIUS);
    match thumbs::pixmap(&entry.id, pixels, round * scale) {
        Some(pixmap) => s.scene.push(Bitmap::new(pixmap, t0, scale, s.fade)),
        None => s.scene.push(RoundedRect {
            p0: t0,
            p1: t1,
            radii: [round; 4],
            color: s.ink(0.045),
        }),
    }
    if let Some(share) = seen {
        // A line along the bottom, cut out of the thumbnail's own shape, so
        // that its round corners cut the line's ends, as YouTube draws it:
        // a faint track, and over it the share watched in the accent.
        let line = Point::new(t0.x, t1.y - s.g(SEEN));
        let thumbnail = |color| RoundedRect {
            p0: t0,
            p1: t1,
            radii: [round; 4],
            color,
        };
        let before = sheet::clip(s.scene, [line, t1], [0.0; 4]);
        let white = Rgba::from_rgb(255, 255, 255, 0.25 * s.fade);
        s.scene.push(thumbnail(white));
        let end = Point::new(t0.x + share * (t1.x - t0.x), t1.y);
        sheet::clip(s.scene, [line, end], [0.0; 4]);
        s.scene.push(thumbnail(s.faded(s.pen.theme.primary)));
        s.scene.set_window(before);
    }
    let badge = match (entry.live, entry.length) {
        (true, _) => Some(("LIVE".to_owned(), s.faded(s.pen.theme.alert))),
        (false, Some(length)) => Some((
            playtime(u64::from(length)),
            Rgba::from_rgb(0, 0, 0, 0.78 * s.fade),
        )),
        (false, None) => None,
    };
    if let Some((text, fill)) = badge {
        let (size, high, pad, inset) = BADGE;
        let size = s.g(size);
        let wide = s.pen.width(&text, size) + s.g(2.0 * pad);
        let (x, bottom) = (t1.x - s.g(inset), t1.y - s.g(inset));
        let top = bottom - s.g(high);
        s.scene.push(RoundedRect {
            p0: Point::new(x - wide, top),
            p1: Point::new(x, bottom),
            radii: [s.g(3.0); 4],
            color: fill,
        });
        let middle = s.pen.capitals((top + bottom) / 2.0, size);
        let at = Point::new(x - wide / 2.0, middle);
        let white = Rgba::from_rgb(255, 255, 255, 0.95 * s.fade);
        s.pen.write(s.scene, &text, at, Align::Middle, size, white);
    }
    let x = t1.x + s.g(TEXT_GAP);
    let room = x1 - x;
    let size = s.g(ROW_TITLE.0);
    let lines = crate::fonts::wrap(&entry.title, room, |l| s.pen.width(l, size));
    let shown = lines.len().min(2);
    let ink = s.ink(0.92);
    for (i, line) in lines.iter().take(shown).enumerate() {
        let text = if i + 1 == shown && lines.len() > shown {
            s.pen
                .fit_in(Family::Sans, &lines[i..].join(" "), room, size)
        } else {
            line.clone()
        };
        let middle = y(ROW_GAP + (i as f32 + 0.5) * ROW_TITLE.1);
        let at = Point::new(x, s.pen.capitals(middle, size));
        s.pen.write(s.scene, &text, at, Align::Start, size, ink);
    }
    let size = s.g(CHANNEL.0);
    let channel = s.pen.fit_in(Family::Sans, &entry.channel, room, size);
    let middle = y(ROW_GAP + shown as f32 * ROW_TITLE.1 + CHANNEL.1);
    let at = Point::new(x, s.pen.capitals(middle, size));
    let ink = s.ink(0.5);
    s.pen.write(s.scene, &channel, at, Align::Start, size, ink);
}

/// Over the video `screen`, which shows under the card's surface, where
/// `state` is paused or ended: the pause's two bars, or at its end the
/// arrow round, as a click there plays it again.
fn draw_mark(s: &mut Sheet, state: &State, [v0, v1]: [Point; 2]) {
    if !state.paused && !state.ended {
        return;
    }
    let middle = Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0);
    s.scene.push(Circle {
        center: middle,
        r: s.g(24.0),
        color: Rgba::from_rgb(0, 0, 0, 0.55 * s.fade),
    });
    let white = Rgba::from_rgb(255, 255, 255, 0.92 * s.fade);
    if state.ended {
        s.pen
            .icon(s.scene, Symbol::Restart, middle, s.g(24.0), white);
    } else {
        let (w, h, gap) = (s.g(5.0), s.g(18.0), s.g(5.0));
        for x in [middle.x - gap / 2.0 - w, middle.x + gap / 2.0] {
            s.scene.push(RoundedRect {
                p0: Point::new(x, middle.y - h / 2.0),
                p1: Point::new(x + w, middle.y + h / 2.0),
                radii: [s.g(1.5); 4],
                color: white,
            });
        }
    }
}

/// Its time and length, as `1:42 / 6:05`, or its time alone before mpv
/// knows the length, as of a stream.
fn time(state: &State) -> String {
    let at = playtime(state.position as u64);
    match state.length {
        Some(length) => format!("{at} / {}", playtime(length as u64)),
        None => at,
    }
}

// ── Keys and messages ────────────────────────────────────────────────────────

/// What a key does while the card holds the keyboard and a video plays, as
/// players have them: Space pauses and resumes it, the arrows seek 5 s and
/// turn the volume by 5, m mutes it, < and > play it a step slower and
/// faster, and f fills the monitor with it or takes it back to its card.
/// Returns whether it took the key, which Escape never is, so that it
/// takes the video filling the monitor back to its card, or else closes
/// the card, as it does every card.
pub(crate) fn key(key: engine::Key) -> bool {
    use engine::Key;
    let status = status();
    let Some(state) = controlled(&status) else {
        return false;
    };
    match key {
        Key::Char(' ') => toggle_pause(),
        Key::Left => _ = seek(-NUDGE),
        Key::Right => _ = seek(NUDGE),
        Key::Up => _ = volume(state.volume + VOLUME_STEP),
        Key::Down => _ = volume(state.volume - VOLUME_STEP),
        Key::Char('m') => toggle_mute(),
        Key::Char('<') => _ = slower(),
        Key::Char('>') => _ = faster(),
        Key::Char('f') => _ = toggle_fullscreen(),
        _ => return false,
    }
    true
}

/// What `tonish msg video show` prints: the title and the time, or what
/// stands in their way.
pub(crate) fn shows() -> String {
    let status = status();
    match &status {
        Status::Idle => "nothing playing".into(),
        Status::Playing(p) if p.state.error.is_none() => {
            format!("{} {}", title(&p.state), time(&p.state))
        }
        _ => note(&status).unwrap_or_default().into(),
    }
}

/// Its time, as the card writes it, but at `position` seconds, as after a
/// seek there, which mpv tells of only later; none while nothing plays.
pub(crate) fn time_at(position: f64) -> Option<String> {
    let status = status();
    let state = controlled(&status)?;
    Some(time(&State {
        position,
        ..state.clone()
    }))
}

/// What it says of a video that plays: its title, or its link until mpv
/// names it.
fn title(state: &State) -> &str {
    state.title.as_deref().unwrap_or(&state.link)
}

/// Whether it plays a video that shows, which a click on it pauses or
/// resumes.
fn showing(status: &Status) -> bool {
    note(status).is_none()
}

/// What plays, while the controls under it control it: whether it shows
/// or its sound plays alone, but not once it failed.
fn controlled(status: &Status) -> Option<&State> {
    match status {
        Status::Playing(p) if p.state.error.is_none() => Some(&p.state),
        _ => None,
    }
}

/// What the line under the title says of `state`: its time, its speed
/// after it where it isn't the video's own, and whether it is paused or
/// ended, or why it didn't play.
fn time_line(state: &State) -> String {
    if let Some(e) = &state.error {
        return e.clone();
    }
    let mut line = time(state);
    if (state.speed - 1.0).abs() > 1e-6 {
        line = format!("{line} · {}", play_speed(state.speed));
    }
    match (state.ended, state.paused) {
        (true, _) => format!("{line} · ended"),
        (false, true) => format!("{line} · paused"),
        (false, false) => line,
    }
}

// ── Widget ───────────────────────────────────────────────────────────────────

impl Widget for Video {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        (self.side + 2.0 * ROOM) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let plays = matches!(
            status(),
            Status::Playing(p) if p.state.error.is_none() && !p.state.paused && !p.state.ended
        );
        let ink = match plays {
            true => pen.theme.primary,
            false => pen.icons.rest(pen.theme).faded(0.5),
        };
        pen.icon(scene, Symbol::Film, center, self.side * self.k, ink);
    }

    fn show(&self, _now: &Zoned) -> String {
        shows()
    }

    fn panel_size(&self) -> (f32, f32) {
        (self.g(self.width()), self.g(self.lines() + BOTTOM))
    }

    /// Level with the title, under the video and its controls, which it
    /// would cover at the top, where every other card has it.
    fn panel_button(&self) -> (f32, f32) {
        (self.g(sheet::BUTTON.0), self.g(self.lines() + TITLE))
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let status = status();
        let feeds = self.feeds(&status);
        if feeds && self.opening.take() {
            feed::opened(&self.settings);
        }
        let feed = feeds.then(feed::feed);
        // None but where the rows show under the pointer.
        let rested = self.rested.take();
        let controls = controlled(&status).is_some();
        let layout = self.layout(rect, controls);
        // Filling the monitor, the drag follows the controls over it.
        let filled = full(&status);
        if let (Some(drag), Some(at), false) = (self.drag.get(), pointer, filled) {
            self.follow(drag, at, &layout);
        }
        let [v0, v1] = layout.screen;
        let r = self.corners();
        let note = match &feed {
            Some(feed) => feed_note(feed),
            None => note(&status),
        };
        let mut s = Sheet::new(scene, pen, rect[0], self.size, fade).wide(self.width());
        match (&status, note) {
            (_, None) if let Some(feed) = &feed => {
                let rows = recommended(feed.entries());
                let lit = pointer.and_then(|at| self.row_at(at, rect, rows.len()));
                let rested = self.rest_on(rested, lit.map(|i| (i, rows[i].0)));
                self.rested.set(rested);
                self.draw_rows(&mut s, &rows, lit);
            }
            // One inlay shows, the one filling the monitor.
            (Status::Playing(p), None) if fade >= 1.0 && !filled => {
                let cutout = Cutout {
                    p0: v0,
                    p1: v1,
                    radii: [r; 4],
                };
                s.scene.cut_out(p.id, cutout);
            }
            (_, None) => s.scene.push(RoundedRect {
                p0: v0,
                p1: v1,
                radii: [r; 4],
                color: Rgba::from_rgb(0, 0, 0, fade),
            }),
            (_, Some(note)) => {
                s.scene.push(RoundedRect {
                    p0: v0,
                    p1: v1,
                    radii: [r; 4],
                    color: s.ink(0.045),
                });
                let (size, ink) = (s.g(SMALL + 1.0), s.ink(0.5));
                let middle = Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0);
                let at = Point::new(middle.x, s.pen.capitals(middle.y, size));
                s.pen.write(s.scene, note, at, Align::Middle, size, ink);
            }
        }
        if let Status::Playing(p) = &status
            && note.is_none()
        {
            draw_mark(&mut s, &p.state, [v0, v1]);
        }
        if let Some(state) = controlled(&status) {
            let lit = pointer.and_then(|at| layout.hit(at));
            self.draw_controls(&mut s, &layout, state, lit);
        }
        let mut room = s.right() - s.left() - s.g(BUTTON_ROOM);
        if let Some(feed) = &feed {
            room -= s.g(REFRESH);
            let (middle, side) = self.refresh_button(rect);
            let lit = pointer.is_some_and(|at| self.on_refresh(at, rect));
            let loading = matches!(feed, Feed::Loading { .. });
            let a = match (loading, lit) {
                (true, _) => 0.3,
                (false, true) => 0.95,
                (false, false) => 0.6,
            };
            let ink = s.ink(a);
            let side = side * 2.0 / 3.0;
            s.pen.icon(s.scene, Symbol::Refresh, middle, side, ink);
        }
        let (heading, under) = match (&status, &feed) {
            (Status::Playing(p), _) => (title(&p.state).to_owned(), time_line(&p.state)),
            (_, Some(feed)) => ("Recommended".to_owned(), feed_line(feed)),
            (Status::NoMpv | Status::Idle, None) => ("Nothing playing".to_owned(), String::new()),
        };
        let size = s.g(TITLE_SIZE);
        let heading = s.pen.fit_in(Family::Sans, &heading, room, size);
        let at = Point::new(s.left(), s.pen.capitals(layout.title, size));
        let ink = s.ink(0.92);
        s.pen.write(s.scene, &heading, at, Align::Start, size, ink);
        let size = s.g(SMALL);
        let under = s.pen.fit_in(Family::Sans, &under, room, size);
        let at = Point::new(s.left(), s.pen.capitals(layout.time, size));
        let ink = s.ink(0.55);
        s.pen.write(s.scene, &under, at, Align::Start, size, ink);
    }

    /// With the recommendations, the refresh button loads them again, a
    /// row plays its video, and a right click on one marks it finished,
    /// which leaves it out; with a video, a click on it pauses or resumes
    /// it, and its controls do what they say: a press on a track sets it
    /// there, and holds it until the release.
    fn press_panel(&self, at: Point, rect: [Point; 2], button: engine::Button) -> Pressed {
        use engine::Button;
        let status = status();
        if self.feeds(&status) {
            if button == Button::Left && self.on_refresh(at, rect) {
                refresh(&self.settings);
                return Pressed::Redraw;
            }
            let feed = feed::feed();
            let rows = recommended(feed.entries());
            return match (self.row_at(at, rect, rows.len()), button) {
                (Some(i), Button::Left) => {
                    play(&rows[i].0.link, &self.settings);
                    Pressed::Redraw
                }
                (Some(i), Button::Right) => {
                    watched::finish(&rows[i].0.id);
                    Pressed::Redraw
                }
                _ => Pressed::Nothing,
            };
        }
        if button != Button::Left {
            return Pressed::Nothing;
        }
        let Some(state) = controlled(&status) else {
            return Pressed::Nothing;
        };
        if !self.pressable_with(&status, at, rect) {
            return Pressed::Nothing;
        }
        match self.layout(rect, true).hit(at) {
            Some(hit) => self.press_on(hit, state),
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        let status = status();
        if self.feeds(&status) {
            let count = recommended(feed::feed().entries()).len();
            return self.on_refresh(at, rect) || self.row_at(at, rect, count).is_some();
        }
        self.pressable_with(&status, at, rect)
    }

    /// For the row and the refresh button under the pointer, which light,
    /// and the controls, which light too, and the drag.
    fn follows_pointer(&self) -> bool {
        let status = status();
        self.feeds(&status) || controlled(&status).is_some()
    }

    fn release_panel(&self) {
        // The controls over the video filling its monitor stay a while
        // after a held track is let go, rather than fading at once.
        if self.drag.take().is_some() && self.moved.get().is_some() {
            self.moved.set(Some(Instant::now()));
        }
    }

    /// The recommendations, gliding a row a notch of the wheel, as far as
    /// their end; or with a video, over the timeline, a seek of 5 s a
    /// notch, and over the volume, a turn of 5. Over the video, the wheel
    /// does nothing.
    fn scroll_panel(&self, at: Point, rect: [Point; 2], steps: f32) -> bool {
        let status = status();
        if let Some(state) = controlled(&status) {
            // A notch up, which `steps` has negative, is on and louder.
            let notches = -f64::from(steps);
            let hit = match self.filled.get().filter(|_| full(&status)) {
                Some(filled) => self.full_layout(filled).on_controls(at),
                None => self.layout(rect, true).hit(at),
            };
            return match hit {
                Some(Hit::Timeline(_)) => {
                    let whole = self.whole_notches(notches);
                    whole != 0.0 && seek(whole * NUDGE).is_some()
                }
                Some(Hit::Speaker | Hit::Volume(_)) => {
                    volume(state.volume + notches * VOLUME_STEP).is_some()
                }
                _ => false,
            };
        }
        if !self.feeds(&status) {
            return false;
        }
        let count = recommended(feed::feed().entries()).len();
        let most = (count as f32 * ROW - self.feed_height()).max(0.0);
        let to = (self.scroll.to.get() + steps * ROW).clamp(0.0, most);
        if to == self.scroll.to.get() {
            return false;
        }
        self.scroll.glide(to);
        true
    }

    /// Its scroll gliding, and the controls over the video filling its
    /// monitor fading.
    fn panel_moving(&self) -> bool {
        let fading = full(&status()) && {
            let shown = self.controls_shown(Instant::now());
            shown > 0.0 && shown < 1.0
        };
        self.scroll.glides() || fading
    }

    fn panel_opened(&self) {
        self.opening.set(true);
    }

    /// A video filling its monitor goes back to the card. The shell pauses
    /// the video once no card shows it. The recommendations load again at
    /// the next opening, if they are due to, from their top. The rows
    /// queued to be resolved ahead aren't.
    fn panel_closed(&self) {
        self.leave_fullscreen();
        self.drag.set(None);
        self.wheel.set(0.0);
        self.pressed_video.set(None);
        self.opening.set(false);
        self.rested.set(None);
        self.scroll.reset();
        ahead::card_closed();
    }

    /// The thumbnails' pixmaps go only now: the card draws its rows as it
    /// folds, which would make them again.
    fn panel_gone(&self) {
        thumbs::forget();
    }

    /// The player's thread and the feed's tell the shell when what the card
    /// shows changes. A row the pointer rests on is resolved ahead at a draw
    /// `REST` after it came there. Over the video filling its monitor, the
    /// controls start to fade `SHOWN` after the pointer last moved, and
    /// have gone `FADE` after that, which a last draw shows.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        if let Some(rest) = self.rested.get().filter(|r| !r.asked) {
            return Some(REST.saturating_sub(rest.since.elapsed()));
        }
        let status = status();
        if !full(&status) || self.drag.get().is_some() {
            return None;
        }
        let since = self.last_moved()?.elapsed();
        (SHOWN.checked_sub(since)).or_else(|| (SHOWN + FADE).checked_sub(since))
    }

    fn fullscreen(&self) -> bool {
        full(&status())
    }

    /// The video over the whole monitor, which the inlay fills, mpv
    /// keeping its shape between black bars, and while the pointer moved
    /// lately, its controls over its bottom on a dark shade, in white
    /// whatever the scheme.
    fn draw_fullscreen(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let status = status();
        let Status::Playing(p) = &status else {
            return;
        };
        if !full(&status) {
            return;
        }
        self.filled.set(Some(rect));
        let now = Instant::now();
        if pointer != self.pointer.replace(pointer) && pointer.is_some() {
            self.moved.set(Some(now));
        }
        let layout = self.full_layout(rect);
        if let (Some(drag), Some(at)) = (self.drag.get(), pointer) {
            self.follow(drag, at, &layout);
        }
        let [r0, r1] = rect;
        let cutout = Cutout {
            p0: r0,
            p1: r1,
            radii: [0.0; 4],
        };
        scene.cut_out(p.id, cutout);
        let state = &p.state;
        let shown = self.controls_shown(now);
        let white = Rgba::from_rgb(255, 255, 255, 1.0);
        let light = Theme {
            on_surface: white,
            surface: Rgba::from_rgb(0, 0, 0, 1.0),
            light: false,
            ..pen.theme.clone()
        };
        let mut pen = Pen {
            fonts: &mut *pen.fonts,
            theme: &light,
            scale: pen.scale,
            now: pen.now,
            controls: pen.controls,
            icons: pen.icons.clone(),
            shadow: pen.shadow,
            place: pen.place,
            pulse: pen.pulse,
        };
        let mut s = Sheet::new(scene, &mut pen, r0, self.size, 1.0);
        draw_mark(&mut s, state, rect);
        if shown <= 0.0 {
            return;
        }
        s.fade = shown;
        let top = r1.y - s.g(FULL_SHADE);
        let shade = [Point::new(r0.x, top), r1];
        let before = sheet::clip(s.scene, shade, [0.0, s.g(FULL_FADE), 0.0, 0.0]);
        s.scene.push(Rect {
            p0: shade[0],
            p1: shade[1],
            color: Rgba::from_rgb(0, 0, 0, 0.8 * shown),
        });
        s.scene.set_window(before);
        let lit = pointer.and_then(|at| layout.on_controls(at));
        self.draw_controls(&mut s, &layout, state, lit);
        let [_, last] = layout.buttons[Control::ALL.len() - 1];
        let x = last.x + s.g(BUTTON_GAP * 2.0);
        let room = layout.speaker[0].x - s.g(BUTTON_GAP * 2.0) - x;
        let size = s.g(TITLE_SIZE);
        let line = s.pen.fit_in(Family::Sans, &time_line(state), room, size);
        let at = Point::new(x, s.pen.capitals(layout.time, size));
        let ink = s.ink(0.85);
        s.pen.write(s.scene, &line, at, Align::Start, size, ink);
    }

    /// The controls over its bottom, while they show, do what they do on
    /// the card; anywhere else, the press is on the video.
    fn press_fullscreen(&self, at: Point, button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let status = status();
        let (Some(state), Some(filled)) = (controlled(&status), self.filled.get()) else {
            return Pressed::Nothing;
        };
        let now = Instant::now();
        let shown = self.controls_shown(now) > 0.0;
        self.moved.set(Some(now));
        let on = (self.full_layout(filled).on_controls(at))
            .filter(|_| shown)
            .filter(|hit| !matches!(hit, Hit::Timeline(_)) || state.length.is_some());
        self.press_on(on.unwrap_or(Hit::Video), state);
        Pressed::Redraw
    }

    fn leave_fullscreen(&self) {
        set_fullscreen(false);
        self.filled.set(None);
    }

    fn facts(&self, _now: &Zoned) -> Option<Facts> {
        let mark = Mark::Symbol(Symbol::Film);
        let status = status();
        Some(match (&status, note(&status)) {
            (Status::Playing(p), _) if p.state.error.is_none() => {
                let tone = if p.state.paused || p.state.ended {
                    Tone::Faint
                } else {
                    Tone::Accent
                };
                Facts::lead(mark, tone, "Video", title(&p.state)).fact(
                    Mark::Dot,
                    Tone::Second,
                    "Time",
                    time(&p.state),
                )
            }
            (_, Some(note)) if !matches!(status, Status::Idle) => {
                Facts::lead(mark, Tone::Alert, "Video", note)
            }
            _ => Facts::lead(mark, Tone::Faint, "Video", "nothing playing"),
        })
    }
}
