//! The levels' indicator. When the volume or the mute of the output or the
//! input in use changes, from the keys, the wheel or another app, or a
//! monitor's brightness changes through tonish, the levels the settings
//! switch on come out of the monitor's right edge for a moment, the
//! output's above the input's and the brightness below them, each an icon,
//! an upright meter and its figure. Over a fullscreen window, with the
//! shipped settings, a line along the bottom or the top edge shows the
//! level that changed instead, out of the way of a game or a video. The
//! pointer resting on the right edge brings the levels out too.
//!
//! The shell decides where and when it shows, and lists its surfaces; this
//! module tells a change apart, lays the indicator out and draws it.

use std::time::{Duration, Instant};

use engine::{Anchor, Layer, OutputId, Side, SurfaceSpec};
use renderer::{Point, Rgba, RoundedRect, Scene};

use super::Sound;
use super::pulse::{self, Audio, Device, Target};
use crate::config::{
    Animation, Config, IndicatorPlace, LineEdge, Motion, Paint, Shadow, SoundLine,
};
use crate::fonts::{Family, Fonts};
use crate::hang::{Edges, Pulse};
use crate::icons::symbols::Symbol;
use crate::liquid::Edge;
use crate::liquid::badge::{self, Badge};
use crate::motion::{Spring, smoothstep};
use crate::theme::Theme;
use crate::units::{percent, volume};
use crate::widgets::brightness;
use crate::widgets::hover::DROP_TEXT;
use crate::widgets::sheet::{SHADOW_ROUNDS, clip, draw_upright_meter};
use crate::widgets::{Align, Pen};

/// How long it stays out once the pointer has left it and the edge.
pub(crate) const LINGER: Duration = Duration::from_millis(600);
/// The width of the strip along the right edge that takes the pointer, in
/// tonish's pixels: one is hard to hit at a fractional scale, and more
/// takes clicks from a window's scrollbar at the edge.
const EDGE: u32 = 2;

/// A level's column, in shares of the bar's text size: an icon's side; a
/// meter's length and thickness; the room after the icon and after the
/// meter; the figure's size and its line; and the whole column along the
/// edge. The room round the columns is the settings'.
const ICON: f32 = 1.3;
const METER: (f32, f32) = (5.0, 0.45);
const GAP: f32 = 0.6;
const FIGURE: (f32, f32) = (0.82, 1.0);
const COLUMN: f32 = ICON + GAP + METER.0 + GAP + FIGURE.1;
/// How far the mark at 100 % reaches past the meter on either side, in
/// shares of the text size, and how thick it is, in tonish's pixels.
const MARK: (f32, f32) = (0.25, 1.2);
/// The opacity of the level that did not change, until the pointer comes.
const FAINT: f32 = 0.45;

/// Over a fullscreen window, in tonish's pixels: how far the mark at 100 %
/// stands out past the line, and how round the ends of a fill, a segment
/// and a line shorter than its edge are.
const STANDS: f32 = 4.0;
const ROUND: f32 = 1.5;
/// Glow's thickness; its halo's strength at rest and flaring, as shares of
/// the opacity of [`SHADOW_ROUNDS`]; and how fast the level moves for the
/// halo to flare most of the way: its fill's end in tonish's pixels a
/// second, which a press of 5 % up to 150 % on a monitor 1422 wide moves at
/// up to 300, and its mute in shares a second, at up to 6.4.
const GLOW: f32 = 3.0;
const HALO: (f32, f32) = (0.45, 1.5);
const FLARE: (f32, f32) = (200.0, 6.0);
/// Segments' thickness, the gap between two, and the least width that
/// still reads as a step rather than a texture.
const SEGMENT: (f32, f32, f32) = (5.0, 2.0, 6.0);
/// How much of their coming in each segment takes to light, the rest
/// staggering them from the left.
const STAGGER: f32 = 0.55;
/// Sink's thickness, and how far below its place it comes from.
const SINK: (f32, f32) = (6.0, 7.0);

/// The line's surface's depth as `line` has it: for Glow's halo, which
/// reaches as far past it as the furthest of [`SHADOW_ROUNDS`]; for the
/// mark at 100 % past the others; and for Sink's rise past its place as it
/// overshoots coming in, 2 px at its own thickness for a popout that
/// bounces past by more than a quarter, where the shipped one bounces by a
/// twentieth. The halo and the mark keep their sizes at any thickness. Each
/// has a pixel to spare at a scale.
fn line_depth(line: LineLook) -> u32 {
    let (furthest, _) = SHADOW_ROUNDS[SHADOW_ROUNDS.len() - 1];
    let k = line.thickness;
    let deep = match line.look {
        SoundLine::Glow => GLOW * k + furthest,
        SoundLine::Segments => SEGMENT.0 * k + STANDS,
        SoundLine::Sink => (SINK.0 + 2.0) * k + STANDS,
    };
    deep.ceil() as u32 + 1
}

/// How the line looks, as the settings have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LineLook {
    look: SoundLine,
    /// A share of the look's own thickness, and of how far Sink comes
    /// from.
    thickness: f32,
    edge: LineEdge,
    /// A share of the monitor's width.
    length: f32,
}

impl LineLook {
    pub(crate) fn new(c: &Config) -> Self {
        Self {
            look: c.sound.line,
            thickness: c.sound.line_thickness,
            edge: c.sound.line_edge,
            length: c.sound.line_length / 100.0,
        }
    }
}

// ── Changes ──────────────────────────────────────────────────────────────────

/// A level the indicator holds, in the order its columns run along the
/// edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Output,
    Input,
    /// The brightness of the monitor the indicator is on.
    Brightness,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Output, Kind::Input, Kind::Brightness];

    /// The sound's device whose volume it is, where it is one.
    pub(crate) fn target(self) -> Option<Target> {
        match self {
            Kind::Output => Some(Target::Output),
            Kind::Input => Some(Target::Input),
            Kind::Brightness => None,
        }
    }

    /// The most its level goes to, 1 at full, with volumes up to `most`: a
    /// monitor's brightness stops at its own most, which nothing amplifies.
    fn most(self, most: f32) -> f32 {
        match self {
            Kind::Brightness => 1.0,
            Kind::Output | Kind::Input => most,
        }
    }
}

/// The output's and the input's volumes as last seen, which tell a change
/// of either apart from the rest of what the sound's reader reports, such
/// as an app that starts playing, and a monitor's brightness, which the
/// shell adds for the monitor the indicator shows on.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Levels {
    output: Option<Level>,
    input: Option<Level>,
    brightness: Option<Level>,
}

/// A device's volume, by the device's name, or a monitor's brightness, as
/// a share of its most, by the monitor's name, which is never muted.
#[derive(Clone, Debug, PartialEq)]
struct Level {
    device: String,
    volume: f32,
    muted: bool,
}

/// The least a volume has to move to count as changed, as a share of
/// full: tonish shows what it sets before the server answers, and the
/// server then says the same to within its own steps of 1/65536, while the
/// wheel's least step is 1 %.
const MOVED: f32 = 0.005;

impl Levels {
    fn of(a: &Audio) -> Self {
        let level = |output| {
            a.device(output).map(|d| Level {
                device: d.name.clone(),
                volume: d.volume,
                muted: d.muted,
            })
        };
        Self {
            output: level(true),
            input: level(false),
            brightness: None,
        }
    }

    /// As the sound was last read: none before it was, or where it can't
    /// be.
    pub(crate) fn read() -> Self {
        match pulse::audio() {
            Some(Ok(a)) => Self::of(&a),
            _ => Self::default(),
        }
    }

    /// Whether there is sound to show.
    pub(crate) fn any(&self) -> bool {
        self.output.is_some() || self.input.is_some()
    }

    /// These, with monitor `name`'s brightness at `share` of its most.
    pub(crate) fn with_brightness(&self, name: &str, share: f32) -> Self {
        Self {
            brightness: Some(Level {
                device: name.to_owned(),
                volume: share,
                muted: false,
            }),
            ..self.clone()
        }
    }

    /// The brightness of the monitor it was read for, as a share of its
    /// most, where it has one.
    pub(crate) fn brightness(&self) -> Option<f32> {
        self.brightness.as_ref().map(|l| l.volume)
    }

    fn level(&self, kind: Kind) -> Option<&Level> {
        match kind {
            Kind::Output => self.output.as_ref(),
            Kind::Input => self.input.as_ref(),
            Kind::Brightness => self.brightness.as_ref(),
        }
    }
}

/// The levels [`draw_example`] draws from, with the output's volume
/// `output`, the input's `input` and a monitor's brightness `brightness`,
/// each a share of full.
pub(crate) fn example_levels(output: f32, input: f32, brightness: f32) -> Levels {
    Levels::of(&pulse::example(output, input)).with_brightness("example", brightness)
}

/// Which level changed from `before` to `now`, the first in [`Kind`]'s
/// order where several did: its volume or its mute, on the same device, or
/// the brightness of the same monitor. A first reading changes nothing,
/// and neither does a device coming, going or taking another's place, as
/// headphones plugged in do, which is no change of a level that the user
/// made.
pub(crate) fn changed(before: &Levels, now: &Levels) -> Option<Kind> {
    let moved = |a: Option<&Level>, b: Option<&Level>| match (a, b) {
        (Some(a), Some(b)) => {
            a.device == b.device && (a.muted != b.muted || (a.volume - b.volume).abs() >= MOVED)
        }
        _ => false,
    };
    (Kind::ALL)
        .into_iter()
        .find(|&k| moved(before.level(k), now.level(k)))
}

// ── Showing ──────────────────────────────────────────────────────────────────

/// What the indicator shows, as it comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// The levels it holds, out of the monitor's right edge.
    Columns,
    /// The level that changed, along the bottom or the top edge, over a
    /// fullscreen window.
    Line,
}

/// The indicator, from the moment it comes out until it has gone back in.
#[derive(Clone, Debug)]
pub(crate) struct Showing {
    pub(crate) output: OutputId,
    pub(crate) form: Form,
    /// The level the last change was of, at full strength beside the
    /// others' faint ones until the pointer comes; none where the edge
    /// brought it out.
    pub(crate) changed: Option<Kind>,
    /// The levels it holds, as they were when it came out, which its box
    /// keeps room for while it shows.
    kinds: Vec<Kind>,
    /// The monitor whose brightness it holds, by its name.
    monitor: Option<String>,
    /// The levels' box, across and along the edge, as measured when it came
    /// out, which its surface keeps while it shows.
    columns: (f32, f32),
    /// Until when it stays out at least.
    pub(crate) until: Instant,
    /// How long it stays out after a change. A new setting changes it but
    /// not `until`, so that it counts from the next change, rather than
    /// sending the indicator back the moment it is set shorter.
    shown: Duration,
    /// Where the pointer is on it, which keeps it out.
    pub(crate) pointer: Option<(f32, f32)>,
    /// The level whose bar the pointer holds, which follows the pointer
    /// until the button goes up, and keeps it out.
    pub(crate) held: Option<Kind>,
    /// How far it is out, from 0 to 1, and past 1 as it overshoots.
    spring: Spring,
    /// Its levels as their meters show them, one for each of `kinds`.
    meters: Vec<Meter>,
    /// How long a meter is, in tonish's pixels, which its springs count in:
    /// the line's length, as its look has it, over a fullscreen window.
    length: f32,
    /// The most a volume goes to, 1 at full, which the sound's meters run
    /// to.
    most: f32,
    /// How its line looks, which it keeps while it shows, as its surface
    /// keeps the depth and the edge the look needs.
    line: LineLook,
    /// When its last frame was drawn, while it moves.
    drawn: Option<Instant>,
    popout: Motion,
    fold: Motion,
    level: Motion,
}

/// A level's meter, which eases to each change rather than jumping to it.
/// Springs, so that presses in a row, as a held key makes, carry one motion
/// on at the speed it has rather than each starting over.
#[derive(Clone, Copy, Debug)]
struct Meter {
    /// How far it is filled, in tonish's pixels along the meter: in pixels
    /// rather than a share, since [`Spring::settled`]'s margins are made
    /// for pixels, and in a share of the line's whole width a level would
    /// stop with a jump of most of a pixel.
    along: Spring,
    /// The volume it shows, a share of full, which its figure counts
    /// through: apart from `along`, since a new `most` moves the meter to
    /// the volume's new share while the volume stays where it is.
    volume: Spring,
    /// From 0 to 1 as the level is muted, by which its colour crosses over
    /// to the faint one, keeping its length.
    muted: Spring,
}

impl Meter {
    /// Still at `level`, or empty without one.
    fn at(level: Option<&Level>, most: f32, length: f32) -> Self {
        let (along, muted) = level.map_or((0.0, 0.0), |l| Self::aims(l, most, length));
        Self {
            along: Spring::new(along),
            volume: Spring::new(level.map_or(0.0, |l| l.volume)),
            muted: Spring::new(muted),
        }
    }

    /// Where it shows `level`: how far along, and how far muted.
    fn aims(level: &Level, most: f32, length: f32) -> (f32, f32) {
        let along = (level.volume / most).clamp(0.0, 1.0) * length;
        (along, if level.muted { 1.0 } else { 0.0 })
    }

    /// Aims it at `level` where it moved by [`MOVED`] or more from where it
    /// aims, or its mute changed, so that the server's echo of what tonish
    /// set moves nothing. Returns whether it aimed. A `held` meter is put
    /// at the level at once rather than aimed: it is under the pointer,
    /// which a spring would leave behind.
    fn aim(&mut self, level: &Level, most: f32, length: f32, m: Motion, held: bool) -> bool {
        let (along, muted) = Self::aims(level, most, length);
        let moved = (along - self.along.target).abs() >= MOVED / most * length;
        let muting = muted != self.muted.target;
        if moved && held {
            self.along = Spring::new(along);
            self.volume = Spring::new(level.volume);
        } else if moved {
            self.along.aim(along, m.stiffness, m.damping);
            self.volume.aim(level.volume, m.stiffness, m.damping);
        }
        if muting {
            self.muted.aim(muted, m.stiffness, m.damping);
        }
        moved || muting
    }

    fn step(&mut self, dt: f32) {
        self.along.step(dt);
        self.volume.step(dt);
        self.muted.step(dt);
    }

    fn moving(&self) -> bool {
        !self.along.settled() || !self.volume.settled() || !self.muted.settled()
    }
}

impl Showing {
    /// Coming out on monitor `output` in `form`, holding `kinds`, its
    /// levels' box as [`Look::measure`] has it, on a monitor `width` wide
    /// in tonish's pixels, as `anim`, the motion the monitor plays, has the
    /// panels come out, and staying as long as `config` says, from `now`. Its meters
    /// start at the levels `before` the change and ease to the levels `now`:
    /// started at the levels now, a single press, the most common change,
    /// would show the line already at its end.
    pub(crate) fn new(
        output: OutputId,
        form: Form,
        changed: Option<Kind>,
        kinds: Vec<Kind>,
        columns: (f32, f32),
        width: f32,
        [before, levels]: [&Levels; 2],
        now: Instant,
        config: &Config,
        anim: &Animation,
    ) -> Self {
        let (look, line) = (Look::new(config), LineLook::new(config));
        let shown = duration(config);
        let length = match form {
            Form::Line => width * line.length,
            Form::Columns => METER.0 * look.em,
        };
        let level = level_motion(config);
        let meter = |kind: Kind| {
            let (from, to, most) = (before.level(kind), levels.level(kind), kind.most(look.most));
            let mut m = Meter::at(from.or(to), most, length);
            if let Some(to) = to {
                m.aim(to, most, length, level, false);
            }
            m
        };
        let meters = kinds.iter().map(|&k| meter(k)).collect();
        let monitor = levels.brightness.as_ref().map(|l| l.device.clone());
        let mut showing = Self {
            output,
            form,
            changed,
            kinds,
            monitor,
            columns,
            until: now + shown,
            shown,
            pointer: None,
            held: None,
            spring: Spring::new(0.0),
            meters,
            length,
            most: look.most,
            line,
            drawn: None,
            popout: anim.popout,
            fold: anim.fold,
            level,
        };
        showing.out();
        showing
    }

    /// As [`Showing::new`], after a change of the output, for a preview in
    /// the settings, which plays the settings' own springs, holding the
    /// levels the settings switch on. Its monitor is none of the shell's, so
    /// it must never reach the shell's indicator.
    pub(crate) fn example(
        form: Form,
        columns: (f32, f32),
        width: f32,
        levels: [&Levels; 2],
        now: Instant,
        config: &Config,
    ) -> Self {
        let (output, changed) = (OutputId(0), Some(Kind::Output));
        let anim = &config.animation;
        let [_, to] = levels;
        let kinds = Look::new(config).kinds(to.any(), to.brightness.is_some());
        Self::new(
            output, form, changed, kinds, columns, width, levels, now, config, anim,
        )
    }

    /// Aims the meters at `levels`, as the sound or the brightness was read
    /// again while it shows, but for another monitor's brightness. Returns
    /// whether one moved, for a frame.
    pub(crate) fn follow(&mut self, levels: &Levels) -> bool {
        let (most, length, m) = (self.most, self.length, self.level);
        let mut aimed = false;
        for (meter, &kind) in self.meters.iter_mut().zip(&self.kinds) {
            let Some(level) = levels.level(kind) else {
                continue;
            };
            if kind == Kind::Brightness && self.monitor.as_deref() != Some(&level.device) {
                continue;
            }
            let held = self.held == Some(kind);
            aimed |= meter.aim(level, kind.most(most), length, m, held);
        }
        aimed
    }

