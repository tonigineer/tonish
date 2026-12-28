//! The card as one liquid with the edge, from its pose.

use engine::Side;
use renderer::shapes::{Bulge, Form, Give, Meniscus, Wave};
use renderer::{Fillet, Liquid, Point, Rgba, RoundedRect, Scene, Shape};

use super::edge::Bar;
use super::pose::{BREAKS, GRIP, GRIP_IN, nearing, wet};
use super::{Dock, Edge, Pose};
use crate::config::{self, Animation, Config, Ripples};
use crate::hang::{self, Edges, Line, Place, Pulse};
use crate::motion::smoothstep;
use crate::theme::Theme;

/// What the settings make of every card: its corners, the line round it,
/// its shadow, how its liquid and the waves it leaves look, and what it gives
/// into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Before they are fitted to a card's depth.
    pub edges: Edges,
    pub shadow: config::Shadow,
    /// How long the liquid between a card and its edge holds its width, as
    /// `held` in `pose.rs` has it.
    pub thickness: f32,
    pub liquid: config::Liquid,
    pub ripples: Ripples,
    /// What a card gives into.
    pub form: Form,
}

impl Look {
    /// The waves are `anim`'s, the motion played, rather than
    /// `c.animation`'s: the game mode may play the settings' springs faster
    /// or not at all.
    pub fn new(c: &Config, anim: &Animation) -> Self {
        Self {
            edges: Edges {
                radii: c.panel.radius,
                inverse_radius: c.panel.inverse_radius,
                border: c.border,
                border_color: c.border_color,
                glow: c.border_glow,
                gradient: c.border_gradient,
                pulse: Pulse::of(&c.border_pulse),
                reach: c.line_reach(),
            },
            shadow: c.shadow,
            thickness: anim.detaching.thickness,
            liquid: anim.liquid,
            ripples: anim.ripples,
            form: anim.wobble.shape.form(),
        }
    }

    /// Fitted to a card of `size` hanging on `side` of its edge.
    pub fn edges(&self, side: Side, size: (f32, f32)) -> Edges {
        let pose = Pose::hanging(0.0, size, side);
        self.edges.fit(pose.depth(side), side)
    }

    /// Where a card of `size` may hang from `edge`: its middle far enough in
    /// from the ends of the straight edge for its concave corners. Empty,
    /// with its end before its start, if the card is too long for that.
    pub fn dock(&self, edge: Edge, size: (f32, f32)) -> Dock {
        // Its line lies beside what it holds, and its concave corners curve
        // out of the line's outside.
        let e = self.edges(edge.side, size).outside();
        let room = e.inverse_radius + e.border;
        let half = Pose::hanging(0.0, size, edge.side).length(edge.side) / 2.0;
        Dock {
            edge,
            range: (edge.straight.0 + room + half, edge.straight.1 - room - half),
            corners: [None, None],
            island: false,
        }
    }

    /// As [`Look::dock`], from the bar, which `bar` describes where the
    /// card's surface draws it. A card too long for it hangs from the bar's
    /// middle, and where it is longer than the bar, the bar becomes it, as
    /// [`Dock::island`] has it.
    pub fn bar_dock(&self, edge: Edge, size: (f32, f32), bar: Option<Bar>) -> Dock {
        let edge = Edge { bar, ..edge };
        let dock = self.dock(edge, size);
        let Some(s) = bar.filter(|_| dock.range.0 > dock.range.1) else {
            return Dock {
                range: (dock.range.0, dock.range.1.max(dock.range.0)),
                ..dock
            };
        };
        // The bar's ends are its line's outside, and so are the card's.
        let e = self.edges(edge.side, size).outside();
        let ri = e.inverse_radius;
        let half = Pose::hanging(0.0, size, edge.side).length(edge.side) / 2.0 + e.border;
        let middle = (s.ends.0 + s.ends.1) / 2.0;
        let past = s.overhang(2.0 * half);
        // Longer than the bar, the card stretches it to its own length as it
        // lets go of being its island. Shorter, it squares off the bar's
        // corners, as far as its concave corners need, so that from a card
        // that just fits to one as long as the bar, the corners square off a
        // little at a time.
        let straight = if past > 0.0 {
            (middle - half, middle + half)
        } else {
            let square = |r: f32| (-past - ri).clamp(0.0, r);
            (
                s.ends.0 + square(s.rounded.0),
                s.ends.1 - square(s.rounded.1),
            )
        };
        Dock {
            edge: Edge { straight, ..edge },
            range: (middle, middle),
            corners: [None, None],
            island: past > 0.0,
        }
    }
}

// ── The liquid ───────────────────────────────────────────────────────────────

/// How far either side of its middle a drop's tip is rounded off once it has
/// sunk back, for each pixel the bridge was wide at its foot as it parted, at
/// a roundness of 1: wide enough that it goes down as a swell rather than as
/// a spike.
const BLUNT: f32 = 1.7;

/// How much further the liquid reaches along its edge, past the card's
/// concave corners, for each pixel of the gap, at a spread of 1.
const SPREADS: f32 = 0.8;

/// How far past its card's sides the liquid reaches over a gap of `gap`, from
/// concave corners of `curve`, for [`Span::flare`].
pub(crate) fn flare(curve: f32, gap: f32, l: &config::Liquid) -> f32 {
    curve + SPREADS * l.spread * gap
}

/// The waves the card leaves on the edge, `t` seconds after they
/// started, as on water after a drop falls in: from one swell where it fell
/// they run apart as far as they reach, on a critically damped spring that is
/// all but there by the end, fast at first and slowing. They rise and die away
/// without a step in how fast, and are at their highest, `height`, a third of
/// the way out, by when the swell has split.
pub(crate) fn wave(center: f32, t: f32, r: &Ripples) -> Option<Wave> {
    if t >= r.duration {
        return None;
    }
    let w = 6.64 / r.duration * t;
    let p = 1.0 - (1.0 + w) * (-w).exp();
    Some(Wave {
        center,
        amplitude: r.height * 6.75 * p * (1.0 - p).powi(2),
        reach: r.reach * p,
    })
}

/// The liquid between a card's side and its edge at one moment, which
/// [`Span::meniscus`] turns into the circles it is bounded by.
pub(crate) struct Span {
    /// Half the card's length along the edge, and the radius of its corners
    /// at the edge.
    pub half: f32,
    pub round: f32,
    /// How far its side is out of the edge, below 0 for one still in it.
    pub gap: f32,
    /// How far the concave corners reach past the card's sides, while the
    /// liquid is as wide as the card.
    pub flare: f32,
    /// How far the edge runs on from the liquid's middle, to the nearer end.
    pub room: f32,
    /// As [`Pose::bond`], [`Pose::parted`], [`Pose::foot`] and
    /// [`Pose::lean`], and the card's middle along the edge.
    pub bond: f32,
    pub parted: f32,
    pub foot: f32,
    pub lean: f32,
    pub head: f32,
    /// How blunt the drops' tips are, as [`config::Liquid::roundness`].
    pub blunt: f32,
}

/// How much of the card's straight side the drop on it may take up: over a
/// wider gap, the bridge and its drops are longer than wide.
const FOOTING: f32 = 0.85;

/// How much of the way between the circles' middles the bridge keeps at its
/// thinnest, as wide as the card.
const WAIST: f32 = 0.25;

/// How much rounder than its own the card's corners at the edge become as it
/// is drawn off, for each pixel of the gap, and at the most: liquid on its way
/// into a bridge has no sharp shoulders.
const SHOULDERS: (f32, f32) = (0.25, 16.0);
/// How far past flat a card whose shape swells may be pressed in, as a share of
/// its shorter side.
const HOLLOW: f32 = 0.03;

impl Span {
    /// Where the circles on either side of the liquid are, rolling in from
    /// the card's sides: at a bond of 1 each is the concave corner between
    /// the edge and the card's side, then it rolls round the card's corner
    /// and in under the card, as wide as the gap there, until the two meet.
    /// None where there is nothing to join, or a drop too low to show.
    pub fn meniscus(&self) -> Option<Meniscus> {
        let liquid = if self.bond >= 0.0 {
            self.bridge()
        } else {
            self.drops()
        }?;
        // Circles of no size bound nothing, and the distance divides by them:
        // with the card's side still in its edge and no room beside it, as on
        // a bar no longer than the card, or with no gap for a drop to stand
        // in, as under a card stretched as it springs back beside its edge.
        let sized = liquid.radii.x.min(liquid.radii.y).min(liquid.spread);
        (sized > 0.0 && liquid.rise > 0.0).then_some(liquid)
    }

    /// How far from its middle the circles are as the bridge parts, where they
    /// are as wide as `half` of the gap: as far as that, or where the card is
    /// too short for that, as far as it has room for.
    fn pinched(&self, half: f32) -> f32 {
        half.min(FOOTING * (self.half - self.round)).max(1.0)
    }

    /// How far it leans with the circles `spread` from its middle: only while
    /// they are under the card's straight side, since a leaning circle
    /// touches no corner.
    fn leaning(&self, spread: f32) -> f32 {
        let k = self.half - self.round;
        self.lean * smoothstep(k, 0.6 * k, spread)
    }

    fn bridge(&self) -> Option<Meniscus> {
        let (k, m) = (self.half - self.round, self.gap + self.round);
        let bond = self.bond.min(1.0);
        let full = (self.half + self.flare).min(self.room);
        let pinched = self.pinched(self.gap / 2.0);
        let spread = mix(pinched.min(full), full, bond);
        let beside = spread - self.half;
        // How much narrower than a circle, which fades as it widens, and the
        // widest that leaves a bridge between the two: where the liquid
        // hardly spreads, a short card's would meet long before it parts.
        let narrow = mix((pinched / (self.gap / 2.0).max(1.0)).min(1.0), 1.0, bond);
        let widest = spread * (1.0 - WAIST * bond);
        let (radii, turn) = if spread <= k {
            // Under the card's straight side.
            if self.gap <= 0.0 {
                return None;
            }
            let b = self.gap / 2.0;
            (Point::new((narrow * b).min(widest), b), 1.0)
        } else if beside >= m {
            (Point::new(beside, beside), 0.0)
        } else {
            // Round its corner, which a circle touches where this says, and
            // an ellipse where it finds it.
            let circle =
                ((spread - k).powi(2) + m * m - self.round.powi(2)) / (2.0 * (m + self.round));
            let a = (narrow * circle).min(widest).max(beside);
            if a > 0.9999 * circle {
                let turn = (m - circle) / (circle + self.round).max(1e-3);
                (Point::new(circle, circle), turn)
            } else if a < beside + 1e-3 {
                (Point::new(a, m), 0.0)
            } else {
                let (b, turn) = self.touch(spread, a);
                (Point::new(a, b), turn)
            }
        };
        let lean = self.leaning(spread);
        Some(Meniscus {
            foot: self.head - lean * self.gap.max(0.0),
            head: self.head,
            lean,
            // One in the edge still has no way to lean over.
            rise: self.gap.max(1.0),
            spread,
            radii,
            turn,
            tip: None,
        })
    }

    /// The ellipse `a` wide either side of `spread` that touches the edge and
    /// the card's corner: how high its middle is, and how steeply it faces
    /// the corner. From the corner's side to under it, the height at which an
    /// ellipse through that point touches the edge falls behind the one whose
    /// slope there is the corner's, and the two meet once.
    fn touch(&self, spread: f32, a: f32) -> (f32, f32) {
        let (k, m) = (self.half - self.round, self.gap + self.round);
        let at = |t: f32| {
            let across = (spread - k - self.round * t.cos()) / a;
            let flat = (1.0 - across * across).max(0.0).sqrt();
            let through = (m - self.round * t.sin()) / (1.0 + flat);
            (through, a * flat / (across * t.tan()).max(1e-6))
        };
        let (mut lo, mut hi) = (0.0, std::f32::consts::FRAC_PI_2);
        for _ in 0..24 {
            let t = (lo + hi) / 2.0;
            let (through, sloped) = at(t);
            if sloped > through {
                lo = t;
            } else {
                hi = t;
            }
        }
        (at(lo).0, lo.sin())
    }

