use engine::{OutputId, PopupSpec, Side, SurfaceId};
use renderer::shapes::{Meniscus, Wave};
use renderer::{Liquid, Point, Rgba, Scene, Shape, Window};

use super::marks::{dashes, pointer};
use super::{Ctx, View};
use crate::config::{Animation, Paint, PanelShape, Shadow};
use crate::hang;
use crate::liquid::{self, Card, Edge, Look, Pose, Span};
use crate::motion::{Spring, smoothstep};
use crate::panel::Orientation;
use crate::settings::areas::largest;
use crate::settings::layout::rect;
use crate::settings::presets;
use crate::widgets::Align;

// ── The journey ──────────────────────────────────────────────────────────────

/// The panel on its journey, as wide as panels are for their size.
const OFF: (f32, f32) = (340.0, 150.0);

/// How long the journey takes, which every motion's demo loops on, and its
/// moments: the panel grows out of the bar at `POP`, the hand pulls it
/// from `PULL` for `PULL_FOR` seconds and lets go at `LET_GO`, and it folds
/// away at `FOLD`.
pub(super) const JOURNEY: f32 = 3.4;
const POP: f32 = 0.15;
const PULL: f32 = 0.9;
const PULL_FOR: f32 = 0.7;
const LET_GO: f32 = 1.9;
const FOLD: f32 = 2.3;
/// How far past where the liquid lets go the hand pulls, and the farthest
/// that is that the stage has room for: the distance slider's most.
const BEYOND: f32 = 50.0;
const FARTHEST: f32 = 300.0;
const STEP: f32 = 1.0 / 120.0;
/// How long the drop the panel leaves on the bar takes to fall back into it.
const FALL: f32 = 0.15;

/// A panel off the bar, `card` on the stage, what it holds, and the bar
/// along the top of the stage, its line's outside `edge` down, drawn as one
/// shape with the `liquid` between the two and the `wave` on the bar, as
/// [`liquid::draw`] draws them: the line round what the panel holds, then the
/// fill a border in. In the bar, its corners there curve out into it.
fn joined(
    ctx: &mut Ctx,
    v: View,
    edge: f32,
    card: [Point; 2],
    (liquid, wave): (Option<Span>, Option<Wave>),
) {
    let c = ctx.c.clone();
    let s = v.s;
    let b = c.border * s;
    let [p0, p1] = card;
    let radii = c
        .panel
        .radius
        .map(|r| (r * s).min((p1.x - p0.x).min(p1.y - p0.y) / 2.0) + b);
    let [p0, p1] = crate::hang::around(card, b);
    let curve = (c.panel.inverse_radius * s - b).max(0.0);
    // Come away from the bar, the liquid joins the two instead.
    let off = p0.y > edge;
    let meniscus: Option<Meniscus> = liquid.filter(|_| off).and_then(|l| {
        Span {
            round: radii[0].max(radii[1]),
            gap: p0.y - edge,
            half: (p1.x - p0.x) / 2.0,
            flare: liquid::flare(curve, p0.y - edge, &c.animation.liquid),
            ..l
        }
        .meniscus()
    });
    let blend = if off { 0.0 } else { curve };
    let [a, z] = ctx.stage;
    let shape = |inset: f32, color: Rgba| Liquid {
        p0: Point::new(p0.x + inset, p0.y + inset),
        p1: Point::new(p1.x - inset, p1.y - inset),
        radii: radii.map(|r| (r - inset).max(0.0)),
        normal: Point::new(0.0, 1.0),
        offset: edge - inset,
        blend: if off { 0.0 } else { blend + inset },
        wave,
        bulge: None,
        meniscus: meniscus.map(|m| m.inset(inset)),
        extent: Liquid::ENDLESS,
        give: None,
        bounds: [a, z],
        color,
    };
    if b > 0.0 {
        let line = ctx.line();
        ctx.push(shape(0.0, line));
    }
    let fill = ctx.fill();
    ctx.push(shape(b, fill));
}