    /// Whether it holds `kind`'s level.
    pub(crate) fn holds(&self, kind: Kind) -> bool {
        self.kinds.contains(&kind)
    }

    /// Takes the settings as `config` has them after a change while it
    /// shows, but for its look and its box, which its surface keeps, and
    /// the motion its monitor plays, `anim`. Its meters aim again at
    /// `levels`, the last reading, so that a new `most` eases them to their
    /// new share, as every change of what they show does.
    pub(crate) fn retune(&mut self, levels: &Levels, config: &Config, anim: &Animation) {
        self.most = Look::new(config).most;
        self.shown = duration(config);
        self.level = level_motion(config);
        self.popout = anim.popout;
        self.fold = anim.fold;
        self.follow(levels);
    }

    /// `kind`'s level as its meter shows it now: its share of the meter,
    /// and how far it has gone faint for a mute, each from 0 to 1, or
    /// nothing where it doesn't hold the level.
    pub(crate) fn meter(&self, kind: Kind) -> (f32, f32) {
        self.meter_of(kind).map_or((0.0, 0.0), |m| {
            let share = (m.along.value / self.length).clamp(0.0, 1.0);
            (share, m.muted.value.clamp(0.0, 1.0))
        })
    }

    /// The volume `kind`'s meter shows while it moves to a change of the
    /// volume, a share of full, or none once it has come to rest.
    fn counting(&self, kind: Kind) -> Option<f32> {
        let v = self.meter_of(kind)?.volume;
        (!v.settled()).then_some(v.value)
    }

    /// How fast `kind`'s level moves: its fill's end, in tonish's pixels a
    /// second, and its mute, in shares a second.
    fn speed(&self, kind: Kind) -> (f32, f32) {
        self.meter_of(kind)
            .map_or((0.0, 0.0), |m| (m.along.velocity, m.muted.velocity))
    }

    fn meter_of(&self, kind: Kind) -> Option<&Meter> {
        let i = self.kinds.iter().position(|&k| k == kind)?;
        self.meters.get(i)
    }

    /// Out again, or still, after another change, of `changed`, for as
    /// long as it stays from `now`.
    pub(crate) fn again(&mut self, changed: Option<Kind>, now: Instant) {
        if self.pointer.is_none() {
            self.changed = changed;
        }
        self.until = self.until.max(now + self.shown);
        self.out();
    }

    /// Comes out again, where it was going back.
    pub(crate) fn out(&mut self) {
        if self.spring.target != 1.0 {
            let m = self.popout;
            self.spring.aim(1.0, m.stiffness, m.damping);
        }
    }

    pub(crate) fn back(&mut self) {
        if self.spring.target != 0.0 {
            let m = self.fold;
            self.spring.aim(0.0, m.stiffness, m.damping);
        }
    }

    pub(crate) fn going_back(&self) -> bool {
        self.spring.target == 0.0
    }

    /// The edge its line runs along, over a fullscreen window.
    pub(crate) fn line_edge(&self) -> LineEdge {
        self.line.edge
    }

    /// Steps it to `time`, the time of the frame it is drawn in.
    pub(crate) fn step(&mut self, time: Instant) {
        let dt = (self.drawn).map_or(1.0 / 60.0, |t| time.duration_since(t).as_secs_f32());
        self.spring.step(dt);
        for m in &mut self.meters {
            m.step(dt);
        }
        self.drawn = self.moving().then_some(time);
    }

    pub(crate) fn moving(&self) -> bool {
        !self.spring.settled() || self.meters.iter().any(Meter::moving)
    }

    /// Back in, and its levels still, for its surface to go.
    pub(crate) fn gone(&self) -> bool {
        self.going_back() && !self.moving()
    }
}

/// How long it stays out after a change, as `config` has it.
fn duration(config: &Config) -> Duration {
    Duration::from_secs_f32(config.sound.indicator_duration)
}

/// How a level's meter moves to a change, as `config` has it. Critically
/// damped, as a card resizes, at any stiffness: an overshoot would show a
/// level the user never set, and at 100 % flash the warning's colour.
fn level_motion(config: &Config) -> Motion {
    Motion {
        stiffness: config.sound.level_stiffness,
        damping: 1.0,
    }
}

// ── Layout ───────────────────────────────────────────────────────────────────

/// What the indicator's shape and size come from, as a monitor's settings
/// have them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    /// The bar's text size at the indicator's scale, which it is laid out
    /// in.
    em: f32,
    /// Its far corners and the concave ones it hangs from the edge with, as
    /// the hovers' badges have them, and its line, the frame's and the
    /// bar's, outside what it holds, before they are cut to its depth.
    edges: Edges,
    /// The most a volume goes to, 1 at full, which the meters run to.
    most: f32,
    /// A notch of the wheel over a level, a share of full.
    step: f32,
    /// The frame's colour, where a frame runs along the edge, which the
    /// indicator is one with.
    frame: Option<Rgba>,
    /// The room round the levels, and on either side of the rules between
    /// them, in tonish's pixels at the indicator's scale.
    padding: f32,
    /// Where along the edge's straight part the box hangs.
    place: IndicatorPlace,
    /// The output's level's colour, the input's and the brightness's.
    output: Paint,
    input: Paint,
    brightness: Paint,
    /// A notch of the wheel over the brightness, a share of its most.
    brightness_step: f32,
    /// Whether it holds the output's level, the input's and the
    /// brightness, in [`Kind`]'s order, where they are to be read.
    shows: [bool; 3],
    /// A level's colour past 100 %.
    amplified: Paint,
    line: LineColours,
    /// The shadow the bar and the panels cast, which the box casts too,
    /// and its surface makes room for.
    shadow: Shadow,
}

/// The line's colours, as a monitor's settings have them. They are read at
/// every draw with the rest of [`Look`], so that a change shows on a line
/// already out, as the box's colours do, while its [`LineLook`] waits for
/// its next coming out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LineColours {
    output: Paint,
    input: Paint,
    brightness: Paint,
    amplified: Paint,
    track: Paint,
    /// From 0 to 1.
    track_opacity: f32,
    mark: Paint,
}

impl LineColours {
    fn new(c: &Config) -> Self {
        let s = &c.sound;
        Self {
            output: s.line_output_color,
            input: s.line_input_color,
            brightness: s.line_brightness_color,
            amplified: s.line_amplified_color,
            track: s.line_track_color,
            track_opacity: s.line_track_opacity / 100.0,
            mark: s.line_mark_color,
        }
    }

    /// The mark at 100 %'s colour in `t`, white where it has none of its
    /// own, at 70 % of its own opacity.
    fn mark(&self, t: &Theme) -> Rgba {
        self.mark
            .resolve(t, Rgba::from_rgb(255, 255, 255, 1.0))
            .faded(0.7)
    }
}

impl Look {
    pub(crate) fn new(c: &Config) -> Self {
        Self {
            em: c.font.size * c.sound.indicator_scale,
            edges: Edges {
                radii: [c.hover.radius; 4],
                inverse_radius: c.hover.inverse_radius,
                border: c.border,
                border_color: c.border_color,
                glow: c.border_glow,
                gradient: c.border_gradient,
                pulse: Pulse::of(&c.border_pulse),
                reach: c.line_reach(),
            },
            most: c.sound.most / 100.0,
            step: c.sound.step / 100.0,
            frame: (c.frame.width > 0.0).then_some(c.frame.color),
            padding: c.sound.indicator_padding * c.sound.indicator_scale,
            place: c.sound.indicator_place,
            output: c.sound.output_color,
            input: c.sound.input_color,
            brightness: c.sound.brightness_color,
            brightness_step: c.brightness.step / 100.0,
            shows: [
                c.sound.indicator_output,
                c.sound.indicator_input,
                c.sound.indicator_brightness,
            ],
            amplified: c.sound.amplified_color,
            line: LineColours::new(c),
            shadow: c.shadow,
        }
    }

    /// Only what `form` is drawn in, the other's colours left out, for what
    /// tells a change of the box's look from a change of the line's: the box
    /// takes none of the line's colours, nor the line the box's.
    pub(crate) fn only(self, form: Form) -> Self {
        match form {
            Form::Columns => Self {
                line: LineColours::default(),
                ..self
            },
            Form::Line => Self {
                output: Paint::Scheme,
                input: Paint::Scheme,
                brightness: Paint::Scheme,
                amplified: Paint::Scheme,
                ..self
            },
        }
    }

    /// The levels it holds, in [`Kind`]'s order: those the settings switch
    /// on, the sound's where there is `sound` to read, and the brightness
    /// where its monitor has one tonish can set, `brightness`.
    pub(crate) fn kinds(&self, sound: bool, brightness: bool) -> Vec<Kind> {
        let there = [sound, sound, brightness];
        (Kind::ALL.into_iter())
            .zip(self.shows.into_iter().zip(there))
            .filter_map(|(k, (shows, there))| (shows && there).then_some(k))
            .collect()
    }

    /// How many levels it holds at most, as the settings switch them on.
    fn most_kinds(&self) -> usize {
        self.kinds(true, true).len()
    }

    /// `kind`'s colour on the box in `t`.
    fn tone(&self, t: &Theme, kind: Kind) -> Rgba {
        tone(t, kind, [self.output, self.input, self.brightness])
    }

    /// A notch of the wheel over `kind`'s level, a share of its most.
    fn step(&self, kind: Kind) -> f32 {
        match kind {
            Kind::Brightness => self.brightness_step,
            Kind::Output | Kind::Input => self.step,
        }
    }

    /// A level's colour past 100 % in `t`, where the server amplifies what
    /// plays, which may distort.
    fn amplified(&self, t: &Theme) -> Rgba {
        self.amplified.resolve(t, t.alert)
    }

    /// The box of `n` levels, across and along the edge, with `fonts` set to
    /// the bar's font. It is as deep as the widest of what it may hold
    /// across, whatever the levels are, so that it keeps its size as they
    /// change, with the padding on either side.
    pub(crate) fn measure(&self, fonts: &mut Fonts, n: usize) -> (f32, f32) {
        let em = self.em;
        let most = volume(self.most);
        let figure = ["muted", "none", most.as_str()]
            .map(|text| fonts.measure(Family::Sans, text, FIGURE.0 * em))
            .into_iter()
            .fold(0.0, f32::max);
        let holds = (ICON * em).max((METER.1 + 2.0 * MARK.0) * em).max(figure);
        (holds + 2.0 * self.padding, self.length(n))
    }

    /// The box of `n` levels along the edge, which needs no fonts, unlike
    /// its depth: each column with the padding on either side.
    fn length(&self, n: usize) -> f32 {
        n as f32 * (COLUMN * self.em + 2.0 * self.padding)
    }

    /// How long the box is along its edge with its line and its concave
    /// corners as large as they get, without the fonts that [`Look::hung`]
    /// needs for the depth they are cut to: at least as long as it hangs.
    pub(crate) fn most_hung(&self) -> f32 {
        self.length(self.most_kinds()) + 2.0 * badge::beside(&self.edges.outside())
    }

    /// The whole shape's corners, its line round the box, cut to the box's
    /// `depth`.
    fn fitted(&self, depth: f32) -> Edges {
        self.edges.fit(depth, Side::Left).outside()
    }

    /// How far past the box's ends along the edge a box `depth` deep takes
    /// room, as [`badge::beside`] has it.
    fn beside(&self, depth: f32) -> f32 {
        badge::beside(&self.fitted(depth))
    }

    /// How long a box `columns` large is along its edge with its line and
    /// the concave corners it hangs by.
    fn hung(&self, (depth, length): (f32, f32)) -> f32 {
        length + 2.0 * self.beside(depth)
    }

    /// As it hangs from a card rather than from the monitor's edge: one
    /// with the card in the card's colour, whatever the frame's, and with
    /// the card's line, which is the frame's. In the middle of the card's
    /// side, whatever its place: the power menu's side is short, and grows
    /// and shrinks as the menu opens and folds.
    pub(crate) fn on_card(self) -> Self {
        Self {
            frame: None,
            place: IndicatorPlace::Middle,
            ..self
        }
    }
}

/// `kind`'s colour in `t`, of the `output`'s, the `input`'s and the
/// `brightness`'s: the output's follows the scheme's accent, the input's
/// its second colour, and the brightness's its good one, where they have
/// none of their own. The alert is the colour past 100 %.
fn tone(t: &Theme, kind: Kind, [output, input, brightness]: [Paint; 3]) -> Rgba {
    match kind {
        Kind::Output => output.resolve(t, t.primary),
        Kind::Input => input.resolve(t, t.secondary),
        Kind::Brightness => brightness.resolve(t, t.good),
    }
}

/// How long the levels' box is along its edge at its longest, with every
/// level the settings switch on, and with the concave corners it hangs by,
/// as `config` has it, with `fonts` set to the bar's font: the least room
/// a card's straight side gives it, to hang from there.
pub(crate) fn hung_length(config: &Config, fonts: &mut Fonts) -> f32 {
    let look = Look::new(config);
    look.hung(look.measure(fonts, look.most_kinds()))
}

/// Where something `length` long starts at `place` on an edge whose
/// straight part runs from `start` to `end`.
fn along(place: IndicatorPlace, (start, end): (f32, f32), length: f32) -> f32 {
    match place {
        IndicatorPlace::Top => start,
        IndicatorPlace::Middle => (start + end - length) / 2.0,
        IndicatorPlace::Bottom => end - length,
    }
}

/// The indicator's surface as `showing` has it, on a monitor whose right
/// edge, the frame's inside one or the monitor's own, is `right`, at its
/// place along the edge's straight part.
pub(crate) fn surface(showing: &Showing, look: &Look, right: &Edge) -> SurfaceSpec {
    match showing.form {
        Form::Columns => {
            let (depth, _) = showing.columns;
            let inset = right.screen.0 - right.edge;
            let line = look.edges.border;
            let (w, h) = (inset + depth + line + 1.0, look.hung(showing.columns));
            let top = along(look.place, right.straight, h);
            let (anchor, margin) = (
                Anchor::TOP | Anchor::RIGHT,
                (top.max(0.0).round() as i32, 0, 0, 0),
            );
            SurfaceSpec {
                name: "indicator",
                layer: Layer::Overlay,
                anchor,
                size: (w.ceil() as u32, h.ceil() as u32),
                exclusive: -1,
                margin,
                shade: look.edges.band(&look.shadow, anchor, margin),
                input: true,
                through: None,
                gpu: true,
                logical: false,
            }
        }
        // Taking no pointer, so that a game's or a video's clicks along the
        // edge of the monitor still reach it while it shows.
        Form::Line => SurfaceSpec {
            name: "indicator",
            layer: Layer::Overlay,
            anchor: Anchor::LEFT
                | Anchor::RIGHT
                | match showing.line.edge {
                    LineEdge::Bottom => Anchor::BOTTOM,
                    LineEdge::Top => Anchor::TOP,
                },
            size: (0, line_depth(showing.line)),
            exclusive: -1,
            margin: (0, 0, 0, 0),
            shade: (0, 0, 0, 0),
            input: false,
            through: None,
            gpu: true,
            logical: false,
        },
    }
}

/// The edge the levels hang from on their own surface `size` large, as
/// [`surface`] lays it on a monitor whose right edge is `right`: the
/// surface's right side is the monitor's, so the edge is as far in from it
/// as `right` is from the monitor's, and runs straight the whole surface
/// long.
pub(crate) fn surface_edge(size: (f32, f32), right: &Edge) -> Edge {
    Edge {
        side: Side::Left,
        edge: size.0 - (right.screen.0 - right.edge),
        overlap: right.overlap,
        screen: size,
        straight: (0.0, size.1),
        bar: None,
    }
}

/// The strip along the monitor's right edge that brings the indicator
/// out, beside `right`'s straight part: off the monitor's corners, and off
/// the end of a bar along the top, so that a pointer pushed into the corner
/// stays on the bar. On the top layer, under a fullscreen window, which the
/// pointer reaching the edge should never bring it out over, where tonish
/// cannot tell the window is there.
pub(crate) fn edge_surface(right: &Edge) -> SurfaceSpec {
    let below = right.screen.1 - right.straight.1;
    SurfaceSpec {
        name: "indicator-edge",
        layer: Layer::Top,
        anchor: Anchor::TOP | Anchor::RIGHT | Anchor::BOTTOM,
        size: (EDGE, 0),
        exclusive: -1,
        margin: (right.straight.0.ceil() as i32, 0, below.ceil() as i32, 0),
        shade: (0, 0, 0, 0),
        input: true,
        through: None,
        gpu: false,
        logical: false,
    }
}

/// The levels laid out out of an edge, in the coordinates they are drawn
/// in, at their place along its straight part.
struct Columns {
    edge: Edge,
    depth: f32,
    /// The box's ends along the edge.
    along: (f32, f32),
    edges: Edges,
    /// Each level's column, by where it starts along the edge, in
    /// [`Kind`]'s order.
    tops: Vec<(Kind, f32)>,
    /// The rules between neighbours, along.
    rules: Vec<f32>,
    padding: f32,
    em: f32,
}

