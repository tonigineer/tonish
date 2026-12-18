//! How the controls on the settings and the widgets' panels look: eighteen
//! families, each with a slider, a toggle and a choice of their own, the
//! first ten the same families in the same places as pleama's, so that one
//! family for all three gives one design. The settings' `controls` section
//! picks one for each. Each family has a button too, which takes the
//! choice's family.
//!
//! Each drawing is in the control's own box, from its top-left corner:
//! 36 by 20 for a toggle, as wide as it is given and 20 high for a slider,
//! and 22 high for a choice and a button. Their sizes and opacities are
//! pleama's, and a button's are its choice's.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};
use serde::Deserialize;

use crate::icons::symbols::Symbol;
use crate::theme::Theme;
use crate::widgets::Pen;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// A hairline and a dot; a soft pill.
    #[default]
    Soft,
    /// A thick accent bar with a white knob; a solid accent pill.
    Bold,
    /// A thick track, a gap and an upright handle; outlined off, filled on.
    Material,
    /// Square corners; a box that is ticked.
    Square,
    /// A hairline over its ticks; a line under the choice.
    Line,
    /// The row filled from the left, with a mark where it ends.
    Field,
    /// A row of dots; a ring with a dot in it.
    Dots,
    /// An accent knob ringed in the tint; ON or OFF in a pill.
    Labels,
    /// A dark groove and a lamp that glows in the accent.
    Glow,
    /// A fader cap, a rocker cap with a lamp, a raised key in a groove.
    Hardware,
    /// Strokes only: a hollow knob, an outlined pill, a ringed segment.
    Outline,
    /// Thick ink borders, square shapes and hard offset shadows.
    Brutal,
    /// Bevelled, as an old desktop's: a raised thumb in a sunken groove, a
    /// button that stays pressed.
    Retro,
    /// Blocks in brackets, as a terminal draws a bar.
    Terminal,
    /// Soft light and shadow: a raised knob on an inset track.
    Neumorph,
    /// Bars rising as a signal's do.
    Bars,
    /// A wide pill of a knob on a slim track.
    Capsule,
    /// A hairline and an upright tick; the chosen word alone in ink.
    Minimal,
}

impl Look {
    pub const ALL: [Look; 18] = [
        Look::Soft,
        Look::Bold,
        Look::Material,
        Look::Square,
        Look::Line,
        Look::Field,
        Look::Dots,
        Look::Labels,
        Look::Glow,
        Look::Hardware,
        Look::Outline,
        Look::Brutal,
        Look::Retro,
        Look::Terminal,
        Look::Neumorph,
        Look::Bars,
        Look::Capsule,
        Look::Minimal,
    ];

    /// As the settings' window shows it.
    pub fn name(self) -> &'static str {
        match self {
            Look::Soft => "Soft",
            Look::Bold => "Bold",
            Look::Material => "Material",
            Look::Square => "Square",
            Look::Line => "Line",
            Look::Field => "Field",
            Look::Dots => "Dots",
            Look::Labels => "Labels",
            Look::Glow => "Glow",
            Look::Hardware => "Hardware",
            Look::Outline => "Outline",
            Look::Brutal => "Brutal",
            Look::Retro => "Retro",
            Look::Terminal => "Terminal",
            Look::Neumorph => "Neumorph",
            Look::Bars => "Bars",
            Look::Capsule => "Capsule",
            Look::Minimal => "Minimal",
        }
    }

    /// As the settings write it, under the constant `Look.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            Look::Soft => "soft",
            Look::Bold => "bold",
            Look::Material => "material",
            Look::Square => "square",
            Look::Line => "line",
            Look::Field => "field",
            Look::Dots => "dots",
            Look::Labels => "labels",
            Look::Glow => "glow",
            Look::Hardware => "hardware",
            Look::Outline => "outline",
            Look::Brutal => "brutal",
            Look::Retro => "retro",
            Look::Terminal => "terminal",
            Look::Neumorph => "neumorph",
            Look::Bars => "bars",
            Look::Capsule => "capsule",
            Look::Minimal => "minimal",
        }
    }

    pub fn from_value(value: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|l| l.value() == value)
    }
}

/// The colours a control is drawn in: the ink, the accent, the panel's
/// tint and a fainter ink, all faded with the panel as it opens.
#[derive(Clone, Copy)]
pub struct Ink {
    ink: Rgba,
    tone: Rgba,
    tint: Rgba,
    faint: Rgba,
    fade: f32,
    /// On a light surface: knobs are white with a hairline `rim`, as a
    /// light scheme's controls are, rather than in the text's near black,
    /// and a fader's cap is white too.
    light: bool,
    knob: Rgba,
    rim: Rgba,
    cap: Rgba,
}

/// The cap of a fader, a rocker or a key, as pleama's Hardware has it.
const CAP: Rgba = Rgba {
    r: 0x2c,
    g: 0x30,
    b: 0x35,
    a: 255,
};
const WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

impl Ink {
    pub fn new(t: &Theme, fade: f32) -> Self {
        Self {
            ink: t.on_surface,
            tone: t.primary,
            tint: t.surface,
            faint: t.on_surface.alpha(0.45),
            fade,
            light: t.light,
            knob: if t.light { WHITE } else { t.on_surface },
            rim: t.on_surface.alpha(if t.light { 0.25 } else { 0.0 }),
            cap: if t.light { WHITE } else { CAP },
        }
    }

    /// An accent's tint at `a`: stronger on a light surface, where a faint
    /// one washes out.
    fn wash(&self, a: f32) -> f32 {
        if self.light { (a * 1.6).min(1.0) } else { a }
    }

    /// The bevel of a raised or sunken part: its lit edge and its shaded
    /// one.
    fn bevel(&self) -> (Rgba, Rgba) {
        if self.light {
            (self.at(WHITE, 0.9), self.at(BLACK, 0.35))
        } else {
            (self.at(self.ink, 0.28), self.at(BLACK, 0.55))
        }
    }

    /// The face of a bevelled part, grey on either side.
    fn face(&self) -> Rgba {
        self.at(self.tint.mix(self.ink, 0.14), 1.0)
    }

    /// The shadow and the light round a part that stands out of the panel
    /// in soft relief.
    fn relief(&self) -> (Rgba, Rgba) {
        if self.light {
            (self.at(BLACK, 0.16), self.at(WHITE, 0.9))
        } else {
            (self.at(BLACK, 0.5), self.at(WHITE, 0.07))
        }
    }

    /// How dark a recess is at `a`: lighter on a light surface, where a dark
    /// one reads as a heavy stripe.
    fn deep(&self, a: f32) -> f32 {
        if self.light { a * 0.3 } else { a }
    }

    /// How far the panel has faded in, from 0 to 1.
    pub fn fade(&self) -> f32 {
        self.fade
    }

    /// `c` at `opacity` of its own, faded.
    pub(crate) fn at(&self, c: Rgba, opacity: f32) -> Rgba {
        c.alpha(c.a as f32 / 255.0 * opacity.clamp(0.0, 1.0) * self.fade)
    }
}

/// Draws in a control's box, from its top-left corner.
struct Box_<'a> {
    scene: &'a mut Scene,
    at: Point,
}

