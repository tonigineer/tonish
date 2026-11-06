//! The settings are a Luau script that returns a table of them. It runs once
//! for every monitor, with `monitor` describing it, so that a setting can
//! follow the monitor, such as a bar a set distance shorter than the monitor
//! is wide.
//!
//! The shipped file is compiled in, so that the built-in settings and the
//! file a first start writes can never disagree, and so that tonish needs no
//! file beside its binary, wherever it gets installed.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use engine::{Output, OutputId};
use mlua::{Lua, Table, Value, VmState};
use renderer::Rgba;
use serde::de::Error;
use serde::{Deserialize, Deserializer};

use crate::looks::Look;
use crate::panel::Orientation;
use crate::widgets::clock;

pub const DEFAULT: &str = include_str!("../../../assets/default-config.luau");
/// The settings' types for luau-lsp. They change with the settings, and
/// [`write_types`] keeps the copy beside the user's file current.
pub const TYPES: &str = include_str!("../../../assets/tonish.d.luau");

/// The global `Orientation`, which `tonish.d.luau` declares too: its
/// constants and the values they stand for, as [`Orientation`] reads them.
/// Constants rather than strings, so that luau-lsp completes them.
const ORIENTATION: [(&str, &str); 2] = [("Horizontal", "horizontal"), ("Vertical", "vertical")];

/// The global `PingStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`PingStyle`].
const PING_STYLE: [(&str, &str); 3] = [("Below", "below"), ("Behind", "behind"), ("Bars", "bars")];

/// The global `Position`, as [`ORIENTATION`] is `Orientation`, for
/// [`LauncherPosition`].
const POSITION: [(&str, &str); 3] = [("Bar", "bar"), ("Top", "top"), ("Center", "center")];

/// The global `Mode`, as [`ORIENTATION`] is `Orientation`, for [`Mode`].
const MODE: [(&str, &str); 3] = [("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];

/// The global `Look`, as [`ORIENTATION`] is `Orientation`, for [`Look`]: its
/// constants are the looks' names.
const LOOK: [(&str, &str); 10] = [
    ("Soft", "soft"),
    ("Bold", "bold"),
    ("Material", "material"),
    ("Square", "square"),
    ("Line", "line"),
    ("Field", "field"),
    ("Dots", "dots"),
    ("Labels", "labels"),
    ("Glow", "glow"),
    ("Hardware", "hardware"),
];

/// Settings take a few lines of arithmetic at most, so a script that runs
/// this long is stuck, and would freeze the shell.
const TIME: Duration = Duration::from_millis(500);
/// The same, for a script that keeps allocating.
const MEMORY: usize = 64 << 20;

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
    /// One width for the bar and every panel, so that the bar's line always
    /// runs on round the panels that hang from it.
    #[serde(deserialize_with = "border")]
    pub border: f32,
    pub font: Font,
    pub theme: ThemeSetting,
    pub bar: Bar,
    pub panel: Panels,
    pub animation: Animation,
    pub hud: Hud,
    pub frame: Frame,
    pub corners: Corners,
    pub clock: Clock,
    pub switch: Switch,
    pub widgets: Widgets,
    pub net: Net,
    pub system: SystemStats,
    pub gpu: GpuStats,
    pub launcher: LauncherSettings,
    pub controls: Controls,
}

/// The launcher: its field on the bar and the list of apps under it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherSettings {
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
fn mode_color<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let text = String::deserialize(d)?;
    match text.as_str() {
        "accent" | "second" | "alert" => Ok(text),
        hex if parse_color(hex).is_some() => Ok(text),
        _ => Err(D::Error::custom(format!(
            "color {text:?} is none of \"accent\", \"second\" and \"alert\", nor #rrggbb"
        ))),
    }
}

fn launcher_history<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("history", 0.0, 1000.0, f32::deserialize(d)?).map(f32::round)
}

fn launcher_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("width", 160.0, 800.0, f32::deserialize(d)?)
}

fn launcher_results<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("results", 1.0, 20.0, f32::deserialize(d)?).map(f32::round)
}

fn launcher_border<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 4.0, f32::deserialize(d)?)
}

fn launcher_fill<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("fill", 0.0, 1.0, f32::deserialize(d)?)
}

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

/// The traffic widget: what it shows on the bar, how often it reads the
/// counters, its panel's graph, its ping, and its colours and font.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Net {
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

fn net_seconds<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("seconds", 4.0, 30.0, f32::deserialize(d)?).map(f32::round)
}

fn net_graph<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("graph", 20.0, 300.0, f32::deserialize(d)?).map(f32::round)
}

fn net_sample<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("sample", 0.25, 2.0, f32::deserialize(d)?)
}

/// The system widget's: which of the CPU's and the memory's use the bar
/// shows, and the panel's graph.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemStats {
    pub cpu: bool,
    pub memory: bool,
    /// The readings the panel's graphs show.
    #[serde(deserialize_with = "stats_graph")]
    pub graph: f32,
    /// Seconds between two readings.
    #[serde(deserialize_with = "stats_sample")]
    pub sample: f32,
}

/// The GPU widget's, as the system's, and which GPU.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpuStats {
    pub usage: bool,
    pub memory: bool,
    #[serde(deserialize_with = "stats_graph")]
    pub graph: f32,
    #[serde(deserialize_with = "stats_sample")]
    pub sample: f32,
    /// By its place among the GPUs, NVIDIA's first, from 0.
    #[serde(deserialize_with = "gpu_device")]
    pub device: f32,
}

fn stats_graph<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("graph", 20.0, 300.0, f32::deserialize(d)?).map(f32::round)
}

fn stats_sample<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("sample", 0.5, 5.0, f32::deserialize(d)?)
}

