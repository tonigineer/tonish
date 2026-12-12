//! The power mode, as power-profiles-daemon keeps it: on the bar, a leaf
//! for the power saver, a gauge for balanced or a bolt for performance,
//! which the wheel steps through, and the gauge struck through without the
//! daemon; on its panel, a slider with a stop for each of the three modes,
//! those that can't be set now crossed out, under a header whose line
//! names the mode or says in the alert's colour why the slider is locked,
//! why a switch was refused, why performance is held back or which program
//! holds a mode, on a laptop, the switch that has balanced save more on
//! battery, and with a Kraken found, a row that opens the settings at the
//! NZXT presets. Not the power menu, which is `power`.
//!
//! The panel is the slider the user picked from a mockup of four: a knob
//! on a spring, which follows a drag and snaps to the nearest mode that can
//! be set at the release, along a track filled from the power saver's green
//! through the accent to performance's red. A refused switch springs the
//! knob back and shakes the slider. With no mode but the active one to set,
//! as while GameMode holds the CPU's governor at performance, the slider is
//! locked.

mod governor;
mod ppd;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::lines;
use super::sheet::{self, PAD, SPACE, Sheet};
use super::{Align, Fit, Pen, Pressed, Widget, grown};
use crate::config::Motion;
use crate::fonts::Family;
use crate::icons::symbols::{Symbol, Symbols};
use crate::motion::{Spring, smoothstep};
use governor::Governor;
pub(crate) use governor::reread as reread_governor;
pub use ppd::Mode;
#[cfg(test)]
pub(crate) use ppd::followed;
pub(crate) use ppd::{Held, follow, hold};
use ppd::{Refusal, Service};

pub const NAME: &str = "powermode";

/// Along the bar at the shipped size, at either end of the symbol.
const ROOM: f32 = 6.0;
/// The panel at the shipped size: as wide as the panels with a heading,
/// narrower than the others with a band, which hold figures beside its
/// title; where its tile starts, under the band's one line under the title,
/// and the tile's height; how far in from the tile's sides the first stop
/// and the last are; the middles of the stops' symbols, of the track and of
/// the names, down from the tile's top; a tile's title and what says more
/// under it, for the battery's switch, and the room under that; and under
/// the last tile.
const WIDTH: f32 = sheet::WIDTH;
const TOP: f32 = 56.0;
const TILE: f32 = 102.0;
const ENDS: f32 = 34.0;
const SYMBOLS_AT: f32 = 28.0;
const TRACK_AT: f32 = 62.0;
const NAMES_AT: f32 = 86.0;
const TITLE: f32 = 30.0;
const NZXT_ROW: f32 = 36.0;
const NOTE: f32 = 22.0;
const UNDER_NOTE: f32 = 8.0;
const FOOT: f32 = 16.0;
/// The slider's parts at the shipped size: a stop's symbol, which the stop
/// nearest the knob lifts by `LIFT` and grows by `GROW` of its size; the
/// names' size, and the line through a name crossed out; the track's
/// thickness and its dots'; the knob's diameter and the ring round it,
/// smaller than the mockup's, which the user found too large.
const SYMBOL: f32 = 18.0;
const LIFT: f32 = 5.0;
const GROW: f32 = 0.18;
const NAMES: f32 = 10.0;
const STRIKE: f32 = 1.0;
const TRACK: f32 = 6.0;
const DOT: f32 = 6.0;
const KNOB: f32 = 14.0;
const RING: f32 = 2.0;
/// How opaque the ring is; the glow round it, which nothing blurs here, so
/// that it is rounds laid over each other, each as opaque as `GLOW`, the
/// more of them the nearer the ring; and how far the glow reaches at the
/// shipped size, at the power saver and at performance, as the mockup's
/// blur did.
const RING_ALPHA: f32 = 0.35;
const GLOW_ROUNDS: usize = 10;
const GLOW: f32 = 0.03;
const GLOW_REACH: (f32, f32) = (6.0, 14.0);

// ── Motion ───────────────────────────────────────────────────────────────────

/// The knob after the pointer while the button is held, stiff so that it
/// keeps up, and to its mode once it is let go, softer and bouncing, as the
/// user tuned them in the mockup.
const DRAG: Motion = Motion {
    stiffness: 600.0,
    damping: 0.9,
};
const SNAP: Motion = Motion {
    stiffness: 300.0,
    damping: 0.62,
};
/// The header's symbol pops as a new mode shows: from `POP_FROM` of its
/// size, kicked at `POP_KICK` sizes a second, a little past 1.1 and
/// settling at 1 by about a third of a second.
const POP: Motion = Motion {
    stiffness: 420.0,
    damping: 0.6,
};
const POP_FROM: f32 = 0.82;
const POP_KICK: f32 = 9.0;
/// A wheel's step leans the knob `LEAN` of a stop towards its mode while
/// the daemon answers, for `LEANING` at least, so that a refusal shows as a
/// lean and a spring back rather than as a twitch; a release waits as long
/// on its mode. A refusal then shakes the slider, kicked at `SHAKE_KICK`
/// stops a second the other way: 3 pixels at the shipped size, then less
/// each way. In stops rather than in pixels, so that it counts as settled
/// at about 0.9 s rather than at 2.
const LEAN: f32 = 0.3;
const LEANING: Duration = Duration::from_millis(170);
const SHAKE: Motion = Motion {
    stiffness: 1200.0,
    damping: 0.15,
};
const SHAKE_KICK: f32 = 1.3;
/// A stop crossing out, or back in as when a game quits, without a bounce.
const CROSS: Motion = Motion {
    stiffness: 120.0,
    damping: 1.0,
};

#[derive(Clone, Debug, PartialEq)]
pub struct PowerMode {
    size: f32,
    k: f32,
    /// The icons' box, which its symbol on the bar fills.
    side: f32,
    /// What a touchpad scrolled short of a whole step, which the next
    /// scroll adds to.
    wheel: Cell<f32>,
    /// None until the panel is first drawn, so that it opens with the knob
    /// on the active mode rather than sliding there.
    slide: RefCell<Option<Slide>>,
}

