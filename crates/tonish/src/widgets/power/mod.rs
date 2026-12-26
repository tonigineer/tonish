//! The power menu: on the bar, the power symbol, with a cup on its corner
//! while the machine stays awake; the menu, which a click on it or
//! `tonish msg power` opens out of the monitor's right edge, a list of the
//! entries, each its name, its key on a cap and its symbol at the edge,
//! under a line that says how long the machine has been up, with a tick
//! for each day of its first week, and the switch that keeps it awake. A
//! letter picks its entry, the arrows or J and K move the mark, Enter picks
//! the marked entry, and a click picks the one under the pointer. A picked
//! entry counts `power.countdown` seconds down before it runs, a line under
//! its row filling, which the same key or Enter again cuts short, and
//! Escape, the Stop button or a click on the row stops. The switch never
//! counts down, as it ends nothing.
//!
//! The menu moves as the user picked from a mockup of several, the quietest
//! of them: the line at the top and then each row rise into place one after
//! another, the mark fades in where it is, and nothing overshoots.

pub(crate) mod awake;
mod entries;
mod logind;
#[cfg(test)]
mod tests;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use engine::Key;
use jiff::Zoned;
use renderer::{Point, Rgba, RoundedRect, Scene, Shape, Window};
use tracing::debug;

use super::icon_badge::{self, Inside};
use super::sheet::Sheet;
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config::{Config, PowerSettings};
use crate::fonts::{Family, Fonts};
use crate::icons::symbols::{Symbol, Symbols};
use crate::motion::Spring;
use crate::panel::Orientation;
use crate::sync::lock;
pub use entries::{Entry, Group};

pub const NAME: &str = "power";

/// Along the bar at the shipped size, the room at either end of the symbol.
const ROOM: f32 = 6.0;
/// The menu at the shipped size: its width; the room above and below the
/// list; the line over it that says how long the machine has been up; a
/// row; and the room a divider takes between two groups.
const WIDTH: f32 = 226.0;
const PAD: f32 = 7.0;
const HEAD: f32 = 22.0;
const ROW: f32 = 30.0;
const DIVIDER: f32 = 9.0;
/// Across a row at the shipped size, from its sides: the room to the name
/// and to the symbol, the symbol's box, the room between it and the key's
/// cap, and the cap's side.
const INSET: f32 = 14.0;
const ICON: f32 = 15.0;
const APART: f32 = 9.0;
const CAP: f32 = 13.0;
/// At the shipped size: the line under a counting row, its thickness and
/// its room above the row's bottom; the Stop button in the line at the top,
/// its width and height, and its room from the menu's right side.
const LINE: (f32, f32) = (2.0, 3.0);
const STOP: (f32, f32) = (50.0, 15.0);
const STOP_RIGHT: f32 = 10.0;
/// The days up at the right of the line at the top, at the shipped size: a
/// tick's width and height, and from one tick's left side to the next's.
/// A week of them, as the user picked from a mockup of several, past which
/// the line says so beside them.
const TICK: (f32, f32) = (3.4, 9.0);
const TICK_STEP: f32 = 6.0;
const WEEK: usize = 7;
/// The letter that turns staying awake on or off while the menu is out:
/// awake's first, which no entry's key is.
const AWAKE_KEY: char = 'A';

// ── Motion ───────────────────────────────────────────────────────────────────

/// At the shipped size: how far the line at the top and the rows rise into
/// place, how far a marked row's name moves in, how far the figure on a
/// cap rolls, and how far the line at the top moves as the countdown takes
/// its place.
const RISE: f32 = 6.0;
const NUDGE: f32 = 3.0;
const ROLL: f32 = 9.0;
const SWAP: f32 = 5.0;
/// In seconds from the menu's opening, when the line at the top rises, when
/// the first row does, and how long after one row the next.
const HEAD_IN: f32 = 0.08;
const ROWS_IN: f32 = 0.10;
const ROW_AFTER: f32 = 0.016;
/// Each spring's stiffness and damping ratio: critically damped, so that
/// nothing overshoots, but the cap's figure, which settles with a little
/// give. The countdown's line follows the time left stiffly enough to keep
/// up with it, and empties a little slower than it fills.
const RISING: (f32, f32) = (380.0, 1.0);
const MARKING: (f32, f32) = (520.0, 1.0);
const ARMING: (f32, f32) = (400.0, 1.0);
const SWAPPING: (f32, f32) = (420.0, 1.0);
const FILLING: (f32, f32) = (900.0, 1.0);
const EMPTYING: (f32, f32) = (600.0, 1.0);
const ROLLING: (f32, f32) = (520.0, 0.8);
const FLASHING: (f32, f32) = (260.0, 1.0);
/// The speeds a row's flash starts at, as it is picked and as it runs: one
/// that runs flashes brighter, as the menu folds under it.
const PICKED: f32 = 14.0;
const RAN: f32 = 40.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Power {
    size: f32,
    k: f32,
    /// The icons' box, which its symbol on the bar fills.
    side: f32,
    /// Of its bar, along which a stack of badges fans out.
    orientation: Orientation,
    settings: PowerSettings,
    /// The least height of the menu, as [`least_height`] has it.
    least: f32,
}

