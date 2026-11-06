//! How the settings panel's controls look: ten families, each with a
//! slider, a toggle and a choice of their own, the same families in the
//! same places as pleama's, so that one family for all three gives one
//! design. The settings' `controls` section picks one for each.
//!
//! Each drawing is in the control's own box, from its top-left corner:
//! 36 by 20 for a toggle, as wide as it is given and 20 high for a slider,
//! and 22 high for a choice. Their sizes and opacities are pleama's.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene, Shape};
use serde::Deserialize;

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
}

impl Look {
    pub const ALL: [Look; 10] = [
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
    ];

    /// As the panel shows it.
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
        }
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

/// `a` mixed with `k` of `b`, their opacities too.
pub(crate) fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    let k = k.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Rgba {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        a: m(a.a, b.a),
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
const WORD: f32 = 10.5;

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
                c.at(mix(c.ink, c.tone, k), 0.12 + 0.5 * k + 0.06 * hv),
            );
            b.dot(
                (8.0 + 16.0 * k, 10.0),
                6.0,
                c.at(mix(c.faint, c.ink, k), 1.0),
            );
        }
        Look::Bold => {
            b.rect(
                (0.0, 0.0),
                TOGGLE,
                10.0,
                c.at(mix(c.ink, c.tone, k), 0.14 + 0.76 * k + 0.06 * hv),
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
                c.at(mix(c.faint, c.tint, k), 1.0),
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
                c.at(mix(c.ink, c.tone, k), 0.25 + 0.6 * k),
            );
            b.dot(
                (7.0 + 20.0 * k, 10.0),
                4.0 + hv,
                c.at(mix(c.faint, c.tone, k), 1.0),
            );
        }
        Look::Field => {
            b.rect((0.0, 1.0), (36.0, 18.0), 6.0, c.at(c.ink, 0.07 + 0.04 * hv));
            b.rect((0.0, 1.0), (36.0 * k, 18.0), 6.0, c.at(c.tone, 0.4));
            b.rect((2.0 + 30.0 * k, 5.0), (2.0, 10.0), 1.0, c.at(c.ink, 0.8));
        }
        Look::Dots => {
            let ring = c.at(mix(c.ink, c.tone, k), 0.45 + 0.55 * k + 0.15 * hv);
            b.ring((10.0, 10.0), 8.25, 1.5, ring);
            b.dot((10.0, 10.0), 4.5 * k, c.at(c.tone, 1.0));
        }
        Look::Labels => {
            b.rect(
                (0.0, 1.0),
                (36.0, 18.0),
                9.0,
                c.at(mix(c.ink, c.tone, k), 0.08 + 0.3 * k + 0.06 * hv),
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
            b.rect((0.0, 2.0), (34.0, 16.0), 8.0, c.at(BLACK, 0.4));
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
                c.at(mix(c.faint, c.tone, k), 1.0),
            );
        }
        Look::Hardware => {
            b.rect((0.0, 2.0), (36.0, 16.0), 4.0, c.at(BLACK, 0.45));
            b.rect((2.0 + 16.0 * k, 3.5), (16.0, 13.0), 3.0, c.at(CAP, 1.0));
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
                c.at(mix(c.faint, c.tone, k), 1.0),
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
            b.dot((x, 10.0), 5.0 + 1.5 * hv, c.at(c.ink, 1.0));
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
                c.at(c.ink, 1.0),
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
                let color = c.at(mix(c.ink, c.tone, level(lit)), if lit { 0.9 } else { 0.2 });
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
            b.dot((x, 8.5), 4.0 + hover, c.at(c.ink, 1.0));
        }
        Look::Field => {
            b.rect(
                (0.0, 0.0),
                (width, 20.0),
                6.0,
                c.at(c.ink, 0.07 + 0.04 * hover),
            );
            b.rect((0.0, 0.0), (x, 20.0), 6.0, c.at(c.tone, 0.4 + 0.15 * held));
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
                    mix(c.ink, c.tone, level(on)),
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
            b.rect((0.0, 7.0), (width, 6.0), 3.0, c.at(BLACK, 0.4));
            b.rect((0.0, 8.5), (x, 3.0), 1.5, c.at(c.tone, 0.85));
            b.dot((x, 10.0), 11.0 + 2.0 * held, c.at(c.tone, 0.25 + 0.1 * hv));
            b.dot((x, 10.0), 5.5, c.at(c.tone, 1.0));
        }
        Look::Hardware => {
            let fx = 7.0 + t * (width - 14.0);
            b.rect((0.0, 8.0), (width, 4.0), 2.0, c.at(BLACK, 0.45));
            b.rect((0.0, 9.0), (fx, 2.0), 1.0, c.at(c.tone, 0.8));
            b.rect((fx - 7.0, 1.0), (14.0, 18.0), 3.0, c.at(CAP, 1.0));
            b.stroke(
                (fx - 7.0, 1.0),
                (14.0, 18.0),
                3.0,
                1.0,
                c.at(c.ink, 0.15 + 0.2 * hover),
            );
            b.rect(
                (fx - 4.0, 9.5),
                (8.0, 1.0),
                0.0,
                c.at(mix(c.ink, c.tone, held), 1.0),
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
    let plain = |i: usize| c.at(mix(c.faint, c.ink, f32::max(s(i), h(i))), 1.0);
    let standing = move |i: usize, own: Rgba| c.at(mix(mix(c.faint, c.ink, h(i)), own, s(i)), 1.0);
    let mut words_y = 11.0;
    let mut color: Box<dyn Fn(usize) -> Rgba> = Box::new(plain);
    {
        let mut b = Box_ { scene, at };
        match look {
            Look::Soft => {
                b.rect((0.0, 0.0), (width, 22.0), 11.0, c.at(c.ink, 0.06));
                b.rect(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    9.0,
                    c.at(c.tone, 0.3 * any),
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
                    c.at(c.tone, 0.28 * any),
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
                    c.at(c.tone, 0.3 * any),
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
                b.corners((pick, 0.0), (seg, 22.0), ends(6.0), c.at(c.tone, 0.4 * any));
            }
            Look::Dots => {
                b.dot((pick + seg / 2.0, 19.5), 2.0, c.at(c.tone, any));
                words_y = 9.0;
            }
            Look::Labels => {
                for i in 0..n {
                    let fill = c.at(mix(c.ink, c.tone, s(i)), 0.06 + 0.03 * h(i) + 0.19 * s(i));
                    b.rect((i as f32 * seg + 2.0, 1.0), (seg - 4.0, 20.0), 10.0, fill);
                }
            }
            Look::Glow => {
                b.rect(
                    (2.0 + pick, 2.0),
                    (seg - 4.0, 18.0),
                    6.0,
                    c.at(c.tone, 0.15 * any),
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
                b.rect((0.0, 0.0), (width, 22.0), 4.0, c.at(BLACK, 0.4));
                b.rect((2.0 + pick, 2.0), (seg - 4.0, 18.0), 3.0, c.at(CAP, any));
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
        }
    }
    for (i, word) in words.iter().enumerate() {
        let middle = Point::new(at.x + seg * (i as f32 + 0.5), at.y + words_y);
        pen.text(scene, word, middle, WORD, color(i));
    }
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
}