/// The stage for the motions: the bar, as thick as it is set and its line
/// below that, along its top, and the room under it for a panel `reach` out
/// of it, in logical pixels on the monitor.
fn track(ctx: &mut Ctx, reach: f32) -> (View, f32) {
    let t = ctx.c.bar.thickness + ctx.c.border;
    let v = ctx.strip(t + reach + OFF.1 + 24.0, OFF.0 + 120.0);
    ctx.backdrop(v);
    (v, t)
}

/// A panel `off` out of the bar on the stage of [`track`], its box `card` on
/// the monitor, its middle `x` across, as [`liquid::draw`] draws a card
/// pulled off: joined to the bar by as much liquid as `bond` says, which
/// parted at a gap of `parted`, and waves on the bar `since` seconds after
/// it did. Returns where its grip is.
fn off_bar(
    ctx: &mut Ctx,
    (v, t): (View, f32),
    (x, card): (f32, [Point; 2]),
    off: f32,
    (bond, parted): (f32, f32),
    since: Option<f32>,
) -> Point {
    let (s, a) = (v.s, ctx.c.animation);
    let edge = v.p(0.0, t).y;
    let along = v.p(x, 0.0).x;
    let mut card = v.rect(card);
    if off <= 0.5 && since.is_none() {
        // In the bar, its corners there hide in it.
        card[0].y = edge - (largest(ctx.c.panel.radius) + 2.0 * ctx.c.border + 1.0) * s;
    }
    let liquid = Span {
        half: 0.0,
        round: 0.0,
        gap: 0.0,
        flare: 0.0,
        room: f32::INFINITY,
        bond,
        parted: parted * s / 2.0,
        foot: along,
        lean: 0.0,
        head: along,
        blunt: a.liquid.roundness,
    };
    // The waves run once the drop on the bar has fallen back into it.
    let fall = FALL * a.liquid.viscosity;
    let fallen = since.map(|since| since - fall).filter(|&t| t > 0.0);
    let wave = fallen.and_then(|t| {
        liquid::wave(along, t, &a.ripples).map(|w| Wave {
            amplitude: w.amplitude * s,
            reach: w.reach * s,
            ..w
        })
    });
    joined(ctx, v, edge, card, (Some(liquid), wave));
    v.p(x, t + off + 9.0)
}

/// Where the journey is: how far the panel has grown out, how much it is
/// stretched, how far its far side sags as it lands, how far off the bar
/// it is, how far what it holds shows, where the hand is, when the liquid let
/// go, and how much of it there is, as a card's bond, and the gap it parted
/// at.
struct Journey {
    grown: f32,
    squash: f32,
    landing: f32,
    off: f32,
    shown: f32,
    hand: f32,
    broke: Option<f32>,
    bond: f32,
    parted: f32,
}

