//! The NZXT widget's settings: how often it reads the Kraken, the pictures
//! its screen can show and how the Kraken is turned, and a preset for each
//! of the cooler's own modes of the pump's and the fan's curves, what the
//! screen shows and the RGB Controller's lighting.

use renderer::Rgba;
use serde::de::Error;
use serde::{Deserialize, Deserializer};

use super::*;

/// The NZXT cooler, "nzxt" in the widget lists: the Kraken's liquid on the
/// bar, and a preset for each of its modes, which the devices follow.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NzxtSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// Seconds between two readings of the Kraken, and of the CPU where a
    /// curve follows it.
    #[serde(deserialize_with = "nzxt_sample")]
    pub sample: f32,
    /// The pictures the screen can show, files in the order the settings
    /// show them: `~` stands for the home folder, and a relative path is
    /// from the settings file's folder.
    #[serde(deserialize_with = "nzxt_pictures")]
    pub pictures: Vec<String>,
    /// The Kraken's own, the same in every mode, since it follows how the
    /// cooler is mounted.
    pub orientation: NzxtTurn,
    /// Whether tonish sets the devices by the presets, whether or not a bar
    /// holds the widget. Off leaves them to another program, and the widget
    /// only reads them.
    pub control: bool,
    pub quiet: NzxtPreset,
    pub normal: NzxtPreset,
    pub full: NzxtPreset,
}

/// The NZXT cooler's own modes, each with a preset, which every power mode
/// names one of in `powermode.nzxt`, and the game mode in `gamemode.nzxt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NzxtMode {
    Quiet,
    Normal,
    Full,
}

impl NzxtMode {
    /// From the quietest up, as the panel's chips and the settings' switch
    /// show them, and `tonish msg nzxt next` steps through them.
    pub const ALL: [NzxtMode; 3] = [NzxtMode::Quiet, NzxtMode::Normal, NzxtMode::Full];

    /// As the settings and the messages write it, under the constant
    /// `NzxtMode.<title>`.
    pub fn name(self) -> &'static str {
        match self {
            NzxtMode::Quiet => "quiet",
            NzxtMode::Normal => "normal",
            NzxtMode::Full => "full",
        }
    }

    pub fn from_name(name: &str) -> Option<NzxtMode> {
        NzxtMode::ALL.into_iter().find(|m| m.name() == name)
    }

    /// As the panel and the settings name it.
    pub fn title(self) -> &'static str {
        match self {
            NzxtMode::Quiet => "Quiet",
            NzxtMode::Normal => "Normal",
            NzxtMode::Full => "Full",
        }
    }

    /// The one after it, round from full to quiet.
    pub fn next(self) -> NzxtMode {
        match self {
            NzxtMode::Quiet => NzxtMode::Normal,
            NzxtMode::Normal => NzxtMode::Full,
            NzxtMode::Full => NzxtMode::Quiet,
        }
    }
}

/// What an NZXT mode sets on the devices.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NzxtPreset {
    #[serde(deserialize_with = "pump")]
    pub pump: NzxtCurves,
    pub fan: NzxtCurves,
    pub screen: NzxtScreen,
    #[serde(deserialize_with = "lighting")]
    pub lighting: NzxtLighting,
}

/// A channel's curves, as (°C, %) points with the temperatures rising: the
/// one its `source` picks runs. Both are kept, so that switching the source
/// loses neither, and the liquid curve is what the Kraken runs by itself
/// once tonish has quit.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NzxtCurves {
    pub source: NzxtSource,
    #[serde(deserialize_with = "liquid_curve")]
    pub liquid: Vec<(f32, f32)>,
    #[serde(deserialize_with = "cpu_curve")]
    pub cpu: Vec<(f32, f32)>,
}

impl NzxtCurves {
    pub fn running(&self) -> &[(f32, f32)] {
        match self.source {
            NzxtSource::Liquid => &self.liquid,
            NzxtSource::Cpu => &self.cpu,
        }
    }
}

/// The temperature a curve follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NzxtSource {
    /// The liquid's, which the Kraken follows by itself.
    Liquid,
    /// The CPU's, which tonish follows and sets the duty from while it
    /// runs.
    Cpu,
}

/// The Kraken's screen.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NzxtScreen {
    pub show: NzxtShows,
    /// One of `nzxt.pictures`, as it is written there, which `show =
    /// Screen.Picture` shows.
    pub picture: String,
    /// In per cent.
    #[serde(deserialize_with = "nzxt_brightness")]
    pub brightness: f32,
}

/// What the Kraken's screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NzxtShows {
    /// The liquid's temperature, as the Kraken draws it.
    Liquid,
    /// Nothing: a black picture, with the backlight off.
    Black,
    /// The picture `screen.picture` names, a still one or a GIF.
    Picture,
}

