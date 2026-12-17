//! The settings of how panels move: springs, the pull of a panel off its
//! edge, and the liquid between the two; and the same played faster or not
//! at all, as the game mode plays them.

use renderer::shapes::Form;
use serde::Deserialize;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animation {
    /// 0 draws every frame the compositor offers, at the monitor's refresh
    /// rate.
    #[serde(deserialize_with = "max_fps")]
    pub max_fps: f32,
    pub popout: Motion,
    pub fold: Motion,
    pub drag: Motion,
    pub detaching: Detaching,
    pub attaching: Attaching,
    pub liquid: Liquid,
    pub wobble: Wobble,
    pub ripples: Ripples,
    /// How many times as fast as set the motion plays: 1 as the settings
    /// have it, more as [`Animation::faster`] plays it, and infinite as
    /// [`Animation::still`] plays none. Not a setting: the motions a card
    /// has of its own, such as what it holds arriving, take no spring from
    /// here, and play at this pace instead.
    #[serde(skip, default = "as_set")]
    pub pace: f32,
}

fn as_set() -> f32 {
    1.0
}

/// A spring, as [`crate::motion::Spring::aim`] takes it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    #[serde(deserialize_with = "stiffness")]
    pub stiffness: f32,
    #[serde(deserialize_with = "damping")]
    pub damping: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detaching {
    /// Logical pixels the card's middle goes out from where it hangs
    /// before the liquid lets go.
    #[serde(deserialize_with = "distance")]
    pub distance: f32,
    #[serde(deserialize_with = "pull")]
    pub pull: f32,
    /// How long the liquid holds its width as it is pulled, as `held` in
    /// `liquid/pose.rs` has it: 1 as shipped, more for longer.
    #[serde(deserialize_with = "thickness_share")]
    pub thickness: f32,
    /// Pixels a second.
    #[serde(deserialize_with = "kick")]
    pub kick: f32,
}

/// Flat rather than a [`Motion`] and a kick, since deny_unknown_fields
/// doesn't work with serde's flatten.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attaching {
    #[serde(deserialize_with = "stiffness")]
    pub stiffness: f32,
    #[serde(deserialize_with = "damping")]
    pub damping: f32,
    #[serde(deserialize_with = "kick")]
    pub kick: f32,
}

/// What the liquid between a card and its edge is like, each 1 as shipped.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Liquid {
    /// How many times as long the liquid takes to follow the card, to part
    /// and to draw back.
    #[serde(deserialize_with = "viscosity")]
    pub viscosity: f32,
    /// How far along the edge and the card it spreads as it is drawn out.
    #[serde(deserialize_with = "spread")]
    pub spread: f32,
    /// How blunt the tips of the drops are that it parts into.
    #[serde(deserialize_with = "roundness")]
    pub roundness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wobble {
    #[serde(deserialize_with = "amount")]
    pub amount: f32,
    /// How much the card gives as the liquid pulls at it and as it moves, 0
    /// not at all.
    #[serde(deserialize_with = "deform")]
    pub deform: f32,
    /// What it gives into.
    #[serde(deserialize_with = "panel_shape")]
    pub shape: PanelShape,
    #[serde(deserialize_with = "stiffness")]
    pub stiffness: f32,
    #[serde(deserialize_with = "damping")]
    pub damping: f32,
}

/// The waves on the bar's edge, and the [`Motion`] it rings with when
/// kicked.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ripples {
    #[serde(deserialize_with = "height")]
    pub height: f32,
    #[serde(deserialize_with = "duration")]
    pub duration: f32,
    /// Logical pixels each of the two waves runs along the edge.
    #[serde(deserialize_with = "reach")]
    pub reach: f32,
    #[serde(deserialize_with = "stiffness")]
    pub stiffness: f32,
    #[serde(deserialize_with = "damping")]
    pub damping: f32,
}

/// The shape a panel takes on as it gives, each as its [`Form`] has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelShape {
    Drop,
    Round,
    Bell,
    Waist,
    Arch,
}

impl PanelShape {
    pub const ALL: [PanelShape; 5] = [
        PanelShape::Drop,
        PanelShape::Round,
        PanelShape::Bell,
        PanelShape::Waist,
        PanelShape::Arch,
    ];