fn gpu_device<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("device", 0.0, 7.0, f32::deserialize(d)?).map(f32::round)
}

fn net_floor<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("floor", 0.0, 1_048_576.0, f32::deserialize(d)?)
}

fn ping_host<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let host = String::deserialize(d)?;
    if host.trim().is_empty() {
        Err(D::Error::custom("ping_host is blank"))
    } else {
        Ok(host.trim().to_owned())
    }
}

fn ping_every<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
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

fn capsule_border<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 8.0, f32::deserialize(d)?)
}

fn capsule_radius<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("radius", 0.0, 40.0, f32::deserialize(d)?)
}

fn capsule_padding<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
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

fn widget_names<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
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

/// The clock on the bar.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clock {
    /// On the bar. Text with times in braces, `{:%H:%M}`, as
    /// [`clock::render`] reads it, with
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
    /// For `sh -c`, so that it can be anything a terminal would run. Blank
    /// leaves the button out.
    pub command: String,
    #[serde(deserialize_with = "label")]
    pub label: String,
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

/// For a script read before any monitor is known: it has to run for some
/// monitor, and a broken file should stop tonish at its start, not at its
/// first monitor.
pub fn stand_in() -> Output {
    Output {
        id: OutputId(0),
        name: None,
        size: (1920.0, 1080.0),
        scale: 1,
    }
}

/// The shipped file's settings, for the stand-in monitor.
impl Default for Config {
    fn default() -> Self {
        evaluate(DEFAULT, "=default-config.luau", &stand_in(), None)
            .expect("the shipped default-config.luau runs")
    }
}

/// Runs the script for `monitor`. `name` is the chunk name its errors
/// start with, `@` and a path for a file.
///
/// At a scale other than 1 it runs twice, the second time with the monitor
/// in tonish's pixels, as every other size in the script is: a bar of
/// `monitor.width * 0.8` is then four fifths of the monitor at any scale.
/// The scale itself is the first run's, so that a scale that follows the
/// monitor's size reads it as the compositor has it, and the two runs
/// can't disagree on it.
pub fn evaluate(
    text: &str,
    name: &str,
    monitor: &Output,
    changes: Option<&str>,
) -> Result<Config, String> {
    let config = evaluate_once(text, name, monitor, changes)?;
    if config.scale == 1.0 {
        return Ok(config);
    }
    let monitor = Output {
        size: scaled(monitor.size, config.scale),
        ..monitor.clone()
    };
    Ok(Config {
        scale: config.scale,
        ..evaluate_once(text, name, &monitor, changes)?
    })
}

/// A monitor `size` large in logical pixels, in tonish's at `scale`.
pub fn scaled((w, h): (f32, f32), scale: f32) -> (f32, f32) {
    (w / scale, h / scale)
}

fn evaluate_once(
    text: &str,
    name: &str,
    monitor: &Output,
    changes: Option<&str>,
) -> Result<Config, String> {
    let lua = state(monitor).map_err(|e| format!("cannot run the settings: {e}"))?;
    let shipped = run(&lua, DEFAULT, "=default-config.luau")?;
    let mine = run(&lua, text, name)?;
    merge(&shipped, &mine).map_err(message)?;
    // The settings panel's, over the user's.
    if let Some(changes) = changes {
        let theirs = run(&lua, changes, "=changes.luau")?;
        merge(&shipped, &theirs).map_err(message)?;
    }
    // With the path to the setting, such as bar.thickness, because the table
    // no longer knows the lines its values came from.
    let settings = mlua::serde::Deserializer::new(Value::Table(shipped));
    serde_path_to_error::deserialize::<_, Config>(settings).map_err(|e| {
        let at = e.path().to_string();
        let what = match e.into_inner() {
            mlua::Error::DeserializeError(e) => e,
            e => e.to_string(),
        };
        let file = name.trim_start_matches(['@', '=']);
        if at == "." {
            format!("{file}: {what}")
        } else {
            format!("{file}: {at}: {what}")
        }
    })
}

/// A fresh state for every run, so that nothing one run leaves behind
/// reaches the next.
fn state(monitor: &Output) -> mlua::Result<Lua> {
    let lua = Lua::new();
    let m = lua.create_table()?;
    m.set("name", monitor.name.clone())?;
    m.set("width", monitor.size.0)?;
    m.set("height", monitor.size.1)?;
    m.set("scale", monitor.scale)?;
    // Before the sandbox, which makes the globals read-only.
    lua.globals().set("monitor", m)?;
    constants(&lua, "Orientation", &ORIENTATION)?;
    constants(&lua, "Look", &LOOK)?;
    constants(&lua, "PingStyle", &PING_STYLE)?;
    constants(&lua, "Mode", &MODE)?;
    constants(&lua, "Position", &POSITION)?;
    lua.sandbox(true)?;
    lua.set_memory_limit(MEMORY)?;
    let started = Instant::now();
    lua.set_interrupt(move |_| {
        if started.elapsed() > TIME {
            Err(mlua::Error::runtime(format!(
                "the settings ran for longer than {} ms",
                TIME.as_millis()
            )))
        } else {
            Ok(VmState::Continue)
        }
    });
    Ok(lua)
}

/// A misspelt constant is an error, where a plain table would give `nil`,
/// which reads as a setting left out and quietly takes its default. In Luau
/// rather than Rust, so that `error` can name the script's line: level 2 is
/// the code that looked the constant up.
fn constants(lua: &Lua, name: &str, values: &[(&str, &str)]) -> mlua::Result<()> {
    let table = lua.create_table()?;
    for (constant, value) in values {
        table.set(*constant, *value)?;
    }
    let known = values
        .iter()
        .map(|(c, _)| *c)
        .collect::<Vec<_>>()
        .join(", ");
    let guard: mlua::Function = lua
        .load(
            "local name, known = ...\n\
             return function(_, key)\n\
                 error(`{name} has no {key}, only {known}`, 2)\n\
             end",
        )
        .call((name, known))?;
    let meta = lua.create_table()?;
    meta.set("__index", guard)?;
    table.set_metatable(Some(meta))?;
    lua.globals().set(name, table)
}