impl Box_<'_> {
    fn rect(&mut self, xy: (f32, f32), wh: (f32, f32), corner: f32, color: Rgba) {
        self.corners(xy, wh, [corner; 4], color);
    }

    /// As [`Box_::rect`], with a radius of its own at each corner, in the
    /// order of [`RoundedRect::radii`].
    fn corners(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), radii: [f32; 4], color: Rgba) {
        if w <= 0.0 || h <= 0.0 || color.a == 0 {
            return;
        }
        let p0 = Point::new(self.at.x + x, self.at.y + y);
        self.scene.push(RoundedRect {
            p0,
            p1: Point::new(p0.x + w, p0.y + h),
            radii: radii.map(|r| r.min(w / 2.0).min(h / 2.0).max(0.0)),
            color,
        });
    }

    /// The box's outline, `width` wide, centred on its edge, as pleama's
    /// strokes are.
    fn stroke(
        &mut self,
        (x, y): (f32, f32),
        (w, h): (f32, f32),
        corner: f32,
        width: f32,
        color: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 || color.a == 0 {
            return;
        }
        let p0 = Point::new(self.at.x + x, self.at.y + y);
        let rect = RoundedRect {
            p0,
            p1: Point::new(p0.x + w, p0.y + h),
            radii: [corner.min(w / 2.0).min(h / 2.0).max(0.0); 4],
            color,
        };
        self.scene.push(rect.outline(width, color));
    }

    /// A slider's track `width` long and `h` thick at `y`, `under` but for
    /// its first `x`, which is `over`.
    fn track(
        &mut self,
        (y, h): (f32, f32),
        (width, x): (f32, f32),
        corner: f32,
        under: Rgba,
        over: Rgba,
    ) {
        self.rect((0.0, y), (width, h), corner, under);
        self.rect((0.0, y), (x, h), corner, over);
    }

    fn dot(&mut self, (x, y): (f32, f32), r: f32, color: Rgba) {
        if r <= 0.0 || color.a == 0 {
            return;
        }
        self.scene.push(Circle {
            center: Point::new(self.at.x + x, self.at.y + y),
            r,
            color,
        });
    }

    fn ring(&mut self, (x, y): (f32, f32), r: f32, width: f32, color: Rgba) {
        if r <= 0.0 || color.a == 0 {
            return;
        }
        let circle = Circle {
            center: Point::new(self.at.x + x, self.at.y + y),
            r,
            color,
        };
        self.scene.push(circle.outline(width, color));
    }

    fn point(&self, (x, y): (f32, f32)) -> Point {
        Point::new(self.at.x + x, self.at.y + y)
    }

    /// A bevel round a box: lit along its top and left and shaded along its
    /// bottom and right while `raised`, the other way round while sunken.
    fn bevel(
        &mut self,
        (x, y): (f32, f32),
        (w, h): (f32, f32),
        raised: bool,
        (lit, shade): (Rgba, Rgba),
    ) {
        let (top, bottom) = if raised { (lit, shade) } else { (shade, lit) };
        self.rect((x, y), (w, 1.0), 0.0, top);
        self.rect((x, y), (1.0, h), 0.0, top);
        self.rect((x, y + h - 1.0), (w, 1.0), 0.0, bottom);
        self.rect((x + w - 1.0, y), (1.0, h), 0.0, bottom);
    }

    /// A box raised in soft relief: its shadow below and right of it, its
    /// light above and left, and its `face` over both.
    fn raised(
        &mut self,
        (x, y): (f32, f32),
        wh: (f32, f32),
        corner: f32,
        face: Rgba,
        (shadow, light): (Rgba, Rgba),
    ) {
        self.rect((x + 1.5, y + 1.5), wh, corner, shadow);
        self.rect((x - 1.0, y - 1.0), wh, corner, light);
        self.rect((x, y), wh, corner, face);
    }

    /// A box pressed into the panel: the shadow inside along its top and
    /// left, and its `face`.
    fn inset(
        &mut self,
        (x, y): (f32, f32),
        (w, h): (f32, f32),
        corner: f32,
        face: Rgba,
        shadow: Rgba,
    ) {
        self.rect((x, y), (w, h), corner, shadow);
        self.rect((x + 1.0, y + 1.5), (w - 1.0, h - 1.5), corner, face);
    }

    /// A circle raised in soft relief, as [`Box_::raised`].
    fn knob(&mut self, (x, y): (f32, f32), r: f32, face: Rgba, (shadow, light): (Rgba, Rgba)) {
        self.dot((x + 1.5, y + 1.5), r, shadow);
        self.dot((x - 1.0, y - 1.0), r, light);
        self.dot((x, y), r, face);
    }

    /// Square brackets round `x0` to `x1`, from `y0` to `y1`, as a terminal
    /// draws them.
    fn brackets(&mut self, (x0, x1): (f32, f32), (y0, y1): (f32, f32), color: Rgba) {
        let (t, arm) = (1.5, 3.5);
        for (x, open) in [(x0, true), (x1 - t, false)] {
            self.rect((x, y0), (t, y1 - y0), 0.0, color);
            let ax = if open { x } else { x + t - arm };
            self.rect((ax, y0), (arm, t), 0.0, color);
            self.rect((ax, y1 - t), (arm, t), 0.0, color);
        }
    }
}

