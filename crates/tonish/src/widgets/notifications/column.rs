//! The notifications as they come out of the bar: one column hanging from
//! the bar's inner edge under the bell, a section for each, the newest at
//! the top, on a single badge joined to the bar by concave corners, as a
//! hover hangs. A new one swells in at the top and pushes the others down,
//! and one that goes closes up as the rest move in after it. Past
//! `notifications.shown`, the oldest wait under the others, out of sight,
//! and a pill says how many.
//!
//! The shell decides where the column hangs, when a section comes and
//! goes, and lists its surface; this module lays the sections out, moves
//! them, draws them and finds what a point is on, from one layout, so that
//! what is drawn and what a press finds can't drift apart.

use std::time::{Duration, Instant};

use engine::{Anchor, Layer, Side, SurfaceSpec};
use renderer::{Bitmap, Point, Rgba, RoundedRect, Scene};

use super::server::{Notification, Picture, Timeout, Urgency};
use super::time_left::{self, Bottom, Card, Corner, Fill};
use super::{TRACK, draw_icon, initial};
use crate::config::{
    Animation, Config, Motion, NotificationsEdge, NotificationsFrom, NotificationsTimeLeft, Paint,
    Shadow,
};
use crate::fonts::{self, Family, Fonts};
use crate::hang::Edges;
use crate::icons::symbols::Symbol;
use crate::icons::{self, Icon};
use crate::landing;
use crate::liquid::badge::{self, Badge, into_edge};
use crate::liquid::{self, Bar, Edge, ISLAND_SHOWS};
use crate::motion::{Spring, smoothstep};
use crate::units::ago;
use crate::widgets::hover::DROP_TEXT;
use crate::widgets::sheet::{clip, draw_meter};
use crate::widgets::{Align, Pen, grown};

/// A section at the shipped text size: the room in from the column's
/// sides; the room above the head and under the last row; the head's
/// height, which is its icon's side, and the room under it; the app's
/// name's size; and the summary's and the body's size and line.
const PAD: f32 = 14.0;
const TOP: f32 = 12.0;
pub(super) const BOTTOM: f32 = 12.0;
const HEAD: f32 = 16.0;
const UNDER_HEAD: f32 = 7.0;
const NAME: f32 = 10.5;
const SUMMARY: (f32, f32) = (12.5, 18.0);
const BODY: (f32, f32) = (11.5, 16.0);
/// The picture's side and the room between it and the text.
const PICTURE: f32 = 52.0;
const PICTURE_GAP: f32 = 12.0;
/// The progress's room above it and its thickness, and the actions' room
/// above them, their height and the room between two. Past the most, the
/// app's other actions are on the bell's panel alone.
const PROGRESS: (f32, f32) = (10.0, 4.0);
const ACTIONS: (f32, f32, f32) = (10.0, 26.0, 6.0);
const MOST_ACTIONS: usize = 3;
/// The ×'s side, and the "+N more" pill's row and the pill's height.
const CLOSE: f32 = 14.0;
const MORE: (f32, f32) = (34.0, 22.0);
/// At the shipped size, the room between the column and the cards it moves
/// out of the way of.
const APART: f32 = 8.0;
/// How long the column stays once the pointer has left it, at least.
pub(crate) const LINGER: Duration = Duration::from_secs(1);
/// How much of the last section still out has yet to fold as the bar it is
/// the island of starts to draw back: the bar takes over from the fold
/// while it still moves, as one motion, rather than starting from rest once
/// the section has gone. The section narrows with the bar, which it hangs
/// from all of, so no corner of it shows beside the bar's ends.
const DRAWS_BACK: f32 = 0.25;
/// Over how much of the bar's draw back into its own length its widgets
/// fade in on the column, from the island's growth at which they start to
/// that at which they show in full: over most of the motion, so that they
/// come back with the bar rather than once it has stopped.
const SHOWS_BAR: (f32, f32) = (0.1, 0.85);
/// How far, in tonish's pixels, where its stack is to start may move
/// without the column's lift setting out for it: less than the bar's edge
/// moves as it lands on whole pixels at any `scale`.
const LIFT_STILL: f32 = 0.01;

/// What the column's shape and timing come from, as the settings of the
/// monitor it shows on have them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    /// The bar's text size, which the column grows with.
    em: f32,
    /// Its far corners and the concave ones it hangs from the bar with, as
    /// the hovers' badges have them, so that every badge hangs alike.
    radius: f32,
    inverse: f32,
    /// The bar's line, which runs on round it, and its colour.
    border: f32,
    border_color: Paint,
    /// `scale`, at which its surface lands.
    zoom: f32,
    timeout: Duration,
    shown: usize,
    popout: Motion,
    fold: Motion,
    /// The bar's growth into it, where it is the bar's island, on the
    /// motion a panel's island takes.
    reaching: Motion,
    /// Its width at the shipped text size.
    across: f32,
    /// The most lines of a body that show.
    lines: usize,
    pictures: bool,
    time_left: NotificationsTimeLeft,
    /// The shadow the bar and the panels cast, which the column casts too,
    /// and its surface makes room for.
    shadow: Shadow,
}

impl Look {
    /// Its motion is `anim`'s, the motion its monitor plays, rather than
    /// `c.animation`'s: the game mode may play the settings' springs
    /// faster or not at all.
    pub(crate) fn new(c: &Config, anim: &Animation) -> Self {
        Self {
            em: c.font.size,
            radius: c.hover.radius,
            inverse: c.hover.inverse_radius,
            border: c.border,
            border_color: c.border_color,
            zoom: c.scale,
            timeout: Duration::from_secs_f32(c.notifications.timeout),
            shown: c.notifications.shown as usize,
            popout: anim.popout,
            fold: anim.fold,
            reaching: anim.paced(liquid::REACHING),
            across: c.notifications.width,
            lines: c.notifications.lines as usize,
            pictures: c.notifications.pictures,
            time_left: c.notifications.time_left,
            shadow: c.shadow,
        }
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.em, v)
    }

    /// The column's width, in tonish's pixels.
    pub(crate) fn width(&self) -> f32 {
        self.g(self.across)
    }

    /// Its corners and line round what it holds, uncut: a column only a few
    /// pixels out has them cut to its depth ([`Hang::edges`]).
    fn edges(&self) -> Edges {
        Edges {
            radii: [self.radius; 4],
            inverse_radius: self.inverse,
            border: self.border,
            border_color: self.border_color,
        }
    }

    /// How far past its sides along the bar it takes room, as
    /// [`badge::beside`] has it, with its concave corners as large as they
    /// get.
    fn beside(&self) -> f32 {
        badge::beside(&self.edges().outside())
    }
}

/// What a point on the column is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    Close(u32),
    /// An action's button, by its place among the notification's actions.
    Action(u32, usize),
    Section(u32),
    More,
}

/// A notification's section, laid out once, as it came or changed, at the
/// size it shows at, so that its text never reflows as it moves.
#[derive(Clone, Debug)]
struct Section {
    note: Notification,
    summary: String,
    body: Vec<String>,
    height: f32,
    /// How much of it shows, from 0 to 1 and past while it overshoots.
    spring: Spring,
    /// When its time is up, `None` for never.
    until: Option<Instant>,
    /// How long it shows in all, for its time's line.
    lasts: Option<Duration>,
    /// It goes for good, rather than waiting under the others.
    going: bool,
}

/// The column, from the moment the first notification comes out until the
/// last has gone back into the bar.
#[derive(Clone, Debug)]
pub(crate) struct Column {
    pub(crate) output: engine::OutputId,
    /// Newest first.
    sections: Vec<Section>,
    /// How much of the "+N more" pill shows.
    more: Spring,
    /// How far the bar it hangs from has grown into it, from the bar's ends
    /// at 0 to its sides at 1, where it is the bar's island
    /// ([`Hang::island`]): out while a section is, and back once the last
    /// has closed up.
    island: Spring,
    /// Whether it is the bar's island where it hangs now, as the shell
    /// tells it.
    islands: bool,
    /// Whether the bar it hangs from is hidden, as the shell tells it: it
    /// slides out of the monitor's edge with what it holds on it then,
    /// since nothing of the bar shows for it to drop out of.
    slides: bool,
    /// How far from the monitor's edge its stack starts, across, as
    /// [`Hang::reach`] has it, and where its motion there set out from. It
    /// moves on the fold motion as the bar it hangs from hides or comes out,
    /// between the bar's place and the monitor's edge, rather than in one
    /// frame as the bar's surface changes. None until the shell first tells
    /// it where.
    lift: Option<(Spring, f32)>,
    look: Look,
    /// Since when the pointer has been on the column, which holds every
    /// section, and where it is.
    held: Option<Instant>,
    pub(crate) pointer: Option<(f32, f32)>,
    /// When its last frame was drawn, while it moves.
    drawn: Option<Instant>,
    /// How deep its surface was last made, and over which places of its
    /// lift, which [`Column::resized`] tells a change of.
    listed: (f32, Option<(f32, f32)>),
    /// How far it moves out of the way of the open cards that cover its
    /// place, as [`Hang::below`] takes it, which the shell sets together
    /// with a new surface.
    pub(crate) below: Option<f32>,
}

impl Column {
    pub(crate) fn new(output: engine::OutputId, look: Look) -> Self {
        Self {
            output,
            sections: Vec::new(),
            more: Spring::new(0.0),
            island: Spring::new(0.0),
            islands: false,
            slides: false,
            lift: None,
            look,
            held: None,
            pointer: None,
            drawn: None,
            listed: (0.0, None),
            below: None,
        }
    }

    /// Holding notification `n` alone, come out at `now`, for the settings'
    /// preview, which plays the settings' own springs. Its monitor is none
    /// of the shell's, so it must never reach the shell's column.
    pub(crate) fn example(
        n: Notification,
        config: &Config,
        fonts: &mut Fonts,
        now: Instant,
    ) -> Self {
        let mut column = Column::new(engine::OutputId(0), Look::new(config, &config.animation));
        column.come(n, fonts, now);
        column
    }

    pub(crate) fn look(&self) -> &Look {
        &self.look
    }

    /// The column as `look` has it, after a change of the settings: every
    /// section laid out again with `fonts` where it shows already, and as
    /// many out as it says. Their times go on as they were.
    pub(crate) fn relook(&mut self, look: Look, fonts: &mut Fonts) {
        if look == self.look {
            return;
        }
        self.look = look;
        for s in &mut self.sections {
            (s.summary, s.body, s.height) = lay_out(&s.note, &self.look, fonts);
        }
        self.arrange();
    }

    pub(crate) fn has(&self, id: u32) -> bool {
        self.sections.iter().any(|s| s.note.id == id && !s.going)
    }

    /// Notification `n` comes out at the top, or where its section shows
    /// already, as when it replaces an earlier one, it changes in place and
    /// its time starts again. `fonts` are the bar's, which lay it out.
    pub(crate) fn come(&mut self, n: Notification, fonts: &mut Fonts, now: Instant) {
        let lasts = match n.timeout {
            Timeout::Server => Some(self.look.timeout),
            Timeout::After(d) => Some(d),
            Timeout::Never => None,
        };
        let (summary, body, height) = lay_out(&n, &self.look, fonts);
        let until = lasts.map(|d| now + d);
        match (self.sections.iter_mut()).find(|s| s.note.id == n.id && !s.going) {
            Some(s) => {
                (s.note, s.summary, s.body, s.height) = (n, summary, body, height);
                (s.until, s.lasts) = (until, lasts);
            }
            None => self.sections.insert(
                0,
                Section {
                    note: n,
                    summary,
                    body,
                    height,
                    spring: Spring::new(0.0),
                    until,
                    lasts,
                    going: false,
                },
            ),
        }
        self.arrange();
    }

    /// Section `id` closes up and goes.
    pub(crate) fn go(&mut self, id: u32) {
        for s in self.sections.iter_mut().filter(|s| s.note.id == id) {
            s.going = true;
        }
        self.arrange();
    }

    /// Every section goes, as when the bell's panel opens. Returns their
    /// ids, for the history.
    pub(crate) fn go_all(&mut self) -> Vec<u32> {
        let ids = self.ids();
        for s in &mut self.sections {
            s.going = true;
        }
        self.arrange();
        ids
    }

    /// The notifications on the column, the waiting ones too.
    pub(crate) fn ids(&self) -> Vec<u32> {
        (self.sections.iter())
            .filter(|s| !s.going)
            .map(|s| s.note.id)
            .collect()
    }

    /// The newest `shown` that stay come out, and the rest wait, out of
    /// sight, with the pill for them.
    fn arrange(&mut self) {
        let (popout, fold) = (self.look.popout, self.look.fold);
        let aim = |spring: &mut Spring, out: bool| {
            let (target, m) = if out { (1.0, popout) } else { (0.0, fold) };
            if spring.target != target {
                spring.aim(target, m.stiffness, m.damping);
            }
        };
        let mut shown = 0;
        let mut waiting = 0;
        for s in &mut self.sections {
            let out = !s.going && shown < self.look.shown;
            if !s.going {
                if out {
                    shown += 1;
                } else {
                    waiting += 1;
                }
            }
            aim(&mut s.spring, out);
        }
        aim(&mut self.more, waiting > 0);
    }

    /// How many wait under those that show.
    fn waiting(&self) -> usize {
        let staying = self.sections.iter().filter(|s| !s.going).count();
        staying.saturating_sub(self.look.shown)
    }

    /// The sections whose time is up at `now`, which go, unless the
    /// pointer holds them. Returns their ids, for the history.
    pub(crate) fn expire(&mut self, now: Instant) -> Vec<u32> {
        if self.held.is_some() {
            return Vec::new();
        }
        let ended: Vec<u32> = (self.sections.iter())
            .filter(|s| !s.going && s.until.is_some_and(|u| u <= now))
            .map(|s| s.note.id)
            .collect();
        for &id in &ended {
            self.go(id);
        }
        ended
    }

    /// When a section's time is next up, while nothing holds them.
    pub(crate) fn due(&self) -> Option<Instant> {
        if self.held.is_some() {
            return None;
        }
        (self.sections.iter())
            .filter(|s| !s.going)
            .filter_map(|s| s.until)
            .min()
    }

    /// The pointer is on the column at `at`, and holds every section.
    pub(crate) fn hold(&mut self, at: (f32, f32), now: Instant) {
        self.pointer = Some(at);
        self.held.get_or_insert(now);
    }

    /// The pointer left it: each section's time goes on from where it was
    /// held, and lasts [`LINGER`] more at least, so that the column doesn't
    /// fold the moment the pointer is off it.
    pub(crate) fn release(&mut self, now: Instant) {
        self.pointer = None;
        let Some(since) = self.held.take() else {
            return;
        };
        let held = now.saturating_duration_since(since);
        for s in &mut self.sections {
            if let Some(u) = &mut s.until {
                *u = (*u + held).max(now + LINGER);
            }
        }
    }

    /// Whether its depth at rest changed since this was last asked, for
    /// its surface to change with it.
    pub(crate) fn resized(&mut self) -> bool {
        let listed = (self.rest(), self.lift_span());
        listed != std::mem::replace(&mut self.listed, listed)
    }

    /// Whether it hangs as the bar's island now, as [`Hang::island`] has
    /// it where the shell hangs it.
    pub(crate) fn islands(&mut self, island: bool) {
        self.islands = island;
    }

    /// Whether the bar it is the island of grows into it, or has, for the
    /// shell to leave the bar to it.
    pub(crate) fn grows_bar(&self) -> bool {
        self.islands && self.island.target > 0.0
    }

    /// Whether the bar it hangs from is hidden, which it slides out of the
    /// monitor's edge for.
    pub(crate) fn bar_hidden(&mut self, hidden: bool) {
        self.slides = hidden;
    }