/// The least height of the menu as `config` has it, with `fonts` set to the
/// bar's font: room along its straight left side, between its corners, for
/// the sound's indicator, which hangs from there while the menu is out.
pub fn least_height(config: &Config, fonts: &mut Fonts) -> f32 {
    let corners = config.panel.radius.iter().fold(0.0f32, |a, &r| a.max(r));
    crate::widgets::sound::indicator::hung_length(config, fonts) + 2.0 * corners
}

/// A row of the menu that the mark lights: the switch that keeps the
/// machine awake, or an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Awake,
    Entry(Entry),
}

/// What the keys change on the menu, and its panel draws: the keys come to
/// the module rather than to the widget, as the launcher's do.
struct State {
    /// The row marked, by the keys or by the pointer.
    mark: Option<Row>,
    /// Where the pointer was on the menu at its last draw: only a move of
    /// it marks the entry under it, so that a key moves the mark from under
    /// a pointer that rests.
    pointer: Option<Point>,
    /// The entry counting down, and since when.
    counting: Option<(Entry, Instant)>,
    /// The entry that ran, which stays as it was while the menu folds.
    ran: Option<Entry>,
    /// `None` until a menu opens or a panel is drawn.
    motion: Option<Motion>,
}

static STATE: Mutex<State> = Mutex::new(State {
    mark: None,
    pointer: None,
    counting: None,
    ran: None,
    motion: None,
});

/// The menu's springs, stepped at each of its draws.
#[derive(Clone, Debug)]
struct Motion {
    opened: Instant,
    /// When it was last drawn while something moved.
    drawn: Option<Instant>,
    head: Spring,
    /// From how long the machine has been up, 0, to the countdown, 1, in
    /// the line at the top.
    swap: Spring,
    /// What the countdown in the line at the top says: its entry and the
    /// seconds left, kept while it fades out after the countdown stopped.
    told: Option<(Entry, u32)>,
    /// The switch's row, which rises first of the rows.
    awake: SwitchMotion,
    /// Every entry's, by its place in [`Entry::ALL`], whether the menu
    /// shows it or not.
    rows: [RowMotion; Entry::ALL.len()],
}

#[derive(Clone, Copy, Debug)]
struct SwitchMotion {
    rise: Spring,
    /// To 1 while it is marked.
    lit: Spring,
}

#[derive(Clone, Copy, Debug)]
struct RowMotion {
    rise: Spring,
    /// To 1 while it is marked.
    lit: Spring,
    /// To 1 while it counts down, for its colour and its line's track.
    armed: Spring,
    /// The share of the line under it that is filled.
    line: Spring,
    flash: Spring,
    /// From 0 to 1 as the figure on its cap rolls over from `before` to
    /// `cap`.
    roll: Spring,
    cap: Cap,
    before: Cap,
}

/// What a row's cap shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cap {
    Key,
    Seconds(u32),
}

impl Motion {
    /// From `opened`, with the line at the top and the rows `risen` from 0,
    /// below their places, to 1, in them.
    fn new(opened: Instant, risen: f32) -> Self {
        let row = RowMotion {
            rise: Spring::new(risen),
            lit: Spring::new(0.0),
            armed: Spring::new(0.0),
            line: Spring::new(0.0),
            flash: Spring::new(0.0),
            roll: Spring::new(1.0),
            cap: Cap::Key,
            before: Cap::Key,
        };
        Self {
            opened,
            drawn: None,
            head: Spring::new(risen),
            swap: Spring::new(0.0),
            told: None,
            awake: SwitchMotion {
                rise: Spring::new(risen),
                lit: Spring::new(0.0),
            },
            rows: [row; Entry::ALL.len()],
        }
    }