/// The journey `p` seconds in, with every spring as the settings have it,
/// stepped as the shell steps a card. The bar holds the panel back from
/// the hand, the less the more the liquid has stretched, until it lets go.
fn journey(ctx: &Ctx, p: f32) -> Journey {
    let a = ctx.c.animation;
    let d = a.detaching.distance.min(FARTHEST);
    let reach = d + BEYOND;
    let hand = |time: f32| reach * smoothstep(PULL, PULL + PULL_FOR, time);
    let (mut grow, mut off, mut squash) = (Spring::new(0.0), Spring::new(0.0), Spring::new(0.0));
    let (mut landing, mut shown) = (Spring::new(0.0), Spring::new(0.0));
    let (mut bond, mut parted) = (Spring::new(1.0), f32::INFINITY);
    let mut broke = None;
    let mut time = 0.0;
    while time < p {
        if time >= POP {
            let (to, m) = if time < FOLD {
                (1.0, a.popout)
            } else {
                (0.0, a.fold)
            };
            grow.aim(to, m.stiffness, m.damping);
        }
        let (to, m) = if (POP + liquid::ARRIVE_AFTER..FOLD).contains(&time) {
            (1.0, liquid::ARRIVE)
        } else {
            (0.0, liquid::LEAVE)
        };
        shown.aim(to, m.stiffness, m.damping);
        landing.aim(0.0, liquid::HANG.stiffness, liquid::HANG.damping);
        if broke.is_none() && off.value >= d {
            broke = Some(time);
            squash.velocity += liquid::shake(liquid::BREAK_WOBBLE, &a.wobble).1;
        }
        let h = hand(time);
        let to = match broke {
            Some(_) => h,
            None => h - h * a.detaching.pull * (1.0 - (h / d).min(1.0)),
        };
        off.aim(to, a.drag.stiffness, a.drag.damping);
        let k = liquid::squash(off.velocity, &a.wobble);
        squash.aim(k, a.wobble.stiffness, a.wobble.damping);
        let (to, m) = match broke {
            Some(_) => (-1.0, liquid::RECOIL),
            None => (
                liquid::held((off.value - 14.0) / (d - 14.0), a.detaching.thickness),
                liquid::BOND,
            ),
        };
        let m = a.flowing(m);
        bond.aim(to, m.stiffness, m.damping);
        if bond.value >= 0.0 {
            parted = off.value;
        }
        let was = grow.value;
        for s in [
            &mut grow,
            &mut off,
            &mut squash,
            &mut landing,
            &mut shown,
            &mut bond,
        ] {
            s.step(STEP);
        }
        if time < FOLD && was < liquid::LANDED && grow.value >= liquid::LANDED {
            landing.velocity += liquid::HANG_KICK * a.wobble.amount;
            squash.velocity += liquid::shake(liquid::LANDING_WOBBLE, &a.wobble).1;
        }
        time += STEP;
    }
    Journey {
        grown: grow.value.max(0.0),
        squash: squash.value,
        landing: landing.value.max(0.0),
        off: off.value,
        shown: shown.value.clamp(0.0, 1.0),
        hand: hand(p),
        broke,
        bond: bond.value.clamp(-1.0, 1.0),
        parted,
    }
}

/// The journey drawn as it is `p` seconds in: the bar along the stage's
/// top, the dashes where the liquid lets go if `marked`, the panel, and the
/// hand pulling it, a thread from its grip while the bar holds it back.
fn draw_journey(ctx: &mut Ctx, p: f32, marked: bool) {
    let (v, t) = track(ctx, ctx.farthest.min(FARTHEST) + BEYOND);
    if marked {
        let d = ctx.c.animation.detaching.distance.min(FARTHEST);
        let line = ctx.mark(0.55);
        dashes(ctx, Orientation::Horizontal, v.p(0.0, t + d).y, line);
    }
    let j = journey(ctx, p);
    let x = ctx.size().0 / v.s / 2.0;
    // As the shell grows a card: wider as it gets deeper, and stretched
    // along its way, deeper and narrower.
    let (g, k) = (j.grown, j.squash);
    let wide = OFF.0
        * (0.3 + 0.7 * smoothstep(0.0, 0.9, g))
        * (1.0 + (g - 1.0).max(0.0) * 0.5)
        * (1.0 - 0.5 * k);
    let deep = OFF.1 * (1.0 + k) * g;
    let card = if g < 0.002 {
        // Folded away it is gone, but the waves along the bar's edge run
        // on, and only the liquid draws them: a card far up inside the bar
        // melts into it without a trace.
        rect(
            x - wide / 2.0,
            t - 3.0 * OFF.1,
            x + wide / 2.0,
            t - 2.0 * OFF.1,
        )
    } else if j.broke.is_some() {
        let mid = t + j.off + OFF.1 / 2.0;
        rect(
            x - wide / 2.0,
            mid - deep / 2.0,
            x + wide / 2.0,
            mid + deep / 2.0,
        )
    } else {
        let far = t + j.off + deep + j.landing;
        rect(x - wide / 2.0, t + j.off, x + wide / 2.0, far)
    };
    let since = j.broke.map(|b| p - b);
    let bond = if g < 0.002 { -1.0 } else { j.bond };
    let grip = off_bar(ctx, (v, t), (x, card), j.off, (bond, j.parted), since);
    contents(ctx, v.rect(card), j.shown, p);
    if (PULL..LET_GO).contains(&p) {
        let at = Point::new(grip.x, v.p(0.0, t + j.hand + 9.0).y.max(grip.y));
        if at.y > grip.y + 1.0 {
            let thread = ctx.ink(0.35);
            ctx.rect((grip.x - 0.6, grip.y), (grip.x + 0.6, at.y), thread);
        }
        pointer(ctx, at);
    }
}

