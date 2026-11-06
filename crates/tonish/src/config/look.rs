//! The settings of how everything looks: the theme, the bar, the panels,
//! the frame and the monitor's corners, the font, the controls and the
//! figures in the corner.

use renderer::Rgba;
use serde::Deserialize;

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
}
