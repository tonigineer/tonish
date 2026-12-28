//! The steps' buttons in the picker of any colour, between its square and
//! its hex: a pill for each [`Axis`], with a button at either end, a minus
//! and a plus, each on the colour a press on it gives, the picker's a step
//! back and a step on, the axis's name between them, and the steps made
//! beside the name.

use renderer::{Circle, Point, Rgba, Shape};

use super::draw::Card;
use super::layout::{Hit, contains, rect};
use super::*;
use crate::changes::Value;
use crate::config::color_text;
use crate::theme::roles::{contrast, moved};
use crate::widgets::Align;

/// A pill's height and corners, the room between two, a button's radius,
/// how far in from the pill's end its middle is, and its sign's arm.
const PILL: f32 = 24.0;
const RADIUS: f32 = 7.0;
const GAP: f32 = 6.0;
const DOT: f32 = 7.5;
const IN: f32 = 13.0;
const ARM: f32 = 3.0;

/// What a step changes of a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Axis {
    Lightness,
    Strength,
    Opacity,
    Warmth,
}

impl Axis {
    /// In the order of their pills, two to a line.
    pub(super) const ALL: [Axis; 4] =
        [Axis::Lightness, Axis::Strength, Axis::Opacity, Axis::Warmth];

    fn title(self) -> &'static str {
        match self {
            Axis::Lightness => "Lightness",
            Axis::Strength => "Strength",
            Axis::Opacity => "Opacity",
            Axis::Warmth => "Warmth",
        }
    }
}

/// How far a colour is from another, in steps along each [`Axis`]: on above
/// 0, as lighter, stronger, more opaque and warmer, and back below.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Steps {
    lightness: i8,
    strength: i8,
    opacity: i8,
    warmth: i8,
}

impl Steps {
    /// The most steps either way along an axis: as many of lightness as
    /// lie between black and white.
    const MOST: i8 = 25;

    /// A step of lightness and one of chroma, in OKLCH, where each looks
    /// the same size on a dark scheme and on a light one, and one of hue,
    /// in degrees. The first two are about twice what the eye can just
    /// tell apart, so that one step shows on any background.
    const LIGHTNESS: f64 = 0.04;
    const CHROMA: f64 = 0.025;
    const HUE: f64 = 15.0;
    /// A step of opacity, of 1.
    const OPACITY: f32 = 0.1;

    pub(super) fn along(self, axis: Axis) -> i8 {
        match axis {
            Axis::Lightness => self.lightness,
            Axis::Strength => self.strength,
            Axis::Opacity => self.opacity,
            Axis::Warmth => self.warmth,
        }
    }

    /// With a step more along `axis`, on where `on`; none where that is
    /// past [`Steps::MOST`].
    fn stepped(mut self, axis: Axis, on: bool) -> Option<Self> {
        let count = self.along(axis) + if on { 1 } else { -1 };
        if count.abs() > Steps::MOST {
            return None;
        }
        match axis {
            Axis::Lightness => self.lightness = count,
            Axis::Strength => self.strength = count,
            Axis::Opacity => self.opacity = count,
            Axis::Warmth => self.warmth = count,
        }
        Some(self)
    }

    /// `c` that many steps on. A colour stops at an axis's end: at black
    /// and white, at grey and the strongest its lightness and hue have in
    /// sRGB, at clear and opaque, and at orange and the blue across from
    /// it, which warmer and cooler turn its hue toward.
    pub(super) fn on(self, c: Rgba) -> Rgba {
        let moved = moved(
            c,
            f64::from(self.lightness) * Steps::LIGHTNESS,
            f64::from(self.strength) * Steps::CHROMA,
            f64::from(self.warmth) * Steps::HUE,
        );
        let opacity = f32::from(c.a) / 255.0 + f32::from(self.opacity) * Steps::OPACITY;
        if self.opacity == 0 {
            moved
        } else {
            moved.alpha(opacity)
        }
    }
}

/// An axis's pill as laid out: the whole of it, and its halves, which take
/// the press for a step back and for a step on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pill {
    pub(super) axis: Axis,
    pub(super) whole: [Point; 2],
    pub(super) back: [Point; 2],
    pub(super) on: [Point; 2],
}