/// A preset: every spring at once.
pub(super) fn feel(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), false);
    ctx.say("grows out, is pulled off the bar and folds away");
}

pub(super) fn distance(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), true);
    ctx.say("the liquid lets go at the dashes");
}

pub(super) fn hold(ctx: &mut Ctx) {
    draw_journey(ctx, ctx.phase(), false);
    ctx.say("the bar holds it back from the hand");
}

// ── The liquid, close up ─────────────────────────────────────────────────────

/// How long the pull takes that every setting of the liquid shows, close up,
/// and its moments: the hand pulls the panel off the bar from `OUT.0` to
/// `OUT.1`, brings it back from `BACK.0` to `BACK.1`, where the liquid has
/// hold of it again, and lets go, and the bar draws it in.
pub(super) const PULLED: f32 = 5.0;
const OUT: (f32, f32) = (0.3, 1.5);
const BACK: (f32, f32) = (2.8, 3.6);
/// How much of the bar a picture shows at the least, how far past where the
/// liquid lets go the hand pulls, and the room under the panel's top there.
const WIDE: f32 = 400.0;
const PAST: f32 = 30.0;
const ROOM: f32 = 22.0;
/// How long the panel has had to open and come to rest before the pull.
const OPENED: f32 = 2.0;
/// While the liquid parts, a pull that shows what shape it takes plays this
/// many times as slowly, since that is over in a quarter of a second.
const PARTS: (f32, f32) = (1.1, 1.9);
const SLOWER: f32 = 3.0;
pub(super) const SLOWED: f32 = PULLED + (SLOWER - 1.0) * (PARTS.1 - PARTS.0);

/// Where in the pull a slowed one is `p` seconds in.
fn slowed(p: f32) -> f32 {
    let parting = (p - PARTS.0).clamp(0.0, SLOWER * (PARTS.1 - PARTS.0));
    p - parting + parting / SLOWER
}

/// How long the pull takes that every setting of the panel shows, and when
/// the hand moves it aside and back, and back to the bar.
pub(super) const MOVED: f32 = 6.2;
const ASIDE: [(f32, f32); 2] = [(2.0, 2.35), (2.8, 3.15)];
const MOVED_BACK: (f32, f32) = (3.9, 4.6);

/// What the hand does with a panel: how far aside it moves it once it is
/// off, and when it brings it back.
#[derive(Clone, Copy)]
struct Pull {
    aside: f32,
    back: (f32, f32),
}

impl Pull {
    const UP_AND_DOWN: Self = Self {
        aside: 0.0,
        back: BACK,
    };
    const ALL_ROUND: Self = Self {
        aside: 130.0,
        back: MOVED_BACK,
    };

    /// Where the hand is `t` seconds in, from where it took the panel, which
    /// comes off `distance` out.
    fn hand(&self, t: f32, distance: f32) -> (f32, f32) {
        let [there, back] = ASIDE.map(|(from, to)| smoothstep(from, to, t));
        let near = 1.0 - 0.8 * smoothstep(self.back.0, self.back.1, t);
        let out = (distance + PAST) * smoothstep(OUT.0, OUT.1, t) * near;
        (self.aside * (there - back), out)
    }
}