    /// From 0 to 1, how far it hides what the bar it is the island of
    /// holds, as a panel's island does ([`liquid::Card::hides_bar`]): out
    /// as the bar grows into it, gone by the time its sections' text shows
    /// at [`ISLAND_SHOWS`], since the column takes the bar's row and the
    /// two would be written over each other; and back over its draw back
    /// into the bar ([`SHOWS_BAR`]), so that the bar's own first frame
    /// after the hand-back shows what the column's last did. Gone at once
    /// on the column's first frame, the widgets would leave an empty bar.
    pub(crate) fn hides_bar(&self) -> f32 {
        if !self.islands {
            return 0.0;
        }
        match self.island.target > 0.0 {
            true => smoothstep(0.0, ISLAND_SHOWS, self.island.value),
            false => smoothstep(SHOWS_BAR.0, SHOWS_BAR.1, self.island.value),
        }
    }

    /// Its stack is to start where `hang`, where the shell hangs it now,
    /// has it ([`Hang::reach`]): there at once the first time, and on the
    /// fold motion from where it is after that. Moved out of the way of a
    /// card, it hangs free, and comes back to the bar at once, as it went.
    pub(crate) fn lift_to(&mut self, hang: &Hang) {
        if !hang.lifts() {
            self.lift = None;
            return;
        }
        let (fold, reach) = (self.look.fold, hang.reach());
        match &mut self.lift {
            None => self.lift = Some((Spring::new(reach), reach)),
            // The bar's edge lands on whole pixels, and a place that moved
            // by less than that is no motion.
            Some((spring, from)) if (spring.target - reach).abs() > LIFT_STILL => {
                *from = spring.value;
                spring.aim(reach, fold.stiffness, fold.damping);
            }
            Some(_) => {}
        }
    }

    /// Whether its lift is headed elsewhere than where `hang` has its stack
    /// start, which a frame of its own sets it out for.
    pub(crate) fn lifts_elsewhere(&self, hang: &Hang) -> bool {
        let reach = hang.reach();
        hang.lifts()
            && (self.lift.as_ref())
                .is_some_and(|(spring, _)| (spring.target - reach).abs() > LIFT_STILL)
    }

    /// Between where its lift set out from and where it is headed, while it
    /// moves, and where it rests otherwise: every place its stack starts at
    /// until the lift has settled, which its surface covers.
    fn lift_span(&self) -> Option<(f32, f32)> {
        let (spring, from) = self.lift.as_ref()?;
        let to = spring.target;
        Some(match spring.settled() {
            true => (to, to),
            false => (from.min(to), from.max(to)),
        })
    }

    /// `hang` with its stack where the lift has it now: within the places
    /// its surface covers, through which a fold that swings past where it
    /// is headed would push it.
    pub(crate) fn lifted(&self, hang: Hang) -> Hang {
        let (Some((spring, _)), Some((lo, hi))) = (&self.lift, self.lift_span()) else {
            return hang;
        };
        if !hang.lifts() {
            return hang;
        }
        hang.reaching(spring.value.clamp(lo, hi))
    }

    /// Steps it to `time`, the time of the frame it is drawn in. Sections
    /// that have folded go. The bar it is the island of grows into it
    /// while any section stays, and draws back over the last of the fold of
    /// the last to go ([`DRAWS_BACK`]), on the motion the sections fold on:
    /// waiting for the section's spring to settle, it would hold an empty
    /// island out. Drawn back, only a section that stays brings it out again, and
    /// not one ringing about its fold. With the bar hidden, nothing of the
    /// bar shows to grow or draw back: the column is the bar's island at
    /// once, and stops being one once nothing of it is out.
    pub(crate) fn step(&mut self, time: Instant) {
        let dt = (self.drawn).map_or(1.0 / 60.0, |t| time.duration_since(t).as_secs_f32());
        for s in &mut self.sections {
            s.spring.step(dt);
        }
        self.more.step(dt);
        if let Some((spring, _)) = &mut self.lift {
            spring.step(dt);
        }
        // Gone once it has folded, rather than once its spring has settled:
        // the fold may ring about 0, and grown back past it, the section
        // would stand as an empty sliver under the bar.
        self.sections.retain(|s| {
            !(s.going && s.spring.target == 0.0 && (s.spring.settled() || s.spring.value <= 0.0))
        });
        let staying = self.sections.iter().any(|s| !s.going) || self.more.target > 0.0;
        let back = if self.slides { 0.0 } else { DRAWS_BACK };
        let deep = self.sections.iter().any(|s| s.spring.value > back) || self.more.value > back;
        let out = self.islands && (staying || self.island.target > 0.0 && deep);
        let (target, m) = match out {
            true => (1.0, self.look.reaching),
            false => (0.0, self.look.fold),
        };
        if self.slides {
            self.island = Spring::new(target);
        } else if self.island.target != target {
            self.island.aim(target, m.stiffness, m.damping);
        }
        self.island.step(dt);
        self.drawn = self.moving().then_some(time);
    }

    /// Whether a section moves, or the bar grows into it or draws back, for
    /// its frames.
    pub(crate) fn moving(&self) -> bool {
        self.sections.iter().any(|s| !s.spring.settled())
            || !self.more.settled()
            || !self.island.settled()
            || (self.lift.as_ref()).is_some_and(|(spring, _)| !spring.settled())
    }

    /// Whether a section shows its time draining, which takes frames of
    /// its own, fewer than a motion does.
    pub(crate) fn draining(&self) -> bool {
        self.look.time_left.show
            && self.held.is_none()
            && (self.sections.iter()).any(|s| s.lasts.is_some() && s.spring.value > 0.0)
    }

    /// Along the bar `bar` that it is the island of, hanging as `hang`
    /// says and `deep` down its stack, where the bar's ends are now, and
    /// how round its corners there on its edge: its ends go from its own to
    /// the column's sides with its line as far as the bar has grown into
    /// it, and the column, as long, hangs from all of it. Its corners square
    /// off as the column comes out past them, as the corners of a panel's
    /// island go from the bar's to the panel's: round over a column that
    /// hangs from all of the bar, they would leave a notch beside it.
    fn grown(&self, hang: &Hang, bar: &Bar, deep: f32) -> ((f32, f32), (f32, f32)) {
        let (s, w, b) = (hang.start, self.look.width(), self.look.border);
        let k = self.island.value.clamp(0.0, 1.0);
        let mix = |a: f32, z: f32| a + (z - a) * k;
        let corner = |r: f32| {
            if r > 0.0 {
                r * smoothstep(r, 0.0, deep)
            } else {
                0.0
            }
        };
        (
            (mix(bar.ends.0, s - b), mix(bar.ends.1, s + w + b)),
            (corner(bar.rounded.0), corner(bar.rounded.1)),
        )
    }

    /// Back in the bar, and the bar back to its own length, for its
    /// surface to go: once the bar has drawn back as far as its own length,
    /// rather than once its spring has settled, which rings for most of a
    /// second about a length the bar's own surface draws alike.
    pub(crate) fn gone(&self) -> bool {
        self.sections.is_empty()
            && self.more.settled()
            && self.more.target == 0.0
            && (self.island.settled() || self.island.value <= 0.0)
            && self.island.target == 0.0
    }

    /// How deep the column is at rest, as its surface is: every section
    /// that shows or moves, at its whole height, so that the surface grows
    /// before a section swells in, and shrinks once one has closed up,
    /// never while a frame shows it moving.
    pub(crate) fn rest(&self) -> f32 {
        let shows = |s: &Spring| s.target > 0.0 || s.value > 0.0;
        let sections: f32 = (self.sections.iter())
            .filter(|s| shows(&s.spring))
            .map(|s| s.height)
            .sum();
        sections
            + if shows(&self.more) {
                self.look.g(MORE.0)
            } else {
                0.0
            }
    }

    /// How deep it is now, as its sections have come out.
    fn depth(&self) -> f32 {
        let sections: f32 = (self.sections.iter())
            .map(|s| s.height * s.spring.value.max(0.0))
            .sum();
        sections + self.look.g(MORE.0) * self.more.value.max(0.0)
    }
}

/// What the shell's tests read of the column and do to it.
#[cfg(test)]
impl Column {
    /// Every section's time `by` sooner, as though that long had gone by.
    pub(crate) fn age(&mut self, by: Duration) {
        for u in self.sections.iter_mut().filter_map(|s| s.until.as_mut()) {
            *u -= by;
        }
    }

    /// How far the bar it is the island of has grown into it, and how far
    /// it is headed.
    pub(crate) fn grown_into(&self) -> (f32, f32) {
        (self.island.value, self.island.target)
    }

    /// How far the deepest section on its way out is still out.
    pub(crate) fn going_out(&self) -> Option<f32> {
        (self.sections.iter())
            .filter(|s| s.going)
            .map(|s| s.spring.value)
            .reduce(f32::max)
    }

    /// What the sections that stay say, the waiting ones too, from the
    /// top.
    pub(crate) fn summaries(&self) -> Vec<&str> {
        (self.sections.iter())
            .filter(|s| !s.going)
            .map(|s| s.note.summary.as_str())
            .collect()
    }
}

/// A section's summary cut to its line, its body in lines, the last cut
/// where there is more, and its height, all at the size it shows at.
fn lay_out(n: &Notification, look: &Look, fonts: &mut Fonts) -> (String, Vec<String>, f32) {
    let g = |v| look.g(v);
    let (x0, x1) = text_across(n, look);
    let room = x1 - x0;
    let fit = |fonts: &mut Fonts, text: &str, size: f32| {
        fonts::fit(text, room, |t| fonts.measure(Family::Sans, t, size))
    };
    let summary = fit(fonts, &n.summary, g(SUMMARY.0));
    let size = g(BODY.0);
    let mut lines: Vec<String> = (n.body.lines())
        .filter(|l| !l.trim().is_empty())
        .flat_map(|l| fonts::wrap(l.trim(), room, |t| fonts.measure(Family::Sans, t, size)))
        .collect();
    let most = look.lines;
    if lines.len() > most {
        let rest = lines[most - 1..].join(" ");
        lines.truncate(most - 1);
        lines.push(fit(fonts, &rest, size));
    }
    let text = if summary.is_empty() { 0.0 } else { SUMMARY.1 } + lines.len() as f32 * BODY.1;
    let block = if picture(n, look).is_some() {
        text.max(PICTURE)
    } else {
        text
    };
    let mut h = TOP + HEAD + UNDER_HEAD + block + BOTTOM;
    if n.value.is_some() {
        h += PROGRESS.0 + PROGRESS.1;
    }
    if !n.actions.is_empty() {
        h += ACTIONS.0 + ACTIONS.1;
    }
    (summary, lines, g(h))
}

/// Where a section's text starts and ends across the column, after its
/// picture where it shows one.
fn text_across(n: &Notification, look: &Look) -> (f32, f32) {
    let start = if picture(n, look).is_some() {
        PAD + PICTURE + PICTURE_GAP
    } else {
        PAD
    };
    (look.g(start), look.g(look.across - PAD))
}

/// The picture notification `n` shows beside its text, none while the
/// settings show no pictures.
fn picture<'a>(n: &'a Notification, look: &Look) -> Option<&'a Picture> {
    n.picture.as_ref().filter(|_| look.pictures)
}

// ── Where it hangs ───────────────────────────────────────────────────────────

/// Where along an edge whose straight stretch is `(lo, hi)` the column
/// hangs round, as `from` says: under the bell, `bell` along the edge,
/// where the bar holds one, and else from the middle. [`Hang::round`] keeps
/// the column clear of the edge's ends, so an end stands for as near it as
/// the column comes.
pub(crate) fn along(from: NotificationsFrom, bell: Option<f32>, (lo, hi): (f32, f32)) -> f32 {
    match (from, bell) {
        (NotificationsFrom::Bell, Some(b)) => b,
        (NotificationsFrom::Bell | NotificationsFrom::Middle, _) => (lo + hi) / 2.0,
        (NotificationsFrom::Start, _) => lo,
        (NotificationsFrom::End, _) => hi,
    }
}

/// The side of the edge on which the column hangs from the side of the
/// monitor `edge` names, and none for the bar's.
pub(crate) fn side(edge: NotificationsEdge) -> Option<Side> {
    match edge {
        NotificationsEdge::Bar => None,
        NotificationsEdge::Top => Some(Side::Below),
        NotificationsEdge::Right => Some(Side::Left),
        NotificationsEdge::Bottom => Some(Side::Above),
        NotificationsEdge::Left => Some(Side::Right),
    }
}

/// Where the column hangs: from the bar's inner edge, starting `start`
/// along it. From a bar along the top or the bottom, its sections stack
/// away from the bar, the newest nearest it; from one down a side, they
/// stack down the monitor beside it. From the frame's inside edge or the
/// monitor's own, it hangs as from a bar on that side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hang {
    pub edge: Edge,
    pub start: f32,
    /// Below an open card rather than out of the bar: a box of its own,
    /// with no concave corners to join it to an edge it doesn't touch.
    pub free: bool,
    /// Across, where its stack starts from the edge, behind it where
    /// negative: at the bar's back as the bar's island, which it takes the
    /// place of, and at the monitor's edge once the bar has hidden
    /// ([`Hang::placed`]).
    pub top: f32,
    /// From an edge that isn't the bar's, the frame's inside edge or the
    /// monitor's own, which never moves: it is no bar's island there, and
    /// neither lifts nor slides as a bar hides.
    pub fixed: bool,
    /// The edge across the end of its own that it lies against, in the
    /// corner between the two, which it fills: it curves out into each
    /// where it leaves it, and only its corner toward the windows is round.
    pub corner: Option<Edge>,
}

impl Hang {
    /// From `edge`, round `middle` along it, as deep as `rest`: centred on
    /// it along a bar on the top, as far from the bar's ends as its concave
    /// corners need, or from the bar's middle where the bar is too short
    /// for that, though never past the monitor's sides; and down a bar on
    /// the side, its first head beside it.
    pub(crate) fn round(edge: Edge, middle: f32, look: &Look, rest: f32) -> Hang {
        let (lo, hi) = edge.straight;
        let inv = look.beside();
        let start = if matches!(edge.side, Side::Below | Side::Above) {
            let (w, half) = (look.width(), look.width() / 2.0);
            let (first, last) = (lo + half + inv, hi - half - inv);
            let along = if first <= last {
                middle.clamp(first, last)
            } else {
                (lo + hi) / 2.0
            };
            (along - half).clamp(inv, (edge.screen.0 - w - inv).max(inv))
        } else {
            let top = middle - look.g(TOP + HEAD / 2.0);
            top.clamp(lo + inv, (hi - inv - rest).max(lo + inv))
        };
        Hang {
            edge,
            start,
            free: false,
            top: 0.0,
            fixed: false,
            corner: None,
        }
    }

    /// As it hangs from an edge that isn't the bar's, and in the corner
    /// between it and `corner`, the edge across one of its ends, where it
    /// is given one: against that edge, rather than as far from the end as
    /// its concave corner would need. Down a side, it keeps out of the
    /// corner's curve, as it does beside a bar there.
    pub(crate) fn fixed(self, corner: Option<Edge>, look: &Look) -> Hang {
        let hang = Hang {
            fixed: true,
            ..self
        };
        let Some(c) = corner.filter(|_| self.flat()) else {
            return hang;
        };
        let (lo, hi) = self.edge.straight;
        let start = if c.edge > (lo + hi) / 2.0 {
            c.edge - look.width()
        } else {
            c.edge
        };
        Hang {
            start,
            corner: Some(c),
            ..hang
        }
    }

    /// The end of its edge at which it lies in the corner, 0 for its start,
    /// and the edge across it there.
    fn corner_end(&self) -> Option<(usize, Edge)> {
        let c = self.corner?;
        let (lo, hi) = self.edge.straight;
        Some((usize::from(c.edge > (lo + hi) / 2.0), c))
    }