/// The pills as laid out in the picker.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stepper {
    pub(super) pills: [Pill; 4],
}

/// The pills from `x0` to `x1` across, two to a line, from `top` down,
/// and where they end.
pub(super) fn lay(x0: f32, x1: f32, top: f32) -> (Stepper, f32) {
    let width = (x1 - x0 - GAP) / 2.0;
    let mut i = 0;
    let pills = Axis::ALL.map(|axis| {
        let x = x0 + (i % 2) as f32 * (width + GAP);
        let y = top + (i / 2) as f32 * (PILL + GAP);
        i += 1;
        Pill {
            axis,
            whole: rect(x, y, x + width, y + PILL),
            back: rect(x, y, x + width / 2.0, y + PILL),
            on: rect(x + width / 2.0, y, x + width, y + PILL),
        }
    });
    (Stepper { pills }, top + 2.0 * PILL + GAP)
}

impl Stepper {
    /// What is at `local`.
    pub(super) fn hit(&self, local: (f32, f32)) -> Option<Hit> {
        self.pills.iter().find_map(|pill| {
            [(pill.back, false), (pill.on, true)]
                .into_iter()
                .find(|&(r, _)| contains(r, local))
                .map(|(_, on)| Hit::Step(pill.axis, on))
        })
    }
}

impl Settings {
    /// The colour the picker's colour `now` is stepped from, and the steps
    /// it is from there: itself and none, unless the buttons made it.
    fn stepping(&self, now: Rgba) -> (Rgba, Steps) {
        match self.stepped_from {
            Some((from, steps)) if steps.on(from) == now => (from, steps),
            _ => (now, Steps::default()),
        }
    }

    /// The steps a step more along `axis` comes to from the picker's
    /// colour `now`, on where `on`, with the colour they started from and
    /// the one they give. None at the axis's end, where a step further
    /// changes nothing, and counted, would leave as many steps back that
    /// change nothing either.
    fn step(&self, now: Rgba, axis: Axis, on: bool) -> Option<(Rgba, Steps, Rgba)> {
        let (from, before) = self.stepping(now);
        let steps = before.stepped(axis, on)?;
        let to = steps.on(from);
        let further = steps.along(axis).abs() > before.along(axis).abs();
        (!further || to != now).then_some((from, steps, to))
    }

    /// A press on the button of `axis`, a step on where `on`, while the
    /// picker is open in the sheet for row `path`: the picker and the row
    /// take the colour a step from the picker's.
    pub(super) fn press_step(&mut self, path: &'static str, axis: Axis, on: bool) -> Response {
        let Some(hsv) = self.mixing else {
            return Response::Nothing;
        };
        let Some((from, steps, to)) = self.step(hsv.rgba(), axis, on) else {
            return Response::Nothing;
        };
        self.stepped_from = Some((from, steps));
        self.mixing = Some(hsv.at(to));
        Response::Change(vec![(path, Value::Text(color_text(to)))])
    }

