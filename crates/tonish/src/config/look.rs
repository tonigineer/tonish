//! The settings of how everything looks: the theme, the bar, the panels,
//! the frame and the monitor's corners, the font, the controls, the icons
//! and the figures in the corner.

use renderer::Rgba;
use serde::Deserialize;

use crate::icons::sets::IconSet;
use crate::icons::symbols::IconStyle;
use crate::looks::Look;
use crate::panel::Orientation;

use super::*;

/// The colours: a scheme by its name, in its light or its dark.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeSetting {
    pub scheme: String,
    pub mode: Mode,
}

/// Light or dark, or as the desktop prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Light,
    Dark,
}

/// How the settings panel's controls look, each in one of the families.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Controls {
    pub slider: Look,
    pub toggle: Look,
    pub choice: Look,
}

/// Who draws tonish's icons and in which style, and the box and the colour
/// of those on the bar.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icons {
    pub set: IconSet,
    pub style: IconStyle,
    /// The box's side, in tonish's pixels, from 0 to 48; 0 for the font
    /// size.
    #[serde(deserialize_with = "icon_size")]
    pub size: f32,
    /// "text" or "dimmed", the text's colour at two strengths, one of the
    /// scheme's colours by its role, or one of its own.
    #[serde(deserialize_with = "icon_color")]
    pub color: String,
}

fn icon_color<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    use serde::de::Error;
    let text = String::deserialize(d)?;
    match text.as_str() {
        "text" | "dimmed" | "accent" | "second" | "alert" => Ok(text),
        hex if parse_color(hex).is_some() => Ok(text),
        _ => Err(D::Error::custom(format!(
            "color {text:?} is none of \"text\", \"dimmed\", \"accent\", \"second\" and \"alert\", nor #rrggbb"
        ))),
    }
}

/// The text on the bar and on every panel, in a family and a weight as
/// fontconfig picks a file for them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Font {
    #[serde(deserialize_with = "family")]
    pub family: String,
    /// The bar's text, in logical pixels to the em, which the clock's panel
    /// and its hover grow with.
    #[serde(deserialize_with = "font_size")]
    pub size: f32,
    /// As CSS numbers weights, 400 regular and 700 bold.
    #[serde(deserialize_with = "weight")]
    pub weight: u16,
}

/// The monitor's own corners, rounded over everything on it, as on a
/// screen whose glass is round there.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corners {
    /// Logical pixels; 0 leaves them square.
    #[serde(deserialize_with = "corner_radius")]
    pub radius: f32,
    #[serde(deserialize_with = "color")]
    pub color: Rgba,
}

/// Logical pixels. Both at 0 leave the frame out, whatever its colour.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    #[serde(deserialize_with = "frame_width")]
    pub width: f32,
    /// Of its inside corners, and where it meets a bar that spans the
    /// monitor. A shorter bar curves into the frame with its own
    /// [`Bar::inverse_radius`].
    #[serde(deserialize_with = "inverse_radius")]
    pub inverse_radius: f32,
    #[serde(deserialize_with = "color")]
    pub color: Rgba,
}

impl Frame {
    pub fn shown(&self) -> bool {
        self.width > 0.0 || self.inverse_radius > 0.0
    }
}

/// The figures in the top left corner. `tonish msg hud` overrides `show`
/// until a save changes it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hud {
    pub show: bool,
}

/// What a widget shows while the pointer rests on it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoverLook {
    /// In milliseconds, how long the pointer rests before it shows.
    #[serde(deserialize_with = "hover_delay")]
    pub delay: f32,
    /// Its values side by side on one line, or one under the other.
    #[serde(rename = "layout", deserialize_with = "hover_layout")]
    pub column: bool,
    /// Its text, as a share of the bar's.
    #[serde(deserialize_with = "hover_size")]
    pub size: f32,
    #[serde(deserialize_with = "hover_radius")]
    pub radius: f32,
    /// The width of the line round it, 0 for none.
    #[serde(deserialize_with = "hover_border")]
    pub border: f32,
    /// How dark its shadow is, from 0, none, to 1.
    #[serde(deserialize_with = "hover_shadow")]
    pub shadow: f32,
    /// Its values in the scheme's colours, or all in its text's.
    pub colors: bool,
    /// How far it floats from the bar.
    #[serde(deserialize_with = "hover_gap")]
    pub gap: f32,
}

fn hover_delay<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("delay", 0.0, 3000.0, f32::deserialize(d)?)
}

fn hover_layout<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    use serde::de::Error;
    match String::deserialize(d)?.as_str() {
        "row" => Ok(false),
        "column" => Ok(true),
        other => Err(D::Error::custom(format!(
            "layout {other:?} is neither \"row\" nor \"column\""
        ))),
    }
}

fn hover_size<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("size", 0.6, 1.5, f32::deserialize(d)?)
}

fn hover_radius<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("radius", 0.0, 24.0, f32::deserialize(d)?)
}

fn hover_border<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 3.0, f32::deserialize(d)?)
}

fn hover_shadow<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("shadow", 0.0, 1.0, f32::deserialize(d)?)
}

fn hover_gap<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("gap", 0.0, 40.0, f32::deserialize(d)?)
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    #[serde(deserialize_with = "orientation")]
    pub orientation: Orientation,
    #[serde(deserialize_with = "thickness")]
    pub thickness: f32,
    /// 0 spans the monitor. Shorter than [`SHORTEST`](crate::panel::SHORTEST)
    /// of the monitor's length along the bar, the bar is that long, which
    /// depends on the monitor, so the layout sees to it.
    #[serde(deserialize_with = "length")]
    pub length: f32,
    #[serde(deserialize_with = "gap")]
    pub gap: f32,
    /// Top left, top right, bottom right, bottom left, as CSS and
    /// [`RoundedRect`](renderer::RoundedRect) order them.
    #[serde(deserialize_with = "radius")]
    pub radius: [f32; 4],
    /// 0 leaves out the concave corners.
    #[serde(deserialize_with = "inverse_radius")]
    pub inverse_radius: f32,
}

/// What every panel that opens from the bar has in common. A panel always
/// touches the bar, so it has no gap.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panels {
    /// In the order of [`Bar::radius`].
    #[serde(deserialize_with = "radius")]
    pub radius: [f32; 4],
    #[serde(deserialize_with = "inverse_radius")]
    pub inverse_radius: f32,
    /// How long a panel hanging from the bar stays once the pointer has
    /// gone from it and from the bar, in milliseconds; 0 keeps it until a
    /// click elsewhere.
    #[serde(deserialize_with = "close_after")]
    pub close_after: f32,
}

fn close_after<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within(
        "close_after",
        0.0,
        10000.0,
        <f32 as serde::Deserialize>::deserialize(d)?,
    )
}