fn run(lua: &Lua, text: &str, name: &str) -> Result<Table, String> {
    let file = name.trim_start_matches(['@', '=']);
    match lua.load(text).set_name(name).eval::<Value>() {
        Ok(Value::Table(table)) => Ok(table),
        Ok(other) => Err(format!(
            "{file}: returns {}, not a table of settings",
            other.type_name()
        )),
        Err(e) => {
            // The traceback only repeats the line for a script this short,
            // and would spread one log message over several lines.
            let e = message(e);
            let e = e.split("\nstack traceback:").next().unwrap_or_default();
            // Luau puts the file and line before its own errors, but not
            // before the time and memory limits' errors, which have none.
            if e.starts_with(file) {
                Err(e.into())
            } else {
                Err(format!("{file}: {e}"))
            }
        }
    }
}

/// Section by section, at every depth, so that a section the script sets in
/// part keeps the shipped values of the rest. A radius is one value even as
/// a table: the corners it leaves out are square, not the shipped ones.
fn merge(shipped: &Table, mine: &Table) -> mlua::Result<()> {
    for pair in mine.pairs::<Value, Value>() {
        let (key, value) = pair?;
        let radius = key
            .as_string()
            .is_some_and(|k| k.to_string_lossy() == "radius");
        match (shipped.get::<Value>(key.clone())?, &value) {
            // A list is one value too, as the widgets of a part of the bar,
            // or a shorter one would keep the shipped one's last items.
            (Value::Table(section), Value::Table(settings))
                if !radius && section.raw_len() == 0 && settings.raw_len() == 0 =>
            {
                merge(&section, settings)?;
            }
            _ => shipped.set(key, value)?,
        }
    }
    Ok(())
}

/// Luau's own text, which names the file and the line, without mlua's
/// wording around it.
fn message(e: mlua::Error) -> String {
    match e {
        mlua::Error::SyntaxError { message, .. } | mlua::Error::RuntimeError(message) => message,
        mlua::Error::MemoryError(_) => {
            format!("the settings used more than {} MiB of memory", MEMORY >> 20)
        }
        mlua::Error::CallbackError { cause, .. } => message((*cause).clone()),
        e => e.to_string(),
    }
}

/// Also checks that it runs, for the stand-in monitor.
pub fn read(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    evaluate(&text, &chunk(path), &stand_in(), None)?;
    Ok(text)
}

/// The chunk name that makes Luau's errors start with the file's path.
pub fn chunk(path: &Path) -> String {
    format!("@{}", path.display())
}

/// Into `dir`, beside the settings, where an editor that opens them finds it.
/// Only when it differs, so that an unchanged copy keeps its time and the
/// editor has nothing to reload. Returns whether it wrote it.
pub fn write_types(dir: &Path) -> std::io::Result<bool> {
    let path = dir.join("tonish.d.luau");
    if fs::read_to_string(&path).is_ok_and(|text| text == TYPES) {
        return Ok(false);
    }
    fs::write(path, TYPES)?;
    Ok(true)
}

/// `create_new`, so that a file the user wrote is never overwritten, not even
/// one written between a check for it and this call.
pub fn install(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(DEFAULT.as_bytes())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Radius {
    Every(f32),
    Each(HashMap<String, f32>),
}

/// In the order of [`Bar::radius`].
const CORNERS: [&str; 4] = ["top_left", "top_right", "bottom_right", "bottom_left"];

/// Sizes are cut to whole pixels, so a thickness under 1 would ask for size 0
/// along an axis the bar is not anchored on both sides of. That is a
/// layer-shell protocol error that gets tonish disconnected.
fn thickness<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let t = f32::deserialize(d)?;
    if t >= 1.0 {
        Ok(t)
    } else {
        Err(D::Error::custom(format!(
            "thickness {t} is less than 1 pixel"
        )))
    }
}

/// Between 0 and 1 the bar would get size 0 along its length, the same
/// protocol error as a thickness under 1.
fn length<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let l = f32::deserialize(d)?;
    if l == 0.0 || l >= 1.0 {
        Ok(l)
    } else {
        Err(D::Error::custom(format!(
            "length {l} is neither 0 nor at least 1 pixel"
        )))
    }
}

/// One number for every corner, or a table of corners by name, so that
/// nobody has to remember an order. A corner the table leaves out is square
/// rather than the default, so that `{ bottom_left = 14, bottom_right = 14 }`
/// rounds those two alone. serde's own error for an untagged enum names
/// neither form, so this one does.
fn radius<'de, D: Deserializer<'de>>(d: D) -> Result<[f32; 4], D::Error> {
    let corners = match Radius::deserialize(d).map_err(|_| {
        D::Error::custom(
            "radius takes one number for every corner, or a table of them, such as \
             { top_left = 12, top_right = 12 }",
        )
    })? {
        Radius::Every(r) => [r; 4],
        Radius::Each(mut named) => {
            let corners = CORNERS.map(|c| named.remove(c).unwrap_or(0.0));
            if let Some(other) = named.keys().min() {
                return Err(D::Error::custom(format!(
                    "radius has no corner `{other}`, only `top_left`, `top_right`, \
                     `bottom_right` and `bottom_left`"
                )));
            }
            corners
        }
    };
    for r in corners {
        not_negative::<D::Error>("radius", r)?;
    }
    Ok(corners)
}

