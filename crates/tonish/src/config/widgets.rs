//! The settings of the widgets the bar holds, and where it holds them.

use renderer::Rgba;
use serde::de::Error;
use serde::{Deserialize, Deserializer};

use super::*;

/// The launcher: its field on the bar and the list of apps under it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    /// The field's length along the bar, and the list's width.
    #[serde(deserialize_with = "launcher_width")]
    pub width: f32,
    pub placeholder: String,
    pub descriptions: bool,
    pub tiles: bool,
    #[serde(deserialize_with = "launcher_border")]
    pub border: f32,
    /// How much of the text's colour the field is filled with.
    #[serde(deserialize_with = "launcher_fill")]
    pub fill: f32,
    pub position: Positions,
    pub apps: AppsMode,
    pub run: RunMode,
    pub command: CommandMode,
}

/// Where the launcher opens on a bar along the top, and on one down a side.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Positions {
    pub horizontal: LauncherPosition,
    pub vertical: LauncherPosition,
}

/// Where the launcher opens: its field along the bar, or in a card that
/// drops from the top of the monitor, or floats in its middle. A bar down a
/// side has no room along it, and takes the top for the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LauncherPosition {
    #[default]
    Bar,
    Top,
    Center,
}

/// Finding apps, what is typed without a `!` or a `:`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppsMode {
    pub label: String,
    #[serde(deserialize_with = "mode_color")]
    pub color: String,
    #[serde(deserialize_with = "launcher_results")]
    pub results: f32,
}

/// Running a command with bash, after a `!`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunMode {
    pub enabled: bool,
    pub label: String,
    #[serde(deserialize_with = "mode_color")]
    pub color: String,
    #[serde(deserialize_with = "launcher_results")]
    pub results: f32,
    /// How many commands are kept.
    #[serde(deserialize_with = "launcher_history")]
    pub history: f32,
    /// What runs a command, or an app, that wants a terminal, with -e and
    /// its command; blank for $TERMINAL.
    pub terminal: String,
}

/// The shell's command line, after a `:`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandMode {
    pub enabled: bool,
    pub label: String,
    #[serde(deserialize_with = "mode_color")]
    pub color: String,
    #[serde(deserialize_with = "launcher_results")]
    pub results: f32,
    #[serde(deserialize_with = "launcher_history")]
    pub history: f32,
}

/// A mode's colour: one of the scheme's, by its role, or one of its own.
pub(super) fn mode_color<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let text = String::deserialize(d)?;
    match text.as_str() {
        "accent" | "second" | "alert" => Ok(text),
        hex if parse_color(hex).is_some() => Ok(text),
        _ => Err(D::Error::custom(format!(
            "color {text:?} is none of \"accent\", \"second\" and \"alert\", nor #rrggbb"
        ))),
    }
}

pub(super) fn launcher_history<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("history", 0.0, 1000.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn launcher_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("width", 160.0, 800.0, f32::deserialize(d)?)
}

pub(super) fn launcher_results<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("results", 1.0, 20.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn launcher_border<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 4.0, f32::deserialize(d)?)
}

pub(super) fn launcher_fill<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("fill", 0.0, 1.0, f32::deserialize(d)?)
}

/// The traffic widget: what it shows on the bar, how often it reads the
/// counters, its panel's graph, its ping, and its colours and font.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Net {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub histogram: bool,
    /// The seconds the histogram on the bar shows.
    #[serde(deserialize_with = "net_seconds")]
    pub seconds: f32,
    pub rates: bool,
    /// The seconds the panel's graph shows.
    #[serde(deserialize_with = "net_graph")]
    pub graph: f32,
    /// Seconds between two readings of the counters.
    #[serde(deserialize_with = "net_sample")]
    pub sample: f32,
    /// Bytes a second from which a column shows.
    #[serde(deserialize_with = "net_floor")]
    pub floor: f32,
    pub ping: bool,
    #[serde(deserialize_with = "ping_host")]
    pub ping_host: String,
    #[serde(deserialize_with = "ping_every")]
    pub ping_every: f32,
    pub ping_style: PingStyle,
    /// The interfaces counted, by name; none for every one with a card
    /// behind it.
    pub adapters: Vec<String>,
    pub colors: NetColors,
    /// The values': the rates on the bar and the figures on the panel.
    pub font: Font,
}

/// How the bar shows the ping: as a thin bar under the histogram, as an
/// upright bar behind the rates, after them along the bar, or as a signal's
/// bars after the rates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PingStyle {
    #[default]
    Below,
    Behind,
    Bars,
}

/// Upload's and download's colours, and a ping's from good to bad.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetColors {
    #[serde(deserialize_with = "color")]
    pub up: Rgba,
    #[serde(deserialize_with = "color")]
    pub down: Rgba,
    #[serde(deserialize_with = "color")]
    pub good: Rgba,
    #[serde(deserialize_with = "color")]
    pub warn: Rgba,
    #[serde(deserialize_with = "color")]
    pub bad: Rgba,
}

