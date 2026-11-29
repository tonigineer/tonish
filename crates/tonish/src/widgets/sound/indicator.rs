//! The sound's indicator. When the volume or the mute of the output or the
//! input in use changes, from the keys, the wheel or another app, both
//! levels come out of the monitor's right edge for a moment, the output's
//! above the input's, each an icon, an upright meter and its figure. Over a
//! fullscreen window, a thin line along the bottom edge shows the level
//! that changed instead, out of the way of a game or a video. The pointer
//! resting on the right edge brings the levels out too.
//!
//! The shell decides where and when it shows, and lists its surfaces; this
//! module tells a change apart, lays the indicator out and draws it.

use std::time::{Duration, Instant};

use engine::{Anchor, Layer, OutputId, Side, SurfaceSpec};
use renderer::{Point, Rgba, RoundedRect, Scene, Window};

use super::Sound;
use super::pulse::{self, Audio, Device, Target};
use crate::config::{Config, Motion, Paint, SoundLine};
use crate::fonts::{Family, Fonts};
use crate::hang::Edges;
use crate::liquid::Edge;
use crate::liquid::badge::Badge;
use crate::motion::{Spring, smoothstep};
use crate::theme::Theme;
use crate::units::volume;
use crate::widgets::hover::DROP_TEXT;
use crate::widgets::sheet::{SHADOW_ROUNDS, clip, draw_upright_meter};
use crate::widgets::{Align, Pen};

/// How long it stays out after the last change.
pub(crate) const SHOWN: Duration = Duration::from_millis(1500);
/// How long the pointer rests on the right edge before it comes out:
/// enough that a pointer flung past the edge on its way to another monitor
/// brings nothing.
pub(crate) const EDGE_REST: Duration = Duration::from_millis(150);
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
/// stands above the line, and how round the ends of a fill and a segment
/// are.
const STANDS: f32 = 4.0;
const ROUND: f32 = 1.5;
/// Glow's thickness; its halo's strength at rest and flaring, as shares of
/// a shadow's rounds' opacity; and how fast the level moves for the halo to
/// flare most of the way: its fill's end in tonish's pixels a second, which
/// a press of 5 % up to 150 % on a monitor 1422 wide moves at up to 300,
/// and its mute in shares a second, at up to 6.4.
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

/// The line's surface's depth in `line`'s look: for Glow's halo, which
/// reaches as far above it as a shadow's rounds; for the mark at 100 %
/// over the others; and for Sink's rise past its place as it overshoots
/// coming in, 2 px for a popout that bounces past by more than a quarter,
/// where the shipped one bounces by a twentieth. Each has a pixel to spare
/// at a scale.
fn line_depth(line: SoundLine) -> u32 {
    let (furthest, _) = SHADOW_ROUNDS[SHADOW_ROUNDS.len() - 1];
    let deep = match line {
        SoundLine::Glow => GLOW + furthest,
        SoundLine::Segments => SEGMENT.0 + STANDS,
        SoundLine::Sink => SINK.0 + STANDS + 2.0,
    };
    deep.ceil() as u32 + 1
}

// ── Changes ─────────────────────────────────────────────────────────────────

/// The output's and the input's volumes as last seen, which tell a change
/// of either apart from the rest of what the sound's reader reports, such
/// as an app that starts playing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Levels {
    output: Option<Level>,
    input: Option<Level>,
}

/// A device's volume, by the device's name.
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

    /// Whether there is a level to show.
    pub(crate) fn any(&self) -> bool {
        self.output.is_some() || self.input.is_some()
    }
}

/// Which of the output and the input changed from `before` to `now`, the
/// output where both did: its volume or its mute, on the same device. A
/// first reading changes nothing, and neither does a device coming, going
/// or taking another's place, as headphones plugged in do, which is no
/// change of a level that the user made.
pub(crate) fn changed(before: &Levels, now: &Levels) -> Option<Target> {
    let moved = |a: &Option<Level>, b: &Option<Level>| match (a, b) {
        (Some(a), Some(b)) => {
            a.device == b.device && (a.muted != b.muted || (a.volume - b.volume).abs() >= MOVED)
        }
        _ => false,
    };
    if moved(&before.output, &now.output) {
        Some(Target::Output)
    } else if moved(&before.input, &now.input) {
        Some(Target::Input)
    } else {
        None
    }
}

// ── Showing ─────────────────────────────────────────────────────────────────

/// What the indicator shows, as it comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// Both levels, out of the monitor's right edge.
    Columns,
    /// The level that changed, along the bottom edge, over a fullscreen
    /// window.
    Line,
}

/// The indicator, from the moment it comes out until it has gone back in.
#[derive(Clone, Debug)]
pub(crate) struct Showing {
    pub(crate) output: OutputId,
    pub(crate) form: Form,
    /// The level the last change was of, at full strength beside the
    /// other's faint one until the pointer comes; none where the edge
    /// brought it out.
    pub(crate) changed: Option<Target>,
    /// The levels' box, across and along the edge, as measured when it came
    /// out, which its surface keeps while it shows.
    columns: (f32, f32),
    /// Until when it stays out at least.
    pub(crate) until: Instant,
    /// Where the pointer is on it, which keeps it out.
    pub(crate) pointer: Option<(f32, f32)>,
    /// The level whose bar the pointer holds, which follows the pointer
    /// until the button goes up, and keeps it out.
    pub(crate) held: Option<Target>,
    /// How far it is out, from 0 to 1, and past 1 as it overshoots.
    spring: Spring,
    /// The output's level and the input's, as their meters show them.
    meters: [Meter; 2],
    /// How long a meter is, in tonish's pixels, which its springs count in.
    length: f32,
    /// The most a volume goes to, 1 at full, which the meters run to.
    most: f32,
    /// How its line looks, which it keeps while it shows, as its surface
    /// keeps the depth the look needs.
    line: SoundLine,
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
    /// Coming out on monitor `output` in `form`, its levels' box as
    /// [`Look::measure`] has it, on a monitor `width` wide in tonish's
    /// pixels, as `config` has the panels come out, for [`SHOWN`] from
    /// `now`. Its meters start at the levels `before` the change and ease
    /// to the levels `now`: started at the levels now, a single press, the
    /// most common change, would show the line already at its end.
    pub(crate) fn new(
        output: OutputId,
        form: Form,
        changed: Option<Target>,
        columns: (f32, f32),
        width: f32,
        [before, levels]: [&Levels; 2],
        now: Instant,
        config: &Config,
    ) -> Self {
        let look = Look::new(config);
        let length = match form {
            Form::Line => width,
            Form::Columns => METER.0 * look.em,
        };
        let level = level_motion(config);
        let meter = |from: &Option<Level>, to: &Option<Level>| {
            let mut m = Meter::at(from.as_ref().or(to.as_ref()), look.most, length);
            if let Some(to) = to {
                m.aim(to, look.most, length, level, false);
            }
            m
        };
        let mut showing = Self {
            output,
            form,
            changed,
            columns,
            until: now + SHOWN,
            pointer: None,
            held: None,
            spring: Spring::new(0.0),
            meters: [
                meter(&before.output, &levels.output),
                meter(&before.input, &levels.input),
            ],
            length,
            most: look.most,
            line: config.sound.line,
            drawn: None,
            popout: config.animation.popout,
            fold: config.animation.fold,
            level,
        };
        showing.out();
        showing
    }

