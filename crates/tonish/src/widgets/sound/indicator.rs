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
use super::pulse::{self, Audio, Target};
use crate::config::{Config, Motion};
use crate::fonts::{Family, Fonts};
use crate::hang::Edges;
use crate::liquid::Edge;
use crate::liquid::badge::Badge;
use crate::motion::{Spring, smoothstep};
use crate::theme::Theme;
use crate::units::volume;
use crate::widgets::hover::DROP_TEXT;
use crate::widgets::sheet::draw_upright_meter;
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

/// Over a fullscreen window, in tonish's pixels: the line's thickness, and
/// its surface's depth, for the mark at 100 % that reaches as far again
/// above it, with a pixel to spare at a scale.
const LINE: f32 = 4.0;
const LINE_DEPTH: u32 = 2 * LINE as u32 + 1;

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
    /// How far it is out, from 0 to 1, and past 1 as it overshoots.
    spring: Spring,
    /// When its last frame was drawn, while it moves.
    drawn: Option<Instant>,
    popout: Motion,
    fold: Motion,
}

impl Showing {
    /// Coming out on monitor `output` in `form`, its levels' box as
    /// [`Look::measure`] has it, as `config` has the panels come out, for
    /// [`SHOWN`] from `now`.
    pub(crate) fn new(
        output: OutputId,
        form: Form,
        changed: Option<Target>,
        columns: (f32, f32),
        now: Instant,
        config: &Config,
    ) -> Self {
        let mut showing = Self {
            output,
            form,
            changed,
            columns,
            until: now + SHOWN,
            pointer: None,
            spring: Spring::new(0.0),
            drawn: None,
            popout: config.animation.popout,
            fold: config.animation.fold,
        };
        showing.out();
        showing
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
        self.drawn = self.moving().then_some(time);
    }

    pub(crate) fn moving(&self) -> bool {
        !self.spring.settled()
    }