    /// The pills at `stepper`, for the picker's colour `now`.
    pub(super) fn draw_steps(&self, card: &mut Card, stepper: Stepper, now: Rgba) {
        let (_, steps) = self.stepping(now);
        let small = self.m.small();
        for pill in stepper.pills {
            card.fill(pill.whole, RADIUS, card.ink(0.06));
            let [a, b] = pill.whole;
            let middle = (a.y + b.y) / 2.0;
            for (x, on) in [(a.x + IN, false), (b.x - IN, true)] {
                let c = Point::new(x, middle);
                let dot = Circle {
                    center: card.at(x, middle),
                    r: DOT,
                    color: Rgba::from_hex(0, 0.0),
                };
                let Some((_, _, to)) = self.step(now, pill.axis, on) else {
                    card.scene.push(dot.outline(1.0, card.ink(0.14)));
                    card.sign(c, ARM, on, card.ink(0.2));
                    continue;
                };
                card.scene.push(Circle {
                    color: to.faded(card.fade),
                    ..dot
                });
                card.scene.push(dot.outline(1.0, card.ink(0.18)));
                // On the colour as it shows over the sheet, which a
                // translucent one lets through.
                let shown = (card.pen.theme.surface).mix(to.alpha(1.0), f32::from(to.a) / 255.0);
                let (black, white) = (Rgba::from_hex(0x000000, 1.0), Rgba::from_hex(0xffffff, 1.0));
                let ink = if contrast(black, shown) > contrast(white, shown) {
                    black
                } else {
                    white
                };
                card.sign(c, ARM, on, ink.alpha(0.75 * card.fade));
                if self.lit(Hit::Step(pill.axis, on)) {
                    let ring = Circle {
                        r: DOT + 2.5,
                        ..dot
                    };
                    card.scene.push(ring.outline(1.5, card.ink(0.55)));
                }
            }
            let at = card.at((a.x + b.x) / 2.0, middle);
            let title = pill.axis.title();
            match steps.along(pill.axis) {
                0 => card.write(title, at, Align::Middle, small, card.ink(0.55)),
                count => {
                    let text = format!("{title} {count:+}");
                    card.write(&text, at, Align::Middle, small, card.ink(0.9));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::schemes;

    /// `count` steps along `axis`, on above 0.
    fn steps(axis: Axis, count: i8) -> Steps {
        (0..count.abs()).fold(Steps::default(), |steps, _| {
            steps.stepped(axis, count > 0).expect("within the most")
        })
    }

    /// The most two colours differ by in a channel, of 255.
    fn apart(a: Rgba, b: Rgba) -> u8 {
        let channels = [(a.r, b.r), (a.g, b.g), (a.b, b.b)];
        channels
            .map(|(a, b)| a.abs_diff(b))
            .into_iter()
            .max()
            .unwrap()
    }

    /// One step of lightness either way, where HSL's would all but vanish
    /// on one of the two, and one of strength on the accent.
    #[test]
    fn a_step_shows_on_a_dark_and_on_a_light_surface() {
        let tonish = schemes::named(schemes::TONISH);
        for theme in [&tonish.dark.theme, &tonish.light.theme] {
            for count in [-1, 1] {
                let stepped = steps(Axis::Lightness, count).on(theme.surface);
                let by = apart(stepped, theme.surface);
                assert!(by >= 5, "{count} from {:?}: {by}", theme.surface);
            }
            for count in [-1, 1] {
                let stepped = steps(Axis::Strength, count).on(theme.primary);
                let by = apart(stepped, theme.primary);
                assert!(by >= 5, "{count} from {:?}: {by}", theme.primary);
            }
        }
    }

    #[test]
    fn a_colour_stops_at_an_axis_s_end() {
        let most = Steps::MOST;
        let (white, black) = (Rgba::from_hex(0xffffff, 1.0), Rgba::from_hex(0x000000, 1.0));
        let lilac = Rgba::from_hex(0xb39ddb, 1.0);
        assert_eq!(steps(Axis::Lightness, 1).on(white), white);
        assert_eq!(steps(Axis::Lightness, -1).on(black), black);
        assert_eq!(steps(Axis::Lightness, most).on(lilac), white);
        assert_eq!(steps(Axis::Lightness, -most).on(lilac), black);
        let grey = steps(Axis::Strength, -most).on(lilac);
        assert!(grey.r == grey.g && grey.g == grey.b, "{grey:?}");
        let strongest = steps(Axis::Strength, most).on(lilac);
        assert_eq!(steps(Axis::Strength, most - 1).on(lilac), strongest);
        assert_ne!(strongest, lilac);
        assert_eq!(steps(Axis::Opacity, 1).on(lilac), lilac);
        let clear = steps(Axis::Opacity, -10).on(lilac);
        assert_eq!(clear, lilac.alpha(0.0));
        assert_eq!(steps(Axis::Opacity, -most).on(lilac), clear);
        // Twelve steps of 15 degrees are half the circle, as far as any
        // hue is from orange or from the blue across from it.
        for count in [12, -12] {
            let turned = steps(Axis::Warmth, count).on(lilac);
            assert_ne!(turned, lilac);
            assert_eq!(steps(Axis::Warmth, count.signum() * most).on(lilac), turned);
        }
        for axis in Axis::ALL {
            for on in [false, true] {
                let count = if on { most } else { -most };
                assert_eq!(steps(axis, count).stepped(axis, on), None, "{axis:?}");
            }
        }
    }
}