    /// Aims the meters at `levels`, as the sound was read again while it
    /// shows. Returns whether one moved, for a frame.
    pub(crate) fn follow(&mut self, levels: &Levels) -> bool {
        let (most, length, m) = (self.most, self.length, self.level);
        let mut aimed = false;
        let levels = [
            (Target::Output, &levels.output),
            (Target::Input, &levels.input),
        ];
        for (meter, (target, level)) in self.meters.iter_mut().zip(levels) {
            if let Some(level) = level {
                aimed |= meter.aim(level, most, length, m, self.held == Some(target));
            }
        }
        aimed
    }

    /// Takes the settings as `config` has them after a change while it
    /// shows, but for its look and its box, which its surface keeps. Its
    /// meters aim again at `levels`, the last reading, so that a new `most`
    /// eases them to their new share, as every change of what they show
    /// does.
    pub(crate) fn retune(&mut self, levels: &Levels, config: &Config) {
        self.most = Look::new(config).most;
        self.level = level_motion(config);
        self.popout = config.animation.popout;
        self.fold = config.animation.fold;
        self.follow(levels);
    }

    /// `target`'s level as its meter shows it now: its share of the meter,
    /// and how far it has gone faint for a mute, each from 0 to 1.
    pub(crate) fn meter(&self, target: Target) -> (f32, f32) {
        let m = self.meter_of(target);
        let share = (m.along.value / self.length).clamp(0.0, 1.0);
        (share, m.muted.value.clamp(0.0, 1.0))
    }

    /// The volume `target`'s meter shows while it moves to a change of the
    /// volume, a share of full, or none once it has come to rest.
    fn counting(&self, target: Target) -> Option<f32> {
        let v = self.meter_of(target).volume;
        (!v.settled()).then_some(v.value)
    }

    /// How fast `target`'s level moves: its fill's end, in tonish's pixels
    /// a second, and its mute, in shares a second.
    fn speed(&self, target: Target) -> (f32, f32) {
        let m = self.meter_of(target);
        (m.along.velocity, m.muted.velocity)
    }

    fn meter_of(&self, target: Target) -> &Meter {
        &self.meters[usize::from(target != Target::Output)]
    }

    /// Out again, or still, after another change, of `changed`, for
    /// [`SHOWN`] from `now`.
    pub(crate) fn again(&mut self, changed: Option<Target>, now: Instant) {
        if self.pointer.is_none() {
            self.changed = changed;
        }
        self.until = self.until.max(now + SHOWN);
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

/// How a level's meter moves to a change, as `config` has it. Critically
/// damped, as a card resizes, at any stiffness: an overshoot would show a
/// level the user never set, and at 100 % flash the warning's colour.
fn level_motion(config: &Config) -> Motion {
    Motion {
        stiffness: config.sound.level_stiffness,
        damping: 1.0,
    }
}

// ── Layout ──────────────────────────────────────────────────────────────────

/// What the indicator's shape and size come from, as a monitor's settings
/// have them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    /// The bar's text size, which the indicator is laid out in.
    em: f32,
    /// Its far corners and the concave ones it hangs from the edge with, as
    /// the hovers' badges have them, and its line, the frame's and the
    /// bar's, before they are cut to its depth.
    edges: Edges,
    /// The most a volume goes to, 1 at full, which the meters run to.
    most: f32,
    /// A notch of the wheel over a level, a share of full.
    step: f32,
    /// The frame's colour, where a frame runs along the edge, which the
    /// indicator is one with.
    frame: Option<Rgba>,
    /// The room round the levels, and on either side of the rule between
    /// them, in tonish's pixels.
    padding: f32,
    /// A level's colour past 100 %.
    amplified: Paint,
}

impl Look {
    pub(crate) fn new(c: &Config) -> Self {
        Self {
            em: c.font.size,
            edges: Edges {
                radii: [c.hover.radius; 4],
                inverse_radius: c.hover.inverse_radius,
                border: c.border,
            },
            most: c.sound.most / 100.0,
            step: c.sound.step / 100.0,
            frame: (c.frame.width > 0.0).then_some(c.frame.color),
            padding: c.sound.indicator_padding,
            amplified: c.sound.amplified_color,
        }
    }

    /// A level's colour past 100 % in `t`, where the server amplifies what
    /// plays, which may distort.
    fn amplified(&self, t: &Theme) -> Rgba {
        self.amplified.resolve(t, t.alert)
    }

    /// The levels' box, across and along the edge, with `fonts` set to the
    /// bar's font. It is as deep as the widest of what it may hold across,
    /// whatever the levels are, so that it keeps its size as they change,
    /// with the padding on either side.
    pub(crate) fn measure(&self, fonts: &mut Fonts) -> (f32, f32) {
        let em = self.em;
        let most = volume(self.most);
        let figure = ["muted", "none", most.as_str()]
            .map(|text| fonts.measure(Family::Sans, text, FIGURE.0 * em))
            .into_iter()
            .fold(0.0, f32::max);
        let holds = (ICON * em).max((METER.1 + 2.0 * MARK.0) * em).max(figure);
        let p = self.padding;
        (holds + 2.0 * p, 2.0 * COLUMN * em + 4.0 * p)
    }