/// The panel's springs, stepped at each of its draws. Places along the
/// slider are counted in stops from the first.
#[derive(Clone, Debug, PartialEq)]
struct Slide {
    knob: Spring,
    /// Where the pointer holds the knob, from a press on the slider until
    /// the button goes up.
    held: Option<f32>,
    /// The mode a release or the wheel asked for, when, and where the knob
    /// waits for the daemon's answer, until it has answered and the wait
    /// has shown.
    asked: Option<(Mode, Instant, f32)>,
    /// The mode the header names.
    shown: Option<Mode>,
    /// The size of the header's symbol, as a share of its own, which pops
    /// as a new mode shows.
    pop: Spring,
    /// How far the slider is shaken across, in stops.
    shake: Spring,
    /// How far each stop is crossed out, from none to all the way.
    crossed: [Spring; 3],
    /// When it was last stepped, none while it rests.
    stepped: Option<Instant>,
}

impl Slide {
    /// At rest on what `s` has active, with `stops` crossed out as they
    /// are.
    fn new(s: &Service, stops: &Stops) -> Self {
        Self {
            knob: Spring::new(s.active.map_or(0, Mode::stop) as f32),
            held: None,
            asked: None,
            shown: s.active,
            pop: Spring::new(1.0),
            shake: Spring::new(0.0),
            crossed: stops.crossed().map(Spring::new),
            stepped: None,
        }
    }

    /// Asks the daemon for `mode`, the knob waiting `at` for its answer.
    fn ask(&mut self, s: &Service, mode: Mode, at: f32) {
        self.asked = Some((mode, Instant::now(), at));
        ppd::set(s, mode, true);
    }

    /// Steps it to `now`, a draw of the panel showing `s` with `stops`,
    /// while the daemon is `asking` about a switch or since `refused` it.
    fn step(&mut self, s: &Service, stops: &Stops, now: Instant, asking: bool, refused: bool) {
        if let Some((mode, since, _)) = self.asked {
            let waited = now.saturating_duration_since(since) >= LEANING;
            if s.active == Some(mode) || (waited && !asking) {
                self.asked = None;
                if refused {
                    let back = (s.active.map(Mode::stop))
                        .map_or(1.0, |from| (from as f32 - mode.stop() as f32).signum());
                    self.shake.aim(0.0, SHAKE.stiffness, SHAKE.damping);
                    self.shake.velocity = back * SHAKE_KICK;
                }
            }
        }
        let aim = match (self.held, self.asked) {
            (Some(at), _) => Some((at, DRAG)),
            (None, Some((_, _, at))) => Some((at, SNAP)),
            (None, None) => s.active.map(|m| (m.stop() as f32, SNAP)),
        };
        if let Some((at, motion)) = aim {
            self.knob.aim(at, motion.stiffness, motion.damping);
        }
        for (crossed, to) in self.crossed.iter_mut().zip(stops.crossed()) {
            crossed.aim(to, CROSS.stiffness, CROSS.damping);
        }
        if s.active != self.shown {
            self.shown = s.active;
            self.pop = Spring::new(POP_FROM);
            self.pop.velocity = POP_KICK;
            self.pop.aim(1.0, POP.stiffness, POP.damping);
        }
        // From rest, the first step counts from this draw rather than from
        // the last one, long ago.
        if let Some(then) = self.stepped {
            let dt = now.saturating_duration_since(then).as_secs_f32();
            let springs = [&mut self.knob, &mut self.pop, &mut self.shake];
            for spring in springs.into_iter().chain(&mut self.crossed) {
                spring.step(dt);
            }
        }
        let waiting =
            (self.asked).is_some_and(|(_, at, _)| now.saturating_duration_since(at) < LEANING);
        let moving = waiting
            || [self.knob, self.pop, self.shake]
                .iter()
                .chain(&self.crossed)
                .any(|s| !s.settled());
        self.stepped = moving.then_some(now);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// Anywhere on the slider's tile, at this place along it.
    Slider(f32),
    Battery,
    /// The row that opens the settings at the NZXT presets.
    Nzxt,
}

/// The panel at the shipped size, which both draws it and finds what a
/// press is on, so that the two can't drift apart.
struct Layout {
    /// The slider's tile, from its top down to its bottom, where the daemon
    /// offers any mode.
    tile: Option<(f32, f32)>,
    /// The battery's tile, from its top down to its bottom, whose title
    /// line the switch takes.
    battery: Option<(f32, f32)>,
    /// The NZXT presets' row, from its top down to its bottom, while the
    /// NZXT widget has found a Kraken: each mode runs one, which the
    /// settings set.
    nzxt: Option<(f32, f32)>,
    bottom: f32,
}

/// The slider's first stop and its last, across the layout. There is a
/// stop for each of [`Mode::ALL`], whether the daemon offers it or not.
const ACROSS: [f32; 2] = [sheet::INSET + ENDS, WIDTH - sheet::INSET - ENDS];
const LAST: f32 = (Mode::ALL.len() - 1) as f32;

impl Layout {
    fn of(s: &Service) -> Self {
        let tile = (!s.modes.is_empty()).then_some((TOP, TOP + TILE));
        let above = tile.map_or(sheet::BAND_ALONE - FOOT, |(_, bottom)| bottom);
        let battery = battery_switch(s).map(|_| {
            let top = above + SPACE;
            (top, top + TITLE + NOTE + UNDER_NOTE)
        });
        let above = battery.map_or(above, |(_, bottom)| bottom);
        let nzxt =
            crate::widgets::nzxt::kraken().then_some((above + SPACE, above + SPACE + NZXT_ROW));
        Layout {
            tile,
            battery,
            nzxt,
            bottom: nzxt.map_or(above, |(_, bottom)| bottom),
        }
    }

    /// From one stop to the next.
    fn spacing(&self) -> f32 {
        (ACROSS[1] - ACROSS[0]) / LAST
    }

    /// Across the layout, `at` stops from the first.
    fn x(&self, at: f32) -> f32 {
        ACROSS[0] + at * self.spacing()
    }

    /// The place along the slider at `x` across the layout, no further than
    /// the first stop and the last.
    fn place(&self, x: f32) -> f32 {
        ((x - ACROSS[0]) / self.spacing()).clamp(0.0, LAST)
    }

