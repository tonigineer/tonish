//! The video on the bar: a screen with a play mark, lit while a video
//! plays, and a card that plays it. The card's top is the video, 16:9, cut
//! out of the card so that the inlay under it, which mpv draws into, shows
//! through; under it, the title and the time. A click on the video pauses
//! or resumes it. `tonish msg video play <link>` starts one, and closing
//! the card leaves its sound playing. With nothing playing and
//! `video.login` set, the box shows your YouTube recommendations as rows,
//! which a click plays.
//!
//! The video shows through the card only once the card is fully open: the
//! inlay is square to the monitor and knows nothing of the card's shape,
//! so while the card grows, folds or moves to another widget, a dark box
//! stands in for it, which the popup draws.

mod feed;
mod mpv;
mod painter;
mod player;
#[cfg(test)]
pub(crate) mod stand_in;
#[cfg(test)]
mod tests;
mod thumbs;

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jiff::Zoned;
use renderer::{Bitmap, Circle, Cutout, Point, Rgba, RoundedRect, Scene};

use super::hover::{Mark, Tone};
use super::sheet::{self, INSET, Scroll, Sheet};
use super::{Align, Facts, Fit, Pen, Pressed, Widget};
use crate::config::VideoSettings;
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::units::{play_speed, playtime};
use feed::{Entry, Feed};

pub(crate) use feed::refresh;
#[cfg(test)]
pub(crate) use player::Playing;
pub(crate) use player::{
    SPEEDS, State, Status, card_closed, faster, painter, pause, play, seek, slower, sound_only,
    speed, status, stop, toggle_pause, volume,
};
use player::{mute, seek_to, toggle_mute};

pub const NAME: &str = "video";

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
/// At the shipped size, across: a button's width and the room between two;
/// and from the right, the volume's track at its longest, which a narrow
/// card shortens to the room the buttons' slots leave it, the room before
/// it, and the speaker's square before that, as the sound's panel has it.
const BUTTON_WIDE: f32 = 40.0;
const BUTTON_GAP: f32 = 6.0;
/// The buttons' slots along the row, which the volume starts after: two
/// more than [`Control::ALL`] fills, kept free for a fullscreen button, so
/// that the volume's track keeps its length on a narrow card once it is
/// there.
const SLOTS: f32 = 4.0;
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
/// The row's height, at the shipped size, which a notch of the wheel
/// scrolls.
const ROW: f32 = THUMB.1 + 2.0 * ROW_GAP;
/// How far the rows fade at the box's top and bottom, where more lie
/// beyond, at the shipped size.
const EDGE: f32 = 14.0;

/// The buttons under the video, left to right.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Control {
    /// Pauses or resumes, or plays it again from its start at its end.
    Toggle,
    Stop,
}