/// The panel `time` seconds into the pull, below an edge at 0, its middle 0
/// along it when it hangs there, and where the hand is. It is a [`Card`] with
/// the motion as it is set, so that whatever a setting changes about the
/// liquid shows here as it does on the bar.
fn pulled(a: &Animation, look: &Look, pull: Pull, time: f32) -> (Edge, Pose, (f32, f32)) {
    const FAR: f32 = 10_000.0;
    let edge = Edge {
        side: Side::Below,
        edge: 0.0,
        overlap: look.edges.border,
        screen: (FAR, FAR),
        straight: (-FAR, FAR),
        bar: None,
    };
    let spec = PopupSpec {
        parent: (OutputId(0), SurfaceId(0)),
        at: (0, 0),
        size: (FAR as u32, FAR as u32),
        grab: false,
        on_demand: false,
        input: Vec::new(),
        parent_at: (0, 0),
    };
    let middle = FAR / 2.0;
    let dock = look.dock(edge, OFF);
    let mut card = Card::new(spec, vec![dock], OFF, middle, *a, look.edges.border);
    let step = |card: &mut Card, seconds: f32| {
        for _ in 0..(seconds / STEP).round() as usize {
            card.step(STEP);
        }
    };
    step(&mut card, OPENED);
    let d = a.detaching.distance.min(FARTHEST);
    let grip = 9.0;
    let mut t = 0.0;
    while t < time {
        if t < pull.back.1 {
            if !card.held() && t >= OUT.0 - 0.2 {
                card.hold((middle, grip));
            }
            if card.held() {
                let (aside, out) = pull.hand(t, d);
                card.drag((middle + aside, grip + out));
            }
        } else if card.held() {
            card.release();
        }
        step(&mut card, STEP);
        t += STEP;
    }
    let pose = card.pose();
    let moved = Pose {
        along: pose.along - middle,
        foot: pose.foot - middle,
        ripple: pose.ripple.map(|(at, since)| (at - middle, since)),
        ..pose
    };
    (edge, moved, pull.hand(time, d))
}

/// The pull drawn `p` seconds in, by [`liquid::draw`] as on the bar, with
/// everything it takes in pixels as large as the picture has it.
fn close_up(ctx: &mut Ctx, p: f32) {
    draw_pull(ctx, Pull::UP_AND_DOWN, ROOM, p);
}

/// The panel whole, moved aside too, with what it holds.
fn whole(ctx: &mut Ctx) {
    let below = OFF.1 + 2.0 * ROOM;
    draw_pull(ctx, Pull::ALL_ROUND, below, ctx.phase());
}

fn draw_pull(ctx: &mut Ctx, pull: Pull, below: f32, p: f32) {
    let (a, b) = (ctx.c.animation, ctx.c.border);
    let t = ctx.c.bar.thickness + b;
    let v = ctx.strip(t + ctx.farthest.min(FARTHEST) + PAST + below, WIDE);
    ctx.backdrop(v);
    let s = v.s;
    let mut look = Look::new(&ctx.c, &a);
    let (edge, pose, hand) = pulled(&a, &look, pull, p);
    let [p0, p1] = ctx.stage;
    let x = (p0.x + p1.x) / 2.0;
    // On a whole pixel, or the bar's last row and the liquid's first, each
    // half there, would leave a faint line between them.
    let y = (v.p(0.0, t).y * ctx.pen.scale).round() / ctx.pen.scale;

    let line = ctx.line();
    let fill = ctx.fill();
    if b > 0.0 {
        ctx.rect((p0.x, p0.y), (p1.x, y), line);
    }
    ctx.rect((p0.x, p0.y), (p1.x, y - b * s), fill);

    look.edges.radii = look.edges.radii.map(|r| r * s);
    look.edges.inverse_radius *= s;
    look.edges.border *= s;
    look.edges.glow.width *= s;
    look.edges.border_color = Paint::Own(hang::line_color(ctx.c.border_color, &ctx.t));
    look.shadow = Shadow {
        softness: look.shadow.softness * s,
        distance: look.shadow.distance * s,
        ..look.shadow
    };
    look.ripples.height *= s;
    look.ripples.reach *= s;
    let edge = Edge {
        edge: y,
        overlap: edge.overlap * s,
        screen: (p1.x, p1.y),
        straight: (p0.x - WIDE, p1.x + WIDE),
        ..edge
    };
    let pose = Pose {
        along: x + pose.along * s,
        across: pose.across * s,
        size: (pose.size.0 * s, pose.size.1 * s),
        line: pose.line * s,
        bounce: pose.bounce * s,
        ripple: pose.ripple.map(|(at, since)| (x + at * s, since)),
        reach: pose.reach * s,
        dock: (f32::NEG_INFINITY, f32::INFINITY),
        straight: (f32::NEG_INFINITY, f32::INFINITY),
        foot: x + pose.foot * s,
        parted: pose.parted * s,
        drawn: pose.drawn * s,
        swing: pose.swing * s,
        sag: pose.sag * s,
        landing: pose.landing * s,
        ..pose
    };
    let mut drawn = Scene::new();
    liquid::draw(&mut drawn, &edge, None, &look, &pose, &ctx.t);
    let from = ctx.scene.shapes.len();
    for shape in drawn.shapes {
        ctx.push(shape.clip(Window::new([p0, p1])));
    }
    ctx.scene.fade(from, ctx.fade);

    let top = y + pose.across - pose.size.1 / 2.0;
    if below > ROOM {
        let half = pose.size.0 / 2.0;
        let card = [
            Point::new(pose.along - half, top),
            Point::new(pose.along + half, top + pose.size.1),
        ];
        contents(ctx, card, 1.0, p / MOVED);
    }
    if (OUT.0 - 0.2..pull.back.1 + 0.1).contains(&p) {
        let grip = top.max(y) + 9.0;
        let at = Point::new(x + hand.0 * s, (y + (hand.1 + 9.0) * s).max(grip));
        if pull.aside == 0.0 && at.y > grip + 2.0 {
            let thread = ctx.ink(0.35);
            ctx.rect((x - 0.6, grip), (x + 0.6, at.y), thread);
        }
        pointer(ctx, at);
    }
}