    /// Steps it to `now`, the time of a draw of the menu that shows
    /// `entries`, toward the `mark`, the entry `counting` with the share of
    /// its `countdown` gone, and the entry that `ran`.
    fn step(
        &mut self,
        now: Instant,
        entries: &[Entry],
        mark: Option<Row>,
        counting: Option<(Entry, f32)>,
        ran: Option<Entry>,
        countdown: f32,
    ) {
        let dt = (self.drawn).map_or(1.0 / 60.0, |t| now.duration_since(t).as_secs_f32());
        let since = now.duration_since(self.opened).as_secs_f32();
        if since >= HEAD_IN {
            self.head.aim(1.0, RISING.0, RISING.1);
        }
        // An entry that ran at once, without a countdown, leaves the line at
        // the top as it was.
        let swap = match (counting, ran) {
            (Some(_), _) => 1.0,
            (None, Some(_)) => self.swap.target,
            (None, None) => 0.0,
        };
        self.swap.aim(swap, SWAPPING.0, SWAPPING.1);
        if let Some((e, gone)) = counting {
            self.told = Some((e, seconds_left(countdown, gone)));
        }
        let armed = counting.map(|(e, _)| e).or(ran);
        let on = |on: bool| if on { 1.0 } else { 0.0 };
        let a = &mut self.awake;
        if since >= ROWS_IN {
            a.rise.aim(1.0, RISING.0, RISING.1);
        }
        a.lit
            .aim(on(mark == Some(Row::Awake)), MARKING.0, MARKING.1);
        a.rise.step(dt);
        a.lit.step(dt);
        for e in Entry::ALL {
            let r = &mut self.rows[e as usize];
            match entries.iter().position(|&x| x == e) {
                Some(k) if since >= ROWS_IN + (k + 1) as f32 * ROW_AFTER => {
                    r.rise.aim(1.0, RISING.0, RISING.1);
                }
                Some(_) => {}
                // One the menu leaves out never holds the motion up.
                None => r.rise = Spring::new(1.0),
            }
            r.lit
                .aim(on(mark == Some(Row::Entry(e))), MARKING.0, MARKING.1);
            r.armed.aim(on(armed == Some(e)), ARMING.0, ARMING.1);
            match (counting, ran) {
                (Some((c, gone)), _) if c == e => r.line.aim(gone, FILLING.0, FILLING.1),
                (_, Some(x)) if x == e => r.line.aim(1.0, FILLING.0, FILLING.1),
                _ => r.line.aim(0.0, EMPTYING.0, EMPTYING.1),
            }
            if ran != Some(e) {
                let cap = match counting {
                    Some((c, gone)) if c == e => Cap::Seconds(seconds_left(countdown, gone)),
                    _ => Cap::Key,
                };
                if cap != r.cap {
                    (r.before, r.cap) = (r.cap, cap);
                    r.roll = Spring::new(0.0);
                    r.roll.aim(1.0, ROLLING.0, ROLLING.1);
                }
            }
            for s in [
                &mut r.rise,
                &mut r.lit,
                &mut r.armed,
                &mut r.line,
                &mut r.flash,
                &mut r.roll,
            ] {
                s.step(dt);
            }
        }
        self.head.step(dt);
        self.swap.step(dt);
        self.drawn = self.moving().then_some(now);
    }

    /// Whether a spring moves, or the line at the top or a row has yet to
    /// rise.
    fn moving(&self) -> bool {
        let row = |r: &RowMotion| {
            r.rise.target < 1.0
                || [r.rise, r.lit, r.armed, r.line, r.flash, r.roll]
                    .iter()
                    .any(|s| !s.settled())
        };
        let a = &self.awake;
        self.head.target < 1.0
            || !self.head.settled()
            || !self.swap.settled()
            || a.rise.target < 1.0
            || !a.rise.settled()
            || !a.lit.settled()
            || self.rows.iter().any(row)
    }
}

impl RowMotion {
    fn flash(&mut self, speed: f32) {
        self.flash.aim(0.0, FLASHING.0, FLASHING.1);
        self.flash.velocity = speed;
    }
}

/// The whole seconds left of `countdown`, with the share `gone` gone: 1 in
/// its last second rather than 0, which would say it had run.
fn seconds_left(countdown: f32, gone: f32) -> u32 {
    (countdown * (1.0 - gone)).ceil().max(1.0) as u32
}

/// What a key did on the menu, for the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// The mark moved, or a countdown started or stopped: the menu draws
    /// again.
    Redraw,
    /// An entry ran, and the menu closes.
    Ran,
}

/// Where the rows and the dividers are down the menu, at the shipped size.
struct Layout {
    /// Where the switch's row starts.
    awake: f32,
    /// Each entry's row, by where it starts.
    rows: Vec<(Entry, f32)>,
    /// Each divider, by where it is, with the entry under it, whose row it
    /// rises with.
    dividers: Vec<(f32, Entry)>,
    bottom: f32,
}

/// The menu holding `entries`, in their order, under the switch, a divider
/// between the switch and the first and between two of different groups.
fn layout(entries: &[Entry]) -> Layout {
    let awake = PAD + HEAD;
    let mut y = awake + ROW;
    let (mut rows, mut dividers) = (Vec::new(), Vec::new());
    for (i, &e) in entries.iter().enumerate() {
        if i == 0 || e.group() != entries[i - 1].group() {
            dividers.push((y + DIVIDER / 2.0, e));
            y += DIVIDER;
        }
        rows.push((e, y));
        y += ROW;
    }
    Layout {
        awake,
        rows,
        dividers,
        bottom: y + PAD,
    }
}