    fn hit(&self, (x, y): (f32, f32)) -> Option<Hit> {
        let within = |[a, b]: [f32; 2], v: f32| (a..b).contains(&v);
        let across = [sheet::INSET, WIDTH - sheet::INSET];
        let slider = (self.tile)
            .filter(|&(top, bottom)| within(across, x) && within([top, bottom], y))
            .map(|_| Hit::Slider(self.place(x)));
        let battery = (self.battery)
            .filter(|&(top, _)| within(across, x) && within([top, top + TITLE], y))
            .map(|_| Hit::Battery);
        let nzxt = (self.nzxt)
            .filter(|&(top, bottom)| within(across, x) && within([top, bottom], y))
            .map(|_| Hit::Nzxt);
        slider.or(battery).or(nzxt)
    }
}

/// The colour of the slider at `at` stops from the first: each stop's
/// mode's, blending into the next between them as [`draw_fill`] lays
/// them, eased.
fn color_at(colors: &[Rgba], at: f32) -> Rgba {
    let Some(&first) = colors.first() else {
        return Rgba::from_rgb(0, 0, 0, 0.0);
    };
    (colors.iter().enumerate().skip(1)).fold(first, |c, (i, &next)| {
        c.mix(next, smoothstep(i as f32 - 1.0, i as f32, at))
    })
}

/// What holds performance back, in tonish's words where the daemon
/// documents a reason, and in the daemon's own where it doesn't, as it asks
/// of a reason it adds later.
fn held_back(reasons: &[String]) -> String {
    let words = reasons.iter().map(|reason| match reason.as_str() {
        "lap-detected" => "on your lap",
        "high-operating-temperature" => "running hot",
        other => other,
    });
    words.collect::<Vec<_>>().join(", ")
}

/// Why a mode can't be set now, which the panel crosses its stop out for.
#[derive(Clone, Debug, PartialEq)]
enum Barred {
    /// The daemon doesn't offer it.
    Missing,
    /// The CPU's governor takes no mode but performance, with who keeps it
    /// there.
    Pinned(&'static str),
    /// The daemon refused a switch to it since the panel opened, with why.
    Refused(String),
}

impl Barred {
    /// Why, short enough for the panel's header to say on one line after
    /// "Locked: ", where no mode but the active one can be set.
    fn words(&self) -> &str {
        match self {
            Barred::Missing => "no other mode offered",
            Barred::Pinned(why) => why,
            Barred::Refused(why) => why,
        }
    }

    /// What a message answers for `mode`.
    fn answer(&self, mode: Mode) -> String {
        match self {
            Barred::Missing => format!("this machine has no {} mode", mode.name()),
            other => format!("{} can't be set: {}", mode.name(), other.words()),
        }
    }
}

/// Why `mode` can't be set on `s` now, with the CPU's governor `g`, after
/// the daemon's `refusals` since the panel opened; none where it can.
fn barred(s: &Service, mode: Mode, g: &Governor, refusals: &[(Mode, Refusal)]) -> Option<Barred> {
    if !s.modes.contains(&mode) {
        return Some(Barred::Missing);
    }
    let refused = (refusals.iter().rev()).find_map(|(m, r)| (*m == mode).then_some(r));
    // A busy preference is the governor's doing, whatever the drivers, and
    // goes with the governor, as when GameMode puts it back after a game.
    let busy = refused == Some(&Refusal::Busy) && g.performance();
    if (mode != Mode::Performance && g.pins(s.cpu_driver.as_deref())) || busy {
        return Some(Barred::Pinned(g.why()));
    }
    match refused {
        Some(Refusal::Other(why)) => Some(Barred::Refused(why.clone())),
        _ => None,
    }
}

/// What the slider can do now: why each stop, in the order of
/// [`Mode::ALL`], can't be set, and the active mode's.
struct Stops {
    barred: [Option<Barred>; 3],
    active: Option<usize>,
}

impl Stops {
    fn of(s: &Service, g: &Governor, refusals: &[(Mode, Refusal)]) -> Self {
        Stops {
            barred: Mode::ALL.map(|mode| barred(s, mode, g, refusals)),
            active: s.active.map(Mode::stop),
        }
    }

    /// As the panel has them now.
    fn now(s: &Service) -> Self {
        Self::of(s, &governor::governor(), &ppd::refusals())
    }

    /// How far each stop is to be crossed out.
    fn crossed(&self) -> [f32; 3] {
        (self.barred.each_ref()).map(|b| if b.is_some() { 1.0 } else { 0.0 })
    }

    /// The stops that can be set, from the first.
    fn open(&self) -> impl DoubleEndedIterator<Item = usize> + '_ {
        (0..Mode::ALL.len()).filter(|&i| self.barred[i].is_none())
    }

    /// Why the slider is locked, where no mode but the active one can be
    /// set: the governor before a refusal, and either before a mode not
    /// offered, which says the least.
    fn locked(&self) -> Option<&Barred> {
        let others = (0..Mode::ALL.len()).filter(|&i| Some(i) != self.active);
        let why: Option<Vec<&Barred>> = others.map(|i| self.barred[i].as_ref()).collect();
        why?.into_iter().min_by_key(|b| match b {
            Barred::Pinned(_) => 0,
            Barred::Refused(_) => 1,
            Barred::Missing => 2,
        })
    }

    /// `at` along the slider, within the stops that can be set, where the
    /// knob can be held; as it is where none can.
    fn within(&self, at: f32) -> f32 {
        match (self.open().next(), self.open().next_back()) {
            (Some(first), Some(last)) => at.clamp(first as f32, last as f32),
            _ => at,
        }
    }

    /// The mode that can be set whose stop is nearest `at`.
    fn nearest(&self, at: f32) -> Option<Mode> {
        let distance = |i: &usize| (*i as f32 - at).abs();
        (self.open())
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .map(|i| Mode::ALL[i])
    }