    /// The box's corners, cut to its `depth`.
    fn fitted(&self, depth: f32) -> Edges {
        self.edges.fit(depth, Side::Left)
    }

    /// How long a box `columns` large is along its edge with the concave
    /// corners it hangs by.
    fn hung(&self, (depth, length): (f32, f32)) -> f32 {
        length + 2.0 * self.fitted(depth).inverse_radius
    }

    /// As it hangs from a card rather than from the monitor's edge: one
    /// with the card in the card's colour, whatever the frame's, and with
    /// the card's line, which is the frame's.
    pub(crate) fn on_card(self) -> Self {
        Self {
            frame: None,
            ..self
        }
    }
}

/// How long the levels' box is along its edge, with the concave corners it
/// hangs by, as `config` has it, with `fonts` set to the bar's font: the
/// least room a card's straight side gives it, to hang from there.
pub(crate) fn hung_length(config: &Config, fonts: &mut Fonts) -> f32 {
    let look = Look::new(config);
    look.hung(look.measure(fonts))
}

/// The indicator's surface as `showing` has it, on a monitor whose right
/// edge, the frame's inside one or the monitor's own, is `right`, centred
/// along its straight part.
pub(crate) fn surface(showing: &Showing, look: &Look, right: &Edge) -> SurfaceSpec {
    match showing.form {
        Form::Columns => {
            let (depth, _) = showing.columns;
            let inset = right.screen.0 - right.edge;
            let (w, h) = (inset + depth + 1.0, look.hung(showing.columns));
            let middle = (right.straight.0 + right.straight.1) / 2.0;
            SurfaceSpec {
                name: "indicator",
                layer: Layer::Overlay,
                anchor: Anchor::TOP | Anchor::RIGHT,
                size: (w.ceil() as u32, h.ceil() as u32),
                exclusive: -1,
                margin: ((middle - h / 2.0).max(0.0).round() as i32, 0, 0, 0),
                input: true,
                gpu: true,
            }
        }
        // Taking no pointer, so that a game's or a video's clicks at the
        // bottom of the monitor still reach it while it shows.
        Form::Line => SurfaceSpec {
            name: "indicator",
            layer: Layer::Overlay,
            anchor: Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            size: (0, line_depth(showing.line)),
            exclusive: -1,
            margin: (0, 0, 0, 0),
            input: false,
            gpu: true,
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
        input: true,
        gpu: false,
    }
}

/// The levels laid out out of an edge, in the coordinates they are drawn
/// in, centred along its straight part.
struct Columns {
    edge: Edge,
    depth: f32,
    /// The box's ends along the edge.
    along: (f32, f32),
    edges: Edges,
    /// Each level's column, by where it starts along the edge: the
    /// output's, then the input's.
    tops: [(Target, f32); 2],
    /// The rule between them, along.
    rule: f32,
    padding: f32,
    em: f32,
}

impl Columns {
    /// In a box `columns` large, across and along `edge`.
    fn new(look: &Look, columns: (f32, f32), edge: &Edge) -> Self {
        let (depth, length) = columns;
        let (em, padding) = (look.em, look.padding);
        let start = (edge.straight.0 + edge.straight.1 - length) / 2.0;
        let column = COLUMN * em;
        let first = start + padding;
        let second = first + column + 2.0 * padding;
        Self {
            edge: *edge,
            depth,
            along: (start, start + length),
            edges: look.fitted(depth),
            tops: [(Target::Output, first), (Target::Input, second)],
            rule: first + column + padding,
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
        let (target, top) = if along < self.rule {
            self.tops[0]
        } else {
            self.tops[1]
        };
        let c = self.icon(top);
        let reach = (ICON / 2.0 + GAP / 2.0) * self.em;
        if (at.0 - c.x).abs() <= reach && (at.1 - c.y).abs() <= reach {
            return Some(Hit::Icon(target));
        }
        // The column's whole depth across, rather than the thin meter
        // alone, which is hard to hit; and along, half the room past either
        // end, to the icon's reach and toward the figure.
        let [p0, p1] = self.meter(top);
        let past = GAP / 2.0 * self.em;
        if at.1 >= p0.y - past && at.1 <= p1.y + past {
            return Some(Hit::Meter(target, self.share(top, at) * most));
        }
        Some(Hit::Column(target))
    }

    /// How far `at` is up the meter of the column that starts at `top`,
    /// from 0 at its bottom to 1 at its top, as [`draw_upright_meter`]
    /// fills it.
    fn share(&self, top: f32, at: (f32, f32)) -> f32 {
        let [p0, p1] = self.meter(top);
        ((p1.y - at.1) / (p1.y - p0.y)).clamp(0.0, 1.0)
    }

    /// Where the column of `target`'s level starts along the edge.
    fn top(&self, target: Target) -> f32 {
        self.tops[usize::from(target != Target::Output)].1
    }
}

/// What a point on the levels is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    /// A level's icon, which mutes it.
    Icon(Target),
    /// A level's meter, at a share of full, where a press sets the level.
    Meter(Target, f32),
    /// The rest of a level's column, which only the wheel turns.
    Column(Target),
}

impl Hit {
    fn target(self) -> Target {
        match self {
            Hit::Icon(t) | Hit::Meter(t, _) | Hit::Column(t) => t,
        }
    }
}

// ── Pointer ─────────────────────────────────────────────────────────────────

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
    let Some(hit) = Columns::new(look, showing.columns, edge).hit(at, look.most) else {
        return false;
    };
    pulse::step(hit.target(), -steps.signum() * look.step, look.most);
    true
}

/// A click at `at`: on a level's icon, it mutes the level, or unmutes it,
/// and on its meter, it sets the level there. Returns the level whose
/// meter it landed on, which the pointer holds until the button goes up.
pub(crate) fn press(showing: &Showing, look: &Look, edge: &Edge, at: (f32, f32)) -> Option<Target> {
    match Columns::new(look, showing.columns, edge).hit(at, look.most)? {
        Hit::Icon(t) => pulse::toggle_mute(t),
        Hit::Meter(t, share) => {
            pulse::set_volume(t, share);
            return Some(t);
        }
        Hit::Column(_) => {}
    }
    None
}

/// The pointer at `at` while it holds `target`'s meter: the level follows
/// it along the meter, wherever it is across.
pub(crate) fn drag(showing: &Showing, look: &Look, edge: &Edge, target: Target, at: (f32, f32)) {
    let c = Columns::new(look, showing.columns, edge);
    pulse::set_volume(target, c.share(c.top(target), at) * look.most);
}

/// Whether a click at `at` does something.
pub(crate) fn pressable(showing: &Showing, look: &Look, edge: &Edge, at: (f32, f32)) -> bool {
    matches!(
        Columns::new(look, showing.columns, edge).hit(at, look.most),
        Some(Hit::Icon(_) | Hit::Meter(..))
    )
}

/// The levels' box as far as it has come out of `edge`: what takes the
/// pointer beside the power menu, where no surface of its own bounds it,
/// and as it folds, where its surface keeps its size.
pub(crate) fn bounds(showing: &Showing, look: &Look, edge: &Edge) -> [Point; 2] {
    let c = Columns::new(look, showing.columns, edge);
    let deep = c.depth * showing.spring.value.clamp(0.0, 1.0);
    c.edge.rect((c.along.0, 0.0), (c.along.1, deep))
}

/// Whether `at` is on the levels' box as far as it has come out of `edge`.
pub(crate) fn within(showing: &Showing, look: &Look, edge: &Edge, at: (f32, f32)) -> bool {
    let [p0, p1] = bounds(showing, look, edge);
    (p0.x..p1.x).contains(&at.0) && (p0.y..p1.y).contains(&at.1)
}

/// The middle of `target`'s icon on the indicator as `showing` has it,
/// hanging from `edge`, for the shell's tests.
#[cfg(test)]
pub(crate) fn icon(showing: &Showing, look: &Look, edge: &Edge, target: Target) -> (f32, f32) {
    let c = Columns::new(look, showing.columns, edge);
    let at = c.icon(c.top(target));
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
    target: Target,
    share: f32,
) -> (f32, f32) {
    let c = Columns::new(look, showing.columns, edge);
    let [p0, p1] = c.meter(c.top(target));
    ((p0.x + p1.x) / 2.0, p1.y - (p1.y - p0.y) * share)
}

// ── Drawing ─────────────────────────────────────────────────────────────────

/// The indicator as `showing` has it now: the levels hanging from `edge`,
/// or the line along the bottom of a surface `size` large. Nothing while
/// the sound is not to be read.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    edge: &Edge,
) {
    let Some(Ok(a)) = pulse::audio() else {
        return;
    };
    match showing.form {
        Form::Columns => draw_columns(scene, pen, &a, showing, look, edge),
        Form::Line => draw_line(scene, pen.theme, &a, showing, look, size),
    }
}