    /// As it hangs with the bar out, or `hidden`: as the bar's island, its
    /// stack starts at the bar's back, in the bar's place, rather than under
    /// an empty band of the bar's row; with the bar hidden, at the monitor's
    /// edge, where nothing of the bar shows to hang from. A bar inside a
    /// frame hides into the frame's edge, which it hangs from as before.
    pub(crate) fn placed(self, look: &Look, hidden: bool) -> Hang {
        if !self.lifts() {
            return self;
        }
        let top = match self.edge.bar {
            Some(bar) if hidden && bar.casts => -self.behind(),
            _ if hidden => 0.0,
            _ => -self.island(look).map_or(0.0, |bar| bar.thickness),
        };
        Hang { top, ..self }
    }

    /// Whether its stack may start elsewhere than at the edge: out of a bar
    /// along the top or the bottom. Down a side, it runs along the bar.
    fn lifts(&self) -> bool {
        !self.free && !self.fixed && self.flat()
    }

    /// Across, how far the edge lies from the monitor's edge behind it.
    fn behind(&self) -> f32 {
        let (w, h) = self.edge.screen;
        ([(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].into_iter())
            .map(|p| -self.edge.local(p).1)
            .fold(0.0, f32::max)
    }

    /// Across, how far from the monitor's edge its stack starts, which
    /// [`Column::lift_to`] takes, measured from there rather than from the
    /// bar's edge, which moves in one frame as the bar's surface changes.
    pub(crate) fn reach(&self) -> f32 {
        self.behind() + self.top
    }

    /// With its stack starting `reach` from the monitor's edge.
    fn reaching(self, reach: f32) -> Hang {
        Hang {
            top: reach - self.behind(),
            ..self
        }
    }

    /// Moved `by` out of the way of the cards that hang where it would:
    /// along a bar on the top or bottom, out from the bar, under them and
    /// free of it; down a bar on the side, further down it, still out of
    /// it, since the column runs down such a bar as the cards do.
    pub(crate) fn below(self, by: f32) -> Hang {
        if self.flat() {
            let edge = Edge {
                overlap: 0.0,
                ..self.edge.moved(by)
            };
            Hang {
                edge,
                free: true,
                top: 0.0,
                corner: None,
                ..self
            }
        } else {
            Hang {
                start: self.start + by,
                ..self
            }
        }
    }

    /// How far it moves out of the way of `cards`, boxes on the monitor,
    /// `rest` deep, as [`Hang::below`] takes it: past the furthest that
    /// covers its place, and past any it would cover there. None where none
    /// covers it, or where it wouldn't fit past them, where it comes out
    /// over them as it would without them.
    pub(crate) fn out_of_way(&self, look: &Look, rest: f32, cards: &[[Point; 2]]) -> Option<f32> {
        let (flat, edge) = (self.flat(), &self.edge);
        // Each as the way the column moves, then the other way: across a
        // flat bar, along a side one.
        let ways = |[a, c]: [(f32, f32); 2]| if flat { [c, a] } else { [a, c] };
        let boxes: Vec<_> = (cards.iter())
            .map(|[p0, p1]| {
                let (a0, c0) = edge.local((p0.x, p0.y));
                let (a1, c1) = edge.local((p1.x, p1.y));
                ways([(a0.min(a1), a0.max(a1)), (c0.min(c1), c0.max(c1))])
            })
            .collect();
        // With its line round it, which it has all round once it is free.
        let (s, w, b) = (self.start, look.width(), look.border);
        let room = if flat {
            [(s - b, s + w + b), (-b, rest + b)]
        } else {
            [(s - b, s + rest + b), (-b, w + b)]
        };
        let [mut way, other] = ways(room);
        let start = way.0;
        let overlaps = |a: (f32, f32), b: (f32, f32)| a.0 < b.1 && b.0 < a.1;
        while let Some(far) = (boxes.iter())
            .filter(|[w, o]| overlaps(*w, way) && overlaps(*o, other))
            .map(|[w, _]| w.1)
            .reduce(f32::max)
        {
            let by = (far + look.g(APART) - way.0).round();
            way = (way.0 + by, way.1 + by);
        }
        // The monitor's far side across a flat bar; along a side one, the
        // end of its straight part, where the column's concave corner must
        // still fit.
        let end = if flat {
            let (w, h) = edge.screen;
            ([(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].into_iter())
                .map(|p| edge.local(p).1)
                .fold(0.0, f32::max)
        } else {
            edge.straight.1 - look.beside()
        };
        let by = way.0 - start;
        (by > 0.0 && way.1 <= end).then_some(by)
    }

    fn flat(&self) -> bool {
        matches!(self.edge.side, Side::Below | Side::Above)
    }

    /// The bar it hangs from, where the column is longer than it and the
    /// bar becomes the column, as it becomes a panel longer than it: hung
    /// from a bar along the top or the bottom, which the shell has the
    /// column draw in its place. Such a column hangs from the bar's middle
    /// already, as [`liquid::Look::bar_dock`] has the edge run straight
    /// along the column alone. Down a side, the column runs along the bar,
    /// and rarely past it.
    pub(crate) fn island(&self, look: &Look) -> Option<Bar> {
        let length = look.width() + 2.0 * look.border;
        (self.edge.bar).filter(|s| !self.free && self.flat() && s.overhang(length) > 0.0)
    }

    /// The column's box from `from` to `to` down its stack, across its
    /// width.
    fn stack(&self, look: &Look, from: f32, to: f32) -> [Point; 2] {
        let (s, w, t) = (self.start, look.width(), self.top);
        if self.flat() {
            self.edge.rect((s, t + from), (s + w, t + to))
        } else {
            self.edge.rect((s + from, 0.0), (s + to, w))
        }
    }

    /// Its corners and line round what it holds, cut to what a column
    /// `deep` down its stack has room for, so that a column only a few
    /// pixels out keeps its line round its corners rather than meeting in a
    /// spike. Down a side bar, they are cut to its length along the bar
    /// rather than to its width across, which is whole from the start, so
    /// that it comes out of nothing there too.
    fn edges(&self, look: &Look, deep: f32) -> Edges {
        look.edges().fit(deep, self.edge.side)
    }

    /// The badge `deep` down its stack, its line round its sections, with
    /// the corners `e` of the whole shape ([`Edges::outside`]). Its line
    /// at its far end is no wider than it is deep, so that nothing shows
    /// past the bar's line before a section has come out.
    fn badge(&self, look: &Look, deep: f32, e: &Edges) -> Badge {
        let (s, w, b) = (self.start, look.width(), e.border);
        if self.flat() {
            return Badge::lined(e, (s, s + w), 0.0, deep);
        }
        // Down a side bar, it comes out along the bar rather than across.
        let out = badge::out(deep, b);
        Badge {
            along: (s - b, s + out),
            across: (-into_edge(e.radii[0], b), w + b),
            radius: e.radii[0],
            blend: e.inverse_radius,
        }
    }

    /// In a corner, its box `deep` down its stack as a badge on each of the
    /// two edges it lies against, its own first, with the corners `e` of
    /// the whole shape ([`Edges::outside`]): one box, which reaches into
    /// both edges, so that the two badges together are the column melted
    /// into both, curving out into its own edge at its side and into the
    /// edge across at its far side. Each edge runs on straight past the
    /// corner, where a frame's turns in a curve the box takes the place of.
    fn joined(&self, look: &Look, deep: f32, e: &Edges) -> Option<[(Badge, Edge); 2]> {
        let (end, c) = self.corner_end()?;
        let (s, w, b) = (self.start, look.width(), e.border);
        let own = self.edge;
        let radius = e.radii[0];
        let out = badge::out(deep, b);
        // Into the edge across as deep as that one's line, which may be
        // wider than its own.
        let (into, into_c) = (into_edge(radius, b), into_edge(radius, b.max(c.overlap)));
        let past = own.screen.0 + own.screen.1;
        let (along, straight) = if end == 0 {
            (
                (c.edge - into_c, s + w + b),
                (c.edge - past, own.straight.1),
            )
        } else {
            ((s - b, c.edge + into_c), (own.straight.0, c.edge + past))
        };
        let blend = e.inverse_radius.min(out);
        let [p0, p1] = own.rect((along.0, -into), (along.1, out));
        let (u, v) = (c.local((p0.x, p0.y)), c.local((p1.x, p1.y)));
        let c_straight = if own.edge < (c.straight.0 + c.straight.1) / 2.0 {
            (own.edge - past, c.straight.1)
        } else {
            (c.straight.0, own.edge + past)
        };
        Some([
            (
                Badge {
                    along,
                    across: (-into, out),
                    radius,
                    blend,
                },
                Edge { straight, ..own },
            ),
            (
                Badge {
                    along: (u.0.min(v.0), u.0.max(v.0)),
                    across: (u.1.min(v.1), u.1.max(v.1)),
                    radius,
                    blend,
                },
                Edge {
                    straight: c_straight,
                    ..c
                },
            ),
        ])
    }

    /// The card round `fill`, with the corners `e` of the whole shape
    /// ([`Edges::outside`]), where its lower edge on the monitor is its
    /// own: along a bar on the top, its far side; down a side bar, its end,
    /// which curves out into the bar, as its far side does into the edge
    /// across a corner it lies in; free of the bar, wherever that is. Along
    /// a bar on the bottom, the bar lies under its lower edge.
    fn card(&self, fill: Fill, e: Edges) -> Option<Card> {
        if !self.owns_lower_edge() {
            return None;
        }
        let side = self.edge.side;
        let radii = fill.radii();
        let [left, right] = [Corner::Round(radii[3]), Corner::Round(radii[2])];
        let into = Corner::Into(e.inverse_radius + e.border);
        let corners = match (side, self.corner_end()) {
            _ if self.free => [left, right],
            (Side::Right, _) | (_, Some((0, _))) => [into, right],
            (Side::Left, _) | (_, Some(_)) => [left, into],
            _ => [left, right],
        };
        Some(Card { fill, corners })
    }

    /// Whether the column's lower edge on the monitor is its own, rather
    /// than the bar's, as it is along a bar on the bottom.
    fn owns_lower_edge(&self) -> bool {
        self.free || self.edge.side != Side::Above
    }

    /// The surface's box on the monitor, at the column's depth at rest:
    /// the column, its line round it, its concave corners beside it along
    /// the bar, and the bar's line it covers where they join.
    fn surface_box(&self, look: &Look, rest: f32) -> [Point; 2] {
        let (s, w, o) = (self.start, look.width(), self.edge.overlap);
        let (inv, b) = (look.beside(), look.border);
        // Its time's line may lie outside its fill, round its lower edge on
        // the monitor, as its own line does. Room for it anywhere else would
        // take the clicks of the window under the surface, and over the bar,
        // the bar's: down a side bar, the line ends at the bar.
        let past = time_left::outside(&look.time_left);
        let out = |by: f32, reaches: bool| if reaches { by.max(past) } else { by };
        // Free of the bar, its line runs across its top too. Taken back from
        // the bar's edge, it covers no line of the bar's there.
        let near = if self.top < 0.0 { 0.0 } else { o.max(b) };
        let t = self.top;
        let rect = if self.flat() {
            // Its lower edge: the near side over a bar on the bottom, the far
            // one under a bar on the top.
            let own = self.owns_lower_edge();
            let [near_side, far_side] = match self.edge.side {
                Side::Above => [own, false],
                _ => [false, own],
            };
            let beside = out(inv, own);
            // In a corner, it reaches over the line of the edge across it,
            // and its far side curves out into that edge.
            let (lo, hi, far) = match self.corner_end() {
                Some((0, c)) => (c.edge - c.overlap.max(b), s + w + beside, inv),
                Some((_, c)) => (s - beside, c.edge + c.overlap.max(b), inv),
                None => (s - beside, s + w + beside, b),
            };
            self.edge.rect(
                (lo, t - out(near, near_side)),
                (hi, t + rest + out(far, far_side)),
            )
        } else {
            self.edge.rect(
                (s - inv, -near),
                (s + rest + out(inv, true), w + out(b, true)),
            )
        };
        // As the bar's island, it draws the bar too, from its ends at rest to
        // the column's sides, and so covers the bar's box whatever the bar's
        // growth into it: no frame shows the surface resized as it grows.
        let rect = match self.island(look) {
            Some(bar) => {
                let curve = bar.hangs.map_or(0.0, |(_, r)| r) + 1.0;
                let back = back(&bar);
                let [q0, q1] = self
                    .edge
                    .rect((bar.ends.0 - curve, -back), (bar.ends.1 + curve, 0.0));
                let [p0, p1] = rect;
                [
                    Point::new(p0.x.min(q0.x), p0.y.min(q0.y)),
                    Point::new(p1.x.max(q1.x), p1.y.max(q1.y)),
                ]
            }
            // From the monitor's own edge, or in its corner, its line and
            // its box reach past the monitor, where no surface can.
            None => self.edge.clip(rect),
        };
        landing::covering(rect, look.zoom)
    }

    /// As the bar's island, the part of the surface's box `[p0, p1]` that
    /// lies over the bar, from the surface's back edge to the bar's edge and
    /// across the whole surface, from the box's corner, for the bar's
    /// surface under it to take the clicks there, as it does with no
    /// notification showing. Past the bar's ends, the windows under the
    /// strip take them. Rounded out as the box is, so that no row of the
    /// bar's edge lands on the column's side of it.
    fn through(&self, look: &Look, [p0, p1]: [Point; 2]) -> Option<(i32, i32, i32, i32)> {
        let back = back(&self.island(look)?);
        let [q0, q1] = landing::covering(self.edge.rect((0.0, -back), (0.0, 0.0)), look.zoom);
        let (y0, y1) = (q0.y.max(p0.y), q1.y.min(p1.y));
        Some((
            0,
            (y0 - p0.y) as i32,
            (p1.x - p0.x) as i32,
            (y1 - y0).max(0.0) as i32,
        ))
    }

    /// As it is on a surface whose top left is at `at` on the monitor and
    /// that is `size` large.
    fn on_surface(&self, at: Point, size: (f32, f32)) -> Hang {
        let (along, across) = if self.flat() {
            (at.x, at.y)
        } else {
            (at.y, at.x)
        };
        let e = &self.edge;
        Hang {
            edge: Edge {
                edge: e.edge - across,
                straight: (e.straight.0 - along, e.straight.1 - along),
                screen: size,
                bar: e.bar.map(|s| s.along(-along)),
                ..*e
            },
            start: self.start - along,
            corner: self.corner.map(|c| Edge {
                edge: c.edge - along,
                straight: (c.straight.0 - across, c.straight.1 - across),
                screen: size,
                ..c
            }),
            ..*self
        }
    }
}

/// How far back from its edge the surface reaches over the bar `bar` it is
/// the island of: to the bar's back and past it, and a pixel further.
fn back(bar: &Bar) -> f32 {
    bar.thickness + bar.past + 1.0
}

/// The column's surface on its monitor, hanging as `hang` says, as deep as
/// it is at rest. On the overlay layer, the one over a fullscreen window,
/// for the critical ones that come out over it.
pub(crate) fn surface(column: &Column, hang: &Hang) -> SurfaceSpec {
    let [p0, p1] = surface_box(column, hang);
    // In the bar's place, it holds its sections where the bar's widgets
    // were, and takes their clicks. Hidden, the bar's edge under it brings
    // the bar out still.
    let through = hang
        .through(&column.look, [p0, p1])
        .filter(|_| column.slides);
    let (anchor, margin) = (Anchor::TOP | Anchor::LEFT, (p0.y as i32, 0, 0, p0.x as i32));
    SurfaceSpec {
        name: "notifications",
        layer: Layer::Overlay,
        anchor,
        size: ((p1.x - p0.x) as u32, (p1.y - p0.y).max(1.0) as u32),
        exclusive: -1,
        margin,
        shade: column.look.shadow.band(anchor, margin),
        input: true,
        through,
        gpu: true,
        logical: false,
    }
}

/// The surface's box on the monitor, at the column's depth at rest, round
/// every place its lift takes its stack to before it settles, so that the
/// surface stays as it is while the lift moves.
fn surface_box(column: &Column, hang: &Hang) -> [Point; 2] {
    let (look, rest) = (&column.look, column.rest());
    let Some((lo, hi)) = column.lift_span().filter(|_| hang.lifts()) else {
        return hang.surface_box(look, rest);
    };
    let [a0, a1] = hang.reaching(lo).surface_box(look, rest);
    let [b0, b1] = hang.reaching(hi).surface_box(look, rest);
    [
        Point::new(a0.x.min(b0.x), a0.y.min(b0.y)),
        Point::new(a1.x.max(b1.x), a1.y.max(b1.y)),
    ]
}

/// `hang` on the column's surface, `size` large, from where the surface's
/// corner lands rather than where it was asked for: the bar's edge it hangs
/// from has landed already, and from the corner asked for, the column would
/// lie up to half a pixel off it, which would show a row of the bar's line
/// across the column at a `scale` such as 1.25.
fn local(column: &Column, hang: &Hang, size: (f32, f32)) -> Hang {
    hang.on_surface(origin(column, hang), size)
}

/// Where the top left of the column's surface lands on the monitor, as it
/// hangs as `hang` says.
pub(crate) fn origin(column: &Column, hang: &Hang) -> Point {
    let [p0, _] = surface_box(column, hang);
    landing::point(p0, column.look.zoom)
}

// ── Layout ───────────────────────────────────────────────────────────────────

/// Each section's place down the stack, as far as it has come out: its
/// top, and how much of it shows.
fn tops(column: &Column) -> Vec<(f32, f32)> {
    let mut y = 0.0;
    (column.sections.iter())
        .map(|s| {
            let shows = s.height * s.spring.value.max(0.0);
            let top = (y, shows);
            y += shows;
            top
        })
        .collect()
}

/// What a press does on section `s`, whose top left is at `p0`: by boxes,
/// the first that holds a point winning.
fn parts(s: &Section, look: &Look, p0: Point) -> Vec<(Hit, [Point; 2])> {
    let g = |v| look.g(v);
    let at = |x: f32, y: f32| Point::new(p0.x + x, p0.y + y);
    let id = s.note.id;
    let mut parts = Vec::new();
    let close = Point::new(
        p0.x + g(look.across - PAD - HEAD / 2.0),
        p0.y + g(TOP + HEAD / 2.0),
    );
    let reach = g(HEAD / 2.0 + 4.0);
    parts.push((
        Hit::Close(id),
        [
            Point::new(close.x - reach, close.y - reach),
            Point::new(close.x + reach, close.y + reach),
        ],
    ));
    for (i, [x0, x1]) in buttons(&s.note, look).into_iter().enumerate() {
        let y1 = s.height - g(BOTTOM);
        let y0 = y1 - g(ACTIONS.1);
        parts.push((Hit::Action(id, i), [at(x0, y0), at(x1, y1)]));
    }
    parts.push((Hit::Section(id), [p0, at(g(look.across), s.height)]));
    parts
}

/// The actions' buttons across the column, as wide as each other and
/// filling the row.
fn buttons(n: &Notification, look: &Look) -> Vec<[f32; 2]> {
    let count = n.actions.len().min(MOST_ACTIONS);
    if count == 0 {
        return Vec::new();
    }
    let g = |v| look.g(v);
    let gap = g(ACTIONS.2);
    let room = g(look.across - 2.0 * PAD) - gap * (count - 1) as f32;
    let w = room / count as f32;
    (0..count)
        .map(|i| {
            let x = g(PAD) + i as f32 * (w + gap);
            [x, x + w]
        })
        .collect()
}

/// What `at`, a point on the column's surface `size` large, is on.
pub(crate) fn hit(column: &Column, hang: &Hang, size: (f32, f32), at: (f32, f32)) -> Option<Hit> {
    hit_on(column, &local(column, hang, size), at)
}

/// As [`hit`], with `hang` as it is on the surface.
fn hit_on(column: &Column, hang: &Hang, at: (f32, f32)) -> Option<Hit> {
    let look = &column.look;
    let p = Point::new(at.0, at.1);
    let inside = |[a, b]: [Point; 2]| p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y;
    let mut y = 0.0;
    for (s, (top, shows)) in column.sections.iter().zip(tops(column)) {
        y = top + shows;
        if shows <= 0.0 || s.going {
            continue;
        }
        let [p0, _] = hang.stack(look, top, top + s.height);
        let window = hang.stack(look, top, top + shows);
        if !inside(window) {
            continue;
        }
        return (parts(s, look, p0).into_iter())
            .find(|&(_, r)| inside(r))
            .map(|(hit, _)| hit);
    }
    let more = hang.stack(look, y, y + look.g(MORE.0) * column.more.value.max(0.0));
    (column.waiting() > 0 && inside(more)).then_some(Hit::More)
}

// ── Drawing ──────────────────────────────────────────────────────────────────

/// The column as it is now, on its surface `size` large, in `fill`, the
/// colour of the bar it hangs from.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    column: &Column,
    hang: &Hang,
    size: (f32, f32),
    fill: Rgba,
    now: Instant,
) {
    draw_hung(scene, pen, column, &local(column, hang, size), fill, now);
}

/// As [`draw`], with `hang` where the column hangs on `scene`, as the
/// settings' preview draws it: the scene can't be moved, so the column is
/// given its place on it rather than drawn from its surface's corner.
pub(crate) fn draw_hung(
    scene: &mut Scene,
    pen: &mut Pen,
    column: &Column,
    hang: &Hang,
    fill: Rgba,
    now: Instant,
) {
    let look = &column.look;
    let hang = *hang;
    let deep = column.depth();
    // How far it reaches past the bar's edge, from a stack that may start
    // behind it.
    let past = deep + hang.top;
    let fitted = hang.edges(look, deep);
    let e = fitted.outside();
    let outline = e.line_color(pen.theme);
    // As the bar's island, the column is as long as the bar has grown into
    // it, and hangs from all of the bar's edge, which runs straight along it.
    // With the bar hidden, nothing of the bar shows to grow into it.
    let island = (hang.island(look))
        .filter(|_| !column.slides)
        .map(|bar| column.grown(&hang, &bar, past.max(0.0)));
    // Off the bar's edge, from the monitor's or on its way to or from it,
    // above or below the edge, it has nothing of the bar to curve into: its
    // card meets its top square, as a hover hung from the monitor's edge
    // does.
    let plain = island.is_none() && hang.top != 0.0;
    let edge = match island {
        Some((ends, rounded)) => Edge {
            straight: (ends.0 + rounded.0, ends.1 - rounded.1),
            // The bar's body reaches back as far as the column does, which
            // its lift takes past the bar's back as it comes from the
            // monitor's edge.
            bar: (hang.edge.bar).map(|bar| Bar {
                thickness: bar.thickness.max(-hang.top),
                ..bar
            }),
            ..hang.edge
        },
        None if plain => Edge {
            overlap: 0.0,
            bar: None,
            ..hang.edge.moved(hang.top)
        },
        None => hang.edge,
    };
    let joined = hang.joined(look, deep, &e);
    let edge = joined.map_or(edge, |[(_, own), _]| own);
    let card = if hang.free {
        // Touching no edge, it has its line all round, as a pinned panel has.
        let rect = hang.stack(look, 0.0, deep);
        let side = hang.edge.side;
        let grown = crate::hang::around(rect, e.border);
        if look.shadow.casts() {
            crate::hang::shadow(scene, grown, side, false, e, 0.0, &look.shadow);
        }
        crate::hang::draw(scene, grown, side, false, e, 0.0, fill, outline);
        Fill::Box {
            rect,
            radii: fitted.radii,
        }
    } else {
        let badge = match (island, joined) {
            // Hung from all of the bar, it has no concave corners into it.
            // The bar's body is its top as far as the bar's edge.
            (Some((ends, _)), _) => Badge {
                blend: 0.0,
                ..Badge::lined(&e, (ends.0 + e.border, ends.1 - e.border), 0.0, past)
            },
            (None, _) if plain => Badge {
                blend: 0.0,
                ..Badge::lined(&e, (hang.start, hang.start + look.width()), 0.0, deep)
            },
            (None, Some([(own, _), _])) => own,
            (None, None) => hang.badge(look, deep, &e),
        };
        let cover = -edge.overlap;
        match (island, joined) {
            (Some(bar), _) => draw_island(scene, look, &edge, bar, &badge, past, fill, outline),
            // Before it has depth, its line alone would stand as a strip
            // along the edge.
            (None, _) if plain && deep <= 0.0 => {}
            (None, Some(joined)) => draw_joined(scene, look, &joined, e.border, fill, outline),
            (None, None) => {
                badge.shadow(scene, &edge, &look.shadow);
                badge.draw(scene, &edge, e.border, cover, fill, outline);
            }
        }
        Fill::Badge {
            badge,
            edge,
            inset: e.border,
            cover,
        }
    };
    // What it holds, cut to it while the bar grows into it, narrower than
    // its sections.
    let narrowed = island.map(|(ends, _)| {
        let far = past + e.border + time_left::outside(&look.time_left);
        clip(
            scene,
            edge.rect((ends.0 + e.border, hang.top), (ends.1 - e.border, far)),
            [0.0; 4],
        )
    });
    let card = hang.card(card, e);
    let [_, end] = hang.stack(look, 0.0, deep);
    let tops = tops(column);
    let mut shown = (tops.iter().enumerate())
        .filter(|(_, (_, shows))| *shows > 0.0)
        .map(|(i, _)| i);
    // The section whose lower edge is the card's: up from a bar on the
    // bottom, the first; down the monitor, the last, unless the "+N more"
    // row lies under it.
    let lowest = if hang.edge.side == Side::Above {
        shown.next()
    } else if column.more.value <= 0.0 {
        shown.next_back()
    } else {
        None
    };
    let lit = (column.pointer).and_then(|at| hit_on(column, &hang, at));
    let clock = column.held.unwrap_or(now);
    let mut y = 0.0;
    for (i, (s, &(top, shows))) in column.sections.iter().zip(&tops).enumerate() {
        y = top + shows;
        // Sliding out of the monitor's edge, a section holds what it says
        // from its first frame, which moves with its far side, and fades
        // only as it slides back, with its depth: dropping out of the bar,
        // it shows what it says once it has dropped, where it rests.
        // In the bar's place, it shows what it says once the island has
        // grown part of the way, as a panel's island does, cut to the island
        // as that grows on: from the drop alone, the island would stand empty
        // at its full size.
        let dropped = smoothstep(DROP_TEXT.0, DROP_TEXT.1, s.spring.value);
        let (fade, slid) = match column.slides {
            true if s.spring.target > 0.0 => (1.0, s.height - shows),
            true => (s.spring.value.clamp(0.0, 1.0), s.height - shows),
            false if island.is_some() => {
                let own = if s.spring.target > 0.0 { 1.0 } else { dropped };
                let grown = smoothstep(ISLAND_SHOWS, 1.0, column.island.value);
                (own * grown, 0.0)
            }
            false => (dropped, 0.0),
        };
        if shows <= 0.0 || fade <= 0.0 {
            continue;
        }
        let window = hang.stack(look, top, top + shows);
        let [p0, _] = hang.stack(look, top - slid, top - slid + s.height);
        let before = clip(scene, window, [0.0; 4]);
        if i > 0 {
            rule(scene, pen, look, p0, fade);
        }
        draw_section(scene, pen, s, look, p0, fade, lit, clock);
        scene.set_window(before);
        let g = |v| look.g(v);
        let lower = p0.y + s.height;
        // As the lowest bounces out past its height, the card's lower edge
        // lies below its own, and its line runs along the card's. Closing
        // up, its own lies below the card's, out of its window.
        let free = card.filter(|_| lowest == Some(i) && lower <= end.y + 0.5);
        let place = time_left::Place {
            rect: [
                p0,
                Point::new(p0.x + g(look.across), free.map_or(lower, |_| end.y)),
            ],
            inset: (p0.x + g(PAD), p0.x + g(look.across - PAD)),
            window,
            em: look.em,
            bottom: free.map_or(Bottom::Inner, Bottom::Free),
        };
        draw_time_left(scene, pen, s, look, &place, fade, clock);
    }
    let waiting = column.waiting();
    let fade = smoothstep(DROP_TEXT.0, DROP_TEXT.1, column.more.value);
    if waiting > 0 && fade > 0.0 {
        let [p0, p1] = hang.stack(look, y, y + look.g(MORE.0));
        let shows = y + look.g(MORE.0) * column.more.value.max(0.0);
        let before = clip(scene, hang.stack(look, y, shows), [0.0; 4]);
        draw_more(
            scene,
            pen,
            look,
            [p0, p1],
            waiting,
            fade,
            lit == Some(Hit::More),
        );
        scene.set_window(before);
    }
    if let Some(before) = narrowed {
        scene.set_window(before);
    }
}

/// The bar it is the island of grown into the column, its ends and the
/// corners there as [`Column::grown`] has them in `bar`, and the column's
/// `badge`, `deep` down its stack, as one shape. Every shadow goes under
/// every line, and every line under every fill, so that no line crosses the
/// other's fill where they meet. Closed up, the column draws nothing of its
/// own: its sliver over the bar's line would show as a line of the bar's
/// colour under the bar's own.
#[allow(clippy::too_many_arguments)]
fn draw_island(
    scene: &mut Scene,
    look: &Look,
    edge: &Edge,
    bar: ((f32, f32), (f32, f32)),
    badge: &Badge,
    deep: f32,
    fill: Rgba,
    outline: Rgba,
) {
    let b = look.border;
    let Some(shapes) = liquid::bar_shapes(edge, bar, b, &look.shadow, fill, outline) else {
        return;
    };
    let shows = deep > 0.0;
    if let Some(shadow) = shapes.shadow {
        scene.shapes.push(shadow);
    }
    if shows {
        badge.shadow(scene, edge, &look.shadow);
    }
    scene.shapes.extend(shapes.line);
    if shows && b > 0.0 {
        scene.push(badge.liquid(edge, 0.0, -b, outline));
    }
    scene.shapes.extend(shapes.fill);
    if shows {
        scene.push(badge.liquid(edge, b, -edge.overlap, fill));
    }
}

/// The column in a corner, as [`Hang::joined`] has it on the two edges it
/// lies against, as one shape with both. Every shadow goes under every line,
/// and every line under every fill, as for the bar's island. Each badge is
/// cut at the other's edge, as deep into it as that badge shows there: past
/// it, its box and the concave corner at its hidden end would lie over what
/// the edge belongs to.
fn draw_joined(
    scene: &mut Scene,
    look: &Look,
    joined: &[(Badge, Edge); 2],
    line: f32,
    fill: Rgba,
    outline: Rgba,
) {
    let within = |scene: &mut Scene, other: &Edge, deep: f32| {
        let far = other.screen.0 + other.screen.1;
        clip(scene, other.rect((-far, -deep), (far, far)), [0.0; 4])
    };
    let others = [&joined[1].1, &joined[0].1];
    // Its own badge's alone: the two hold the same box, whose shadow both
    // would cast, one over the other.
    let (badge, edge) = &joined[0];
    let before = within(scene, others[0], 0.0);
    badge.shadow(scene, edge, &look.shadow);
    scene.set_window(before);
    if line > 0.0 {
        for ((badge, edge), other) in joined.iter().zip(others) {
            let before = within(scene, other, line);
            scene.push(badge.liquid(edge, 0.0, -line, outline));
            scene.set_window(before);
        }
    }
    // A pixel deeper into the other's edge than its shadow and its line are
    // cut, as far as its box runs straight there (`into_edge`). The cut is
    // antialiased, and falls inside a physical pixel wherever the column's
    // surface, on whole logical pixels with a band that rounds by itself,
    // lies off the frame's grid, as at a scale of 1.25: cut where they are,
    // the fill would cover a part of that pixel alone, and its shadow, its
    // line or what lies under the surface would show as a line along the
    // frame.
    for ((badge, edge), other) in joined.iter().zip(others) {
        let before = within(scene, other, other.overlap + 1.0);
        scene.push(badge.liquid(edge, line, -edge.overlap, fill));
        scene.set_window(before);
    }
}

/// The faint rule between two sections, across the top of the one at
/// `p0`.
fn rule(scene: &mut Scene, pen: &Pen, look: &Look, p0: Point, fade: f32) {
    let g = |v| look.g(v);
    scene.push(RoundedRect {
        p0: Point::new(p0.x + g(PAD), p0.y),
        p1: Point::new(p0.x + g(look.across - PAD), p0.y + 1.0),
        radii: [0.0; 4],
        color: pen.theme.on_surface.alpha(0.1 * fade),
    });
}

/// Section `s`, its top left corner at `p0`, as far as `fade` has brought
/// it in, with what the pointer is on lit, and its time as at `now`.
#[allow(clippy::too_many_arguments)]
fn draw_section(
    scene: &mut Scene,
    pen: &mut Pen,
    s: &Section,
    look: &Look,
    p0: Point,
    fade: f32,
    lit: Option<Hit>,
    now: Instant,
) {
    let t = pen.theme.clone();
    let g = |v| look.g(v);
    let at = |x: f32, y: f32| Point::new(p0.x + x, p0.y + y);
    let n = &s.note;
    let strength = strength(n, fade);
    let ink = |a: f32| t.on_surface.alpha(a * strength);

    let middle = g(TOP + HEAD / 2.0);
    let side = g(HEAD);
    let icon = [at(g(PAD), g(TOP)), at(g(PAD) + side, g(TOP) + side)];
    draw_icon(scene, pen, &n.icon, &n.app, icon, strength);
    let name_size = g(NAME);
    let x = g(PAD) + side + g(7.0);
    let when = format!(
        " · {}",
        ago(now.saturating_duration_since(n.came).as_secs())
    );
    let close_room = g(HEAD + 8.0);
    let room = g(look.across - PAD) - close_room - x - pen.width(&when, name_size);
    let app = pen.fit_in(Family::Sans, &n.app, room, name_size);
    let line = Point::new(p0.x + x, p0.y + middle - pen.capitals(0.0, name_size));
    pen.write(scene, &app, line, Align::Start, name_size, ink(0.62));
    let after = Point::new(line.x + pen.width(&app, name_size), line.y);
    pen.write(scene, &when, after, Align::Start, name_size, ink(0.42));
    let close = at(g(look.across - PAD - HEAD / 2.0), middle);
    let lit_close = lit == Some(Hit::Close(n.id));
    if lit_close {
        scene.push(renderer::Circle {
            center: close,
            r: g(HEAD / 2.0 + 2.0),
            color: ink(0.1),
        });
    }
    let close_ink = ink(if lit_close { 0.9 } else { 0.5 });
    pen.icon(scene, Symbol::Close, close, g(CLOSE), close_ink);

    let top = g(TOP + HEAD + UNDER_HEAD);
    let shown = picture(n, look);
    if let Some(picture) = shown {
        let rect = [at(g(PAD), top), at(g(PAD + PICTURE), top + g(PICTURE))];
        draw_picture(scene, pen, picture, &n.app, rect, strength);
    }
    let (x0, _) = text_across(n, look);
    let mut y = top;
    if !s.summary.is_empty() {
        let size = g(SUMMARY.0);
        let line = at(x0, y + g(SUMMARY.1) / 2.0);
        pen.write(scene, &s.summary, line, Align::Start, size, ink(0.95));
        y += g(SUMMARY.1);
    }
    for text in &s.body {
        let line = at(x0, y + g(BODY.1) / 2.0);
        pen.write(scene, text, line, Align::Start, g(BODY.0), ink(0.72));
        y += g(BODY.1);
    }
    let block = if shown.is_some() {
        (y - top).max(g(PICTURE))
    } else {
        y - top
    };
    let mut y = top + block;

    if let Some(share) = n.value {
        y += g(PROGRESS.0);
        let room = [at(g(PAD), y), at(g(look.across - PAD), y + g(PROGRESS.1))];
        draw_meter(
            scene,
            room,
            Some(share),
            ink(TRACK),
            t.primary.faded(strength),
        );
    }
    for (i, [x0, x1]) in buttons(n, look).into_iter().enumerate() {
        let y1 = s.height - g(BOTTOM);
        let rect = [at(x0, y1 - g(ACTIONS.1)), at(x1, y1)];
        let (_, label) = &n.actions[i];
        let lit = lit == Some(Hit::Action(n.id, i));
        draw_button(scene, pen, rect, label, g(10.5), lit, strength);
    }
}

/// How strong section `n` is drawn, as far as `fade` has brought it in:
/// low urgency is drawn faint rather than shorter lived.
fn strength(n: &Notification, fade: f32) -> f32 {
    fade * if n.urgency == Urgency::Low { 0.7 } else { 1.0 }
}

/// Along the lower edge of section `s`, at `place`: what is left of its
/// time at `now`, or for a critical one, its line full and still. One that
/// is not critical and stays until it is closed has none.
fn draw_time_left(
    scene: &mut Scene,
    pen: &Pen,
    s: &Section,
    look: &Look,
    place: &time_left::Place,
    fade: f32,
    now: Instant,
) {
    let n = &s.note;
    let share = if n.urgency == Urgency::Critical {
        None
    } else if let (Some(until), Some(lasts)) = (s.until, s.lasts) {
        let left = until.saturating_duration_since(now).as_secs_f32();
        Some((left / lasts.as_secs_f32().max(0.001)).clamp(0.0, 1.0))
    } else {
        return;
    };
    let strength = strength(n, fade);
    time_left::draw(scene, pen, &look.time_left, place, share, strength);
}

/// A picture in `rect`, at the size it shows at, or the app's initial
/// where it can't be read. One on its way leaves its room empty.
fn draw_picture(
    scene: &mut Scene,
    pen: &mut Pen,
    picture: &Picture,
    app: &str,
    rect: [Point; 2],
    fade: f32,
) {
    let px = ((rect[1].x - rect[0].x) * pen.scale).round() as u32;
    let pixmap = match picture {
        Picture::Pixels(p) => Some(p.scaled(px as usize)),
        Picture::Named(name) => match icons::icon(name, px) {
            Icon::Ready(p) => Some(p),
            Icon::Coming => return,
            Icon::Missing => None,
        },
    };
    match pixmap {
        Some(p) => scene.push(Bitmap::new(p, rect[0], pen.scale, fade)),
        None => initial(scene, pen, app, rect, fade),
    }
}

/// A button that does what `label` says, in `rect`, lit under the pointer.
fn draw_button(
    scene: &mut Scene,
    pen: &mut Pen,
    [p0, p1]: [Point; 2],
    label: &str,
    size: f32,
    lit: bool,
    fade: f32,
) {
    let ink = pen.theme.on_surface;
    let h = p1.y - p0.y;
    scene.push(RoundedRect {
        p0,
        p1,
        radii: [h * 0.35; 4],
        color: ink.alpha((if lit { 0.16 } else { 0.09 }) * fade),
    });
    let room = (p1.x - p0.x) - h * 0.6;
    let text = pen.fit_in(Family::Sans, label, room, size);
    let c = Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
    let at = Point::new(c.x, c.y - pen.capitals(0.0, size));
    pen.write(
        scene,
        &text,
        at,
        Align::Middle,
        size,
        ink.alpha(0.88 * fade),
    );
}

/// The pill that says how many wait under those that show, in the middle
/// of its row `[p0, p1]`.
fn draw_more(
    scene: &mut Scene,
    pen: &mut Pen,
    look: &Look,
    [p0, p1]: [Point; 2],
    waiting: usize,
    fade: f32,
    lit: bool,
) {
    let g = |v| look.g(v);
    let text = format!("+{waiting} more");
    let size = g(10.5);
    let w = pen.width(&text, size) + g(24.0);
    let h = g(MORE.1);
    let c = Point::new((p0.x + p1.x) / 2.0, p0.y + (p1.y - p0.y - g(6.0)) / 2.0);
    let ink = pen.theme.on_surface;
    scene.push(RoundedRect {
        p0: Point::new(c.x - w / 2.0, c.y - h / 2.0),
        p1: Point::new(c.x + w / 2.0, c.y + h / 2.0),
        radii: [h / 2.0; 4],
        color: ink.alpha((if lit { 0.14 } else { 0.08 }) * fade),
    });
    let at = Point::new(c.x, c.y - pen.capitals(0.0, size));
    pen.write(scene, &text, at, Align::Middle, size, ink.alpha(0.8 * fade));
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture as Snapshot;

    use super::*;
    use crate::config::{Drains, TimeLeft};
    use crate::icons::pixels::{Format, Pixels};
    use crate::icons::symbols::drawn;
    use crate::testing::{self, with_pen};
    use crate::theme::Theme;
    use crate::widgets::notifications::server::sample;

    /// The edge of a bar 44 high along the top of a monitor 1920 × 1080.
    fn bar() -> Edge {
        Edge {
            side: Side::Below,
            edge: 44.0,
            overlap: 0.0,
            screen: (1920.0, 1080.0),
            straight: (0.0, 1920.0),
            bar: None,
        }
    }

    /// Notification `id` from Mail, saying `summary`, which keeps to the
    /// server's timeout.
    fn note(id: u32, summary: &str) -> Notification {
        let mut n = sample("Mail", summary);
        n.id = id;
        n
    }

    /// Notification `id` as [`note`] has it, which stays until it is
    /// closed, so that no line of its time runs along its lower edge.
    fn staying(id: u32, summary: &str) -> Notification {
        let mut n = note(id, summary);
        n.timeout = Timeout::Never;
        n
    }

    /// The shipped settings, with the line round the bar `border` wide.
    fn bordered(border: f32) -> Config {
        Config {
            border,
            ..Config::default()
        }
    }

    /// [`column_in`] under the shipped settings.
    fn column(notes: Vec<Notification>) -> (Column, Hang) {
        column_in(&Config::default(), notes)
    }

    /// The column with `notes`, come out in turn, and at rest, hanging from
    /// the middle of the bar, under the settings `config`: it covers the
    /// bar's line where they join, as the shell hangs it.
    fn column_in(config: &Config, notes: Vec<Notification>) -> (Column, Hang) {
        let mut c = Column::new(engine::OutputId(1), Look::new(config, &config.animation));
        let now = Instant::now();
        with_pen(|pen| {
            for n in notes {
                c.come(n, pen.fonts, now);
            }
        });
        for i in 1..=120 {
            c.step(now + Duration::from_secs_f32(i as f32 / 60.0));
        }
        assert!(!c.moving());
        let bar = Edge {
            overlap: config.border.ceil(),
            ..bar()
        };
        let hang = Hang::round(bar, 960.0, &c.look, c.rest());
        (c, hang)
    }

    /// What the column draws on its surface, in `fill`, with the size of
    /// the surface and the icons drawn.
    fn painted(c: &Column, hang: &Hang, fill: Rgba) -> (Scene, (f32, f32), Vec<Symbol>) {
        let spec = surface(c, hang);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        with_pen(|pen| {
            let mut scene = Scene::new();
            let now = Instant::now();
            let ((), icons) = drawn(|| draw(&mut scene, pen, c, hang, size, fill, now));
            (scene, size, icons.iter().map(|i| i.symbol).collect())
        })
    }

    /// Section `i`'s top left corner on the surface `size` large.
    fn top_left(c: &Column, hang: &Hang, size: (f32, f32), i: usize) -> Point {
        let tops = tops(c);
        let (top, _) = tops[i];
        let [p0, _] = local(c, hang, size).stack(&c.look, top, top + c.sections[i].height);
        p0
    }

    /// The boxes of the lines of text, top to bottom, relative to `p0`.
    fn texts(scene: &Scene, p0: Point) -> Vec<[f32; 4]> {
        let mut boxes: Vec<[f32; 4]> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| {
                let [a, b] = s.bounds();
                [a.x - p0.x, a.y - p0.y, b.x - p0.x, b.y - p0.y]
            })
            .collect();
        boxes.sort_by(|a, b| (a[1] + a[3]).total_cmp(&(b[1] + b[3])));
        boxes
    }