impl Columns {
    /// `showing`'s levels, in its box across and along `edge`.
    fn new(look: &Look, showing: &Showing, edge: &Edge) -> Self {
        let columns @ (depth, length) = showing.columns;
        let (em, padding) = (look.em, look.padding);
        // Its line's and its concave corners' room before it: on its own
        // surface, which is as long as it hangs, the place leaves it where
        // it is.
        let corner = look.beside(depth);
        let start = along(look.place, edge.straight, look.hung(columns)) + corner;
        let column = COLUMN * em + 2.0 * padding;
        let tops: Vec<_> = (showing.kinds.iter().enumerate())
            .map(|(i, &k)| (k, start + padding + i as f32 * column))
            .collect();
        let rules = tops.iter().skip(1).map(|&(_, top)| top - padding).collect();
        Self {
            edge: *edge,
            depth,
            along: (start, start + length),
            edges: look.fitted(depth),
            tops,
            rules,
            padding,
            em,
        }
    }

    /// A point `along` the edge, in the middle of the box across.
    fn middle(&self, along: f32) -> Point {
        self.edge.at(along, self.depth / 2.0)
    }

    /// The middle of the icon of the column that starts at `top`.
    fn icon(&self, top: f32) -> Point {
        self.middle(top + ICON * self.em / 2.0)
    }

    /// The meter of the column that starts at `top`.
    fn meter(&self, top: f32) -> [Point; 2] {
        let from = top + (ICON + GAP) * self.em;
        let half = METER.1 * self.em / 2.0;
        let across = self.depth / 2.0;
        self.edge.rect(
            (from, across - half),
            (from + METER.0 * self.em, across + half),
        )
    }

    /// The middle of the figure of the column that starts at `top`.
    fn figure(&self, top: f32) -> Point {
        self.middle(top + (ICON + GAP + METER.0 + GAP + FIGURE.1 / 2.0) * self.em)
    }

    /// What `at` is on, with volumes up to `most`, 1 at full.
    fn hit(&self, at: (f32, f32), most: f32) -> Option<Hit> {
        let (along, across) = self.edge.local(at);
        if across < 0.0 || across > self.depth || along < self.along.0 || along > self.along.1 {
            return None;
        }
        let column = self.rules.iter().filter(|&&rule| along >= rule).count();
        let &(kind, top) = self.tops.get(column)?;
        // The sun mutes nothing: its press falls to the column's.
        let c = self.icon(top);
        let reach = (ICON / 2.0 + GAP / 2.0) * self.em;
        if kind.target().is_some() && (at.0 - c.x).abs() <= reach && (at.1 - c.y).abs() <= reach {
            return Some(Hit::Icon(kind));
        }
        // The column's whole depth across, rather than the thin meter
        // alone, which is hard to hit; and along, half the room past either
        // end, to the icon's reach and toward the figure.
        let [p0, p1] = self.meter(top);
        let past = GAP / 2.0 * self.em;
        if at.1 >= p0.y - past && at.1 <= p1.y + past {
            return Some(Hit::Meter(kind, self.share(top, at) * kind.most(most)));
        }
        Some(Hit::Column(kind))
    }

    /// How far `at` is up the meter of the column that starts at `top`,
    /// from 0 at its bottom to 1 at its top, as [`draw_upright_meter`]
    /// fills it.
    fn share(&self, top: f32, at: (f32, f32)) -> f32 {
        let [p0, p1] = self.meter(top);
        ((p1.y - at.1) / (p1.y - p0.y)).clamp(0.0, 1.0)
    }

    /// Where the column of `kind`'s level starts along the edge.
    fn top(&self, kind: Kind) -> Option<f32> {
        (self.tops.iter())
            .find(|&&(k, _)| k == kind)
            .map(|&(_, top)| top)
    }
}

/// What a point on the levels is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// A volume's icon, which mutes it.
    Icon(Kind),
    /// A level's meter, at a share of full, where a press sets the level.
    Meter(Kind, f32),
    /// The rest of a level's column, which only the wheel turns.
    Column(Kind),
}

impl Hit {
    fn kind(self) -> Kind {
        match self {
            Hit::Icon(k) | Hit::Meter(k, _) | Hit::Column(k) => k,
        }
    }
}

/// Sets `kind`'s level, on the indicator as `showing` has it, to `share`
/// of full.
fn set(showing: &Showing, kind: Kind, share: f32) {
    match kind.target() {
        Some(t) => pulse::set_volume(t, share),
        None => {
            if let Some(name) = &showing.monitor {
                brightness::set(name, share);
            }
        }
    }
}

// ── Pointer ──────────────────────────────────────────────────────────────────

/// The wheel at `at` on the indicator as `showing` has it, hanging from
/// `edge`, in the coordinates `at` is in: the level under it turns `steps`
/// notches, as the widget's wheel turns it. Returns whether one did.
pub(crate) fn scroll(
    showing: &Showing,
    look: &Look,
    edge: &Edge,
    at: (f32, f32),
    steps: f32,
) -> bool {
    let Some(hit) = Columns::new(look, showing, edge).hit(at, look.most) else {
        return false;
    };
    let (kind, by) = (hit.kind(), -steps.signum() * look.step(hit.kind()));
    match kind.target() {
        Some(t) => pulse::step(t, by, look.most),
        None => {
            if let Some(name) = &showing.monitor {
                brightness::step(name, by);
            }
        }
    }
    true
}

/// A click at `at`: on a volume's icon, it mutes the volume, or unmutes
/// it, and on a level's meter, it sets the level there. Returns the level
/// whose meter it landed on, which the pointer holds until the button goes
/// up.
pub(crate) fn press(showing: &Showing, look: &Look, edge: &Edge, at: (f32, f32)) -> Option<Kind> {
    match Columns::new(look, showing, edge).hit(at, look.most)? {
        Hit::Icon(k) => {
            if let Some(t) = k.target() {
                pulse::toggle_mute(t);
            }
        }
        Hit::Meter(k, share) => {
            set(showing, k, share);
            return Some(k);
        }
        Hit::Column(_) => {}
    }
    None
}

/// The pointer at `at` while it holds `kind`'s meter: the level follows
/// it along the meter, wherever it is across.
pub(crate) fn drag(showing: &Showing, look: &Look, edge: &Edge, kind: Kind, at: (f32, f32)) {
    let c = Columns::new(look, showing, edge);
    if let Some(top) = c.top(kind) {
        set(showing, kind, c.share(top, at) * kind.most(look.most));
    }
}

/// Whether a click at `at` does something.
pub(crate) fn pressable(showing: &Showing, look: &Look, edge: &Edge, at: (f32, f32)) -> bool {
    matches!(
        Columns::new(look, showing, edge).hit(at, look.most),
        Some(Hit::Icon(_) | Hit::Meter(..))
    )
}

/// The levels' box as far as it has come out of `edge`, its line round it:
/// what takes the pointer beside the power menu, where no surface of its
/// own bounds it, and as it folds, where its surface keeps its size.
pub(crate) fn bounds(showing: &Showing, look: &Look, edge: &Edge) -> [Point; 2] {
    let c = Columns::new(look, showing, edge);
    let deep = c.depth * showing.spring.value.clamp(0.0, 1.0);
    let badge = Badge::lined(&c.edges, c.along, 0.0, deep);
    c.edge
        .rect((badge.along.0, 0.0), (badge.along.1, badge.across.1))
}

/// Whether `at` is on the levels' box as far as it has come out of `edge`.
pub(crate) fn within(showing: &Showing, look: &Look, edge: &Edge, at: (f32, f32)) -> bool {
    let [p0, p1] = bounds(showing, look, edge);
    (p0.x..p1.x).contains(&at.0) && (p0.y..p1.y).contains(&at.1)
}

/// The middle of `kind`'s icon on the indicator as `showing` has it,
/// hanging from `edge`, for the shell's tests.
#[cfg(test)]
pub(crate) fn icon(showing: &Showing, look: &Look, edge: &Edge, kind: Kind) -> (f32, f32) {
    let c = Columns::new(look, showing, edge);
    let at = c.icon(c.top(kind).expect("the indicator holds the level"));
    (at.x, at.y)
}

/// The point `share` of the way up `target`'s meter on the indicator as
/// `showing` has it, hanging from `edge`, in the middle of the meter across,
/// for the tests.
#[cfg(test)]
pub(crate) fn on_meter(
    showing: &Showing,
    look: &Look,
    edge: &Edge,
    kind: Kind,
    share: f32,
) -> (f32, f32) {
    let c = Columns::new(look, showing, edge);
    let [p0, p1] = c.meter(c.top(kind).expect("the indicator holds the level"));
    ((p0.x + p1.x) / 2.0, p1.y - (p1.y - p0.y) * share)
}

// ── Drawing ──────────────────────────────────────────────────────────────────

/// The indicator as `showing` has it now: the levels hanging from `edge`,
/// or the line along an edge of a surface `size` large. The sound's levels
/// show none while the sound is not to be read.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    edge: &Edge,
) {
    let a = pulse::audio().and_then(Result::ok);
    let area = [Point::new(0.0, 0.0), Point::new(size.0, size.1)];
    draw_from(scene, pen, a.as_ref(), showing, look, area, edge);
}

/// As [`draw`], from the made-up sound with the output's volume and the
/// input's `levels`, as [`example_levels`] has them, rather than from the
/// sound as it is: for the settings' previews, which then look the same on
/// every machine. The line runs along `area`, wherever it is in the scene.
pub(crate) fn draw_example(
    scene: &mut Scene,
    pen: &mut Pen,
    (output, input): (f32, f32),
    showing: &Showing,
    look: &Look,
    area: [Point; 2],
    edge: &Edge,
) {
    let a = pulse::example(output, input);
    draw_from(scene, pen, Some(&a), showing, look, area, edge);
}

/// The scene can't be moved, so the line is given the box it runs along
/// rather than drawn from the origin.
fn draw_from(
    scene: &mut Scene,
    pen: &mut Pen,
    a: Option<&Audio>,
    showing: &Showing,
    look: &Look,
    area: [Point; 2],
    edge: &Edge,
) {
    match showing.form {
        Form::Columns => draw_columns(scene, pen, a, showing, look, edge),
        Form::Line => draw_line(scene, pen.theme, a, showing, look, area),
    }
}

/// The levels on a box melted into the edge, which reaches out of it by
/// as far as it has come, as a hover's drop does, its line round it no
/// wider than it is deep, with what it holds laid out at its full size and
/// cut to where the box shows.
fn draw_columns(
    scene: &mut Scene,
    pen: &mut Pen,
    a: Option<&Audio>,
    showing: &Showing,
    look: &Look,
    edge: &Edge,
) {
    let t = pen.theme.clone();
    let c = Columns::new(look, showing, edge);
    let grow = showing.spring.value;
    let deep = c.depth * grow.max(0.0);
    let line = c.edges.border;
    let fill = look.frame.map_or(t.surface, |f| t.or_surface(f));
    let badge = Badge::lined(&c.edges, c.along, 0.0, deep);
    // Faded in as it comes out, as a hover's is.
    badge.shadow(scene, &c.edge, &look.shadow.faded(grow.clamp(0.0, 1.0)));
    let lit = c.edges.lit(pen.pulse);
    if let Some(glow) = lit.glow(&t, pen.place) {
        badge.glow(scene, &c.edge, &glow.faded(grow));
    }
    // Its own line runs on into the frame's or the card's: without one, theirs
    // would stop where the indicator meets them.
    badge.draw(
        scene,
        &c.edge,
        line,
        -c.edge.overlap,
        fill,
        lit.line(&t, pen.place),
    );
    let fade = smoothstep(DROP_TEXT.0, DROP_TEXT.1, grow);
    if fade <= 0.0 {
        return;
    }
    // Cut to whatever it is drawn in as well, such as the settings' page,
    // which the preview of it scrolls in.
    let shows = c.edge.rect((c.along.0, 0.0), (c.along.1, deep));
    let before = clip(scene, shows, [0.0; 4]);
    for &(kind, top) in &c.tops {
        let faint = showing.changed.is_some_and(|changed| changed != kind);
        let strength = fade * if faint { FAINT } else { 1.0 };
        draw_column(scene, pen, a, showing, &c, look, kind, top, strength);
    }
    for &rule in &c.rules {
        let [p0, p1] = (c.edge).rect((rule - 0.5, c.padding), (rule + 0.5, c.depth - c.padding));
        scene.push(RoundedRect {
            p0,
            p1,
            radii: [0.0; 4],
            color: t.on_surface.alpha(0.12 * fade),
        });
    }
    scene.set_window(before);
}

/// The column of `kind`'s level, which starts at `top` along the edge,
/// at `strength`. Its meter and its figure show the level as `showing`
/// eases it, and a volume's icon the volume as it is.
fn draw_column(
    scene: &mut Scene,
    pen: &mut Pen,
    a: Option<&Audio>,
    showing: &Showing,
    c: &Columns,
    look: &Look,
    kind: Kind,
    top: f32,
    strength: f32,
) {
    let t = pen.theme.clone();
    let tone = look.tone(&t, kind);
    let size = FIGURE.0 * c.em;
    let ink = t.on_surface.faded(strength);
    let middle = c.figure(top);
    let at = Point::new(middle.x, middle.y - pen.capitals(0.0, size));
    // A monitor's brightness runs to its most, with no mark and no mute,
    // and its figure is its meter's, which counts along as it eases.
    let Some(target) = kind.target() else {
        pen.icon(
            scene,
            Symbol::Sun,
            c.icon(top),
            ICON * c.em,
            tone.faded(strength),
        );
        let (share, _) = showing.meter(kind);
        let fill = tone.faded(strength);
        draw_upright_meter(scene, c.meter(top), Some(share), track(&t, strength), fill);
        pen.write(scene, &percent(share), at, Align::Middle, size, ink);
        return;
    };
    let output = target == Target::Output;
    let d = a.and_then(|a| a.device(output));
    let icon = Sound::symbol(d, output);
    pen.icon(scene, icon, c.icon(top), ICON * c.em, tone.faded(strength));
    let Some(d) = d else {
        draw_upright_meter(scene, c.meter(top), None, track(&t, strength), tone);
        pen.write(scene, "none", at, Align::Middle, size, ink.faded(0.6));
        return;
    };
    let (share, muted) = showing.meter(kind);
    let fill = tone.faded(strength).mix(muted_fill(&t, strength), muted);
    let rect = c.meter(top);
    let filled = draw_upright_meter(scene, rect, Some(share), track(&t, strength), fill);
    if look.most > 1.0 {
        let [p0, p1] = rect;
        let mark = p1.y - (p1.y - p0.y) / look.most;
        // The colour past 100 %, from the mark up, but for a muted level,
        // all of which is faint. Laid over the fill, so it fades out as the
        // fill crosses over, rather than crossing over itself, which would
        // lay the faint colour twice.
        if let Some(filled) = filled.filter(|_| share > 1.0 / look.most) {
            let before = clip(scene, [p0, Point::new(p1.x, mark)], [0.0; 4]);
            scene.push(RoundedRect {
                color: look.amplified(&t).faded(strength * (1.0 - muted)),
                ..filled
            });
            scene.set_window(before);
        }
        let past = MARK.0 * c.em;
        scene.push(RoundedRect {
            p0: Point::new(p0.x - past, mark - MARK.1 / 2.0),
            p1: Point::new(p1.x + past, mark + MARK.1 / 2.0),
            radii: [MARK.1 / 2.0; 4],
            color: t.on_surface.alpha(0.45 * strength),
        });
    }
    let text = figure(showing, kind, d);
    pen.write(scene, &text, at, Align::Middle, size, ink);
}

/// The figure under `kind`'s meter, whose level is device `d`'s. It
/// counts along with the meter, since a figure that jumped to the new
/// volume while the meter eases would show two levels at once. Once the
/// meter rests, it is the volume as the server has it rather than as the
/// meter does: a move smaller than [`MOVED`] leaves the meter where it
/// was, and may still change the figure. A mute says so at once, rather
/// than counting to a volume that isn't heard.
fn figure(showing: &Showing, kind: Kind, d: &Device) -> String {
    match showing.counting(kind) {
        _ if d.muted => "muted".to_owned(),
        Some(counted) => volume(counted),
        None => volume(d.volume),
    }
}

/// A meter's track, as the stats' meters have it.
fn track(t: &Theme, strength: f32) -> Rgba {
    t.on_surface.alpha(0.15 * strength)
}

/// A muted level's fill, which keeps its length.
fn muted_fill(t: &Theme, strength: f32) -> Rgba {
    t.on_surface.alpha(0.35 * strength)
}

/// The level that changed, as a line along `area`'s bottom or top, in the
/// look it came out with, faded in as far as it has come. Its colour alone
/// tells which level it is, so that nothing over the window but the line
/// moves. At its full length it runs under the monitor's corners, which
/// the shell lays over its ends; shorter, it lies in the middle of its
/// edge, its ends round.
fn draw_line(
    scene: &mut Scene,
    t: &Theme,
    a: Option<&Audio>,
    showing: &Showing,
    look: &Look,
    area @ [p0, p1]: [Point; 2],
) {
    let Some(kind) = showing.changed else {
        return;
    };
    if let Some(target) = kind.target()
        && a.and_then(|a| a.device(target == Target::Output)).is_none()
    {
        return;
    }
    let rise = showing.spring.value;
    if rise <= 0.0 {
        return;
    }
    let (share, muted) = showing.meter(kind);
    let colours = look.line;
    let tone = tone(t, kind, [colours.output, colours.input, colours.brightness]);
    let faint = muted_fill(t, 1.0);
    let l = showing.line;
    let length = (p1.x - p0.x) * l.length;
    let (edge, inward) = match l.edge {
        LineEdge::Bottom => (p1.y, -1.0),
        LineEdge::Top => (p0.y, 1.0),
    };
    let line = Line {
        area,
        start: (p0.x + p1.x - length) / 2.0,
        length,
        edge,
        inward,
        thick: l.thickness,
        cap: if l.length < 1.0 { ROUND } else { 0.0 },
        share,
        most: kind.most(look.most),
        fill: tone.mix(faint, muted),
        warn: colours.amplified.resolve(t, t.alert).mix(faint, muted),
        track: colours
            .track
            .resolve(t, t.surface)
            .faded(colours.track_opacity),
        mark: colours.mark(t),
    };
    match l.look {
        SoundLine::Glow => line.glow(scene, rise.min(1.0), showing.speed(kind)),
        SoundLine::Segments => line.segments(scene, rise, look.step(kind)),
        SoundLine::Sink => line.sink(scene, rise, muted),
    }
}