    /// The mode `by` stops that can be set on from the active one, toward
    /// performance, and no further than the last such stop that way; none
    /// where there is none that way.
    fn step(&self, by: i64) -> Option<Mode> {
        let from = self.active?;
        let ahead: Vec<usize> = match by.signum() {
            1 => self.open().filter(|&i| i > from).collect(),
            -1 => self.open().rev().filter(|&i| i < from).collect(),
            _ => return None,
        };
        let k = (by.unsigned_abs() as usize).min(ahead.len());
        ahead.get(k.checked_sub(1)?).map(|&i| Mode::ALL[i])
    }
}

/// The mode a message switches `s` to: `mode`, or where none is named, the
/// next after the active one that can be set, round from performance to
/// the power saver; or why it switches to none.
fn choose(s: &Service, mode: Option<Mode>, stops: &Stops) -> Result<Mode, String> {
    if let Some(mode) = mode {
        return match &stops.barred[mode.stop()] {
            None => Ok(mode),
            Some(why) => Err(why.answer(mode)),
        };
    }
    if s.modes.is_empty() {
        return Err("power-profiles-daemon offers no power mode".into());
    }
    let (from, n) = (stops.active.map_or(0, |i| i + 1), Mode::ALL.len());
    let round = (0..n)
        .map(|k| (from + k) % n)
        .filter(|&i| Some(i) != stops.active);
    // Where none can be set, why the first offered can't.
    let mut why = None;
    for i in round {
        match &stops.barred[i] {
            None => return Ok(Mode::ALL[i]),
            Some(Barred::Missing) => {}
            Some(barred) => {
                why.get_or_insert_with(|| barred.answer(Mode::ALL[i]));
            }
        }
    }
    Err(why.unwrap_or_else(|| "power-profiles-daemon offers no other power mode".into()))
}

/// Switches to `mode`, or else to the next mode that can be set, waiting at
/// most `timeout` for the daemon to answer, as a message does to say which
/// mode it set or why it set none. A mode the panel crosses out is answered
/// for without asking the daemon.
pub(crate) fn switch(mode: Option<Mode>, timeout: Duration) -> Result<Mode, String> {
    ppd::switch(timeout, move |s| {
        let stops = Stops::of(s, &governor::read_now(), &ppd::refusals());
        choose(s, mode, &stops)
    })
}

/// Why [`switch`] to `mode`, or else to the next mode, would set none now,
/// in the words of the panel's header, as "Locked: GameMode holds
/// performance", which the command line crosses the message's row out
/// with; none where it would set one, and before the daemon is first read.
/// It takes the daemon as last read and GameMode's count as heard, rather
/// than asking either as [`switch`] does, so that the command line can ask
/// it of every row as it opens, on the shell's thread.
pub(crate) fn unswitched(mode: Option<Mode>) -> Option<String> {
    let s = match ppd::service()? {
        Ok(s) => s,
        Err(_) => return Some(NO_DAEMON.into()),
    };
    let stops = Stops::of(&s, &governor::now(), &ppd::refusals());
    choose(&s, mode, &stops).err()?;
    Some(match mode.map(|m| (m, &stops.barred[m.stop()])) {
        Some((m, Some(Barred::Missing))) => format!("This machine has no {} mode", m.name()),
        Some((_, Some(why))) => format!("Locked: {}", why.words()),
        // The next: no mode but the active one can be set, which the
        // header says as the slider's lock.
        _ => header_line(&s, s.active, stops.locked(), None).0,
    })
}

/// The active mode, as the daemon last said, which the NZXT presets follow;
/// none where it hasn't, or names a mode tonish doesn't know.
pub(crate) fn active() -> Option<Mode> {
    ppd::service()?.ok()?.active
}

/// Whether the daemon was read, or found missing, since it was first
/// followed.
pub(crate) fn known() -> bool {
    ppd::service().is_some()
}

/// The modes as the NZXT panel's chips offer them, which switch the mode as
/// the slider does: which can't be set now, and what the slider's header
/// says in the alert's colour, such as why it is locked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offered {
    /// In the order of [`Mode::ALL`].
    barred: [bool; 3],
    pub alert: Option<String>,
}

impl Offered {
    /// Whether `mode` can't be set now.
    pub fn barred(&self, mode: Mode) -> bool {
        self.barred[mode.stop()]
    }
}

/// What the NZXT panel's chips and the command line's rows say without the
/// daemon.
const NO_DAEMON: &str = "Locked: power-profiles-daemon isn't running";

/// What the NZXT panel's chips offer now. Without the daemon, every mode
/// but balanced, which the presets follow then, is barred; before it is
/// first read, none is, so that the chips don't flash crossed out.
pub(crate) fn offered() -> Offered {
    let s = match ppd::service() {
        Some(Ok(s)) => s,
        Some(Err(_)) => {
            return Offered {
                barred: Mode::ALL.map(|m| m != Mode::Balanced),
                alert: Some(NO_DAEMON.into()),
            };
        }
        None => {
            return Offered {
                barred: [false; 3],
                alert: None,
            };
        }
    };
    let stops = Stops::now(&s);
    let locked = stops.locked();
    let (line, alert) = header_line(&s, s.active, locked, ppd::refused().as_ref());
    let alert = match (alert, locked) {
        (true, _) => Some(line),
        // Where the daemon offers no mode, the header says so plainly.
        (false, Some(why)) => Some(format!("Locked: {}", why.words())),
        (false, None) => None,
    };
    Offered {
        barred: stops.barred.each_ref().map(Option::is_some),
        alert,
    }
}

/// Switches to `mode` from the NZXT panel's chips, as a release on the
/// slider does: the daemon's refusal stays for the header to say. Returns
/// whether it asked, which it doesn't for one that can't be set, nor for
/// the active mode.
pub(crate) fn ask(mode: Mode) -> bool {
    let Some(Ok(s)) = ppd::service() else {
        return false;
    };
    if s.active == Some(mode) || Stops::now(&s).barred[mode.stop()].is_some() {
        return false;
    }
    ppd::set(&s, mode, true);
    true
}

/// A panel that switches the mode closed: the next opens without the
/// refusals, which are long past by then.
pub(crate) fn forget_refusals() {
    ppd::forget_refusals();
}

/// Whether the daemon or the CPU's governor changed since this was last
/// asked, which the shell asks after each nudge, to draw the widget again.
pub(crate) fn changed() -> bool {
    // Both asked, so that each forgets its change.
    ppd::changed() | governor::changed()
}