    /// The middles down the section of its rows of text, each row's once.
    fn rows(boxes: &[[f32; 4]]) -> Vec<f32> {
        let mut rows: Vec<f32> = Vec::new();
        for b in boxes {
            let middle = (b[1] + b[3]) / 2.0;
            if rows.last().is_none_or(|&r| middle - r > 6.0) {
                rows.push(middle);
            }
        }
        rows
    }

    fn near(a: f32, b: f32, by: f32) -> bool {
        (a - b).abs() <= by
    }

    /// The colour at `at` on `p`, as straight RGB.
    fn pixel(p: &Snapshot, at: Point) -> [u8; 3] {
        let [r, g, b, _] = testing::at(&p.px, p.w as usize, (at.x as usize, at.y as usize));
        [r, g, b]
    }

    fn rgb(c: Rgba) -> [u8; 3] {
        [c.r, c.g, c.b]
    }

    /// A body longer than six lines of the column in any font a machine
    /// has.
    fn long() -> String {
        "words that run on ".repeat(40)
    }

    /// The head's row, the summary's, and the body in two lines, the last
    /// cut, all inside the section's sides; and the × at the head's end.
    #[test]
    fn a_section_shows_its_head_summary_and_two_lines() {
        let mut n = note(1, "Meeting moved");
        n.body = long();
        let (c, hang) = column(vec![n]);
        let (scene, size, icons) = painted(&c, &hang, Theme::builtin().surface);
        assert_eq!(icons, [Symbol::Close]);
        let p0 = top_left(&c, &hang, size, 0);
        let boxes = texts(&scene, p0);
        let rows = rows(&boxes);
        let body = TOP + HEAD + UNDER_HEAD + SUMMARY.1;
        let want = [
            TOP + HEAD / 2.0,
            body - SUMMARY.1 / 2.0,
            body + BODY.1 / 2.0,
            body + BODY.1 * 1.5,
        ];
        assert_eq!(rows.len(), want.len(), "{rows:?}");
        for (row, want) in rows.iter().zip(want) {
            assert!(near(*row, want, 3.0), "{rows:?}");
        }
        for b in &boxes {
            assert!(
                b[0] >= PAD - 1.0 && b[2] <= c.look.width() - PAD + 1.0,
                "{b:?}"
            );
        }
        let height = TOP + HEAD + UNDER_HEAD + SUMMARY.1 + 2.0 * BODY.1 + BOTTOM;
        assert_eq!(c.sections[0].height, height);
        assert_eq!(c.sections[0].body.len(), 2);
        assert!(c.sections[0].body[1].ends_with('…'));
    }

