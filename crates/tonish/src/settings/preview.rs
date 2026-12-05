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

use super::areas::Preview;
use super::demo::{self, BEZEL, BEZEL_ROUND};
use super::draw::Card;
use super::layout::{Placed, rect};
use super::*;
use crate::config::{IndicatorPlace, Motion};
use crate::fonts::Fonts;
use crate::hang;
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
/// enough for its place to show; the least room at either end of the
/// stretch, which the box at the top or the bottom keeps from it; and the
/// room beside the box, which shows what it comes out over without the
/// preview filling its group.
const ROOM: f32 = 24.0;
const END: f32 = 8.0;
const BESIDE: f32 = 160.0;
/// The widest the line's preview is: a monitor small enough to read as a
/// picture of one beside its rows, and wide enough for the line's segments
/// to stay steps.
const LINE: f32 = 320.0;

/// The previews' replays, and what their layout needs.
#[derive(Debug, Default)]
pub(super) struct Previews {
    /// The indicator's box along its edge at its longest, as the settings
    /// were last taken, which the Indicator preview is as high as with its
    /// room: the layout has no settings, nor the fonts the box's own length
    /// needs for its depth.
    length: f32,
    /// The indicator's box, across and along its edge, as measured with the
    /// fonts the window was last drawn with, and the frame it hangs from,
    /// which the Indicator preview is as wide as with the room beside them.
    columns: (f32, f32),
    frame: f32,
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

    /// Before the layout, which has no fonts, with `fonts` set to the bar's
    /// font.
    pub(super) fn measure(&mut self, config: &Config, fonts: &mut Fonts) {
        self.columns = Look::new(config).measure(fonts);
        self.frame = config.frame.width.max(0.0);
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

impl Settings {
    /// Row `p`'s preview `which`, from its group's inset, as the motions'
    /// animation starts at its column's: the indicator's as wide as its box
    /// and the frame with room beside them, the line's no wider than
    /// [`LINE`], and neither wider than the group.
    pub(super) fn preview_area(&self, p: &Placed, which: Preview) -> [Point; 2] {
        let (x0, x1) = (p.group[0].x + p.m.inset(), p.group[1].x - p.m.inset());
        let wide = match which {
            Preview::Indicator => self.previews.frame + self.previews.columns.0 + BESIDE,
            Preview::Line => LINE,
        };
        rect(
            x0,
            p.top() + 2.0,
            x1.min(x0 + wide),
            p.top() + p.height - 2.0,
        )
    }

    /// How high preview `which` is in a group `width` wide inside its
    /// inset: the indicator's, its box with room over and under it, at 1:1,
    /// so that its size is the one it comes out at; the line's, a monitor
    /// sixteen by nine.
    pub(super) fn preview_height(&self, which: Preview, width: f32) -> f32 {
        match which {
            Preview::Indicator => self.previews.length + 2.0 * ROOM,
            Preview::Line => width.min(LINE) * 9.0 / 16.0,
        }
    }

    /// Row `p`'s preview `which`, as `config` has the indicator on a
    /// monitor `screen` large, at the frame's time `now`, which a replay is
    /// stepped to.
    pub(super) fn draw_preview(
        &mut self,
        card: &mut Card,
        p: &Placed,
        which: Preview,
        (config, screen): (&Config, (f32, f32)),
        now: Instant,
    ) {
        let r @ [a, b] = self.preview_area(p, which);
        let look = Look::new(config);
        let (form, columns, line) = match which {
            Preview::Indicator => (Form::Columns, self.previews.columns, None),
            Preview::Line => (Form::Line, (0.0, 0.0), Some(LineLook::new(config))),
        };
        let key = Key {
            look: look.only(form),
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
            Preview::Indicator => draw_edge(card, r, showing, &look, (config, screen)),
            Preview::Line => draw_fullscreen(card, r, showing, &look, screen),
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

/// A stretch of the right side of a monitor `screen` large, with the
/// frame down it where there is one, and the indicator as `showing` has it
/// hanging from it, at 1:1, so that its size, its padding and its colours
/// are the ones it comes out with. Behind it, the wallpaper there, as far
/// down the monitor as the box is at its place, or the desk's colour, as
/// the motions' pictures paint it without one.
fn draw_edge(
    card: &mut Card,
    r @ [a, b]: [Point; 2],
    showing: &Showing,
    look: &Look,
    (config, screen): (&Config, (f32, f32)),
) {
    let t = card.pen.theme.clone();
    let [p0, p1] = r.map(|q| card.at(q.x, q.y));
    let (w, h) = (b.x - a.x, b.y - a.y);
    let top = match config.sound.indicator_place {
        IndicatorPlace::Top => 0.0,
        IndicatorPlace::Middle => (screen.1 - h) / 2.0,
        IndicatorPlace::Bottom => screen.1 - h,
    };
    let part = rect(screen.0 - w, top, screen.0, top + h);
    let (scale, fade) = (card.pen.scale, card.fade);
    if !demo::wallpaper(card.scene, [p0, p1], part, scale, BEZEL_ROUND, fade) {
        card.fill(r, BEZEL_ROUND, demo::desk(&t).alpha(card.fade));
    }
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
        // The frame's line runs down the windows' side of its width, where
        // the box joins it.
        card.scene.push(Rect {
            p0: Point::new(inside - line, p0.y),
            p1: Point::new(inside, p1.y),
            color: hang::line_color(config.border_color, &t).faded(card.fade),
        });
    }
    let edge = right_side([p0, p1], frame + line, line.ceil());
    let levels = (TO, INPUT);
    indicator::draw_example(card.scene, card.pen, levels, showing, look, [p0, p1], &edge);
}

/// A monitor `screen` large under a fullscreen window, in a bezel, with
/// the line as `showing` has it along its edge, at 1:1 across, so that its
/// thickness, Glow's halo and the segments' gaps keep their pixels while
/// the monitor's width is scaled down. The window is the wallpaper, the
/// whole monitor scaled down, cut to the picture's proportions from the
/// middle, or a film's still without one.
fn draw_fullscreen(
    card: &mut Card,
    [a, b]: [Point; 2],
    showing: &Showing,
    look: &Look,
    screen: (f32, f32),
) {
    let t = card.pen.theme.clone();
    card.fill([a, b], BEZEL_ROUND, demo::bezel(&t).alpha(card.fade));
    let (q0, q1) = (
        card.at(a.x + BEZEL, a.y + BEZEL),
        card.at(b.x - BEZEL, b.y - BEZEL),
    );
    let before = clip(card.scene, [q0, q1], [0.0; 4]);
    let (w, h) = (q1.x - q0.x, q1.y - q0.y);
    let k = (screen.0 / w).min(screen.1 / h);
    let (cw, ch) = (w * k, h * k);
    let part = rect(
        (screen.0 - cw) / 2.0,
        (screen.1 - ch) / 2.0,
        (screen.0 + cw) / 2.0,
        (screen.1 + ch) / 2.0,
    );
    let (scale, fade) = (card.pen.scale, card.fade);
    if !demo::wallpaper(card.scene, [q0, q1], part, scale, 0.0, fade) {
        picture(card, [q0, q1]);
    }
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