/// The header's line under its title, and whether it is in the alert's
/// colour: why the slider is `locked`, that the daemon `refused` the last
/// press, why performance is held back, or the first program that holds a
/// mode, in that order, each in few enough words for the one line; else
/// the mode `shown`.
fn header_line(
    s: &Service,
    shown: Option<Mode>,
    locked: Option<&Barred>,
    refused: Option<&Refusal>,
) -> (String, bool) {
    if s.modes.is_empty() {
        return ("power-profiles-daemon offers no mode".into(), false);
    }
    if let Some(why) = locked {
        return (format!("Locked: {}", why.words()), true);
    }
    if let Some(why) = refused {
        return (format!("Not switched: {}", why.words()), true);
    }
    if s.active == Some(Mode::Performance) && !s.degraded.is_empty() {
        return (format!("Held back: {}", held_back(&s.degraded)), true);
    }
    if let Some(hold) = s.holds.first() {
        return (hold_line(hold), true);
    }
    match shown {
        Some(mode) => (mode.title().into(), false),
        None => ("A mode tonish doesn't know".into(), false),
    }
}

/// A hold's words, such as "Steam holds Performance", without its reason,
/// which the hover gives.
fn hold_line(h: &ppd::Hold) -> String {
    let mode = Mode::from_name(&h.profile).map_or(h.profile.as_str(), |m| m.title());
    format!("{} holds {mode}", app_name(&h.app))
}

/// A program's name from the ID it holds a mode by, the last part of a
/// reversed domain such as `com.valvesoftware.Steam`, which would take a
/// line of its own.
fn app_name(id: &str) -> &str {
    id.rsplit('.').next().unwrap_or(id)
}

/// What `tonish msg powermode show` prints of `service`.
fn shown(service: Option<&Service>) -> String {
    match service {
        Some(s) => s.active.map_or("unknown", Mode::name).into(),
        None => "no power-profiles-daemon".into(),
    }
}

/// What `tonish msg powermode show` prints while nothing follows the
/// daemon, read now, waiting at most `timeout` for it.
pub(crate) fn show_now(timeout: Duration) -> String {
    shown(ppd::read_now(timeout).as_ref())
}

/// Whether the CPU's governor read now leaves power-profiles-daemon no
/// mode but performance, as GameMode's does during a game on some drivers.
/// Before the daemon is read, as while nothing follows it, its CPU driver
/// is unknown, and the governor's own driver decides.
pub(crate) fn governor_pins() -> bool {
    let g = governor::now();
    match ppd::service() {
        Some(Ok(s)) => g.pins(s.cpu_driver.as_deref()),
        _ => g.refuses_preferences(),
    }
}

/// How many switches the daemon took from tonish, from a message, the
/// slider, the wheel or the NZXT panel's chips, but not the game mode's
/// holds, which switch nothing by hand.
pub(crate) fn switches() -> u32 {
    ppd::switches()
}

/// What a message to the NZXT devices comes to while the CPU's governor
/// keeps the power mode from a mode, as GameMode's does during a game on
/// some drivers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pinned {
    /// The governor keeps the power mode from it: the devices run its
    /// preset alone, the CPU staying at performance while the holder named
    /// holds it.
    Alone(Mode, &'static str),
    /// The power mode switches to it, or answers why not, as to
    /// performance, which the governor leaves open.
    Switch(Mode),
}

/// What a message to the NZXT devices that switches to `mode`, or else to
/// the next mode after `from`, the one whose preset they run, comes to now;
/// none where the governor keeps the power mode from no mode, or the daemon
/// wasn't read, and the message switches the power mode as any does. The
/// next is round from performance to the power saver, past the modes the
/// daemon doesn't offer, but not past those the governor keeps it from,
/// whose presets the devices run alone. It takes the daemon as last read
/// rather than asking it, since the devices found have it followed.
pub(crate) fn pinned(mode: Option<Mode>, from: Mode) -> Option<Pinned> {
    let s = ppd::service()?.ok()?;
    let g = governor::now();
    let stops = Stops::of(&s, &g, &ppd::refusals());
    let pinned = |m: Mode| matches!(stops.barred[m.stop()], Some(Barred::Pinned(_)));
    if !Mode::ALL.into_iter().any(pinned) {
        return None;
    }
    let mode = mode.unwrap_or_else(|| {
        let n = Mode::ALL.len();
        (1..=n)
            .map(|k| Mode::ALL[(from.stop() + k) % n])
            .find(|m| stops.barred[m.stop()] != Some(Barred::Missing))
            .unwrap_or(from)
    });
    Some(if pinned(mode) {
        Pinned::Alone(mode, g.holder())
    } else {
        Pinned::Switch(mode)
    })
}

/// The battery's switch shows only where balanced can follow a battery the
/// machine has.
fn battery_switch(s: &Service) -> Option<bool> {
    s.battery_aware.filter(|_| s.battery)
}

/// A mode's colour in `theme`, as the meters take theirs from low to high:
/// the power saver's good, balanced's the accent and performance's bad.
pub(crate) fn mode_color(theme: &crate::theme::Theme, mode: Mode) -> Rgba {
    match mode {
        Mode::PowerSaver => theme.good,
        Mode::Balanced => theme.primary,
        Mode::Performance => theme.bad,
    }
}

impl PowerMode {
    /// Its settings are its capsule and its look alone, which the bar
    /// gives it.
    pub fn new(symbols: &Symbols, size: f32, fit: Fit) -> Self {
        Self {
            size,
            k: fit.scale(symbols.side.max(size * super::LINE)),
            side: symbols.side,
            wheel: Cell::new(0.0),
            slide: RefCell::new(None),
        }
    }

    pub(crate) fn across(&self) -> f32 {
        self.side.max(self.size * super::LINE) * self.k
    }

    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    /// The daemon, where it was read.
    fn service(&self) -> Option<Service> {
        ppd::service()?.ok()
    }

    /// What a press at `at` on the panel whose top left corner is `p0` is
    /// on.
    fn hit(&self, s: &Service, at: Point, p0: Point) -> Option<Hit> {
        let local = ((at.x - p0.x) / self.g(1.0), (at.y - p0.y) / self.g(1.0));
        Layout::of(s).hit(local)
    }

    /// The whole steps the wheel's `steps` make with what it scrolled short
    /// of one before, down being positive.
    fn notches(&self, steps: f32) -> i64 {
        // A touchpad scrolls in fractions of a step.
        let total = self.wheel.get() + steps;
        let whole = total.trunc();
        self.wheel.set(total - whole);
        whole as i64
    }

