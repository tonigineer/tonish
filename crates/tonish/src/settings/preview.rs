//! The Sound area's previews of the indicator and of its line, each a row
//! drawn whole across its group, as the About area's boards are. They draw
//! with the indicator's own drawing, from made-up levels rather than the
//! user's sound, so that they look the same on every machine. Each plays
//! the indicator coming out and the output's level moving the first time
//! it shows after its area opened, at each change of what it draws from,
//! and at a press; then it rests out and still, and asks for no frames.

use std::time::Instant;

use engine::Side;
use renderer::{Circle, Point, Rect, Rgba, RoundedRect};

use super::areas::{Control, Preview};
use super::demo::{self, BEZEL, BEZEL_ROUND};
use super::draw::Card;
use super::layout::{Placed, rect};
use super::*;
use crate::config::Motion;
use crate::liquid::Edge;
use crate::widgets::sheet::clip;
use crate::widgets::sound::indicator::{self, Form, LineLook, Look, Showing};

/// The output's level a replay moves from and to, and the input's, which
/// stays where it is: shares of full, short of 100 %, which the mark past
/// it would crowd.
const FROM: f32 = 0.4;
const TO: f32 = 0.65;
const INPUT: f32 = 0.8;

/// Over and under the indicator's box in the middle of its stretch of edge,
/// enough for its place to show; and the least room at either end of the
/// stretch, which the box at the top or the bottom keeps from it.
const ROOM: f32 = 40.0;
const END: f32 = 8.0;

/// The previews' replays, and what their layout needs.
#[derive(Debug, Default)]
pub(super) struct Previews {
    /// The indicator's box along its edge at its longest, as the settings
    /// were last taken, which the Indicator preview is as high as with its
    /// room: the layout has no settings, nor the fonts the box's own length
    /// needs for its depth.
    length: f32,
    /// Each preview's replay, in [`Preview`]'s order, from its first draw
    /// in sight.
    replays: [Option<Replay>; 2],
    /// Whether a preview drawn in sight moved as the window was last drawn.
    moving: bool,
}

#[derive(Debug)]
struct Replay {
    key: Key,
    showing: Showing,
}

/// What a preview draws from, a change of which plays it again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    look: Look,
    /// The indicator's box as measured, which a font of another width
    /// changes at the same size.
    columns: (f32, f32),
    line: Option<LineLook>,
    popout: Motion,
    level: f32,
}

impl Previews {
    pub(super) fn take(&mut self, config: &Config) {
        self.length = Look::new(config).most_hung();
    }

    /// Every preview plays again when it next shows.
    pub(super) fn reset(&mut self) {
        self.replays = [None, None];
    }

    /// Preview `which` plays again at its next draw.
    pub(super) fn replay(&mut self, which: Preview) {
        self.replays[which as usize] = None;
    }

    /// Before the rows are drawn, which find whether a preview moves.
    pub(super) fn unseen(&mut self) {
        self.moving = false;
    }

    pub(super) fn moving(&self) -> bool {
        self.moving
    }
}

/// Row `p`'s preview: across its group inside the group's inset, the
/// line's no wider than the motions' animation, whose pictures it looks
/// like.
pub(super) fn area(p: &Placed) -> [Point; 2] {
    let (x0, x1) = (p.group[0].x + p.m.inset(), p.group[1].x - p.m.inset());
    let x1 = match p.row.control {
        Control::Preview(Preview::Line) => x1.min(x0 + STAGE),
        _ => x1,
    };
    rect(x0, p.top() + 2.0, x1, p.top() + p.height - 2.0)
}

impl Settings {
    /// How high preview `which` is, `width` wide: the indicator's, its box
    /// with room over and under it, at 1:1, so that its size is the one it
    /// comes out at; the line's, a monitor sixteen by nine.
    pub(super) fn preview_height(&self, which: Preview, width: f32) -> f32 {
        match which {
            Preview::Indicator => self.previews.length + 2.0 * ROOM,
            Preview::Line => width.min(STAGE) * 9.0 / 16.0,
        }
    }

    /// Row `p`'s preview `which`, as `config` has the indicator, at the
    /// frame's time `now`, which a replay is stepped to.
    pub(super) fn draw_preview(
        &mut self,
        card: &mut Card,
        p: &Placed,
        which: Preview,
        config: &Config,
        now: Instant,
    ) {
        let r @ [a, b] = area(p);
        let look = Look::new(config);
        let (form, columns, line) = match which {
            Preview::Indicator => (Form::Columns, look.measure(card.pen.fonts), None),
            Preview::Line => (Form::Line, (0.0, 0.0), Some(LineLook::new(config))),
        };
        let key = Key {
            look,
            columns,
            line,
            popout: config.animation.popout,
            level: config.sound.level_stiffness,
        };
        let slot = &mut self.previews.replays[which as usize];
        if slot.as_ref().is_none_or(|r| r.key != key) {
            let [from, to] = [FROM, TO].map(|output| indicator::example_levels(output, INPUT));
            // The line's springs count in pixels along it, as on a monitor
            // as wide as the picture.
            let width = b.x - a.x - 2.0 * BEZEL;
            let showing = Showing::example(form, columns, width, [&from, &to], now, config);
            *slot = Some(Replay { key, showing });
        }
        let Some(Replay { showing, .. }) = slot else {
            return;
        };
        showing.step(now);
        match which {
            Preview::Indicator => draw_edge(card, r, showing, &look, config),
            Preview::Line => draw_fullscreen(card, r, showing, &look),
        }
        self.previews.moving |= showing.moving();
    }
}