pub(super) fn net_seconds<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("seconds", 4.0, 30.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn net_graph<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("graph", 20.0, 300.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn net_sample<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("sample", 0.25, 2.0, f32::deserialize(d)?)
}

/// The system widget's: which of the CPU's and the memory's use the bar
/// shows and how, and the panel's graph.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemStats {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub cpu: bool,
    pub memory: bool,
    pub label: Label,
    pub meter: Meter,
    /// Whether the bar shows the figures' numbers.
    pub values: bool,
    /// The meter's length beside its label, at the shipped text size.
    #[serde(deserialize_with = "stats_meter_length")]
    pub meter_length: f32,
    /// The share in percent from which a figure is in the alert colour.
    #[serde(deserialize_with = "stats_alert")]
    pub alert: f32,
    /// How many seconds the panel's graphs span, as many readings as fit.
    #[serde(deserialize_with = "stats_duration")]
    pub duration: f32,
    /// Seconds between two readings.
    #[serde(deserialize_with = "stats_sample")]
    pub sample: f32,
}

/// The GPU widget's, as the system's, and which GPU.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpuStats {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub usage: bool,
    pub memory: bool,
    pub label: Label,
    pub meter: Meter,
    pub values: bool,
    #[serde(deserialize_with = "stats_meter_length")]
    pub meter_length: f32,
    #[serde(deserialize_with = "stats_alert")]
    pub alert: f32,
    #[serde(deserialize_with = "stats_duration")]
    pub duration: f32,
    #[serde(deserialize_with = "stats_sample")]
    pub sample: f32,
    /// By its place among the GPUs, NVIDIA's first, from 0.
    #[serde(deserialize_with = "gpu_device")]
    pub device: f32,
}

/// What names a figure on the bar: a small picture of what it measures,
/// its name in short, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Label {
    Icon,
    Text,
    None,
}

/// Where a figure's meter is on the bar: beside its label, under its
/// number, upright after it, or nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Meter {
    Beside,
    Under,
    /// An upright bar after the number, filling from the bottom.
    Upright,
    None,
}

pub(super) fn stats_meter_length<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("meter_length", 12.0, 80.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn stats_alert<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("alert", 50.0, 100.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn stats_duration<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("duration", 20.0, 3600.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn stats_sample<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("sample", 0.5, 5.0, f32::deserialize(d)?)
}

pub(super) fn gpu_device<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("device", 0.0, 7.0, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn net_floor<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("floor", 0.0, 1_048_576.0, f32::deserialize(d)?)
}

pub(super) fn ping_host<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let host = String::deserialize(d)?;
    if host.trim().is_empty() {
        Err(D::Error::custom("ping_host is blank"))
    } else {
        Ok(host.trim().to_owned())
    }
}

pub(super) fn ping_every<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("ping_every", 1.0, 60.0, f32::deserialize(d)?)
}

/// A rounded box round each widget on the bar, with a line round it.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Capsule {
    pub show: bool,
    #[serde(deserialize_with = "capsule_border")]
    pub border: f32,
    #[serde(deserialize_with = "capsule_radius")]
    pub radius: f32,
    #[serde(deserialize_with = "capsule_padding")]
    pub padding: f32,
}

pub(super) fn capsule_border<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 8.0, f32::deserialize(d)?)
}

pub(super) fn capsule_radius<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("radius", 0.0, 40.0, f32::deserialize(d)?)
}

pub(super) fn capsule_padding<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("padding", 0.0, 24.0, f32::deserialize(d)?)
}

/// The widgets on the bar, by their names, in its three parts: from its
/// start, round its middle, and toward its end, each in the order given.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Widgets {
    #[serde(deserialize_with = "widget_names")]
    pub left: Vec<String>,
    #[serde(deserialize_with = "widget_names")]
    pub center: Vec<String>,
    #[serde(deserialize_with = "widget_names")]
    pub right: Vec<String>,
    pub capsule: Capsule,
}

impl Widgets {
    /// The three parts, left, center and right.
    pub fn parts(&self) -> [&Vec<String>; 3] {
        [&self.left, &self.center, &self.right]
    }
}

pub(super) fn widget_names<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let names = Vec::<String>::deserialize(d)?;
    for (i, name) in names.iter().enumerate() {
        if !crate::widgets::known(name) {
            let names: Vec<_> = (crate::widgets::KINDS.iter())
                .map(|k| format!("{:?}", k.name))
                .collect();
            return Err(D::Error::custom(format!(
                "there is no widget {name:?}, only {}",
                names.join(", ")
            )));
        }
        if names[..i].contains(name) {
            return Err(D::Error::custom(format!("{name:?} is there twice")));
        }
    }
    Ok(names)
}

/// The clock on the bar.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clock {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    /// On the bar. Text with times in braces, `{:%H:%M}`, as
    /// [`clock::render`](crate::widgets::clock::render) reads it, with
    /// strftime's formats as jiff reads them.
    #[serde(deserialize_with = "time_format")]
    pub format: String,
    /// The panel's lines, the first large, as `format`.
    #[serde(deserialize_with = "time_format")]
    pub panel: String,
    /// In a small card under the clock while the pointer rests on it, as
    /// `format`; blank for none.
    #[serde(deserialize_with = "hover_format")]
    pub hover: String,
}

/// The button that ends tonish for another program, such as another shell.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Switch {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    /// For `sh -c`, so that it can be anything a terminal would run. Blank
    /// leaves the button out.
    pub command: String,
    #[serde(deserialize_with = "label")]
    pub label: String,
}