    /// The panel as it is at `now`, which steps its springs.
    fn draw_card(
        &self,
        scene: &mut Scene,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
        now: Instant,
    ) {
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let (left, right) = (s.left(), s.right());
        let (face, big) = (Family::Sans.into(), s.g(sheet::PAIR_BIG));
        let service = match ppd::service() {
            Some(Ok(service)) => service,
            other => {
                let why = match other {
                    Some(Err(_)) => "power-profiles-daemon isn't running",
                    _ => "Looking for power-profiles-daemon…",
                };
                s.band((Symbol::GaugeOff, "Power mode", Some(why)), &[], face, big);
                return;
            }
        };
        let refused = ppd::refused();
        let l = Layout::of(&service);
        let stops = Stops::now(&service);
        let mut slide = self.slide.borrow_mut();
        let slide = slide.get_or_insert_with(|| Slide::new(&service, &stops));
        if let (Some(_), Some(at)) = (slide.held, pointer) {
            slide.held = Some(stops.within(l.place((at.x - p0.x) / self.g(1.0))));
        }
        slide.step(&service, &stops, now, ppd::asking(), refused.is_some());
        let symbol = slide.shown.map_or(Symbol::Gauge, Mode::symbol);
        let (chip, ink) = (slide.pop.value, s.faded(s.pen.theme.primary));
        let mark = |scene: &mut Scene, pen: &mut Pen, centre, side: f32| {
            pen.icon(scene, symbol, centre, side * chip, ink);
        };
        let title = ("Power mode", None);
        s.marked_band((mark, s.pen.theme.primary), title, &[], face, big);
        let locked = stops.locked();
        let (line, alert) = header_line(&service, slide.shown, locked, refused.as_ref());
        let ink = if alert {
            s.faded(s.pen.theme.alert)
        } else {
            s.ink(0.5)
        };
        s.band_line(&line, ink);
        let lit = pointer.and_then(|at| self.hit(&service, at, p0));
        if let Some((top, bottom)) = l.tile {
            s.tile(left, right, top, bottom);
            draw_slider(&mut s, &l, top, slide);
        }
        if let (Some((top, bottom)), Some(on)) = (l.battery, battery_switch(&service)) {
            s.tile(left, right, top, bottom);
            s.tile_title(left, right, top, "Follow the battery", "");
            lines::draw_switch(&mut s, top, on, lit == Some(Hit::Battery));
            note(&mut s, top + TITLE, "Balanced saves more power on battery");
        }
        if let Some((top, bottom)) = l.nzxt {
            draw_nzxt(&mut s, (top, bottom), lit == Some(Hit::Nzxt));
        }
    }
}

/// The slider in its tile from `top` down, shaken across and its knob
/// where `slide` has them: a stop's symbol over the track for each mode,
/// the track filled up to the knob, and the modes' names under it; the
/// stop nearest the knob in its mode's colour, lifted and grown, and its
/// name brighter; a stop that can't be set faint, its symbol struck through
/// and its name crossed out.
fn draw_slider(s: &mut Sheet, l: &Layout, top: f32, slide: &Slide) {
    let shaken = slide.shake.value * l.spacing();
    let x = |s: &Sheet, at: f32| s.p0.x + s.g(l.x(at) + shaken);
    let y = |s: &Sheet, down: f32| s.p0.y + s.g(top + down);
    let colors: Vec<Rgba> = (Mode::ALL.iter())
        .map(|&m| s.faded(mode_color(s.pen.theme, m)))
        .collect();
    let knob = slide.knob.value;
    // Each stop's share of the knob, 1 on it and none from two thirds of a
    // stop away.
    let near = |i: usize| (1.0 - (knob - i as f32).abs() * 1.5).clamp(0.0, 1.0);
    let size = s.g(NAMES);
    let room = s.g(l.spacing().min(WIDTH / 3.0));
    for (i, &mode) in Mode::ALL.iter().enumerate() {
        let (on, crossed) = (near(i), slide.crossed[i].value.clamp(0.0, 1.0));
        let ink = s.ink(0.45).mix(colors[i], on * (1.0 - crossed));
        let at = Point::new(x(s, i as f32), y(s, SYMBOLS_AT - LIFT * on));
        let side = s.g(SYMBOL) * (1.0 + GROW * on);
        // The symbol fades into the one struck through, so that a stop
        // crosses out, and back in, with a glide.
        if crossed < 1.0 {
            let ink = ink.faded(1.0 - crossed);
            s.pen.icon(s.scene, mode.symbol(), at, side, ink);
        }
        if crossed > 0.0 {
            s.pen
                .icon(s.scene, mode.struck(), at, side, ink.faded(crossed));
        }
        let name = s.pen.fit_in(Family::Sans, mode.label(), room, size);
        let middle = y(s, NAMES_AT);
        let at = Point::new(x(s, i as f32), middle - s.pen.capitals(0.0, size));
        let ink = s.ink((0.4 + 0.5 * on) * (1.0 - 0.4 * crossed));
        s.pen.write(s.scene, &name, at, Align::Middle, size, ink);
        // The line through the name draws from its start as it crosses out.
        if crossed > 0.0 {
            let w = s.pen.width(&name, size);
            let (x0, half) = (at.x - w / 2.0, s.g(STRIKE) / 2.0);
            s.scene.push(RoundedRect {
                p0: Point::new(x0, middle - half),
                p1: Point::new(x0 + w * crossed, middle + half),
                radii: [half; 4],
                color: ink,
            });
        }
    }
    let middle = y(s, TRACK_AT);
    let half = s.g(TRACK) / 2.0;
    let ends = [x(s, 0.0), x(s, LAST)];
    s.scene.push(RoundedRect {
        p0: Point::new(ends[0] - half, middle - half),
        p1: Point::new(ends[1] + half, middle + half),
        radii: [half; 4],
        color: s.ink(0.08),
    });
    let reach = x(s, knob.clamp(0.0, LAST));
    draw_fill(
        s,
        [ends[0] - half, reach],
        (middle, half),
        l,
        &colors,
        shaken,
    );
    for i in 0..Mode::ALL.len() {
        let center = Point::new(x(s, i as f32), middle);
        let color = s.ink(0.25);
        s.scene.push(Circle {
            center,
            r: s.g(DOT) / 2.0,
            color,
        });
    }
    let center = Point::new(x(s, knob.clamp(-0.1, LAST + 0.1)), middle);
    let color = color_at(&colors, knob);
    let r = s.g(KNOB / 2.0 + RING);
    let towards = (knob / LAST).clamp(0.0, 1.0);
    let reach = GLOW_REACH.0 + (GLOW_REACH.1 - GLOW_REACH.0) * towards;
    for k in 1..=GLOW_ROUNDS {
        let out = reach * k as f32 / GLOW_ROUNDS as f32;
        s.scene.push(Circle {
            center,
            r: r + s.g(out),
            color: color.faded(GLOW),
        });
    }
    s.scene.push(Circle {
        center,
        r,
        color: color.faded(RING_ALPHA),
    });
    let color = s.faded(s.pen.theme.on_surface);
    s.scene.push(Circle {
        center,
        r: s.g(KNOB / 2.0),
        color,
    });
}

