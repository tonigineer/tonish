//! How the controls on the settings and the widgets' panels look: twelve
//! families, each with a slider, a toggle and a choice built in a manner
//! none of the others has, so that one family for all three gives one
//! design. The settings' `controls` section picks one for each. Each family
//! has a button too, which takes the choice's family.
//!
//! Each drawing is in the control's own box, from its top-left corner:
//! 36 by 20 for a toggle, as wide as it is given and 20 high for a slider,
//! and 22 high for a choice and a button.

use std::f32::consts::PI;

use renderer::shapes::{Arc, Sweep};
use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};
use serde::Deserialize;

use crate::icons::symbols::Symbol;
use crate::theme::Theme;
use crate::widgets::Pen;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A hairline and a dot; a soft pill.
    #[default]
    Soft,
    /// A wavy line up to an upright handle; a thumb that grows and is
    /// ticked; buttons that round off when chosen.
    Wave,
    /// A clear capsule of glass, which its track shows through.
    Glass,
    /// A hairline over its ticks; a line under the choice.
    Line,
    /// A scale of ticks and a needle that stands on one, as a radio's dial.
    Tuner,
    /// The row filled from the left, with a mark where it ends.
    Field,
    /// A fader cap, a rocker cap with a lamp, a raised key in a groove.
    Hardware,
    /// Thick ink borders, square shapes and hard offset shadows.
    Brutal,
    /// Bevelled, as an old desktop's: a raised thumb in a sunken groove, a
    /// button that stays pressed.
    Retro,
    /// Corners in steps and a hard shade, all on whole pixels.
    Pixel,
    /// Rows of dots, lit as far as the reading.
    Matrix,
    /// Blocks in brackets, as a terminal draws a bar.
    Terminal,
}

impl Look {
    /// In the order the settings' pickers show them: the round ones, then
    /// the square ones.
    pub const ALL: [Look; 12] = [
        Look::Soft,
        Look::Wave,
        Look::Glass,
        Look::Line,
        Look::Tuner,
        Look::Field,
        Look::Hardware,
        Look::Brutal,
        Look::Retro,
        Look::Pixel,
        Look::Matrix,
        Look::Terminal,
    ];

    /// The values of the families that went, each with the nearest in build
    /// of those that stay, which a settings file that names it gets.
    const OLD: [(&'static str, Look); 11] = [
        ("bold", Look::Soft),
        ("capsule", Look::Soft),
        ("labels", Look::Soft),
        ("material", Look::Wave),
        ("outline", Look::Wave),
        ("neumorph", Look::Glass),
        ("glow", Look::Hardware),
        ("square", Look::Pixel),
        ("dots", Look::Matrix),
        ("bars", Look::Matrix),
        ("minimal", Look::Line),
    ];

    /// As the settings' window shows it.
    pub fn name(self) -> &'static str {
        match self {
            Look::Soft => "Soft",
            Look::Wave => "Wave",
            Look::Glass => "Glass",
            Look::Line => "Line",
            Look::Tuner => "Tuner",
            Look::Field => "Field",
            Look::Hardware => "Hardware",
            Look::Brutal => "Brutal",
            Look::Retro => "Retro",
            Look::Pixel => "Pixel",
            Look::Matrix => "Matrix",
            Look::Terminal => "Terminal",
        }
    }

    /// As the settings write it, under the constant `Look.<name>`.
    pub const fn value(self) -> &'static str {
        match self {
            Look::Soft => "soft",
            Look::Wave => "wave",
            Look::Glass => "glass",
            Look::Line => "line",
            Look::Tuner => "tuner",
            Look::Field => "field",
            Look::Hardware => "hardware",
            Look::Brutal => "brutal",
            Look::Retro => "retro",
            Look::Pixel => "pixel",
            Look::Matrix => "matrix",
            Look::Terminal => "terminal",
        }
    }

    /// The family `value` names, or names in an older settings file.
    pub fn from_value(value: &str) -> Option<Look> {
        let old = || Look::OLD.into_iter().find(|(v, _)| *v == value);
        (Look::ALL.into_iter().find(|l| l.value() == value)).or_else(|| old().map(|(_, l)| l))
    }
}