/// Whether logind's answers came, or staying awake was turned on or off,
/// since this was last asked: the symbol on the bar and the menu change
/// with either.
pub(crate) fn changed() -> bool {
    logind::changed() | awake::changed()
}

/// Of `entries`, those logind leaves in.
fn shown(entries: &[Entry]) -> Vec<Entry> {
    (entries.iter().copied())
        .filter(|&e| logind::allows(e))
        .collect()
}

/// The names of the entries the machine can do, apart by spaces, as far
/// as logind has said.
fn names() -> String {
    let names: Vec<_> = shown(&Entry::ALL).iter().map(|e| e.name()).collect();
    names.join(" ")
}

/// Whether the machine can do `e`, as far as logind has said, without
/// waiting for it, as the command line asks of its rows as it opens.
pub(crate) fn allows(e: Entry) -> bool {
    logind::allows(e)
}

/// Has logind answered that the machine can't do the entries `left_out`,
/// for the tests, which never ask it.
#[cfg(test)]
pub(crate) fn stand_in_logind(left_out: Vec<Entry>) {
    logind::answer_as(left_out);
}

/// As [`names`], which `tonish msg power` prints, once logind has
/// answered: a message just after tonish starts may come before it has,
/// and waits a moment for it.
pub(crate) fn allowed() -> String {
    logind::wait_for(Duration::from_millis(500));
    names()
}

/// Runs `e` at once, without the menu, as `tonish msg power ENTRY` does.
pub(crate) fn run(e: Entry, settings: &PowerSettings) {
    logind::run(e, &settings.lock, &settings.logout);
}

/// Key `key` on the menu, which shows `settings.entries`. `None` for a key
/// it leaves to the shell, as Escape without a countdown, which closes it.
pub(crate) fn key(key: Key, settings: &PowerSettings) -> Option<Typed> {
    let entries = shown(&settings.entries);
    let rows: Vec<Row> = (std::iter::once(Row::Awake))
        .chain(entries.iter().map(|&e| Row::Entry(e)))
        .collect();
    // The mark stays on the entry counting down, which Enter cuts short.
    let step = |by: isize| {
        let mut s = lock(&STATE);
        if s.counting.is_some() {
            return None;
        }
        let at = (s.mark).and_then(|m| rows.iter().position(|&r| r == m));
        let n = rows.len() as isize;
        let next = match at {
            Some(i) => (i as isize + by).rem_euclid(n),
            None if by > 0 => 0,
            None => n - 1,
        };
        s.mark = rows.get(next as usize).copied();
        Some(Typed::Redraw)
    };
    match key {
        Key::Up => step(-1),
        Key::Down => step(1),
        Key::Char(c) if c.eq_ignore_ascii_case(&'k') => step(-1),
        Key::Char(c) if c.eq_ignore_ascii_case(&'j') => step(1),
        Key::Char(c) if c.eq_ignore_ascii_case(&AWAKE_KEY) => Some(switch()),
        Key::Char(c) => {
            let e = (entries.iter()).find(|e| e.key().eq_ignore_ascii_case(&c))?;
            Some(press(*e, settings, false))
        }
        Key::Enter => {
            // Apart from the match, which would hold the lock through its
            // arms.
            let mark = lock(&STATE).mark?;
            match mark {
                Row::Awake => Some(switch()),
                Row::Entry(e) => Some(press(e, settings, false)),
            }
        }
        Key::Escape => stop().then_some(Typed::Redraw),
        _ => None,
    }
}

/// Turns staying awake on or off, by its key, Enter or a click, and marks
/// its row, unless an entry counts down, whose row keeps the mark.
fn switch() -> Typed {
    let mut s = lock(&STATE);
    if s.counting.is_none() {
        s.mark = Some(Row::Awake);
    }
    drop(s);
    awake::set(!awake::on());
    Typed::Redraw
}

/// `e` picked, by its key, Enter or a click: it counts down first, or runs
/// at once where the countdown is 0. Picked again while it counts down, by
/// its key or Enter it runs at once, and by a `click` it stops, as a slip
/// of the pointer would otherwise run it.
fn press(e: Entry, settings: &PowerSettings, click: bool) -> Typed {
    let mut s = lock(&STATE);
    let again = s.counting.is_some_and(|(c, _)| c == e);
    if again && click {
        drop(s);
        stop();
        return Typed::Redraw;
    }
    s.mark = Some(Row::Entry(e));
    let flash = |s: &mut State, speed| {
        if let Some(m) = &mut s.motion {
            m.rows[e as usize].flash(speed);
        }
    };
    if settings.countdown > 0.0 && !again {
        s.counting = Some((e, Instant::now()));
        flash(&mut s, PICKED);
        debug!(entry = %e.name(), seconds = settings.countdown, "power countdown started");
        return Typed::Redraw;
    }
    (s.counting, s.ran) = (None, Some(e));
    flash(&mut s, RAN);
    drop(s);
    run(e, settings);
    Typed::Ran
}