/// A liquid: everything of it at once.
pub(super) fn liquid(ctx: &mut Ctx) {
    close_up(ctx, ctx.phase());
    let preset = presets::LIQUIDS.which(&ctx.c.animation);
    ctx.say(match preset.map(|p| p.name) {
        Some("Water") => "thin and quick: it parts early, and its waves run far",
        Some("Mercury") => "heavy, round drops, which gather themselves up at once",
        Some("Calm") => "parts as the panel leaves, with hardly a wave",
        Some("Oil") => "stays wide for longer, and sinks back without hurry",
        Some("Honey") => "draws out long and sinks back slowly, without a wave",
        _ => "parts as the panel leaves, and its drops sink back",
    });
}

pub(super) fn viscosity(ctx: &mut Ctx) {
    close_up(ctx, ctx.phase());
    ctx.say(match ctx.c.animation.liquid.viscosity {
        v if v < 0.75 => "thin as water: it parts and sinks back at once",
        v if v > 1.5 => "thick as honey: it draws out long and sinks back slowly",
        _ => "parts as the panel leaves, and its drops sink back",
    });
}

pub(super) fn thickness(ctx: &mut Ctx) {
    close_up(ctx, slowed(ctx.phase()));
    ctx.say("how wide it stays as it is drawn out, slowed as it parts");
}

pub(super) fn spread(ctx: &mut Ctx) {
    close_up(ctx, slowed(ctx.phase()));
    ctx.say("how far it runs out along the bar, slowed as it parts");
}

pub(super) fn roundness(ctx: &mut Ctx) {
    close_up(ctx, slowed(ctx.phase()));
    ctx.say("the two drops it parts into, slowed as it parts");
}

pub(super) fn ripples(ctx: &mut Ctx) {
    close_up(ctx, ctx.phase());
    if ctx.c.animation.ripples.height == 0.0 {
        ctx.say("the drop falls back into a still bar");
    } else {
        ctx.say("waves run apart from where the drop falls back");
    }
}

pub(super) fn recoil(ctx: &mut Ctx) {
    close_up(ctx, ctx.phase());
    ctx.say("the bar's edge springs as the liquid lets go");
}

// ── The panel, whole ─────────────────────────────────────────────────────────

/// How a panel behaves: everything of it at once.
pub(super) fn panel(ctx: &mut Ctx) {
    whole(ctx);
    let preset = presets::PANELS.which(&ctx.c.animation);
    ctx.say(match preset.map(|p| p.name) {
        Some("Stiff") => "keeps its shape, whatever pulls at it",
        Some("Putty") => "gives a lot, and goes back without a wobble",
        Some("Calm") => "gives to the liquid, and wobbles softly",
        Some("Rubber") => "gives, and snaps back with a quick wobble",
        Some("Jelly") => "gives a lot, and wobbles on for long",
        _ => "gives to the liquid, and wobbles as it stops",
    });
}