/// The RGB Controller's lighting, the same on each of its channels.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NzxtLighting {
    pub effect: NzxtEffect,
    /// As many as the effect takes, which an effect that takes none keeps
    /// for the next.
    #[serde(deserialize_with = "palette_of_eight")]
    pub colors: Vec<Rgba>,
    pub speed: NzxtSpeed,
}

/// The effects the RGB Controller runs by itself, by liquidctl's names for
/// the device's modes where they differ: Wave is `covering-marquee`,
/// Rainbow `rainbow-flow` and Stars `starry-night`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NzxtEffect {
    Off,
    Fixed,
    Breathing,
    Fading,
    Pulse,
    Wave,
    Rainbow,
    Candle,
    Stars,
}

impl NzxtEffect {
    pub const ALL: [NzxtEffect; 9] = [
        NzxtEffect::Off,
        NzxtEffect::Fixed,
        NzxtEffect::Breathing,
        NzxtEffect::Fading,
        NzxtEffect::Pulse,
        NzxtEffect::Wave,
        NzxtEffect::Rainbow,
        NzxtEffect::Candle,
        NzxtEffect::Stars,
    ];

    /// The most colours it takes, 0 for one that makes its own, from
    /// liquidctl's `Nzxt2023RgbController._COLOR_MODES`.
    pub fn colors(self) -> usize {
        match self {
            NzxtEffect::Off | NzxtEffect::Rainbow => 0,
            NzxtEffect::Breathing | NzxtEffect::Fading | NzxtEffect::Wave => 8,
            NzxtEffect::Fixed | NzxtEffect::Pulse | NzxtEffect::Candle | NzxtEffect::Stars => 1,
        }
    }

    /// As the NZXT panel and the settings' window name it.
    pub fn title(self) -> &'static str {
        match self {
            NzxtEffect::Off => "Off",
            NzxtEffect::Fixed => "Fixed",
            NzxtEffect::Breathing => "Breathing",
            NzxtEffect::Fading => "Fading",
            NzxtEffect::Pulse => "Pulse",
            NzxtEffect::Wave => "Wave",
            NzxtEffect::Rainbow => "Rainbow",
            NzxtEffect::Candle => "Candle",
            NzxtEffect::Stars => "Stars",
        }
    }

    /// As the settings write it, under the constant `Lighting.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            NzxtEffect::Off => "off",
            NzxtEffect::Fixed => "fixed",
            NzxtEffect::Breathing => "breathing",
            NzxtEffect::Fading => "fading",
            NzxtEffect::Pulse => "pulse",
            NzxtEffect::Wave => "wave",
            NzxtEffect::Rainbow => "rainbow",
            NzxtEffect::Candle => "candle",
            NzxtEffect::Stars => "stars",
        }
    }
}

/// How far the Kraken is turned clockwise, a quarter turn at a step, as
/// its screen takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NzxtTurn {
    None,
    Right,
    Over,
    Left,
}

impl NzxtTurn {
    /// In the order of the quarter turns.
    pub const ALL: [NzxtTurn; 4] = [
        NzxtTurn::None,
        NzxtTurn::Right,
        NzxtTurn::Over,
        NzxtTurn::Left,
    ];

    /// As the settings write it, under the constant `Turn.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            NzxtTurn::None => "none",
            NzxtTurn::Right => "right",
            NzxtTurn::Over => "over",
            NzxtTurn::Left => "left",
        }
    }

    /// Quarter turns clockwise.
    pub fn quarters(self) -> u8 {
        match self {
            NzxtTurn::None => 0,
            NzxtTurn::Right => 1,
            NzxtTurn::Over => 2,
            NzxtTurn::Left => 3,
        }
    }
}

/// How fast an effect runs, the controller's five steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NzxtSpeed {
    Slowest,
    Slower,
    Normal,
    Faster,
    Fastest,
}

impl NzxtSpeed {
    pub const ALL: [NzxtSpeed; 5] = [
        NzxtSpeed::Slowest,
        NzxtSpeed::Slower,
        NzxtSpeed::Normal,
        NzxtSpeed::Faster,
        NzxtSpeed::Fastest,
    ];

    /// As the settings write it, under the constant `Speed.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            NzxtSpeed::Slowest => "slowest",
            NzxtSpeed::Slower => "slower",
            NzxtSpeed::Normal => "normal",
            NzxtSpeed::Faster => "faster",
            NzxtSpeed::Fastest => "fastest",
        }
    }
}

impl NzxtSettings {
    pub fn preset(&self, mode: NzxtMode) -> &NzxtPreset {
        match mode {
            NzxtMode::Quiet => &self.quiet,
            NzxtMode::Normal => &self.normal,
            NzxtMode::Full => &self.full,
        }
    }
}