/// Stops the countdown, if one runs. Returns whether one did.
pub(crate) fn stop() -> bool {
    let Some((e, _)) = lock(&STATE).counting.take() else {
        return false;
    };
    debug!(entry = %e.name(), "power countdown stopped");
    true
}

/// The menu as it opens, without a mark or a countdown, whatever the last
/// one left: a menu its monitor took away never closed. Its line at the top
/// and its rows wait below their places, to rise into them.
pub(crate) fn reset() {
    stop();
    let mut s = lock(&STATE);
    (s.mark, s.pointer, s.ran) = (None, None, None);
    s.motion = Some(Motion::new(Instant::now(), 0.0));
}

/// Whether an entry counts down, which keeps the menu open.
pub(crate) fn counting() -> bool {
    lock(&STATE).counting.is_some()
}

/// Whether the menu moves or counts down, which keeps it drawing at every
/// frame.
pub(crate) fn moving() -> bool {
    let s = lock(&STATE);
    s.counting.is_some() || (s.motion.as_ref()).is_some_and(|m| m.drawn.is_some())
}

/// When the countdown ends, with `settings`' length, if one runs.
pub(crate) fn due(settings: &PowerSettings) -> Option<Instant> {
    let (_, since) = lock(&STATE).counting?;
    Some(since + Duration::from_secs_f32(settings.countdown))
}

/// The countdown's end, if it has come: its entry runs, as its key again
/// would run it. Returns whether one ran, and the menu closes.
pub(crate) fn step(settings: &PowerSettings) -> bool {
    if due(settings).is_none_or(|due| due > Instant::now()) {
        return false;
    }
    let Some((e, _)) = lock(&STATE).counting else {
        return false;
    };
    press(e, settings, false) == Typed::Ran
}

/// A key's cap, `wide` across, its right side at `right` and its middle
/// at `middle`, its outline in `color`.
fn key_cap(s: &Sheet, right: f32, middle: f32, wide: f32, color: Rgba) -> RoundedRect {
    let half = s.g(CAP) / 2.0;
    RoundedRect {
        p0: Point::new(right - wide, middle - half),
        p1: Point::new(right, middle + half),
        radii: [s.g(3.2); 4],
        color,
    }
}

/// The switch's row from `top` down, at the shipped size, as an entry's is
/// drawn but for the switch before the cap, which never counts down.
fn draw_awake(s: &mut Sheet, a: &SwitchMotion, top: f32) {
    let t = s.pen.theme.clone();
    let rise = a.rise.value.clamp(0.0, 1.0);
    let lit = a.lit.value.clamp(0.0, 1.0);
    let (left, right) = (s.p0.x + s.g(INSET), s.p0.x + s.g(WIDTH - INSET));
    let y0 = s.p0.y + s.g(top) + s.g(RISE) * (1.0 - a.rise.value);
    let middle = y0 + s.g(ROW) / 2.0;
    s.scene.push(RoundedRect {
        p0: Point::new(s.p0.x + s.g(5.0), y0 + s.g(2.0)),
        p1: Point::new(s.p0.x + s.g(WIDTH - 5.0), y0 + s.g(ROW - 2.0)),
        radii: [s.g(7.0); 4],
        color: s.ink(0.06 * lit * rise),
    });

    let size = s.g(12.0);
    let ink = s.ink(0.92 * rise);
    let at = Point::new(left + s.g(NUDGE) * lit, middle - s.pen.capitals(0.0, size));
    s.pen
        .write(s.scene, "Stay awake", at, Align::Start, size, ink);

    let cap_right = right - s.g(ICON + APART);
    let cap = key_cap(s, cap_right, middle, s.g(CAP), s.ink(0.25 * rise));
    s.scene.push(cap.outline(s.g(0.9), cap.color));
    let size = s.g(8.5);
    let ink = s.ink(0.55 * rise);
    let at = Point::new(
        cap_right - s.g(CAP) / 2.0,
        middle - s.pen.capitals(0.0, size),
    );
    let key = AWAKE_KEY.to_string();
    s.pen.write(s.scene, &key, at, Align::Middle, size, ink);

    // The switch keeps its own size whatever the menu's, as every panel's
    // does.
    let (w, h) = crate::looks::TOGGLE;
    let x1 = cap.p0.x - s.g(APART);
    let ink = crate::looks::Ink::new(s.pen.theme, s.fade * rise);
    let look = s.pen.controls.toggle;
    let at = Point::new(x1 - w, middle - h / 2.0);
    crate::looks::toggle(s.scene, s.pen, look, at, awake::on(), lit > 0.5, ink);

    let icon = Point::new(right - s.g(ICON) / 2.0, middle);
    let primary = s.faded(t.primary).faded(rise);
    let ink = s.ink(0.55 * rise).mix(primary, lit);
    s.pen.icon(s.scene, Symbol::Cup, icon, s.g(ICON), ink);
}