/// The edge `[p0, p1]`'s right side is, on the scene, `inset` in from it
/// where a frame runs down it, whose line the box covers `overlap` far.
fn right_side([p0, p1]: [Point; 2], inset: f32, overlap: f32) -> Edge {
    Edge {
        side: Side::Left,
        edge: p1.x - inset,
        overlap,
        screen: (p1.x, p1.y),
        straight: (p0.y + END, p1.y - END),
        bar: None,
    }
}

/// A stretch of the monitor's right side, on the desk's colour as the
/// motions' pictures paint it, with the frame down it where there is one,
/// and the indicator as `showing` has it hanging from it, at 1:1, so that
/// its size, its padding and its colours are the ones it comes out with.
fn draw_edge(card: &mut Card, r: [Point; 2], showing: &Showing, look: &Look, config: &Config) {
    let t = card.pen.theme.clone();
    card.fill(r, BEZEL_ROUND, demo::desk(&t).alpha(card.fade));
    let [p0, p1] = r.map(|q| card.at(q.x, q.y));
    let frame = config.frame.width.max(0.0);
    let line = if frame > 0.0 { config.border } else { 0.0 };
    if frame > 0.0 {
        let inside = p1.x - frame;
        card.scene.push(RoundedRect {
            p0: Point::new(inside, p0.y),
            p1,
            radii: [0.0, BEZEL_ROUND, BEZEL_ROUND, 0.0],
            color: t.or_surface(config.frame.color).faded(card.fade),
        });
        // The frame's line runs down its inside, where the box joins it.
        card.scene.push(Rect {
            p0: Point::new(inside, p0.y),
            p1: Point::new(inside + line, p1.y),
            color: t.outline.faded(card.fade),
        });
    }
    let edge = right_side([p0, p1], frame, line.ceil());
    let levels = (TO, INPUT);
    indicator::draw_example(card.scene, card.pen, levels, showing, look, [p0, p1], &edge);
}

/// A monitor under a fullscreen window, in a bezel, with the line as
/// `showing` has it along its edge, at 1:1 across, so that its thickness,
/// Glow's halo and the segments' gaps keep their pixels while the monitor's
/// width is scaled down.
fn draw_fullscreen(card: &mut Card, [a, b]: [Point; 2], showing: &Showing, look: &Look) {
    let t = card.pen.theme.clone();
    card.fill([a, b], BEZEL_ROUND, demo::bezel(&t).alpha(card.fade));
    let (q0, q1) = (
        card.at(a.x + BEZEL, a.y + BEZEL),
        card.at(b.x - BEZEL, b.y - BEZEL),
    );
    let before = clip(card.scene, [q0, q1], [0.0; 4]);
    picture(card, [q0, q1]);
    let edge = right_side([q0, q1], 0.0, 0.0);
    let levels = (TO, INPUT);
    indicator::draw_example(card.scene, card.pen, levels, showing, look, [q0, q1], &edge);
    card.scene.set_window(before);
}

/// A still of a film to lay the line over, on the scene from `p0` to
/// `p1`: a dark sky with a low moon over hills, soft for nothing blurring
/// here, in colours of its own rather than the scheme's, as a film's are,
/// so that the line reads as it would over one.
fn picture(card: &mut Card, [p0, p1]: [Point; 2]) {
    let (w, h, fade) = (p1.x - p0.x, p1.y - p0.y, card.fade);
    let at = |x: f32, y: f32| Point::new(p0.x + x * w, p0.y + y * h);
    card.scene.push(Rect {
        p0,
        p1,
        color: Rgba::from_hex(0x151b2b, fade),
    });
    // The moon, inside rings of its glow, each as faint, so that together
    // they fade out in steps too small to tell apart.
    let moon = at(0.7, 0.34);
    for i in 0..8 {
        card.scene.push(Circle {
            center: moon,
            r: (0.34 - 0.03 * i as f32) * h,
            color: Rgba::from_hex(0xead7a8, 0.025 * fade),
        });
    }
    card.scene.push(Circle {
        center: moon,
        r: 0.1 * h,
        color: Rgba::from_hex(0xead7a8, 0.9 * fade),
    });
    for (x, y, r, hex) in [(0.82, 1.5, 0.95, 0x232c42), (0.2, 1.38, 0.8, 0x1b2233)] {
        card.scene.push(Circle {
            center: at(x, y),
            r: r * h,
            color: Rgba::from_hex(hex, fade),
        });
    }
}