    /// At the text's start, as high as the picture at least, the text after
    /// it.
    #[test]
    fn a_picture_sits_beside_the_text() {
        let mut n = note(1, "Song");
        let bytes = vec![200; 4 * 4 * 4];
        n.picture = Some(Picture::Pixels(
            Pixels::new((4, 4), 16, Format::Rgba, bytes).unwrap(),
        ));
        let (c, hang) = column(vec![n]);
        let (scene, size, _) = painted(&c, &hang, Theme::builtin().surface);
        let p0 = top_left(&c, &hang, size, 0);
        let top = TOP + HEAD + UNDER_HEAD;
        let pictures: Vec<[Point; 2]> = (scene.shapes.iter())
            .filter(|s| s.pixels().is_some())
            .map(|s| s.bounds())
            .filter(|[a, b]| b.x - a.x > 40.0)
            .collect();
        assert_eq!(pictures.len(), 1);
        let [a, b] = pictures[0];
        assert!(
            near(a.x - p0.x, PAD, 0.5) && near(a.y - p0.y, top, 0.5),
            "{a:?}"
        );
        assert!(near(b.x - a.x, PICTURE, 1.0), "{a:?} {b:?}");
        let summary = texts(&scene, p0).into_iter().filter(|b| b[1] > top - 1.0);
        for b in summary {
            assert!(b[0] >= PAD + PICTURE + PICTURE_GAP - 1.0, "{b:?}");
        }
        assert_eq!(c.sections[0].height, top + PICTURE + BOTTOM);
    }