    /// The bridge parted: what it leaves on either side, two drops that sink
    /// back and spread, whose tips surface tension rounds.
    fn drops(&self) -> Option<Meniscus> {
        let back = -self.bond;
        let half = self.parted.min(self.gap / 2.0);
        let pinched = self.pinched(half).min(self.room).max(1.0);
        // As much longer than wide as the bridge was, and round once they are
        // low. Seen so much shorter, its sides are circles.
        let long = mix((half / pinched).max(1.0), 1.0, back);
        let foot = (pinched * (1.0 + 0.5 * back))
            .min(self.half - self.round)
            .min(self.room)
            .max(1.0);
        let tip = BLUNT * self.blunt * pinched * back * (2.0 - back);
        // The circles touch the edge at the drop's foot, and are as steep at
        // its tip as it is high for its width there: all of a quarter as it
        // parts, and less at once, so that no thread stays.
        let spread = foot.hypot(tip);
        let across = spread - tip;
        let steep = (1.0 - back).powi(2);
        if steep * across * long < 0.1 {
            return None;
        }
        let side = across * (1.0 + steep * steep) / (2.0 * steep);
        let lean = self.leaning(pinched);
        Some(Meniscus {
            foot: self.foot + (self.lean - lean) * 2.0 * half,
            head: self.head,
            lean: lean * (1.0 - back),
            rise: self.gap,
            spread,
            radii: Point::new(side, side * long),
            turn: 0.0,
            tip: Some(tip),
        })
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// ── Drawing a card ───────────────────────────────────────────────────────────

/// The radii of a card off the edge: the corners at the edge, hidden in it
/// while the card hangs, round like the ones across from them.
fn free(side: Side, radii: [f32; 4]) -> [f32; 4] {
    let mut free = radii;
    for (near, far) in hang::near(side).into_iter().zip(hang::far(side)) {
        free[near] = radii[far];
    }
    free
}

/// The card, the liquid that joins it to its edge while it is pulled off and
/// the drops it leaves as it parts, the edge with its kick and waves, and
/// the grip, in the bar's colour and as one shape with the edge, with the
/// body of `bar`, the bar's edge, where it has one. Early in its opening the
/// card is narrow along the edge and reaches out like a drop leaving it, as
/// pleama-rs's cards do. Off a monitor, as in a picture of one, so that its
/// line has no gradient to lie in.
pub fn draw(
    scene: &mut Scene,
    edge: &Edge,
    bar: Option<&Edge>,
    look: &Look,
    card: &Pose,
    t: &Theme,
) {
    let mut layers = Layers::default();
    add(&mut layers, edge, bar, look, card, t, None);
    layers.draw(scene);
}

/// Several cards drawn on one surface, as the surface draws them: every
/// shadow and every glow, under them all, so that no card's shadow or glow
/// falls on another card, then every line, then every fill, so that where cards melt together, as
/// one docked to another, no card's line crosses another's fill, and then
/// every grip and pin, over them all.
#[derive(Default)]
pub struct Layers {
    shadows: Vec<Box<dyn Shape>>,
    glows: Vec<Box<dyn Shape>>,
    lines: Vec<Box<dyn Shape>>,
    fills: Vec<Box<dyn Shape>>,
    marks: Scene,
}

impl Layers {
    /// The whole shape of every card added, line and all, with the bars
    /// drawn with them, for what follows their outline.
    pub fn lines(&self) -> &[Box<dyn Shape>] {
        &self.lines
    }

    pub fn draw(self, scene: &mut Scene) {
        scene.shapes.extend(self.shadows);
        scene.shapes.extend(self.glows);
        scene.shapes.extend(self.lines);
        scene.shapes.extend(self.fills);
        scene.shapes.extend(self.marks.shapes);
    }
}

/// As [`draw`], into `layers`, among other cards. Two cards drawn with the
/// same `bar` would draw its body twice, the second's line over the first's
/// fill where the first melts into the bar: one card of those hanging from
/// a bar draws it, and its shadow. The bar's island draws it only as it
/// lets go into the bar and a card: it is the bar while it is one.
///
/// The card's shadow is cut to the monitor past the edge it hangs from, so
/// that none of it falls on what it hangs from, and the bar's falls whole,
/// as on the bar's own surface. Each is cast from the whole shape, line and
/// all, and where the two lie over each other, in the card's concave
/// corners at the bar, the shade is deeper. The glow round its line is cut
/// and cast the same way. The line's gradient is laid for a surface at
/// `place`.
pub fn add(
    layers: &mut Layers,
    edge: &Edge,
    bar: Option<&Edge>,
    look: &Look,
    card: &Pose,
    t: &Theme,
    place: Option<Place>,
) {
    let own = *edge;
    let Laid {
        edge,
        b,
        g,
        into,
        ends,
        straight,
        run,
        curve,
        shown,
        joined,
        near,
        far,
        card_box,
        island,
    } = laid(edge, look, card);
    let edge = &edge;
    // Into a corner, where two shapes make up the card, it stops giving.
    let give = {
        let gives = card.gives(&own);
        // What swells springs back no further than a little past flat: pressed
        // in as far as it was drawn out, its round sides would be hollow.
        let drawn = match card.drawn < 0.0 && look.form.rounds().1 > 0.0 {
            true => {
                let most = HOLLOW * card.size.0.min(card.size.1);
                -most * (-card.drawn / most).tanh()
            }
            false => card.drawn,
        };
        let g = Give {
            form: look.form,
            drawn: if card.drawn_by == own.side || !joined {
                drawn * gives
            } else {
                0.0
            },
            swing: card.swing * gives,
            sag: card.sag * gives,
            inset: 0.0,
        };
        (g.most() > 0.02 && island <= 0.0).then_some(g)
    };
    let card_box = match &give {
        Some(g) => card_box.fuller(edge.side, g),
        None => card_box,
    };
    // The edge kicked as the bridge breaks or joins, or as the card docks,
    // shows only as it springs out. The bar's island has nothing between it
    // and the bar to kick or set waves running.
    let height = card.bounce.max(0.0) * (1.0 - island);
    let bulge = (shown && height > 0.05).then_some(Bulge {
        center: card.foot,
        height,
    });
    let wave = (card.ripple.filter(|_| island < 1.0))
        .and_then(|(at, s)| wave(at, s, &look.ripples))
        .map(|w| Wave {
            amplitude: w.amplitude * (1.0 - island),
            ..w
        });
    // The edges across the bar's edge are no corners of what the island
    // hangs from, which runs on past them.
    let corners = if island >= 1.0 {
        [None, None]
    } else {
        card.corners
    };
    // The card's own corners at the edge, no wider than the straight edge
    // reaches past its sides. Toward a corner, the edge across cuts off what
    // would curve into nothing.
    let room = |end: f32, corner: Option<Edge>| corner.map_or(end.max(0.0), |_| f32::INFINITY);
    let space = room(ends.0 - straight.0, corners[0]).min(room(straight.1 - ends.1, corners[1]));
    // Come away from its edge, the card is joined to it by the liquid across
    // the gap instead, which starts out as those same corners. They reach
    // further as the gap opens, as liquid does that is drawn out.
    let pull = (card.across - card.depth(own.side) / 2.0).max(0.0) * (1.0 - island);
    let gap = card_box.across.0;
    let liquid = (shown && pull > 0.01).then(|| Span {
        half: (ends.1 - ends.0) / 2.0,
        round: card_box.radii[hang::near(edge.side)[0]]
            .max(card_box.radii[hang::near(edge.side)[1]]),
        gap,
        flare: flare(curve, pull, &look.liquid).min(space),
        room: room(card.foot - straight.0, corners[0])
            .min(room(straight.1 - card.foot, corners[1])),
        bond: card.bond,
        parted: card.parted,
        foot: card.foot,
        lean: card.lean,
        head: card.along,
        blunt: look.liquid.roundness,
    });
    let liquid = liquid.and_then(|s| s.meniscus());
    let blend = if pull > 0.01 { 0.0 } else { curve.min(space) };
    // Liquid takes each edge as straight up to where its straight part
    // ends, which leaves out the frame's body round the curve between two
    // edges: the card would melt toward the ends of the edges there, and
    // draw lines over that body. Reaching into a corner, it melts into both
    // edges as if they ran straight on to each other's line instead, and
    // the curve is drawn over what that leaves on the frame's side of it.
    let cornered =
        [0, 1].map(|end| joined && corners[end].is_some_and(|c| reaches(edge, &c, end, &card_box)));
    let extent = [0, 1].map(|end| match (cornered[end], corners[end]) {
        (true, Some(c)) => c.edge,
        _ => [straight.0, straight.1][end],
    });
    let joins: Vec<_> = (0..2)
        .filter(|_| joined)
        .filter_map(|end| {
            let c = corners[end]?;
            join(
                &c,
                edge,
                &card_box,
                card,
                look,
                (into, curve),
                cornered[end],
            )
        })
        .collect();

    let body = bar.and_then(|be| {
        let s = be.bar?;
        if *be != own {
            return Some((be, s, Body::of(&s, s.straight())));
        }
        // Letting go into the bar and a card, the bar stretches to the card
        // under it, and its back keeps the island's corners as far as it
        // still is one, so that nothing of the bar shows beside the island
        // as it starts to let go.
        (island < 1.0).then(|| {
            let body = Body::of(&s, run);
            let [n0, n1] = hang::near(own.side).map(|i| card_box.radii[i].min(s.thickness));
            let body = Body {
                back: (mix(body.back.0, n0, island), mix(body.back.1, n1, island)),
                blend: mix(body.blend, curve, island),
                ..body
            };
            (be, s, body)
        })
    });

    let layer = |pass: Pass, color: Rgba, shapes: &mut Vec<Box<dyn Shape>>| {
        let fill = pass == Pass::Fill;
        let inset = if fill { b } else { 0.0 };
        // What casts the shadow stops at the edge's line: the edge's side
        // behind it would cast a band along the edge beside the card.
        let deep = match pass {
            Pass::Fill => f32::INFINITY,
            Pass::Line => b,
            Pass::Shadow | Pass::Glow => 0.0,
        };
        let cast = matches!(pass, Pass::Shadow | Pass::Glow);
        if let Some((be, s, body)) = body.as_ref().filter(|_| !cast) {
            bar_pass(be, s, body, (inset, deep), fill, b, color, shapes);
        }
        // The fill's concave corners grow by the inset, but only where
        // there is room for a corner at all: where the edge's straight part
        // ends at the card's side, the round union would bulge the two out
        // over the line where they lie side by side.
        let shore = EdgeLiquid {
            edge,
            inset,
            blend: match pull > 0.01 {
                true => 0.0,
                false => blend + inset * smoothstep(0.0, 1.0, space),
            },
            straight: (extent[0], extent[1]),
            // What they cast is cast apart, below.
            wave: wave.filter(|_| !cast),
            bulge: bulge.filter(|_| !cast),
            corners: card.corners,
            deep,
            give,
        };
        if joined {
            // One shape: the card, the edge, and the liquid between them, as a
            // bridge or as the two drops it parts into.
            let reach = shore.reach(Some(&card_box), liquid.as_ref());
            shapes.push(Box::new(shore.liquid(&card_box, liquid, reach, color)));
            // And with each edge across a corner it is near.
            for j in &joins {
                let s = j.edge.straight;
                let shore = EdgeLiquid {
                    edge: &j.edge,
                    inset,
                    blend: match j.liquid {
                        Some(_) => 0.0,
                        None => curve + inset,
                    },
                    straight: match (j.cornered, j.corners) {
                        (true, [Some(own), _]) => (own.edge, s.1),
                        (true, [_, Some(own)]) => (s.0, own.edge),
                        _ => s,
                    },
                    wave: None,
                    bulge: None,
                    corners: j.corners,
                    deep,
                    give: None,
                };
                let reach = shore.reach(Some(&j.card), j.liquid.as_ref());
                shapes.push(Box::new(shore.liquid(&j.card, j.liquid, reach, color)));
            }
            if fill {
                for (end, (&reaches, c)) in cornered.iter().zip(corners).enumerate() {
                    if let (true, Some(c)) = (reaches, c) {
                        shapes.push(Box::new(frame_curve(edge, &c, end, b, color)));
                    }
                }
            }
        } else {
            // The card on its own, round on every side, and the edge
            // only where it moves.
            if shown {
                match give {
                    Some(g) => shapes.push(Box::new(card_box.soft(
                        edge,
                        card.drawn_by,
                        inset,
                        g,
                        color,
                    ))),
                    None => shapes.push(Box::new(card_box.rounded(edge, inset, color))),
                }
            }
            if let Some(moving) = shore.alone((card.along, -into), color) {
                shapes.push(Box::new(moving));
            }
        }
    };
    if look.shadow.casts() {
        let shadow = look.shadow;
        let (offset, softness, color) = (shadow.offset(), shadow.softness, shadow.color());
        if let Some((be, s, body)) = body.as_ref().filter(|(_, s, _)| s.casts) {
            (layers.shadows).push(bar_shadow(be, s, body, &shadow));
        }
        let mut cast = Vec::new();
        layer(Pass::Shadow, color, &mut cast);
        // Off its edge, the card's shadow fades out toward it: the liquid
        // runs out along the edge, and its shade there would lie over the
        // bar's own, or beside a frame that casts none, and go at once with
        // the last of the drop.
        let off = |gap: f32| softness * smoothstep(0.0, softness, gap);
        let own = edge.beyond(off(pull));
        // And toward each edge across a corner it is joined to, the whole
        // of it, the card's own shade too: the popup lies over the frame's
        // tiles, and what a card against the frame's side cast past that
        // side would darken the frame beside it, as a line down the card.
        let lit = (joins.iter()).fold(own, |w, j| w.within(j.edge.beyond(off(j.card.across.0))));
        (layers.shadows).extend(cast.into_iter().map(|shape| {
            Box::new(shape.shadow(offset, softness, color).clip(lit)) as Box<dyn Shape>
        }));
        let moving = EdgeLiquid {
            edge,
            inset: 0.0,
            blend: 0.0,
            straight: (extent[0], extent[1]),
            wave,
            bulge,
            corners: card.corners,
            deep: 0.0,
            give: None,
        };
        (layers.shadows).extend(moving.alone((card.along, -into), color).map(|shape| {
            let window = edge.beyond(softness);
            Box::new(shape.shadow(offset, softness, color).clip(window)) as Box<dyn Shape>
        }));
    }
    let line = look.edges.line(t, place);
    if let Some(glow) = look.edges.glow(t, place) {
        if let Some((be, s, body)) = body.as_ref().filter(|(_, s, _)| s.casts) {
            let whole = bar_body(be, s, body, 0.0, f32::INFINITY, false, glow.line.color);
            layers.glows.push(glow.round(whole));
        }
        let mut round = Vec::new();
        layer(Pass::Glow, glow.line.color, &mut round);
        // Cut at its edge as its shadow is, but square: what it hangs from
        // glows along that edge itself.
        let lit = (joins.iter()).fold(edge.beyond(0.0), |w, j| w.within(j.edge.beyond(0.0)));
        (layers.glows).extend((round.into_iter()).map(|shape| glow.round(shape.clip(lit))));
    }
    if b > 0.0 {
        let from = layers.lines.len();
        layer(Pass::Line, line.color, &mut layers.lines);
        line.over(&mut layers.lines, from);
    }
    layer(Pass::Fill, t.surface, &mut layers.fills);

    // The grip, along the middle of the card's top as it shows, out of
    // the edge it hangs from, once it is open.
    let fade = smoothstep(0.7, 1.0, g) * card.handle;
    if fade > 0.0 {
        let top = near.max(0.0);
        // Letting go, the island hangs from the bar's edge, and its top is
        // still where the island's was as far as it is one.
        let back = match island < 1.0 {
            true => -own.behind(),
            false => 0.0,
        };
        // Below the bar's row an island holds, with the bar's widgets on it.
        let top = mix(top, back, island) + card.row;
        let [p0, p1] = edge.rect((ends.0, top), (ends.1, far));
        // It moves with the middle of the side it is at.
        let drawn = give.map_or(0.0, |g| match (card.drawn_by, g.form.lifts()) {
            (Side::Below, (near, _)) => -near * g.drawn,
            (Side::Above, (_, far)) => far * g.drawn,
            _ => 0.0,
        });
        let (x, y) = ((p0.x + p1.x) / 2.0, p0.y + GRIP_IN + drawn);
        let scene = &mut layers.marks;
        scene.push(RoundedRect {
            p0: Point::new(x - GRIP.0 / 2.0, y - GRIP.1 / 2.0),
            p1: Point::new(x + GRIP.0 / 2.0, y + GRIP.1 / 2.0),
            radii: [GRIP.1 / 2.0; 4],
            color: t.on_surface.alpha(fade * (0.25 + 0.35 * card.grip)),
        });
    }
}

/// What a pass over a card's shapes draws: its line, the whole shape in the
/// line's colour; its fill, a border in; or the whole shape again, which its
/// shadow is cast from and its glow lies round, without the frame's curves,
/// which cast none and glow with the frame.
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Line,
    Fill,
    Shadow,
    Glow,
}

// ── Laying a card out ────────────────────────────────────────────────────────

/// What a card's shape is worked out from at one moment: the edge it is
/// drawn from, its corners and line, how far it has grown and come off its
/// edge, and its box along and across that edge, which [`add`] draws and
/// [`drawn_box`] gives the shell.
struct Laid {
    /// What it hangs from: wholly the bar's island, what the bar hangs
    /// from, or where the bar's back was if it floats, and else its own edge.
    edge: Edge,
    b: f32,
    g: f32,
    into: f32,
    ends: (f32, f32),
    straight: (f32, f32),
    /// As `straight`, on the bar's edge, as far as the card stretches the
    /// bar, which the bar's body runs along.
    run: (f32, f32),
    /// The radius of its concave corners at its edge as it grows.
    curve: f32,
    shown: bool,
    /// Whether it is one shape with its edge: hanging from it, or with any
    /// liquid between the two.
    joined: bool,
    near: f32,
    far: f32,
    card_box: Blob,
    /// How far it is the bar's island, as [`Pose::island`] has it, where
    /// its edge is a bar's, and 0 elsewhere.
    island: f32,
}

/// The card's box on the monitor as it is drawn now, out of `edge` as far
/// as it has grown, rather than its box at rest: what hangs beside it, as
/// the sound's indicator does beside the power menu, moves with it as it
/// opens and folds. Pulled a little off the edge, it still reaches back to it,
/// with the liquid between the two, as long as that is as wide as the card.
pub(crate) fn drawn_box(edge: &Edge, look: &Look, card: &Pose) -> [Point; 2] {
    let mut laid = laid(edge, look, card);
    let near = &mut laid.card_box.across.0;
    let filled = smoothstep(0.6, 1.0, card.bond);
    *near = mix(*near, near.min(-laid.into), filled);
    laid.card_box.rect(&laid.edge)
}

fn laid(edge: &Edge, look: &Look, card: &Pose) -> Laid {
    let side = edge.side;
    // Its line lies outside what it holds, which `Pose::rect` is, so its
    // shape is what it holds grown by the line, with the corners
    // `Edges::outside` gives that, and its fill a border in.
    let e = look.edges(side, card.size).outside();
    let b = e.border;
    let g = card.grow.max(0.0);
    let det = card.detached(side);
    // Deep enough into the edge that its corners there hide in it, and that
    // its fill, a border's width in, reaches past the edge's line, which
    // only a concave corner would bridge otherwise, and a card exactly as
    // long as the edge runs straight has none.
    let into = e.radii.iter().fold(b, |m, &r| m.max(r)) + b + 1.0;
    // Along, its line at either end, and across, what it holds, which its
    // line goes round once it is laid out.
    let (l, a) = (card.length(side) + 2.0 * b, card.depth(side));
    let bell = 4.0 * g.min(1.0) * (1.0 - g.min(1.0));
    let (sa, sc) = card.stretch;
    // As the bar's island, it is the bar grown into the card: it hangs from
    // what the bar hangs from, where the bar was, as a card hangs from the
    // frame, or floats where the bar floats, and its box, its corners and
    // its concave corners go from the bar's to its own by `g`, as far past
    // them as `g` bounces past 1. Drawn so, it is a shape of its own,
    // whichever card draws the bar's body, and nothing of the bar is left
    // once it is open.
    let island = edge.bar.filter(|_| card.island > 0.0);
    let k = island.map_or(0.0, |_| card.island);
    let from = island.map_or(0.0, |s| s.behind());
    // Letting go, it hangs from the bar's edge, under the bar's body, which
    // curves out into the frame as the island did. Hung from an edge part
    // of the way to the frame instead, that edge would run on past its
    // sides, over nothing, as a notch beside its corners and a line past the
    // bar's ends.
    let whole = island.filter(|_| k >= 1.0);
    // The frame leaves the band behind the bar to the bar's surface, which
    // draws it, and on the popup to the bar's body, which the whole island
    // leaves out: the island's fill reaches back over the band instead, as
    // far as the bar's body would.
    let hung = match whole {
        Some(s) => Edge {
            overlap: s.thickness + 2.0 - from,
            ..edge.moved(-from)
        },
        None => *edge,
    };

    let length = l
        * (0.3 + 0.7 * smoothstep(0.0, 0.9, g))
        * (1.0 + (g - 1.0).max(0.0) * 0.5)
        * (1.0 + sa - 0.5 * sc);
    let length = match island {
        Some(s) => {
            let bar = s.ends.1 - s.ends.0;
            mix(length, (bar + (l - bar) * g) * (1.0 + sa - 0.5 * sc), k)
        }
        None => length,
    };
    let ends = (card.along - length / 2.0, card.along + length / 2.0);
    // A bar too short for the card stretches out with it as it widens past
    // where its concave corners need more of the bar's edge than there is,
    // as far as it has widened toward its full length, which leaves those
    // corners room to shrink to nothing at the card's sides; and draws back
    // as it narrows, or as the card leaves the bar.
    let leave = (2.5 * det).min(1.0);
    let stretch = match edge.bar {
        Some(s) => {
            let ri = e.inverse_radius;
            let bar = s.straight();
            // Toward the dock of the bar's island, which runs along all of the
            // card the island grows to, the card's full length is the dock's:
            // by its length now, a card going there from one that just fits
            // the bar would stretch the bar out to the island's sides at once,
            // past the card's own.
            let island_dock = edge.straight.1 - edge.straight.0 > bar.1 - bar.0;
            let span = match island_dock {
                true => l.max(edge.straight.1 - edge.straight.0),
                false => l,
            };
            let full = ((span + 2.0 * ri - (bar.1 - bar.0)) / 2.0).max(1.0);
            let reach = (ends.1 + ri - bar.1).max(bar.0 - ends.0 + ri);
            let k = (reach / full).clamp(0.0, 1.0) * (1.0 - leave);
            let straight = (
                mix(bar.0, edge.straight.0, k),
                mix(bar.1, edge.straight.1, k),
            );
            // Stretched, its ends follow the card's sides out as far as the
            // card overshoots, so that the two keep one side, rather than
            // the card's sticking out below the bar's.
            if edge.straight == bar {
                straight
            } else {
                let w = 1.0 - leave;
                (
                    straight.0.min(mix(straight.0, ends.0, w)),
                    straight.1.max(mix(straight.1, ends.1, w)),
                )
            }
        }
        None => edge.straight,
    };
    let curve = e.inverse_radius * smoothstep(0.0, 0.3, g);
    let curve = match island {
        Some(s) => {
            let hangs = (s.hangs).map_or(0.0, |(_, r)| mix(r, e.inverse_radius, g.min(1.0)));
            mix(curve, hangs, k)
        }
        None => curve,
    };
    // Taken before it has grown out, or folding before it is wholly the
    // island again, the island has the bar's edge run between its sides,
    // short of the bar's corners until it is out past them: stretched as to
    // any card, the bar would stick out beside it, and be left with square
    // corners once it had folded.
    let run = island.map_or(stretch, |s| {
        let out = ((card.across + a / 2.0 - from) * g).max(0.0);
        let corner = |r: f32| r * smoothstep(r, 0.0, out);
        let w = smoothstep(0.0, 0.25, k) * smoothstep(1.0, 0.9, g) * (1.0 - leave);
        (
            mix(stretch.0, ends.0 + corner(s.rounded.0), w),
            mix(stretch.1, ends.1 - corner(s.rounded.1), w),
        )
    });
    // What the island hangs from runs on past its sides as far as its
    // concave corners need, and no further, where the frame's own line
    // takes over.
    let straight = match whole {
        Some(_) => (ends.0 - curve, ends.1 + curve),
        None => run,
    };
    // Across: hanging, from inside the edge out to the card's far side,
    // grown out of the edge by `g`; free, its own box, grown about its
    // middle. In between, its near side slides from one to the other. Past
    // an end of the straight edge it is its own box at once, round at its
    // corners there: the part of it in the edge's row past its end would be
    // cut off square. Toward a corner, the edge across clips it and melts
    // it in instead, however far it stretches into it: lifted out of its own
    // edge there, it would bare that edge's line.
    let past = |end: f32, corner: Option<Edge>| corner.map_or(end, |_| f32::NEG_INFINITY);
    let over =
        past(stretch.0 - ends.0, card.corners[0]).max(past(ends.1 - stretch.1, card.corners[1]));
    let mut radii = free(side, e.radii);
    if let Some(s) = island {
        // From the bar's corners to its own, of which what it hangs from
        // hides those on the bar's back.
        let ([f0, f1], [n0, n1]) = (hang::far(side), hang::near(side));
        let back = s.hangs.map_or(s.back, |_| (radii[n0], radii[n1]));
        let g = g.min(1.0);
        for (i, r) in [
            (f0, s.rounded.0),
            (f1, s.rounded.1),
            (n0, back.0),
            (n1, back.1),
        ] {
            radii[i] = mix(radii[i], mix(r, radii[i], g), k);
        }
    }
    // The island is the bar from its start, which is never a sliver.
    let shown = g >= 0.002 || k > 0.0;
    // Floating, the island hangs from nothing to be joined to.
    let floats = whole.is_some_and(|s| s.hangs.is_none());
    let joined = shown && card.bond > -0.999 && !floats;
    // Come away from its edge, its side there rises out of it over the first
    // pixels of the way, inside the liquid, which fills the gap. Let go of, it
    // grows and folds about its own middle.
    let own_near = card.across - a / 2.0 * g;
    let off = smoothstep(0.0, 8.0, over);
    let own = (det / BREAKS)
        .min(1.0)
        .max((-card.bond).clamp(0.0, 1.0))
        .max(off);
    let pull = card.across - a / 2.0;
    let risen = mix(-into, pull, smoothstep(0.0, into, pull));
    let held_near = -into + (risen + into) * g.min(1.0);
    let hang_far = -into + (card.across + a / 2.0 + into) * g + card.landing.max(0.0);
    let near = mix(held_near, own_near, own);
    let far = mix(hang_far, card.across + a / 2.0 * g, own);
    // Out of what the island hangs from, as far as the bar is deep below it
    // at its start, so that at its start it is the bar, and as deep as the
    // card once open, so that what it holds fills the bar's place.
    let (near, far) = match island {
        Some(s) => {
            let deep = mix(from, card.across + a / 2.0, g) + card.landing.max(0.0);
            let back = s.hangs.map_or(0.0, |_| into);
            (mix(near, -from - back, k), mix(far, deep - from, k))
        }
        None => (near, far),
    };
    // Across from what it hangs from, which lies `from` behind the bar's
    // edge once it is wholly the island.
    let by = whole.map_or(0.0, |_| from);
    let (near, far) = (near + by, far + by);
    // Squashed and stretched about its middle while free, and while it
    // hangs, about its side in the edge, which stays there, its far side
    // moving as far as before: lifted out of the edge, the side would bare
    // the edge's line beside it where no concave corner bridges the gap,
    // as toward a corner, past where the edge runs straight.
    let squash = 1.0 + sc - 0.5 * sa - 0.06 * bell;
    let anchor = mix(near, (near + far) / 2.0, own);
    let squash = mix(1.0 + (squash - 1.0) / 2.0, squash, own);
    // Its line round what it holds, on its far side no wider than it is
    // out of the edge, so that nothing shows past the bar's line before it
    // has depth. The bar's island starts as the bar's shape, line and all,
    // out of what the bar hangs from, and so has no line of its own on its
    // near side.
    let (from_near, to_far) = (
        anchor + (near - anchor) * squash,
        anchor + (far - anchor) * squash,
    );
    let line_far = (to_far - by).clamp(0.0, b);
    if island.is_none() {
        let room = (length.min(to_far - from_near) / 3.0).max(0.0);
        let more =
            (SHOULDERS.0 * from_near).clamp(0.0, SHOULDERS.1) * smoothstep(-1.0, 0.0, card.bond);
        for i in hang::near(side) {
            radii[i] = (radii[i] + more).min(room.max(radii[i]));
        }
    }
    let card_box = Blob {
        along: ends,
        across: (from_near - b * (1.0 - k), to_far + line_far),
        radii,
    };
    Laid {
        edge: hung,
        b,
        g,
        into,
        ends,
        straight,
        run,
        curve,
        shown,
        joined,
        near,
        far,
        card_box,
        island: k,
    }
}

// ── The frame and the bar ────────────────────────────────────────────────────

/// The square of the curve the frame turns in between `edge` and `c` across
/// its `end`, 0 at its start: as far along `edge` from `c` as the curve's
/// radius, which is how far that end of `edge`'s straight part is from
/// `c`, and the sign of the way from `c` into it.
fn square(edge: &Edge, c: &Edge, end: usize) -> Option<(f32, f32)> {
    let (r, toward) = if end == 0 {
        (edge.straight.0 - c.edge, 1.0)
    } else {
        (c.edge - edge.straight.1, -1.0)
    };
    (r > 0.0).then_some((r, toward))
}

/// Whether `card` on `edge` reaches into the square of the curve between it
/// and `c`.
fn reaches(edge: &Edge, c: &Edge, end: usize, card: &Blob) -> bool {
    square(edge, c, end).is_some_and(|(r, toward)| {
        let far = c.edge + toward * r;
        let (lo, hi) = (c.edge.min(far), c.edge.max(far));
        card.along.1 >= lo && card.along.0 <= hi && card.across.0 <= r
    })
}

/// The frame's body round its curve between `edge` and `c`, inside its line
/// `border` wide, out over both edges' lines as far as the card reaches over
/// them, which covers whatever the card draws there.
fn frame_curve(edge: &Edge, c: &Edge, end: usize, border: f32, color: Rgba) -> Fillet {
    let (r, toward) = square(edge, c, end).unwrap_or((0.0, 1.0));
    let far = c.edge + toward * r;
    let [p0, p1] = edge.rect((c.edge - toward * c.overlap, -edge.overlap), (far, r));
    Fillet {
        p0,
        p1,
        center: edge.at(far, r),
        r: r + border,
        color,
    }
}

/// The bar's body as it is drawn: along the edge, its ends and the radii of
/// its corners there, on the edge and on its back, and the radius of the
/// concave corners its back curves out into what it hangs from with.
#[derive(Clone, Copy)]
struct Body {
    ends: (f32, f32),
    rounded: (f32, f32),
    back: (f32, f32),
    blend: f32,
}

impl Body {
    /// The bar `s` with its edge running straight along `straight`, or
    /// further where it reaches toward the edges across its ends
    /// ([`Bar::reach`]): past an end of the bar's own, it runs on to there,
    /// square at its corner on the edge, and short of one, rounds that corner
    /// only as far as it leaves room for, so that the card's side and its
    /// concave corner run on from the bar's.
    fn of(s: &Bar, straight: (f32, f32)) -> Self {
        let straight = (
            straight.0.min(s.straight().0 - s.reach.0),
            straight.1.max(s.straight().1 + s.reach.1),
        );
        Body {
            ends: (straight.0.min(s.ends.0), straight.1.max(s.ends.1)),
            rounded: (
                (straight.0 - s.ends.0).clamp(0.0, s.rounded.0),
                (s.ends.1 - straight.1).clamp(0.0, s.rounded.1),
            ),
            back: s.back,
            blend: s.hangs.map_or(0.0, |(_, r)| r),
        }
    }
}

/// The bar `s`, whose edge is `edge`, as `body` has it. Its back curves out
/// into what it hangs from, or is rounded as its own corners there are. The
/// layer `inset` in, no further into what it hangs from and the edges
/// across its ends than `deep`, as [`EdgeLiquid::deep`] has it, and with
/// `only`, no further along than its ends, where its curves have a colour
/// of their own.
fn bar_body(
    edge: &Edge,
    s: &Bar,
    body: &Body,
    inset: f32,
    deep: f32,
    only: bool,
    color: Rgba,
) -> Liquid {
    let Body {
        ends,
        rounded,
        back: back_radii,
        blend,
    } = *body;
    let t = s.thickness;
    // Hanging, out past what it hangs from, where its corners hide.
    let (back, back_radii) = match s.hangs {
        Some(_) => (-t - 2.0, (0.0, 0.0)),
        None => (-t - s.past + inset, back_radii),
    };
    let curve = blend + 1.0;
    // An end that runs on to the edge across runs on into it over its last
    // pixels, past that edge's line, and is cut off where the line ends:
    // the bar, that edge and the card in the corner are one there, with no
    // line between them, and neither the end's own line nor its concave
    // corner, which would curve out of the edge, shows beside it.
    let line = edge.overlap;
    let into = |end: f32, side: Option<(f32, f32)>| {
        side.map_or(0.0, |(x, _)| {
            (2.0 * line + 1.0) * smoothstep(curve, 0.0, (end - x).abs())
        })
    };
    let boxed = (
        ends.0 - into(ends.0, s.sides[0]),
        ends.1 + into(ends.1, s.sides[1]),
    );
    // An island's corners may be rounder than half the bar, which its box is
    // deep enough for out past the edge, where the bounds cut it off.
    let deeper = (2.0 * back_radii.0.max(back_radii.1) - t).max(0.0);
    let [p0, p1] = edge.rect((boxed.0 + inset, back), (boxed.1 - inset, deeper - inset));
    // Across the edge from the card, its corners on the edge are those
    // `far` gives for a box on the card's side, and its back's are `near`'s.
    let ([f0, f1], [n0, n1]) = (hang::far(edge.side), hang::near(edge.side));
    let mut radii = [0.0; 4];
    for (i, r) in [
        (f0, rounded.0),
        (f1, rounded.1),
        (n0, back_radii.0),
        (n1, back_radii.1),
    ] {
        radii[i] = (r - inset).max(0.0);
    }
    let (normal, offset, blend, from) = match s.hangs {
        Some((from, _)) => {
            let (normal, offset) = edge.moved(-from).edge();
            (normal, offset - inset, blend + inset, from)
        }
        None => (edge.edge().0, -1e6, 0.0, t),
    };
    // Its own colour over the edge's line too, as a card's in the corner.
    let (lo, hi) = match only {
        true => boxed,
        false => (ends.0 - curve, ends.1 + curve),
    };
    let lo = s.sides[0].map_or(lo, |(x, _)| lo.max(x - deep.min(line)));
    let hi = s.sides[1].map_or(hi, |(x, _)| hi.min(x + deep.min(line)));
    // Hanging, the line goes no further into what the bar hangs from than
    // that edge's own line: further, it would lie under the fill there, the
    // two cut off where the bounds end along it, and the line's antialiased
    // end would show through the fill's as a short line across the frame, at
    // a scale such as 1.25 on a monitor at scale 2.
    let back_bound = (-from - deep).max(-t - 1.0);
    let bounds = edge.rect((lo, back_bound), (hi, 1.0));
    Liquid {
        p0,
        p1,
        radii,
        normal,
        offset,
        blend,
        wave: None,
        bulge: None,
        meniscus: None,
        extent: Liquid::ENDLESS,
        give: None,
        bounds: edge.clip(bounds),
        color,
    }
}

/// The frame's body round its curves into the edges across the bar's ends,
/// inside its line `border` wide, where the bar `s`, as `body` has it, comes
/// near enough to draw there. Without it, as its end runs on toward an edge
/// across, short of it, the line of its concave corner into what it hangs
/// from would run on straight over the frame's curve, and its own end's line
/// would lie in the frame's side, since the frame, drawn under the card's
/// surface, covers neither.
fn bar_curves(edge: &Edge, s: &Bar, body: &Body, border: f32) -> Vec<Fillet> {
    let (Some((from, _)), Some(color)) = (s.hangs, s.curves) else {
        return Vec::new();
    };
    let reach = body.blend + 1.0;
    let ends = [body.ends.0 - reach, body.ends.1 + reach];
    (0..2)
        .filter_map(|end| {
            let (x, r) = s.sides[end].filter(|&(_, r)| r > 0.0)?;
            let toward = if end == 0 { 1.0 } else { -1.0 };
            let far = x + toward * r;
            ((ends[end] - far) * toward <= 0.0).then(|| {
                let [p0, p1] = edge.rect(
                    (x - toward * edge.overlap, -from - edge.overlap),
                    (far, r - from),
                );
                Fillet {
                    p0,
                    p1,
                    center: edge.at(far, r - from),
                    r: r + border,
                    color,
                }
            })
        })
        .collect()
}

/// The bar's body as [`bar_shapes`] gives it, in the order a surface lays
/// them: every shadow under every line, and every line under every fill.
pub(crate) struct BarShapes {
    pub shadow: Option<Box<dyn Shape>>,
    pub line: Vec<Box<dyn Shape>>,
    pub fill: Vec<Box<dyn Shape>>,
}

/// The bar that `edge` describes, its ends along the edge at `ends` and
/// the corners there on the edge rounded `rounded`, as something other
/// than a card draws it in the bar's place on a surface of its own: the
/// notifications' column, which grows the bar into itself as a card's
/// island does. Its line is `line` wide in `outline`, and its shadow is
/// the one it casts on its own surface. None where `edge` describes no
/// bar.
pub(crate) fn bar_shapes(
    edge: &Edge,
    (ends, rounded): ((f32, f32), (f32, f32)),
    line: f32,
    shadow: &config::Shadow,
    fill: Rgba,
    outline: Line,
) -> Option<BarShapes> {
    let s = edge.bar?;
    let body = Body {
        ends,
        rounded,
        back: s.back,
        blend: s.hangs.map_or(0.0, |(_, r)| r),
    };
    let mut lines = Vec::new();
    if line > 0.0 {
        bar_pass(
            edge,
            &s,
            &body,
            (0.0, line),
            false,
            line,
            outline.color,
            &mut lines,
        );
        outline.over(&mut lines, 0);
    }
    let mut fills = Vec::new();
    bar_pass(
        edge,
        &s,
        &body,
        (line, f32::INFINITY),
        true,
        line,
        fill,
        &mut fills,
    );
    Some(BarShapes {
        shadow: (shadow.casts() && s.casts).then(|| bar_shadow(edge, &s, &body, shadow)),
        line: lines,
        fill: fills,
    })
}

/// The bar's body in one of a surface's passes, `inset` in from its
/// outside and `deep` across: its curves in the frame's colour where they
/// have one, and the bar's over the rest, since two parts meeting along a
/// cut would leave a seam there; and on the fill, its curves into what it
/// hangs from, round a line `border` wide.
#[allow(clippy::too_many_arguments)]
fn bar_pass(
    edge: &Edge,
    s: &Bar,
    body: &Body,
    (inset, deep): (f32, f32),
    fill: bool,
    border: f32,
    color: Rgba,
    shapes: &mut Vec<Box<dyn Shape>>,
) {
    match s.curves.filter(|&c| fill && c != color) {
        Some(curves) => {
            shapes.push(Box::new(bar_body(
                edge, s, body, inset, deep, false, curves,
            )));
            shapes.push(Box::new(bar_body(edge, s, body, inset, deep, true, color)));
        }
        None => shapes.push(Box::new(bar_body(edge, s, body, inset, deep, false, color))),
    }
    if fill {
        for curve in bar_curves(edge, s, body, border) {
            shapes.push(Box::new(curve));
        }
    }
}

/// The shadow the bar's whole body casts.
fn bar_shadow(edge: &Edge, s: &Bar, body: &Body, shadow: &config::Shadow) -> Box<dyn Shape> {
    let color = shadow.color();
    let whole = bar_body(edge, s, body, 0.0, f32::INFINITY, false, color);
    Box::new(whole.shadow(shadow.offset(), shadow.softness, color))
}

// ── The edges across its corners ─────────────────────────────────────────────

/// The card's join to an edge across a corner of the one it hangs from,
/// as one more shape: the card melted into that edge where it lies against
/// it, and further off, joined to it by the same liquid as to its own, which
/// reaches for a card in a hand. The union with the card's own liquid melts
/// it into both.
struct Join {
    edge: Edge,
    card: Blob,
    liquid: Option<Meniscus>,
    /// Toward the card's own edge, which hides what reaches past it.
    corners: [Option<Edge>; 2],
    /// The card reaches into the corner, where the edge runs on straight to
    /// the card's own.
    cornered: bool,
}

/// The join of a card `card_box` along `edge` to `c`, if it is within
/// reach of it.
fn join(
    c: &Edge,
    edge: &Edge,
    card_box: &Blob,
    card: &Pose,
    look: &Look,
    (into, curve): (f32, f32),
    cornered: bool,
) -> Option<Join> {
    // The card along and across `c`, into its own edge as far as it reaches
    // into it: in the corner, where that edge's straight part has ended,
    // the part in it fills the corner between the two edges' lines, which
    // neither liquid's fill would reach otherwise.
    let [p0, p1] = edge.rect(
        (card_box.along.0, card_box.across.0),
        (card_box.along.1, card_box.across.1),
    );
    let (u, v) = (c.local((p0.x, p0.y)), c.local((p1.x, p1.y)));
    let along = (u.0.min(v.0), u.0.max(v.0));
    let (gap, out) = (u.1.min(v.1), u.1.max(v.1));
    let middle = edge.at(card.along, card.across);
    let (m_along, m_across) = c.local((middle.x, middle.y));
    let det = Pose {
        along: m_along,
        across: m_across,
        ..*card
    }
    .pulled(c.side);
    if det >= 0.995 {
        return None;
    }
    // It reaches only for a hand that holds the card, so that none comes to
    // rest with liquid stretched to it, and wets it whole where it is near.
    let bond = -1.0 + card.reaching * (1.0 + nearing(det, look.thickness));
    let bond = wet(bond, gap, card.reaching);
    if bond <= -0.999 {
        return None;
    }
    // Against it, its box runs on into it, which hides its corners there.
    let near = mix(gap, -into, smoothstep(2.0, 0.0, gap));
    let liquid = (gap > 0.01).then(|| Span {
        half: (along.1 - along.0) / 2.0,
        round: card_box.radii.iter().fold(0.0, |m: f32, &r| m.max(r)),
        gap: near,
        flare: flare(curve, gap, &look.liquid),
        room: f32::INFINITY,
        bond,
        parted: f32::INFINITY,
        foot: m_along,
        lean: 0.0,
        head: m_along,
        blunt: look.liquid.roundness,
    });
    let liquid = liquid.and_then(|s| s.meniscus());
    let toward = if edge.edge < (c.straight.0 + c.straight.1) / 2.0 {
        [Some(*edge), None]
    } else {
        [None, Some(*edge)]
    };
    Some(Join {
        edge: *c,
        card: Blob {
            along,
            across: (near, out),
            radii: card_box.radii,
        },
        liquid,
        corners: toward,
        cornered,
    })
}

// ── Shapes ───────────────────────────────────────────────────────────────────

/// A box by its extent along the edge and across it, with its corner radii
/// in the monitor's order.
struct Blob {
    along: (f32, f32),
    across: (f32, f32),
    radii: [f32; 4],
}

impl Blob {
    /// Moved in by `inset`, as the fill inside a border.
    fn inset(&self, inset: f32) -> Blob {
        let mid = (self.along.0 + self.along.1) / 2.0;
        let half = ((self.along.1 - self.along.0) / 2.0 - inset).max(0.0);
        let across = (
            self.across.0 + inset,
            (self.across.1 - inset).max(self.across.0 + inset),
        );
        let most = half.min((across.1 - across.0) / 2.0).max(0.0);
        Blob {
            along: (mid - half, mid + half),
            across,
            radii: self.radii.map(|r| (r - inset).clamp(0.0, most)),
        }
    }