/// How long the machine has been up, in seconds.
fn uptime() -> u64 {
    let text = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
    super::stats::proc::uptime(&text)
}

/// The line at the top, its middle `middle` down, between `left` and
/// `right`, `shown` as far as it has risen in and not given way to a
/// countdown: how long the machine has been up, the figure in the scheme's
/// primary, and at the right a tick for each day up, the day under way
/// filling from the bottom.
fn draw_uptime(s: &mut Sheet, secs: u64, (left, right): (f32, f32), middle: f32, shown: f32) {
    let small = s.g(9.0);
    let y = middle - s.pen.capitals(0.0, small);
    let faint = s.ink(0.45 * shown);
    let primary = s.faded(s.pen.theme.primary).faded(shown);
    s.pen.write(
        s.scene,
        "up ",
        Point::new(left, y),
        Align::Start,
        small,
        faint,
    );
    let after = left + s.pen.width("up ", small);
    let figure = crate::units::Span::of(secs);
    s.pen.write_span(
        Family::Sans,
        s.scene,
        &figure,
        Point::new(after, y),
        Align::Start,
        small,
        primary,
    );

    let days = secs as f32 / 86_400.0;
    let (w, h, step) = (s.g(TICK.0), s.g(TICK.1), s.g(TICK_STEP));
    let first = right - WEEK as f32 * step + (step - w);
    let track = s.ink(0.12 * shown);
    for i in 0..WEEK {
        let x0 = first + i as f32 * step;
        let (top, bottom) = (middle - h / 2.0, middle + h / 2.0);
        s.scene.push(RoundedRect {
            p0: Point::new(x0, top),
            p1: Point::new(x0 + w, bottom),
            radii: [w / 2.0; 4],
            color: track,
        });
        let full = (days - i as f32).clamp(0.0, 1.0) * h;
        if full > 0.0 {
            // A sliver keeps its ends round without them crossing.
            s.scene.push(RoundedRect {
                p0: Point::new(x0, bottom - full),
                p1: Point::new(x0 + w, bottom),
                radii: [(w / 2.0).min(full / 2.0); 4],
                color: primary,
            });
        }
    }
    if days > WEEK as f32 {
        let size = s.g(8.0);
        let at = Point::new(first - s.g(4.0), middle - s.pen.capitals(0.0, size));
        s.pen
            .write(s.scene, &format!("{WEEK}+"), at, Align::End, size, faint);
    }
}

impl Power {
    /// `least` is the menu's least height, as [`least_height`] has it.
    pub fn new(
        settings: &PowerSettings,
        symbols: &Symbols,
        size: f32,
        fit: Fit,
        least: f32,
    ) -> Self {
        logind::ask();
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            orientation: fit.orientation,
            settings: settings.clone(),
            least,
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// `at` in the layout at the shipped size, on the menu whose top-left
    /// corner is `p0`.
    fn local(&self, at: Point, p0: Point) -> (f32, f32) {
        ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0))
    }

    /// The row `at` is on, on the menu whose top-left corner is `p0`.
    fn hit(&self, at: Point, p0: Point) -> Option<Row> {
        let (x, y) = self.local(at, p0);
        if !(0.0..=WIDTH).contains(&x) {
            return None;
        }
        let l = layout(&shown(&self.settings.entries));
        let on = |top: f32| y >= top && y < top + ROW;
        if on(l.awake) {
            return Some(Row::Awake);
        }
        (l.rows.into_iter())
            .find(|&(_, top)| on(top))
            .map(|(e, _)| Row::Entry(e))
    }

    /// Whether `at` is on the Stop button, which shows while an entry counts
    /// down, on the menu whose top-left corner is `p0`. The whole height of
    /// the line at the top counts, as the button is small.
    fn on_stop(&self, at: Point, p0: Point) -> bool {
        let (x, y) = self.local(at, p0);
        let right = WIDTH - STOP_RIGHT;
        counting() && (right - STOP.0..=right).contains(&x) && (PAD..=PAD + HEAD).contains(&y)
    }
}

