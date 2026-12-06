//! The game mode's settings: what it does while it is on, which the
//! widget on the bar only turns on and off.

use serde::de::Error;
use serde::{Deserialize, Deserializer};

use super::*;
use crate::widgets::powermode::Mode;

/// The game mode, "gamemode" in the widget lists: a gamepad on the bar,
/// which a click turns on and off, and what it does while it is on.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamemodeSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The mode power-profiles-daemon holds while it is on, none for no
    /// hold. The daemon holds the power saver and performance alone
    /// (`HoldProfile` in power-profiles-daemon 0.30), so there is no
    /// balanced.
    #[serde(deserialize_with = "gamemode_power")]
    pub power: Option<Mode>,
    /// The power mode whose NZXT preset the devices follow while it is on.
    #[serde(deserialize_with = "gamemode_nzxt")]
    pub nzxt: Mode,
    /// Do not disturb while it is on.
    pub dnd: bool,
    /// Staying awake while it is on.
    pub awake: bool,
    /// How tonish's own motion plays while it is on.
    pub animations: Animations,
    /// How many times as fast [`Animations::Faster`] plays it.
    #[serde(deserialize_with = "gamemode_speed")]
    pub speed: f32,
    pub hyprland: GamemodeHyprland,
    /// A game GameMode runs turns it on, and the game's end off again
    /// where the game turned it on.
    pub games: bool,
    /// Lines `sh` runs as it turns on and as it turns off, out of tonish's
    /// process group, as the launcher's commands are; empty for none.
    pub on_command: String,
    pub off_command: String,
}

/// How tonish's own motion plays while the game mode is on: the panels,
/// the hovers, the notifications, the layout's tab and the sound's
/// indicator. The widgets' own small motions play as they always do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Animations {
    /// As the `animation` settings have it.
    AsSet,
    /// `gamemode.speed` times as fast, with the same bounce.
    Faster,
    /// Not at all: everything is where it goes at once, without a wobble
    /// or a ripple.
    Off,
}

/// Which of Hyprland's looks are off while the game mode is on, each put
/// back as it was once it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GamemodeHyprland {
    pub animations: bool,
    pub gaps: bool,
    pub borders: bool,
    pub rounding: bool,
    pub shadows: bool,
    pub blur: bool,
}

fn gamemode_power<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Mode>, D::Error> {
    match String::deserialize(d)?.as_str() {
        "off" => Ok(None),
        "balanced" => Err(D::Error::custom(
            "power-profiles-daemon holds no balanced: use Hold.Off, Hold.PowerSaver or Hold.Performance",
        )),
        name => Mode::from_name(name).map(Some).ok_or_else(|| {
            D::Error::custom(format!(
                "\"{name}\" is no hold: use Hold.Off, Hold.PowerSaver or Hold.Performance"
            ))
        }),
    }
}

fn gamemode_speed<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("speed", 1.0, 4.0, f32::deserialize(d)?)
}

fn gamemode_nzxt<'de, D: Deserializer<'de>>(d: D) -> Result<Mode, D::Error> {
    let name = String::deserialize(d)?;
    Mode::from_name(&name).ok_or_else(|| {
        D::Error::custom(format!(
            "\"{name}\" is no preset: use Preset.PowerSaver, Preset.Balanced or Preset.Performance"
        ))
    })
}
