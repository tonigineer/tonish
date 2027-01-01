//! The settings are a Luau script that returns a table of them. It runs once
//! for every monitor, with `monitor` describing it, so that a setting can
//! follow the monitor, such as a bar a set distance shorter than the monitor
//! is wide.
//!
//! The shipped file is compiled in, so that the built-in settings and the
//! file a first start writes can never disagree, and so that tonish needs no
//! file beside its binary, wherever it gets installed.

mod animation;
mod check;
mod gamemode;
mod look;
mod lua;
mod nzxt;
#[cfg(test)]
mod tests;
mod widgets;

use engine::{Output, OutputId};
use serde::Deserialize;

use crate::profiles::DEFAULT as DEFAULT_PROFILE;

pub use animation::*;
pub use check::*;
pub use gamemode::*;
pub use look::*;
pub use lua::*;
pub use nzxt::*;
pub use widgets::*;

pub const DEFAULT: &str = include_str!("../../../../assets/default-config.luau");
/// The settings' types for luau-lsp. They change with the settings, and
/// [`write_types`] keeps the copy beside the user's file current.
pub const TYPES: &str = include_str!("../../../../assets/tonish.d.luau");

/// Every field is required: the shipped file's table is merged under the
/// script's before this is read, so a setting the script leaves out has its
/// default here. deny_unknown_fields, here and in the sections, so that a
/// misspelt setting is an error instead of being ignored without a word.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// How many logical pixels each of tonish's own takes, on top of the
    /// monitor's scale: every size in the settings is in tonish's pixels,
    /// so that one number grows all of them, as the engine's zoom does.
    #[serde(deserialize_with = "scale")]
    pub scale: f32,
    /// One width for the line round the bar, the frame and every panel, so
    /// that the bar's line always runs on round the panels that hang from
    /// it. The line lies outside what it borders, and adds to its size.
    #[serde(deserialize_with = "border")]
    pub border: f32,
    /// The colour of that line, the scheme's outline where it has none of
    /// its own, which [`Edges::line_color`](crate::hang::Edges::line_color)
    /// resolves.
    #[serde(deserialize_with = "paint")]
    pub border_color: Paint,
    pub border_glow: BorderGlow,
    pub border_gradient: BorderGradient,
    pub border_pulse: BorderPulse,
    pub border_light: BorderLight,
    pub shadow: Shadow,
    pub font: Font,
    pub theme: ThemeSetting,
    pub bar: Bar,
    pub panel: Panels,
    pub animation: Animation,
    pub hud: Hud,
    pub hover: HoverLook,
    pub frame: Frame,
    pub corners: Corners,
    pub hyprland: HyprlandSettings,
    pub clock: Clock,
    pub os: Os,
    pub sound: SoundSettings,
    pub brightness: BrightnessSettings,
    pub tray: TraySettings,
    pub workspaces: WorkspacesSettings,
    pub layout: LayoutSettings,
    pub network: NetworkSettings,
    pub bluetooth: BluetoothSettings,
    pub power: PowerSettings,
    pub battery: BatterySettings,
    pub powermode: PowerModeSettings,
    pub nzxt: NzxtSettings,
    pub gamemode: GamemodeSettings,
    pub video: VideoSettings,
    pub player: PlayerSettings,
    pub updates: UpdatesSettings,
    pub notifications: NotificationsSettings,
    pub spacer: Spacer,
    pub spacer2: Spacer,
    pub spacer3: Spacer,
    pub widgets: Widgets,
    pub net: Net,
    pub system: SystemStats,
    pub gpu: GpuStats,
    pub disks: DiskStats,
    pub launcher: LauncherSettings,
    pub settings: SettingsSettings,
    pub controls: Controls,
    pub icons: Icons,
}

impl Config {
    /// How far past the line anything round it shows, in whole pixels,
    /// which a surface has to have room for: the furthest of its glow, its
    /// pulse's and its lights'.
    pub fn line_reach(&self) -> u32 {
        (self.border_glow.reach())
            .max(self.border_pulse.reach())
            .max(self.border_light.reach(self.border))
    }
}

/// For a script read before any monitor is known: it has to run for some
/// monitor, and a broken file should stop tonish at its start, not at its
/// first monitor.
pub fn stand_in() -> Output {
    Output {
        id: OutputId(0),
        name: None,
        size: (1920.0, 1080.0),
        scale: 1,
        mode: None,
    }
}

/// The shipped file's settings, for the stand-in monitor.
impl Default for Config {
    fn default() -> Self {
        evaluate(
            DEFAULT,
            "=default-config.luau",
            &stand_in(),
            DEFAULT_PROFILE,
            None,
        )
        .expect("the shipped default-config.luau runs")
    }
}