    fn rect(&self, edge: &Edge) -> [Point; 2] {
        edge.rect((self.along.0, self.across.0), (self.along.1, self.across.1))
    }

    /// Its corners as round as `give` swells it, and no rounder: what it holds
    /// reaches into them as far as they are off what it swells by.
    fn fuller(&self, side: Side, give: &Give) -> Self {
        let (near, far) = give.form.rounds();
        let by = give.drawn.max(0.0) + give.swing.abs() + give.sag.abs();
        let half = (self.along.1 - self.along.0).min(self.across.1 - self.across.0) / 2.0;
        let mut radii = self.radii;
        for (corners, rounds) in [(hang::near(side), near), (hang::far(side), far)] {
            for i in corners {
                radii[i] = radii[i].max((radii[i] + rounds * by).min(half));
            }
        }
        Self { radii, ..*self }
    }

    /// Free of its edge and giving, last drawn out by the edge on `by`: the box
    /// alone, as if its edge were out of reach.
    fn soft(&self, edge: &Edge, by: Side, inset: f32, give: Give, color: Rgba) -> Liquid {
        let blob = self.inset(inset);
        let [p0, p1] = blob.rect(edge);
        let room = give.most() + 2.0;
        Liquid {
            p0,
            p1,
            radii: blob.radii,
            normal: Edge { side: by, ..*edge }.edge().0,
            offset: -1e6,
            blend: 0.0,
            wave: None,
            bulge: None,
            meniscus: None,
            extent: Liquid::ENDLESS,
            give: Some(Give { inset, ..give }),
            bounds: [
                Point::new(p0.x - room, p0.y - room),
                Point::new(p1.x + room, p1.y + room),
            ],
            color,
        }
    }