/// 1 for what is on, lit or chosen, and 0 for what is not, to scale what
/// it changes by.
fn level(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

/// A toggle's box.
pub const TOGGLE: (f32, f32) = (36.0, 20.0);
/// A slider's and a choice's height.
pub const SLIDER: f32 = 20.0;
pub const CHOICE: f32 = 22.0;
/// The size of a choice's words.
pub const WORD: f32 = 10.5;

/// A toggle at `at`, its box's top-left corner, `on` or off, lit by
/// `hover`.
pub fn toggle(
    scene: &mut Scene,
    pen: &mut Pen,
    look: Look,
    at: Point,
    on: bool,
    hover: bool,
    c: Ink,
) {
    let (k, hv) = (level(on), level(hover));
    let mut b = Box_ { scene, at };
    match look {
        Look::Soft => {
            b.rect(
                (0.0, 2.0),
                (32.0, 16.0),
                8.0,
                c.at(c.ink.mix(c.tone, k), 0.12 + c.wash(0.5) * k + 0.06 * hv),
            );
            let knob = if c.light {
                c.knob
            } else {
                c.faint.mix(c.ink, k)
            };
            b.dot((8.0 + 16.0 * k, 10.0), 6.0, c.at(knob, 1.0));
            b.ring((8.0 + 16.0 * k, 10.0), 6.0, 1.0, c.at(c.rim, 1.0));
        }
        Look::Bold => {
            b.rect(
                (0.0, 0.0),
                TOGGLE,
                10.0,
                c.at(c.ink.mix(c.tone, k), 0.14 + 0.76 * k + 0.06 * hv),
            );
            b.rect((2.0 + 16.0 * k, 2.0), (16.0, 16.0), 8.0, c.at(WHITE, 1.0));
        }
        Look::Material => {
            b.rect((0.0, 0.0), TOGGLE, 10.0, c.at(c.tone, k));
            let edge = c.at(c.ink, (1.0 - k) * (0.4 + 0.2 * hv));
            b.stroke((0.75, 0.75), (34.5, 18.5), 9.25, 1.5, edge);
            b.dot(
                (10.0 + 16.0 * k, 10.0),
                4.5 + 2.5 * k,
                c.at(c.faint.mix(c.tint, k), 1.0),
            );
        }
        Look::Square => {
            b.rect((1.0, 1.0), (18.0, 18.0), 3.0, c.at(c.tone, k));
            let edge = c.at(c.ink, (1.0 - k) * (0.4 + 0.25 * hv));
            b.stroke((1.5, 1.5), (17.0, 17.0), 2.5, 1.5, edge);
            if on {
                let tick = b.point((10.0, 10.0));
                pen.text(b.scene, "✓", tick, 13.0, c.at(c.tint, 1.0));
            }
        }
        Look::Line => {
            b.rect(
                (2.0, 9.5),
                (30.0, 1.0),
                0.0,
                c.at(c.ink.mix(c.tone, k), 0.25 + 0.6 * k),
            );
            b.dot(
                (7.0 + 20.0 * k, 10.0),
                4.0 + hv,
                c.at(c.faint.mix(c.tone, k), 1.0),
            );
        }
        Look::Field => {
            b.rect((0.0, 1.0), (36.0, 18.0), 6.0, c.at(c.ink, 0.07 + 0.04 * hv));
            b.rect((0.0, 1.0), (36.0 * k, 18.0), 6.0, c.at(c.tone, c.wash(0.4)));
            b.rect((2.0 + 30.0 * k, 5.0), (2.0, 10.0), 1.0, c.at(c.ink, 0.8));
        }
        Look::Dots => {
            let ring = c.at(c.ink.mix(c.tone, k), 0.45 + 0.55 * k + 0.15 * hv);
            b.ring((10.0, 10.0), 8.25, 1.5, ring);
            b.dot((10.0, 10.0), 4.5 * k, c.at(c.tone, 1.0));
        }
        Look::Labels => {
            b.rect(
                (0.0, 1.0),
                (36.0, 18.0),
                9.0,
                c.at(c.ink.mix(c.tone, k), 0.08 + c.wash(0.3) * k + 0.06 * hv),
            );
            let middle = b.point((18.0, 10.0));
            let (word, color) = if on {
                ("ON", c.at(c.ink, 1.0))
            } else {
                ("OFF", c.at(c.faint, 1.0))
            };
            pen.text(b.scene, word, middle, 8.5, color);
        }
        Look::Glow => {
            b.rect((0.0, 2.0), (34.0, 16.0), 8.0, c.at(BLACK, c.deep(0.4)));
            b.stroke(
                (0.5, 2.5),
                (33.0, 15.0),
                7.5,
                1.0,
                c.at(c.ink, 0.12 + 0.1 * hv),
            );
            b.dot((9.0 + 16.0 * k, 10.0), 11.0, c.at(c.tone, 0.3 * k));
            b.dot(
                (9.0 + 16.0 * k, 10.0),
                5.5,
                c.at(c.faint.mix(c.tone, k), 1.0),
            );
        }
        Look::Hardware => {
            b.rect((0.0, 2.0), (36.0, 16.0), 4.0, c.at(BLACK, c.deep(0.45)));
            b.rect((2.0 + 16.0 * k, 3.5), (16.0, 13.0), 3.0, c.at(c.cap, 1.0));
            b.stroke(
                (2.0 + 16.0 * k, 3.5),
                (16.0, 13.0),
                3.0,
                1.0,
                c.at(c.ink, 0.15 + 0.15 * hv),
            );
            b.dot(
                (10.0 + 16.0 * k, 10.0),
                2.0,
                c.at(c.faint.mix(c.tone, k), 1.0),
            );
        }
        Look::Outline => {
            let edge = c.at(c.ink.mix(c.tone, k), 0.45 + 0.55 * k + 0.1 * hv);
            b.stroke((1.0, 3.0), (34.0, 14.0), 7.0, 1.5, edge);
            let x = 8.0 + 20.0 * k;
            b.ring((x, 10.0), 4.0, 1.5, edge);
            b.dot((x, 10.0), 2.0 * k, c.at(c.tone, 1.0));
        }
        Look::Brutal => {
            let ink = c.at(c.ink, 1.0);
            b.rect((3.0, 4.0), (32.0, 15.0), 0.0, ink);
            b.rect(
                (1.0, 2.0),
                (32.0, 15.0),
                0.0,
                c.at(c.tint.mix(c.tone, k), 1.0),
            );
            b.stroke((1.0, 2.0), (32.0, 15.0), 0.0, 2.0, ink);
            b.rect((4.0 + 14.0 * k, 5.0), (12.0, 9.0), 0.0, ink);
        }
        Look::Retro => {
            b.rect((0.0, 2.0), (36.0, 16.0), 0.0, c.face());
            b.bevel((0.0, 2.0), (36.0, 16.0), !on, c.bevel());
            let lamp = c.at(c.ink.mix(c.tone, k), 0.35 + 0.65 * k + 0.1 * hv);
            b.dot((18.0 + k, 10.0 + k), 3.0, lamp);
        }
        Look::Terminal => {
            b.brackets((2.0, 34.0), (3.0, 17.0), c.at(c.ink, 0.7 + 0.3 * hv));
            b.rect((10.0, 5.0), (16.0, 10.0), 0.0, c.at(c.tone, k));
            b.rect(
                (10.0, 13.5),
                (16.0, 1.5),
                0.0,
                c.at(c.ink, 0.45 * (1.0 - k)),
            );
        }
        Look::Neumorph => {
            let (shadow, light) = c.relief();
            b.inset((0.0, 3.0), (36.0, 14.0), 7.0, c.at(c.tint, 1.0), shadow);
            b.rect((1.0, 4.5), (35.0, 12.5), 6.0, c.at(c.tone, 0.85 * k));
            let x = 9.0 + 18.0 * k;
            b.knob((x, 10.0), 6.0, c.at(c.tint, 1.0), (shadow, light));
            b.dot((x, 10.0), 2.0 * k + hv, c.at(c.tone, 1.0));
        }
        Look::Bars => {
            for i in 0..4 {
                let h = 5.0 + 4.0 * i as f32;
                let a = 0.25 + 0.75 * k + 0.1 * hv;
                b.rect(
                    (4.0 + 8.0 * i as f32, 18.0 - h),
                    (5.0, h),
                    1.0,
                    c.at(c.ink.mix(c.tone, k), a),
                );
            }
        }
        Look::Capsule => {
            let track = c.at(c.ink.mix(c.tone, k), 0.12 + c.wash(0.6) * k + 0.06 * hv);
            b.rect((0.0, 1.0), TOGGLE_CAPSULE, 9.0, track);
            let x = 2.0 + 12.0 * k;
            b.rect((x, 3.0), (20.0, 14.0), 7.0, c.at(c.knob, 1.0));
            b.stroke((x, 3.0), (20.0, 14.0), 7.0, 1.0, c.at(c.rim, 1.0));
        }
        Look::Minimal => {
            b.rect((3.0, 9.5), (30.0, 1.0), 0.0, c.at(c.ink, 0.3));
            b.rect((3.0, 9.5), (30.0 * k, 1.0), 0.0, c.at(c.tone, 1.0));
            let tick = c.at(c.faint.mix(c.tone, k), 1.0);
            b.rect(
                (5.0 + 24.0 * k, 4.0 - hv),
                (2.0, 12.0 + 2.0 * hv),
                1.0,
                tick,
            );
        }
    }
}

/// The capsule toggle's track: the toggle's box, less a pixel above and
/// below.
const TOGGLE_CAPSULE: (f32, f32) = (36.0, 18.0);

/// A slider at `at`, its box's top-left corner, `width` long, filled to
/// `t` from 0 to 1, lit by `hover`, and grown or ringed while `held`.
pub fn slider(
    scene: &mut Scene,
    look: Look,
    at: Point,
    width: f32,
    t: f32,
    hover: bool,
    held: bool,
    c: Ink,
) {
    let t = t.clamp(0.0, 1.0);
    let (hover, held) = (level(hover), level(held));
    let hv = f32::max(hover, held);
    let x = width * t;
    let mut b = Box_ { scene, at };
    match look {
        Look::Soft => {
            b.track(
                (9.0, 2.0),
                (width, x),
                1.0,
                c.at(c.ink, 0.14),
                c.at(c.tone, 1.0),
            );
            b.dot((x, 10.0), 5.0 + 1.5 * hv, c.at(c.knob, 1.0));
            b.ring((x, 10.0), 5.0 + 1.5 * hv, 1.0, c.at(c.rim, 1.0));
        }
        Look::Bold => {
            let th = 8.0 + 2.0 * hv;
            b.rect(
                (0.0, 10.0 - th / 2.0),
                (width, th),
                th / 2.0,
                c.at(c.ink, 0.1),
            );
            b.rect(
                (0.0, 10.0 - th / 2.0),
                (x.max(th), th),
                th / 2.0,
                c.at(c.tone, 1.0),
            );
            b.dot(
                (x.max(th) - th / 2.0, 10.0),
                th / 2.0 - 2.0,
                c.at(WHITE, 1.0),
            );
        }
        Look::Material => {
            b.rect((0.0, 4.0), (x - 6.0, 12.0), 4.0, c.at(c.tone, 1.0));
            let rest = (x + 6.0).min(width);
            b.rect((rest, 6.0), (width - x - 6.0, 8.0), 3.0, c.at(c.ink, 0.12));
            let handle = (x - 2.0 + 0.5 * held, -hover);
            b.rect(
                handle,
                (4.0 - held, 20.0 + 2.0 * hover),
                2.0,
                c.at(c.tone, 1.0),
            );
        }
        Look::Square => {
            b.track(
                (9.0, 2.0),
                (width, x),
                0.0,
                c.at(c.ink, 0.18),
                c.at(c.tone, 1.0),
            );
            let s = 12.0 + 2.0 * hover;
            b.rect(
                (x - 6.0 - hover, 4.0 - hover),
                (s, s),
                3.0,
                c.at(c.knob, 1.0),
            );
            b.stroke(
                (x - 6.0 - hover, 4.0 - hover),
                (s, s),
                3.0,
                1.0,
                c.at(c.rim, 1.0),
            );
            b.stroke((x - 8.5, 1.5), (17.0, 17.0), 4.0, 1.5, c.at(c.tone, held));
        }
        Look::Line => {
            // A tick for every fourteenth, the odd ones shorter, the ones
            // passed lit.
            let ticks = 14;
            for i in 0..=ticks {
                let lit = i as f32 / ticks as f32 <= t + 1e-6;
                let odd = i % 2 == 1;
                let color = c.at(c.ink.mix(c.tone, level(lit)), if lit { 0.9 } else { 0.2 });
                let y = if odd { 14.0 } else { 13.0 };
                let h = if odd { 3.0 } else { 5.0 };
                b.rect(
                    (width * i as f32 / ticks as f32 - 0.5, y),
                    (1.0, h),
                    0.0,
                    color,
                );
            }
            b.track(
                (8.0, 1.0),
                (width, x),
                0.0,
                c.at(c.ink, 0.18),
                c.at(c.tone, 1.0),
            );
            b.dot((x, 8.5), 4.0 + hover, c.at(c.knob, 1.0));
            b.ring((x, 8.5), 4.0 + hover, 1.0, c.at(c.rim, 1.0));
        }
        Look::Field => {
            b.rect(
                (0.0, 0.0),
                (width, 20.0),
                6.0,
                c.at(c.ink, 0.07 + 0.04 * hover),
            );
            b.rect(
                (0.0, 0.0),
                (x, 20.0),
                6.0,
                c.at(c.tone, c.wash(0.4 + 0.15 * held)),
            );
            let mark = if t > 0.02 && t < 0.98 { 0.8 } else { 0.0 };
            b.rect((x - 1.0, 4.0), (2.0, 12.0), 1.0, c.at(c.ink, mark));
        }
        Look::Dots => {
            let segs = 14;
            let lit = (t * (segs - 1) as f32).round() as usize;
            for i in 0..segs {
                let on = i <= lit;
                let last = level(i == lit);
                let r = 2.5 + if on { 0.8 } else { 0.0 } + (1.5 + held) * last * (0.5 + 0.5 * hv);
                let color = c.at(
                    c.ink.mix(c.tone, level(on)),
                    if on { 1.0 } else { 0.2 + 0.08 * hover },
                );
                b.dot(
                    (4.0 + i as f32 * (width - 8.0) / (segs - 1) as f32, 10.0),
                    r,
                    color,
                );
            }
        }
        Look::Labels => {
            b.track(
                (9.0, 2.0),
                (width, x),
                1.0,
                c.at(c.ink, 0.14),
                c.at(c.tone, 1.0),
            );
            b.dot((x, 10.0), 7.0 + hover, c.at(c.tint, 1.0));
            b.dot((x, 10.0), 5.0 + hover, c.at(c.tone, 1.0));
        }
        Look::Glow => {
            b.rect((0.0, 7.0), (width, 6.0), 3.0, c.at(BLACK, c.deep(0.4)));
            b.rect((0.0, 8.5), (x, 3.0), 1.5, c.at(c.tone, 0.85));
            b.dot((x, 10.0), 11.0 + 2.0 * held, c.at(c.tone, 0.25 + 0.1 * hv));
            b.dot((x, 10.0), 5.5, c.at(c.tone, 1.0));
        }
        Look::Hardware => {
            let fx = 7.0 + t * (width - 14.0);
            b.rect((0.0, 8.0), (width, 4.0), 2.0, c.at(BLACK, c.deep(0.45)));
            b.rect((0.0, 9.0), (fx, 2.0), 1.0, c.at(c.tone, 0.8));
            b.rect((fx - 7.0, 1.0), (14.0, 18.0), 3.0, c.at(c.cap, 1.0));
            b.stroke(
                (fx - 7.0, 1.0),
                (14.0, 18.0),
                3.0,
                1.0,
                c.at(c.ink, 0.15 + 0.2 * hover + if c.light { 0.15 } else { 0.0 }),
            );
            b.rect(
                (fx - 4.0, 9.5),
                (8.0, 1.0),
                0.0,
                c.at(c.ink.mix(c.tone, held), 1.0),
            );
        }
        Look::Outline => {
            b.stroke((0.0, 7.0), (width, 6.0), 3.0, 1.0, c.at(c.ink, 0.35));
            b.rect(
                (1.5, 8.5),
                ((x - 1.5).max(0.0), 3.0),
                1.5,
                c.at(c.tone, 0.9),
            );
            b.dot((x, 10.0), 6.0 + hv, c.at(c.tint, 1.0));
            b.ring((x, 10.0), 6.0 + hv, 1.5, c.at(c.tone, 1.0));
        }
        Look::Brutal => {
            let ink = c.at(c.ink, 1.0);
            b.rect((2.0, 8.0), (width, 8.0), 0.0, ink);
            b.rect((0.0, 6.0), (width, 8.0), 0.0, c.at(c.tint, 1.0));
            b.rect((0.0, 6.0), (x, 8.0), 0.0, c.at(c.tone, 1.0));
            b.stroke((0.0, 6.0), (width, 8.0), 0.0, 2.0, ink);
            let kx = (x - 6.0).clamp(0.0, width - 12.0);
            b.rect((kx + 2.0, 3.0 + held), (12.0, 16.0), 0.0, ink);
            b.rect(
                (kx + held, 1.0 + held),
                (12.0, 16.0),
                0.0,
                c.at(c.tint, 1.0),
            );
            b.stroke((kx + held, 1.0 + held), (12.0, 16.0), 0.0, 2.0, ink);
        }
        Look::Retro => {
            b.rect((0.0, 8.0), (width, 4.0), 0.0, c.at(BLACK, c.deep(0.25)));
            b.bevel((0.0, 8.0), (width, 4.0), false, c.bevel());
            b.rect(
                (1.0, 9.0),
                ((x - 1.0).max(0.0), 2.0),
                0.0,
                c.at(c.tone, 0.9),
            );
            let tx = (x - 5.0).clamp(0.0, width - 10.0);
            b.rect((tx, 1.0), (10.0, 18.0), 0.0, c.face());
            b.bevel((tx, 1.0), (10.0, 18.0), held < 0.5, c.bevel());
            let (_, shade) = c.bevel();
            b.rect((tx + 3.0, 7.0), (4.0, 1.0), 0.0, shade);
            b.rect((tx + 3.0, 10.0), (4.0, 1.0), 0.0, shade);
            b.rect((tx + 3.0, 13.0), (4.0, 1.0), 0.0, shade);
        }
        Look::Terminal => {
            b.brackets((0.0, width), (2.0, 18.0), c.at(c.ink, 0.7 + 0.3 * hover));
            let room = width - 12.0;
            let n = (room / 8.0).floor().max(1.0) as usize;
            let cw = (room - 2.0 * (n - 1) as f32) / n as f32;
            for i in 0..n {
                let cx = 6.0 + i as f32 * (cw + 2.0);
                if (i as f32 + 0.5) / n as f32 <= t {
                    b.rect((cx, 5.0), (cw, 10.0), 0.0, c.at(c.tone, 1.0));
                } else {
                    b.rect((cx, 13.0), (cw, 2.0), 0.0, c.at(c.ink, 0.3));
                }
            }
        }
        Look::Neumorph => {
            let (shadow, light) = c.relief();
            b.inset((0.0, 6.0), (width, 8.0), 4.0, c.at(c.tint, 1.0), shadow);
            b.rect(
                (1.0, 7.5),
                ((x - 1.0).max(0.0), 6.5),
                3.0,
                c.at(c.tone, 0.85),
            );
            b.knob((x, 10.0), 7.0 + held, c.at(c.tint, 1.0), (shadow, light));
            b.dot((x, 10.0), 2.5 + hover, c.at(c.tone, 1.0));
        }
        Look::Bars => {
            let n = ((width / 6.0).floor() as usize).max(2);
            let step = width / n as f32;
            for i in 0..n {
                let h = 4.0 + 14.0 * i as f32 / (n - 1) as f32;
                let lit = (i as f32 + 0.5) / n as f32 <= t;
                let color = if lit {
                    c.at(c.tone, 1.0)
                } else {
                    c.at(c.ink, 0.18 + 0.08 * hover)
                };
                b.rect(
                    (i as f32 * step, 19.0 - h),
                    ((step - 2.0).max(1.0), h),
                    1.0,
                    color,
                );
            }
        }
        Look::Capsule => {
            b.track(
                (8.0, 4.0),
                (width, x),
                2.0,
                c.at(c.ink, 0.14),
                c.at(c.tone, 1.0),
            );
            let kx = x - 11.0 - hv;
            b.rect((kx, 3.0), (22.0 + 2.0 * hv, 14.0), 7.0, c.at(c.knob, 1.0));
            b.stroke(
                (kx, 3.0),
                (22.0 + 2.0 * hv, 14.0),
                7.0,
                1.0,
                c.at(c.rim, 1.0),
            );
            b.rect((x - 4.0, 9.5), (8.0, 1.0), 0.5, c.at(c.tone, 1.0));
        }
        Look::Minimal => {
            b.rect((0.0, 10.0), (width, 1.0), 0.0, c.at(c.ink, 0.22));
            b.rect((0.0, 10.0), (x, 1.0), 0.0, c.at(c.tone, 1.0));
            b.rect(
                (x - 1.0, 3.0 - hv),
                (2.0, 14.0 + 2.0 * hv),
                1.0,
                c.at(c.tone, 1.0),
            );
        }
    }
}

/// A choice between `words` at `at`, its box's top-left corner, `width`
/// wide: `chosen` is the one chosen, if any is, and `hover` the one under
/// the pointer.
pub fn choice(
    scene: &mut Scene,
    pen: &mut Pen,
    look: Look,
    at: Point,
    width: f32,
    words: &[&str],
    chosen: Option<usize>,
    hover: Option<usize>,
    c: Ink,
) {
    crossed_choice(
        scene,
        pen,
        look,
        at,
        width,
        words,
        chosen,
        hover,
        &[],
        &[],
        c,
    );
}

/// The radius of the dot before a choice's word, and the room between the
/// two.
const DOT: f32 = 3.0;
const DOT_GAP: f32 = 5.0;

/// [`choice`] with the words that `crossed` marks faint and crossed out,
/// as the NZXT panel's chips cross out a mode that can't be run, as the
/// power mode's slider does. A press on one is for the caller to ignore,
/// and the caller passes no `hover` for one, which would light it. Each
/// word that `dots` gives a colour has a dot in it before the word, the
/// two together in the middle of its part, as the NZXT modes have theirs.
pub fn crossed_choice(
    scene: &mut Scene,
    pen: &mut Pen,
    look: Look,
    at: Point,
    width: f32,
    words: &[&str],
    chosen: Option<usize>,
    hover: Option<usize>,
    crossed: &[bool],
    dots: &[Rgba],
    c: Ink,
) {
    let n = words.len().max(1);
    let seg = width / n as f32;
    let any = level(chosen.is_some());
    let pick = chosen.unwrap_or(0) as f32 * seg;
    let s = |i: usize| level(chosen == Some(i));
    // A chosen segment that fills its part of the box rounds off only where
    // the box does, and meets the next segment square.
    let ends = |r: f32| {
        let first = if chosen.unwrap_or(0) == 0 { r } else { 0.0 };
        let last = if chosen.unwrap_or(0) + 1 == n { r } else { 0.0 };
        [first, last, last, first]
    };
    let h = |i: usize| level(hover == Some(i));
    // The words: faint, lighter under the pointer and chosen, or for the
    // looks whose chosen word stands out, in their own colour.
    let plain = |i: usize| c.at(c.faint.mix(c.ink, f32::max(s(i), h(i))), 1.0);
    let standing = move |i: usize, own: Rgba| c.at((c.faint.mix(c.ink, h(i))).mix(own, s(i)), 1.0);
    let mut words_y = 11.0;
    let mut color: Box<dyn Fn(usize) -> Rgba> = Box::new(plain);
    {
        let mut b = Box_ { scene, at };
        match look {
            Look::Soft => {
                b.rect((0.0, 0.0), (width, 22.0), 11.0, c.at(c.ink, 0.06));
                // On a light surface, the chosen one a white pill on the
                // grey, as light schemes have it.
                let (fill, a) = if c.light {
                    (c.knob, any)
                } else {
                    (c.tone, 0.3 * any)
                };
                b.rect((2.0 + pick, 2.0), (seg - 4.0, 18.0), 9.0, c.at(fill, a));
                b.stroke(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    9.0,
                    1.0,
                    c.at(c.rim, any),
                );
            }
            Look::Bold => {
                b.rect((0.0, 0.0), (width, 22.0), 11.0, c.at(c.ink, 0.08));
                b.rect((2.0 + pick, 2.0), (seg - 4.0, 18.0), 9.0, c.at(c.tone, any));
                color = Box::new(move |i| standing(i, c.tint));
            }
            Look::Material => {
                // To the middle of the line round the box, and of a divider.
                let [first, last, ..] = ends(1.0);
                let left = 0.5 + 0.5 * first;
                b.corners(
                    (pick + left, 1.0),
                    (seg - left - 0.5 - 0.5 * last, 20.0),
                    ends(10.0),
                    c.at(c.tone, c.wash(0.28) * any),
                );
                b.stroke(
                    (0.75, 0.75),
                    (width - 1.5, 20.5),
                    10.25,
                    1.5,
                    c.at(c.ink, 0.35),
                );
                for k in 1..n {
                    b.rect(
                        (seg * k as f32 - 0.5, 1.0),
                        (1.0, 20.0),
                        0.0,
                        c.at(c.ink, 0.35),
                    );
                }
            }
            Look::Square => {
                b.rect((0.0, 0.0), (width, 22.0), 4.0, c.at(c.ink, 0.06));
                b.rect(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    3.0,
                    c.at(c.tone, c.wash(0.3) * any),
                );
            }
            Look::Line => {
                b.rect((0.0, 21.0), (width, 1.0), 0.0, c.at(c.ink, 0.1));
                b.rect(
                    (pick + 8.0, 19.5),
                    (seg - 16.0, 2.0),
                    1.0,
                    c.at(c.tone, any),
                );
                words_y = 10.0;
            }
            Look::Field => {
                b.rect((0.0, 0.0), (width, 22.0), 6.0, c.at(c.ink, 0.07));
                b.corners(
                    (pick, 0.0),
                    (seg, 22.0),
                    ends(6.0),
                    c.at(c.tone, c.wash(0.4) * any),
                );
            }
            Look::Dots => {
                b.dot((pick + seg / 2.0, 19.5), 2.0, c.at(c.tone, any));
                words_y = 9.0;
            }
            Look::Labels => {
                for i in 0..n {
                    let fill = c.at(
                        c.ink.mix(c.tone, s(i)),
                        0.06 + 0.03 * h(i) + c.wash(0.19) * s(i),
                    );
                    b.rect((i as f32 * seg + 2.0, 1.0), (seg - 4.0, 20.0), 10.0, fill);
                }
            }
            Look::Glow => {
                b.rect(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    6.0,
                    c.at(c.tone, c.wash(0.15) * any),
                );
                b.rect(
                    (pick + 6.0, 19.0),
                    (seg - 12.0, 2.0),
                    1.0,
                    c.at(c.tone, any),
                );
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Hardware => {
                b.rect((0.0, 0.0), (width, 22.0), 4.0, c.at(BLACK, c.deep(0.4)));
                b.rect((2.0 + pick, 2.0), (seg - 4.0, 18.0), 3.0, c.at(c.cap, any));
                b.stroke(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    3.0,
                    1.0,
                    c.at(c.ink, 0.15 * any),
                );
                for k in 1..n {
                    b.rect(
                        (seg * k as f32 - 0.5, 6.0),
                        (1.0, 10.0),
                        0.0,
                        c.at(c.ink, 0.12),
                    );
                }
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Outline => {
                b.stroke(
                    (0.75, 0.75),
                    (width - 1.5, 20.5),
                    6.0,
                    1.0,
                    c.at(c.ink, 0.3),
                );
                b.stroke(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    5.0,
                    1.5,
                    c.at(c.tone, any),
                );
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Brutal => {
                let ink = c.at(c.ink, 1.0);
                b.rect((2.0, 2.0), (width - 2.0, 20.0), 0.0, ink);
                b.rect((0.0, 0.0), (width - 2.0, 20.0), 0.0, c.at(c.tint, 1.0));
                let last = chosen.unwrap_or(0) + 1 == n;
                let w = if last { seg - 2.0 } else { seg };
                b.rect((pick, 0.0), (w, 20.0), 0.0, c.at(c.tone, any));
                b.stroke((0.0, 0.0), (width - 2.0, 20.0), 0.0, 2.0, ink);
                for k in 1..n {
                    b.rect((seg * k as f32 - 1.0, 0.0), (2.0, 20.0), 0.0, ink);
                }
                color = Box::new(move |i| standing(i, c.tint));
                words_y = 10.0;
            }
            Look::Retro => {
                for i in 0..n {
                    let x = i as f32 * seg;
                    b.rect((x + 1.0, 1.0), (seg - 2.0, 20.0), 0.0, c.face());
                    b.bevel(
                        (x + 1.0, 1.0),
                        (seg - 2.0, 20.0),
                        chosen != Some(i),
                        c.bevel(),
                    );
                }
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Terminal => {
                b.brackets(
                    (pick + 6.0, pick + seg - 6.0),
                    (3.0, 19.0),
                    c.at(c.tone, any),
                );
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Neumorph => {
                let relief = c.relief();
                b.inset((0.0, 0.0), (width, 22.0), 8.0, c.at(c.tint, 1.0), relief.0);
                let lifted = (
                    relief.0.alpha(relief.0.a as f32 / 255.0 * any),
                    relief.1.alpha(relief.1.a as f32 / 255.0 * any),
                );
                b.raised(
                    (3.0 + pick, 3.0),
                    (seg - 6.0, 16.0),
                    6.0,
                    c.at(c.tint, any),
                    lifted,
                );
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Bars => {
                for i in 0..n {
                    let lit = s(i);
                    for j in 0..3 {
                        let h = 2.0 + 2.0 * j as f32;
                        let x = i as f32 * seg + seg / 2.0 - 6.0 + 4.0 * j as f32;
                        let color = c.at(c.ink.mix(c.tone, lit), 0.25 + 0.75 * lit);
                        b.rect((x, 21.0 - h), (3.0, h), 0.5, color);
                    }
                }
                words_y = 8.0;
                color = Box::new(move |i| standing(i, c.tone));
            }
            Look::Capsule => {
                b.rect((0.0, 0.0), (width, 22.0), 11.0, c.at(c.ink, 0.08));
                b.rect((2.0 + pick, 2.0), (seg - 4.0, 18.0), 9.0, c.at(c.tone, any));
                color = Box::new(move |i| standing(i, c.tint));
            }
            Look::Minimal => {
                for k in 1..n {
                    b.rect(
                        (seg * k as f32 - 0.5, 6.0),
                        (1.0, 10.0),
                        0.0,
                        c.at(c.ink, 0.2),
                    );
                }
                color = Box::new(move |i| standing(i, c.ink));
            }
        }
    }
    for (i, word) in words.iter().enumerate() {
        let mut middle = Point::new(at.x + seg * (i as f32 + 0.5), at.y + words_y);
        let struck = crossed.get(i).copied().unwrap_or(false);
        if let Some(&dot) = dots.get(i) {
            let room = 2.0 * DOT + DOT_GAP;
            let x = middle.x - (room + pen.width(word, WORD)) / 2.0 + DOT;
            let a = if struck { 0.4 } else { 1.0 };
            scene.push(Circle {
                center: Point::new(x, middle.y),
                r: DOT,
                color: c.at(dot, a),
            });
            middle.x += room / 2.0;
        }
        if !struck {
            pen.text(scene, word, middle, WORD, color(i));
            continue;
        }
        let ink = c.at(c.faint, 0.7);
        pen.text(scene, word, middle, WORD, ink);
        let (half, y) = (pen.width(word, WORD) / 2.0, pen.capitals(middle.y, WORD));
        scene.push(RoundedRect {
            p0: Point::new(middle.x - half, y - 0.5),
            p1: Point::new(middle.x + half, y + 0.5),
            radii: [0.5; 4],
            color: ink,
        });
    }
}

/// The room a button's word keeps from either side of its box.
const BUTTON_PAD: f32 = 10.0;

/// A button that says `word` at `at`, its box's top-left corner, `width`
/// wide and [`CHOICE`] high, lit by `hover`. A panel draws it in the
/// choice's look: a button is a choice of one that acts rather than stays
/// chosen, and so the two read as one design. The word is cut short where
/// the box is too narrow for it.
pub fn button(
    scene: &mut Scene,
    pen: &mut Pen,
    look: Look,
    at: Point,
    width: f32,
    word: &str,
    hover: bool,
    c: Ink,
) {
    let (color, middle) = button_box(scene, look, at, width, hover, c);
    let (text, size) = button_word(look, word);
    let room = width - 2.0 * BUTTON_PAD - lamp(look);
    let text = pen.fit_in(crate::fonts::Family::Sans, &text, room, size);
    pen.text(scene, &text, middle, size, color);
}

/// How [`button`] writes `word` in `look`, and at what size.
fn button_word(look: Look, word: &str) -> (String, f32) {
    match look {
        // As its toggle says ON and OFF.
        Look::Labels => (word.to_uppercase(), 8.5),
        _ => (word.to_owned(), WORD),
    }
}

/// How wide [`button`] needs to be in `look` to show `word` whole, as
/// `pen` measures it: its word, the room it keeps from either side, and
/// Hardware's and Field's mark, rounded up to a whole logical pixel.
pub fn button_width(pen: &mut Pen, look: Look, word: &str) -> f32 {
    let (text, size) = button_word(look, word);
    (pen.width(&text, size) + 2.0 * BUTTON_PAD + lamp(look)).ceil()
}

/// How wide [`choice`] needs to be to show each of `words` whole, as `pen`
/// measures them: a segment for each, as wide as the widest word and the
/// room a button keeps from either side of its own, rounded up to a whole
/// logical pixel. No look's marks reach into that room from a segment's
/// edge as far as its word, so it is the same in each.
pub fn choice_width(pen: &mut Pen, words: &[&str]) -> f32 {
    let widest = (words.iter()).fold(0.0, |most: f32, w| most.max(pen.width(w, WORD)));
    ((widest + 2.0 * BUTTON_PAD) * words.len() as f32).ceil()
}

/// The side of the symbol on a button, as a choice's word is about as
/// high.
const BUTTON_SYMBOL: f32 = 14.0;

/// A button with `symbol` on it in place of a word, as [`button`] draws
/// one, for a control that a picture says better, as a player's are.
pub fn symbol_button(
    scene: &mut Scene,
    pen: &mut Pen,
    look: Look,
    at: Point,
    width: f32,
    symbol: Symbol,
    hover: bool,
    c: Ink,
) {
    let (color, middle) = button_box(scene, look, at, width, hover, c);
    pen.icon(scene, symbol, middle, BUTTON_SYMBOL, color);
}

/// The room Hardware's lamp and Field's mark take at a button's left.
fn lamp(look: Look) -> f32 {
    match look {
        Look::Hardware | Look::Field => 6.0,
        _ => 0.0,
    }
}

/// A button's box, as [`button`] has it, and the colour and the middle of
/// the word or the symbol it holds.
fn button_box(
    scene: &mut Scene,
    look: Look,
    at: Point,
    w: f32,
    hover: bool,
    c: Ink,
) -> (Rgba, Point) {
    let hv = level(hover);
    let mut word_y = 11.0;
    let mut color = c.at(c.ink, 0.8 + 0.2 * hv);
    {
        let mut b = Box_ { scene, at };
        match look {
            Look::Soft => {
                b.rect((0.0, 0.0), (w, 22.0), 11.0, c.at(c.ink, 0.07 + 0.05 * hv));
            }
            Look::Bold => {
                b.rect((0.0, 0.0), (w, 22.0), 11.0, c.at(c.tone, 0.85 + 0.15 * hv));
                color = c.at(c.tint, 1.0);
            }
            Look::Material => {
                b.rect(
                    (1.0, 1.0),
                    (w - 2.0, 20.0),
                    10.0,
                    c.at(c.tone, c.wash(0.14) * hv),
                );
                b.stroke((0.75, 0.75), (w - 1.5, 20.5), 10.25, 1.5, c.at(c.ink, 0.35));
                color = c.at(c.tone, 1.0);
            }
            Look::Square => {
                b.rect((0.0, 0.0), (w, 22.0), 4.0, c.at(c.ink, 0.07 + 0.05 * hv));
                b.stroke(
                    (0.75, 0.75),
                    (w - 1.5, 20.5),
                    3.5,
                    1.5,
                    c.at(c.ink.mix(c.tone, hv), 0.25 + 0.35 * hv),
                );
            }
            Look::Line => {
                b.rect((0.0, 21.0), (w, 1.0), 0.0, c.at(c.ink, 0.15));
                b.rect((8.0, 19.5), (w - 16.0, 2.0), 1.0, c.at(c.tone, hv));
                word_y = 10.0;
            }
            Look::Field => {
                b.rect((0.0, 0.0), (w, 22.0), 6.0, c.at(c.ink, 0.07 + 0.04 * hv));
                b.rect((0.0, 0.0), (w, 22.0), 6.0, c.at(c.tone, c.wash(0.25) * hv));
                b.rect((5.0, 5.0), (2.0, 12.0), 1.0, c.at(c.ink, 0.5 + 0.3 * hv));
            }
            Look::Dots => {
                b.dot(
                    (w / 2.0, 19.5),
                    2.0,
                    c.at(c.ink.mix(c.tone, hv), 0.3 + 0.7 * hv),
                );
                word_y = 9.0;
            }
            Look::Labels => {
                b.rect(
                    (2.0, 1.0),
                    (w - 4.0, 20.0),
                    10.0,
                    c.at(c.ink.mix(c.tone, hv), 0.07 + c.wash(0.15) * hv),
                );
            }
            Look::Glow => {
                b.rect((0.0, 0.0), (w, 22.0), 6.0, c.at(BLACK, c.deep(0.4)));
                b.stroke(
                    (0.5, 0.5),
                    (w - 1.0, 21.0),
                    5.5,
                    1.0,
                    c.at(c.ink, 0.12 + 0.1 * hv),
                );
                b.rect(
                    (6.0, 19.0),
                    (w - 12.0, 2.0),
                    1.0,
                    c.at(c.tone, 0.3 + 0.7 * hv),
                );
                b.rect(
                    (2.0, 2.0),
                    (w - 4.0, 18.0),
                    4.5,
                    c.at(c.tone, c.wash(0.15) * hv),
                );
                color = c.at(c.ink.mix(c.tone, hv), 0.85 + 0.15 * hv);
            }
            Look::Hardware => {
                // A key in its groove, with a lamp as the toggle's rocker has.
                b.rect((0.0, 0.0), (w, 22.0), 4.0, c.at(BLACK, c.deep(0.4)));
                b.rect((2.0, 2.0), (w - 4.0, 18.0), 3.0, c.at(c.cap, 1.0));
                b.stroke(
                    (2.0, 2.0),
                    (w - 4.0, 18.0),
                    3.0,
                    1.0,
                    c.at(c.ink, 0.15 + 0.15 * hv),
                );
                b.dot((8.0, 11.0), 2.0, c.at(c.faint.mix(c.tone, hv), 1.0));
            }
            Look::Outline => {
                b.stroke(
                    (0.75, 0.75),
                    (w - 1.5, 20.5),
                    6.0,
                    1.0 + 0.5 * hv,
                    c.at(c.ink.mix(c.tone, hv), 0.3 + 0.7 * hv),
                );
                color = c.at(c.ink.mix(c.tone, hv), 0.8 + 0.2 * hv);
            }
            Look::Brutal => {
                let ink = c.at(c.ink, 1.0);
                b.rect((2.0, 2.0), (w - 2.0, 20.0), 0.0, ink);
                b.rect(
                    (0.0, 0.0),
                    (w - 2.0, 20.0),
                    0.0,
                    c.at(c.tint.mix(c.tone, 0.4 * hv), 1.0),
                );
                b.stroke((0.0, 0.0), (w - 2.0, 20.0), 0.0, 2.0, ink);
                color = ink;
                word_y = 10.0;
            }
            Look::Retro => {
                b.rect((1.0, 1.0), (w - 2.0, 20.0), 0.0, c.face());
                b.bevel((1.0, 1.0), (w - 2.0, 20.0), true, c.bevel());
                color = c.at(c.ink.mix(c.tone, hv), 1.0);
            }
            Look::Terminal => {
                b.brackets(
                    (2.0, w - 2.0),
                    (3.0, 19.0),
                    c.at(c.ink.mix(c.tone, hv), 0.6 + 0.4 * hv),
                );
            }
            Look::Neumorph => {
                let relief = c.relief();
                b.raised((3.0, 3.0), (w - 6.0, 16.0), 6.0, c.at(c.tint, 1.0), relief);
                color = c.at(c.ink.mix(c.tone, hv), 0.8 + 0.2 * hv);
            }
            Look::Bars => {
                for j in 0..3 {
                    let h = 2.0 + 2.0 * j as f32;
                    let x = w / 2.0 - 6.0 + 4.0 * j as f32;
                    let color = c.at(c.ink.mix(c.tone, hv), 0.25 + 0.75 * hv);
                    b.rect((x, 21.0 - h), (3.0, h), 0.5, color);
                }
                word_y = 8.0;
            }
            Look::Capsule => {
                b.rect((0.0, 0.0), (w, 22.0), 11.0, c.at(c.ink, 0.1 + 0.08 * hv));
                b.rect((2.0, 2.0), (w - 4.0, 18.0), 9.0, c.at(c.knob, 1.0));
                b.stroke((2.0, 2.0), (w - 4.0, 18.0), 9.0, 1.0, c.at(c.rim, 1.0));
                // The knob is the text's colour on a dark surface.
                color = if c.light {
                    c.at(c.ink, 0.85 + 0.15 * hv)
                } else {
                    c.at(c.tint, 1.0)
                };
            }
            Look::Minimal => {
                b.rect((BUTTON_PAD, 19.0), (w - 2.0 * BUTTON_PAD, 1.0), 0.0, {
                    c.at(c.ink.mix(c.tone, hv), 0.2 + 0.8 * hv)
                });
                color = c.at(c.faint.mix(c.ink, 0.5 + 0.5 * hv), 1.0);
                word_y = 10.0;
            }
        }
    }
    let middle = Point::new(at.x + (w + lamp(look)) / 2.0, at.y + word_y);
    (color, middle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::with_pen;

    #[test]
    fn every_look_reads_back_from_its_value() {
        for look in Look::ALL {
            assert_eq!(Look::from_value(look.value()), Some(look));
        }
        assert_eq!(Look::from_value("mixed"), None);
    }

    /// Every look of every control draws something, on and off, and
    /// nothing out of its box but a glow or a handle's overhang.
    #[test]
    fn every_look_draws_in_its_box() {
        with_pen(|pen| {
            let c = Ink::new(pen.theme, 1.0);
            let at = Point::new(100.0, 100.0);
            for look in Look::ALL {
                for (on, value) in [(false, 0.0), (true, 0.6)] {
                    let mut scene = Scene::new();
                    toggle(&mut scene, pen, look, at, on, false, c);
                    slider(&mut scene, look, at, 150.0, value, on, false, c);
                    choice(
                        &mut scene,
                        pen,
                        look,
                        at,
                        150.0,
                        &["A", "B"],
                        Some(1),
                        None,
                        c,
                    );
                    button(&mut scene, pen, look, at, 150.0, "Clear all", on, c);
                    assert!(!scene.shapes.is_empty(), "{look:?}");
                    for s in &scene.shapes {
                        let [p0, p1] = s.bounds();
                        assert!(p0.x >= 80.0 && p1.x <= 270.0, "{look:?}: {p0:?} {p1:?}");
                        assert!(p0.y >= 80.0 && p1.y <= 140.0, "{look:?}: {p0:?} {p1:?}");
                    }
                }
            }
        });
    }

    /// A button as wide as [`button_width`] gives writes its word whole in
    /// every look, Hardware's and Field's mark and Labels' capitals
    /// included; and a choice as wide as [`choice_width`] gives keeps each
    /// word a button's room from either side of its segment, which a
    /// choice's words have alike in every look.
    #[test]
    fn a_button_and_a_choice_as_wide_as_their_words_cut_none_short() {
        use crate::fonts::Family;
        use crate::testing::written_in;
        let c = Ink::new(&Theme::builtin(), 1.0);
        let at = Point::new(10.0, 10.0);
        for look in Look::ALL {
            let mut scene = Scene::new();
            with_pen(|pen| {
                let width = button_width(pen, look, "Clear all");
                button(&mut scene, pen, look, at, width, "Clear all", false, c);
            });
            let (word, size) = button_word(look, "Clear all");
            let written = written_in(&scene, Family::Sans, &word, size);
            assert_eq!(written.map(|w| w.len()), Some(1), "{look:?}");
        }
        let lengths = ["For 1 hour", "Until 08:00", "Until I stop"];
        with_pen(|pen| {
            let segment = choice_width(pen, &lengths) / lengths.len() as f32;
            for word in lengths {
                let room = segment - 2.0 * BUTTON_PAD;
                assert_eq!(pen.fit_in(Family::Sans, word, room, WORD), word);
            }
        });
    }

    /// On a light scheme's surface, as on a dark one's, each control of
    /// every look stands out: some pixel of it is a third of a channel's
    /// range from the surface at least.
    #[test]
    fn every_look_s_controls_show_on_a_light_surface_as_on_a_dark_one() {
        type Draw = fn(&mut Scene, &mut Pen, Look, Point, Ink);
        use crate::theme::schemes::{TONISH, named};
        let tonish = named(TONISH);
        for theme in [tonish.dark.theme, tonish.light.theme] {
            let c = Ink::new(&theme, 1.0);
            let at = Point::new(10.0, 10.0);
            for look in Look::ALL {
                let controls: [(&str, Draw); 5] = [
                    ("toggle on", |s, pen, l, at, c| {
                        toggle(s, pen, l, at, true, false, c)
                    }),
                    ("toggle off", |s, pen, l, at, c| {
                        toggle(s, pen, l, at, false, false, c)
                    }),
                    ("slider", |s, _, l, at, c| {
                        slider(s, l, at, 150.0, 0.6, false, false, c)
                    }),
                    ("choice", |s, pen, l, at, c| {
                        choice(s, pen, l, at, 150.0, &["A", "B"], Some(1), None, c)
                    }),
                    ("button", |s, pen, l, at, c| {
                        button(s, pen, l, at, 150.0, "Clear all", false, c)
                    }),
                ];
                for (name, draw) in controls {
                    let mut scene = Scene::new();
                    with_pen(|pen| draw(&mut scene, pen, look, at, c));
                    let (w, h) = (180, 50);
                    let bg = theme.surface;
                    let mut px = [bg.b, bg.g, bg.r, 255].repeat(w * h);
                    renderer::cpu::draw(&mut px, w, h, 1.0, &scene.shapes);
                    let most = (px.chunks(4))
                        .map(|p| {
                            let d = |a: u8, b: u8| a.abs_diff(b);
                            d(p[0], bg.b).max(d(p[1], bg.g)).max(d(p[2], bg.r))
                        })
                        .max()
                        .unwrap();
                    let light = theme.light;
                    // Some looks keep an off toggle quiet on a dark surface.
                    if light || name != "toggle off" {
                        assert!(most >= 85, "{look:?}'s {name}, light {light}: {most}");
                    }
                }
            }
        }
    }
}