/// What each look of the line draws from: where it runs, the level, as a
/// share of the line, and its colours, each crossed over to the faint one
/// as far as the level is muted. Its looks lay it out along it from its
/// start, and out from the edge it lies along, which [`Line::bar`] turns
/// into the scene's, so that a line along the top is the one along the
/// bottom turned over.
struct Line {
    /// What it is drawn in, which cuts Glow's halo at the mark at 100 %.
    area: [Point; 2],
    /// Where it starts across the scene, and how long it is.
    start: f32,
    length: f32,
    /// The edge it lies along, down the scene, and which way is away from
    /// it: 1 down from the top, -1 up from the bottom.
    edge: f32,
    inward: f32,
    /// How thick it is, as a share of its look's own.
    thick: f32,
    /// How round its ends are, and its fill's start.
    cap: f32,
    share: f32,
    /// The most a volume goes to, 1 at full.
    most: f32,
    fill: Rgba,
    /// Past 100 %.
    warn: Rgba,
    track: Rgba,
    /// At 100 %.
    mark: Rgba,
}

impl Line {
    /// 100 %'s share of the line.
    fn full(&self) -> f32 {
        1.0 / self.most
    }

    /// A box from `a0` to `a1` along the line, and from `u0` to `u1` out
    /// from its edge, as [`bar`] rounds it, `radii` as along the bottom.
    fn bar(
        &self,
        (a0, u0): (f32, f32),
        (a1, u1): (f32, f32),
        radii: [f32; 4],
        color: Rgba,
    ) -> RoundedRect {
        let (x0, x1) = (self.start + a0, self.start + a1);
        let (y0, y1) = (self.edge + self.inward * u0, self.edge + self.inward * u1);
        let [tl, tr, br, bl] = radii;
        if self.inward > 0.0 {
            bar((x0, y0), (x1, y1), [bl, br, tr, tl], color)
        } else {
            bar((x0, y1), (x1, y0), radii, color)
        }
    }

    fn track(&self, scene: &mut Scene, [u0, u1]: [f32; 2], strength: f32) {
        let color = self.track.faded(strength);
        scene.push(self.bar((0.0, u0), (self.length, u1), [self.cap; 4], color));
    }

    /// The fill up to the level, its end rounded `round`, and as round as
    /// the line's own at the line's end.
    fn fill(&self, scene: &mut Scene, [u0, u1]: [f32; 2], round: f32, strength: f32) {
        let (x, full) = (self.length * self.share, self.length * self.full());
        let r = if self.share >= 1.0 {
            round.max(self.cap)
        } else {
            round
        };
        let (c, end) = (self.cap, [0.0, r, r, 0.0]);
        if self.share > self.full() {
            let fill = self.fill.faded(strength);
            scene.push(self.bar((0.0, u0), (full, u1), [c, 0.0, 0.0, c], fill));
            scene.push(self.bar((full, u0), (x, u1), end, self.warn.faded(strength)));
        } else {
            let fill = self.fill.faded(strength);
            scene.push(self.bar((0.0, u0), (x, u1), [c, r, r, c], fill));
        }
    }

    /// The mark at 100 %, from `u0` to [`STANDS`] past `u1`, where the
    /// level may go past it.
    fn mark(&self, scene: &mut Scene, [u0, u1]: [f32; 2], strength: f32) {
        if self.most > 1.0 {
            let x = self.length * self.full();
            let color = self.mark.faded(strength);
            scene.push(self.bar((x - 1.0, u0), (x + 1.0, u1 + STANDS), [0.0; 4], color));
        }
    }

    /// A thin line under a halo of the fill's colours, as strong as the
    /// level is fast, `speed` as [`Showing::speed`] has it. Nothing blurs
    /// here, so the halo is rounds grown out of the fill, fainter the further
    /// out. Its strength is the springs' speed rather than a motion of its
    /// own, so that it keeps no state, and at rest it is a faint glow that
    /// asks for no frames.
    fn glow(&self, scene: &mut Scene, shown: f32, (along, muted): (f32, f32)) {
        let us @ [u0, u1] = [0.0, GLOW * self.thick];
        self.track(scene, us, shown);
        if self.share > 0.0 {
            let flare =
                (1.0 - (-along.abs() / FLARE.0).exp()).max((muted.abs() / FLARE.1).min(1.0));
            let strength = (HALO.0 + (HALO.1 - HALO.0) * flare) * shown;
            let x = self.length * self.share;
            let halo = |scene: &mut Scene, color: Rgba| {
                for (grow, a) in SHADOW_ROUNDS {
                    scene.push(self.bar(
                        (-grow, u0 - grow),
                        (x + grow, u1 + grow),
                        [ROUND + grow; 4],
                        color.faded(a * strength),
                    ));
                }
            };
            if self.share > self.full() {
                // Cut at the mark, as the columns' meters cut their colour
                // past 100 %, since every round reaches back along the whole
                // fill. Each colour lays its rounds once, so that the
                // translucent rounds never lie over each other at the mark.
                let ([p0, p1], mark) = (self.area, self.start + self.length * self.full());
                for (rect, color) in [
                    ([p0, Point::new(mark, p1.y)], self.fill),
                    ([Point::new(mark, p0.y), p1], self.warn),
                ] {
                    let before = clip(scene, rect, [0.0; 4]);
                    halo(scene, color);
                    scene.set_window(before);
                }
            } else {
                halo(scene, self.fill);
            }
        }
        self.fill(scene, us, ROUND, shown);
        self.mark(scene, us, shown);
    }

    /// A segment for each wheel's `step`, the one the level is in filled
    /// partly, lit one after another from the left as it comes in, and gone
    /// from the right as it goes, `rise` as far as it has come.
    fn segments(&self, scene: &mut Scene, rise: f32, step: f32) {
        let (thick, gap, least) = (SEGMENT.0 * self.thick, SEGMENT.1, SEGMENT.2);
        let length = self.length;
        // Steps of 1 % up to 150 % on a narrow monitor would make segments
        // too narrow to tell apart, which then read as a texture: fewer of
        // them, each more than a step, keep them steps.
        let fit = ((length + gap) / (least + gap)).floor().max(1.0);
        let n = (self.most / step).round().clamp(1.0, fit);
        let w = (length - gap * (n - 1.0)) / n;
        // The first segment past 100 %, where the mark stands over the gap.
        let full = (n / self.most).round();
        let level = self.share * n;
        for i in 0..n as usize {
            let i = i as f32;
            let from = i / n * STAGGER;
            let lit = smoothstep(from, from + 1.0 - STAGGER, rise);
            if lit <= 0.0 {
                continue;
            }
            let x0 = i * (w + gap);
            let track = self.track.faded(lit);
            scene.push(self.bar((x0, 0.0), (x0 + w, thick), [ROUND; 4], track));
            let filled = (level - i).clamp(0.0, 1.0);
            if filled > 0.0 {
                let color = if i >= full { self.warn } else { self.fill };
                scene.push(self.bar(
                    (x0, 0.0),
                    (x0 + w * filled, thick),
                    [ROUND; 4],
                    color.faded(lit),
                ));
            }
        }
        if self.most > 1.0 {
            let x = full * (w + gap) - gap / 2.0;
            let color = self.mark.faded(rise.clamp(0.0, 1.0));
            let (from, to) = ((x - 1.0, thick + 1.0), (x + 1.0, thick + STANDS));
            scene.push(self.bar(from, to, [0.0; 4], color));
        }
    }

    /// A thick line that slides out of its edge, `rise` as far as it has
    /// come, and sinks to half its height as far as it is `muted`, so that
    /// a mute shows by its shape as well as its colour. It fades in over the
    /// first two thirds of its rise, so that it never shows as a hard edge
    /// sliding in.
    fn sink(&self, scene: &mut Scene, rise: f32, muted: f32) {
        let below = (1.0 - rise) * SINK.1 * self.thick;
        let us = [-below, -below + SINK.0 * self.thick * (1.0 - muted / 2.0)];
        let strength = (1.5 * rise).clamp(0.0, 1.0);
        self.track(scene, us, strength);
        self.fill(scene, us, 0.0, strength);
        self.mark(scene, us, strength);
    }
}