impl Control {
    const ALL: [Control; 2] = [Control::Toggle, Control::Stop];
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
    /// A track's ends across and its middle down, as `looks::slider` draws
    /// it.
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

impl Layout {
    /// What `at` is on, of the controls and the video.
    fn hit(&self, at: Point) -> Option<Hit> {
        if sheet::inside(self.screen, at) {
            return Some(Hit::Video);
        }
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

/// The share of the way along `track` that `at` is, if it is on the
/// track: within a slider's height of its middle, and a knob's half past
/// either end, which a press there takes to the end.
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

/// The share of the way along `track` that `at` is, wherever it is: a
/// held track follows the pointer anywhere, and stops at its ends.
fn along_held(([x0, x1], _): ([f32; 2], f32), at: Point) -> f32 {
    ((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0)
}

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
    /// Set at the card's first draw with nothing playing since it opened,
    /// which loads the recommendations, if they are due to.
    opened: Cell<bool>,
    /// How far the recommendations are scrolled.
    scroll: Scroll,
    /// The track a press holds, until the release.
    drag: Cell<Option<Drag>>,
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
            opened: Cell::new(false),
            scroll: Scroll::default(),
            drag: Cell::new(None),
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
        let x = |v: f32| p0.x + self.g(v);
        let down = |v: f32| v1.y + self.g(v);
        let middle = down(BUTTONS);
        let buttons = std::array::from_fn(|i| {
            let left = INSET + i as f32 * (BUTTON_WIDE + BUTTON_GAP);
            let top = middle - crate::looks::CHOICE / 2.0;
            [
                Point::new(x(left), top),
                Point::new(x(left + BUTTON_WIDE), top + crate::looks::CHOICE),
            ]
        });
        let buttons_end = INSET + SLOTS * BUTTON_WIDE + (SLOTS - 1.0) * BUTTON_GAP;
        let room = self.width() - INSET - buttons_end - 2.0 * VOLUME_GAP - SPEAKER;
        let volume = self.width() - INSET - VOLUME.min(room);
        let speaker = volume - VOLUME_GAP - SPEAKER;
        let side = self.g(SPEAKER);
        let lines = p0.y + self.g(self.lines());
        Layout {
            screen,
            timeline: ([v0.x, v1.x], down(TIMELINE)),
            buttons,
            speaker: [
                Point::new(x(speaker), middle - side / 2.0),
                Point::new(x(speaker) + side, middle + side / 2.0),
            ],
            volume: ([x(volume), x(self.width() - INSET)], middle),
            title: lines + self.g(TITLE),
            time: lines + self.g(TIME),
        }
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

    /// The recommendations in the box, scrolled, the row `lit` under the
    /// pointer.
    fn draw_rows(&self, s: &mut Sheet, entries: &[Entry], lit: Option<usize>) {
        let view = self.feed_height();
        let content = entries.len() as f32 * ROW;
        let scroll = self.scrolled(entries.len());
        sheet::draw_list(s, INSET, (content, view), scroll, (EDGE, EDGE), |s| {
            for (i, entry) in entries.iter().enumerate() {
                let top = INSET + i as f32 * ROW - scroll;
                if top > INSET + view || top + ROW < INSET {
                    continue;
                }
                draw_row(s, entry, top, lit == Some(i));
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
        for (&control, &[b0, b1]) in Control::ALL.iter().zip(&layout.buttons) {
            let symbol = match control {
                Control::Toggle if state.ended => Symbol::Restart,
                Control::Toggle if state.paused => Symbol::Play,
                Control::Toggle => Symbol::Pause,
                Control::Stop => Symbol::Stop,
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

    /// The video's corners: the card's, less its inset, so that the two
    /// curves run alike, but never squarer than a tile's.
    fn corners(&self) -> f32 {
        (self.radius - self.g(INSET)).max(self.g(TILE_RADIUS))
    }
}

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

/// What the line under "Recommended" says: how many and when they
/// loaded, as `30 videos · loaded 18:52`, or that they load, or why they
/// didn't.
fn feed_line(feed: &Feed) -> String {
    match feed {
        Feed::Unloaded | Feed::Loading { .. } => "loading…".into(),
        Feed::Ready(l) => {
            let count = l.entries.len();
            let videos = if count == 1 { "video" } else { "videos" };
            format!("{count} {videos} · loaded {}", l.at.strftime("%H:%M"))
        }
        Feed::Failed { reason, .. } => format!("could not load: {reason}"),
        Feed::NoYtDlp => String::new(),
    }
}

/// A recommendation's row, from `top` down the card at the shipped size:
/// its thumbnail, or a tile until it is there, its length on it, and
/// beside it its title on two lines at the most and its channel; lit
/// under the pointer.
fn draw_row(s: &mut Sheet, entry: &Entry, top: f32, lit: bool) {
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

/// Its time and length, as `1:42 / 6:05`, or its time alone before mpv
/// knows the length, as of a stream.
fn time(state: &State) -> String {
    let at = playtime(state.position as u64);
    match state.length {
        Some(length) => format!("{at} / {}", playtime(length as u64)),
        None => at,
    }
}

/// What a key does while the card holds the keyboard and a video plays, as
/// players have them: Space pauses and resumes it, the arrows seek 5 s and
/// turn the volume by 5, m mutes it, and < and > play it a step slower and
/// faster. Returns whether it took the key, which Escape never is, so that
/// it closes the card as it does every card.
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
        if feeds && !self.opened.replace(true) {
            feed::opened(&self.settings.login);
        }
        let feed = feeds.then(feed::feed);
        let controls = controlled(&status).is_some();
        let layout = self.layout(rect, controls);
        if let (Some(drag), Some(at)) = (self.drag.get(), pointer) {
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
                let entries = feed.entries();
                let lit = pointer.and_then(|at| self.row_at(at, rect, entries.len()));
                self.draw_rows(&mut s, entries, lit);
            }
            (Status::Playing(p), None) if fade >= 1.0 => {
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
        // Over the video, which shows under the card's surface: what a
        // click on it does, the pause's two bars or, at its end, the arrow
        // round that plays it again.
        if let Status::Playing(p) = &status
            && note.is_none()
            && (p.state.paused || p.state.ended)
        {
            let middle = Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0);
            s.scene.push(Circle {
                center: middle,
                r: s.g(24.0),
                color: Rgba::from_rgb(0, 0, 0, 0.55 * fade),
            });
            let white = Rgba::from_rgb(255, 255, 255, 0.92 * fade);
            if p.state.ended {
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

    /// With the recommendations, the refresh button loads them again, and
    /// a row plays its video; with a video, a click on it pauses or resumes
    /// it, and its controls do what they say: a press on a track sets it
    /// there, and holds it until the release.
    fn press_panel(&self, at: Point, rect: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let status = status();
        if self.feeds(&status) {
            if self.on_refresh(at, rect) {
                refresh(&self.settings.login);
                return Pressed::Redraw;
            }
            let feed = feed::feed();
            let entries = feed.entries();
            return match self.row_at(at, rect, entries.len()) {
                Some(i) => {
                    play(&entries[i].link, &self.settings);
                    Pressed::Redraw
                }
                None => Pressed::Nothing,
            };
        }
        let Some(state) = controlled(&status) else {
            return Pressed::Nothing;
        };
        if !self.pressable_with(&status, at, rect) {
            return Pressed::Nothing;
        }
        match self.layout(rect, true).hit(at) {
            Some(Hit::Video) => toggle_pause(),
            Some(Hit::Timeline(share)) => {
                seek_to(f64::from(share), true);
                self.drag.set(Some(Drag::Timeline(share)));
            }
            Some(Hit::Button(Control::Toggle)) => toggle_pause(),
            Some(Hit::Button(Control::Stop)) => stop(),
            Some(Hit::Speaker) => mute(!state.muted),
            Some(Hit::Volume(share)) => {
                volume(whole(share));
                self.drag.set(Some(Drag::Volume(share)));
            }
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, rect: [Point; 2]) -> bool {
        let status = status();
        if self.feeds(&status) {
            let count = feed::feed().entries().len();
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
        self.drag.set(None);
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
            return match self.layout(rect, true).hit(at) {
                Some(Hit::Timeline(_)) => seek(notches * NUDGE).is_some(),
                Some(Hit::Speaker | Hit::Volume(_)) => {
                    volume(state.volume + notches * VOLUME_STEP).is_some()
                }
                _ => false,
            };
        }
        if !self.feeds(&status) {
            return false;
        }
        let count = feed::feed().entries().len();
        let most = (count as f32 * ROW - self.feed_height()).max(0.0);
        let to = (self.scroll.to.get() + steps * ROW).clamp(0.0, most);
        if to == self.scroll.to.get() {
            return false;
        }
        self.scroll.glide(to);
        true
    }

    fn panel_moving(&self) -> bool {
        self.scroll.glides()
    }

    /// A video the card closed on before it showed plays its sound alone,
    /// as one that showed does. The recommendations load again at the next
    /// opening, if they are due to, from their top, and their thumbnails'
    /// pixmaps go.
    fn panel_closed(&self) {
        card_closed();
        self.drag.set(None);
        self.opened.set(false);
        self.scroll.reset();
        thumbs::forget();
    }

    /// The player's thread and the feed's tell the shell when what the card
    /// shows changes.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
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