    /// As wide as each other across the section, under the text, each
    /// invoking its own action; three at most.
    #[test]
    fn actions_are_buttons_under_the_text() {
        let mut n = note(1, "Call");
        n.actions = vec![
            ("answer".into(), "Answer".into()),
            ("decline".into(), "Decline".into()),
        ];
        let (c, hang) = column(vec![n.clone()]);
        let (scene, size, _) = painted(&c, &hang, Theme::builtin().surface);
        let p0 = top_left(&c, &hang, size, 0);
        let fill = Theme::builtin().on_surface.alpha(0.09);
        let drawn: Vec<[Point; 2]> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_none() && s.color() == fill)
            .map(|s| s.bounds())
            .collect();
        assert_eq!(drawn.len(), 2);
        let text = TOP + HEAD + UNDER_HEAD + SUMMARY.1;
        assert!(drawn[0][0].y - p0.y >= text, "{drawn:?}");
        let widths: Vec<f32> = drawn.iter().map(|[a, b]| b.x - a.x).collect();
        assert!(near(widths[0], widths[1], 0.5), "{widths:?}");
        assert!(near(drawn[0][0].x - p0.x, PAD, 0.5));
        assert!(near(drawn[1][1].x - p0.x, c.look.width() - PAD, 0.5));
        for (i, [a, b]) in drawn.iter().enumerate() {
            let middle = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            assert_eq!(hit(&c, &hang, size, middle), Some(Hit::Action(1, i)));
        }
        n.actions = (0..5).map(|i| (format!("a{i}"), format!("A{i}"))).collect();
        assert_eq!(buttons(&n, &c.look).len(), MOST_ACTIONS);
    }

    /// Across the section under the text, filled as far as the value, in
    /// room of its own.
    #[test]
    fn a_value_draws_its_progress() {
        let theme = Theme::builtin();
        let section = |value: Option<f32>| {
            let mut n = note(1, "Download");
            (n.value, n.timeout) = (value, Timeout::Never);
            column(vec![n])
        };
        let (c, hang) = section(Some(0.6));
        let (scene, size, _) = painted(&c, &hang, theme.surface);
        let p0 = top_left(&c, &hang, size, 0);
        let y = p0.y + TOP + HEAD + UNDER_HEAD + SUMMARY.1 + PROGRESS.0 + PROGRESS.1 / 2.0;
        let p = Snapshot::paint(size, 1.0, &scene.shapes);
        let along = |share: f32| Point::new(p0.x + PAD + (c.look.width() - 2.0 * PAD) * share, y);
        let [low, mid, high] = [0.3, 0.5, 0.8].map(|share| pixel(&p, along(share)));
        assert_eq!((low, mid), (rgb(theme.primary), rgb(theme.primary)));
        assert_ne!(high, rgb(theme.primary));
        assert_ne!(high, rgb(theme.surface), "the track");
        let (plain, _) = section(None);
        let room = PROGRESS.0 + PROGRESS.1;
        assert_eq!(c.sections[0].height, plain.sections[0].height + room);
    }

    /// Along its lower edge, where another shows its time draining, and a
    /// section that stays shows neither.
    #[test]
    fn a_critical_section_has_its_line_in_the_error_colour() {
        let theme = Theme::builtin();
        let bottom = |urgency: Urgency, timeout: Timeout| {
            let mut n = note(1, "Disk full");
            (n.urgency, n.timeout) = (urgency, timeout);
            let (c, hang) = column(vec![n]);
            let (scene, size, _) = painted(&c, &hang, theme.surface);
            let p0 = top_left(&c, &hang, size, 0);
            let p = Snapshot::paint(size, 1.0, &scene.shapes);
            let y = p0.y + c.sections[0].height - 0.5;
            pixel(&p, Point::new(p0.x + PAD + 20.0, y))
        };
        assert_eq!(bottom(Urgency::Critical, Timeout::Never), rgb(theme.bad));
        let timed = bottom(Urgency::Normal, Timeout::Server);
        assert_ne!(timed, rgb(theme.bad));
        assert_ne!(timed, rgb(theme.surface), "its time's line");
        assert_eq!(bottom(Urgency::Normal, Timeout::Never), rgb(theme.surface));
    }

    /// The shipped settings with `change` made to the notifications'.
    fn with(change: impl FnOnce(&mut crate::config::NotificationsSettings)) -> Config {
        let mut config = Config::default();
        change(&mut config.notifications);
        config
    }

    /// As many pixels as `width` at the shipped text size, and as much
    /// wider as the text is larger; the text and the × run out to its side.
    #[test]
    fn the_column_is_as_wide_as_width_grown_by_the_text() {
        let config = with(|n| n.width = 520.0);
        let shipped = Config::default();
        assert_eq!(Look::new(&shipped, &shipped.animation).width(), 380.0);
        assert_eq!(Look::new(&config, &config.animation).width(), 520.0);
        let larger = Config {
            font: crate::config::Font {
                size: crate::fonts::SHIPPED * 1.5,
                ..config.font.clone()
            },
            ..config.clone()
        };
        assert_eq!(Look::new(&larger, &larger.animation).width(), 780.0);
        let mut n = note(1, "Meeting moved");
        n.body = long();
        let (c, hang) = column_in(&config, vec![n]);
        let (scene, size, _) = painted(&c, &hang, Theme::builtin().surface);
        let p0 = top_left(&c, &hang, size, 0);
        let right = (texts(&scene, p0).iter()).fold(0.0_f32, |r, b| r.max(b[2]));
        assert!(right > 380.0 && right <= 520.0 - PAD + 1.0, "{right}");
        let close = parts(&c.sections[0], &c.look, Point::new(0.0, 0.0))[0];
        assert_eq!(close.0, Hit::Close(1));
        assert!(near(close.1[1].x, 520.0 - PAD + 4.0, 1.0), "{close:?}");
    }

    /// The last cut short where the body runs on, and the section as deep
    /// as its lines.
    #[test]
    fn the_body_shows_lines_lines() {
        for lines in [1, 4, 6] {
            let config = with(|n| n.lines = lines as f32);
            let mut n = note(1, "Meeting moved");
            n.body = long();
            let (c, _) = column_in(&config, vec![n]);
            let s = &c.sections[0];
            assert_eq!(s.body.len(), lines);
            assert!(s.body[lines - 1].ends_with('…'), "{lines}");
            let text = SUMMARY.1 + lines as f32 * BODY.1;
            assert_eq!(s.height, TOP + HEAD + UNDER_HEAD + text + BOTTOM);
        }
    }

    /// Where the picture would have been, and the section no deeper than
    /// its text.
    #[test]
    fn without_pictures_the_text_takes_their_room() {
        let config = with(|n| n.pictures = false);
        let mut n = note(1, "Song");
        let bytes = vec![200; 4 * 4 * 4];
        n.picture = Some(Picture::Pixels(
            Pixels::new((4, 4), 16, Format::Rgba, bytes).unwrap(),
        ));
        let (c, hang) = column_in(&config, vec![n]);
        let (scene, size, _) = painted(&c, &hang, Theme::builtin().surface);
        let pictures = (scene.shapes.iter())
            .filter(|s| s.pixels().is_some())
            .filter(|s| s.bounds()[1].x - s.bounds()[0].x > 40.0);
        assert_eq!(pictures.count(), 0);
        let p0 = top_left(&c, &hang, size, 0);
        let start = (texts(&scene, p0).iter()).fold(f32::MAX, |l, b| l.min(b[0]));
        assert!(near(start, PAD, 1.0), "{start}");
        let top = TOP + HEAD + UNDER_HEAD;
        assert_eq!(c.sections[0].height, top + SUMMARY.1 + BOTTOM);
    }

    /// Along the lower edge of one that goes by itself, which then asks
    /// for no frames of its own; a critical one keeps its line.
    #[test]
    fn without_time_left_no_line_drains() {
        let theme = Theme::builtin();
        let config = with(|n| n.time_left.show = false);
        let bottom = |n: Notification| {
            let (c, hang) = column_in(&config, vec![n]);
            let (scene, size, _) = painted(&c, &hang, theme.surface);
            let p0 = top_left(&c, &hang, size, 0);
            let p = Snapshot::paint(size, 1.0, &scene.shapes);
            let y = p0.y + c.sections[0].height - 0.5;
            (pixel(&p, Point::new(p0.x + PAD + 20.0, y)), c.draining())
        };
        let timed = note(1, "Hi");
        assert_eq!(bottom(timed.clone()), (rgb(theme.surface), false));
        let mut critical = staying(1, "Disk full");
        critical.urgency = Urgency::Critical;
        assert_eq!(bottom(critical).0, rgb(theme.bad));
        let (c, _) = column(vec![timed]);
        assert!(c.draining(), "with the shipped settings");
    }

    /// From the middle of a bar shorter than the column, but no further
    /// out than the monitor's side, with room there for its concave corner.
    #[test]
    fn from_a_short_bar_at_the_monitor_s_side_the_column_stays_on_it() {
        let (c, _) = column(vec![note(1, "Hi")]);
        let (w, inv) = (c.look.width(), c.look.beside());
        let start = |straight: (f32, f32)| {
            let edge = Edge { straight, ..bar() };
            let middle = (straight.0 + straight.1) / 2.0;
            Hang::round(edge, middle, &c.look, c.rest()).start
        };
        assert_eq!(start((0.0, 200.0)), inv);
        assert_eq!(start((1720.0, 1920.0)), 1920.0 - w - inv);
        assert_eq!(start((860.0, 1060.0)), 960.0 - w / 2.0, "centred on it");
    }

    /// One shape in the bar's colour, from the bar's edge down, which
    /// curves into the edge beside it: filled along the edge just past
    /// its sides, and only its shadow further down.
    #[test]
    fn the_column_is_one_shape_with_the_bar() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, hang) = column(vec![note(1, "Hi"), note(2, "Again")]);
        let (scene, size, _) = painted(&c, &hang, fill);
        assert_eq!(
            (scene.shapes.iter()).filter(|s| s.color() == fill).count(),
            1
        );
        let p = Snapshot::paint(size, 1.0, &scene.shapes);
        let start = top_left(&c, &hang, size, 0).x;
        let inv = c.look.inverse;
        assert!(inv >= 4.0, "{inv}");
        let beside = start - inv / 4.0;
        assert_eq!(
            pixel(&p, Point::new(beside, 0.5)),
            rgb(fill),
            "joined to the bar"
        );
        let px = testing::at(&p.px, p.w as usize, (beside as usize, (inv + 2.0) as usize));
        assert!(testing::shaded(px), "beside the column: {px:?}");
        assert_eq!(pixel(&p, Point::new(start + 1.0, inv + 2.0)), rgb(fill));
        assert_eq!(size.1, c.rest().ceil());
    }

    // ── As the bar's island ──────────────────────────────────────────────────

    /// A bar 300 long in the middle of the top of the monitor, from 810 to
    /// 1110, 44 thick, on the monitor's edge with its back square there, and
    /// its corners on its edge rounded 12: shorter than the column at the
    /// shipped width.
    const SHORT: Bar = Bar {
        ends: (810.0, 1110.0),
        rounded: (12.0, 12.0),
        back: (0.0, 0.0),
        past: 0.0,
        thickness: 44.0,
        hangs: Some((44.0, 0.0)),
        curves: None,
        reach: (0.0, 0.0),
        sides: [None, None],
        casts: true,
    };

    /// As [`SHORT`], floating 8 off the monitor's top, with its back's
    /// corners rounded 12.
    const FLOATING: Bar = Bar {
        back: (12.0, 12.0),
        thickness: 36.0,
        hangs: None,
        ..SHORT
    };

    /// The column with `notes` as [`column_in`] has it under `config`,
    /// hanging from the middle of bar `s`, which has grown into it as far as
    /// `island`.
    fn islanded(config: &Config, notes: Vec<Notification>, s: Bar, island: f32) -> (Column, Hang) {
        let (mut c, hang) = column_in(config, notes);
        let edge = Edge {
            straight: s.straight(),
            bar: Some(s),
            ..hang.edge
        };
        c.island.value = island;
        let hang = Hang::round(edge, 960.0, &c.look, c.rest());
        (c, hang)
    }

    /// Its line included, as `bar_dock` measures a card: from a bar just
    /// shorter than that, and centred on the bar's middle.
    #[test]
    fn a_column_longer_than_its_bar_would_be_its_island() {
        let (c, hang) = islanded(&bordered(2.0), vec![staying(1, "Hi")], SHORT, 0.0);
        assert_eq!(hang.island(&c.look), Some(SHORT));
        assert_eq!(hang.start, 960.0 - c.look.width() / 2.0);
        let w = c.look.width();
        let just = Bar {
            ends: (960.0 - w / 2.0 - 1.0, 960.0 + w / 2.0 + 1.0),
            ..SHORT
        };
        let (c, hang) = islanded(&bordered(2.0), vec![staying(1, "Hi")], just, 0.0);
        assert_eq!(
            hang.island(&c.look),
            Some(just),
            "a bar shorter by its line"
        );
    }

    /// As long as the column with its line, or longer, the bar stays a bar.
    #[test]
    fn a_column_shorter_than_its_bar_is_no_island() {
        let (c, _) = column_in(&bordered(2.0), vec![staying(1, "Hi")]);
        let w = c.look.width();
        for ends in [
            (960.0 - w / 2.0 - 2.0, 960.0 + w / 2.0 + 2.0),
            (200.0, 1720.0),
        ] {
            let s = Bar { ends, ..SHORT };
            let (c, hang) = islanded(&bordered(2.0), vec![staying(1, "Hi")], s, 0.0);
            assert_eq!(hang.island(&c.look), None, "{ends:?}");
        }
    }

    /// Free of the bar below an open card, it is a box of its own.
    #[test]
    fn a_column_below_a_card_is_no_island() {
        let (c, hang) = islanded(&Config::default(), vec![staying(1, "Hi")], SHORT, 0.0);
        assert_eq!(hang.below(80.0).island(&c.look), None);
    }

    /// Down a side, it runs along the bar rather than past its ends.
    #[test]
    fn down_a_side_the_column_is_no_island() {
        let (c, top) = islanded(&Config::default(), vec![staying(1, "Hi")], SHORT, 0.0);
        let down = Edge {
            side: Side::Right,
            straight: (390.0, 690.0),
            ..top.edge
        };
        let side = Hang::round(down, 540.0, &c.look, c.rest());
        assert_eq!(side.island(&c.look), None);
    }

    /// Grown all the way, the fill runs from the monitor's top, where the
    /// bar's back is, down to the column, and from one of the column's sides
    /// to the other, beside the bar's ends too.
    #[test]
    fn as_the_island_the_column_reaches_back_over_the_whole_bar() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, hang) = islanded(&Config::default(), vec![staying(1, "Hi")], SHORT, 1.0);
        let (_, p, on) = picture(&c, &hang, fill, 1.0);
        let [(a0, a1), _] = reach(&c, &on);
        let moved = on.edge.straight.0 - hang.edge.straight.0;
        assert!(a0 + 20.0 < SHORT.ends.0 + moved && SHORT.ends.1 + moved < a1 - 20.0);
        for across in [-43.5, -22.0, -0.5, 0.5] {
            for along in [a0 + 1.0, (a0 + a1) / 2.0, a1 - 1.0] {
                let at = on.edge.at(along, across);
                assert_eq!(pixel(&p, at), rgb(fill), "{at:?}");
            }
        }
    }

    /// Halfway down the bar, its ends lie at the bar's own at 0, halfway to
    /// the column's sides at a half, and at those sides at 1.
    #[test]
    fn the_island_s_bar_ends_move_from_the_bar_s_to_the_column_s_sides() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        for k in [0.0, 0.5, 1.0] {
            let (c, hang) = islanded(&Config::default(), vec![staying(1, "Hi")], SHORT, k);
            let (_, p, on) = picture(&c, &hang, fill, 1.0);
            let moved = on.edge.straight.0 - hang.edge.straight.0;
            let (s, w) = (on.start, c.look.width());
            let mix = |a: f32, z: f32| a + (z - a) * k;
            let ends = (
                mix(SHORT.ends.0 + moved, s),
                mix(SHORT.ends.1 + moved, s + w),
            );
            for (inside, outside) in [(ends.0 + 2.0, ends.0 - 2.0), (ends.1 - 2.0, ends.1 + 2.0)] {
                let (i, o) = (on.edge.at(inside, -22.0), on.edge.at(outside, -22.0));
                assert_eq!(pixel(&p, i), rgb(fill), "{i:?} at {k}");
                assert_ne!(pixel(&p, o), rgb(fill), "{o:?} at {k}");
            }
        }
    }

    /// Grown all the way, the bar's back keeps its own corners, square on
    /// the monitor's edge and round where it floats, and the column's far
    /// side its own round ones.
    #[test]
    fn the_island_keeps_the_bar_s_back_corners_and_the_column_s_far_ones() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        for (s, round) in [(SHORT, false), (FLOATING, true)] {
            let (c, hang) = islanded(&Config::default(), vec![staying(1, "Hi")], s, 1.0);
            let (_, p, on) = picture(&c, &hang, fill, 1.0);
            let [(a0, a1), (_, c1)] = reach(&c, &on);
            let back = -s.thickness + 1.0;
            for along in [a0 + 1.0, a1 - 1.0] {
                let corner = pixel(&p, on.edge.at(along, back));
                assert_eq!(
                    corner == rgb(fill),
                    !round,
                    "back at {along}, round: {round}"
                );
                let far = on.edge.at(along, c1 - 1.0);
                assert_ne!(pixel(&p, far), rgb(fill), "{far:?}, round: {round}");
            }
            for at in [on.edge.at(a0 + 14.0, back), on.edge.at(a0 + 14.0, c1 - 1.0)] {
                assert_eq!(pixel(&p, at), rgb(fill), "{at:?}, round: {round}");
            }
        }
    }

    /// Down the bar's ends grown to the column's sides and on down the
    /// column's, outside the fill, and none between the bar and the column.
    #[test]
    fn with_a_border_the_line_runs_round_the_island() {
        let t = Theme::builtin();
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, hang) = islanded(&bordered(2.0), vec![staying(1, "Hi")], SHORT, 1.0);
        let (_, p, on) = picture(&c, &hang, fill, 1.0);
        let [(a0, a1), _] = reach(&c, &on);
        let mut sides = sides(&c, &on, false);
        sides.push((on.edge.at(a0 - 1.0, -22.0), on.edge.at(a0 + 1.0, -22.0)));
        sides.push((on.edge.at(a1 + 1.0, -22.0), on.edge.at(a1 - 1.0, -22.0)));
        for (line, inside) in sides {
            assert_eq!(pixel(&p, line), rgb(t.outline), "{line:?}");
            assert_eq!(pixel(&p, inside), rgb(fill), "{inside:?}");
        }
        for across in [-3.0, -1.5, -0.5, 0.5, 1.5, 3.0] {
            for along in [a0 + 3.0, (a0 + a1) / 2.0, a1 - 3.0] {
                let at = on.edge.at(along, across);
                assert_eq!(pixel(&p, at), rgb(fill), "{at:?}");
            }
        }
    }

    /// Its surface covers the bar's box and the column's at every step of
    /// the growth, at one size, so that no frame shows it resized.
    #[test]
    fn the_surface_keeps_its_size_while_the_island_grows() {
        let config = bordered(2.0);
        let (c, hang) = islanded(&config, vec![staying(1, "Hi")], SHORT, 0.0);
        let first = surface(&c, &hang);
        let [p0, p1] = hang.surface_box(&c.look, c.rest());
        assert!(p0.y <= 0.0, "{p0:?}");
        for i in 0..=10 {
            let k = i as f32 / 10.0;
            let (c, hang) = islanded(&config, vec![staying(1, "Hi")], SHORT, k);
            assert_eq!(surface(&c, &hang), first, "at {k}");
            let deep = c.depth();
            let ((e0, e1), _) = c.grown(&hang, &SHORT, deep);
            assert!(
                p0.x <= e0 && e1 <= p1.x,
                "{e0} to {e1} at {k}, in {p0:?} to {p1:?}"
            );
        }
    }

    /// With the bar hidden, over the bar's strip, from the surface's back
    /// edge to the bar's edge and across the whole surface, the bar's
    /// surface under it takes the clicks, which bring the bar out, along a
    /// bar on the top and on the bottom, while the column's own box keeps
    /// them. In the bar's place, the column takes them all.
    #[test]
    fn as_the_island_the_bar_s_strip_lets_clicks_through_only_while_the_bar_is_hidden() {
        let (mut c, top) = islanded(&Config::default(), vec![staying(1, "Hi")], SHORT, 1.0);
        assert_eq!(surface(&c, &top).through, None, "in the bar's place");
        c.slides = true;
        let bottom = Edge {
            side: Side::Above,
            edge: 1036.0,
            ..top.edge
        };
        let bottom = Hang::round(bottom, 960.0, &c.look, c.rest());
        for hang in [top, bottom] {
            let side = hang.edge.side;
            assert!(hang.island(&c.look).is_some(), "{side:?}");
            let spec = surface(&c, &hang);
            let (x, y, w, h) = spec.through.expect("a strip lets clicks through");
            assert_eq!((x, w), (0, spec.size.0 as i32), "{side:?}");
            let (m0, m1) = (spec.margin.0, spec.margin.0 + spec.size.1 as i32);
            let (h0, h1) = (m0 + y, m0 + y + h);
            match side {
                Side::Below => assert_eq!((h0, h1), (m0, 44), "{side:?}"),
                _ => assert_eq!((h0, h1), (1036, m1), "{side:?}"),
            }
            let [s0, s1] = hang.stack(&c.look, 0.0, c.depth());
            assert!(
                s1.y <= h0 as f32 || h1 as f32 <= s0.y,
                "{side:?}: the column from {s0:?} to {s1:?}, the strip from {h0} to {h1}"
            );
        }
    }

    /// With no island, the whole surface takes its clicks: hung from a bar
    /// longer than the column, down a side and free of the bar.
    #[test]
    fn no_island_lets_no_clicks_through() {
        let (c, hang) = column(vec![staying(1, "Hi")]);
        assert_eq!(surface(&c, &hang).through, None);
        let long = Bar {
            ends: (200.0, 1720.0),
            ..SHORT
        };
        let (c, hang) = islanded(&Config::default(), vec![staying(1, "Hi")], long, 0.0);
        assert_eq!(surface(&c, &hang).through, None, "a long bar");
        let (c, top) = islanded(&Config::default(), vec![staying(1, "Hi")], SHORT, 1.0);
        assert_eq!(surface(&c, &top.below(80.0)).through, None, "below a card");
        let down = Edge {
            side: Side::Right,
            straight: (390.0, 690.0),
            ..top.edge
        };
        let side = Hang::round(down, 540.0, &c.look, c.rest());
        assert_eq!(surface(&c, &side).through, None, "down a side");
    }

    // ── Its shadow ───────────────────────────────────────────────────────────

    /// All round its box, as far as the shipped shadow reaches, 7 to its
    /// sides and over it and 11 below, but toward the monitor's top no
    /// further than its margin there, under a bar 3 high.
    #[test]
    fn a_notification_s_band_lies_round_it_within_its_margins() {
        let (c, hang) = column(vec![note(1, "Hi")]);
        assert_eq!(surface(&c, &hang).shade, (7, 7, 11, 7));
        let low = Edge { edge: 3.0, ..bar() };
        let spec = surface(&c, &Hang::round(low, 960.0, &c.look, c.rest()));
        assert_eq!((spec.margin.0, spec.shade), (3, (3, 7, 11, 7)));
    }

    /// What the column hanging as `hang` says draws on its surface and the
    /// band round it, as [`testing::banded`] has it, with where its box
    /// lies there.
    fn banded(c: &Column, hang: &Hang) -> (Vec<u8>, usize, [Point; 2]) {
        let spec = surface(c, hang);
        let (scene, size, _) = painted(c, hang, Rgba::from_rgb(20, 160, 90, 1.0));
        let (px, w) = testing::banded(&spec, &scene);
        let (top, _, _, left) = spec.shade;
        let [p0, p1] = local(c, hang, size).stack(&c.look, 0.0, c.depth());
        let moved = |p: Point| Point::new(p.x + left as f32, p.y + top as f32);
        (px, w, [moved(p0), moved(p1)])
    }

    /// Below it and beside it, and none on the band's rows over the bar,
    /// which casts its own.
    #[test]
    fn a_hung_notification_casts_its_shadow_past_the_bar_s_edge() {
        let (c, hang) = column(vec![staying(1, "Hi")]);
        let (px, w, [p0, p1]) = banded(&c, &hang);
        let at = |x: f32, y: f32| testing::at(&px, w, (x as usize, y as usize));
        let middle = ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        for (x, y) in [(middle.0, p1.y + 2.0), (p0.x - 3.0, middle.1)] {
            assert!(testing::shaded(at(x, y)), "at ({x}, {y}): {:?}", at(x, y));
        }
        for y in 0..p0.y as usize {
            for x in 0..w {
                let px = testing::at(&px, w, (x, y));
                assert_eq!(px, [0; 4], "over the bar at ({x}, {y})");
            }
        }
    }

    /// Free of the bar under a card, over its top too, as a pinned panel's.
    #[test]
    fn a_free_notification_casts_its_shadow_all_round() {
        let (c, hang) = column(vec![staying(1, "Hi")]);
        let (px, w, [p0, p1]) = banded(&c, &hang.below(80.0));
        let at = |x: f32, y: f32| testing::at(&px, w, (x as usize, y as usize));
        let middle = ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        for (x, y) in [
            (middle.0, p0.y - 1.0),
            (middle.0, p1.y + 2.0),
            (p0.x - 3.0, middle.1),
            (p1.x + 2.0, middle.1),
        ] {
            assert!(testing::shaded(at(x, y)), "at ({x}, {y}): {:?}", at(x, y));
        }
    }

    /// What the column draws hanging as `hang` says, in `fill`, what the
    /// CPU draws of it at `scale`, and where it hangs on its surface.
    fn picture(c: &Column, hang: &Hang, fill: Rgba, scale: f32) -> (Scene, Snapshot, Hang) {
        let (scene, size, _) = painted(c, hang, fill);
        let p = Snapshot::paint(size, scale, &scene.shapes);
        (scene, p, local(c, hang, size))
    }

    /// The column's box, as deep as it is now, from where to where along
    /// its edge and across it, hanging as `hang` says.
    fn reach(c: &Column, hang: &Hang) -> [(f32, f32); 2] {
        let [a, b] = (hang.stack(&c.look, 0.0, c.depth())).map(|p| hang.edge.local((p.x, p.y)));
        [(a.0.min(b.0), a.0.max(b.0)), (a.1.min(b.1), a.1.max(b.1))]
    }

    /// On each side of the column hanging as `hang` says but the one on the
    /// bar, or with `all_round` on every side, at its middle: a point a
    /// pixel out, which lies wholly on a line 2 wide outside it wherever
    /// the column falls, and one a pixel in, inside that line, clear of the
    /// sections' text.
    fn sides(c: &Column, hang: &Hang, all_round: bool) -> Vec<(Point, Point)> {
        let [(a0, a1), (c0, c1)] = reach(c, hang);
        let (along, across) = ((a0 + a1) / 2.0, (c0 + c1) / 2.0);
        let at = |along, across| hang.edge.at(along, across);
        let mut sides = vec![
            (at(a0 - 1.0, across), at(a0 + 1.0, across)),
            (at(a1 + 1.0, across), at(a1 - 1.0, across)),
            (at(along, c1 + 1.0), at(along, c1 - 1.0)),
        ];
        if all_round {
            sides.push((at(along, c0 - 1.0), at(along, c0 + 1.0)));
        }
        sides
    }

    /// Down both its sides and across its far side, outside its sections,
    /// round the fill, which covers the bar's line where the column joins
    /// the bar, so that no line runs between the two: from a bar along the
    /// top and down a side, and with square corners too, which leave the
    /// fill nothing to melt into the bar with, deep as the line is.
    #[test]
    fn with_a_border_the_bar_s_line_runs_round_the_column() {
        let t = Theme::builtin();
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let shipped = Config::default().hover;
        for (radius, inverse) in [(shipped.radius, shipped.inverse_radius), (0.0, 0.0)] {
            let mut config = bordered(2.0);
            (config.hover.radius, config.hover.inverse_radius) = (radius, inverse);
            let (c, top) = column_in(&config, vec![staying(1, "Hi")]);
            let down = Edge {
                side: Side::Right,
                straight: (0.0, 1080.0),
                ..top.edge
            };
            let side = Hang::round(down, 300.0, &c.look, c.rest());
            for hang in [top, side] {
                let (_, p, on) = picture(&c, &hang, fill, 1.0);
                let case = format!("{:?}, radius {radius}", on.edge.side);
                for (line, inside) in sides(&c, &on, false) {
                    assert_eq!(pixel(&p, line), rgb(t.outline), "{line:?}, {case}");
                    assert_eq!(pixel(&p, inside), rgb(fill), "{inside:?}, {case}");
                }
                assert_eq!(on.edge.edge, 2.0, "the bar's line on its surface");
                let [(a0, a1), _] = reach(&c, &on);
                for across in [-1.5, -0.5, 0.5] {
                    for along in [a0 + 3.0, (a0 + a1) / 2.0, a1 - 3.0] {
                        let at = on.edge.at(along, across);
                        assert_eq!(pixel(&p, at), rgb(fill), "{at:?}, {case}");
                    }
                }
            }
        }
    }

    /// In the settings' colour, on every side, under a card too.
    #[test]
    fn the_column_s_line_takes_the_border_colour() {
        let gold = Rgba::from_hex(0xffc40b, 1.0);
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let config = Config {
            border_color: Paint::Own(gold),
            ..bordered(2.0)
        };
        let (c, hang) = column_in(&config, vec![staying(1, "Hi")]);
        for (hang, free) in [(hang, false), (hang.below(80.0), true)] {
            let (_, p, on) = picture(&c, &hang, fill, 1.0);
            for (line, _) in sides(&c, &on, free) {
                assert_eq!(pixel(&p, line), rgb(gold), "{line:?}, free: {free}");
            }
        }
    }

    /// At a zoomed monitor's scale, on a bar whose edge falls between two
    /// pixels, as a bar of a fractional thickness has it, the fill alone
    /// shows where the column joins the bar, faint on the row it covers in
    /// part. The column's line, cut as deep in the bar as the fill, would
    /// show through it there, as a faint line across the column.
    #[test]
    fn the_column_shows_no_seam_where_it_joins_the_bar() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, _) = column_in(&bordered(0.5), vec![staying(1, "Hi")]);
        let bar = Edge {
            edge: 44.4,
            overlap: 1.0,
            ..bar()
        };
        let scale = 1.35;
        let (_, p, on) = picture(&c, &Hang::round(bar, 960.0, &c.look, c.rest()), fill, scale);
        let [(a0, a1), _] = reach(&c, &on);
        let (start, end) = (on.edge.at(a0 + 3.0, 3.0), on.edge.at(a1 - 3.0, 3.0));
        for y in 0..(end.y * scale) as usize {
            for x in (start.x * scale) as usize..(end.x * scale) as usize {
                let px = testing::at(&p.px, p.w as usize, (x, y));
                // Premultiplied, by the share of the pixel covered.
                let [r, g, b] = rgb(fill).map(|c| (c as u16 * px[3] as u16 / 255) as u8);
                let alone = testing::near(px, [r, g, b, px[3]], 2);
                assert!(alone, "({x}, {y}): {px:?}");
            }
        }
    }

    /// A few pixels out, as it swells in, its far corners are no rounder
    /// than half its depth, and its line runs straight along its far side,
    /// outside it, from there: corners as round as at rest would meet the
    /// concave ones in a spike, and pinch the line round them.
    #[test]
    fn a_column_a_few_pixels_out_keeps_its_line_round_corners_that_fit() {
        let t = Theme::builtin();
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (mut c, hang) = column_in(&bordered(2.0), vec![staying(1, "Hi")]);
        let deep = 6.0;
        c.sections[0].spring.value = deep / c.sections[0].height;
        let (_, p, on) = picture(&c, &hang, fill, 1.0);
        let [(a0, a1), (c0, c1)] = reach(&c, &on);
        assert!(near(c1 - c0, deep, 0.01), "{c0} to {c1}");
        for along in [a0 + deep / 2.0 + 1.0, a1 - deep / 2.0 - 1.0] {
            let (line, inside) = (on.edge.at(along, c1 + 1.0), on.edge.at(along, c1 - 1.0));
            assert_eq!(pixel(&p, line), rgb(t.outline), "{line:?}");
            assert_eq!(pixel(&p, inside), rgb(fill), "{inside:?}");
        }
    }

    /// Free of the bar under a card, it touches no edge that would carry
    /// the line along any of its sides, the one toward the bar included.
    #[test]
    fn below_a_card_the_column_has_its_line_all_round() {
        let t = Theme::builtin();
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, hang) = column_in(&bordered(2.0), vec![staying(1, "Hi")]);
        let (_, p, on) = picture(&c, &hang.below(80.0), fill, 1.0);
        for (line, inside) in sides(&c, &on, true) {
            assert_eq!(pixel(&p, line), rgb(t.outline), "{line:?}");
            assert_eq!(pixel(&p, inside), rgb(fill), "{inside:?}");
        }
    }

    /// At the shipped `border` of 0, hanging from the bar or free of it,
    /// nothing in the outline's colour, and the fill out to its sides.
    #[test]
    fn without_a_border_the_column_is_its_fill_alone() {
        let t = Theme::builtin();
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, hang) = column_in(&bordered(0.0), vec![staying(1, "Hi")]);
        for (hang, free) in [(hang, false), (hang.below(80.0), true)] {
            let (scene, p, on) = picture(&c, &hang, fill, 1.0);
            let outlined = scene.shapes.iter().any(|s| s.color() == t.outline);
            assert!(!outlined, "free: {free}");
            for (_, side) in sides(&c, &on, free) {
                assert_eq!(pixel(&p, side), rgb(fill), "{side:?}, free: {free}");
            }
        }
    }

    /// Between two sections, across the lower one's top, and none above
    /// the first.
    #[test]
    fn rules_part_the_sections() {
        let (c, hang) = column(vec![note(1, "Hi"), note(2, "Again")]);
        let (scene, size, _) = painted(&c, &hang, Theme::builtin().surface);
        let color = Theme::builtin().on_surface.alpha(0.1);
        let rules: Vec<[Point; 2]> = (scene.shapes.iter())
            .filter(|s| s.coverage().is_none() && s.color() == color)
            .map(|s| s.bounds())
            .collect();
        assert_eq!(rules.len(), 1);
        let [a, b] = rules[0];
        let second = top_left(&c, &hang, size, 1);
        assert!(near(a.y, second.y, 1.0) && b.y - a.y <= 3.0, "{a:?} {b:?}");
        assert!(near(a.x - second.x, PAD, 1.5) && near(b.x - second.x, c.look.width() - PAD, 1.5));
        assert_eq!(c.ids(), [2, 1], "the newest at the top");
    }

    /// The line along its lower edge, opaque magenta at full strength, in
    /// `look`, draining toward `drains`.
    fn magenta(look: TimeLeft, drains: Drains) -> NotificationsTimeLeft {
        NotificationsTimeLeft {
            look,
            drains,
            color: Paint::Own(Rgba::from_hex(0xff00ff, 1.0)),
            strength: 100.0,
            ..Config::default().notifications.time_left
        }
    }

    /// What the column hanging as `hang` says draws in `fill`, with
    /// `share` of its first section's time left, with a pen at `scale`,
    /// and the size of its surface.
    fn scene_at(
        c: &Column,
        hang: &Hang,
        fill: Rgba,
        share: f32,
        scale: f32,
    ) -> (Scene, (f32, f32)) {
        let spec = surface(c, hang);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        let s = &c.sections[0];
        let now = s.until.unwrap() - s.lasts.unwrap().mul_f32(share);
        let scene = with_pen(|pen| {
            pen.scale = scale;
            let mut scene = Scene::new();
            draw(&mut scene, pen, c, hang, size, fill, now);
            scene
        });
        (scene, size)
    }

    /// What the CPU draws of [`scene_at`] at `scale`, and where the column
    /// hangs on its surface.
    fn drawn_at(c: &Column, hang: &Hang, fill: Rgba, share: f32, scale: f32) -> (Snapshot, Hang) {
        let (scene, size) = scene_at(c, hang, fill, share, scale);
        (
            Snapshot::paint(size, scale, &scene.shapes),
            local(c, hang, size),
        )
    }

    /// The hangs the line's corners are tested on: from a bar along the
    /// top, down a bar on either side, above a bar along the bottom, and
    /// free of the bar under a card and over one.
    fn hangs(c: &Column, top: Hang) -> [Hang; 6] {
        let along = |side, edge, middle| {
            let edge = Edge {
                side,
                edge,
                straight: (0.0, if side == Side::Above { 1920.0 } else { 1080.0 }),
                ..top.edge
            };
            Hang::round(edge, middle, &c.look, c.rest())
        };
        let above = along(Side::Above, 1036.0, 960.0);
        [
            top,
            along(Side::Right, 44.0, 300.0),
            along(Side::Left, 1876.0, 300.0),
            above,
            top.below(80.0),
            above.below(80.0),
        ]
    }

    /// The pixels, by their place in `with`, where it differs from
    /// `without`, which is as large.
    fn changed(with: &Snapshot, without: &Snapshot) -> Vec<(usize, usize)> {
        let w = with.w as usize;
        let [a, b] = [with, without].map(|p| p.px.as_chunks::<4>().0);
        (a.iter().zip(b).enumerate())
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| (i % w, i / w))
            .collect()
    }

    /// Whether `p` covers any pixel at all no more than `out` pixels from
    /// `(x, y)`, across or down.
    fn covered_near(p: &Snapshot, (x, y): (usize, usize), out: usize) -> bool {
        let (w, h) = (p.w as usize, p.h as usize);
        let (xs, ys) = (
            x.saturating_sub(out)..=(x + out).min(w - 1),
            y.saturating_sub(out)..=(y + out).min(h - 1),
        );
        xs.into_iter()
            .any(|x| ys.clone().any(|y| testing::at(&p.px, w, (x, y))[3] > 0))
    }

    /// Wherever its round end is on the way, past the corner too, Edge
    /// colours only what the card covers, and Rim no more than its own
    /// width out from it: from a bar along the top, down either side,
    /// above a bar along the bottom and free of the bar, at the shipped
    /// size and zoomed, and as the section bounces out past its height.
    #[test]
    fn edge_and_rim_keep_to_the_card_s_corners() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (mut c, top) = column(vec![note(1, "Hi")]);
        // Outside the loops: `magenta` evaluates the shipped settings, some
        // milliseconds a call, which inside them would be a quarter of the
        // test's time.
        let lines = [TimeLeft::Edge, TimeLeft::Rim].map(|look| {
            [Drains::Start, Drains::Middle, Drains::End].map(|drains| magenta(look, drains))
        });
        for hang in hangs(&c, top) {
            for lines in lines {
                let look = lines[0].look;
                for spring in [1.0, 1.02, 1.05] {
                    c.sections[0].spring.value = spring;
                    for scale in [1.0, 1.25] {
                        for share in [0.999, 0.985, 0.97, 0.5] {
                            // Without its line, the card is the same however
                            // the line would drain, so it is drawn once for
                            // all three.
                            c.look.time_left = lines[0];
                            c.look.time_left.show = false;
                            let (without, _) = drawn_at(&c, &hang, fill, share, scale);
                            for line in lines {
                                c.look.time_left = line;
                                let drains = line.drains;
                                let case = format!(
                                    "{:?}, free: {}, {look:?}, {spring}, {drains:?}, {share} at {scale}",
                                    hang.edge.side, hang.free
                                );
                                c.look.time_left.show = true;
                                let (with, _) = drawn_at(&c, &hang, fill, share, scale);
                                let changed = changed(&with, &without);
                                // Bouncing out, the card's lower edge may lie
                                // past the surface, which is as deep as the
                                // column at rest.
                                assert!(!changed.is_empty() || spring > 1.0, "{case}");
                                // Rim's own width, and a pixel and a half for
                                // the edges both antialias.
                                let out = match look {
                                    TimeLeft::Rim => time_left::outside(&c.look.time_left) + 1.5,
                                    _ => 0.0,
                                };
                                let out = (out * scale).ceil() as usize;
                                for at in changed {
                                    assert!(covered_near(&without, at, out), "{at:?}: {case}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Round the card's lower edge, from the bar along the top, down a
    /// side, and free of the bar, under a card and over one: nothing the
    /// card's fill covers whole changes, and the line shows just below its
    /// lower edge.
    #[test]
    fn rim_lies_outside_the_fill() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (mut c, top) = column(vec![note(1, "Hi")]);
        c.look.time_left = magenta(TimeLeft::Rim, Drains::Start);
        let [top, side, _, _, under, over] = hangs(&c, top);
        for hang in [top, side, under, over] {
            let case = format!("{:?}, free: {}", hang.edge.side, hang.free);
            c.look.time_left.show = true;
            let (with, on) = drawn_at(&c, &hang, fill, 0.6, 1.0);
            c.look.time_left.show = false;
            let (without, _) = drawn_at(&c, &hang, fill, 0.6, 1.0);
            for (x, y) in changed(&with, &without) {
                let under = testing::at(&without.px, without.w as usize, (x, y));
                assert!(under[3] < 255, "({x}, {y}): {case}");
            }
            let [p0, end] = on.stack(&c.look, 0.0, c.depth());
            let below = Point::new(p0.x + (end.x - p0.x) * 0.3, end.y + 1.5);
            assert_eq!(pixel(&with, below), [255, 0, 255], "{below:?}, {case}");
        }
    }

    /// Rim's room on the surface lies round the card's lower edge alone:
    /// never above the column, over the bar, nor along a bar on the bottom,
    /// which lies under that edge; below it where the edge is the card's
    /// own, across the monitor.
    #[test]
    fn rim_takes_room_round_the_card_s_lower_edge_alone() {
        let (mut c, top) = column(vec![note(1, "Hi")]);
        for hang in hangs(&c, top) {
            let case = format!("{:?}, free: {}", hang.edge.side, hang.free);
            c.look.time_left = magenta(TimeLeft::Line, Drains::Start);
            let [a0, a1] = hang.surface_box(&c.look, c.rest());
            c.look.time_left.look = TimeLeft::Rim;
            c.look.time_left.thickness = 3.0;
            let [b0, b1] = hang.surface_box(&c.look, c.rest());
            assert_eq!(b0.y, a0.y, "{case}");
            match (hang.edge.side, hang.free) {
                (Side::Right, _) => assert_eq!(b0.x, a0.x, "{case}"),
                (Side::Left, _) => assert_eq!(b1.x, a1.x, "{case}"),
                (Side::Above, false) => assert_eq!([b0, b1], [a0, a1], "{case}"),
                _ => assert!(b1.y > a1.y, "{case}"),
            }
        }
    }

    /// Where another section lies under a section, its line runs out to
    /// both its sides, square, Rim's as Edge's, as the card has no corner
    /// there; the last section's keeps inside the card's corners.
    #[test]
    fn above_another_section_edge_runs_square_and_rim_as_edge() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (mut c, hang) = column(vec![note(1, "Hi"), note(2, "Again")]);
        for look in [TimeLeft::Edge, TimeLeft::Rim] {
            c.look.time_left = magenta(look, Drains::Start);
            let (p, on) = drawn_at(&c, &hang, fill, 1.0, 1.0);
            let [p0, end] = on.stack(&c.look, 0.0, c.depth());
            let upper = p0.y + c.sections[0].height;
            for x in [p0.x + 0.5, end.x - 0.5] {
                let at = Point::new(x, upper - 1.5);
                assert_eq!(pixel(&p, at), [255, 0, 255], "{look:?}, {at:?}");
                let corner = Point::new(x, end.y - 1.5);
                assert_ne!(pixel(&p, corner), [255, 0, 255], "{look:?}, {corner:?}");
            }
        }
    }

    /// In a translucent colour, along the middle of the band from its
    /// fixed end to where its round end starts to curve, at scales whose
    /// pixels fall between the logical ones too: the two meet on a whole
    /// pixel rather than both antialiasing the one they share.
    #[test]
    fn edge_shows_no_seam_where_its_round_end_meets_it() {
        let fill = Rgba::from_rgb(20, 160, 90, 1.0);
        let (c, hang) = column(vec![note(1, "Hi")]);
        assert_eq!(c.look.time_left.look, TimeLeft::Edge);
        assert!(c.look.time_left.strength < 100.0);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let (p, on) = drawn_at(&c, &hang, fill, 0.5, scale);
            let [p0, end] = on.stack(&c.look, 0.0, c.depth());
            let middle = end.y - 1.5;
            let moving = p0.x + (end.x - p0.x) * 0.5;
            let y = (middle * scale) as usize;
            let from = ((p0.x + 20.0) * scale) as usize;
            let to = ((moving - 2.0) * scale) as usize;
            let first = testing::at(&p.px, p.w as usize, (from, y));
            assert_ne!(first, [20, 160, 90, 255], "the band at {scale}");
            for x in from..to {
                let px = testing::at(&p.px, p.w as usize, (x, y));
                assert!(
                    testing::near(px, first, 1),
                    "({x}, {y}) at {scale}: {px:?}, {first:?}"
                );
            }
        }
    }

    /// Every shape the column draws in each look has a distance, text or
    /// pixels the GPU draws, so that it stays on the GPU as its time
    /// drains: on every hang, its round ends on the way or in the corners,
    /// above another section, and critical.
    #[test]
    fn every_look_is_drawn_on_the_gpu() {
        let mut critical = staying(1, "Disk full");
        critical.urgency = Urgency::Critical;
        for (mut c, top) in [
            column(vec![note(2, "Hi")]),
            column(vec![critical, note(2, "Hi")]),
        ] {
            for hang in hangs(&c, top) {
                for look in [
                    TimeLeft::Line,
                    TimeLeft::Pill,
                    TimeLeft::Edge,
                    TimeLeft::Soft,
                    TimeLeft::Glow,
                    TimeLeft::Rim,
                ] {
                    for drains in [Drains::Start, Drains::Middle, Drains::End] {
                        c.look.time_left = NotificationsTimeLeft {
                            track: true,
                            ..magenta(look, drains)
                        };
                        for share in [0.995, 0.5] {
                            let (scene, _) =
                                scene_at(&c, &hang, Theme::builtin().surface, share, 1.0);
                            let drawn = (scene.shapes.iter()).all(|s| {
                                s.sdf().is_some() || s.coverage().is_some() || s.pixels().is_some()
                            });
                            let case = format!("{look:?}, {drains:?}, {:?}", hang.edge.side);
                            assert!(drawn, "{case}");
                        }
                    }
                }
            }
        }
    }
}