/// Both levels on a box melted into the edge, which reaches out of it by
/// as far as it has come, as a hover's drop does, with what it holds laid
/// out at its full size and cut to where the box shows.
fn draw_columns(
    scene: &mut Scene,
    pen: &mut Pen,
    a: &Audio,
    showing: &Showing,
    look: &Look,
    edge: &Edge,
) {
    let t = pen.theme.clone();
    let c = Columns::new(look, showing.columns, edge);
    let grow = showing.spring.value;
    let deep = c.depth * grow.max(0.0);
    let (radius, line) = (c.edges.radii[0], c.edges.border);
    let fill = look.frame.map_or(t.surface, |f| t.or_surface(f));
    let badge = Badge {
        along: c.along,
        // Deep enough into the edge that its corners there hide in it, and
        // that the fill a line's width in still covers the frame's line
        // where they join, as a hover's drop reaches into the bar.
        across: (-(radius.max(line) + line + 1.0), deep),
        radius,
        blend: c.edges.inverse_radius.min(deep),
    };
    // The line reaches in only as deep as the frame's or the card's, which
    // it joins at the concave corners, as a hover's joins the bar's: without
    // one of its own, theirs stopped where the indicator met them.
    if line > 0.0 {
        scene.push(badge.liquid(&c.edge, 0.0, -line, t.outline));
    }
    scene.push(badge.liquid(&c.edge, line, -c.edge.overlap, fill));
    let fade = smoothstep(DROP_TEXT.0, DROP_TEXT.1, grow);
    if fade <= 0.0 {
        return;
    }
    let shows = c.edge.rect((c.along.0, 0.0), (c.along.1, deep));
    let before = scene.set_window(Some(Window::new(shows)));
    for (target, top) in c.tops {
        let faint = showing.changed.is_some_and(|changed| changed != target);
        let strength = fade * if faint { FAINT } else { 1.0 };
        draw_column(scene, pen, a, showing, &c, look, target, top, strength);
    }
    let [p0, p1] = (c.edge).rect(
        (c.rule - 0.5, c.padding),
        (c.rule + 0.5, c.depth - c.padding),
    );
    scene.push(RoundedRect {
        p0,
        p1,
        radii: [0.0; 4],
        color: t.on_surface.alpha(0.12 * fade),
    });
    scene.set_window(before);
}

/// The column of `target`'s level, which starts at `top` along the edge,
/// at `strength`. Its meter and its figure show the level as `showing`
/// eases it, and its icon the level as it is.
fn draw_column(
    scene: &mut Scene,
    pen: &mut Pen,
    a: &Audio,
    showing: &Showing,
    c: &Columns,
    look: &Look,
    target: Target,
    top: f32,
    strength: f32,
) {
    let t = pen.theme.clone();
    let output = target == Target::Output;
    let d = a.device(output);
    let tone = if output { t.primary } else { t.secondary };
    let icon = Sound::symbol(d, output);
    pen.icon(scene, icon, c.icon(top), ICON * c.em, tone.faded(strength));
    let size = FIGURE.0 * c.em;
    let ink = t.on_surface.faded(strength);
    let middle = c.figure(top);
    let at = Point::new(middle.x, middle.y - pen.capitals(0.0, size));
    let Some(d) = d else {
        draw_upright_meter(scene, c.meter(top), None, track(&t, strength), tone);
        pen.write(scene, "none", at, Align::Middle, size, ink.faded(0.6));
        return;
    };
    let (share, muted) = showing.meter(target);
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
    let text = figure(showing, target, d);
    pen.write(scene, &text, at, Align::Middle, size, ink);
}