/// Read by hand rather than derived with an alias for each old value, so
/// that the old values have one home, `Look::OLD`, and a misspelt value is
/// told the families there are and none that went.
impl<'de> Deserialize<'de> for Look {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        const VALUES: [&str; Look::ALL.len()] = {
            let mut values = [""; Look::ALL.len()];
            let mut i = 0;
            while i < values.len() {
                values[i] = Look::ALL[i].value();
                i += 1;
            }
            values
        };
        let value = String::deserialize(deserializer)?;
        Look::from_value(&value).ok_or_else(|| serde::de::Error::unknown_variant(&value, &VALUES))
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

    /// Part of the outline of the circle of radius `r` about `center`,
    /// `width` wide with round ends: from the angle `from`, `turn` radians
    /// clockwise, as a [`Sweep`] has them.
    fn arc(
        &mut self,
        center: (f32, f32),
        r: f32,
        width: f32,
        (from, turn): (f32, f32),
        color: Rgba,
    ) {
        if turn <= 0.0 || color.a == 0 {
            return;
        }
        let pivot = Point::new(self.at.x + center.0, self.at.y + center.1);
        let circle = [
            Point::new(pivot.x - r, pivot.y - r),
            Point::new(pivot.x + r, pivot.y + r),
        ];
        let sweep = Sweep { pivot, from, turn };
        self.scene.push(Arc::new(circle, width, sweep, color));
    }