    fn rounded(&self, edge: &Edge, inset: f32, color: Rgba) -> RoundedRect {
        let blob = self.inset(inset);
        let [p0, p1] = blob.rect(edge);
        RoundedRect {
            p0,
            p1,
            radii: blob.radii,
            color,
        }
    }
}

/// The edge as a [`Liquid`] melts things into it, moved in by `inset`
/// as the fill inside a border: the concave corners keep their centres and
/// grow by as much, so that the line keeps its width round them and runs on
/// into the edge's.
struct EdgeLiquid<'a> {
    edge: &'a Edge,
    inset: f32,
    blend: f32,
    /// As [`Edge::straight`], as the card has it now: run on to the edge
    /// across a corner it reaches into, or as far as a bar stretches.
    straight: (f32, f32),
    wave: Option<Wave>,
    bulge: Option<Bulge>,
    /// The edges across its ends, past which nothing of it shows but over
    /// their borders, as far as `deep` lets it.
    corners: [Option<Edge>; 2],
    /// How far into the edge, and into those across its ends, it shows at
    /// most. The fill reaches as far as the edge's overlap, over the edge's
    /// line where the card joins it; the line only as far as the edge's
    /// own, which it runs on into at the concave corners. From the fill's
    /// depth, the line's antialiased side would show through the fill's
    /// where both stop between two pixels, as a faint line across the card
    /// at a scale such as 1.35, and down the frame's side beside a card in
    /// its corner at 1.25 on a monitor at scale 2.
    deep: f32,
    give: Option<Give>,
}