impl Widget for Power {
    fn name(&self) -> &'static str {
        NAME
    }

    fn length(&self) -> f32 {
        (self.side + 2.0 * ROOM) * self.k
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let ink = pen.icons.rest(pen.theme);
        let side = self.side * self.k;
        pen.icon(scene, Symbol::Power, center, side, ink);
        if awake::on() {
            let color = icon_badge::color(pen, icon_badge::Kind::Awake);
            let badges = vec![(Inside::Symbol(Symbol::Cup), color)];
            icon_badge::stack(scene, pen, center, side, self.orientation, badges);
        }
    }

    fn show(&self, _now: &Zoned) -> String {
        names()
    }

    fn panel_size(&self) -> (f32, f32) {
        let l = layout(&shown(&self.settings.entries));
        (self.g(WIDTH), self.g(l.bottom).max(self.least))
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let entries = shown(&self.settings.entries);
        let l = layout(&entries);
        let countdown = self.settings.countdown;
        let now = Instant::now();
        let m = {
            let mut s = lock(&STATE);
            if pointer != s.pointer && s.counting.is_none() && s.ran.is_none() {
                match pointer.and_then(|at| self.hit(at, p0)) {
                    Some(e) => s.mark = Some(e),
                    // Gone from the menu, it takes its mark with it.
                    None if pointer.is_none() => s.mark = None,
                    None => {}
                }
                s.pointer = pointer;
            }
            let counting = s.counting.map(|(e, since)| {
                let gone = now.duration_since(since).as_secs_f32() / countdown.max(f32::EPSILON);
                (e, gone.clamp(0.0, 1.0))
            });
            let (mark, ran) = (s.mark, s.ran);
            let m = s.motion.get_or_insert_with(|| Motion::new(now, 1.0));
            m.step(now, &entries, mark, counting, ran, countdown);
            m.clone()
        };
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let t = s.pen.theme.clone();
        let alert = s.faded(t.alert);
        let (left, right) = (p0.x + s.g(INSET), p0.x + s.g(WIDTH - INSET));

        let head = m.head.value.clamp(0.0, 1.0);
        let swap = m.swap.value.clamp(0.0, 1.0);
        let middle = p0.y + s.g(PAD + HEAD / 2.0) + s.g(RISE) * (1.0 - m.head.value);
        let small = s.g(9.0);
        if swap < 1.0 {
            let y = middle - s.g(SWAP) * swap;
            draw_uptime(&mut s, uptime(), (left, right), y, head * (1.0 - swap));
        }
        if let Some((e, left_s)) = m.told.filter(|_| swap > 0.0) {
            let y = middle + s.g(SWAP) * (1.0 - swap);
            let text = format!("{} in {left_s} s", e.label());
            let at = Point::new(left, y - s.pen.capitals(0.0, small));
            s.pen.write(
                s.scene,
                &text,
                at,
                Align::Start,
                small,
                alert.faded(head * swap),
            );
            let x1 = p0.x + s.g(WIDTH - STOP_RIGHT);
            let (w, h) = (s.g(STOP.0), s.g(STOP.1));
            s.scene.push(RoundedRect {
                p0: Point::new(x1 - w, y - h / 2.0),
                p1: Point::new(x1, y + h / 2.0),
                radii: [s.g(5.0); 4],
                color: s.ink(0.08 * head * swap),
            });
            let key = s.g(8.0);
            let (word, esc) = (s.pen.width("Stop", small), s.pen.width("Esc", key));
            let gap = s.g(5.0);
            let x = x1 - w / 2.0 - (word + gap + esc) / 2.0;
            let at = Point::new(x, y - s.pen.capitals(0.0, small));
            let ink = s.ink(0.85 * head * swap);
            s.pen.write(s.scene, "Stop", at, Align::Start, small, ink);
            let at = Point::new(x + word + gap, y - s.pen.capitals(0.0, key));
            let ink = s.ink(0.5 * head * swap);
            s.pen.write(s.scene, "Esc", at, Align::Start, key, ink);
        }

        draw_awake(&mut s, &m.awake, l.awake);

        for &(y, under) in &l.dividers {
            let rise = m.rows[under as usize].rise.value;
            let top = p0.y + s.g(y) + s.g(RISE) * (1.0 - rise);
            s.scene.push(RoundedRect {
                p0: Point::new(left, top),
                p1: Point::new(right, top + 1.0),
                radii: [0.0; 4],
                color: s.ink(0.08 * rise.clamp(0.0, 1.0)),
            });
        }

        for &(e, top) in &l.rows {
            let r = &m.rows[e as usize];
            let rise = r.rise.value.clamp(0.0, 1.0);
            let (lit, armed) = (r.lit.value.clamp(0.0, 1.0), r.armed.value.clamp(0.0, 1.0));
            let y0 = p0.y + s.g(top) + s.g(RISE) * (1.0 - r.rise.value);
            let middle = y0 + s.g(ROW) / 2.0;
            let alert = alert.faded(rise);
            let ground = RoundedRect {
                p0: Point::new(p0.x + s.g(5.0), y0 + s.g(2.0)),
                p1: Point::new(p0.x + s.g(WIDTH - 5.0), y0 + s.g(ROW - 2.0)),
                radii: [s.g(7.0); 4],
                color: s.ink(0.0),
            };
            let ground = |color| RoundedRect { color, ..ground };
            s.scene.push(ground(s.ink(0.06 * lit * rise)));
            let tint = 0.09 * armed + 0.12 * r.flash.value.max(0.0);
            s.scene.push(ground(s.faded(t.alert.alpha(tint * rise))));

            let size = s.g(12.0);
            let ink = s.ink(0.92 * rise).mix(alert, armed);
            let at = Point::new(left + s.g(NUDGE) * lit, middle - s.pen.capitals(0.0, size));
            s.pen.write(s.scene, e.label(), at, Align::Start, size, ink);

            let text = |c: Cap| match c {
                Cap::Key => e.key().to_string(),
                Cap::Seconds(n) => n.to_string(),
            };
            let (now_text, before_text) = (text(r.cap), text(r.before));
            let roll = r.roll.value;
            let size = s.g(8.5);
            let mut figures = s.pen.width(&now_text, size);
            if roll < 1.0 {
                figures = figures.max(s.pen.width(&before_text, size));
            }
            let wide = s.g(CAP).max(figures + s.g(5.0));
            let cap_right = right - s.g(ICON + APART);
            let color = s.ink(0.25 * rise).mix(alert, armed);
            let cap = key_cap(&s, cap_right, middle, wide, color);
            s.scene.push(cap.outline(s.g(0.9), cap.color));
            let ink = s.ink(0.55 * rise).mix(alert, armed);
            let x = cap_right - wide / 2.0;
            let y = middle - s.pen.capitals(0.0, size);
            let outer = s.scene.set_window(None);
            let window = Window::new([cap.p0, cap.p1]);
            s.scene
                .set_window(Some(outer.map_or(window, |o| window.within(o))));
            if roll < 1.0 {
                let at = Point::new(x, y - s.g(ROLL) * roll);
                let ink = ink.faded((1.0 - 1.6 * roll).clamp(0.0, 1.0));
                s.pen
                    .write(s.scene, &before_text, at, Align::Middle, size, ink);
            }
            let at = Point::new(x, y + s.g(ROLL) * (1.0 - roll));
            let ink = ink.faded((1.3 * roll).clamp(0.0, 1.0));
            s.pen
                .write(s.scene, &now_text, at, Align::Middle, size, ink);
            s.scene.set_window(outer);

            let icon = Point::new(right - s.g(ICON) / 2.0, middle);
            let primary = s.faded(t.primary).faded(rise);
            let ink = s.ink(0.55 * rise).mix(primary, lit).mix(alert, armed);
            s.pen.icon(s.scene, e.symbol(), icon, s.g(ICON), ink);

            // The line fills as the seconds pass, rather than empties, so
            // that it reads as the entry coming closer.
            if armed > 0.0 {
                let (thick, above) = (s.g(LINE.0), s.g(LINE.1));
                let bottom = y0 + s.g(ROW) - above;
                let track = RoundedRect {
                    p0: Point::new(left, bottom - thick),
                    p1: Point::new(right, bottom),
                    radii: [thick / 2.0; 4],
                    color: s.ink(0.09 * armed * rise),
                };
                s.scene.push(track);
                let filled = (right - left) * r.line.value.clamp(0.0, 1.0);
                if filled > 0.0 {
                    s.scene.push(RoundedRect {
                        p1: Point::new(left + filled, bottom),
                        color: alert.faded(armed),
                        ..track
                    });
                }
            }
        }
    }

    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        if self.on_stop(at, p0) {
            return if stop() {
                Pressed::Redraw
            } else {
                Pressed::Nothing
            };
        }
        let typed = self.hit(at, p0).map(|row| match row {
            Row::Awake => switch(),
            Row::Entry(e) => press(e, &self.settings, true),
        });
        match typed {
            Some(Typed::Ran) => Pressed::Close,
            Some(Typed::Redraw) => Pressed::Redraw,
            None => Pressed::Nothing,
        }
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.on_stop(at, p0) || self.hit(at, p0).is_some()
    }

    fn follows_pointer(&self) -> bool {
        true
    }

    /// A countdown never runs with nothing on the screen to stop it. The
    /// rest stays as it was while the menu folds, and goes as it opens
    /// again.
    fn panel_closed(&self) {
        stop();
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }
}