    /// A straight stroke `width` wide with round ends, as a run of dots a
    /// third of its width apart, since no shape draws a slanted stroke. For
    /// a short one in an opaque colour: a translucent one would show each
    /// dot.
    fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Rgba) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let dots = (dx.hypot(dy) / (width / 3.0)).ceil().max(1.0);
        for i in 0..=dots as usize {
            let t = i as f32 / dots;
            self.dot((from.0 + dx * t, from.1 + dy * t), width / 2.0, color);
        }
    }

    /// A capsule of glass: its shadow a pixel below it, a body clear enough
    /// for what lies under it to show through, a rim, brighter by `lit`,
    /// and a glint along its top. Whiter on a light surface, where a faint
    /// white is lost.
    fn glass(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), lit: f32, c: Ink) {
        let (body, rim, glint) = if c.light {
            (0.62, 0.95, 1.0)
        } else {
            (0.17, 0.5, 0.75)
        };
        self.rect((x, y + 1.0), (w, h), h / 2.0, c.at(BLACK, 0.22));
        self.rect((x, y), (w, h), h / 2.0, c.at(WHITE, body));
        let rim = c.at(WHITE, rim + 0.2 * lit);
        self.stroke((x, y), (w, h), h / 2.0, 0.8, rim);
        self.rect(
            (x + h / 2.0 - 2.0, y + 1.65),
            (w - h + 4.0, 1.1),
            0.55,
            c.at(WHITE, glint),
        );
    }

    /// A box whose corners are cut in a step of `s` rather than rounded,
    /// as pixels round one. Three rectangles side by side rather than two
    /// across each other, which would paint a translucent colour twice
    /// where they cross.
    fn stepped(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), s: f32, color: Rgba) {
        self.rect((x + s, y), (w - 2.0 * s, s), 0.0, color);
        self.rect((x, y + s), (w, h - 2.0 * s), 0.0, color);
        self.rect((x + s, y + h - s), (w - 2.0 * s, s), 0.0, color);
    }

    /// A triangle 6 wide about `x` and 4.2 high from `y` down, in three
    /// steps: pointing `up`, or down.
    fn wedge(&mut self, (x, y): (f32, f32), up: bool, color: Rgba) {
        for i in 0..3 {
            let half = if up { 1 + i } else { 3 - i } as f32;
            let step = (x - half, y + 1.4 * i as f32);
            self.rect(step, (2.0 * half, 1.4), 0.0, color);
        }
    }

    /// A scale's needle at `x`, `width` wide from `y0` to `y1`, under a
    /// [`Box_::wedge`] that points down into it. It starts a pixel left of
    /// `x`, so that at 2 or 3 wide it covers the tick whose left edge is
    /// `x`.
    fn needle(&mut self, x: f32, (y0, y1): (f32, f32), width: f32, color: Rgba) {
        self.wedge((x, y0), false, color);
        self.rect((x - 1.0, y0 + 4.2), (width, y1 - y0 - 4.2), 0.0, color);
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
/// A slider's height.
pub const SLIDER: f32 = 20.0;
/// A choice's and a button's height.
pub const CHOICE: f32 = 22.0;
/// The size of a choice's words.
pub const WORD: f32 = 10.5;

/// A toggle at `at`, its box's top-left corner, `on` or off, lit by
/// `hover`.
pub fn toggle(scene: &mut Scene, look: Look, at: Point, on: bool, hover: bool, c: Ink) {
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
        Look::Wave => {
            b.rect((0.0, 0.0), TOGGLE, 10.0, c.at(c.tone, k));
            let edge = c.at(c.ink, (1.0 - k) * (0.45 + 0.15 * hv));
            b.stroke((1.0, 1.0), (34.0, 18.0), 9.0, 1.5, edge);
            if on {
                b.dot((26.0, 10.0), 7.5, c.at(c.tint, 1.0));
                let tick = c.at(c.tone, 1.0);
                b.line((23.2, 10.6), (25.0, 12.2), 1.6, tick);
                b.line((25.0, 12.2), (28.6, 8.2), 1.6, tick);
            } else {
                b.dot((10.0, 10.0), 4.5, c.at(c.ink, 0.55));
            }
        }
        Look::Glass => {
            b.rect(
                (0.0, 3.0),
                (36.0, 14.0),
                7.0,
                c.at(c.ink.mix(c.tone, k), 0.13 + 0.67 * k),
            );
            b.glass((1.0 + 12.0 * k, 1.0), (22.0, 18.0), hv, c);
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
        Look::Tuner => {
            let at = if on { 7 } else { 2 };
            for i in 1..=8 {
                let h = if i == 1 || i == 8 { 8.0 } else { 4.0 };
                // The needle stands in this tick's place.
                if i != at {
                    b.rect((4.0 * i as f32, 17.0 - h), (1.0, h), 0.0, c.at(c.ink, 0.35));
                }
            }
            let needle = c.at(c.ink.mix(c.tone, k), 0.6 + 0.4 * k);
            b.needle(4.0 * at as f32, (1.0, 18.0), 2.0, needle);
        }
        Look::Field => {
            b.rect((0.0, 1.0), (36.0, 18.0), 6.0, c.at(c.ink, 0.07 + 0.04 * hv));
            b.rect((0.0, 1.0), (36.0 * k, 18.0), 6.0, c.at(c.tone, c.wash(0.4)));
            b.rect((2.0 + 30.0 * k, 5.0), (2.0, 10.0), 1.0, c.at(c.ink, 0.8));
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
        Look::Pixel => {
            b.stepped(
                (0.0, 2.0),
                (36.0, 16.0),
                2.0,
                c.at(c.ink.mix(c.tone, k), 0.14 + 0.46 * k),
            );
            let x = 3.0 + 16.0 * k;
            let knob = if on {
                c.at(c.knob, 1.0)
            } else {
                c.at(c.ink, 0.6)
            };
            b.stepped((x, 4.0), (14.0, 12.0), 2.0, knob);
            b.rect((x + 2.0, 14.0), (10.0, 2.0), 0.0, c.at(BLACK, 0.3));
        }
        Look::Matrix => {
            for column in 0..7 {
                let lit = if on { column >= 4 } else { column < 3 };
                let color = match (lit, on) {
                    (false, _) => c.at(c.ink, 0.18),
                    (true, true) => c.at(c.tone, 1.0),
                    (true, false) => c.at(c.ink, 0.6),
                };
                for line in 0..3 {
                    let dot = (3.0 + 5.0 * column as f32, 5.0 + 5.0 * line as f32);
                    b.dot(dot, 1.7, color);
                }
            }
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
    }
}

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
        Look::Wave => {
            let tone = c.at(c.tone, 1.0);
            // Each crest is part of a circle whose centre lies off the line,
            // so that its ends are on the line and 6 apart. The last one is
            // cut where the line ends, so that the line grows with the
            // value rather than a crest at a time.
            let (r, half) = (4.2_f32, 0.795_f32);
            let (rise, end) = (r * half.cos(), x - 6.0);
            let crests = ((end - 1.0) / 6.0).ceil().max(0.0) as usize;
            for i in 0..crests {
                let from = 1.0 + 6.0 * i as f32;
                let reach = (((end - from).min(6.0) - 3.0) / r).asin() + half;
                // An arc turns clockwise, which is rightwards over the top
                // of its circle and leftwards under it.
                let (y, start) = if i % 2 == 0 {
                    (10.0 + rise, 1.5 * PI - half)
                } else {
                    (10.0 - rise, 0.5 * PI + half - reach)
                };
                b.arc((from + 3.0, y), r, 2.4, (start, reach), tone);
            }
            let rest = x + 7.0;
            b.rect(
                (rest, 8.8),
                (width - 1.0 - rest, 2.4),
                1.2,
                c.at(c.ink, 0.22),
            );
            if rest < width - 1.0 {
                b.dot((width - 2.0, 10.0), 1.3, tone);
            }
            let w = 4.0 + hover * (1.0 - held) - 2.0 * held;
            b.rect((x - w / 2.0, 1.0), (w, 18.0), 2.0, tone);
        }
        Look::Glass => {
            b.track(
                (7.0, 6.0),
                (width, x),
                3.0,
                c.at(c.ink, 0.13),
                c.at(c.tone, 1.0),
            );
            let (w, h) = (22.0 + 4.0 * held, 16.0 + 2.0 * held);
            b.glass((x - w / 2.0, 10.0 - h / 2.0), (w, h), hover, c);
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
        Look::Tuner => {
            // A slider whose length no tick divides has no tick past its
            // last one for the needle to round up to.
            let last = (width / 5.0).floor();
            let at = (x / 5.0).round().min(last) * 5.0;
            for i in 0..=last as usize {
                let tick = 5.0 * i as f32;
                let h = if i % 5 == 0 { 9.0 } else { 4.0 };
                let a = if tick < at { 0.65 } else { 0.28 };
                b.rect((tick, 18.0 - h), (1.0, h), 0.0, c.at(c.ink, a));
            }
            b.needle(at, (1.0, 19.0), 2.0 + held, c.at(c.tone, 1.0));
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
        Look::Pixel => {
            let x = (x / 2.0).round() * 2.0;
            b.track(
                (8.0, 4.0),
                (width, x),
                0.0,
                c.at(c.ink, 0.14),
                c.at(c.tone, 1.0),
            );
            // Held, the knob is pressed down onto its shade. On a light
            // surface it has a rim a pixel wide, as a stepped box under it.
            let rim = (x - 7.0, 2.0 + 2.0 * held);
            b.stepped(rim, (14.0, 16.0), 2.0, c.at(c.rim, 1.0));
            b.stepped(
                (x - 6.0, 3.0 + 2.0 * held),
                (12.0, 14.0),
                2.0,
                c.at(c.knob, 1.0),
            );
            b.rect(
                (x - 4.0, 15.0),
                (8.0, 2.0),
                0.0,
                c.at(BLACK, 0.3 * (1.0 - held)),
            );
        }
        Look::Matrix => {
            let n = ((width / 5.0).floor() as usize).max(1);
            let head = ((n as f32 * t).round() as usize).min(n - 1);
            for i in 0..n {
                let x = 2.5 + 5.0 * i as f32;
                if i == head {
                    for line in 0..4 {
                        let dot = (x, 2.5 + 5.0 * line as f32);
                        b.dot(dot, 1.7 + 0.4 * held, c.at(c.ink, 1.0));
                    }
                    continue;
                }
                let color = if i < head {
                    c.at(c.tone, 1.0)
                } else {
                    c.at(c.ink, 0.18)
                };
                b.dot((x, 7.5), 1.7, color);
                b.dot((x, 12.5), 1.7, color);
            }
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
            Look::Wave => {
                for i in 0..n {
                    let fill = c.at(c.ink.mix(c.tone, s(i)), 0.1 + 0.06 * h(i) + 0.9 * s(i));
                    let corner = 5.0 + 6.0 * s(i);
                    b.rect((i as f32 * seg + 1.0, 0.0), (seg - 2.0, 22.0), corner, fill);
                }
                color = Box::new(move |i| {
                    c.at(c.ink.mix(c.tint, s(i)), 0.7 + 0.3 * f32::max(s(i), h(i)))
                });
            }
            Look::Glass => {
                b.rect((0.0, 0.0), (width, 22.0), 11.0, c.at(c.ink, 0.08));
                if chosen.is_some() {
                    b.glass((pick + 1.0, 1.0), (seg - 2.0, 20.0), 0.0, c);
                }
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
            Look::Tuner => {
                for i in 0..((width - 2.0) / 5.0).ceil().max(0.0) as usize {
                    b.rect(
                        (2.0 + 5.0 * i as f32, 18.0),
                        (1.0, 4.0),
                        0.0,
                        c.at(c.ink, 0.28),
                    );
                }
                let middle = (pick + seg / 2.0).round();
                let tone = c.at(c.tone, any);
                b.wedge((middle, 16.0), true, tone);
                b.rect((middle - 1.0, 20.2), (2.0, 1.8), 0.0, tone);
                words_y = 7.0;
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
            Look::Pixel => {
                b.stepped((0.0, 0.0), (width, 22.0), 2.0, c.at(c.ink, 0.08));
                let (x0, x1) = ((pick + 2.0).round(), (pick + seg - 2.0).round());
                b.stepped((x0, 2.0), (x1 - x0, 18.0), 2.0, c.at(c.tone, 0.6 * any));
            }
            Look::Matrix => {
                for i in 0..n {
                    let middle = (i as f32 + 0.5) * seg;
                    for j in 0..7 {
                        // Under a word not chosen, the row's ends and its
                        // middle alone.
                        let color = match (chosen == Some(i), j % 3 == 0) {
                            (true, _) => c.at(c.tone, 1.0),
                            (false, true) => c.at(c.ink, 0.14),
                            (false, false) => continue,
                        };
                        b.dot((middle + 5.0 * (j as f32 - 3.0), 19.0), 1.5, color);
                    }
                }
                words_y = 8.0;
            }
            Look::Terminal => {
                b.brackets(
                    (pick + 6.0, pick + seg - 6.0),
                    (3.0, 19.0),
                    c.at(c.tone, any),
                );
                color = Box::new(move |i| standing(i, c.tone));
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
    let room = width - 2.0 * BUTTON_PAD - lamp(look);
    let text = pen.fit_in(crate::fonts::Family::Sans, word, room, WORD);
    pen.text(scene, &text, middle, WORD, color);
}

/// How wide [`button`] needs to be in `look` to show `word` whole, as
/// `pen` measures it: its word, the room it keeps from either side, and
/// Hardware's and Field's mark, rounded up to a whole logical pixel.
pub fn button_width(pen: &mut Pen, look: Look, word: &str) -> f32 {
    (pen.width(word, WORD) + 2.0 * BUTTON_PAD + lamp(look)).ceil()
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
            Look::Wave => {
                b.rect((0.0, 0.0), (w, 22.0), 11.0, c.at(c.tone, 0.85 + 0.15 * hv));
                color = c.at(c.tint, 1.0);
            }
            Look::Glass => {
                b.glass((0.0, 0.0), (w, 22.0), hv, c);
            }
            Look::Line => {
                b.rect((0.0, 21.0), (w, 1.0), 0.0, c.at(c.ink, 0.15));
                b.rect((8.0, 19.5), (w - 16.0, 2.0), 1.0, c.at(c.tone, hv));
                word_y = 10.0;
            }
            Look::Tuner => {
                let middle = (w / 2.0).round();
                for j in 0..9 {
                    let x = middle + 5.0 * (j as f32 - 4.0);
                    let h = if j == 4 { 5.0 } else { 3.0 };
                    // A button narrower than the scale shows what fits.
                    if x >= 2.0 && x <= w - 3.0 {
                        b.rect((x, 17.0), (1.0, h), 0.0, c.at(c.ink, 0.45 + 0.25 * hv));
                    }
                }
                word_y = 8.0;
            }
            Look::Field => {
                b.rect((0.0, 0.0), (w, 22.0), 6.0, c.at(c.ink, 0.07 + 0.04 * hv));
                b.rect((0.0, 0.0), (w, 22.0), 6.0, c.at(c.tone, c.wash(0.25) * hv));
                b.rect((5.0, 5.0), (2.0, 12.0), 1.0, c.at(c.ink, 0.5 + 0.3 * hv));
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
            Look::Pixel => {
                b.stepped((0.0, 0.0), (w, 22.0), 2.0, c.at(c.ink, 0.16 + 0.08 * hv));
                b.rect((2.0, 20.0), (w - 4.0, 2.0), 0.0, c.at(BLACK, 0.35));
            }
            Look::Matrix => {
                let gaps = ((w - 4.0) / 4.5).round().max(1.0);
                for i in 0..=gaps as usize {
                    let x = 2.0 + (w - 4.0) * i as f32 / gaps;
                    for y in [1.5, 20.5] {
                        b.dot((x, y), 1.2, c.at(c.ink, 0.4 + 0.25 * hv));
                    }
                }
            }
            Look::Terminal => {
                b.brackets(
                    (2.0, w - 2.0),
                    (3.0, 19.0),
                    c.at(c.ink.mix(c.tone, hv), 0.6 + 0.4 * hv),
                );
            }
        }
    }
    let middle = Point::new(at.x + (w + lamp(look)) / 2.0, at.y + word_y);
    (color, middle)
}

#[cfg(test)]
mod tests {
    use renderer::snapshot::Picture;

    use super::*;
    use crate::testing::with_pen;

    #[test]
    fn every_look_reads_back_from_its_value() {
        for look in Look::ALL {
            assert_eq!(Look::from_value(look.value()), Some(look));
        }
        assert_eq!(Look::from_value("mixed"), None);
        assert_eq!(Look::from_value("bold"), Some(Look::Soft));
    }

    /// Wave's line stops short of its handle and takes up again past it,
    /// so that the handle stands clear, and it grows with the value rather
    /// than a crest at a time.
    #[test]
    fn wave_s_line_ends_before_its_handle() {
        let c = Ink::new(&Theme::builtin(), 1.0);
        let at = Point::new(0.0, 0.0);
        // Every place along a crest, and a crest turned either way.
        for x in 31..=43_usize {
            let mut scene = Scene::new();
            let t = x as f32 / 150.0;
            slider(&mut scene, Look::Wave, at, 150.0, t, false, false, c);
            let p = Picture::paint((150.0, SLIDER), 1.0, &scene.shapes);
            let drawn = |column: usize| {
                (0..p.h as usize).any(|y| p.px[(y * p.w as usize + column) * 4 + 3] > 0)
            };
            assert!(drawn(x - 7) && !drawn(x - 4), "before the handle at {x}");
            assert!(!drawn(x + 4) && drawn(x + 8), "after the handle at {x}");
        }
    }

    #[test]
    fn glass_shows_its_track_through_the_knob() {
        use crate::theme::schemes::{TONISH, named};
        let tonish = named(TONISH);
        for theme in [tonish.dark.theme, tonish.light.theme] {
            let c = Ink::new(&theme, 1.0);
            let mut scene = Scene::new();
            let at = Point::new(0.0, 0.0);
            slider(&mut scene, Look::Glass, at, 150.0, 0.6, false, false, c);
            let p = Picture::paint((150.0, SLIDER), 1.0, &scene.shapes).over(theme.surface);
            let px = |x: usize, y: usize| &p.px[(y * p.w as usize + x) * 4..][..3];
            // Both under the knob, which reaches from 79 to 101: on the
            // track's filled part, and below the track.
            let (track, clear) = (px(84, 9), px(84, 14));
            let apart = (0..3).map(|i| track[i].abs_diff(clear[i])).max().unwrap();
            assert!(apart >= 24, "light {}: {track:?} {clear:?}", theme.light);
        }
    }

    /// At its end too, where a slider whose length no tick divides would
    /// round the needle up past its last tick.
    #[test]
    fn tuner_s_needle_stands_on_a_tick() {
        let c = Ink::new(&Theme::builtin(), 1.0);
        for width in [148.0, 150.0, 153.0] {
            for t in [0.0, 0.31, 1.0] {
                let mut scene = Scene::new();
                let at = Point::new(0.0, 0.0);
                slider(&mut scene, Look::Tuner, at, width, t, false, false, c);
                let boxes = || scene.shapes.iter().map(|s| s.bounds());
                // The needle's stem alone is 2 wide and higher than a tick.
                let stems: Vec<_> = boxes()
                    .filter(|[p0, p1]| p1.x - p0.x == 2.0 && p1.y - p0.y > 9.0)
                    .collect();
                assert_eq!(stems.len(), 1, "{width} at {t}");
                let x = stems[0][0].x + 1.0;
                let tick = boxes().any(|[p0, p1]| p1.x - p0.x == 1.0 && p0.x == x);
                assert!(tick, "{width} at {t}: the needle at {x}");
            }
        }
    }

    /// Every shape of Pixel's four controls has whole-number bounds and
    /// square corners, on a light surface, where the slider's knob has its
    /// rim too.
    #[test]
    fn pixel_draws_on_whole_pixels() {
        use crate::theme::schemes::{TONISH, named};
        let c = Ink::new(&named(TONISH).light.theme, 1.0);
        let at = Point::new(10.0, 10.0);
        with_pen(|pen| {
            for width in [110.0, 150.0, 151.0] {
                let mut scene = Scene::new();
                for (on, t) in [(false, 0.0), (true, 0.33), (false, 1.0)] {
                    toggle(&mut scene, Look::Pixel, at, on, on, c);
                    slider(&mut scene, Look::Pixel, at, width, t, on, on, c);
                    button(&mut scene, pen, Look::Pixel, at, width, "Clear all", on, c);
                }
                let words = ["A", "B", "C"];
                choice(
                    &mut scene,
                    pen,
                    Look::Pixel,
                    at,
                    width,
                    &words,
                    Some(1),
                    None,
                    c,
                );
                // The words are glyphs, which lie where their letters do.
                for s in scene.shapes.iter().filter(|s| s.coverage().is_none()) {
                    let [p0, p1] = s.bounds();
                    for v in [p0.x, p0.y, p1.x, p1.y] {
                        assert_eq!(v.fract(), 0.0, "{width}: {p0:?} {p1:?}");
                    }
                    // A rounded corner lies inside its box's.
                    assert!(s.distance(p0).abs() < 1e-3, "{width}: {p0:?} {p1:?}");
                }
            }
        });
    }

    /// At either end the head is a column of the slider's own, with its
    /// four dots, and no dot lies outside the slider.
    #[test]
    fn matrix_s_head_stays_in_its_slider() {
        let c = Ink::new(&Theme::builtin(), 1.0);
        let at = Point::new(10.0, 10.0);
        for width in [110.0_f32, 150.0, 151.0] {
            for t in [0.0, 1.0] {
                let mut scene = Scene::new();
                slider(&mut scene, Look::Matrix, at, width, t, false, true, c);
                let columns = (width / 5.0).floor() as usize;
                assert_eq!(scene.shapes.len(), 2 * (columns - 1) + 4, "{width} at {t}");
                for s in &scene.shapes {
                    let [p0, p1] = s.bounds();
                    assert!(p0.x >= at.x && p1.x <= at.x + width, "{width} at {t}");
                    assert!(p0.y >= at.y && p1.y <= at.y + SLIDER, "{width} at {t}");
                }
            }
        }
    }

    /// Every look of every control draws something, on and off, and
    /// nothing out of its box but a handle's overhang.
    #[test]
    fn every_look_draws_in_its_box() {
        with_pen(|pen| {
            let c = Ink::new(pen.theme, 1.0);
            let at = Point::new(100.0, 100.0);
            for look in Look::ALL {
                for (on, value) in [(false, 0.0), (true, 0.6)] {
                    let mut scene = Scene::new();
                    toggle(&mut scene, look, at, on, false, c);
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
    /// every look, Hardware's and Field's mark included; and a choice as
    /// wide as [`choice_width`] gives keeps each word a button's room from
    /// either side of its segment, which a choice's words have alike in
    /// every look.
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
            let written = written_in(&scene, Family::Sans, "Clear all", WORD);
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
                    ("toggle on", |s, _, l, at, c| {
                        toggle(s, l, at, true, false, c)
                    }),
                    ("toggle off", |s, _, l, at, c| {
                        toggle(s, l, at, false, false, c)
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