/// The temperatures a liquid curve spans, in °C, from liquidctl's
/// `_CRITICAL_TEMPERATURE`, at and past which the Kraken runs both channels
/// at full whatever its curve says; and a CPU curve's, up to where a CPU
/// throttles.
pub const LIQUID: (f32, f32) = (20.0, 59.0);
pub const CPU: (f32, f32) = (20.0, 100.0);
/// The least the pump runs at, in per cent, which the Kraken holds it to
/// anyway, and the most points a curve has, and the fewest.
pub const PUMP_LEAST: f32 = 20.0;
pub const MOST_POINTS: usize = 8;
pub const FEWEST_POINTS: usize = 2;
/// The most pictures `nzxt.pictures` holds, which the settings show every
/// one of, as a cell each.
pub const MOST_PICTURES: usize = 64;

/// An NZXT mode by its name, which `powermode.nzxt` and `gamemode.nzxt`
/// take, with an error that names the constants.
pub(super) fn nzxt_mode<'de, D: Deserializer<'de>>(d: D) -> Result<NzxtMode, D::Error> {
    let name = String::deserialize(d)?;
    NzxtMode::from_name(&name).ok_or_else(|| {
        D::Error::custom(format!(
            "\"{name}\" is no NZXT mode: use NzxtMode.Quiet, NzxtMode.Normal or NzxtMode.Full"
        ))
    })
}

fn nzxt_sample<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("sample", 0.5, 10.0, f32::deserialize(d)?)
}

fn nzxt_pictures<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let pictures = Vec::<String>::deserialize(d)?;
    if pictures.len() > MOST_PICTURES {
        return Err(D::Error::custom(format!(
            "pictures has {} files, more than {MOST_PICTURES}",
            pictures.len()
        )));
    }
    Ok(pictures)
}

fn nzxt_brightness<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("brightness", 0.0, 100.0, f32::deserialize(d)?).map(f32::round)
}

fn liquid_curve<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(f32, f32)>, D::Error> {
    curve("liquid", LIQUID, Vec::deserialize(d)?)
}

fn cpu_curve<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(f32, f32)>, D::Error> {
    curve("cpu", CPU, Vec::deserialize(d)?)
}

/// `points` of the curve `name` where they are 2 to 8, their temperatures
/// rising within `range` and their duties from 0 to 100.
fn curve<E: Error>(
    name: &str,
    (least, most): (f32, f32),
    points: Vec<(f32, f32)>,
) -> Result<Vec<(f32, f32)>, E> {
    let n = points.len();
    if !(FEWEST_POINTS..=MOST_POINTS).contains(&n) {
        return Err(E::custom(format!(
            "{name} has {n} points, not {FEWEST_POINTS} to {MOST_POINTS}"
        )));
    }
    for (i, &(t, duty)) in points.iter().enumerate() {
        let k = i + 1;
        if !(least..=most).contains(&t) {
            return Err(E::custom(format!(
                "{name}'s point {k} is at {t} °C, not within {least} to {most}"
            )));
        }
        if !(0.0..=100.0).contains(&duty) {
            return Err(E::custom(format!(
                "{name}'s point {k} sets {duty} %, not within 0 to 100"
            )));
        }
        if i > 0 && t <= points[i - 1].0 {
            return Err(E::custom(format!(
                "{name}'s temperatures don't rise at its point {k}, {t} °C"
            )));
        }
    }
    Ok(points)
}

/// The pump's curves, whose duties are never under [`PUMP_LEAST`].
fn pump<'de, D: Deserializer<'de>>(d: D) -> Result<NzxtCurves, D::Error> {
    let curves = NzxtCurves::deserialize(d)?;
    for (name, points) in [("liquid", &curves.liquid), ("cpu", &curves.cpu)] {
        if let Some(k) = points.iter().position(|&(_, duty)| duty < PUMP_LEAST) {
            return Err(D::Error::custom(format!(
                "{name}'s point {} runs the pump under {PUMP_LEAST} %, which it never goes under",
                k + 1
            )));
        }
    }
    Ok(curves)
}

/// 1 to 8 colours, each as [`check::color`] reads one.
fn palette_of_eight<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Rgba>, D::Error> {
    let texts = Vec::<String>::deserialize(d)?;
    if !(1..=8).contains(&texts.len()) {
        return Err(D::Error::custom(format!(
            "colors has {} colours, not 1 to 8",
            texts.len()
        )));
    }
    check::colors(&texts)
}

/// The lighting, with no more colours than its effect takes, where it takes
/// any.
fn lighting<'de, D: Deserializer<'de>>(d: D) -> Result<NzxtLighting, D::Error> {
    let l = NzxtLighting::deserialize(d)?;
    let most = l.effect.colors();
    if most > 0 && l.colors.len() > most {
        return Err(D::Error::custom(format!(
            "{} takes {most} colour{} at most, not {}",
            l.effect.value(),
            if most == 1 { "" } else { "s" },
            l.colors.len()
        )));
    }
    Ok(l)
}
