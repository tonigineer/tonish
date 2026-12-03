//! The settings of how panels move: springs, and the pull of a panel off
//! the bar.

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
    pub wobble: Wobble,
    pub ripples: Ripples,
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
    /// before the neck breaks.
    #[serde(deserialize_with = "distance")]
    pub distance: f32,
    #[serde(deserialize_with = "pull")]
    pub pull: f32,
    /// A multiple of the shipped neck's width.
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

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wobble {
    #[serde(deserialize_with = "amount")]
    pub amount: f32,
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
    #[serde(deserialize_with = "stiffness")]
    pub stiffness: f32,
    #[serde(deserialize_with = "damping")]
    pub damping: f32,
}

impl Motion {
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