/// The track from `x0` to `x1` across, its middle and half its thickness
/// `(middle, half)`, in a blend of each stop's mode's colour: the first
/// all the way, each next one over it, showing more and more from the stop
/// before its own, as no gradient is drawn here.
fn draw_fill(
    s: &mut Sheet,
    [x0, x1]: [f32; 2],
    (middle, half): (f32, f32),
    l: &Layout,
    colors: &[Rgba],
    shaken: f32,
) {
    let rect = RoundedRect {
        p0: Point::new(x0, middle - half),
        p1: Point::new(x1, middle + half),
        radii: [half; 4],
        color: colors[0],
    };
    s.scene.push(rect);
    let stops: Vec<f32> = (0..colors.len())
        .map(|i| s.p0.x + s.g(l.x(i as f32) + shaken))
        .collect();
    for (pair, &color) in stops.windows(2).zip(&colors[1..]) {
        let [start, end] = [pair[0], pair[1]];
        if x1 <= start {
            break;
        }
        let window = [
            Point::new(start, middle - half),
            Point::new(x1, middle + half),
        ];
        let before = sheet::clip(s.scene, window, [end - start, 0.0, 0.0, 0.0]);
        s.scene.push(RoundedRect { color, ..rect });
        s.scene.set_window(before);
    }
}

/// The NZXT presets' row, a tile from `top` to `bottom`, lit under the
/// pointer: the droplet, its name and what a press does.
fn draw_nzxt(s: &mut Sheet, (top, bottom): (f32, f32), lit: bool) {
    let (left, right) = (s.left(), s.right());
    s.tile(left, right, top, bottom);
    if lit {
        let ink = s.ink(0.04);
        s.scene.push(RoundedRect {
            p0: s.at(left, top),
            p1: s.at(right, bottom),
            radii: [s.g(10.0); 4],
            color: ink,
        });
    }
    let middle = s.p0.y + s.g((top + bottom) / 2.0);
    let x = left + s.g(PAD);
    let ink = s.faded(s.pen.theme.primary);
    let side = s.g(14.0);
    (s.pen).icon(
        s.scene,
        Symbol::Droplet,
        Point::new(x + side / 2.0, middle),
        side,
        ink,
    );
    let size = s.g(10.5);
    let y = middle - s.pen.capitals(0.0, size);
    let ink = s.ink(0.85);
    let at = Point::new(x + side + s.g(8.0), y);
    s.pen
        .write(s.scene, "NZXT presets", at, Align::Start, size, ink);
    let chevron = Point::new(right - s.g(PAD + 4.0), middle);
    let ink = s.ink(0.45);
    s.pen
        .icon(s.scene, Symbol::ChevronRight, chevron, s.g(9.0), ink);
    let size = s.g(9.5);
    let at = Point::new(chevron.x - s.g(10.0), middle - s.pen.capitals(0.0, size));
    s.pen
        .write(s.scene, "In the settings", at, Align::End, size, ink);
}

/// A faint line of what says more, in a tile, from `top` down.
fn note(s: &mut Sheet, top: f32, text: &str) {
    let size = s.g(10.0);
    let room = s.right() - s.left() - 2.0 * s.g(PAD);
    let text = s.pen.fit_in(Family::Sans, text, room, size);
    let middle = s.p0.y + s.g(top + NOTE / 2.0);
    let at = Point::new(s.left() + s.g(PAD), middle - s.pen.capitals(0.0, size));
    let ink = s.ink(0.5);
    s.pen.write(s.scene, &text, at, Align::Start, size, ink);
}