/// A box from `p0` to `p1`, its corners rounded `radii` as far as its sides
/// allow, since a level's end may be narrower than its round.
fn bar((x0, y0): (f32, f32), (x1, y1): (f32, f32), radii: [f32; 4], color: Rgba) -> RoundedRect {
    let most = ((x1 - x0).min(y1 - y0) / 2.0).max(0.0);
    RoundedRect {
        p0: Point::new(x0, y0),
        p1: Point::new(x1, y1),
        radii: radii.map(|r| r.min(most)),
        color,
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::super::pulse::sample;
    use super::*;
    use crate::config::Role;
    use crate::icons::symbols::{Drawn, Symbol, drawn};
    use crate::testing::{self, melted, with_pen};

    // ── Changes ──────────────────────────────────────────────────────────────

    /// The output and the input, each by its device's name, its volume and
    /// whether it is muted.
    fn levels(output: (&str, f32, bool), input: (&str, f32, bool)) -> Levels {
        let level = |(device, volume, muted): (&str, f32, bool)| {
            Some(Level {
                device: device.into(),
                volume,
                muted,
            })
        };
        Levels {
            output: level(output),
            input: level(input),
            brightness: None,
        }
    }

    const MIC: (&str, f32, bool) = ("microphone", 0.8, false);

    #[test]
    fn a_change_of_the_output_s_volume_shows_the_output() {
        let before = levels(("speakers", 0.5, false), MIC);
        let now = levels(("speakers", 0.55, false), MIC);
        assert_eq!(changed(&before, &now), Some(Kind::Output));
        // The output too where the input changed with it.
        let both = levels(("speakers", 0.55, false), ("microphone", 0.9, false));
        assert_eq!(changed(&before, &both), Some(Kind::Output));
        // The server's own word for what tonish set, a hair off it.
        let echo = levels(("speakers", 0.502, false), MIC);
        assert_eq!(changed(&before, &echo), None);
    }

    #[test]
    fn a_change_of_the_input_s_mute_shows_the_input() {
        let before = levels(("speakers", 0.5, false), MIC);
        let now = levels(("speakers", 0.5, false), ("microphone", 0.8, true));
        assert_eq!(changed(&before, &now), Some(Kind::Input));
    }

    #[test]
    fn a_first_reading_shows_nothing() {
        let now = levels(("speakers", 0.5, false), MIC);
        assert_eq!(changed(&Levels::default(), &now), None);
    }

    /// As headphones plugged in take the speakers' place, at a volume of
    /// their own.
    #[test]
    fn a_device_switched_in_shows_nothing() {
        let before = levels(("speakers", 0.5, false), MIC);
        let now = levels(("headphones", 0.3, true), MIC);
        assert_eq!(changed(&before, &now), None);
        let gone = Levels {
            output: None,
            ..before.clone()
        };
        assert_eq!(changed(&before, &gone), None);
        assert_eq!(changed(&gone, &before), None);
    }

    // ── Drawing ──────────────────────────────────────────────────────────────

    /// A monitor's right edge, the whole height of a monitor 1920 × 1080.
    fn right() -> Edge {
        Edge {
            side: Side::Left,
            edge: 1920.0,
            overlap: 0.0,
            screen: (1920.0, 1080.0),
            straight: (0.0, 1080.0),
            bar: None,
        }
    }

    /// The shipped settings, with volumes up to `most` per cent and the
    /// room round the levels `padding`.
    fn settings(most: f32, padding: f32) -> Config {
        let mut c = Config::default();
        (c.sound.most, c.sound.indicator_padding) = (most, padding);
        c
    }

    fn look(most: f32, padding: f32) -> Look {
        Look::new(&settings(most, padding))
    }

    /// The sample's sound, with the output's volume and mute `output` and
    /// the input's `input`.
    fn audio(output: (f32, bool), input: (f32, bool)) -> Audio {
        let mut a = sample();
        (a.outputs[0].volume, a.outputs[0].muted) = output;
        (a.inputs[0].volume, a.inputs[0].muted) = input;
        a
    }

    /// The indicator in `form` all the way out on a monitor 1920 wide, as
    /// `c` has it, after a change of `changed` from the levels `before` to
    /// those `now`, with its box measured as it is when it comes out.
    fn changing(
        c: &Config,
        form: Form,
        changed: Option<Kind>,
        [before, now]: [&Levels; 2],
    ) -> Showing {
        let look = Look::new(c);
        let kinds = look.kinds(now.any(), now.brightness().is_some());
        let columns = with_pen(|pen| look.measure(pen.fonts, kinds.len()));
        let levels = [before, now];
        let mut s = Showing::new(
            OutputId(1),
            form,
            changed,
            kinds,
            columns,
            1920.0,
            levels,
            Instant::now(),
            c,
            &c.animation,
        );
        s.spring = Spring::new(1.0);
        s
    }

    /// As [`changing`], at rest at `a`'s levels.
    fn out(c: &Config, a: &Audio, form: Form, changed: Option<Kind>) -> Showing {
        let levels = Levels::of(a);
        changing(c, form, changed, [&levels, &levels])
    }

    /// As [`out`], with the brightness of its monitor, DP-1, at `share`.
    fn lit(c: &Config, a: &Audio, form: Form, changed: Option<Kind>, share: f32) -> Showing {
        let levels = Levels::of(a).with_brightness("DP-1", share);
        changing(c, form, changed, [&levels, &levels])
    }

    /// Its frames at `hz` for `seconds`, on from its last, with what its
    /// output's meter shows after each, as [`Showing::meter`] has it.
    fn frames(s: &mut Showing, hz: f32, seconds: f32) -> Vec<(f32, f32)> {
        let start = s.drawn.unwrap_or_else(Instant::now);
        (1..=(seconds * hz) as u32)
            .map(|i| {
                s.step(start + Duration::from_secs_f32(i as f32 / hz));
                s.meter(Kind::Output)
            })
            .collect()
    }

    /// Its surface's size, the line's on a monitor 1920 wide.
    fn size(s: &Showing, look: &Look) -> (f32, f32) {
        match surface(s, look, &right()).size {
            (0, h) => (1920.0, h as f32),
            (w, h) => (w as f32, h as f32),
        }
    }

    /// What the CPU draws of the levels at a scale of 1, and the icons
    /// drawn.
    fn columns(a: &Audio, s: &Showing, look: &Look) -> (Picture, Vec<Drawn>, Scene) {
        let size = size(s, look);
        let edge = surface_edge(size, &right());
        let mut scene = Scene::new();
        let ((), icons) =
            with_pen(|pen| drawn(|| draw_columns(&mut scene, pen, Some(a), s, look, &edge)));
        (Picture::paint(size, 1.0, &scene.shapes), icons, scene)
    }

    /// What the CPU draws of the line at a scale of 1.
    fn line(a: &Audio, s: &Showing, look: &Look) -> Picture {
        line_on(a, s, look, size(s, look).0)
    }

    /// As [`line`], on a monitor `width` wide.
    fn line_on(a: &Audio, s: &Showing, look: &Look, width: f32) -> Picture {
        let size = (width, size(s, look).1);
        let mut scene = Scene::new();
        let area = [Point::new(0.0, 0.0), Point::new(size.0, size.1)];
        draw_line(&mut scene, &Theme::builtin(), Some(a), s, look, area);
        Picture::paint(size, 1.0, &scene.shapes)
    }

    /// The levels' layout on the surface `s` and `look` give.
    fn laid(s: &Showing, look: &Look) -> Columns {
        Columns::new(look, s, &surface_edge(size(s, look), &right()))
    }

    fn pixel(p: &Picture, x: f32, y: f32) -> [u8; 4] {
        let i = (y as usize * p.w as usize + x as usize) * 4;
        p.px[i..i + 4].try_into().unwrap()
    }

    /// Whether `px` is the opaque `color`, to within 2 per channel.
    fn shows(px: [u8; 4], color: Rgba) -> bool {
        let want = [color.r, color.g, color.b, 255];
        px.iter().zip(want).all(|(&a, b)| a.abs_diff(b) <= 2)
    }

    /// The output's meter, the middle of it across, and its top and bottom.
    fn output_meter(c: &Columns) -> (f32, f32, f32) {
        let [p0, p1] = c.meter(c.tops[0].1);
        ((p0.x + p1.x) / 2.0, p0.y, p1.y)
    }

    /// Up to 150 %, at 120 %: the accent up to the mark, two thirds of the
    /// way up, and the warning's colour from there to the level.
    #[test]
    fn the_meter_is_marked_at_100_and_warns_past_it() {
        let t = Theme::builtin();
        let c = settings(150.0, 6.0);
        let look = Look::new(&c);
        let a = audio((1.2, false), (0.8, false));
        let s = out(&c, &a, Form::Columns, None);
        let (p, ..) = columns(&a, &s, &look);
        let (x, top, bottom) = output_meter(&laid(&s, &look));
        let mark = bottom - (bottom - top) / 1.5;
        let level = bottom - (bottom - top) * 0.8;
        assert!(shows(pixel(&p, x, mark + 3.0), t.primary));
        assert!(shows(pixel(&p, x, mark - 3.0), t.alert));
        assert!(shows(pixel(&p, x, level + 2.0), t.alert));
        let track = pixel(&p, x, level - 3.0);
        assert!(
            !shows(track, t.alert) && !shows(track, t.surface),
            "{track:?}"
        );
        // The mark reaches past the meter's sides.
        let beside = x - (METER.1 / 2.0 + MARK.0 / 2.0) * look.em;
        assert!(!shows(pixel(&p, beside, mark), t.surface));
        assert!(shows(pixel(&p, beside, mark + 4.0), t.surface));
        // Up to 100 % alone, no mark and no warning.
        let c = settings(100.0, 6.0);
        let look = Look::new(&c);
        let a = audio((1.0, false), (0.8, false));
        let s = out(&c, &a, Form::Columns, None);
        let (p, ..) = columns(&a, &s, &look);
        let (x, top, bottom) = output_meter(&laid(&s, &look));
        let beside = x - (METER.1 / 2.0 + MARK.0 / 2.0) * look.em;
        for y in [top + 3.0, (top + bottom) / 2.0, bottom - 3.0] {
            assert!(shows(pixel(&p, x, y), t.primary), "{y}");
            assert!(shows(pixel(&p, beside, y), t.surface), "{y}");
        }
    }

    #[test]
    fn a_muted_column_keeps_its_level_faint_and_strikes_its_icon() {
        let t = Theme::builtin();
        let c = settings(100.0, 6.0);
        let look = Look::new(&c);
        let muted = audio((0.6, true), (0.8, true));
        let s = out(&c, &muted, Form::Columns, None);
        let (p, icons, _) = columns(&muted, &s, &look);
        let (x, top, bottom) = output_meter(&laid(&s, &look));
        let (filled, track) = (pixel(&p, x, bottom - 6.0), pixel(&p, x, top + 3.0));
        assert!(!shows(filled, t.primary), "{filled:?}");
        assert!(
            filled[0] > track[0],
            "{filled:?} over the track's {track:?}"
        );
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::Muted, Symbol::MicMuted]);
        let unmuted = audio((0.6, false), (0.8, false));
        let s = out(&c, &unmuted, Form::Columns, None);
        let (_, icons, _) = columns(&unmuted, &s, &look);
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::Speaker(2), Symbol::Mic]);
    }

    /// The input's icon and meter faint beside the output's after a change
    /// of the output, and both at full strength once the pointer has come
    /// for them.
    #[test]
    fn the_column_that_did_not_change_is_drawn_faint() {
        let t = Theme::builtin();
        let c = settings(100.0, 6.0);
        let look = Look::new(&c);
        let a = audio((0.6, false), (0.8, false));
        let input = |s: &Showing| {
            let c = laid(s, &look);
            let [p0, p1] = c.meter(c.tops[1].1);
            ((p0.x + p1.x) / 2.0, p1.y - 6.0)
        };
        let s = out(&c, &a, Form::Columns, Some(Kind::Output));
        let (p, icons, _) = columns(&a, &s, &look);
        let alphas: Vec<_> = icons.iter().map(|i| i.color.a).collect();
        assert_eq!(alphas, [255, (FAINT * 255.0).round() as u8]);
        let (x, y) = input(&s);
        assert!(
            !shows(pixel(&p, x, y), t.secondary),
            "{:?}",
            pixel(&p, x, y)
        );
        let s = out(&c, &a, Form::Columns, None);
        let (p, icons, _) = columns(&a, &s, &look);
        assert!(icons.iter().all(|i| i.color.a == 255));
        let (x, y) = input(&s);
        assert!(shows(pixel(&p, x, y), t.secondary), "{:?}", pixel(&p, x, y));
    }

    /// Below the input's, a sun over the monitor's brightness at 40 % in
    /// the scheme's good colour, the track above it, and its figure.
    #[test]
    fn the_brightness_column_draws_its_level_in_the_good_colour() {
        let t = Theme::builtin();
        let c = settings(150.0, 6.0);
        let look = Look::new(&c);
        let a = audio((0.6, false), (0.8, false));
        let s = lit(&c, &a, Form::Columns, None, 0.4);
        let (p, icons, _) = columns(&a, &s, &look);
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::Speaker(2), Symbol::Mic, Symbol::Sun]);
        let c = laid(&s, &look);
        let &(kind, top) = c.tops.last().unwrap();
        assert_eq!(kind, Kind::Brightness);
        assert_eq!(c.rules.len(), 2);
        // Its meter runs to the monitor's most, whatever the volumes' most.
        let [p0, p1] = c.meter(top);
        let x = (p0.x + p1.x) / 2.0;
        let level = p1.y - (p1.y - p0.y) * 0.4;
        assert!(shows(pixel(&p, x, level + 3.0), t.good));
        let track = pixel(&p, x, level - 3.0);
        assert!(!shows(track, t.good) && !shows(track, t.alert), "{track:?}");
        assert_eq!(s.meter(Kind::Brightness), (0.4, 0.0));
    }

    /// [`settings`] with the line round the bar, the frame and the panels
    /// `border` wide.
    fn bordered(border: f32) -> Config {
        let mut c = settings(100.0, 6.0);
        c.border = border;
        c
    }

    /// Its concave corners are arcs of one shape with the box, so that the
    /// column along the edge shows no seam where they meet it: as opaque
    /// beside the box as at its middle, and fading only toward the
    /// corners' tips. With a line, the line is one such shape and the fill
    /// inside it another.
    #[test]
    fn the_indicator_is_one_shape_with_the_edge() {
        for (border, shapes) in [(0.0, 1), (1.0, 2)] {
            let c = bordered(border);
            let look = Look::new(&c);
            let a = audio((0.6, false), (0.8, false));
            let s = out(&c, &a, Form::Columns, None);
            let (p, _, scene) = columns(&a, &s, &look);
            assert_eq!(melted(&scene).len(), shapes, "{border}");
            let c = laid(&s, &look);
            let blend = c.edges.inverse_radius;
            assert!(blend > 0.0);
            let x = p.w as f32 - 1.0;
            for y in c.along.0 as usize..c.along.1 as usize {
                let alpha = pixel(&p, x, y as f32)[3];
                assert_eq!(alpha, 255, "beside the box at {y}, {border}");
            }
            let fading = |ys: Vec<usize>| {
                let alphas: Vec<_> = ys.iter().map(|&y| pixel(&p, x, y as f32)[3]).collect();
                let fades = alphas.windows(2).all(|w| w[0] >= w[1]);
                assert!(fades, "{border}: {alphas:?}");
                assert!(alphas[alphas.len() / 2] > 0, "{border}: {alphas:?}");
            };
            let (start, end) = (c.along.0 as usize, c.along.1 as usize);
            fading((start - blend as usize..start).rev().collect());
            fading((end..end + blend as usize).collect());
        }
    }

    /// The colour of the pixel at `along` and `across` on the layout `c`
    /// of `p`.
    fn at(p: &Picture, c: &Columns, along: f32, across: f32) -> [u8; 4] {
        let q = c.edge.at(along, across);
        pixel(p, q.x, q.y)
    }

    /// The frame's and the bar's line, 2 wide so that a pixel lies wholly
    /// on it wherever it falls: outside the box, across its far side and
    /// down both its sides, round the fill, which shows inside it.
    #[test]
    fn the_indicator_has_the_line_of_the_frame_round_it() {
        let t = Theme::builtin();
        let c = bordered(2.0);
        let look = Look::new(&c);
        let a = audio((0.6, false), (0.8, false));
        let s = out(&c, &a, Form::Columns, None);
        let (p, ..) = columns(&a, &s, &look);
        let c = laid(&s, &look);
        let ((start, end), middle) = (c.along, c.depth / 2.0);
        // Along the rule between the levels, which reaches no nearer the
        // far side than the padding.
        assert!(shows(at(&p, &c, c.rules[0], c.depth + 1.0), t.outline));
        assert!(shows(at(&p, &c, c.rules[0], c.depth - 1.0), t.surface));
        for (on, inside) in [(start - 1.0, start + 1.0), (end + 1.0, end - 1.0)] {
            assert!(shows(at(&p, &c, on, middle), t.outline), "{on}");
            assert!(shows(at(&p, &c, inside, middle), t.surface), "{inside}");
        }
    }

    #[test]
    fn the_indicator_s_line_takes_the_border_colour() {
        let gold = Rgba::from_hex(0xffc40b, 1.0);
        let mut c = bordered(2.0);
        c.border_color = crate::config::Paint::Own(gold);
        let look = Look::new(&c);
        let a = audio((0.6, false), (0.8, false));
        let s = out(&c, &a, Form::Columns, None);
        let (p, ..) = columns(&a, &s, &look);
        let c = laid(&s, &look);
        let ((start, end), middle) = (c.along, c.depth / 2.0);
        assert!(shows(at(&p, &c, c.rules[0], c.depth + 1.0), gold));
        for on in [start - 1.0, end + 1.0] {
            assert!(shows(at(&p, &c, on, middle), gold), "{on}");
        }
    }

    #[test]
    fn without_a_border_the_indicator_draws_no_line() {
        let t = Theme::builtin();
        let c = bordered(0.0);
        let look = Look::new(&c);
        let a = audio((0.6, false), (0.8, false));
        let s = out(&c, &a, Form::Columns, None);
        let (p, _, scene) = columns(&a, &s, &look);
        assert_eq!(melted(&scene).len(), 1, "the fill alone");
        let c = laid(&s, &look);
        let ((start, end), middle) = (c.along, c.depth / 2.0);
        assert!(shows(at(&p, &c, c.rules[0], c.depth - 1.0), t.surface));
        for along in [start + 1.0, end - 1.0] {
            assert!(shows(at(&p, &c, along, middle), t.surface), "{along}");
        }
    }

    // ── Its shadow ───────────────────────────────────────────────────────────

    /// The indicator out at rest as `c` has it, on the surface it takes
    /// beside a right edge `right`.
    fn placed_on(c: &Config, right: &Edge) -> (Showing, Look, SurfaceSpec) {
        let look = Look::new(c);
        let s = out(c, &audio((0.6, false), (0.8, false)), Form::Columns, None);
        let spec = surface(&s, &look, right);
        (s, look, spec)
    }

    /// At the shipped settings, half its softness of 14 to its left, 4
    /// more below, and above as much as its place leaves room for: none at
    /// the top of the monitor, and none on its right, against the edge.
    #[test]
    fn the_indicator_s_band_lies_away_from_its_edge() {
        for (place, top, band) in [
            (IndicatorPlace::Middle, 0.0, (7, 0, 11, 7)),
            (IndicatorPlace::Top, 4.0, (4, 0, 11, 7)),
            (IndicatorPlace::Top, 0.0, (0, 0, 11, 7)),
        ] {
            let mut c = settings(100.0, 6.0);
            c.sound.indicator_place = place;
            let right = Edge {
                straight: (top, 1080.0 - top),
                ..right()
            };
            let (.., spec) = placed_on(&c, &right);
            assert_eq!(spec.shade, band, "{place:?} from {top}");
        }
    }

    #[test]
    fn no_band_for_the_indicator_at_strength_0() {
        let mut c = settings(100.0, 6.0);
        c.shadow.strength = 0.0;
        let (.., spec) = placed_on(&c, &right());
        assert_eq!(spec.shade, (0, 0, 0, 0));
    }

    /// Into its band, to the left of the box, and none past the edge it
    /// hangs from, onto a frame 20 wide down the monitor's side, which the
    /// frame's tiles draw.
    #[test]
    fn the_indicator_casts_its_shadow_past_its_edge() {
        let c = settings(100.0, 6.0);
        let right = Edge {
            edge: 1900.0,
            ..right()
        };
        let (s, look, spec) = placed_on(&c, &right);
        let size = (spec.size.0 as f32, spec.size.1 as f32);
        let edge = surface_edge(size, &right);
        let mut scene = Scene::new();
        let a = audio((0.6, false), (0.8, false));
        with_pen(|pen| draw_columns(&mut scene, pen, Some(&a), &s, &look, &edge));
        let (px, w) = testing::banded(&spec, &scene);
        let (top, _, _, left) = spec.shade;
        let at = |x: usize, y: usize| testing::at(&px, w, (x, y));
        // The box's far side lies a pixel into its surface.
        let middle = (top + spec.size.1 / 2) as usize;
        let beside = at(left as usize - 2, middle);
        assert!(testing::shaded(beside), "{beside:?}");
        let frame = left as usize + edge.edge.ceil() as usize;
        for y in 0..px.len() / 4 / w {
            for x in frame..w {
                assert_eq!(at(x, y), [0; 4], "on the frame at ({x}, {y})");
            }
        }
    }

    // ── Moving to a change ───────────────────────────────────────────────────

    /// The speakers at `volume`, not muted, beside the microphone.
    fn speakers(volume: f32) -> Levels {
        levels(("speakers", volume, false), MIC)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// A press, the most common change, shows the level moving from where
    /// it was, rather than already at its end.
    #[test]
    fn a_change_starts_the_line_at_the_level_before_it() {
        let t = Theme::builtin();
        let c = settings(150.0, 6.0);
        let look = Look::new(&c);
        let now = audio((0.75, false), (0.8, false));
        let levels = [&speakers(0.6), &Levels::of(&now)];
        let mut s = changing(&c, Form::Line, Some(Kind::Output), levels);
        assert!(near(s.meter(Kind::Output).0, 0.4));
        // 0.6 of up to 1.5, 768 px along.
        let p = line(&now, &s, &look);
        let y = on_line(&p, s.line.look);
        assert!(shows(pixel(&p, 760.0, y), t.primary));
        assert!(!shows(pixel(&p, 780.0, y), t.primary));
        frames(&mut s, 60.0, 1.5);
        assert!(near(s.meter(Kind::Output).0, 0.5));
        assert!(!s.moving());
    }

    /// At the shipped stiffness, a step of 5 % up to 150 % moves toward the
    /// level at every frame, never past it, comes within half a pixel of
    /// it in half a second, and is still before a second is out.
    #[test]
    fn the_level_eases_to_a_change_without_overshooting() {
        let c = settings(150.0, 6.0);
        let mut s = changing(
            &c,
            Form::Line,
            Some(Kind::Output),
            [&speakers(0.7), &speakers(0.75)],
        );
        let along: Vec<f32> = (frames(&mut s, 160.0, 1.0).iter())
            .map(|&(share, _)| share * 1920.0)
            .collect();
        let (from, to) = (0.7 / 1.5 * 1920.0, 0.75 / 1.5 * 1920.0);
        assert!(along.windows(2).all(|w| w[0] <= w[1]), "{along:?}");
        assert!(along.iter().all(|&x| x <= to + 1e-3), "{along:?}");
        assert!(along[15] - from < 0.9 * (to - from), "at once: {along:?}");
        assert!(to - along[79] < 0.5, "{} at half a second", along[79]);
        assert!(!s.moving());
    }

    /// Presses in a row, as a held key makes: each aims the level again at
    /// the speed it has, so that it moves one way without stopping.
    #[test]
    fn a_change_mid_motion_carries_on_at_the_speed_it_has() {
        let c = settings(150.0, 6.0);
        let levels = [&speakers(0.5), &speakers(0.55)];
        let mut s = changing(&c, Form::Line, Some(Kind::Output), levels);
        let mut shares = frames(&mut s, 60.0, 0.1);
        let (speed, _) = s.speed(Kind::Output);
        assert!(speed > 0.0);
        assert!(s.follow(&speakers(0.6)));
        assert_eq!(s.speed(Kind::Output).0, speed);
        shares.extend(frames(&mut s, 60.0, 1.0));
        let (end, _) = *shares.last().unwrap();
        assert!(near(end, 0.4));
        let on = shares.windows(2).all(|w| w[0].0 < w[1].0 || w[0].0 == end);
        assert!(on, "{shares:?}");
    }

    /// A mute crosses the fill's colour over to the faint one, and its
    /// length stays the level's.
    #[test]
    fn muting_fades_the_fill_and_keeps_its_length() {
        let t = Theme::builtin();
        let c = settings(150.0, 6.0);
        let look = Look::new(&c);
        let now = audio((0.75, true), (0.8, false));
        let before = Levels::of(&audio((0.75, false), (0.8, false)));
        let mut s = changing(
            &c,
            Form::Line,
            Some(Kind::Output),
            [&before, &Levels::of(&now)],
        );
        let at = |s: &Showing| {
            let p = line(&now, s, &look);
            pixel(&p, 500.0, on_line(&p, s.line.look))
        };
        let unmuted = at(&s);
        assert!(shows(unmuted, t.primary));
        let mut meters = frames(&mut s, 60.0, 0.05);
        let crossing = at(&s);
        meters.extend(frames(&mut s, 60.0, 1.0));
        let muted = at(&s);
        assert!(
            meters.iter().all(|&(share, _)| near(share, 0.5)),
            "{meters:?}"
        );
        assert!(meters.windows(2).all(|w| w[0].1 <= w[1].1), "{meters:?}");
        assert_eq!(meters.last().map(|&(_, m)| m), Some(1.0));
        assert!(!shows(muted, t.primary), "{muted:?}");
        assert!(
            crossing != unmuted && crossing != muted,
            "{unmuted:?}, {crossing:?}, {muted:?}"
        );
    }

    /// As headphones plugged in take the speakers' place: no change the
    /// user made, which brings nothing out, but the line already out moves
    /// to the new device's level, and goes when it would have.
    #[test]
    fn a_device_switched_in_moves_the_level_and_keeps_it_out_no_longer() {
        let c = settings(100.0, 6.0);
        let mut s = changing(
            &c,
            Form::Line,
            Some(Kind::Output),
            [&speakers(0.5), &speakers(0.5)],
        );
        let until = s.until;
        let headphones = levels(("headphones", 0.3, false), MIC);
        assert_eq!(changed(&speakers(0.5), &headphones), None);
        assert!(s.follow(&headphones));
        frames(&mut s, 60.0, 1.5);
        assert!(near(s.meter(Kind::Output).0, 0.3));
        assert_eq!(s.until, until);
    }

    /// tonish shows what it sets before the server answers, and the
    /// server's answer, a hair off it, moves nothing again.
    #[test]
    fn the_server_s_echo_of_a_level_moves_nothing() {
        let c = settings(100.0, 6.0);
        let levels = [&speakers(0.5), &speakers(0.55)];
        let mut s = changing(&c, Form::Line, Some(Kind::Output), levels);
        let aimed = s.meters[0].along;
        assert!(!s.follow(&speakers(0.552)));
        assert_eq!(s.meters[0].along, aimed);
        assert!(s.follow(&speakers(0.56)));
    }

    /// On the desktop, as on the line, the meter fills from the level
    /// before the change to the new one.
    #[test]
    fn the_columns_meters_ease_too() {
        let t = Theme::builtin();
        let c = settings(100.0, 6.0);
        let look = Look::new(&c);
        let now = audio((0.7, false), (0.8, false));
        let before = Levels::of(&audio((0.5, false), (0.8, false)));
        let mut s = changing(
            &c,
            Form::Columns,
            Some(Kind::Output),
            [&before, &Levels::of(&now)],
        );
        let filled = |s: &Showing, share: f32| {
            let (p, ..) = columns(&now, s, &look);
            let (x, top, bottom) = output_meter(&laid(s, &look));
            shows(pixel(&p, x, bottom - (bottom - top) * share), t.primary)
        };
        assert!(filled(&s, 0.45) && !filled(&s, 0.55));
        frames(&mut s, 60.0, 1.5);
        assert!(filled(&s, 0.65) && !filled(&s, 0.75));
    }

    /// The figure the output's column writes under its meter, with the
    /// sound as `a` has it.
    fn output_figure(s: &Showing, a: &Audio) -> String {
        figure(s, Kind::Output, a.device(true).unwrap())
    }

    /// From 50 % to 70 % up to 150 %: from where it was, then the volume
    /// the meter shows on its way, and once it rests, the volume set.
    #[test]
    fn the_columns_figure_counts_along_with_its_meter() {
        let c = settings(150.0, 6.0);
        let now = audio((0.7, false), (0.8, false));
        let before = Levels::of(&audio((0.5, false), (0.8, false)));
        let mut s = changing(
            &c,
            Form::Columns,
            Some(Kind::Output),
            [&before, &Levels::of(&now)],
        );
        assert_eq!(output_figure(&s, &now), "50%");
        frames(&mut s, 60.0, 0.1);
        let figure = output_figure(&s, &now);
        let counted: f32 = figure.trim_end_matches('%').parse().unwrap();
        assert!(counted > 50.0 && counted < 70.0, "{figure}");
        let shown = s.meter(Kind::Output).0 * 150.0;
        assert!((counted - shown).abs() <= 0.5, "{figure} by {shown}");
        frames(&mut s, 60.0, 1.5);
        assert_eq!(output_figure(&s, &now), "70%");
    }

    /// Muted and turned down at once, as another program may: "muted" from
    /// the first frame, rather than counting down first; and unmuted, the
    /// volume at once.
    #[test]
    fn a_muted_column_says_so_at_once() {
        let c = settings(100.0, 6.0);
        let muted = audio((0.5, true), (0.8, false));
        let before = Levels::of(&audio((0.7, false), (0.8, false)));
        let mut s = changing(
            &c,
            Form::Columns,
            Some(Kind::Output),
            [&before, &Levels::of(&muted)],
        );
        assert_eq!(output_figure(&s, &muted), "muted");
        frames(&mut s, 60.0, 0.1);
        assert_eq!(output_figure(&s, &muted), "muted");
        frames(&mut s, 60.0, 1.5);
        let unmuted = audio((0.5, false), (0.8, false));
        assert!(s.follow(&Levels::of(&unmuted)));
        assert_eq!(output_figure(&s, &unmuted), "50%");
    }

    /// The stiffer, the sooner a step of 5 % comes within a quarter of a
    /// pixel of its level, and at no stiffness does it pass the level.
    #[test]
    fn a_stiffer_level_settles_sooner_and_never_overshoots() {
        let settles = [100.0, 300.0, 800.0].map(|stiffness| {
            let mut c = settings(150.0, 6.0);
            c.sound.level_stiffness = stiffness;
            let levels = [&speakers(0.7), &speakers(0.75)];
            let mut s = changing(&c, Form::Line, Some(Kind::Output), levels);
            let shares = frames(&mut s, 160.0, 3.0);
            let to = 0.75 / 1.5;
            let past = shares.iter().any(|&(share, _)| share > to + 1e-6);
            assert!(!past, "past the level at {stiffness}: {shares:?}");
            (shares.iter())
                .position(|&(share, _)| (to - share) * 1920.0 < 0.25)
                .unwrap()
        });
        assert!(
            settles[0] > settles[1] && settles[1] > settles[2],
            "{settles:?}"
        );
    }

    // ── A change of the settings ─────────────────────────────────────────────

    /// Out for 3 s from its change, and from each change after; set to half
    /// a second while it shows, it stays as long as it was to, and from the
    /// next change on, half a second.
    #[test]
    fn it_goes_back_as_long_after_the_last_change_as_its_duration() {
        let mut c = settings(100.0, 6.0);
        c.sound.indicator_duration = 3.0;
        let (start, secs) = (Instant::now(), Duration::from_secs_f32);
        let levels = [&speakers(0.5), &speakers(0.55)];
        let changed = Some(Kind::Output);
        let columns = (40.0, 100.0);
        let mut s = Showing::new(
            OutputId(1),
            Form::Columns,
            changed,
            vec![Kind::Output, Kind::Input],
            columns,
            1920.0,
            levels,
            start,
            &c,
            &c.animation,
        );
        assert_eq!(s.until, start + secs(3.0));
        s.again(changed, start + secs(1.0));
        assert_eq!(s.until, start + secs(4.0));
        c.sound.indicator_duration = 0.5;
        s.retune(&speakers(0.55), &c, &c.animation);
        assert_eq!(s.until, start + secs(4.0), "as long as it was to");
        s.again(changed, start + secs(2.0));
        assert_eq!(s.until, start + secs(4.0), "no sooner than it was to");
        s.again(changed, start + secs(3.75));
        assert_eq!(s.until, start + secs(4.25));
    }

    /// At 60 % up to 100 %, then up to 150 %: at first where it was, then
    /// down to 40 % of the meter, never back, while the volume and its
    /// figure stay where they were.
    #[test]
    fn a_new_most_eases_the_meters_to_their_new_share() {
        let a = audio((0.6, false), (0.8, false));
        let mut s = out(&settings(100.0, 6.0), &a, Form::Columns, None);
        let more = settings(150.0, 6.0);
        s.retune(&Levels::of(&a), &more, &more.animation);
        assert!(near(s.meter(Kind::Output).0, 0.6));
        assert!(s.moving());
        let mut figures = Vec::new();
        let mut shares = Vec::new();
        for _ in 0..90 {
            shares.extend(frames(&mut s, 60.0, 1.0 / 60.0));
            figures.push(output_figure(&s, &a));
        }
        assert!(shares.windows(2).all(|w| w[0].0 >= w[1].0), "{shares:?}");
        assert!(near(shares.last().unwrap().0, 0.4), "{shares:?}");
        assert!(near(s.meter(Kind::Input).0, 0.8 / 1.5));
        assert!(figures.iter().all(|f| f == "60%"), "{figures:?}");
        assert!(!s.moving());
    }

    /// Made at 100 and set to 800 while it shows, the next change moves as
    /// it would have made at 800.
    #[test]
    fn a_new_stiffness_moves_the_next_change() {
        let stiffness = |stiffness| {
            let mut c = settings(150.0, 6.0);
            c.sound.level_stiffness = stiffness;
            c
        };
        let still = [&speakers(0.5), &speakers(0.5)];
        let line = |c: &Config| changing(c, Form::Line, Some(Kind::Output), still);
        let (mut soft, mut retuned, mut stiff) = (
            line(&stiffness(100.0)),
            line(&stiffness(100.0)),
            line(&stiffness(800.0)),
        );
        let stiffer = stiffness(800.0);
        retuned.retune(&speakers(0.5), &stiffer, &stiffer.animation);
        let moved = |s: &mut Showing| {
            assert!(s.follow(&speakers(0.6)));
            frames(s, 160.0, 0.2)
        };
        let (soft, retuned, stiff) = (moved(&mut soft), moved(&mut retuned), moved(&mut stiff));
        assert_eq!(retuned, stiff);
        assert_ne!(retuned, soft);
    }

    /// Set to fold in another way while it shows, it goes back in that way.
    #[test]
    fn a_new_fold_takes_it_back_in() {
        let mut slow = settings(100.0, 6.0);
        slow.animation.fold.stiffness /= 4.0;
        let a = audio((0.6, false), (0.8, false));
        let mut retuned = out(&settings(100.0, 6.0), &a, Form::Columns, None);
        retuned.retune(&Levels::of(&a), &slow, &slow.animation);
        let mut made = out(&slow, &a, Form::Columns, None);
        let back = |s: &mut Showing| {
            s.back();
            frames(s, 60.0, 0.2);
            s.spring.value
        };
        assert_eq!(back(&mut retuned), back(&mut made));
    }

    /// A change of the step, the font and the colour past 100 % leaves the
    /// meters where they rest, and asks for no frames.
    #[test]
    fn a_change_of_another_setting_moves_nothing() {
        let c = settings(150.0, 6.0);
        let a = audio((0.6, false), (0.8, true));
        let mut s = out(&c, &a, Form::Columns, Some(Kind::Output));
        let meters: Vec<_> = (s.meters.iter())
            .map(|m| (m.along, m.volume, m.muted))
            .collect();
        let mut other = c.clone();
        other.sound.step = 1.0;
        other.font.size = 16.0;
        other.sound.amplified_color = Paint::Role(Role::Bad);
        s.retune(&Levels::of(&a), &other, &other.animation);
        let after: Vec<_> = (s.meters.iter())
            .map(|m| (m.along, m.volume, m.muted))
            .collect();
        assert_eq!(after, meters);
        assert!(!s.moving());
    }

    // ── Over a fullscreen window ─────────────────────────────────────────────

    const LINES: [SoundLine; 3] = [SoundLine::Glow, SoundLine::Segments, SoundLine::Sink];

    /// [`settings`] with the line in look `line`.
    fn with_line(line: SoundLine, most: f32) -> Config {
        let mut c = settings(most, 6.0);
        c.sound.line = line;
        c
    }

    fn thickness(line: SoundLine) -> f32 {
        match line {
            SoundLine::Glow => GLOW,
            SoundLine::Segments => SEGMENT.0,
            SoundLine::Sink => SINK.0,
        }
    }

    /// The middle row of the line in look `line`, all the way out.
    fn on_line(p: &Picture, line: SoundLine) -> f32 {
        p.h as f32 - thickness(line) / 2.0
    }

    /// Where row `y` of `p` is drawn on, from the first pixel of each run
    /// to the one after its last.
    fn runs(p: &Picture, y: f32) -> Vec<(usize, usize)> {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for x in 0..p.w as usize {
            if pixel(p, x as f32, y)[3] == 0 {
                continue;
            }
            match runs.last_mut() {
                Some((_, end)) if *end == x => *end = x + 1,
                _ => runs.push((x, x + 1)),
            }
        }
        runs
    }

    #[test]
    fn the_line_is_filled_to_its_share_of_most() {
        let t = Theme::builtin();
        for l in LINES {
            let c = with_line(l, 150.0);
            let look = Look::new(&c);
            let drawn = |a: &Audio, changed| line(a, &out(&c, a, Form::Line, Some(changed)), &look);
            let p = drawn(&audio((0.75, false), (0.8, false)), Kind::Output);
            let y = on_line(&p, l);
            assert!(shows(pixel(&p, 950.0, y), t.primary), "{l:?}");
            let track = pixel(&p, 970.0, y);
            assert!(!shows(track, t.primary) && track[3] > 0, "{l:?}: {track:?}");
            let p = drawn(&audio((0.75, false), (0.75, false)), Kind::Input);
            assert!(shows(pixel(&p, 950.0, y), t.secondary), "{l:?}");
            // Muted, as far, faint.
            let p = drawn(&audio((0.75, false), (0.75, true)), Kind::Input);
            let (faint, track) = (pixel(&p, 950.0, y), pixel(&p, 970.0, y));
            assert!(!shows(faint, t.secondary), "{l:?}: {faint:?}");
            assert!(
                faint[0] > track[0],
                "{l:?}: {faint:?} over the track's {track:?}"
            );
        }
    }

    /// At 120 % of up to 150 %: the accent to two thirds of the width, and
    /// the warning's colour from there to four fifths.
    #[test]
    fn the_line_warns_past_100() {
        let t = Theme::builtin();
        for l in LINES {
            let c = with_line(l, 150.0);
            let a = audio((1.2, false), (0.8, false));
            let s = out(&c, &a, Form::Line, Some(Kind::Output));
            let p = line(&a, &s, &Look::new(&c));
            let y = on_line(&p, l);
            assert!(shows(pixel(&p, 1270.0, y), t.primary), "{l:?}");
            assert!(shows(pixel(&p, 1290.0, y), t.alert), "{l:?}");
            assert!(shows(pixel(&p, 1530.0, y), t.alert), "{l:?}");
            assert!(!shows(pixel(&p, 1545.0, y), t.alert), "{l:?}");
        }
    }

    #[test]
    fn the_line_runs_the_whole_width_of_the_monitor() {
        let t = Theme::builtin();
        for l in LINES {
            let drawn = |most: f32, volume: f32| {
                let c = with_line(l, most);
                let a = audio((volume, false), (0.8, false));
                let s = out(&c, &a, Form::Line, Some(Kind::Output));
                line(&a, &s, &Look::new(&c))
            };
            let p = drawn(100.0, 1.0);
            assert_eq!(p.w, 1920);
            let y = on_line(&p, l);
            assert!(shows(pixel(&p, 0.0, y), t.primary), "{l:?}");
            assert!(shows(pixel(&p, 1919.0, y), t.primary), "{l:?}");
            let p = drawn(150.0, 1.5);
            assert!(shows(pixel(&p, 1919.0, y), t.alert), "{l:?}");
        }
    }

    /// Nothing over the window but the line, Glow's halo round its fill,
    /// and the mark at 100 % that stands over it where the volume goes
    /// past.
    #[test]
    fn the_line_shows_no_figure() {
        let (reach, _) = SHADOW_ROUNDS[SHADOW_ROUNDS.len() - 1];
        for l in LINES {
            for most in [100.0, 150.0] {
                let c = with_line(l, most);
                let look = Look::new(&c);
                let a = audio((0.5, false), (0.8, false));
                let s = out(&c, &a, Form::Line, Some(Kind::Output));
                let p = line(&a, &s, &look);
                let (mark, fill) = (1920.0 / look.most, 1920.0 * 0.5 / look.most);
                for y in 0..(p.h as f32 - thickness(l)) as usize {
                    for x in 0..p.w as usize {
                        let on_mark = most > 100.0 && (x as f32 - mark).abs() <= 1.5;
                        let in_halo = l == SoundLine::Glow && x as f32 <= fill + reach;
                        if !on_mark && !in_halo {
                            let alpha = pixel(&p, x as f32, y as f32)[3];
                            assert_eq!(alpha, 0, "{l:?} at ({x}, {y}) up to {most}");
                        }
                    }
                }
            }
        }
    }

    /// Whether premultiplied `px` is `color` at some opacity, to within 6
    /// per channel.
    fn tinted(px: [u8; 4], color: Rgba) -> bool {
        let alpha = px[3] as f32 / 255.0;
        let off = (px[..3].iter().zip([color.r, color.g, color.b]))
            .any(|(&c, h)| (c as f32 / alpha - h as f32).abs() > 6.0);
        px[3] > 0 && !off
    }

    /// Over the fill, its colour, faint at rest and stronger while the
    /// level moves, fading toward the surface's top short of it, so that no
    /// box shows round the halo.
    #[test]
    fn glow_lays_a_halo_of_its_colour_over_the_fill_that_flares_while_it_moves() {
        let t = Theme::builtin();
        let c = with_line(SoundLine::Glow, 150.0);
        let look = Look::new(&c);
        let now = audio((0.75, false), (0.8, false));
        let rest = out(&c, &now, Form::Line, Some(Kind::Output));
        let before = Levels::of(&audio((0.3, false), (0.8, false)));
        let mut moving = changing(
            &c,
            Form::Line,
            Some(Kind::Output),
            [&before, &Levels::of(&now)],
        );
        frames(&mut moving, 60.0, 0.05);
        let over = |s: &Showing| {
            let p = line(&now, s, &look);
            pixel(&p, 200.0, p.h as f32 - GLOW - 1.0)
        };
        let (calm, flaring) = (over(&rest), over(&moving));
        assert!(calm[3] > 0 && flaring[3] > calm[3], "{calm:?}, {flaring:?}");
        for px in [calm, flaring] {
            assert!(tinted(px, t.primary), "{px:?} against {:?}", t.primary);
        }
        let p = line(&now, &rest, &look);
        let up: Vec<u8> = (0..(p.h as f32 - GLOW) as usize)
            .map(|y| pixel(&p, 200.0, y as f32)[3])
            .collect();
        assert!(up.windows(2).all(|w| w[0] <= w[1]), "{up:?}");
        assert_eq!(up[0], 0, "{up:?}");
    }

    /// Glow at rest at `volume` up to `most` per cent, the line's colour
    /// past 100 % the scheme's bad.
    fn glowing(volume: f32, most: f32) -> Picture {
        let mut c = with_line(SoundLine::Glow, most);
        c.sound.line_amplified_color = Paint::Role(Role::Bad);
        let a = audio((volume, false), (0.8, false));
        let s = out(&c, &a, Form::Line, Some(Kind::Output));
        line(&a, &s, &Look::new(&c))
    }

    /// At 120 % up to 150 %: over 50 %, the accent's, and over 110 %, the
    /// colour past 100 %'s.
    #[test]
    fn glow_s_halo_takes_the_colour_past_100_only_past_the_mark() {
        let t = Theme::builtin();
        let p = glowing(1.2, 150.0);
        let y = p.h as f32 - GLOW - 1.0;
        let (fill, past) = (pixel(&p, 640.0, y), pixel(&p, 1408.0, y));
        assert!(tinted(fill, t.primary), "{fill:?}");
        assert!(tinted(past, t.bad), "{past:?}");
    }

    /// Above the mark at 100 %, the halo's either side of the cut is as
    /// strong as a few pixels further out: neither laid twice over the cut
    /// nor missing from it, where the mark falls on a pixel's edge or
    /// inside one.
    #[test]
    fn glow_s_halo_is_drawn_once_at_the_mark() {
        for most in [150.0, 140.0] {
            let p = glowing(1.2, most);
            let y = p.h as f32 - GLOW - STANDS - 1.0;
            let mark = 1920.0 / (most / 100.0);
            let alpha = |x: f32| pixel(&p, x, y)[3];
            let further = [alpha(mark - 8.0), alpha(mark + 8.0)];
            assert!(further.iter().all(|&a| a > 0), "{further:?} up to {most}");
            for x in [mark - 1.0, mark, mark + 1.0] {
                let near = further.iter().any(|&a| a.abs_diff(alpha(x)) <= 1);
                assert!(near, "{} at {x} by {further:?} up to {most}", alpha(x));
            }
        }
    }

    /// Up to 100 % in steps of 5 %, twenty segments, and at 52.5 % the
    /// eleventh filled half way.
    #[test]
    fn segments_are_one_per_step_and_the_one_the_level_is_in_fills_partly() {
        let t = Theme::builtin();
        let c = with_line(SoundLine::Segments, 100.0);
        let a = audio((0.525, false), (0.8, false));
        let s = out(&c, &a, Form::Line, Some(Kind::Output));
        let p = line(&a, &s, &Look::new(&c));
        let y = on_line(&p, SoundLine::Segments);
        let runs = runs(&p, y);
        assert_eq!(runs.len(), 20, "{runs:?}");
        let at = |i: usize, along: f32| {
            let (x0, x1) = runs[i];
            pixel(&p, x0 as f32 + (x1 - x0) as f32 * along, y)
        };
        assert!(shows(at(9, 0.75), t.primary));
        assert!(shows(at(10, 0.25), t.primary));
        assert!(!shows(at(10, 0.75), t.primary));
    }

    /// Steps of 1 % up to 150 % would make 150 segments, 2 px wide on a
    /// monitor 600 wide: fewer, of 6 px at least.
    #[test]
    fn segments_keep_at_least_6_px_wide() {
        let mut c = with_line(SoundLine::Segments, 150.0);
        c.sound.step = 1.0;
        let look = Look::new(&c);
        let a = audio((1.0, false), (0.8, false));
        let s = out(&c, &a, Form::Line, Some(Kind::Output));
        let p = line_on(&a, &s, &look, 600.0);
        let runs = runs(&p, on_line(&p, SoundLine::Segments));
        assert!(runs.len() > 1 && runs.len() < 150, "{runs:?}");
        assert!(runs.iter().all(|(x0, x1)| x1 - x0 >= 6), "{runs:?}");
    }

    /// A third of the way out, the segments on the left are lit, fainter
    /// further right, and those on the right are still dark.
    #[test]
    fn segments_light_from_the_left_as_they_come_in() {
        let c = with_line(SoundLine::Segments, 100.0);
        let look = Look::new(&c);
        let a = audio((0.5, false), (0.8, false));
        let mut s = out(&c, &a, Form::Line, Some(Kind::Output));
        let p = line(&a, &s, &look);
        let y = on_line(&p, SoundLine::Segments);
        let middles: Vec<f32> = (runs(&p, y).iter())
            .map(|&(x0, x1)| (x0 + x1) as f32 / 2.0)
            .collect();
        assert_eq!(middles.len(), 20);
        s.spring = Spring::new(0.3);
        let p = line(&a, &s, &look);
        let alphas: Vec<u8> = middles.iter().map(|&x| pixel(&p, x, y)[3]).collect();
        assert!(alphas[0] > 0, "{alphas:?}");
        assert!(alphas.windows(2).all(|w| w[0] >= w[1]), "{alphas:?}");
        assert_eq!(alphas[19], 0, "{alphas:?}");
    }

    /// Half way out, Sink is still partly under the bottom edge, and
    /// fainter; muted, it is half as thick.
    #[test]
    fn sink_slides_up_out_of_the_edge_and_sinks_to_half_when_muted() {
        let c = with_line(SoundLine::Sink, 100.0);
        let look = Look::new(&c);
        let a = audio((0.5, false), (0.8, false));
        let mut s = out(&c, &a, Form::Line, Some(Kind::Output));
        let top = |p: &Picture| (0..p.h as usize).find(|&y| pixel(p, 100.0, y as f32)[3] > 0);
        let p = line(&a, &s, &look);
        let h = p.h as usize;
        assert_eq!(top(&p), Some(h - 6));
        let bottom = |p: &Picture| pixel(p, 100.0, h as f32 - 1.0)[3];
        assert_eq!(bottom(&p), 255);
        s.spring = Spring::new(0.5);
        let p = line(&a, &s, &look);
        assert_eq!(top(&p), Some(h - 3));
        assert!(bottom(&p) < 255, "fading in");
        let muted = audio((0.5, true), (0.8, false));
        let s = out(&c, &muted, Form::Line, Some(Kind::Output));
        assert_eq!(top(&line(&muted, &s, &look)), Some(h - 3));
    }

    /// The box's set to the scheme's bad and the line's to its good, each
    /// takes its own past 100 %, in place of the alert.
    #[test]
    fn past_100_takes_the_colour_its_setting_gives_on_the_line_and_the_columns() {
        let t = Theme::builtin();
        assert_ne!(t.bad, t.alert);
        let mut c = with_line(SoundLine::Glow, 150.0);
        c.sound.amplified_color = Paint::Role(Role::Bad);
        c.sound.line_amplified_color = Paint::Role(Role::Good);
        let look = Look::new(&c);
        let a = audio((1.2, false), (0.8, false));
        let s = out(&c, &a, Form::Line, Some(Kind::Output));
        let p = line(&a, &s, &look);
        let y = on_line(&p, SoundLine::Glow);
        assert!(shows(pixel(&p, 1400.0, y), t.good));
        let s = out(&c, &a, Form::Columns, None);
        let (p, ..) = columns(&a, &s, &look);
        let (x, top, bottom) = output_meter(&laid(&s, &look));
        let level = bottom - (bottom - top) * 0.8;
        assert!(shows(pixel(&p, x, level + 2.0), t.bad));
    }

    /// On the box, the output's level in the scheme's good, the input's in
    /// a colour of its own and the brightness in another, low on their
    /// meters; along the line, the output's in the scheme's bad, the
    /// input's and the brightness in others of their own, which the box's
    /// colours don't reach.
    #[test]
    fn the_levels_take_their_own_colours_on_the_box_and_on_the_line() {
        let t = Theme::builtin();
        let (own, line_own) = (Rgba::from_hex(0x3cb4a0, 1.0), Rgba::from_hex(0xd08770, 1.0));
        let (bright, line_bright) = (Rgba::from_hex(0x5e81ac, 1.0), Rgba::from_hex(0xb48ead, 1.0));
        let mut c = with_line(SoundLine::Sink, 100.0);
        (c.sound.output_color, c.sound.input_color) = (Paint::Role(Role::Good), Paint::Own(own));
        (c.sound.line_output_color, c.sound.line_input_color) =
            (Paint::Role(Role::Bad), Paint::Own(line_own));
        (c.sound.brightness_color, c.sound.line_brightness_color) =
            (Paint::Own(bright), Paint::Own(line_bright));
        let look = Look::new(&c);
        let a = audio((0.6, false), (0.8, false));
        let s = lit(&c, &a, Form::Columns, None, 0.5);
        let (p, ..) = columns(&a, &s, &look);
        let laid = laid(&s, &look);
        assert_eq!(laid.tops.len(), 3);
        for (&(_, top), color) in laid.tops.iter().zip([t.good, own, bright]) {
            let [p0, p1] = laid.meter(top);
            let at = pixel(&p, (p0.x + p1.x) / 2.0, p1.y - 6.0);
            assert!(shows(at, color), "{at:?} for {color:?}");
        }
        let lines = [
            (Kind::Output, t.bad),
            (Kind::Input, line_own),
            (Kind::Brightness, line_bright),
        ];
        for (target, color) in lines {
            let s = lit(&c, &a, Form::Line, Some(target), 0.5);
            let p = line(&a, &s, &look);
            let at = pixel(&p, 100.0, on_line(&p, SoundLine::Sink));
            assert!(shows(at, color), "{target:?}: {at:?} for {color:?}");
        }
    }

    /// Sink at half, up to 100 %, at rest: the track's pixel past the fill,
    /// on its own, the surface at 60 % as shipped, and a colour of its own
    /// at its own strength, or nothing at none.
    #[test]
    fn the_track_is_drawn_in_its_colour_at_its_strength() {
        let t = Theme::builtin();
        let own = Rgba::from_hex(0x3cb4a0, 1.0);
        let track = |color: Paint, opacity: f32| {
            let mut c = with_line(SoundLine::Sink, 100.0);
            (c.sound.line_track_color, c.sound.line_track_opacity) = (color, opacity);
            let a = audio((0.5, false), (0.8, false));
            let s = out(&c, &a, Form::Line, Some(Kind::Output));
            let p = line(&a, &s, &Look::new(&c));
            pixel(&p, 1500.0, on_line(&p, SoundLine::Sink))
        };
        let shipped = track(Paint::Scheme, 60.0);
        assert!(tinted(shipped, t.surface), "{shipped:?}");
        assert!(shipped[3].abs_diff(153) <= 1, "{shipped:?}");
        let set = track(Paint::Own(own), 40.0);
        assert!(tinted(set, own), "{set:?}");
        assert!(set[3].abs_diff(102) <= 1, "{set:?}");
        assert_eq!(track(Paint::Own(own), 0.0)[3], 0);
    }

    /// Sink at 120 % of up to 150 %, at rest: the mark where it stands out
    /// past the line, white as shipped and a colour of its own as set,
    /// each at 70 %.
    #[test]
    fn the_mark_is_drawn_in_its_colour_at_70_per_cent() {
        let own = Rgba::from_hex(0x3cb4a0, 1.0);
        let mark = |color: Paint| {
            let mut c = with_line(SoundLine::Sink, 150.0);
            c.sound.line_mark_color = color;
            let a = audio((1.2, false), (0.8, false));
            let s = out(&c, &a, Form::Line, Some(Kind::Output));
            let p = line(&a, &s, &Look::new(&c));
            pixel(&p, 1280.0, p.h as f32 - SINK.0 - STANDS / 2.0)
        };
        let white = Rgba::from_rgb(255, 255, 255, 1.0);
        for (color, want) in [(Paint::Scheme, white), (Paint::Own(own), own)] {
            let px = mark(color);
            assert!(tinted(px, want), "{px:?} for {want:?}");
            assert!(px[3].abs_diff(179) <= 1, "{px:?}");
        }
    }

    /// With no colour of its own, the output's level is the scheme's accent
    /// and the input's its second colour, and one set by the scheme's word
    /// is that colour, in whichever scheme it is drawn.
    #[test]
    fn a_level_with_the_scheme_s_colour_follows_the_scheme() {
        let builtin = Theme::builtin();
        let other = Theme {
            primary: Rgba::from_hex(0x7aa2f7, 1.0),
            secondary: Rgba::from_hex(0xbb9af7, 1.0),
            bad: Rgba::from_hex(0xf7768e, 1.0),
            ..builtin.clone()
        };
        let shipped = Look::new(&settings(100.0, 6.0));
        let mut c = settings(100.0, 6.0);
        c.sound.input_color = Paint::Role(Role::Bad);
        let bad = Look::new(&c);
        for t in [builtin, other] {
            assert_eq!(shipped.tone(&t, Kind::Output), t.primary);
            assert_eq!(shipped.tone(&t, Kind::Input), t.secondary);
            assert_eq!(bad.tone(&t, Kind::Input), t.bad);
        }
    }

    /// Coming in, past its place and at rest, at the most and short of it,
    /// at half, once and three times its thickness, along either edge:
    /// nothing of any look reaches further from its edge than its surface
    /// is deep.
    #[test]
    fn the_line_s_surface_holds_every_look_at_every_thickness() {
        let edges = [LineEdge::Bottom, LineEdge::Top];
        for (l, thickness, edge) in (LINES.into_iter())
            .flat_map(|l| [0.5, 1.0, 3.0].map(|k| (l, k)))
            .flat_map(|(l, k)| edges.map(|e| (l, k, e)))
        {
            for (most, volume) in [(100.0, 1.0), (150.0, 1.2)] {
                let mut c = with_line(l, most);
                (c.sound.line_thickness, c.sound.line_edge) = (thickness, edge);
                let look = Look::new(&c);
                let a = audio((volume, false), (0.8, false));
                let levels = [&speakers(0.5), &Levels::of(&a)];
                let mut s = Showing::new(
                    OutputId(1),
                    Form::Line,
                    Some(Kind::Output),
                    vec![Kind::Output, Kind::Input],
                    (0.0, 0.0),
                    1920.0,
                    levels,
                    Instant::now(),
                    &c,
                    &c.animation,
                );
                let deep = size(&s, &look).1;
                // The surface 400 wide, with room on either side across.
                let (w, room) = (400.0, 20.0);
                let area = [Point::new(0.0, room), Point::new(w, room + deep)];
                let beyond = match edge {
                    LineEdge::Bottom => 0..room as usize,
                    LineEdge::Top => (room + deep) as usize..(deep + 2.0 * room) as usize,
                };
                for frame in 0..45 {
                    frames(&mut s, 60.0, 1.0 / 60.0);
                    let mut scene = Scene::new();
                    draw_line(&mut scene, &Theme::builtin(), Some(&a), &s, &look, area);
                    let p = Picture::paint((w, deep + 2.0 * room), 1.0, &scene.shapes);
                    for y in beyond.clone() {
                        for x in 0..p.w as usize {
                            let alpha = pixel(&p, x as f32, y as f32)[3];
                            assert_eq!(
                                alpha, 0,
                                "{l:?} ×{thickness} {edge:?} up to {most} at ({x}, {y}), frame {frame}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// At twice its thickness, each look's fill is twice as thick.
    #[test]
    fn a_thicker_line_is_thicker_by_the_same_share_in_every_look() {
        let t = Theme::builtin();
        for l in LINES {
            let thick = |k: f32| {
                let mut c = with_line(l, 100.0);
                c.sound.line_thickness = k;
                let a = audio((0.75, false), (0.8, false));
                let s = out(&c, &a, Form::Line, Some(Kind::Output));
                let p = line(&a, &s, &Look::new(&c));
                // In the middle of the first segment, or of the fill.
                let (x0, x1) = runs(&p, p.h as f32 - 1.0)[0];
                let x = (x0 + x1) as f32 / 2.0;
                (0..p.h as usize)
                    .filter(|&y| shows(pixel(&p, x, y as f32), t.primary))
                    .count()
            };
            assert_eq!(thick(1.0), thickness(l) as usize, "{l:?}");
            assert_eq!(thick(2.0), 2 * thick(1.0), "{l:?}");
        }
    }

    /// Row by row from its edge, the same pixels, in every look, with the
    /// mark at 100 % and Glow's halo.
    #[test]
    fn a_line_along_the_top_is_the_one_along_the_bottom_turned_over() {
        let a = audio((1.2, false), (0.8, false));
        for l in LINES {
            let drawn = |edge| {
                let mut c = with_line(l, 150.0);
                c.sound.line_edge = edge;
                let s = out(&c, &a, Form::Line, Some(Kind::Output));
                line_on(&a, &s, &Look::new(&c), 600.0)
            };
            let (bottom, top) = (drawn(LineEdge::Bottom), drawn(LineEdge::Top));
            assert_eq!((top.w, top.h), (bottom.w, bottom.h));
            let h = bottom.h as f32;
            for y in 0..bottom.h {
                for x in 0..bottom.w {
                    let (x, y) = (x as f32, y as f32);
                    let (down, up) = (pixel(&bottom, x, y), pixel(&top, x, h - 1.0 - y));
                    assert_eq!(down, up, "{l:?} at ({x}, {y})");
                }
            }
        }
    }

    /// At half the monitor's width, from a quarter of the way along to
    /// three quarters, its ends round where the whole line's are square.
    #[test]
    fn a_shorter_line_is_centred_with_round_ends() {
        let a = audio((0.5, false), (0.8, false));
        let drawn = |length: f32| {
            let mut c = with_line(SoundLine::Sink, 100.0);
            c.sound.line_length = length;
            let s = out(&c, &a, Form::Line, Some(Kind::Output));
            line(&a, &s, &Look::new(&c))
        };
        let p = drawn(50.0);
        let (y, edge) = (on_line(&p, SoundLine::Sink), p.h as f32 - 1.0);
        assert_eq!(runs(&p, y), [(480, 1440)]);
        let alpha = |x: f32| pixel(&p, x, edge)[3];
        assert!(
            alpha(480.0) < 255 && alpha(483.0) == 255,
            "the fill's start"
        );
        assert!(alpha(1439.0) < alpha(1436.0), "the track's end");
        let whole = drawn(100.0);
        assert_eq!(pixel(&whole, 0.0, edge)[3], 255);
        assert_eq!(pixel(&whole, 1919.0, edge), pixel(&whole, 1910.0, edge));
    }

    /// Half as long, twenty steps of 5 % make twenty segments across the
    /// line's half alone; and steps of 1 % up to 150 % on a line 300 long
    /// make as many of 6 px at least as fill it.
    #[test]
    fn segments_fit_their_count_into_a_shorter_line() {
        let a = audio((0.5, false), (0.8, false));
        let mut c = with_line(SoundLine::Segments, 100.0);
        c.sound.line_length = 50.0;
        let s = out(&c, &a, Form::Line, Some(Kind::Output));
        let p = line(&a, &s, &Look::new(&c));
        let runs_at = |p: &Picture| runs(p, on_line(p, SoundLine::Segments));
        let half = runs_at(&p);
        assert_eq!(half.len(), 20, "{half:?}");
        assert_eq!((half[0].0, half[19].1), (480, 1440), "{half:?}");
        (c.sound.step, c.sound.most) = (1.0, 150.0);
        let s = out(&c, &a, Form::Line, Some(Kind::Output));
        let narrow = runs_at(&line_on(&a, &s, &Look::new(&c), 600.0));
        assert!(narrow.len() > 1 && narrow.len() < 150, "{narrow:?}");
        assert!(narrow.iter().all(|(x0, x1)| x1 - x0 >= 6), "{narrow:?}");
        let (first, last) = (narrow[0].0, narrow[narrow.len() - 1].1);
        assert!(first == 150 && last == 450, "{narrow:?}");
    }

    // ── The room round the levels ────────────────────────────────────────────

    /// Each level's icon starts `padding` in from the box's end, the rule
    /// lies `padding` from each level, and the widest figure, "muted" or
    /// the most as the font has them, `padding` from the box's far side.
    #[test]
    fn the_padding_is_the_room_round_the_columns() {
        let t = Theme::builtin();
        let c = settings(150.0, 6.0);
        let look = Look::new(&c);
        let width =
            |text| with_pen(|pen| pen.fonts.measure(Family::Sans, text, FIGURE.0 * look.em));
        let muted = width("muted") > width("150%");
        let a = audio((1.5, muted), (0.8, false));
        let s = out(&c, &a, Form::Columns, None);
        let c = laid(&s, &look);
        let column = COLUMN * look.em;
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(c.tops[0].1 - c.along.0, 6.0));
        assert!(near(c.rules[0] - (c.tops[0].1 + column), 6.0));
        assert!(near(c.tops[1].1 - c.rules[0], 6.0));
        assert!(near(c.along.1 - (c.tops[1].1 + column), 6.0));
        let (p, icons, _) = columns(&a, &s, &look);
        let first = icons[0].center.y - icons[0].side / 2.0;
        assert!(near(first - c.along.0, 6.0), "{first}");
        // The figure's ink, give or take its letters' own margins.
        let far = p.w as f32 - c.depth;
        let y = c.figure(c.tops[0].1).y;
        // From a pixel inside the box's far side, which is antialiased.
        let ink = (far.ceil() as usize + 1..p.w as usize)
            .find(|&x| {
                (y as usize - 4..y as usize + 4)
                    .any(|y| !shows(pixel(&p, x as f32, y as f32), t.surface))
            })
            .unwrap() as f32;
        assert!(
            (ink - far - 6.0).abs() <= 1.5,
            "ink from {ink}, the far side at {far}"
        );
    }

    #[test]
    fn a_smaller_padding_makes_a_narrower_box() {
        let measured = |padding| with_pen(|pen| look(100.0, padding).measure(pen.fonts, 2));
        let (small, large) = (measured(0.0), measured(12.0));
        assert!(
            (large.0 - small.0 - 24.0).abs() < 0.01,
            "{small:?}, {large:?}"
        );
        assert!(
            (large.1 - small.1 - 48.0).abs() < 0.01,
            "{small:?}, {large:?}"
        );
        let width = |padding| {
            let c = settings(100.0, padding);
            let s = out(&c, &audio((0.6, false), (0.8, false)), Form::Columns, None);
            size(&s, &Look::new(&c)).0
        };
        assert!(width(0.0) < width(6.0) && width(6.0) < width(12.0));
    }

    #[test]
    fn the_box_is_deep_enough_for_muted_and_the_most() {
        for most in [100.0, 150.0] {
            let look = look(most, 6.0);
            let (depth, _) = with_pen(|pen| look.measure(pen.fonts, 2));
            let holds = depth - 2.0 * look.padding;
            for text in ["muted", "none", &volume(look.most)] {
                let w = with_pen(|pen| pen.fonts.measure(Family::Sans, text, FIGURE.0 * look.em));
                assert!(holds >= w - 0.01, "{text} at {most}: {w} in {holds}");
            }
            assert!(holds >= ICON * look.em && holds >= (METER.1 + 2.0 * MARK.0) * look.em);
        }
    }

    // ── Size and place ───────────────────────────────────────────────────────

    /// At twice the scale, the icons, the meters, the figures and the
    /// padding are twice as large, and so the box is twice as long, and
    /// twice as deep as the font measures its widest figure.
    #[test]
    fn a_larger_scale_makes_the_whole_box_larger_padding_included() {
        let at = |scale: f32| {
            let mut c = settings(100.0, 6.0);
            c.sound.indicator_scale = scale;
            c
        };
        let (small, large) = (at(1.0), at(2.0));
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        let measured = |c: &Config| with_pen(|pen| Look::new(c).measure(pen.fonts, 2));
        let ((d1, l1), (d2, l2)) = (measured(&small), measured(&large));
        assert!(close(l2, 2.0 * l1), "{l1} {l2}");
        // As wide as its widest figure, as the font measures it at each size.
        assert!((d2 / d1 - 2.0).abs() < 0.05, "{d1} {d2}");
        let a = audio((0.6, false), (0.8, false));
        let drawn = |c: &Config| {
            let look = Look::new(c);
            let s = out(c, &a, Form::Columns, None);
            let (_, icons, _) = columns(&a, &s, &look);
            let c = laid(&s, &look);
            let [p0, p1] = c.meter(c.tops[0].1);
            (icons[0].side, p1.y - p0.y, c.tops[0].1 - c.along.0)
        };
        let ((icon1, meter1, room1), (icon2, meter2, room2)) = (drawn(&small), drawn(&large));
        assert!(close(icon2, 2.0 * icon1) && close(meter2, 2.0 * meter1));
        assert!(close(room1, 6.0) && close(room2, 12.0), "{room1} {room2}");
    }

    /// A monitor's right edge, straight from under a bar 44 high to the
    /// bottom of a monitor 1920 × 1080.
    fn under_a_bar() -> Edge {
        Edge {
            straight: (44.0, 1080.0),
            ..right()
        }
    }

    /// Hanging from the top of the edge's straight part, its middle or its
    /// end, on the monitor's whole edge, as a preview draws it, and on a
    /// surface of its own, whose margin puts it there; on that surface, as
    /// long as it hangs, the box is laid out at its start, whatever the
    /// place.
    #[test]
    fn the_box_sits_at_the_top_the_middle_or_the_bottom_of_the_edge() {
        let a = audio((0.6, false), (0.8, false));
        let mut on_own = Vec::new();
        for place in [
            IndicatorPlace::Top,
            IndicatorPlace::Middle,
            IndicatorPlace::Bottom,
        ] {
            let mut c = settings(100.0, 6.0);
            c.sound.indicator_place = place;
            let look = Look::new(&c);
            let s = out(&c, &a, Form::Columns, None);
            let hung = look.hung(s.columns);
            let want = match place {
                IndicatorPlace::Top => 44.0,
                IndicatorPlace::Middle => (44.0 + 1080.0 - hung) / 2.0,
                IndicatorPlace::Bottom => 1080.0 - hung,
            };
            let whole = Columns::new(&look, &s, &under_a_bar());
            let corner = look.fitted(s.columns.0).inverse_radius;
            let start = whole.along.0 - corner;
            assert!((start - want).abs() < 0.01, "{place:?}: {start} for {want}");
            let spec = surface(&s, &look, &under_a_bar());
            let top = spec.margin.0 as f32;
            assert!((top - want).abs() <= 1.0, "{place:?}: {top} for {want}");
            on_own.push(laid(&s, &look).along.0 - corner);
        }
        assert!(
            on_own.iter().all(|&start| (0.0..1.0).contains(&start)),
            "{on_own:?}"
        );
    }

    // ── Pointer ──────────────────────────────────────────────────────────────

    /// Out at rest up to `most` per cent, on the sound as the reader has
    /// it, the output at 60 % and the input at 80 %, with the edge it hangs
    /// from.
    fn pressing(most: f32) -> (Showing, Look, Edge) {
        pulse::stand_in((0.6, false), (0.8, false));
        let c = settings(most, 6.0);
        let look = Look::new(&c);
        let s = out(&c, &audio((0.6, false), (0.8, false)), Form::Columns, None);
        let edge = surface_edge(size(&s, &look), &right());
        (s, look, edge)
    }

    fn volume_of(target: Target) -> f32 {
        pulse::level(target).unwrap().0
    }

    /// A quarter of the way up the output's bar, up to 150 %, is 37.5 %,
    /// and halfway up the input's, 75 %; and the bar pressed is held, for
    /// a drag.
    #[test]
    fn a_press_on_a_bar_sets_its_level_where_it_lands() {
        let (s, look, edge) = pressing(150.0);
        let output = on_meter(&s, &look, &edge, Kind::Output, 0.25);
        assert!(pressable(&s, &look, &edge, output));
        assert_eq!(press(&s, &look, &edge, output), Some(Kind::Output));
        assert!(near(volume_of(Target::Output), 0.375));
        assert!(near(volume_of(Target::Input), 0.8));
        let input = on_meter(&s, &look, &edge, Kind::Input, 0.5);
        assert_eq!(press(&s, &look, &edge, input), Some(Kind::Input));
        assert!(near(volume_of(Target::Input), 0.75));
    }

    /// Within half the room past either end: nothing below the bar, and the
    /// most above it, toward the icon. Further down, on the figure, a press
    /// sets nothing, and gets no hand.
    #[test]
    fn a_press_just_past_a_bar_s_ends_sets_0_or_the_most() {
        let (s, look, edge) = pressing(150.0);
        let past = GAP / 4.0 * look.em;
        let (x, top) = on_meter(&s, &look, &edge, Kind::Output, 1.0);
        let (_, bottom) = on_meter(&s, &look, &edge, Kind::Output, 0.0);
        let below = (x, bottom + past);
        assert_eq!(press(&s, &look, &edge, below), Some(Kind::Output));
        assert_eq!(volume_of(Target::Output), 0.0);
        press(&s, &look, &edge, (x, top - past));
        assert!(near(volume_of(Target::Output), 1.5));
        let c = laid(&s, &look);
        let figure = c.figure(c.tops[0].1);
        let figure = (figure.x, figure.y);
        assert!(!pressable(&s, &look, &edge, figure));
        assert_eq!(press(&s, &look, &edge, figure), None);
        assert!(near(volume_of(Target::Output), 1.5));
    }

    /// Across the column's whole depth, so that the thin bar is easy to
    /// hit: by the box's far side, and by the edge it hangs from.
    #[test]
    fn a_press_beside_the_thin_bar_in_its_column_counts() {
        let (s, look, edge) = pressing(100.0);
        let c = laid(&s, &look);
        let (along, _) = c.edge.local(on_meter(&s, &look, &edge, Kind::Output, 0.5));
        for across in [1.0, c.depth - 1.0] {
            pulse::stand_in((0.6, false), (0.8, false));
            let at = c.edge.at(along, across);
            let pressed = press(&s, &look, &edge, (at.x, at.y));
            assert_eq!(pressed, Some(Kind::Output), "{across}");
            assert!(near(volume_of(Target::Output), 0.5), "{across}");
        }
    }

    /// Muted and unmuted, its volume kept, and nothing held.
    #[test]
    fn the_icon_still_mutes() {
        let (s, look, edge) = pressing(100.0);
        let at = icon(&s, &look, &edge, Kind::Output);
        assert_eq!(press(&s, &look, &edge, at), None);
        assert_eq!(pulse::level(Target::Output), Some((0.6, true)));
        press(&s, &look, &edge, at);
        assert_eq!(pulse::level(Target::Output), Some((0.6, false)));
        assert_eq!(pulse::level(Target::Input), Some((0.8, false)));
    }

    /// Under the pointer that holds it, rather than eased behind it; and
    /// once let go, a change eases it again.
    #[test]
    fn a_held_meter_is_put_at_its_level_at_once() {
        let c = settings(100.0, 6.0);
        let still = [&speakers(0.5), &speakers(0.5)];
        let mut s = changing(&c, Form::Columns, None, still);
        s.held = Some(Kind::Output);
        assert!(s.follow(&speakers(0.3)));
        assert!(near(s.meter(Kind::Output).0, 0.3));
        assert!(!s.moving());
        s.held = None;
        assert!(s.follow(&speakers(0.6)));
        assert!(near(s.meter(Kind::Output).0, 0.3));
        assert!(s.moving());
    }

    // ── For the settings' previews ───────────────────────────────────────────

    /// Drawn into a box further into a larger scene, as a preview draws
    /// it, the line is the same pixels, moved with the box, along either
    /// edge and in every look.
    #[test]
    fn the_line_draws_along_the_box_it_is_given_as_on_its_own_surface() {
        let a = audio((1.2, false), (0.8, false));
        for l in LINES {
            for edge in [LineEdge::Bottom, LineEdge::Top] {
                let mut c = with_line(l, 150.0);
                c.sound.line_edge = edge;
                let look = Look::new(&c);
                let s = out(&c, &a, Form::Line, Some(Kind::Output));
                let own = line_on(&a, &s, &look, 600.0);
                let (w, h) = (own.w as f32, own.h as f32);
                let (dx, dy) = (40.0, 30.0);
                let mut scene = Scene::new();
                let area = [Point::new(dx, dy), Point::new(dx + w, dy + h)];
                draw_line(&mut scene, &Theme::builtin(), Some(&a), &s, &look, area);
                let moved = Picture::paint((w + 2.0 * dx, h + 2.0 * dy), 1.0, &scene.shapes);
                for y in 0..own.h {
                    for x in 0..own.w {
                        let (x, y) = (x as f32, y as f32);
                        let (here, there) = (pixel(&own, x, y), pixel(&moved, x + dx, y + dy));
                        assert_eq!(here, there, "{l:?} {edge:?} at ({x}, {y})");
                    }
                }
            }
        }
    }

    /// After a change of the output from one level to another, it comes
    /// out and rests out at the new level for as long as it is drawn: only
    /// the shell sends an indicator back.
    #[test]
    fn an_example_comes_out_and_rests_out_without_going_back() {
        let c = settings(100.0, 6.0);
        let look = Look::new(&c);
        let columns = with_pen(|pen| look.measure(pen.fonts, look.kinds(true, true).len()));
        let [from, to] = [0.4, 0.65].map(|output| example_levels(output, 0.8, 0.75));
        let now = Instant::now();
        let mut s = Showing::example(Form::Columns, columns, 1920.0, [&from, &to], now, &c);
        assert_eq!(s.changed, Some(Kind::Output));
        assert!(near(s.meter(Kind::Output).0, 0.4) && s.spring.value == 0.0);
        let stays = Duration::from_secs_f32(c.sound.indicator_duration);
        frames(&mut s, 60.0, 3.0 * stays.as_secs_f32());
        assert!(!s.going_back() && !s.moving());
        assert!((s.spring.value - 1.0).abs() < 1e-3, "{}", s.spring.value);
        assert!(near(s.meter(Kind::Output).0, 0.65));
        assert!(near(s.meter(Kind::Input).0, 0.8));
        assert!(near(s.meter(Kind::Brightness).0, 0.75));
    }
}