/// serde's own error names the strings, which the shipped file doesn't use.
fn orientation<'de, D: Deserializer<'de>>(d: D) -> Result<Orientation, D::Error> {
    Orientation::deserialize(d).map_err(|_| {
        let known: Vec<_> = ORIENTATION
            .iter()
            .map(|(c, _)| format!("Orientation.{c}"))
            .collect();
        D::Error::custom(format!("orientation takes {}", known.join(" or ")))
    })
}

/// The settings that are one number, each with the check that its error
/// names it by, as the script spells it, which is not always the field's
/// name.
macro_rules! numbers {
    ($($(#[$doc:meta])* fn $name:ident = $check:ident($($arg:expr),+);)*) => {$(
        $(#[$doc])*
        fn $name<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
            $check($($arg,)+ f32::deserialize(d)?)
        }
    )*};
}

numbers! {
    fn border = not_negative("border");
    fn gap = not_negative("gap");
    fn inverse_radius = not_negative("inverse_radius");
    fn corner_radius = not_negative("radius");
    fn frame_width = not_negative("width");
    fn font_size = at_least("size", 1.0);
    fn max_fps = not_negative("max_fps");
    /// 0 would never move, and leave a panel that never opens or closes.
    fn stiffness = at_least("stiffness", 1.0);
    /// 0 would never come to rest, and draw for good.
    fn damping = at_least("damping", 0.05);
    /// The neck starts 14 pixels out, where the card leaves the bar.
    fn distance = at_least("distance", 20.0);
    fn thickness_share = not_negative("thickness");
    fn kick = not_negative("kick");
    fn amount = not_negative("amount");
    fn height = not_negative("height");
    fn duration = not_negative("duration");
}

/// At 1 the bar would hold the card where it hangs, and it could never be
/// pulled off.
fn pull<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("pull", 0.0, 0.9, f32::deserialize(d)?)
}

/// Below a half, the settings panel's text gets too small to read, and at 3
/// its card is already 1680 by 1200 pixels, more than a 1920 by 1080
/// monitor holds.
fn scale<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("scale", 0.5, 3.0, f32::deserialize(d)?)
}

/// A blank one would leave a button that shows nothing, which no one finds.
fn label<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let label = String::deserialize(d)?;
    if label.trim().is_empty() {
        Err(D::Error::custom("label is blank, which shows nothing"))
    } else {
        Ok(label)
    }
}

/// One that shows the time now, which a format jiff cannot read doesn't.
fn time_format<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    format_checked(d, clock::check)
}

fn hover_format<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    format_checked(d, clock::check_hover)
}

fn format_checked<'de, D: Deserializer<'de>>(
    d: D,
    check: fn(&str) -> Result<(), String>,
) -> Result<String, D::Error> {
    let format = String::deserialize(d)?;
    match check(&format) {
        Ok(()) => Ok(format),
        Err(e) => Err(D::Error::custom(format!("format {format:?} {e}"))),
    }
}

/// `#rrggbb`, or `#rrggbbaa` with its opacity, as CSS writes them.
fn color<'de, D: Deserializer<'de>>(d: D) -> Result<Rgba, D::Error> {
    let text = String::deserialize(d)?;
    parse_color(&text)
        .ok_or_else(|| D::Error::custom(format!("color {text:?} is neither #rrggbb nor #rrggbbaa")))
}

/// As the settings read a colour, for the settings panel, which sets one.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let hex = text.strip_prefix('#')?;
    if !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some(Rgba::from_hex(value, 1.0)),
        8 => Some(Rgba::from_hex(value >> 8, (value & 0xff) as f32 / 255.0)),
        _ => None,
    }
}

/// `c` as the settings write it, the opacity only where it is not whole.
pub fn color_text(c: Rgba) -> String {
    let rgb = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    if c.a == 255 {
        rgb
    } else {
        format!("{rgb}{:02x}", c.a)
    }
}

fn at_least<E: Error>(name: &str, least: f32, value: f32) -> Result<f32, E> {
    if value >= least {
        Ok(value)
    } else {
        Err(E::custom(format!("{name} {value} is less than {least}")))
    }
}

/// fontconfig would take an empty name for its default font, which hides a
/// family that was meant but left out.
fn family<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let family = String::deserialize(d)?;
    if family.trim().is_empty() {
        Err(D::Error::custom("family is empty"))
    } else {
        Ok(family)
    }
}

/// CSS's range, which fontconfig maps onto its own scale.
fn weight<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let w = f32::deserialize(d)?;
    if (1.0..=1000.0).contains(&w) {
        Ok(w.round() as u16)
    } else {
        Err(D::Error::custom(format!("weight {w} is outside 1 to 1000")))
    }
}

fn within<E: Error>(name: &str, least: f32, most: f32, value: f32) -> Result<f32, E> {
    if (least..=most).contains(&value) {
        Ok(value)
    } else {
        Err(E::custom(format!(
            "{name} {value} is outside {least} to {most}"
        )))
    }
}