    /// As the settings write it, under the constant `PanelShape.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            PanelShape::Drop => "drop",
            PanelShape::Round => "round",
            PanelShape::Bell => "bell",
            PanelShape::Waist => "waist",
            PanelShape::Arch => "arch",
        }
    }

    pub fn form(self) -> Form {
        match self {
            PanelShape::Drop => Form::Drop,
            PanelShape::Round => Form::Round,
            PanelShape::Bell => Form::Bell,
            PanelShape::Waist => Form::Waist,
            PanelShape::Arch => Form::Arch,
        }
    }
}

impl Animation {
    /// The same motion played `speed` times as fast, with the same bounce.
    /// Time running `speed` times as fast turns `x'' = -k (x - t) - c x'`
    /// into one with `k` times speed² and `c` times speed, and `c = 2 ζ √k`
    /// keeps the damping ratio ζ, so only the stiffness changes. A kick is
    /// a speed, which goes up with it, and the ripples' time comes down.
    pub fn faster(self, speed: f32) -> Self {
        let m = |m: Motion| m.faster(speed);
        Self {
            popout: m(self.popout),
            fold: m(self.fold),
            drag: m(self.drag),
            detaching: Detaching {
                kick: self.detaching.kick * speed,
                ..self.detaching
            },
            attaching: Attaching {
                stiffness: m(self.attaching.motion()).stiffness,
                kick: self.attaching.kick * speed,
                ..self.attaching
            },
            wobble: Wobble {
                stiffness: m(self.wobble.motion()).stiffness,
                ..self.wobble
            },
            ripples: Ripples {
                duration: self.ripples.duration / speed,
                stiffness: m(self.ripples.motion()).stiffness,
                ..self.ripples
            },
            pace: self.pace * speed,
            ..self
        }
    }

    /// No motion at all: every spring jumps to where it is aimed, as
    /// [`crate::motion::Spring::aim`] does at an infinite stiffness, and
    /// nothing wobbles, gives, ripples or is kicked. Rather than
    /// [`Animation::faster`] at an infinite speed, which would make every
    /// kick infinite, or NaN where it is 0.
    pub fn still(self) -> Self {
        let jump = |m: Motion| Motion {
            stiffness: f32::INFINITY,
            ..m
        };
        Self {
            popout: jump(self.popout),
            fold: jump(self.fold),
            drag: jump(self.drag),
            detaching: Detaching {
                kick: 0.0,
                ..self.detaching
            },
            attaching: Attaching {
                stiffness: f32::INFINITY,
                kick: 0.0,
                ..self.attaching
            },
            wobble: Wobble {
                amount: 0.0,
                deform: 0.0,
                stiffness: f32::INFINITY,
                ..self.wobble
            },
            ripples: Ripples {
                height: 0.0,
                duration: 0.0,
                stiffness: f32::INFINITY,
                ..self.ripples
            },
            pace: f32::INFINITY,
            ..self
        }
    }

    /// `m`, a motion that takes no spring from here, such as one of a
    /// card's own, played at [`Animation::pace`].
    pub fn paced(&self, m: Motion) -> Motion {
        m.faster(self.pace)
    }

    /// `m`, a motion of the liquid's, played at [`Animation::pace`] and as
    /// slowly as its viscosity has it.
    pub fn flowing(&self, m: Motion) -> Motion {
        m.faster(self.pace / self.liquid.viscosity)
    }

    /// A kick of `v` a second, one that takes nothing from here, played at
    /// [`Animation::pace`]: none while nothing moves, where its spring
    /// jumps anyway and infinity times 0 would be NaN.
    pub fn kick(&self, v: f32) -> f32 {
        if self.pace.is_finite() {
            v * self.pace
        } else {
            0.0
        }
    }
}

impl Motion {
    /// Played `speed` times as fast, as [`Animation::faster`] has it.
    pub fn faster(self, speed: f32) -> Self {
        Self {
            stiffness: self.stiffness * speed * speed,
            damping: self.damping,
        }
    }

    /// As pleamar's timed springs, such as the `~300ms` Vitreus fades with:
    /// critically damped, and 99% of the way there after `seconds`, 6.64
    /// time constants.
    pub const fn within(seconds: f32) -> Self {
        let w = 6.64 / seconds;
        Self {
            stiffness: w * w,
            damping: 1.0,
        }
    }
}

macro_rules! motion {
    ($($section:ty),*) => {$(
        impl $section {
            pub fn motion(&self) -> Motion {
                Motion {
                    stiffness: self.stiffness,
                    damping: self.damping,
                }
            }
        }
    )*};
}

motion!(Attaching, Wobble, Ripples);