pub(super) fn shape(ctx: &mut Ctx) {
    whole(ctx);
    ctx.say(match ctx.c.animation.wobble.shape {
        PanelShape::Drop => "points at the bar, and hangs full and round",
        PanelShape::Round => "swells on every side",
        PanelShape::Bell => "narrow at the bar, and wide below",
        PanelShape::Waist => "is drawn long, and narrow in its middle",
        PanelShape::Arch => "bends toward the bar, its corners trailing",
    });
}

pub(super) fn deform(ctx: &mut Ctx) {
    whole(ctx);
    if ctx.c.animation.wobble.deform == 0.0 {
        ctx.say("keeps its shape as the liquid pulls at it");
    } else {
        ctx.say("bends to the liquid, and trails the hand");
    }
}

pub(super) fn wobble(ctx: &mut Ctx) {
    whole(ctx);
    if ctx.c.animation.wobble.amount == 0.0 {
        ctx.say("rigid as it moves");
    } else {
        ctx.say("stretches as it speeds, wobbles as it stops");
    }
}

pub(super) fn speed(ctx: &mut Ctx) {
    whole(ctx);
    ctx.say("how quickly it springs back, and wobbles");
}

pub(super) fn settling(ctx: &mut Ctx) {
    whole(ctx);
    ctx.say("how soon it comes to rest: low, it wobbles on");
}

// ── What the panel holds ─────────────────────────────────────────────────────

/// What the panel holds on its journey, so that it reads as a panel: the
/// traffic's, its title, the rates down and up, and a graph of the last
/// while that moves on with `p`, faded in by `shown` once it has grown
/// out, and stretched with it.
fn contents(ctx: &mut Ctx, [p0, p1]: [Point; 2], shown: f32, p: f32) {
    let (w, h) = (p1.x - p0.x, p1.y - p0.y);
    if shown <= 0.0 || w < 30.0 || h < 20.0 {
        return;
    }
    // One of the panel's pixels at its full size.
    let u = h / OFF.1;
    let pad = 16.0 * u;
    let (down, up) = (ctx.t.primary, ctx.t.secondary);
    let a = shown * ctx.fade;
    // Its text no smaller than can be read, however far the picture is
    // zoomed out, on lines that make room for it.
    let (title, rate) = ((11.0 * u).max(6.0), (17.0 * u).max(7.0));
    let mut y = p0.y + pad * 0.7;
    if h >= title + rate + 12.0 {
        y += title / 2.0;
        let at = Point::new(p0.x + pad, y);
        ctx.write(
            "Network",
            at,
            Align::Start,
            title,
            ctx.t.on_surface.alpha(0.55 * a),
        );
        let at = Point::new(p1.x - pad, y);
        ctx.write(
            "12 ms",
            at,
            Align::End,
            title,
            ctx.t.on_surface.alpha(0.4 * a),
        );
        y += title / 2.0 + 3.0 + rate / 2.0;
        let at = Point::new(p0.x + pad, y);
        ctx.write("↓ 2.4 MB/s", at, Align::Start, rate, down.alpha(a));
        let at = Point::new(p0.x + w / 2.0 + pad / 2.0, y);
        ctx.write("↑ 310 KB/s", at, Align::Start, rate, up.alpha(a));
        y += rate / 2.0 + 4.0;
    }
    let (g0, g1) = (y, p1.y - pad * 0.7);
    if g1 - g0 < 4.0 {
        return;
    }
    let n = 30;
    let step = (w - 2.0 * pad) / n as f32;
    let col = (step - 1.0).max(1.0);
    for k in 0..n {
        let f = k as f32 * 0.55 + p * 2.5;
        let d = 0.15 + 0.8 * (0.5 + 0.5 * f.sin()).powi(2);
        let u_ = 0.08 + 0.3 * (0.5 + 0.5 * (f * 1.7 + 1.0).cos());
        let x = p0.x + pad + k as f32 * step;
        let top = g1 - (g1 - g0) * d;
        ctx.rect((x, top), (x + col, g1), down.alpha(0.55 * a));
        let top = g1 - (g1 - g0) * u_;
        ctx.rect((x, top), (x + col, g1), up.alpha(0.75 * a));
    }
}