    /// Back in, for its surface to go.
    pub(crate) fn gone(&self) -> bool {
        self.going_back() && !self.moving()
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
    /// the hovers' badges have them, before they are cut to its depth.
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
}

impl Look {
    pub(crate) fn new(c: &Config) -> Self {
        Self {
            em: c.font.size,
            edges: Edges {
                radii: [c.hover.radius; 4],
                inverse_radius: c.hover.inverse_radius,
                border: 0.0,
            },
            most: c.sound.most / 100.0,
            step: c.sound.step / 100.0,
            frame: (c.frame.width > 0.0).then_some(c.frame.color),
            padding: c.sound.indicator_padding,
        }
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
}

/// The indicator's surface as `showing` has it, on a monitor whose right
/// edge, the frame's inside one or the monitor's own, is `right`, centred
/// along its straight part.
pub(crate) fn surface(showing: &Showing, look: &Look, right: &Edge) -> SurfaceSpec {
    match showing.form {
        Form::Columns => {
            let (depth, length) = showing.columns;
            let inset = right.screen.0 - right.edge;
            let (w, h) = (
                inset + depth + 1.0,
                length + 2.0 * look.fitted(depth).inverse_radius,
            );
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
            size: (0, LINE_DEPTH),
            exclusive: -1,
            margin: (0, 0, 0, 0),
            input: false,
            gpu: true,
        },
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

/// The levels laid out on a surface `size` large, out of the monitor's
/// right edge `right`.
struct Columns {
    /// The edge, on the surface.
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
    /// In a box `columns` large, across and along the edge.
    fn new(look: &Look, columns: (f32, f32), size: (f32, f32), right: &Edge) -> Self {
        let (depth, length) = columns;
        let (em, padding) = (look.em, look.padding);
        let edge = Edge {
            side: Side::Left,
            edge: size.0 - (right.screen.0 - right.edge),
            overlap: right.overlap,
            screen: size,
            straight: (0.0, size.1),
            bar: None,
        };
        let start = (size.1 - length) / 2.0;
        let column = COLUMN * em;
        let first = start + padding;
        let second = first + column + 2.0 * padding;
        Self {
            edge,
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

    /// The level whose column `at` is on, and whether `at` is on its icon.
    fn hit(&self, at: (f32, f32)) -> Option<(Target, bool)> {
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
        let on_icon = (at.0 - c.x).abs() <= reach && (at.1 - c.y).abs() <= reach;
        Some((target, on_icon))
    }
}

// ── Pointer ─────────────────────────────────────────────────────────────────

/// The wheel at `at` on the indicator as `showing` has it, `size` large on
/// a monitor whose right edge is `right`: the level under it turns `steps`
/// notches, as the widget's wheel turns it. Returns whether one did.
pub(crate) fn scroll(
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    right: &Edge,
    at: (f32, f32),
    steps: f32,
) -> bool {
    let Some((t, _)) = Columns::new(look, showing.columns, size, right).hit(at) else {
        return false;
    };
    pulse::step(t, -steps.signum() * look.step, look.most);
    true
}

/// A click at `at`: on a level's icon, it mutes the level, or unmutes it.
/// Returns whether it did.
pub(crate) fn press(
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    right: &Edge,
    at: (f32, f32),
) -> bool {
    match Columns::new(look, showing.columns, size, right).hit(at) {
        Some((t, true)) => {
            pulse::toggle_mute(t);
            true
        }
        _ => false,
    }
}

/// Whether a click at `at` does something.
pub(crate) fn pressable(
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    right: &Edge,
    at: (f32, f32),
) -> bool {
    matches!(
        Columns::new(look, showing.columns, size, right).hit(at),
        Some((_, true))
    )
}

/// The middle of `target`'s icon on the indicator as `showing` has it,
/// `size` large on a monitor whose right edge is `right`, for the shell's
/// tests.
#[cfg(test)]
pub(crate) fn icon(
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    right: &Edge,
    target: Target,
) -> (f32, f32) {
    let c = Columns::new(look, showing.columns, size, right);
    let (_, top) = c.tops.into_iter().find(|(t, _)| *t == target).unwrap();
    let at = c.icon(top);
    (at.x, at.y)
}

// ── Drawing ─────────────────────────────────────────────────────────────────

/// The indicator as `showing` has it now, on a surface `size` large, on a
/// monitor whose right edge is `right`. Nothing while the sound is not to
/// be read.
pub(crate) fn draw(
    scene: &mut Scene,
    pen: &mut Pen,
    showing: &Showing,
    look: &Look,
    size: (f32, f32),
    right: &Edge,
) {
    let Some(Ok(a)) = pulse::audio() else {
        return;
    };
    match showing.form {
        Form::Columns => draw_columns(scene, pen, &a, showing, look, size, right),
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
    size: (f32, f32),
    right: &Edge,
) {
    let t = pen.theme.clone();
    let c = Columns::new(look, showing.columns, size, right);
    let grow = showing.spring.value;
    let deep = c.depth * grow.max(0.0);
    let radius = c.edges.radii[0];
    let fill = look.frame.map_or(t.surface, |f| t.or_surface(f));
    let badge = Badge {
        along: c.along,
        // Deep enough into the edge that its corners there hide in it.
        across: (-(radius + 1.0), deep),
        radius,
        blend: c.edges.inverse_radius.min(deep),
    };
    scene.push(badge.liquid(&c.edge, 0.0, -c.edge.overlap, fill));
    let fade = smoothstep(DROP_TEXT.0, DROP_TEXT.1, grow);
    if fade <= 0.0 {
        return;
    }
    let shows = c.edge.rect((c.along.0, 0.0), (c.along.1, deep));
    let before = scene.set_window(Some(Window::new(shows)));
    for (target, top) in c.tops {
        let faint = showing.changed.is_some_and(|changed| changed != target);
        let strength = fade * if faint { FAINT } else { 1.0 };
        draw_column(scene, pen, a, &c, look, target, top, strength);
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
/// at `strength`.
fn draw_column(
    scene: &mut Scene,
    pen: &mut Pen,
    a: &Audio,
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
    let figure = c.figure(top);
    let at = Point::new(figure.x, figure.y - pen.capitals(0.0, size));
    let Some(d) = d else {
        draw_upright_meter(scene, c.meter(top), None, track(&t, strength), tone);
        pen.write(scene, "none", at, Align::Middle, size, ink.faded(0.6));
        return;
    };
    let share = d.volume / look.most;
    let fill = if d.muted {
        t.on_surface.alpha(0.35 * strength)
    } else {
        tone.faded(strength)
    };
    let rect = c.meter(top);
    let filled = draw_upright_meter(scene, rect, Some(share), track(&t, strength), fill);
    if look.most > 1.0 {
        let [p0, p1] = rect;
        let mark = p1.y - (p1.y - p0.y) / look.most;
        // Past full, the server amplifies, which may distort: the warning's
        // colour, from the mark up, but for a muted level, all of which is
        // faint.
        if let Some(filled) = filled.filter(|_| !d.muted && share > 1.0 / look.most) {
            let window = scene.set_window(None);
            let above = [p0, Point::new(p1.x, mark)];
            let clip = window.map_or(above, |w| meet(w.rect, above));
            scene.set_window(Some(Window::new(clip)));
            scene.push(RoundedRect {
                color: t.alert.faded(strength),
                ..filled
            });
            scene.set_window(window);
        }
        let past = MARK.0 * c.em;
        scene.push(RoundedRect {
            p0: Point::new(p0.x - past, mark - MARK.1 / 2.0),
            p1: Point::new(p1.x + past, mark + MARK.1 / 2.0),
            radii: [MARK.1 / 2.0; 4],
            color: t.on_surface.alpha(0.45 * strength),
        });
    }
    let text = if d.muted {
        "muted".to_owned()
    } else {
        volume(d.volume)
    };
    pen.write(scene, &text, at, Align::Middle, size, ink);
}

/// A meter's track, as the stats' meters have it.
fn track(t: &Theme, strength: f32) -> Rgba {
    t.on_surface.alpha(0.15 * strength)
}

/// Where two boxes overlap.
fn meet([a0, a1]: [Point; 2], [b0, b1]: [Point; 2]) -> [Point; 2] {
    [
        Point::new(a0.x.max(b0.x), a0.y.max(b0.y)),
        Point::new(a1.x.min(b1.x), a1.y.min(b1.y)),
    ]
}

/// The level that changed, as a line along the whole bottom of a surface
/// `size` large, faded in as far as it has come. Its colour alone tells
/// which level it is, so that nothing over the window but the line moves.
/// It runs under the monitor's corners, which the shell lays over its ends.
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
    let Some(d) = a.device(output) else {
        return;
    };
    let shown = showing.spring.value.clamp(0.0, 1.0);
    if shown <= 0.0 {
        return;
    }
    let tone = if output { t.primary } else { t.secondary };
    let (y0, y1) = (size.1 - LINE, size.1);
    let bar = |scene: &mut Scene, from: f32, to: f32, color: Rgba| {
        scene.push(RoundedRect {
            p0: Point::new(size.0 * from, y0),
            p1: Point::new(size.0 * to, y1),
            radii: [0.0; 4],
            color,
        });
    };
    bar(scene, 0.0, 1.0, t.surface.alpha(0.6 * shown));
    let share = (d.volume / look.most).clamp(0.0, 1.0);
    let full = 1.0 / look.most;
    if d.muted {
        bar(scene, 0.0, share, t.on_surface.alpha(0.35 * shown));
    } else {
        bar(scene, 0.0, share.min(full), tone.faded(shown));
        if share > full {
            bar(scene, full, share, t.alert.faded(shown));
        }
    }
    if look.most > 1.0 {
        let x = size.0 * full;
        scene.push(RoundedRect {
            p0: Point::new(x - 1.0, y0 - LINE),
            p1: Point::new(x + 1.0, y1),
            radii: [0.0; 4],
            color: Rgba::from_rgb(255, 255, 255, 0.7 * shown),
        });
    }
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::super::pulse::sample;
    use super::*;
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
    fn look(most: f32, padding: f32) -> Look {
        let mut c = Config::default();
        (c.sound.most, c.sound.indicator_padding) = (most, padding);
        Look::new(&c)
    }

    /// The sample's sound, with the output's volume and mute `output` and
    /// the input's `input`.
    fn audio(output: (f32, bool), input: (f32, bool)) -> Audio {
        let mut a = sample();
        (a.outputs[0].volume, a.outputs[0].muted) = output;
        (a.inputs[0].volume, a.inputs[0].muted) = input;
        a
    }

    /// The indicator in `form` all the way out and at rest, after a change
    /// of `changed`, with its box measured as it is when it comes out.
    fn out(look: &Look, form: Form, changed: Option<Target>) -> Showing {
        let columns = with_pen(|pen| look.measure(pen.fonts));
        let config = Config::default();
        let mut s = Showing::new(OutputId(1), form, changed, columns, Instant::now(), &config);
        s.spring = Spring::new(1.0);
        s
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
        let mut scene = Scene::new();
        let ((), icons) =
            with_pen(|pen| drawn(|| draw_columns(&mut scene, pen, a, s, look, size, &right())));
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
        Columns::new(look, s.columns, size(s, look), &right())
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
        let look = look(150.0, 6.0);
        let s = out(&look, Form::Columns, None);
        let (p, ..) = columns(&audio((1.2, false), (0.8, false)), &s, &look);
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
        let look = self::look(100.0, 6.0);
        let s = out(&look, Form::Columns, None);
        let (p, ..) = columns(&audio((1.0, false), (0.8, false)), &s, &look);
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
        let look = look(100.0, 6.0);
        let s = out(&look, Form::Columns, None);
        let (p, icons, _) = columns(&audio((0.6, true), (0.8, true)), &s, &look);
        let (x, top, bottom) = output_meter(&laid(&s, &look));
        let (filled, track) = (pixel(&p, x, bottom - 6.0), pixel(&p, x, top + 3.0));
        assert!(!shows(filled, t.primary), "{filled:?}");
        assert!(
            filled[0] > track[0],
            "{filled:?} over the track's {track:?}"
        );
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::Muted, Symbol::MicMuted]);
        let (_, icons, _) = columns(&audio((0.6, false), (0.8, false)), &s, &look);
        let symbols: Vec<_> = icons.iter().map(|i| i.symbol).collect();
        assert_eq!(symbols, [Symbol::Speaker(2), Symbol::Mic]);
    }

    /// The input's icon and meter faint beside the output's after a change
    /// of the output, and both at full strength once the pointer has come
    /// for them.
    #[test]
    fn the_column_that_did_not_change_is_drawn_faint() {
        let t = Theme::builtin();
        let look = look(100.0, 6.0);
        let a = audio((0.6, false), (0.8, false));
        let input = |s: &Showing| {
            let c = laid(s, &look);
            let [p0, p1] = c.meter(c.tops[1].1);
            ((p0.x + p1.x) / 2.0, p1.y - 6.0)
        };
        let s = out(&look, Form::Columns, Some(Target::Output));
        let (p, icons, _) = columns(&a, &s, &look);
        let alphas: Vec<_> = icons.iter().map(|i| i.color.a).collect();
        assert_eq!(alphas, [255, (FAINT * 255.0).round() as u8]);
        let (x, y) = input(&s);
        assert!(
            !shows(pixel(&p, x, y), t.secondary),
            "{:?}",
            pixel(&p, x, y)
        );
        let s = out(&look, Form::Columns, None);
        let (p, icons, _) = columns(&a, &s, &look);
        assert!(icons.iter().all(|i| i.color.a == 255));
        let (x, y) = input(&s);
        assert!(shows(pixel(&p, x, y), t.secondary), "{:?}", pixel(&p, x, y));
    }

    /// Its concave corners are arcs of one shape with the box, so that the
    /// column along the edge shows no seam where they meet it: as opaque
    /// beside the box as at its middle, and fading only toward the
    /// corners' tips.
    #[test]
    fn the_indicator_is_one_shape_with_the_edge() {
        let look = look(100.0, 6.0);
        let s = out(&look, Form::Columns, None);
        let (p, _, scene) = columns(&audio((0.6, false), (0.8, false)), &s, &look);
        let melted = (scene.shapes.iter()).filter(|s| s.sdf().is_some_and(|d| d.melt.is_some()));
        assert_eq!(melted.count(), 1);
        let c = laid(&s, &look);
        let blend = c.edges.inverse_radius;
        assert!(blend > 0.0);
        let x = p.w as f32 - 1.0;
        for y in c.along.0 as usize..c.along.1 as usize {
            assert_eq!(pixel(&p, x, y as f32)[3], 255, "beside the box at {y}");
        }
        let fading = |ys: Vec<usize>| {
            let alphas: Vec<_> = ys.iter().map(|&y| pixel(&p, x, y as f32)[3]).collect();
            assert!(alphas.windows(2).all(|w| w[0] >= w[1]), "{alphas:?}");
            assert!(alphas[alphas.len() / 2] > 0, "{alphas:?}");
        };
        let (start, end) = (c.along.0 as usize, c.along.1 as usize);
        fading((start - blend as usize..start).rev().collect());
        fading((end..end + blend as usize).collect());
    }

    // ── Over a fullscreen window ────────────────────────────────────────────

    /// The line's middle row.
    fn on_line(p: &Picture) -> f32 {
        p.h as f32 - LINE / 2.0
    }

    #[test]
    fn the_line_is_filled_to_its_share_of_most() {
        let t = Theme::builtin();
        let look = look(150.0, 6.0);
        let y = |p: &Picture| on_line(p);
        let s = out(&look, Form::Line, Some(Target::Output));
        let p = line(&audio((0.75, false), (0.8, false)), &s, &look);
        assert!(shows(pixel(&p, 950.0, y(&p)), t.primary));
        let track = pixel(&p, 970.0, y(&p));
        assert!(!shows(track, t.primary) && track[3] > 0, "{track:?}");
        let s = out(&look, Form::Line, Some(Target::Input));
        let p = line(&audio((0.75, false), (0.75, false)), &s, &look);
        assert!(shows(pixel(&p, 950.0, y(&p)), t.secondary));
        // Muted, as far, faint.
        let p = line(&audio((0.75, false), (0.75, true)), &s, &look);
        let (faint, track) = (pixel(&p, 950.0, y(&p)), pixel(&p, 970.0, y(&p)));
        assert!(!shows(faint, t.secondary), "{faint:?}");
        assert!(faint[0] > track[0], "{faint:?} over the track's {track:?}");
    }

    /// At 120 % of up to 150 %: the accent to two thirds of the width, and
    /// the warning's colour from there to four fifths.
    #[test]
    fn the_line_warns_past_100() {
        let t = Theme::builtin();
        let look = look(150.0, 6.0);
        let s = out(&look, Form::Line, Some(Target::Output));
        let p = line(&audio((1.2, false), (0.8, false)), &s, &look);
        let y = on_line(&p);
        assert!(shows(pixel(&p, 1270.0, y), t.primary));
        assert!(shows(pixel(&p, 1290.0, y), t.alert));
        assert!(shows(pixel(&p, 1530.0, y), t.alert));
        assert!(!shows(pixel(&p, 1545.0, y), t.alert));
    }

    #[test]
    fn the_line_runs_the_whole_width_of_the_monitor() {
        let t = Theme::builtin();
        let s = out(&look(100.0, 6.0), Form::Line, Some(Target::Output));
        let p = line(&audio((1.0, false), (0.8, false)), &s, &look(100.0, 6.0));
        assert_eq!(p.w, 1920);
        let y = on_line(&p);
        assert!(shows(pixel(&p, 0.0, y), t.primary));
        assert!(shows(pixel(&p, 1919.0, y), t.primary));
        let s = out(&look(150.0, 6.0), Form::Line, Some(Target::Output));
        let p = line(&audio((1.5, false), (0.8, false)), &s, &look(150.0, 6.0));
        assert!(shows(pixel(&p, 1919.0, on_line(&p)), t.alert));
    }

    /// Nothing over the window but the line, and the mark at 100 % that
    /// reaches up from it where the volume goes past.
    #[test]
    fn the_line_shows_no_figure() {
        for most in [100.0, 150.0] {
            let look = look(most, 6.0);
            let s = out(&look, Form::Line, Some(Target::Output));
            let p = line(&audio((1.0, false), (0.8, false)), &s, &look);
            let mark = 1920.0 / look.most;
            for y in 0..p.h as usize - LINE as usize {
                for x in 0..p.w as usize {
                    let on_mark = most > 100.0 && (x as f32 - mark).abs() <= 1.0;
                    if !on_mark {
                        assert_eq!(pixel(&p, x as f32, y as f32)[3], 0, "({x}, {y}) at {most}");
                    }
                }
            }
        }
    }

    // ── The room round the levels ───────────────────────────────────────────

    /// Each level's icon starts `padding` in from the box's end, the rule
    /// lies `padding` from each level, and the widest figure, "muted" or
    /// the most as the font has them, `padding` from the box's far side.
    #[test]
    fn the_padding_is_the_room_round_the_columns() {
        let t = Theme::builtin();
        let look = look(150.0, 6.0);
        let s = out(&look, Form::Columns, None);
        let c = laid(&s, &look);
        let column = COLUMN * look.em;
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(c.tops[0].1 - c.along.0, 6.0));
        assert!(near(c.rule - (c.tops[0].1 + column), 6.0));
        assert!(near(c.tops[1].1 - c.rule, 6.0));
        assert!(near(c.along.1 - (c.tops[1].1 + column), 6.0));
        let width =
            |text| with_pen(|pen| pen.fonts.measure(Family::Sans, text, FIGURE.0 * look.em));
        let muted = width("muted") > width("150%");
        let (p, icons, _) = columns(&audio((1.5, muted), (0.8, false)), &s, &look);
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
            let look = look(100.0, padding);
            size(&out(&look, Form::Columns, None), &look).0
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
}