/// The figure under `target`'s meter, whose level is device `d`'s. It
/// counts along with the meter, since a figure that jumped to the new
/// volume while the meter eases would show two levels at once. Once the
/// meter rests, it is the volume as the server has it rather than as the
/// meter does: a move smaller than [`MOVED`] leaves the meter where it
/// was, and may still change the figure. A mute says so at once, rather
/// than counting to a volume that isn't heard.
fn figure(showing: &Showing, target: Target, d: &Device) -> String {
    match showing.counting(target) {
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

/// The level that changed, as a line along the whole bottom of a surface
/// `size` large, in the look it came out with, faded in as far as it has
/// come. Its colour alone tells which level it is, so that nothing over the
/// window but the line moves. It runs under the monitor's corners, which
/// the shell lays over its ends.
fn draw_line(
    scene: &mut Scene,
    t: &Theme,
    a: &Audio,
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
) {
    let Some(target) = showing.changed else {
        return;
    };
    let output = target == Target::Output;
    if a.device(output).is_none() {
        return;
    }
    let rise = showing.spring.value;
    if rise <= 0.0 {
        return;
    }
    let (share, muted) = showing.meter(target);
    let tone = if output { t.primary } else { t.secondary };
    let faint = muted_fill(t, 1.0);
    let line = Line {
        size,
        share,
        most: look.most,
        fill: tone.mix(faint, muted),
        warn: look.amplified(t).mix(faint, muted),
        track: t.surface.alpha(0.6),
    };
    match showing.line {
        SoundLine::Glow => line.glow(scene, rise.min(1.0), showing.speed(target)),
        SoundLine::Segments => line.segments(scene, rise, look.step),
        SoundLine::Sink => line.sink(scene, rise, muted),
    }
}

/// What each look of the line draws from: the level, as a share of the
/// line, and its colours, each crossed over to the faint one as far as the
/// level is muted.
struct Line {
    size: (f32, f32),
    share: f32,
    /// The most a volume goes to, 1 at full.
    most: f32,
    fill: Rgba,
    /// Past 100 %.
    warn: Rgba,
    track: Rgba,
}

impl Line {
    /// 100 %'s share of the line.
    fn full(&self) -> f32 {
        1.0 / self.most
    }

    fn track(&self, scene: &mut Scene, [y0, y1]: [f32; 2], strength: f32) {
        scene.push(bar(
            (0.0, y0),
            (self.size.0, y1),
            [0.0; 4],
            self.track.faded(strength),
        ));
    }

    /// The fill up to the level, its end rounded `round`.
    fn fill(&self, scene: &mut Scene, [y0, y1]: [f32; 2], round: f32, strength: f32) {
        let (x, full) = (self.size.0 * self.share, self.size.0 * self.full());
        let end = [0.0, round, round, 0.0];
        if self.share > self.full() {
            let fill = self.fill.faded(strength);
            scene.push(bar((0.0, y0), (full, y1), [0.0; 4], fill));
            scene.push(bar((full, y0), (x, y1), end, self.warn.faded(strength)));
        } else {
            scene.push(bar((0.0, y0), (x, y1), end, self.fill.faded(strength)));
        }
    }

    /// The mark at 100 %, from `y1` up to [`STANDS`] above `y0`, where the
    /// level may go past it.
    fn mark(&self, scene: &mut Scene, [y0, y1]: [f32; 2], strength: f32) {
        if self.most > 1.0 {
            let x = self.size.0 * self.full();
            scene.push(bar(
                (x - 1.0, y0 - STANDS),
                (x + 1.0, y1),
                [0.0; 4],
                mark_color(strength),
            ));
        }
    }

    /// A thin line under a halo of the fill's colours, as strong as the
    /// level is fast, `speed` as [`Showing::speed`] has it. Nothing blurs
    /// here, so the halo is rounds grown out of the fill, fainter the further
    /// out, as a shadow's are. Its strength is the springs' speed rather
    /// than a motion of its own, so that it keeps no state, and at rest it is
    /// a faint glow that asks for no frames.
    fn glow(&self, scene: &mut Scene, shown: f32, (along, muted): (f32, f32)) {
        let ys @ [y0, y1] = [self.size.1 - GLOW, self.size.1];
        self.track(scene, ys, shown);
        if self.share > 0.0 {
            let flare =
                (1.0 - (-along.abs() / FLARE.0).exp()).max((muted.abs() / FLARE.1).min(1.0));
            let strength = (HALO.0 + (HALO.1 - HALO.0) * flare) * shown;
            let x = self.size.0 * self.share;
            let halo = |scene: &mut Scene, color: Rgba| {
                for (grow, a) in SHADOW_ROUNDS {
                    scene.push(bar(
                        (-grow, y0 - grow),
                        (x + grow, y1 + grow),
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
                let ((w, h), mark) = (self.size, self.size.0 * self.full());
                for (rect, color) in [
                    ([Point::new(0.0, 0.0), Point::new(mark, h)], self.fill),
                    ([Point::new(mark, 0.0), Point::new(w, h)], self.warn),
                ] {
                    let before = clip(scene, rect, [0.0; 4]);
                    halo(scene, color);
                    scene.set_window(before);
                }
            } else {
                halo(scene, self.fill);
            }
        }
        self.fill(scene, ys, ROUND, shown);
        self.mark(scene, ys, shown);
    }

    /// A segment for each wheel's `step`, the one the level is in filled
    /// partly, lit one after another from the left as it comes in, and gone
    /// from the right as it goes, `rise` as far as it has come.
    fn segments(&self, scene: &mut Scene, rise: f32, step: f32) {
        let (thick, gap, least) = SEGMENT;
        let (y0, y1) = (self.size.1 - thick, self.size.1);
        // Steps of 1 % up to 150 % on a narrow monitor would make segments
        // too narrow to tell apart, which then read as a texture: fewer of
        // them, each more than a step, keep them steps.
        let fit = ((self.size.0 + gap) / (least + gap)).floor().max(1.0);
        let n = (self.most / step).round().clamp(1.0, fit);
        let w = (self.size.0 - gap * (n - 1.0)) / n;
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
            scene.push(bar(
                (x0, y0),
                (x0 + w, y1),
                [ROUND; 4],
                self.track.faded(lit),
            ));
            let filled = (level - i).clamp(0.0, 1.0);
            if filled > 0.0 {
                let color = if i >= full { self.warn } else { self.fill };
                scene.push(bar(
                    (x0, y0),
                    (x0 + w * filled, y1),
                    [ROUND; 4],
                    color.faded(lit),
                ));
            }
        }
        if self.most > 1.0 {
            let x = full * (w + gap) - gap / 2.0;
            let strength = rise.clamp(0.0, 1.0);
            scene.push(bar(
                (x - 1.0, y0 - STANDS),
                (x + 1.0, y0 - 1.0),
                [0.0; 4],
                mark_color(strength),
            ));
        }
    }

    /// A thick line that slides up out of the bottom edge, `rise` as far as
    /// it has come, and sinks to half its height as far as it is `muted`,
    /// so that a mute shows by its shape as well as its colour. It fades in
    /// over the first two thirds of its rise, so that it never shows as a
    /// hard edge sliding in.
    fn sink(&self, scene: &mut Scene, rise: f32, muted: f32) {
        let below = (1.0 - rise) * SINK.1;
        let y1 = self.size.1 + below;
        let ys = [y1 - SINK.0 * (1.0 - muted / 2.0), y1];
        let strength = (1.5 * rise).clamp(0.0, 1.0);
        self.track(scene, ys, strength);
        self.fill(scene, ys, 0.0, strength);
        self.mark(scene, ys, strength);
    }
}

/// The mark at 100 %'s colour, at `strength`.
fn mark_color(strength: f32) -> Rgba {
    Rgba::from_rgb(255, 255, 255, 0.7 * strength)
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
    use crate::testing::with_pen;

    // ── Changes ─────────────────────────────────────────────────────────────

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
        }
    }

    const MIC: (&str, f32, bool) = ("microphone", 0.8, false);

    #[test]
    fn a_change_of_the_output_s_volume_shows_the_output() {
        let before = levels(("speakers", 0.5, false), MIC);
        let now = levels(("speakers", 0.55, false), MIC);
        assert_eq!(changed(&before, &now), Some(Target::Output));
        // The output too where the input changed with it.
        let both = levels(("speakers", 0.55, false), ("microphone", 0.9, false));
        assert_eq!(changed(&before, &both), Some(Target::Output));
        // The server's own word for what tonish set, a hair off it.
        let echo = levels(("speakers", 0.502, false), MIC);
        assert_eq!(changed(&before, &echo), None);
    }

    #[test]
    fn a_change_of_the_input_s_mute_shows_the_input() {
        let before = levels(("speakers", 0.5, false), MIC);
        let now = levels(("speakers", 0.5, false), ("microphone", 0.8, true));
        assert_eq!(changed(&before, &now), Some(Target::Input));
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

    // ── Drawing ─────────────────────────────────────────────────────────────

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
        changed: Option<Target>,
        [before, now]: [&Levels; 2],
    ) -> Showing {
        let look = Look::new(c);
        let columns = with_pen(|pen| look.measure(pen.fonts));
        let levels = [before, now];
        let mut s = Showing::new(
            OutputId(1),
            form,
            changed,
            columns,
            1920.0,
            levels,
            Instant::now(),
            c,
        );
        s.spring = Spring::new(1.0);
        s
    }

    /// As [`changing`], at rest at `a`'s levels.
    fn out(c: &Config, a: &Audio, form: Form, changed: Option<Target>) -> Showing {
        let levels = Levels::of(a);
        changing(c, form, changed, [&levels, &levels])
    }

    /// Its frames at `hz` for `seconds`, on from its last, with what its
    /// output's meter shows after each, as [`Showing::meter`] has it.
    fn frames(s: &mut Showing, hz: f32, seconds: f32) -> Vec<(f32, f32)> {
        let start = s.drawn.unwrap_or_else(Instant::now);
        (1..=(seconds * hz) as u32)
            .map(|i| {
                s.step(start + Duration::from_secs_f32(i as f32 / hz));
                s.meter(Target::Output)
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
            with_pen(|pen| drawn(|| draw_columns(&mut scene, pen, a, s, look, &edge)));
        (Picture::paint(size, 1.0, &scene.shapes), icons, scene)
    }

    /// What the CPU draws of the line at a scale of 1.
    fn line(a: &Audio, s: &Showing, look: &Look) -> Picture {
        let size = size(s, look);
        let mut scene = Scene::new();
        draw_line(&mut scene, &Theme::builtin(), a, s, look, size);
        Picture::paint(size, 1.0, &scene.shapes)
    }

    /// The levels' layout on the surface `s` and `look` give.
    fn laid(s: &Showing, look: &Look) -> Columns {
        Columns::new(look, s.columns, &surface_edge(size(s, look), &right()))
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
        let s = out(&c, &a, Form::Columns, Some(Target::Output));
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

    /// [`settings`] with the line round the bar, the frame and the panels
    /// `border` wide.
    fn bordered(border: f32) -> Config {
        let mut c = settings(100.0, 6.0);
        c.border = border;
        c
    }

    /// How many shapes in `scene` are melted into an edge.
    fn melted(scene: &Scene) -> usize {
        (scene.shapes.iter())
            .filter(|s| s.sdf().is_some_and(|d| d.melt.is_some()))
            .count()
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
            assert_eq!(melted(&scene), shapes, "{border}");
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
    /// on it wherever it falls: across the box's far side and down both
    /// its sides, round the fill, which shows inside it.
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
        assert!(shows(at(&p, &c, c.rule, c.depth - 1.0), t.outline));
        assert!(shows(at(&p, &c, c.rule, c.depth - 3.0), t.surface));
        for (on, inside) in [(start + 1.0, start + 3.0), (end - 1.0, end - 3.0)] {
            assert!(shows(at(&p, &c, on, middle), t.outline), "{on}");
            assert!(shows(at(&p, &c, inside, middle), t.surface), "{inside}");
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
        assert_eq!(melted(&scene), 1, "the fill alone");
        let c = laid(&s, &look);
        let ((start, end), middle) = (c.along, c.depth / 2.0);
        assert!(shows(at(&p, &c, c.rule, c.depth - 1.0), t.surface));
        for along in [start + 1.0, end - 1.0] {
            assert!(shows(at(&p, &c, along, middle), t.surface), "{along}");
        }
    }

    // ── Moving to a change ──────────────────────────────────────────────────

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
        let mut s = changing(&c, Form::Line, Some(Target::Output), levels);
        assert!(near(s.meter(Target::Output).0, 0.4));
        // 0.6 of up to 1.5, 768 px along.
        let p = line(&now, &s, &look);
        let y = on_line(&p, s.line);
        assert!(shows(pixel(&p, 760.0, y), t.primary));
        assert!(!shows(pixel(&p, 780.0, y), t.primary));
        frames(&mut s, 60.0, 1.5);
        assert!(near(s.meter(Target::Output).0, 0.5));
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
            Some(Target::Output),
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
        let mut s = changing(&c, Form::Line, Some(Target::Output), levels);
        let mut shares = frames(&mut s, 60.0, 0.1);
        let (speed, _) = s.speed(Target::Output);
        assert!(speed > 0.0);
        assert!(s.follow(&speakers(0.6)));
        assert_eq!(s.speed(Target::Output).0, speed);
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
            Some(Target::Output),
            [&before, &Levels::of(&now)],
        );
        let at = |s: &Showing| {
            let p = line(&now, s, &look);
            pixel(&p, 500.0, on_line(&p, s.line))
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
            Some(Target::Output),
            [&speakers(0.5), &speakers(0.5)],
        );
        let until = s.until;
        let headphones = levels(("headphones", 0.3, false), MIC);
        assert_eq!(changed(&speakers(0.5), &headphones), None);
        assert!(s.follow(&headphones));
        frames(&mut s, 60.0, 1.5);
        assert!(near(s.meter(Target::Output).0, 0.3));
        assert_eq!(s.until, until);
    }

    /// tonish shows what it sets before the server answers, and the
    /// server's answer, a hair off it, moves nothing again.
    #[test]
    fn the_server_s_echo_of_a_level_moves_nothing() {
        let c = settings(100.0, 6.0);
        let levels = [&speakers(0.5), &speakers(0.55)];
        let mut s = changing(&c, Form::Line, Some(Target::Output), levels);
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
            Some(Target::Output),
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
        figure(s, Target::Output, a.device(true).unwrap())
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
            Some(Target::Output),
            [&before, &Levels::of(&now)],
        );
        assert_eq!(output_figure(&s, &now), "50%");
        frames(&mut s, 60.0, 0.1);
        let figure = output_figure(&s, &now);
        let counted: f32 = figure.trim_end_matches('%').parse().unwrap();
        assert!(counted > 50.0 && counted < 70.0, "{figure}");
        let shown = s.meter(Target::Output).0 * 150.0;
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
            Some(Target::Output),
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
            let mut s = changing(&c, Form::Line, Some(Target::Output), levels);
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

    // ── A change of the settings ────────────────────────────────────────────

    /// At 60 % up to 100 %, then up to 150 %: at first where it was, then
    /// down to 40 % of the meter, never back, while the volume and its
    /// figure stay where they were.
    #[test]
    fn a_new_most_eases_the_meters_to_their_new_share() {
        let a = audio((0.6, false), (0.8, false));
        let mut s = out(&settings(100.0, 6.0), &a, Form::Columns, None);
        s.retune(&Levels::of(&a), &settings(150.0, 6.0));
        assert!(near(s.meter(Target::Output).0, 0.6));
        assert!(s.moving());
        let mut figures = Vec::new();
        let mut shares = Vec::new();
        for _ in 0..90 {
            shares.extend(frames(&mut s, 60.0, 1.0 / 60.0));
            figures.push(output_figure(&s, &a));
        }
        assert!(shares.windows(2).all(|w| w[0].0 >= w[1].0), "{shares:?}");
        assert!(near(shares.last().unwrap().0, 0.4), "{shares:?}");
        assert!(near(s.meter(Target::Input).0, 0.8 / 1.5));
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
        let line = |c: &Config| changing(c, Form::Line, Some(Target::Output), still);
        let (mut soft, mut retuned, mut stiff) = (
            line(&stiffness(100.0)),
            line(&stiffness(100.0)),
            line(&stiffness(800.0)),
        );
        retuned.retune(&speakers(0.5), &stiffness(800.0));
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
        retuned.retune(&Levels::of(&a), &slow);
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
        let mut s = out(&c, &a, Form::Columns, Some(Target::Output));
        let meters = s.meters.map(|m| (m.along, m.volume, m.muted));
        let mut other = c.clone();
        other.sound.step = 1.0;
        other.font.size = 16.0;
        other.sound.amplified_color = Paint::Role(Role::Bad);
        s.retune(&Levels::of(&a), &other);
        assert_eq!(s.meters.map(|m| (m.along, m.volume, m.muted)), meters);
        assert!(!s.moving());
    }

    // ── Over a fullscreen window ────────────────────────────────────────────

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
            let p = drawn(&audio((0.75, false), (0.8, false)), Target::Output);
            let y = on_line(&p, l);
            assert!(shows(pixel(&p, 950.0, y), t.primary), "{l:?}");
            let track = pixel(&p, 970.0, y);
            assert!(!shows(track, t.primary) && track[3] > 0, "{l:?}: {track:?}");
            let p = drawn(&audio((0.75, false), (0.75, false)), Target::Input);
            assert!(shows(pixel(&p, 950.0, y), t.secondary), "{l:?}");
            // Muted, as far, faint.
            let p = drawn(&audio((0.75, false), (0.75, true)), Target::Input);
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
            let s = out(&c, &a, Form::Line, Some(Target::Output));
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
                let s = out(&c, &a, Form::Line, Some(Target::Output));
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
                let s = out(&c, &a, Form::Line, Some(Target::Output));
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
        let rest = out(&c, &now, Form::Line, Some(Target::Output));
        let before = Levels::of(&audio((0.3, false), (0.8, false)));
        let mut moving = changing(
            &c,
            Form::Line,
            Some(Target::Output),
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

    /// Glow at rest at `volume` up to `most` per cent, the colour past
    /// 100 % the scheme's bad.
    fn glowing(volume: f32, most: f32) -> Picture {
        let mut c = with_line(SoundLine::Glow, most);
        c.sound.amplified_color = Paint::Role(Role::Bad);
        let a = audio((volume, false), (0.8, false));
        let s = out(&c, &a, Form::Line, Some(Target::Output));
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
        let s = out(&c, &a, Form::Line, Some(Target::Output));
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
        let s = out(&c, &a, Form::Line, Some(Target::Output));
        let size = (600.0, size(&s, &look).1);
        let mut scene = Scene::new();
        draw_line(&mut scene, &Theme::builtin(), &a, &s, &look, size);
        let p = Picture::paint(size, 1.0, &scene.shapes);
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
        let mut s = out(&c, &a, Form::Line, Some(Target::Output));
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
        let mut s = out(&c, &a, Form::Line, Some(Target::Output));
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
        let s = out(&c, &muted, Form::Line, Some(Target::Output));
        assert_eq!(top(&line(&muted, &s, &look)), Some(h - 3));
    }

    /// Set to the scheme's bad, the line and the column take it past
    /// 100 %, in place of the alert.
    #[test]
    fn past_100_takes_the_colour_its_setting_gives_on_the_line_and_the_columns() {
        let t = Theme::builtin();
        assert_ne!(t.bad, t.alert);
        let mut c = with_line(SoundLine::Glow, 150.0);
        c.sound.amplified_color = Paint::Role(Role::Bad);
        let look = Look::new(&c);
        let a = audio((1.2, false), (0.8, false));
        let s = out(&c, &a, Form::Line, Some(Target::Output));
        let p = line(&a, &s, &look);
        let y = on_line(&p, SoundLine::Glow);
        assert!(shows(pixel(&p, 1400.0, y), t.bad));
        let s = out(&c, &a, Form::Columns, None);
        let (p, ..) = columns(&a, &s, &look);
        let (x, top, bottom) = output_meter(&laid(&s, &look));
        let level = bottom - (bottom - top) * 0.8;
        assert!(shows(pixel(&p, x, level + 2.0), t.bad));
    }

    // ── The room round the levels ───────────────────────────────────────────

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
        assert!(near(c.rule - (c.tops[0].1 + column), 6.0));
        assert!(near(c.tops[1].1 - c.rule, 6.0));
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
        let measured = |padding| with_pen(|pen| look(100.0, padding).measure(pen.fonts));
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
            let (depth, _) = with_pen(|pen| look.measure(pen.fonts));
            let holds = depth - 2.0 * look.padding;
            for text in ["muted", "none", &volume(look.most)] {
                let w = with_pen(|pen| pen.fonts.measure(Family::Sans, text, FIGURE.0 * look.em));
                assert!(holds >= w - 0.01, "{text} at {most}: {w} in {holds}");
            }
            assert!(holds >= ICON * look.em && holds >= (METER.1 + 2.0 * MARK.0) * look.em);
        }
    }

    // ── Pointer ─────────────────────────────────────────────────────────────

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
        let output = on_meter(&s, &look, &edge, Target::Output, 0.25);
        assert!(pressable(&s, &look, &edge, output));
        assert_eq!(press(&s, &look, &edge, output), Some(Target::Output));
        assert!(near(volume_of(Target::Output), 0.375));
        assert!(near(volume_of(Target::Input), 0.8));
        let input = on_meter(&s, &look, &edge, Target::Input, 0.5);
        assert_eq!(press(&s, &look, &edge, input), Some(Target::Input));
        assert!(near(volume_of(Target::Input), 0.75));
    }

    /// Within half the room past either end: nothing below the bar, and the
    /// most above it, toward the icon. Further down, on the figure, a press
    /// sets nothing, and gets no hand.
    #[test]
    fn a_press_just_past_a_bar_s_ends_sets_0_or_the_most() {
        let (s, look, edge) = pressing(150.0);
        let past = GAP / 4.0 * look.em;
        let (x, top) = on_meter(&s, &look, &edge, Target::Output, 1.0);
        let (_, bottom) = on_meter(&s, &look, &edge, Target::Output, 0.0);
        let below = (x, bottom + past);
        assert_eq!(press(&s, &look, &edge, below), Some(Target::Output));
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
        let (along, _) = c
            .edge
            .local(on_meter(&s, &look, &edge, Target::Output, 0.5));
        for across in [1.0, c.depth - 1.0] {
            pulse::stand_in((0.6, false), (0.8, false));
            let at = c.edge.at(along, across);
            let pressed = press(&s, &look, &edge, (at.x, at.y));
            assert_eq!(pressed, Some(Target::Output), "{across}");
            assert!(near(volume_of(Target::Output), 0.5), "{across}");
        }
    }

    /// Muted and unmuted, its volume kept, and nothing held.
    #[test]
    fn the_icon_still_mutes() {
        let (s, look, edge) = pressing(100.0);
        let at = icon(&s, &look, &edge, Target::Output);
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
        s.held = Some(Target::Output);
        assert!(s.follow(&speakers(0.3)));
        assert!(near(s.meter(Target::Output).0, 0.3));
        assert!(!s.moving());
        s.held = None;
        assert!(s.follow(&speakers(0.6)));
        assert!(near(s.meter(Target::Output).0, 0.3));
        assert!(s.moving());
    }
}