impl EdgeLiquid<'_> {
    /// What the liquid covers, along the edge and out from it: the card, the
    /// liquid between it and the edge, the waves and the bulge, and as far as
    /// the card gives, so that the CPU never works through the empty rest of
    /// the monitor.
    fn reach(&self, card: Option<&Blob>, liquid: Option<&Meniscus>) -> ((f32, f32), f32) {
        let (mut lo, mut hi, mut out) = (f32::INFINITY, f32::NEG_INFINITY, 2.0f32);
        if let Some(c) = card {
            lo = lo.min(c.along.0);
            hi = hi.max(c.along.1);
            out = out.max(c.across.1);
        }
        if let Some(m) = liquid {
            lo = lo.min(m.foot.min(m.head) - m.spread);
            hi = hi.max(m.foot.max(m.head) + m.spread);
        }
        // A crest on the bulge rises as high as the two together.
        let mut rise = 0.0;
        if let Some(w) = self.wave {
            let r = w.reach + 3.0 * Wave::WIDTH;
            lo = lo.min(w.center - r);
            hi = hi.max(w.center + r);
            // Starting out, the two crests are one, twice as high.
            rise += 2.0 * w.amplitude.max(0.0);
        }
        if let Some(b) = self.bulge {
            let r = 3.0 * Bulge::SPREAD;
            lo = lo.min(b.center - r);
            hi = hi.max(b.center + r);
            rise += b.height.max(0.0);
        }
        out = out.max(rise);
        let pad = self.blend + 2.0 + self.give.map_or(0.0, |g| g.most());
        ((lo - pad, hi + pad), out + pad)
    }

    /// The edge on its own, where it moves, for a card that is off it or was
    /// never out of it: `sunk` is a point deep in it. The card's give is no
    /// part of it: its waves would bend with a card far from them, about a
    /// point rather than a box, which breaks them in two there.
    fn alone(&self, sunk: (f32, f32), color: Rgba) -> Option<Liquid> {
        let sunk = Blob {
            along: (sunk.0, sunk.0),
            across: (sunk.1, sunk.1),
            radii: [0.0; 4],
        };
        let still = EdgeLiquid {
            give: None,
            ..*self
        };
        (self.wave.is_some() || self.bulge.is_some())
            .then(|| still.liquid(&sunk, None, still.reach(None, None), color))
    }

    fn liquid(
        &self,
        card: &Blob,
        meniscus: Option<Meniscus>,
        (along, out): ((f32, f32), f32),
        color: Rgba,
    ) -> Liquid {
        let f = self.edge;
        let blob = card.inset(self.inset);
        let [p0, p1] = blob.rect(f);
        let (normal, offset) = f.edge();
        let [lo, hi] = self.corners;
        let along = (
            lo.map_or(along.0, |c| along.0.max(c.edge - self.deep.min(c.overlap))),
            hi.map_or(along.1, |c| along.1.min(c.edge + self.deep.min(c.overlap))),
        );
        let bounds = f.rect((along.0, -self.deep.min(f.overlap)), (along.1, out));
        Liquid {
            p0,
            p1,
            radii: blob.radii,
            normal,
            offset: offset - self.inset,
            blend: self.blend,
            wave: self.wave,
            bulge: self.bulge,
            meniscus: meniscus.map(|m| m.inset(self.inset)),
            extent: [self.straight.0 + self.inset, self.straight.1 - self.inset],
            give: self.give.map(|g| Give {
                inset: self.inset,
                ..g
            }),
            bounds: f.clip(bounds),
            color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::liquid::fixtures::{SIZE, bar, bottom, left};
    use crate::testing::covered;

    /// The look the shell draws with `config` while the game mode is off.
    fn look_of(config: &Config) -> Look {
        Look::new(config, &config.animation)
    }

    /// What hangs beside a card follows its box as drawn, rather than its
    /// box at rest: in the edge as it starts to open, narrow early in its
    /// opening, and out as far as it is deep once open.
    #[test]
    fn a_card_s_drawn_box_grows_out_of_its_edge_as_it_opens() {
        let (edge, look) = (bar(), look_of(&Config::default()));
        let at = |grow: f32| {
            let card = Pose {
                grow,
                ..Pose::hanging(960.0, SIZE, edge.side)
            };
            drawn_box(&edge, &look, &card)
        };
        let [_, shut] = at(0.0);
        assert!(shut.y <= edge.edge, "{shut:?}");
        let [o0, o1] = at(1.0);
        assert!((o1.y - (edge.edge + SIZE.1)).abs() < 1.0, "{o1:?}");
        assert!(((o1.x - o0.x) - SIZE.0).abs() < 1.0, "{o0:?} {o1:?}");
        let [e0, e1] = at(0.2);
        assert!(e1.x - e0.x < 0.6 * SIZE.0 && e1.y < o1.y, "{e0:?} {e1:?}");
    }

    /// A card `half` long either side of 0 whose side is `gap` out of an edge
    /// along the x axis, its corners there 8 round, joined to it as `bond`
    /// has it.
    fn over_a_gap(half: f32, gap: f32, bond: f32) -> Span {
        Span {
            half,
            round: 8.0,
            gap,
            flare: 8.0 + 0.8 * gap,
            room: f32::INFINITY,
            bond,
            parted: gap / 2.0,
            foot: 0.0,
            lean: 0.0,
            head: 0.0,
            blunt: 1.0,
        }
    }

    /// The shape of `span`'s card, 300 deep, its edge and what joins them.
    fn shape(span: &Span) -> Liquid {
        Liquid {
            p0: Point::new(span.head - span.half, span.gap),
            p1: Point::new(span.head + span.half, span.gap + 300.0),
            radii: [span.round; 4],
            normal: Point::new(0.0, 1.0),
            offset: 0.0,
            blend: 0.0,
            wave: None,
            bulge: None,
            meniscus: span.meniscus(),
            extent: Liquid::ENDLESS,
            give: None,
            bounds: [Point::new(-900.0, -50.0), Point::new(900.0, 900.0)],
            color: Rgba::from_hex(0, 1.0),
        }
    }

    /// The farthest the outline between a card and its edge moves from `a` to
    /// `b`, measured where it was, but for right under a drop's tip, where the
    /// distance is to the tip rather than to the sides.
    fn moves(a: &Span, b: &Span) -> f32 {
        let (one, other) = (shape(a), shape(b));
        let mut most = 0.0f32;
        for i in -120..120 {
            for j in 1..48 {
                let p = Point::new(
                    (i as f32 + 0.5) / 120.0 * (a.half + 2.0 * a.gap),
                    j as f32 / 48.0 * a.gap,
                );
                let d = one.distance(p);
                if d.abs() < 0.5 {
                    most = most.max((other.distance(p) - d).abs());
                }
            }
        }
        most
    }

    /// From docked to parted and drawn back, in steps a tenth as long as a
    /// frame's at most, the outline flows and never jumps: for a card much
    /// longer than the gap, and for one shorter than it, whose circles
    /// stretch, and however far the liquid spreads and round its drops are. A
    /// step is no more than a hundredth of the way the circles have to go.
    #[test]
    fn the_liquid_flows_from_docked_to_parted_without_a_jump() {
        for (spread, blunt) in [(1.0, 1.0), (0.0, 0.4), (2.0, 2.0)] {
            for (half, gap) in [
                (220.0, 90.0),
                (90.0, 60.0),
                (90.0, 250.0),
                (40.0, 120.0),
                (40.0, 250.0),
            ] {
                let at = |k: i32| Span {
                    flare: 8.0 + SPREADS * spread * gap,
                    blunt,
                    ..over_a_gap(half, gap, k as f32 / 200.0)
                };
                let mut last = at(200);
                for k in (-190..200).rev() {
                    let next = at(k);
                    let moved = moves(&last, &next);
                    assert!(
                        moved < 0.02 * (half + gap),
                        "{half} {gap}, {spread} {blunt} at {}: {moved}",
                        next.bond
                    );
                    last = next;
                }
            }
        }
    }

    /// As the two sides of the bridge meet, the two drops are what is there.
    #[test]
    fn the_bridge_parts_into_its_own_drops() {
        for (half, gap) in [
            (220.0, 90.0),
            (90.0, 60.0),
            (90.0, 250.0),
            (40.0, 120.0),
            (40.0, 250.0),
        ] {
            let moved = moves(&over_a_gap(half, gap, 1e-5), &over_a_gap(half, gap, -1e-5));
            assert!(moved < 0.1, "{half} {gap}: {moved}");
        }
    }

    /// Whatever the card, the gap and the room beside it, in its edge still
    /// or far out of it, the liquid is circles of a size over a gap, or none.
    #[test]
    fn the_liquid_is_circles_of_a_size_or_none() {
        let mut some = 0;
        for (half, round) in [(40.0, 0.0), (100.0, 30.0), (220.0, 8.0)] {
            for gap in [-40.0, -3.0, -0.5, 0.0, 0.3, 5.0, 90.0, 250.0] {
                for (flare, room) in [(0.0, f32::INFINITY), (8.0, 0.0), (60.0, 5.0), (8.0, 50.0)] {
                    for k in -10..=10 {
                        for parted in [0.0, gap / 2.0, f32::INFINITY] {
                            let span = Span {
                                half,
                                round,
                                flare,
                                room,
                                parted,
                                lean: 0.25,
                                ..over_a_gap(half, gap, k as f32 / 10.0)
                            };
                            let Some(m) = span.meniscus() else {
                                continue;
                            };
                            some += 1;
                            let sizes = [m.rise, m.spread, m.radii.x, m.radii.y];
                            assert!(sizes.iter().all(|v| *v > 0.0), "{m:?}");
                            let rest = [m.foot, m.head, m.lean, m.turn, m.tip.unwrap_or(0.0)];
                            assert!(sizes.iter().chain(&rest).all(|v| v.is_finite()), "{m:?}");
                        }
                    }
                }
            }
        }
        assert!(some > 1000, "{some}");
    }

    /// Every bridge, round or stretched, touches its edge, and touches the
    /// card without cutting into it: nothing of the card or the edge is ever
    /// bare, and no slit is left where the two meet.
    #[test]
    fn the_bridge_touches_the_card_and_the_edge_however_wide_it_is() {
        for (half, gap) in [(220.0, 90.0), (90.0, 250.0), (40.0, 120.0)] {
            for k in 0..=50 {
                let span = over_a_gap(half, gap, k as f32 / 50.0);
                let m = span.meniscus().unwrap();
                // The point it faces the card with, and how steep it is there.
                let down = (1.0 - m.turn * m.turn).max(0.0).sqrt();
                let h = (m.radii.x * down).hypot(m.radii.y * m.turn.min(1.0));
                let x = m.spread - m.radii.x * m.radii.x * down / h;
                let y = m.radii.y + m.radii.y * m.radii.y * m.turn.min(1.0) / h;
                let box_ = Liquid {
                    meniscus: None,
                    offset: -500.0,
                    ..shape(&span)
                };
                let off = box_.distance(Point::new(x, y));
                assert!(off.abs() < 0.05, "{half} {gap} at {}: {off}", span.bond);
            }
        }
    }

    /// Free and giving as it is moved, the card is drawn soft, and the waves
    /// it left on the bar as they are without it.
    #[test]
    fn the_waves_a_free_card_left_run_on_as_it_gives() {
        let free = Pose {
            across: 400.0,
            grow: 1.0,
            bond: -1.0,
            swing: 9.0,
            sag: -7.0,
            ripple: Some((960.0, 0.12)),
            ..Pose::hanging(960.0, SIZE, Side::Below)
        };
        let melted = crate::testing::melted(&draw_at(&free));
        let waves = melted.iter().filter(|m| m.wave.is_some());
        assert!(waves.clone().count() > 0 && waves.clone().all(|m| m.give.is_none()));
        let card = melted.iter().filter(|m| m.wave.is_none());
        assert!(card.clone().count() > 0 && card.clone().all(|m| m.give.is_some()));
    }

    #[test]
    fn the_waves_rise_run_apart_and_die_away() {
        let r = Config::default().animation.ripples;
        let at = |share: f32| wave(100.0, share * r.duration, &r).unwrap();
        let (rising, highest, late) = (at(0.05), at(0.18), at(0.9));
        assert!(rising.amplitude < highest.amplitude);
        assert!(
            (highest.amplitude - r.height).abs() < 0.01 * r.height,
            "{highest:?}"
        );
        assert!(late.amplitude < highest.amplitude / 20.0, "{late:?}");
        // Fast at first, more than their share of the way, then slowing,
        // all but 102 out by the end.
        assert!(highest.reach > 0.18 * 102.0 * 1.4, "{highest:?}");
        assert!(late.reach > 100.0 && late.reach < 102.0, "{late:?}");
        assert_eq!(late.center, 100.0);
        assert_eq!(wave(100.0, r.duration, &r), None);
    }

    fn draw_at(card: &Pose) -> Scene {
        let mut scene = Scene::new();
        draw(
            &mut scene,
            &bar(),
            None,
            &look_of(&Config::default()),
            card,
            &Theme::builtin(),
        );
        scene
    }

    /// Two cards on the bar, one far along it, with lines, as one surface
    /// draws them: lines, then fills, then the grips.
    #[test]
    fn cards_drawn_together_draw_every_line_before_every_fill() {
        let config = Config {
            border: 2.0,
            ..Config::default()
        };
        let (look, t) = (look_of(&config), Theme::builtin());
        let mut layers = Layers::default();
        for along in [400.0, 1200.0] {
            let card = Pose {
                grow: 1.0,
                ..Pose::hanging(along, SIZE, Side::Below)
            };
            add(&mut layers, &bar(), None, &look, &card, &t, None);
        }
        let mut scene = Scene::new();
        layers.draw(&mut scene);
        let colors: Vec<_> = scene.shapes.iter().map(|s| s.color()).collect();
        let last_line = colors.iter().rposition(|&c| c == t.outline).unwrap();
        let first_fill = colors.iter().position(|&c| c == t.surface).unwrap();
        assert!(last_line < first_fill, "{colors:?}");
        assert_eq!(colors.iter().filter(|&&c| c == t.outline).count(), 2);
    }

    /// A card of `SIZE` hanging at 960 from the bar's edge, `grow` of the
    /// way open, under a line 3 wide in gold, which the edge's overlap
    /// covers.
    fn lined_at(grow: f32) -> (Scene, Rgba) {
        let gold = Rgba::from_hex(0xffc40b, 1.0);
        let config = Config {
            border: 3.0,
            border_color: crate::config::Paint::Own(gold),
            ..Config::default()
        };
        let edge = Edge {
            overlap: 3.0,
            ..bar()
        };
        let card = Pose {
            grow,
            ..Pose::hanging(960.0, SIZE, Side::Below)
        };
        let mut scene = Scene::new();
        draw(
            &mut scene,
            &edge,
            None,
            &look_of(&config),
            &card,
            &Theme::builtin(),
        );
        (scene, gold)
    }

    /// It holds 820 to 1100, and 44 to 224, inside its line, which is in
    /// the settings' colour.
    #[test]
    fn a_card_s_line_runs_round_outside_what_it_holds() {
        let (scene, line) = lined_at(1.0);
        let surface = Theme::builtin().surface;
        for (x, y) in [(818.5, 120.0), (1101.5, 120.0), (960.0, 225.5)] {
            assert_eq!(top(&scene, x, y), Some(line), "{x}, {y}");
        }
        for (x, y) in [
            (820.5, 120.0),
            (1099.5, 120.0),
            (960.0, 223.5),
            (960.0, 42.5),
        ] {
            assert_eq!(top(&scene, x, y), Some(surface), "{x}, {y}");
        }
        assert_eq!(top(&scene, 816.5, 120.0), None);
    }

    #[test]
    fn hanging_the_card_is_one_liquid_with_the_bar() {
        let card = Pose {
            grow: 1.0,
            ..Pose::hanging(400.0, SIZE, Side::Below)
        };
        let scene = draw_at(&card);
        // Its shadow, the liquid, and the grip.
        assert_eq!(scene.shapes.len(), 3);
        let liquid = &scene.shapes[1];
        assert!(liquid.distance(Point::new(400.0, 44.0 + 90.0)) < 0.0);
        assert!(liquid.distance(Point::new(400.0, 44.0 + 181.0)) > 0.0);
    }

    /// A bar from 760 to 1160 along the top of the monitor, 44 thick, with
    /// corners of `r` at either end of it, on the edge and on its back, and
    /// a card of `size` docked to it.
    fn short_bar(r: f32, size: (f32, f32)) -> Dock {
        short_bar_with(r, size, &Config::default())
    }

    fn short_bar_with(r: f32, size: (f32, f32), config: &Config) -> Dock {
        let edge = Edge {
            straight: (760.0 + r, 1160.0 - r),
            overlap: config.border.ceil(),
            ..bar()
        };
        let shape = Bar {
            ends: (760.0, 1160.0),
            rounded: (r, r),
            back: (r, r),
            past: 0.0,
            thickness: 44.0,
            hangs: None,
            curves: None,
            reach: (0.0, 0.0),
            sides: [None, None],
            casts: true,
        };
        look_of(config).bar_dock(edge, size, Some(shape))
    }

    /// The card of `dock`, open, `pulled` out from where it hangs, and not the
    /// bar's island, as in a hand.
    fn stretched_to(dock: &Dock, size: (f32, f32), pulled: f32) -> Scene {
        stretched_with(dock, size, pulled, &Config::default())
    }

    fn stretched_with(dock: &Dock, size: (f32, f32), pulled: f32, config: &Config) -> Scene {
        let card = Pose {
            grow: 1.0,
            straight: dock.edge.straight,
            dock: dock.range,
            ..Pose::hanging(dock.range.0, size, Side::Below)
        };
        let card = Pose {
            across: card.across + pulled,
            ..card
        };
        let mut scene = Scene::new();
        let look = look_of(config);
        let bar = Some(&dock.edge);
        draw(&mut scene, &dock.edge, bar, &look, &card, &Theme::builtin());
        scene
    }

    #[test]
    fn a_card_too_long_for_its_bar_hangs_from_its_middle_as_its_island() {
        let dock = short_bar(0.0, (560.0, 400.0));
        assert!(dock.island);
        assert_eq!(dock.range, (960.0, 960.0));
        assert_eq!((dock.edge.edge, dock.edge.overlap), (44.0, 0.0));
        assert_eq!(dock.edge.straight, (680.0, 1240.0));
        // One that fits hangs where it may, as from any edge.
        let fits = short_bar(0.0, SIZE);
        assert!(!fits.island);
        assert_eq!(fits.range, (760.0 + 14.0 + 140.0, 1160.0 - 14.0 - 140.0));
        assert_eq!(fits.edge.straight, (760.0, 1160.0));
    }

    #[test]
    fn the_bar_s_corners_square_off_a_little_at_a_time_as_the_card_grows() {
        // A card of 348 just fits between corners of 12 with its own of 14.
        let fits = short_bar(12.0, (348.0, 180.0));
        assert_eq!(
            (fits.range, fits.edge.straight),
            ((960.0, 960.0), (772.0, 1148.0))
        );
        let square = |length| short_bar(12.0, (length, 180.0)).edge.straight.0 - 760.0;
        assert!((square(349.0) - 11.5).abs() < 1e-4);
        assert!((square(360.0) - 6.0).abs() < 1e-4);
        assert_eq!(square(380.0), 0.0);
        // And as long as the bar, its sides are the bar's.
        assert_eq!(square(400.0), 0.0);
    }

    #[test]
    fn the_card_s_surface_draws_the_bar_with_it() {
        let scene = stretched_to(&short_bar(16.0, SIZE), SIZE, 0.0);
        // The bar from 760 to 1160, round at its corners, with the card
        // hanging from its middle.
        for (x, y) in [(761.0, 22.0), (960.0, 1.0), (1159.0, 22.0), (960.0, 60.0)] {
            assert!(covered(&scene, x, y), "{x}, {y}");
        }
        for (x, y) in [(759.0, 22.0), (761.0, 1.0), (1159.0, 43.0), (1161.0, 22.0)] {
            assert!(!covered(&scene, x, y), "{x}, {y}");
        }
    }

    #[test]
    fn stretched_the_bar_runs_on_to_the_card_s_sides() {
        let size = (560.0, 400.0);
        let scene = stretched_to(&short_bar(16.0, size), size, 0.0);
        // The bar's row out to the card's sides at 680 and 1240, and not
        // beyond them, round at its back corners as the bar is, and square
        // where the card hangs from it.
        for (x, y) in [(690.0, 22.0), (1230.0, 22.0), (681.0, 22.0), (1239.0, 43.0)] {
            assert!(covered(&scene, x, y), "{x}, {y}");
        }
        for (x, y) in [(679.0, 22.0), (1241.0, 22.0), (681.0, 1.0), (1239.0, 1.0)] {
            assert!(!covered(&scene, x, y), "{x}, {y}");
        }
        // The card's sides run straight on down from there.
        assert!(covered(&scene, 681.0, 60.0) && !covered(&scene, 679.0, 60.0));
    }

    #[test]
    fn stretched_no_line_runs_between_the_bar_and_the_card() {
        // A thick border and square corners, which leave the card's fill
        // the least room to reach the bar's.
        let mut config = Config {
            border: 3.5,
            ..Config::default()
        };
        config.panel.radius = [0.0; 4];
        let size = (560.0, 400.0);
        let scene = stretched_with(&short_bar_with(16.0, size, &config), size, 0.0, &config);
        let surface = Theme::builtin().surface;
        for x in [700.0, 960.0, 1220.0] {
            for y in [39.5, 41.0, 42.5, 44.0, 45.5] {
                assert_eq!(top(&scene, x, y), Some(surface), "{x}, {y}");
            }
        }
    }

    #[test]
    fn pulled_off_the_card_lets_the_bar_draw_back() {
        let size = (560.0, 400.0);
        let scene = stretched_to(&short_bar(16.0, size), size, 120.0);
        assert!(!covered(&scene, 1200.0, 22.0) && !covered(&scene, 1158.0, 42.0));
    }

    /// A bar from 860 to 1060 along the top of the monitor, 44 thick, with
    /// corners of 12 on its edge, hanging from a frame 8 wide, 36 behind its
    /// edge, into which it curves with a radius of 14.
    const HUNG: Bar = Bar {
        ends: (860.0, 1060.0),
        rounded: (12.0, 12.0),
        back: (0.0, 0.0),
        past: 0.0,
        thickness: 44.0,
        hangs: Some((36.0, 14.0)),
        curves: None,
        reach: (0.0, 0.0),
        sides: [None, None],
        casts: false,
    };

    /// As [`HUNG`], floating: with a gap of 8 where the frame was, and
    /// corners of 12 on its back too.
    const FLOATING: Bar = Bar {
        back: (12.0, 12.0),
        thickness: 36.0,
        hangs: None,
        ..HUNG
    };

    /// The dock of a card of `SIZE`, too long for `bar`.
    fn island_dock(s: Bar, config: &Config) -> Dock {
        let edge = Edge {
            straight: (872.0, 1048.0),
            overlap: config.border.ceil(),
            ..bar()
        };
        look_of(config).bar_dock(edge, SIZE, Some(s))
    }

    /// The card of `dock` with its bar, `grow` of the way open, and the
    /// bar's island as far as `island`.
    fn island_at(dock: &Dock, grow: f32, island: f32, config: &Config) -> Scene {
        let card = Pose {
            grow,
            island,
            straight: dock.edge.straight,
            dock: dock.range,
            ..Pose::hanging(dock.range.0, SIZE, Side::Below)
        };
        let (mut scene, look, e) = (Scene::new(), look_of(config), &dock.edge);
        draw(&mut scene, e, Some(e), &look, &card, &Theme::builtin());
        scene
    }

    /// From where to where `scene` covers row `y`, by whole pixels.
    fn row(scene: &Scene, y: f32) -> Option<(f32, f32)> {
        let xs: Vec<_> = (0..1920)
            .map(|x| x as f32)
            .filter(|&x| covered(scene, x + 0.5, y))
            .collect();
        Some((*xs.first()?, *xs.last()? + 1.0))
    }

    /// How far down `scene` covers column `x`, by whole pixels.
    fn bottom_of(scene: &Scene, x: f32) -> Option<f32> {
        (0..1080)
            .rev()
            .map(|y| y as f32)
            .find(|&y| covered(scene, x, y + 0.5))
            .map(|y| y + 1.0)
    }

    /// The shipped settings without the shadow, which falls past a card's
    /// own shape, for the tests of where that shape reaches.
    fn unshaded() -> Config {
        let mut config = Config::default();
        config.shadow.strength = 0.0;
        config
    }

    #[test]
    fn a_card_longer_than_its_bar_grows_the_bar_into_it() {
        let config = unshaded();
        let dock = island_dock(HUNG, &config);
        assert!(dock.island);
        // Shut, it is the bar, from 860 to 1060 and down to the bar's edge
        // at 44; halfway, 240 long and 104 deep below the frame; open, the
        // card, 280 by 180.
        let at = |grow: f32| {
            let scene = island_at(&dock, grow, 1.0, &config);
            (row(&scene, 20.0), bottom_of(&scene, 960.0))
        };
        assert_eq!(at(0.0), (Some((860.0, 1060.0)), Some(44.0)));
        assert_eq!(at(0.5), (Some((840.0, 1080.0)), Some(112.0)));
        assert_eq!(at(1.0), (Some((820.0, 1100.0)), Some(8.0 + 180.0)));
        // Round at its corners away from the edge, as the bar is shut.
        let shut = island_at(&dock, 0.0, 1.0, &config);
        assert!(covered(&shut, 872.0, 43.0) && !covered(&shut, 861.0, 43.0));
    }

    /// With a thick line, open: the line runs round it once, and none
    /// crosses it where the bar's edge was.
    #[test]
    fn the_island_is_one_shape_inside_one_line() {
        let t = Theme::builtin();
        let config = Config {
            border: 3.0,
            ..Config::default()
        };
        let scene = island_at(&island_dock(HUNG, &config), 1.0, 1.0, &config);
        let lines = scene.shapes.iter().filter(|s| s.color() == t.outline);
        assert_eq!(lines.count(), 1);
        for x in [840.0, 900.0, 960.0, 1020.0, 1080.0] {
            for y in [40.0, 42.0, 44.0, 46.0, 48.0] {
                assert_eq!(top(&scene, x, y), Some(t.surface), "{x}, {y}");
            }
        }
        // Down its sides, outside what it holds, from 820 to 1100, from
        // its concave corners into the frame, of 14, to its bottom.
        for y in [8.0 + 15.0, 44.0, 100.0, 170.0] {
            assert_eq!(top(&scene, 818.5, y), Some(t.outline), "{y}");
            assert_eq!(top(&scene, 1101.5, y), Some(t.outline), "{y}");
            assert_eq!(top(&scene, 821.0, y), Some(t.surface), "{y}");
        }
        // And under its bottom, at 8 + 180.
        assert_eq!(top(&scene, 960.0, 189.5), Some(t.outline));
    }

    /// From the frame's inside, 36 behind the bar's edge, rather than from
    /// the bar's edge as a card that fits hangs: where the bar was, rather
    /// than below it.
    #[test]
    fn the_island_hangs_from_where_the_bar_hangs() {
        let config = unshaded();
        let dock = island_dock(HUNG, &config);
        let open = island_at(&dock, 1.0, 1.0, &config);
        assert!(covered(&open, 821.0, 9.0) && covered(&open, 1099.0, 9.0));
        assert_eq!(bottom_of(&open, 960.0), Some(8.0 + 180.0));
        // Its box, which takes the pointer and what it holds, is there too.
        let card = Pose {
            grow: 1.0,
            island: 1.0,
            ..Pose::hanging(960.0, SIZE, Side::Below)
        };
        let [p0, p1] = card.rect(&dock.edge);
        assert_eq!(
            (p0, p1),
            (Point::new(820.0, 8.0), Point::new(1100.0, 188.0))
        );
        // No longer the island, it hangs below the bar's edge as any card,
        // and the bar stretches to its sides.
        let hangs = island_at(&dock, 1.0, 0.0, &config);
        assert_eq!(bottom_of(&hangs, 960.0), Some(44.0 + 180.0));
        assert_eq!(row(&hangs, 20.0), Some((820.0, 1100.0)));
        let card = Pose {
            island: 0.0,
            ..card
        };
        assert_eq!(card.rect(&dock.edge)[0], Point::new(820.0, 44.0));
    }

    /// A card's corners of 30, rounder than the bar's, to tell them apart.
    fn round_panels() -> Config {
        let mut config = Config::default();
        config.panel.radius = [30.0; 4];
        config
    }

    /// Its outer side stays where the gap has the bar's back, at 8, and
    /// nothing joins it to the monitor's edge.
    #[test]
    fn a_floating_bar_s_island_floats_where_the_bar_did() {
        let config = unshaded();
        let dock = island_dock(FLOATING, &config);
        assert!(dock.island);
        for (grow, across, bottom) in [(0.0, (860.0, 1060.0), 44.0), (1.0, (820.0, 1100.0), 188.0)]
        {
            let scene = island_at(&dock, grow, 1.0, &config);
            assert_eq!(row(&scene, 26.0), Some(across), "{grow}");
            assert_eq!(bottom_of(&scene, 960.0), Some(bottom), "{grow}");
        }
        for grow in [0.0, 0.5, 1.0] {
            let scene = island_at(&dock, grow, 1.0, &config);
            assert!(covered(&scene, 960.0, 8.5), "{grow}");
            assert_eq!(row(&scene, 7.5), None, "{grow}");
        }
        let card = Pose {
            grow: 1.0,
            island: 1.0,
            ..Pose::hanging(960.0, SIZE, Side::Below)
        };
        let place = [Point::new(820.0, 8.0), Point::new(1100.0, 188.0)];
        assert_eq!(card.rect(&dock.edge), place);
    }

    /// Those on its back too, which a hanging bar's island has none of.
    #[test]
    fn a_floating_bar_s_corners_grow_into_the_panel_s() {
        let config = round_panels();
        let dock = island_dock(FLOATING, &config);
        // How far a corner of the radius is in from the side, half a pixel
        // from its end, by whole pixels.
        let inset = |r: f32| (r - (r * r - (r - 0.5).powi(2)).sqrt()).round();
        let corners = |grow: f32| {
            let scene = island_at(&dock, grow, 1.0, &config);
            let bottom = bottom_of(&scene, 960.0).unwrap();
            let (side, _) = row(&scene, (8.0 + bottom) / 2.0).unwrap();
            [8.5, bottom - 0.5].map(|y| row(&scene, y).unwrap().0 - side)
        };
        assert_eq!(corners(0.0), [inset(12.0); 2]);
        assert_eq!(corners(1.0), [inset(30.0); 2]);
        let [back, far] = corners(0.5);
        let between = inset(12.0) + 1.0..inset(30.0);
        assert!(
            between.contains(&back) && between.contains(&far),
            "{back} {far}"
        );
    }

    /// Nor does it as it folds before it is wholly the island again. Shut,
    /// the bar has its own box and its round corners; and as far as the
    /// island has grown, the bar is as long as the island below its edge,
    /// rather than stick out beside it.
    #[test]
    fn taken_before_it_has_grown_the_island_leaves_no_notch_in_the_bar() {
        let config = Config::default();
        for s in [HUNG, FLOATING] {
            let dock = island_dock(s, &config);
            for island in [0.98, 0.9] {
                let at = |grow, y| row(&island_at(&dock, grow, island, &config), y).unwrap();
                assert_eq!(at(0.0, 26.0), (860.0, 1060.0), "{island}");
                assert_eq!(at(0.0, 43.5), (869.0, 1051.0), "{island}");
                for grow in [0.2, 0.4, 0.7] {
                    let (above, below) = (at(grow, 43.5), at(grow, 46.5));
                    let off = (above.0 - below.0).abs().max((above.1 - below.1).abs());
                    assert!(off <= 1.0, "{island} {grow}: {above:?} {below:?}");
                }
            }
        }
    }

    #[test]
    fn the_bar_s_back_keeps_the_island_s_corners_as_it_lets_go() {
        let config = round_panels();
        let dock = island_dock(FLOATING, &config);
        let back = |island| row(&island_at(&dock, 1.0, island, &config), 8.5).unwrap().0;
        let (whole, letting_go, bar) = (back(1.0), back(0.98), back(0.0));
        assert!((letting_go - whole).abs() <= 1.0, "{letting_go} {whole}");
        assert!(bar < whole - 10.0, "{bar} {whole}");
    }

    /// A card hanging from the left side of a frame 8 wide, its middle at
    /// `along`, whose bottom at 1072 meets it in a corner, held as
    /// `reaching` says, with lines `border` wide round the card and the
    /// frame, squashed by `stretch`.
    fn by_the_corner(along: f32, reaching: f32, border: f32, stretch: (f32, f32)) -> Scene {
        let left = Edge {
            overlap: border,
            ..left()
        };
        let bottom = Edge {
            overlap: border,
            ..bottom()
        };
        let card = Pose {
            grow: 1.0,
            straight: left.straight,
            corners: [None, Some(bottom)],
            reaching,
            stretch,
            ..Pose::hanging(along, SIZE, Side::Right)
        };
        let mut scene = Scene::new();
        let config = Config {
            border,
            ..Config::default()
        };
        draw(
            &mut scene,
            &left,
            None,
            &look_of(&config),
            &card,
            &Theme::builtin(),
        );
        scene
    }

    /// The colour the last shape over `x`, `y` gives it.
    fn top(scene: &Scene, x: f32, y: f32) -> Option<Rgba> {
        (scene.shapes.iter().rev())
            .find(|s| s.distance(Point::new(x, y)) < 0.0)
            .map(|s| s.color())
    }

    #[test]
    fn in_a_corner_the_card_melts_into_both_edges() {
        // From 8 to 288 and from 892 down to the bottom at 1072: curving
        // into the bottom beside its right side, and into the left side
        // above its top.
        let scene = by_the_corner(982.0, 0.0, 0.0, (0.0, 0.0));
        assert!(covered(&scene, 291.0, 1071.0) && !covered(&scene, 308.0, 1060.0));
        assert!(covered(&scene, 9.0, 889.0) && !covered(&scene, 20.0, 878.0));
    }

    #[test]
    fn in_a_corner_the_card_covers_the_lines_where_both_edges_meet() {
        let surface = Theme::builtin().surface;
        let scene = by_the_corner(982.0, 0.0, 3.0, (0.0, 0.0));
        // In both edges' lines, and in the card's corner, inside its own.
        assert_eq!(top(&scene, 6.5, 1073.5), Some(surface));
        assert_eq!(top(&scene, 9.5, 1070.5), Some(surface));
    }

    #[test]
    fn stretched_into_a_corner_the_card_stays_in_its_edge() {
        let surface = Theme::builtin().surface;
        // As far as twice the shipped wobble stretches it along its edge,
        // which takes it past the bottom's line, and squashes it across.
        let scene = by_the_corner(982.0, 0.0, 3.0, (0.3, 0.0));
        // In the left side's line, past where the side runs straight.
        assert_eq!(top(&scene, 6.5, 1064.0), Some(surface));
    }

    #[test]
    fn near_a_corner_a_bridge_joins_the_card_to_the_edge_across() {
        // Held, its bottom 82 above the frame's: a bridge from there under
        // its middle, and none beside it.
        let scene = by_the_corner(900.0, 1.0, 0.0, (0.0, 0.0));
        assert!(covered(&scene, 148.0, 1030.0));
        assert!(!covered(&scene, 260.0, 1030.0));
        // Resting there, it hangs from its own edge alone.
        let scene = by_the_corner(900.0, 0.0, 0.0, (0.0, 0.0));
        assert!(!covered(&scene, 148.0, 1030.0));
        // Out of its reach, nothing joins them.
        let scene = by_the_corner(700.0, 1.0, 0.0, (0.0, 0.0));
        assert!(!covered(&scene, 148.0, 1000.0));
    }

    /// The frame's colour, apart from the bar's.
    fn frame_color() -> Rgba {
        Rgba::from_hex(0x803030, 1.0)
    }

    /// A bar from 60 to 1860 along the top of the monitor, 44 thick, with
    /// corners of `r` on its edge, hanging from a frame 8 wide, 36 behind
    /// its edge, whose left side at 8 curves into its top with a radius of
    /// 16, with its end at 60 run on `reach` toward that side.
    fn hanging_bar(r: f32, reach: f32) -> Bar {
        Bar {
            ends: (60.0, 1860.0),
            rounded: (r, r),
            back: (0.0, 0.0),
            past: 0.0,
            thickness: 44.0,
            hangs: Some((36.0, 14.0)),
            curves: Some(frame_color()),
            reach: (reach, 0.0),
            sides: [Some((8.0, 16.0)), Some((1912.0, 16.0))],
            casts: false,
        }
    }

    /// A card of `SIZE` hanging from the bar `s` in the corner between it
    /// and the frame's left side, from 8 to 288, drawn with the bar, with
    /// lines `border` wide.
    fn in_the_corner(s: Bar, border: f32) -> Scene {
        let config = Config {
            border,
            ..Config::default()
        };
        let overlap = border.ceil();
        let edge = Edge {
            straight: s.straight(),
            overlap,
            ..bar()
        };
        let dock = look_of(&config).bar_dock(edge, SIZE, Some(s));
        let card = Pose {
            grow: 1.0,
            straight: dock.edge.straight,
            corners: [Some(Edge { overlap, ..left() }), None],
            ..Pose::hanging(8.0 + 140.0, SIZE, Side::Below)
        };
        let (mut scene, look, e) = (Scene::new(), look_of(&config), &dock.edge);
        draw(&mut scene, e, Some(e), &look, &card, &Theme::builtin());
        scene
    }

    /// The pocket between the bar's end at 60, the frame's top at 8, its
    /// left side at 8 and the card's top at 44: open at rest, and the
    /// bar's once its end runs on to the side, square where it meets the
    /// card, and no further than the side.
    #[test]
    fn a_card_in_the_corner_runs_the_bar_s_end_on_to_the_side() {
        let surface = Theme::builtin().surface;
        let pocket = [(30.0, 30.0), (9.0, 40.0), (55.0, 20.0), (30.0, 10.0)];
        let rest = in_the_corner(hanging_bar(0.0, 0.0), 0.0);
        for (x, y) in pocket {
            assert!(!covered(&rest, x, y), "{x}, {y}");
        }
        let reached = in_the_corner(hanging_bar(0.0, 52.0), 0.0);
        for (x, y) in pocket.into_iter().chain([(8.5, 43.5)]) {
            assert_eq!(top(&reached, x, y), Some(surface), "{x}, {y}");
        }
        assert!(!covered(&reached, 7.5, 30.0));
        // The bar's other end stays where it is.
        assert!(covered(&reached, 1859.0, 30.0) && !covered(&reached, 1861.0, 30.0));
    }

    /// Its corner on the edge, round with a radius of 12, squares off over
    /// the first 12 pixels of the reach, and its end runs on from there,
    /// as far as the reach goes.
    #[test]
    fn the_bar_s_end_squares_off_and_runs_on_as_far_as_it_reaches() {
        let at = |reach: f32| in_the_corner(hanging_bar(12.0, reach), 0.0);
        let corner = |reach: f32| covered(&at(reach), 62.0, 42.0);
        assert_eq!(
            (corner(0.0), corner(6.0), corner(12.0)),
            (false, true, true)
        );
        let end = |reach: f32| row(&at(reach), 30.0).map(|(from, _)| from);
        assert_eq!(end(0.0), Some(60.0));
        assert_eq!(end(12.0), Some(60.0));
        assert_eq!(end(20.0), Some(52.0));
        assert_eq!(end(36.0), Some(36.0));
    }

    /// Run on to the side, with lines 2 wide: round the frame's curve
    /// between its top and its side, of 16 about (24, 24), the frame's
    /// body to its line in the frame's colour, and the bar's inside it;
    /// and no line between the bar's end and the side, over whose line
    /// the bar runs on. Short of the side, the frame's curve is the
    /// frame's still, rather than the line of the bar's concave corner.
    #[test]
    fn the_bar_s_reaching_end_curves_into_the_frame_as_its_edges_do() {
        let (surface, frame) = (Theme::builtin().surface, frame_color());
        let reached = in_the_corner(hanging_bar(0.0, 52.0), 2.0);
        assert_eq!(top(&reached, 10.0, 10.0), Some(frame));
        assert_eq!(top(&reached, 14.0, 14.0), Some(surface));
        for y in [20.0, 30.0, 43.0] {
            assert_eq!(top(&reached, 7.0, y), Some(surface), "{y}");
        }
        let short = in_the_corner(hanging_bar(0.0, 40.0), 2.0);
        assert_eq!(top(&short, 10.0, 10.0), Some(frame));
    }

    #[test]
    fn free_the_card_is_a_rounded_box_of_its_own() {
        let card = Pose {
            grow: 1.0,
            across: 600.0,
            bond: -1.0,
            ..Pose::hanging(400.0, SIZE, Side::Below)
        };
        let scene = draw_at(&card);
        // Its shadow, the card, and the grip: the bar's edge is still.
        assert_eq!(scene.shapes.len(), 3);
        let card = &scene.shapes[1];
        assert!(card.distance(Point::new(400.0, 44.0 + 600.0)) < 0.0);
        assert!(card.distance(Point::new(400.0, 44.0 + 300.0)) > 0.0);
    }

    /// The opacity `scene` leaves at each pixel of the monitor's top 300
    /// rows, as the CPU draws it at scale 1.
    fn opacity(scene: &Scene) -> impl Fn(f32, f32) -> u8 + use<> {
        let picture = renderer::snapshot::Picture::paint((1920.0, 300.0), 1.0, &scene.shapes);
        move |x, y| picture.px[(y as usize * 1920 + x as usize) * 4 + 3]
    }

    /// Thrown up onto the bar, it stops at the bar's edge, onto which none
    /// of it falls, nor a band of the edge's along it beside the card; round
    /// the card it falls whole, and below it only as it falls down.
    #[test]
    fn a_card_casts_its_shadow_past_its_edge_only() {
        let card = Pose {
            grow: 1.0,
            ..Pose::hanging(960.0, SIZE, Side::Below)
        };
        for (direction, distance) in [(180.0, 8.0), (0.0, 4.0)] {
            let mut config = Config::default();
            config.shadow.direction = direction;
            config.shadow.distance = distance;
            let mut scene = Scene::new();
            let look = look_of(&config);
            draw(&mut scene, &bar(), None, &look, &card, &Theme::builtin());
            let at = opacity(&scene);
            for x in (700..1250).step_by(5) {
                for y in [30.0, 40.0, 43.0] {
                    assert_eq!(at(x as f32, y), 0, "{direction}: {x}, {y}");
                }
            }
            for x in [700.0, 1250.0] {
                assert_eq!(at(x, 46.0), 0, "{direction}: {x}");
            }
            // Beside its sides at 820 and 1100, halfway down.
            assert!(at(816.0, 130.0) > 0 && at(1104.0, 130.0) > 0, "{direction}");
            // Below its bottom at 224.
            assert_eq!(at(960.0, 230.0) > 0, direction == 0.0, "{direction}");
        }
    }

    #[test]
    fn a_card_casts_no_shadow_at_strength_0() {
        let card = Pose {
            grow: 1.0,
            ..Pose::hanging(400.0, SIZE, Side::Below)
        };
        let shaded = draw_at(&card);
        let black = Config::default().shadow.color();
        assert_eq!(shaded.shapes[0].color(), black);
        let mut scene = Scene::new();
        let look = look_of(&unshaded());
        draw(&mut scene, &bar(), None, &look, &card, &Theme::builtin());
        assert_eq!(scene.shapes.len(), shaded.shapes.len() - 1);
        assert!(scene.shapes.iter().all(|s| s.color() != black));
        assert_eq!(opacity(&scene)(400.0, 44.0 + 183.0), 0);
    }

    /// Drawn with the card, as the popup draws a bar shorter than its edge
    /// while a card is out, it falls whole below the bar beside the card,
    /// as on the bar's own surface; inside a frame, whose tiles draw the
    /// bar's body, the bar casts none.
    #[test]
    fn the_bar_drawn_with_a_card_casts_its_shadow() {
        let dock = short_bar(16.0, SIZE);
        let at = opacity(&stretched_to(&dock, SIZE, 0.0));
        // The bar from 760 to 1160, its edge straight from 776 to 1144, and
        // the card from 790 to 1070, the first place it may hang.
        assert!(at(1120.0, 47.0) > 0);
        assert_eq!((at(740.0, 47.0), at(1180.0, 47.0)), (0, 0));
        let mut framed = dock;
        framed.edge.bar = (framed.edge.bar).map(|s| Bar { casts: false, ..s });
        let at = opacity(&stretched_to(&framed, SIZE, 0.0));
        assert_eq!(at(1120.0, 47.0), 0);
    }
}