fn not_negative<E: Error>(name: &str, value: f32) -> Result<f32, E> {
    if value >= 0.0 {
        Ok(value)
    } else {
        Err(E::custom(format!("{name} {value} is negative")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, output};

    fn settings(text: &str) -> Result<Config, String> {
        evaluate(text, "=config.luau", &stand_in(), None)
    }

    fn on(width: f32, name: &str) -> Output {
        Output {
            size: (width, 1080.0),
            scale: 2,
            ..output(1, name)
        }
    }

    #[test]
    fn the_shipped_settings_are_a_plain_bar_and_rounded_panels() {
        let want = Config {
            scale: 1.0,
            border: 0.0,
            font: Font {
                family: "sans-serif".into(),
                size: 13.0,
                weight: 400,
            },
            bar: Bar {
                orientation: Orientation::Horizontal,
                thickness: 44.0,
                length: 0.0,
                gap: 0.0,
                radius: [0.0; 4],
                inverse_radius: 0.0,
            },
            panel: Panels {
                radius: [14.0; 4],
                inverse_radius: 14.0,
            },
            animation: Animation {
                max_fps: 0.0,
                popout: Motion {
                    stiffness: 260.0,
                    damping: 0.5,
                },
                fold: Motion {
                    stiffness: 420.0,
                    damping: 0.85,
                },
                drag: Motion {
                    stiffness: 420.0,
                    damping: 0.6,
                },
                detaching: Detaching {
                    distance: 140.0,
                    pull: 0.35,
                    thickness: 1.0,
                    kick: 260.0,
                },
                attaching: Attaching {
                    stiffness: 320.0,
                    damping: 0.45,
                    kick: 200.0,
                },
                wobble: Wobble {
                    amount: 1.0,
                    stiffness: 220.0,
                    damping: 0.22,
                },
                ripples: Ripples {
                    height: 7.0,
                    duration: 1.5,
                    stiffness: 400.0,
                    damping: 0.25,
                },
            },
            hud: Hud { show: true },
            theme: ThemeSetting {
                scheme: "Tonish".into(),
                mode: Mode::Auto,
            },
            launcher: LauncherSettings {
                width: 340.0,
                placeholder: "Search apps".into(),
                descriptions: true,
                tiles: true,
                border: 0.0,
                fill: 0.08,
                position: Positions {
                    horizontal: LauncherPosition::Bar,
                    vertical: LauncherPosition::Top,
                },
                apps: AppsMode {
                    label: "APPS".into(),
                    color: "accent".into(),
                    results: 8.0,
                },
                run: RunMode {
                    enabled: true,
                    label: "RUN".into(),
                    color: "alert".into(),
                    results: 8.0,
                    history: 200.0,
                    terminal: String::new(),
                },
                command: CommandMode {
                    enabled: true,
                    label: "COMMAND".into(),
                    color: "second".into(),
                    results: 8.0,
                    history: 50.0,
                },
            },
            clock: Clock {
                format: "{:%H:%M}".into(),
                panel: "{:%H:%M}\n{:%A, %-d %B %Y}".into(),
                hover: "{:%A, %-d %B %Y}".into(),
            },
            switch: Switch {
                command: String::new(),
                label: "⇄".into(),
            },
            widgets: Widgets {
                left: vec!["logo".into()],
                center: vec![],
                right: vec!["switch".into(), "clock".into()],
                capsule: Capsule {
                    show: false,
                    border: 1.0,
                    radius: 8.0,
                    padding: 6.0,
                },
            },
            net: Net {
                histogram: true,
                seconds: 12.0,
                rates: true,
                graph: 60.0,
                sample: 0.5,
                floor: 512.0,
                ping: true,
                ping_host: "1.1.1.1".into(),
                ping_every: 5.0,
                ping_style: PingStyle::Below,
                adapters: Vec::new(),
                colors: NetColors {
                    up: Rgba::from_hex(0xc9a96e, 1.0),
                    down: Rgba::from_hex(0x7fa7d9, 1.0),
                    good: Rgba::from_hex(0x8fbf7f, 1.0),
                    warn: Rgba::from_hex(0xd9b45a, 1.0),
                    bad: Rgba::from_hex(0xd9665a, 1.0),
                },
                font: Font {
                    family: "monospace".into(),
                    size: 8.5,
                    weight: 600,
                },
            },
            system: SystemStats {
                cpu: true,
                memory: true,
                graph: 60.0,
                sample: 1.0,
            },
            gpu: GpuStats {
                usage: true,
                memory: true,
                graph: 60.0,
                sample: 1.0,
                device: 0.0,
            },
            controls: Controls {
                slider: Look::Soft,
                toggle: Look::Soft,
                choice: Look::Soft,
            },
            frame: Frame {
                width: 0.0,
                inverse_radius: 0.0,
                color: Rgba::from_hex(0x111318, 1.0),
            },
            corners: Corners {
                radius: 0.0,
                color: Rgba::from_hex(0x000000, 1.0),
            },
        };
        assert_eq!(Config::default(), want);
    }

    /// The defaults of the settings a script leaves out come from the
    /// shipped file, so it has to set every one.
    #[test]
    fn the_shipped_file_sets_every_setting() {
        let lua = state(&stand_in()).unwrap();
        let shipped = run(&lua, DEFAULT, "=default-config.luau").unwrap();
        let keys = |table: &Table| -> Vec<String> {
            let mut keys: Vec<String> = table
                .pairs::<String, Value>()
                .map(|p| p.unwrap().0)
                .collect();
            keys.sort();
            keys
        };
        assert_eq!(
            keys(&shipped),
            [
                "animation",
                "bar",
                "border",
                "clock",
                "controls",
                "corners",
                "font",
                "frame",
                "gpu",
                "hud",
                "launcher",
                "net",
                "panel",
                "scale",
                "switch",
                "system",
                "theme",
                "widgets"
            ]
        );
        assert_eq!(keys(&shipped.get("theme").unwrap()), ["mode", "scheme"]);
        let system = ["cpu", "graph", "memory", "sample"];
        assert_eq!(keys(&shipped.get("system").unwrap()), system);
        let gpu = ["device", "graph", "memory", "sample", "usage"];
        assert_eq!(keys(&shipped.get("gpu").unwrap()), gpu);
        let launcher: Table = shipped.get("launcher").unwrap();
        let looks = [
            "apps",
            "border",
            "command",
            "descriptions",
            "fill",
            "placeholder",
            "position",
            "run",
            "tiles",
            "width",
        ];
        assert_eq!(keys(&launcher), looks);
        let position = ["horizontal", "vertical"];
        assert_eq!(keys(&launcher.get("position").unwrap()), position);
        let apps = ["color", "label", "results"];
        assert_eq!(keys(&launcher.get("apps").unwrap()), apps);
        let run = [
            "color", "enabled", "history", "label", "results", "terminal",
        ];
        assert_eq!(keys(&launcher.get("run").unwrap()), run);
        let command = ["color", "enabled", "history", "label", "results"];
        assert_eq!(keys(&launcher.get("command").unwrap()), command);
        let widgets: Table = shipped.get("widgets").unwrap();
        assert_eq!(keys(&widgets), ["capsule", "center", "left", "right"]);
        let capsule = ["border", "padding", "radius", "show"];
        assert_eq!(keys(&widgets.get("capsule").unwrap()), capsule);
        let net: Table = shipped.get("net").unwrap();
        let figures = [
            "adapters",
            "colors",
            "floor",
            "font",
            "graph",
            "histogram",
            "ping",
            "ping_every",
            "ping_host",
            "ping_style",
            "rates",
            "sample",
            "seconds",
        ];
        assert_eq!(keys(&net), figures);
        let colors = ["bad", "down", "good", "up", "warn"];
        assert_eq!(keys(&net.get("colors").unwrap()), colors);
        assert_eq!(
            keys(&net.get("font").unwrap()),
            ["family", "size", "weight"]
        );
        let font = ["family", "size", "weight"];
        assert_eq!(keys(&shipped.get("font").unwrap()), font);
        let clock = ["format", "hover", "panel"];
        assert_eq!(keys(&shipped.get("clock").unwrap()), clock);
        let switch = ["command", "label"];
        assert_eq!(keys(&shipped.get("switch").unwrap()), switch);
        let controls = ["choice", "slider", "toggle"];
        assert_eq!(keys(&shipped.get("controls").unwrap()), controls);
        assert_eq!(keys(&shipped.get("corners").unwrap()), ["color", "radius"]);
        let frame = ["color", "inverse_radius", "width"];
        assert_eq!(keys(&shipped.get("frame").unwrap()), frame);
        let animation: Table = shipped.get("animation").unwrap();
        let motions = [
            "attaching",
            "detaching",
            "drag",
            "fold",
            "max_fps",
            "popout",
            "ripples",
            "wobble",
        ];
        assert_eq!(keys(&animation), motions);
        let spring = ["damping", "stiffness"];
        for motion in ["popout", "fold", "drag"] {
            assert_eq!(keys(&animation.get(motion).unwrap()), spring, "{motion}");
        }
        let detaching = ["distance", "kick", "pull", "thickness"];
        assert_eq!(keys(&animation.get("detaching").unwrap()), detaching);
        let attaching = ["damping", "kick", "stiffness"];
        assert_eq!(keys(&animation.get("attaching").unwrap()), attaching);
        let wobble = ["amount", "damping", "stiffness"];
        assert_eq!(keys(&animation.get("wobble").unwrap()), wobble);
        let ripples = ["damping", "duration", "height", "stiffness"];
        assert_eq!(keys(&animation.get("ripples").unwrap()), ripples);
        assert_eq!(keys(&shipped.get("hud").unwrap()), ["show"]);
        let bar = [
            "gap",
            "inverse_radius",
            "length",
            "orientation",
            "radius",
            "thickness",
        ];
        assert_eq!(keys(&shipped.get("bar").unwrap()), bar);
        assert_eq!(
            keys(&shipped.get("panel").unwrap()),
            ["inverse_radius", "radius"]
        );
    }

    #[test]
    fn the_types_name_every_setting_and_constant() {
        let lua = state(&stand_in()).unwrap();
        let shipped = run(&lua, DEFAULT, "=default-config.luau").unwrap();
        fn named(table: &Table) {
            for pair in table.pairs::<String, Value>() {
                let (key, value) = pair.unwrap();
                assert!(TYPES.contains(&format!("{key}: ")), "{key}");
                // A list's entries are values, not settings.
                if let Value::Table(section) = value
                    && section.raw_len() == 0
                {
                    named(&section);
                }
            }
        }
        named(&shipped);
        for (constant, value) in ORIENTATION {
            assert!(TYPES.contains(&format!("{constant}: Orientation")));
            assert!(TYPES.contains(&format!("\"{value}\"")));
        }
        for (constant, value) in LOOK {
            assert!(TYPES.contains(&format!("{constant}: Look")));
            assert!(TYPES.contains(&format!("\"{value}\"")));
        }
        for (constant, value) in PING_STYLE {
            assert!(TYPES.contains(&format!("{constant}: PingStyle")));
            assert!(TYPES.contains(&format!("\"{value}\"")));
        }
    }

    #[test]
    fn every_look_has_a_constant() {
        assert_eq!(LOOK.len(), Look::ALL.len());
        for (constant, value) in LOOK {
            let text = format!("return {{ controls = {{ slider = Look.{constant} }} }}");
            let look = settings(&text).unwrap().controls.slider;
            assert_eq!(look.value(), value);
        }
    }

    #[test]
    fn every_ping_style_has_a_constant() {
        let styles = [PingStyle::Below, PingStyle::Behind, PingStyle::Bars];
        for ((constant, _), style) in PING_STYLE.into_iter().zip(styles) {
            let text = format!("return {{ net = {{ ping_style = PingStyle.{constant} }} }}");
            assert_eq!(settings(&text).unwrap().net.ping_style, style);
        }
    }

    #[test]
    fn the_adapters_counted_are_a_list_of_names_that_replaces_the_shipped_one() {
        let text = "return { net = { adapters = { \"eno2\", \"containers\" } } }";
        assert_eq!(settings(text).unwrap().net.adapters, ["eno2", "containers"]);
        assert!(Config::default().net.adapters.is_empty());
    }

    #[test]
    fn a_constant_stands_for_its_value() {
        let vertical = "return { bar = { orientation = Orientation.Vertical } }";
        assert_eq!(
            settings(vertical).unwrap().bar.orientation,
            Orientation::Vertical
        );
        for (constant, _) in ORIENTATION {
            let text = format!("return {{ bar = {{ orientation = Orientation.{constant} }} }}");
            settings(&text).unwrap();
        }
    }

    #[test]
    fn a_misspelt_constant_is_an_error_naming_its_line() {
        let text = "local wide = true\nreturn { bar = { orientation = Orientation.Horizonal } }";
        let err = settings(text).unwrap_err();
        assert!(err.starts_with("config.luau:2: "), "{err}");
        assert!(
            err.ends_with("Orientation has no Horizonal, only Horizontal, Vertical"),
            "{err}"
        );
    }

    #[test]
    fn a_setting_left_out_takes_the_shipped_value() {
        let config = settings("return { border = 2.5, bar = { thickness = 30 } }").unwrap();
        let shipped = Config::default();
        assert_eq!((config.border, config.bar.thickness), (2.5, 30.0));
        assert_eq!(config.bar.orientation, shipped.bar.orientation);
        assert_eq!(config.panel, shipped.panel);
        assert_eq!(settings("return {}").unwrap(), shipped);
    }

    #[test]
    fn the_settings_panel_s_changes_go_over_the_file() {
        let text = "return { bar = { thickness = 30, gap = 4 } }";
        let changes = "return { bar = { thickness = 50 } }";
        let config = evaluate(text, "=config.luau", &stand_in(), Some(changes)).unwrap();
        assert_eq!((config.bar.thickness, config.bar.gap), (50.0, 4.0));
    }

    #[test]
    fn a_colour_is_hex_as_css_writes_it() {
        let opaque = settings("return { frame = { color = \"#C9a96e\" } }").unwrap();
        assert_eq!(opaque.frame.color, Rgba::from_hex(0xc9a96e, 1.0));
        let half = settings("return { frame = { color = \"#00000080\" } }").unwrap();
        assert_eq!(half.frame.color, Rgba::from_rgb(0, 0, 0, 128.0 / 255.0));
    }

    #[test]
    fn a_motion_set_in_part_keeps_the_shipped_rest() {
        let config = settings("return { animation = { popout = { damping = 0.3 } } }").unwrap();
        let shipped = Config::default().animation;
        assert_eq!(config.animation.popout.damping, 0.3);
        assert_eq!(config.animation.popout.stiffness, shipped.popout.stiffness);
        assert_eq!(config.animation.ripples, shipped.ripples);
    }

    #[test]
    fn a_setting_can_follow_the_monitor() {
        let text = r#"
            local wide = monitor.width > 3000
            return {
                bar = {
                    length = monitor.width - 600,
                    thickness = if monitor.name == "DP-1" then 30 else 44,
                    radius = if wide then 12 else 6,
                },
            }
        "#;
        let config = evaluate(text, "=config.luau", &on(1920.0, "DP-1"), None).unwrap();
        assert_eq!((config.bar.length, config.bar.thickness), (1320.0, 30.0));
        assert_eq!(config.bar.radius, [6.0; 4]);
        let wide = evaluate(text, "=config.luau", &on(3440.0, "HDMI-A-1"), None).unwrap();
        assert_eq!((wide.bar.thickness, wide.bar.radius), (44.0, [12.0; 4]));
    }

    #[test]
    fn at_a_scale_the_monitor_is_in_tonish_s_pixels_but_for_the_scale_itself() {
        let text = r#"
            return {
                scale = if monitor.width > 3000 then 2 else 1.5,
                bar = { length = monitor.width * 0.5 },
            }
        "#;
        let wide = evaluate(text, "=config.luau", &on(3440.0, "DP-1"), None).unwrap();
        // Read at 1720, the second run would make the scale 1.5.
        assert_eq!((wide.scale, wide.bar.length), (2.0, 860.0));
        let narrow = evaluate(text, "=config.luau", &on(1920.0, "DP-1"), None).unwrap();
        assert_eq!((narrow.scale, narrow.bar.length), (1.5, 640.0));
    }

    #[test]
    fn a_radius_is_one_for_every_corner_or_a_table_of_them() {
        let one = settings("return { bar = { radius = 6 } }").unwrap();
        assert_eq!(one.bar.radius, [6.0; 4]);
        let named = r#"return { panel = { radius = {
            top_left = 1, top_right = 2, bottom_right = 3, bottom_left = 4,
        } } }"#;
        assert_eq!(settings(named).unwrap().panel.radius, [1.0, 2.0, 3.0, 4.0]);
        let two = "return { panel = { radius = { bottom_left = 14, bottom_right = 14 } } }";
        assert_eq!(settings(two).unwrap().panel.radius, [0.0, 0.0, 14.0, 14.0]);
        let none = settings("return { panel = { radius = {} } }").unwrap();
        assert_eq!(none.panel.radius, [0.0; 4]);
    }

    #[test]
    fn a_misspelt_setting_is_an_error_naming_it_and_the_right_ones() {
        let err = settings("return { bar = { thicknes = 44 } }").unwrap_err();
        assert!(
            err.contains("`thicknes`") && err.contains("`thickness`"),
            "{err}"
        );
        let err = settings("return { thickness = 44 }").unwrap_err();
        assert!(err.contains("`bar`") && err.contains("`panel`"), "{err}");
    }

    #[test]
    fn broken_luau_is_an_error_naming_its_line() {
        let err = settings("return {\n  bar = { thickness = }\n}").unwrap_err();
        assert!(err.starts_with("config.luau:2"), "{err}");
        let err = settings("local x = monitor.nope + 1\nreturn {}").unwrap_err();
        assert!(err.starts_with("config.luau:1"), "{err}");
        assert!(!err.contains('\n'), "{err}");
    }

    #[test]
    fn a_script_that_returns_no_table_is_an_error() {
        let err = settings("return 5").unwrap_err();
        assert!(err.contains("not a table"), "{err}");
    }

    #[test]
    fn a_script_that_never_ends_is_stopped() {
        let started = Instant::now();
        let err = settings("while true do end\nreturn {}").unwrap_err();
        assert!(
            err.starts_with("config.luau: ") && err.contains("longer than"),
            "{err}"
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn the_script_cannot_change_what_every_run_sees() {
        let err = settings("monitor.width = 1\nreturn {}").unwrap_err();
        assert!(
            err.contains("readonly") || err.contains("read-only"),
            "{err}"
        );
    }

    #[test]
    fn an_error_names_the_setting() {
        let err = settings(r#"return { bar = { thickness = "wide" } }"#).unwrap_err();
        assert!(err.starts_with("config.luau: bar.thickness: "), "{err}");
    }

    #[test]
    fn wrong_values_are_errors() {
        for (text, says) in [
            (
                "bar = { orientation = \"diagonal\" }",
                "Orientation.Horizontal or Orientation.Vertical",
            ),
            ("bar = { thickness = 0 }", "less than 1"),
            ("bar = { thickness = \"wide\" }", "thickness"),
            ("bar = { length = 0.5 }", "neither 0"),
            ("bar = { gap = -1 }", "gap -1 is negative"),
            ("bar = { radius = -2 }", "radius -2 is negative"),
            (
                "bar = { radius = { bottom_left = -4 } }",
                "radius -4 is negative",
            ),
            ("bar = { radius = { 1, 2, 3, 4 } }", "a table of them"),
            ("bar = { radius = { top = 2 } }", "no corner `top`"),
            (
                "bar = { inverse_radius = -3 }",
                "inverse_radius -3 is negative",
            ),
            ("border = -1", "border -1 is negative"),
            ("scale = 4", "scale 4 is outside 0.5 to 3"),
            ("scale = 0.25", "scale 0.25 is outside 0.5 to 3"),
            ("font = { family = \" \" }", "family is empty"),
            ("font = { size = 0.5 }", "size 0.5 is less than 1"),
            (
                "font = { weight = 1200 }",
                "weight 1200 is outside 1 to 1000",
            ),
            ("animation = { max_fps = -30 }", "max_fps -30 is negative"),
            ("hud = { show = 1 }", "hud.show"),
            ("frame = { width = -2 }", "width -2 is negative"),
            ("frame = { color = \"red\" }", "neither #rrggbb"),
            ("frame = { color = \"#12345\" }", "neither #rrggbb"),
            ("frame = { color = \"#+1234567\" }", "neither #rrggbb"),
            (
                "clock = { format = \"{:%H:%}\" }",
                "\"{:%H:%}\" is not text with times in braces",
            ),
            (
                "clock = { format = \"%H:%M\" }",
                "shows no time: put it in braces",
            ),
            ("clock = { panel = \"{:%H\" }", "clock.panel"),
            ("clock = { hover = \"{%A}\" }", "clock.hover"),
            ("switch = { label = \" \" }", "switch.label: label is blank"),
            (
                "animation = { popout = { stiffness = 0 } }",
                "animation.popout.stiffness: stiffness 0 is less than 1",
            ),
            ("animation = { drag = { damping = 0 } }", "less than 0.05"),
            (
                "animation = { detaching = { pull = 1 } }",
                "outside 0 to 0.9",
            ),
            (
                "animation = { detaching = { distance = 5 } }",
                "less than 20",
            ),
            ("animation = { wobble = { amount = -1 } }", "amount -1"),
            ("animation = { fold = { speed = 3 } }", "speed"),
            ("panel = { gap = 4 }", "gap"),
        ] {
            let err = settings(&format!("return {{ {text} }}")).unwrap_err();
            assert!(err.contains(says), "{text}: {err}");
        }
    }

    #[test]
    fn errors_name_the_file() {
        let err = read(Path::new("/nonexistent/tonish.luau")).unwrap_err();
        assert!(err.starts_with("/nonexistent/tonish.luau: "), "{err}");
        let err = evaluate("return 5", "@/x/config.luau", &stand_in(), None).unwrap_err();
        assert!(err.starts_with("/x/config.luau: "), "{err}");
    }

    #[test]
    fn install_writes_the_shipped_file_and_never_overwrites_one() {
        let folder = Folder::new("install");
        let path = folder.path().join("tonish").join("config.luau");
        install(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT);

        fs::write(&path, "return {}").unwrap();
        let again = install(&path).unwrap_err().kind();
        let kept = fs::read_to_string(&path).unwrap();
        assert_eq!(again, std::io::ErrorKind::AlreadyExists);
        assert_eq!(kept, "return {}");
    }

    #[test]
    fn the_types_are_written_when_they_differ() {
        let folder = Folder::new("types");
        let dir = folder.path();
        let path = dir.join("tonish.d.luau");
        let first = write_types(dir).unwrap();
        let unchanged = write_types(dir).unwrap();
        fs::write(&path, "-- an older tonish's types").unwrap();
        let older = write_types(dir).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!((first, unchanged, older), (true, false, true));
        assert_eq!(text, TYPES);
    }
}