impl Widget for PowerMode {
    fn name(&self) -> &'static str {
        NAME
    }

    /// The same with the daemon or without, so that the bar keeps its
    /// layout as the daemon comes and goes.
    fn length(&self) -> f32 {
        (self.side + 2.0 * ROOM) * self.k
    }

    /// Nothing until the daemon is first read, which a struck-through
    /// gauge a moment before the mode would only flash.
    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        let Some(read) = ppd::service() else {
            return;
        };
        let rest = pen.icons.rest(pen.theme);
        let (symbol, ink) = match read {
            Ok(s) => (s.active.map_or(Symbol::Gauge, Mode::symbol), rest),
            Err(_) => (Symbol::GaugeOff, rest.faded(0.5)),
        };
        pen.icon(scene, symbol, center, self.side * self.k, ink);
    }

    fn show(&self, _now: &Zoned) -> String {
        shown(self.service().as_ref())
    }

    /// Where the other panels with a band have it, grown as the panel is.
    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = sheet::PAIR_BUTTON;
        (self.g(x), self.g(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        let h = (self.service()).map_or(sheet::BAND_ALONE, |s| Layout::of(&s).bottom + FOOT);
        (self.g(WIDTH), self.g(h))
    }

    /// The mode, why performance is held back and who holds a mode, which
    /// the bar shows only by the symbol.
    fn facts(&self, _now: &Zoned) -> Option<super::Facts> {
        use super::hover::{Mark, Tone};
        let Some(s) = self.service() else {
            let mark = Mark::Symbol(Symbol::GaugeOff);
            return Some(super::Facts::lead(mark, Tone::Faint, "Power mode", "none"));
        };
        let (symbol, title) = match s.active {
            Some(mode) => (mode.symbol(), mode.title()),
            None => (Symbol::Gauge, "unknown"),
        };
        let mut h = super::Facts::lead(Mark::Symbol(symbol), Tone::Accent, "Power mode", title);
        if s.active == Some(Mode::Performance) && !s.degraded.is_empty() {
            let mark = Mark::Symbol(Symbol::Bolt);
            h = h.fact(mark, Tone::Alert, "Held back", held_back(&s.degraded));
        }
        for hold in &s.holds {
            let mode = Mode::from_name(&hold.profile);
            let mark = Mark::Symbol(mode.map_or(Symbol::Gauge, Mode::symbol));
            let held = mode.map_or_else(|| hold.profile.clone(), |m| m.title().into());
            h = h.fact(mark, Tone::Second, app_name(&hold.app), held);
        }
        Some(h)
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        self.draw_card(scene, p0, fade, pointer, pen, Instant::now());
    }

    /// On the slider, the knob goes to the pointer and follows it until
    /// the release, as the sound's and the brightness's tracks do, as far
    /// as the stops that can be set reach; nothing where the slider is
    /// locked.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        let Some(s) = self.service() else {
            return Pressed::Nothing;
        };
        match self.hit(&s, at, p0) {
            Some(Hit::Slider(place)) => {
                let stops = Stops::now(&s);
                if stops.locked().is_some() {
                    return Pressed::Nothing;
                }
                if let Some(slide) = self.slide.borrow_mut().as_mut() {
                    slide.held = Some(stops.within(place));
                    slide.asked = None;
                }
            }
            Some(Hit::Battery) => {
                let on = battery_switch(&s).unwrap_or(false);
                ppd::set_battery_aware(&s, !on);
            }
            Some(Hit::Nzxt) => return Pressed::Settings(crate::widgets::nzxt::NAME),
            None => return Pressed::Nothing,
        }
        Pressed::Redraw
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        let Some(s) = self.service() else {
            return false;
        };
        match self.hit(&s, at, p0) {
            Some(Hit::Slider(_)) => Stops::now(&s).locked().is_none(),
            Some(Hit::Battery | Hit::Nzxt) => true,
            None => false,
        }
    }

    /// The knob snaps to the mode that can be set nearest where it was let
    /// go, and asks the daemon for it where it is a new one.
    fn release_panel(&self) {
        let mut slide = self.slide.borrow_mut();
        let (Some(slide), Some(s)) = (slide.as_mut(), self.service()) else {
            return;
        };
        let Some(at) = slide.held.take() else {
            return;
        };
        let Some(mode) = Stops::now(&s).nearest(at) else {
            return;
        };
        if Some(mode) != s.active {
            slide.ask(&s, mode, mode.stop() as f32);
        }
    }

    /// Over the slider, a mode that can be set a notch, as on the bar, the
    /// knob leaning towards it until the daemon answers; nothing where the
    /// slider is locked.
    fn scroll_panel(&self, at: Point, [p0, _]: [Point; 2], steps: f32) -> bool {
        let Some(s) = self.service() else {
            return false;
        };
        if !matches!(self.hit(&s, at, p0), Some(Hit::Slider(_))) {
            return false;
        }
        let stops = Stops::now(&s);
        if stops.locked().is_some() {
            return false;
        }
        let by = -self.notches(steps);
        let mut slide = self.slide.borrow_mut();
        let (Some(slide), Some(active)) = (slide.as_mut(), s.active) else {
            return true;
        };
        if let Some(mode) = stops.step(by)
            && slide.held.is_none()
        {
            let lean = active.stop() as f32 + by.signum() as f32 * LEAN;
            slide.ask(&s, mode, lean);
        }
        true
    }

    /// For the drag, and the battery's switch and the NZXT row lit under
    /// the pointer.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// The next panel opens with the knob on the active mode, and without
    /// the refusals, which are long past by then.
    fn panel_closed(&self) {
        self.slide.replace(None);
        forget_refusals();
    }

    fn panel_moving(&self) -> bool {
        (self.slide.borrow().as_ref()).is_some_and(|g| g.stepped.is_some())
    }

    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        None
    }

    /// Up toward performance, down toward the power saver, a mode a notch,
    /// and no further than the ends, as the wheel turns a volume. It skips
    /// the modes that can't be set now, as the panel's slider does, rather
    /// than have the daemon refuse them a notch at a time during a game.
    /// The governor is read now, from sysfs alone, since the one kept may be
    /// out of date while the panel is closed.
    fn scroll(&self, steps: f32) {
        let by = -self.notches(steps);
        if by == 0 {
            return;
        }
        let Some(s) = self.service() else {
            return;
        };
        let stops = Stops::of(&s, &governor::now(), &ppd::refusals());
        if let Some(mode) = stops.step(by) {
            ppd::set(&s, mode, false);
        }
    }
}

/// Has the widget show the tests' sample daemon, at balanced, for the
/// tests, whose thread never starts.
#[cfg(test)]
pub(crate) fn stand_in() {
    ppd::read_as(Ok(ppd::sample()));
}

/// Has the widget find no daemon, as on a machine without one, for the
/// tests.
#[cfg(test)]
pub(crate) fn stand_in_missing() {
    ppd::read_as(Err("no power-profiles-daemon".into()));
}

/// Has the tests' daemon hold the modes asked for, with holds whose
/// release [`released`] tells of, for the tests.
#[cfg(test)]
pub(crate) fn stand_in_holds() {
    ppd::stand_in::holds();
}

/// The cookies of the tests' holds let go so far.
#[cfg(test)]
pub(crate) fn released() -> Vec<u32> {
    ppd::stand_in::released()
}

/// Has the widget see the CPU's governor at powersave, as GameMode puts it
/// back once the last game quits, for the tests.
#[cfg(test)]
pub(crate) fn stand_in_governor_back() {
    governor::read_as(governor::Governor {
        name: "powersave".into(),
        driver: "intel_pstate".into(),
        games: Some(0),
    });
}

/// Has the widget see the CPU's governor at performance while a game
/// runs, as GameMode leaves it, which locks the mode, for the tests.
#[cfg(test)]
pub(crate) fn stand_in_game() {
    governor::read_as(governor::Governor {
        name: "performance".into(),
        driver: "intel_pstate".into(),
        games: Some(1),
    });
}
