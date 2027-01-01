//! The settings of the widgets the bar holds, and where it holds them.

use std::collections::BTreeMap;

use serde::de::Error;
use serde::{Deserialize, Deserializer};

use super::*;
use crate::icons::sets::IconSet;
use crate::icons::symbols::IconStyle;

/// A widget's own look, each part of which is the shell's until it is set.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetLook {
    /// On the bar, its icons' and its text's colour; on its hover and its
    /// panel, the accent's, which tells its figures from their labels
    /// there, as one colour for all would not.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
    /// Its icons, its text and its room on the bar, as a share of the
    /// shell's, from 0.5 to 2. Its hover and its panel keep the shell's
    /// size, since a panel twice as large as the others, hanging from it,
    /// would look broken.
    #[serde(deserialize_with = "look_scale")]
    pub scale: f32,
    pub font: WidgetFont,
    pub icons: WidgetIcons,
    /// The form of its hover, the shell's `hover.form` where `None`.
    #[serde(deserialize_with = "look_hover")]
    pub hover: Option<HoverForm>,
}

/// A widget's family and weight, the shell's where blank or 0.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetFont {
    pub family: String,
    #[serde(deserialize_with = "look_weight")]
    pub weight: u16,
}

/// A widget's icon set and style, the shell's where `None`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetIcons {
    #[serde(deserialize_with = "look_set")]
    pub set: Option<IconSet>,
    #[serde(deserialize_with = "look_style")]
    pub style: Option<IconStyle>,
}

/// The word `look.icons` and `look.hover` take for the shell's set, style
/// or form, which the globals `IconSet`, `IconStyle` and `HoverForm` name
/// `Shell`.
pub const SHELL: &str = "shell";

fn look_scale<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("scale", 0.5, 2.0, f32::deserialize(d)?)
}

/// From 100 to 900, as the settings' slider has it, or 0 for the shell's.
fn look_weight<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let w = f32::deserialize(d)?;
    if w == 0.0 || (100.0..=900.0).contains(&w) {
        Ok(w.round() as u16)
    } else {
        Err(D::Error::custom(format!(
            "weight {w} is neither 0 nor from 100 to 900"
        )))
    }
}

/// `value` as one of `all` writes it, or [`SHELL`] for none.
fn own_or_shell<E: Error, T: Copy>(
    name: &str,
    value: &str,
    all: &[T],
    word: fn(T) -> &'static str,
) -> Result<Option<T>, E> {
    if value == SHELL {
        return Ok(None);
    }
    if let Some(&t) = all.iter().find(|&&t| word(t) == value) {
        return Ok(Some(t));
    }
    let words: Vec<String> = (all.iter().map(|&t| word(t)))
        .chain([SHELL])
        .map(|w| format!("{w:?}"))
        .collect();
    Err(E::custom(format!(
        "{name} {value:?} is none of {}",
        words.join(", ")
    )))
}

/// A set that went reads as the one that took its place, as `icons.set`
/// reads it, so that a widget's look in an older file still reads.
fn look_set<'de, D: Deserializer<'de>>(d: D) -> Result<Option<IconSet>, D::Error> {
    let value = String::deserialize(d)?;
    let value = IconSet::from_value(&value).map_or(value.as_str(), |set| set.value());
    own_or_shell("set", value, &IconSet::ALL, IconSet::value)
}

/// As [`look_set`], for the style that went.
fn look_style<'de, D: Deserializer<'de>>(d: D) -> Result<Option<IconStyle>, D::Error> {
    let value = String::deserialize(d)?;
    let value = IconStyle::from_value(&value).map_or(value.as_str(), |style| style.value());
    own_or_shell("style", value, &IconStyle::ALL, IconStyle::value)
}

fn look_hover<'de, D: Deserializer<'de>>(d: D) -> Result<Option<HoverForm>, D::Error> {
    own_or_shell(
        "hover",
        &String::deserialize(d)?,
        &HoverForm::ALL,
        HoverForm::value,
    )
}

impl Config {
    /// The form widget `name`'s hover takes: its look's own, or else the
    /// shell's.
    pub fn hover_form(&self, name: &str) -> HoverForm {
        (self.look(name).and_then(|l| l.hover)).unwrap_or(self.hover.form)
    }

    /// Widget `name`'s own look; none for the spacers, which show nothing,
    /// nor for a name that is no widget.
    pub fn look(&self, name: &str) -> Option<&WidgetLook> {
        Some(match name {
            "os" => &self.os.look,
            "launcher" => &self.launcher.look,
            "workspaces" => &self.workspaces.look,
            "layout" => &self.layout.look,
            "net" => &self.net.look,
            "system" => &self.system.look,
            "gpu" => &self.gpu.look,
            "disks" => &self.disks.look,
            "sound" => &self.sound.look,
            "brightness" => &self.brightness.look,
            "network" => &self.network.look,
            "bluetooth" => &self.bluetooth.look,
            "battery" => &self.battery.look,
            "updates" => &self.updates.look,
            "notifications" => &self.notifications.look,
            "tray" => &self.tray.look,
            "clock" => &self.clock.look,
            "power" => &self.power.look,
            "powermode" => &self.powermode.look,
            "nzxt" => &self.nzxt.look,
            "gamemode" => &self.gamemode.look,
            "video" => &self.video.look,
            "player" => &self.player.look,
            _ => return None,
        })
    }

    /// The spacers' sections, in the order of
    /// [`SPACERS`](crate::widgets::SPACERS).
    pub fn spacers(&self) -> [&Spacer; 3] {
        [&self.spacer, &self.spacer2, &self.spacer3]
    }
}

/// The launcher: its field on the bar and the list under it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LauncherSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// Without it, the widget takes no room on the bar, and only a
    /// message opens it.
    pub icon: bool,
    /// The field's length along the bar, where `room` doesn't make it
    /// shorter or longer, and the list's width.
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
    pub room: LauncherRoom,
    /// The rest of the row chosen, faint after what is typed, which the
    /// keys `accept` turns on take.
    pub suggest: bool,
    pub accept: Accept,
    pub apps: AppsMode,
    pub run: RunMode,
    pub command: CommandMode,
    pub windows: WindowsMode,
    pub sums: SumsMode,
}

/// The keys that take the launcher's suggestion: Ctrl+F, the right arrow
/// at the end of the line, and Tab, which otherwise steps through the rows.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accept {
    pub ctrl_f: bool,
    pub right: bool,
    pub tab: bool,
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
/// side has no room along it, and takes the top for the bar, as a bar
/// without the launcher does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LauncherPosition {
    #[default]
    Bar,
    Top,
    Center,
}

/// How far the field grows over the bar as it opens there, toward the
/// bar's middle, over the widgets it covers, which fade out under it:
/// `width` long over whatever comes after it, the next part too; over the
/// rest of its own part, at most `width` long; or over the whole of its
/// part, whatever `width` is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LauncherRoom {
    Over,
    #[default]
    Rest,
    Part,
}

/// Finding apps, what is typed without another mode's sign.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppsMode {
    pub label: String,
    #[serde(deserialize_with = "mode_color")]
    pub color: String,
    #[serde(deserialize_with = "launcher_results")]
    pub results: f32,
    /// Among apps that match alike, those started most and most lately
    /// first.
    pub frequent: bool,
    /// An app also matches by its name's letters in order, as `lw` finds
    /// LibreOffice Writer.
    pub loose: bool,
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

/// Finding the open windows, among the apps or after an `@`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowsMode {
    pub enabled: bool,
    pub list: WindowList,
    /// Windows before the apps that match alike.
    pub first: bool,
    /// The windows used last, before anything is typed.
    pub recent: bool,
    pub mark: WindowMark,
    pub line: WindowLine,
    /// The window that has the focus among them, last.
    pub current: bool,
    /// Shift+Enter on a window starts its app rather than going to it.
    pub another: bool,
    /// The tag and the colour of [`WindowList::Sign`], the one list that is
    /// a mode of its own.
    pub label: String,
    #[serde(deserialize_with = "mode_color")]
    pub color: String,
}

/// How the launcher lists windows with apps: in one list, the best match
/// first; in two groups under headings; each app's under it; or apart, only
/// after an `@`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowList {
    Mixed,
    Grouped,
    #[default]
    Under,
    Sign,
}

/// What tells a window from an app: its workspace at the row's end, a badge
/// on its app's icon, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowMark {
    #[default]
    Workspace,
    Badge,
    Both,
}

/// What a window's row says first, the other under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowLine {
    #[default]
    Title,
    App,
}

/// Working out a sum.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SumsMode {
    pub enabled: bool,
    pub show: SumShow,
    /// Only after an `=`, rather than whatever reads as a sum.
    pub sign: bool,
    pub decimals: Decimals,
    /// Enter closes the launcher once it has copied the result.
    pub close: bool,
    pub label: String,
    #[serde(deserialize_with = "mode_color")]
    pub color: String,
}

/// Where a sum's result shows: as a row of the list, as a taller one with
/// large figures, or in the field after the sum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SumShow {
    #[default]
    Row,
    Large,
    Field,
}

/// The mark before a result's decimals: the one typed, or a comma where
/// none was; or always the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decimals {
    #[default]
    Typed,
    Comma,
    Point,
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

/// The most rows the launcher's list can be set to show at once.
pub const MOST_RESULTS: f32 = 20.0;

pub(super) fn launcher_results<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("results", 1.0, MOST_RESULTS, f32::deserialize(d)?).map(f32::round)
}

pub(super) fn launcher_border<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("border", 0.0, 4.0, f32::deserialize(d)?)
}

pub(super) fn launcher_fill<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("fill", 0.0, 1.0, f32::deserialize(d)?)
}

/// The traffic widget: what it shows on the bar, how often it reads the
/// counters, its panel's graph, its ping, and its colours.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Net {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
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

/// Upload's and download's colours, and a ping's from good to bad, which
/// take the scheme's unless `custom`, and then each the scheme's where it
/// has none of its own.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetColors {
    pub custom: bool,
    #[serde(deserialize_with = "paint")]
    pub up: Paint,
    #[serde(deserialize_with = "paint")]
    pub down: Paint,
    #[serde(deserialize_with = "paint")]
    pub good: Paint,
    #[serde(deserialize_with = "paint")]
    pub warn: Paint,
    #[serde(deserialize_with = "paint")]
    pub bad: Paint,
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
    pub look: WidgetLook,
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
    pub look: WidgetLook,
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

/// The disks widget's, as the system's: which of the fullest filesystem's
/// space and the busiest drive's activity the bar shows and how, and the
/// panel's graph.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskStats {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    pub space: bool,
    pub activity: bool,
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
    /// How every meter on the bar looks, the system's and the GPU's, whose
    /// own `meter` says where it goes.
    pub meter_style: MeterStyle,
    /// The colour of a meter's reading, in `icons.color`'s words, where
    /// "accent" takes the accent for the first figure and the second colour
    /// for the memory.
    #[serde(deserialize_with = "meter_color")]
    pub meter_color: String,
}

/// How a meter on the bar looks, sized from the icons beside it: their
/// ink's height and their line's width.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MeterStyle {
    /// A pill three lines thick, on a track in the icons' colour.
    Slim,
    /// A track one line thick, with the reading over it a little bolder.
    Rail,
    /// An outline one line wide, filled faintly inside as a Duotone icon
    /// is, with the reading inside it.
    Duotone,
    /// Duotone's outline without the fill, stopping short at its far end,
    /// as Solar Broken's lines do.
    Broken,
    /// An arc round a smaller picture, filled clockwise from the bottom.
    /// Without a picture, a figure's meter is Slim.
    Ring,
}

fn meter_color<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    color_word(String::deserialize(d)?, &ICON_COLORS)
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
        if names[..i].contains(name) && !crate::widgets::is_spacer(name) {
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
    pub look: WidgetLook,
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
    /// Whose holidays its panel's month marks, as
    /// [`Holidays::parse`](crate::widgets::clock::holidays::Holidays::parse)
    /// reads it.
    #[serde(deserialize_with = "holidays")]
    pub holidays: String,
}

/// The operating system's logo on the bar, whose panel tells of the
/// system and of tonish.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Os {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// An icon's name in the icon theme, or blank for the one os-release
    /// names, which is the distribution's own.
    pub logo: String,
    /// The logo's colours while its look has none of its own: "distro"
    /// for the one os-release gives, which the panel's marks take too, or
    /// "own" for the logo's own.
    #[serde(deserialize_with = "logo_color")]
    pub color: String,
}

fn logo_color<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let text = String::deserialize(d)?;
    match text.as_str() {
        "own" | "distro" => Ok(text),
        _ => Err(D::Error::custom(format!(
            "color {text:?} is neither \"distro\" nor \"own\""
        ))),
    }
}

/// The sound: a speaker and the volume on the bar, and on its panel the
/// volumes and the devices.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The volume as a figure after the speaker on the bar.
    pub percent: bool,
    /// How far a wheel's notch over it turns the volume, in per cent.
    #[serde(deserialize_with = "sound_step")]
    pub step: f32,
    /// The most the sliders and the wheel turn a volume to, in per cent:
    /// past 100, the server amplifies what plays, as for a quiet device.
    #[serde(deserialize_with = "sound_most")]
    pub most: f32,
    /// Each playing app's volume on the panel.
    pub apps: bool,
    /// The input's volume and the inputs on the panel.
    pub input: bool,
    /// A change of the output's or the input's volume or mute shows the
    /// indicator, out of the monitor's right edge.
    pub indicator: bool,
    /// The pointer resting on the monitor's right edge brings the
    /// indicator out; only with `indicator`.
    pub edge: bool,
    /// How long the pointer rests on the right edge before it brings the
    /// indicator out, in seconds: long enough that a pointer passing to
    /// another monitor brings nothing.
    #[serde(deserialize_with = "sound_edge_delay")]
    pub edge_delay: f32,
    /// How long the indicator stays out after the last change, its line
    /// too, in seconds.
    #[serde(deserialize_with = "sound_indicator_duration")]
    pub indicator_duration: f32,
    /// Where along the monitor's right edge the indicator comes out.
    pub indicator_place: IndicatorPlace,
    /// How large the whole indicator is, what it holds and its padding, as
    /// a share of its size at the bar's text size, which it is laid out in.
    #[serde(deserialize_with = "sound_indicator_scale")]
    pub indicator_scale: f32,
    /// The room round the indicator's levels and between them, in pixels
    /// at an `indicator_scale` of 1.
    #[serde(deserialize_with = "sound_indicator_padding")]
    pub indicator_padding: f32,
    /// Which levels the indicator holds, and which of their changes bring
    /// it out: the output's volume, the input's, and the monitor's
    /// brightness, where tonish can set it.
    pub indicator_output: bool,
    pub indicator_input: bool,
    pub indicator_brightness: bool,
    /// What a change shows over a fullscreen window.
    pub fullscreen: SoundFullscreen,
    /// How the indicator's line looks, over a fullscreen window.
    pub line: SoundLine,
    /// How thick the line is, as a share of its look's own thickness.
    #[serde(deserialize_with = "sound_line_thickness")]
    pub line_thickness: f32,
    /// The edge the line runs along.
    pub line_edge: LineEdge,
    /// How long the line is, in per cent of the monitor's width, centred.
    #[serde(deserialize_with = "sound_line_length")]
    pub line_length: f32,
    /// How stiff the spring is that the indicator's levels move to a
    /// change on, which never overshoots: the stiffer, the faster.
    #[serde(deserialize_with = "sound_level_stiffness")]
    pub level_stiffness: f32,
    /// The colour of the output's level on the indicator, the scheme's
    /// accent where it has none of its own.
    #[serde(deserialize_with = "paint")]
    pub output_color: Paint,
    /// The input's, the scheme's second colour where it has none of its
    /// own.
    #[serde(deserialize_with = "paint")]
    pub input_color: Paint,
    /// The brightness's, the scheme's good colour where it has none of its
    /// own.
    #[serde(deserialize_with = "paint")]
    pub brightness_color: Paint,
    /// The colour of a level past 100 % on the indicator, the scheme's
    /// alert where it has none of its own.
    #[serde(deserialize_with = "paint")]
    pub amplified_color: Paint,
    /// The line's own colours for the output's level, the input's, the
    /// brightness and a level past 100 %, which follow the scheme as the
    /// indicator's do.
    #[serde(deserialize_with = "paint")]
    pub line_output_color: Paint,
    #[serde(deserialize_with = "paint")]
    pub line_input_color: Paint,
    #[serde(deserialize_with = "paint")]
    pub line_brightness_color: Paint,
    #[serde(deserialize_with = "paint")]
    pub line_amplified_color: Paint,
    /// The track behind the line's level, the scheme's surface where it has
    /// none of its own.
    #[serde(deserialize_with = "paint")]
    pub line_track_color: Paint,
    /// How strong the track is, in per cent.
    #[serde(deserialize_with = "sound_line_track_opacity")]
    pub line_track_opacity: f32,
    /// The line's mark at 100 %, where `most` is past it: white where it has
    /// none of its own, at 70 % of its own opacity.
    #[serde(deserialize_with = "paint")]
    pub line_mark_color: Paint,
    /// Each device's loudest, by the sound server's name for it, in per
    /// cent of its own full volume: what tonish shows and sets as 100 %.
    #[serde(deserialize_with = "sound_ceilings")]
    pub ceilings: BTreeMap<String, f32>,
}

/// How the line along the bottom edge shows the level that changed, over
/// a fullscreen window: a thin line under a soft halo of its colour, which
/// flares while the level moves; a segment for each wheel's step; or a
/// thick line that slides up out of the edge and sinks to half its height
/// when muted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundLine {
    #[default]
    Glow,
    Segments,
    Sink,
}

/// Where along the monitor's right edge the indicator comes out: at the
/// top of its straight part, in the middle or at the bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndicatorPlace {
    Top,
    #[default]
    Middle,
    Bottom,
}

/// What a change of the sound shows over a fullscreen window: the line, the
/// indicator as anywhere else, or nothing until the fullscreen ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundFullscreen {
    #[default]
    Line,
    Indicator,
    Nothing,
}

/// The edge of the monitor the indicator's line runs along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineEdge {
    #[default]
    Bottom,
    Top,
}

fn sound_step<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("step", 1.0, 25.0, f32::deserialize(d)?)
}

fn sound_most<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("most", 100.0, 150.0, f32::deserialize(d)?)
}

fn sound_ceilings<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, f32>, D::Error> {
    let ceilings = BTreeMap::<String, f32>::deserialize(d)?;
    for (name, &percent) in &ceilings {
        within(name, 1.0, 100.0, percent)?;
    }
    Ok(ceilings)
}

fn sound_edge_delay<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("edge_delay", 0.05, 2.0, f32::deserialize(d)?)
}

fn sound_indicator_duration<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("indicator_duration", 0.5, 5.0, f32::deserialize(d)?)
}

fn sound_indicator_scale<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("indicator_scale", 0.6, 2.0, f32::deserialize(d)?)
}

fn sound_indicator_padding<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("indicator_padding", 0.0, 24.0, f32::deserialize(d)?)
}

fn sound_line_thickness<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("line_thickness", 0.5, 3.0, f32::deserialize(d)?)
}

fn sound_line_length<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("line_length", 20.0, 100.0, f32::deserialize(d)?)
}

fn sound_line_track_opacity<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("line_track_opacity", 0.0, 100.0, f32::deserialize(d)?)
}

/// At 100, a press of 5 % takes two thirds of a second to come within half
/// a pixel of its level on a monitor 1422 wide, and over a second to
/// settle, most of the time the indicator stays out; at 800, it comes
/// within half a pixel in under a quarter of a second.
fn sound_level_stiffness<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("level_stiffness", 100.0, 800.0, f32::deserialize(d)?)
}

/// The monitors' brightness: a sun and its monitor's level on the bar,
/// and on its panel a slider for each monitor.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrightnessSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// Its monitor's level as a figure after the sun on the bar.
    pub percent: bool,
    /// How far a wheel's notch over it, and `tonish msg brightness up` and
    /// `down`, turn a monitor, in per cent of its most.
    #[serde(deserialize_with = "brightness_step")]
    pub step: f32,
}

fn brightness_step<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("step", 1.0, 25.0, f32::deserialize(d)?)
}

/// The system tray: the icons apps leave on the bar, and their menus.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraySettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    pub app_icons: TrayLook,
    /// The room between two icons, in pixels.
    #[serde(deserialize_with = "tray_gap")]
    pub gap: f32,
    /// The room at either end of it along the bar, in pixels, inside its
    /// capsule where it has one.
    #[serde(deserialize_with = "tray_padding")]
    pub padding: f32,
    /// The apps on the bar, by name, in the order they show there; those
    /// it doesn't name come after them, in the order they came.
    pub order: Vec<String>,
    pub overflow: TrayOverflow,
    /// The room between two entries of a menu, in pixels.
    #[serde(deserialize_with = "tray_spacing")]
    pub spacing: f32,
    /// How wide an app's menu is, and the room between its entries and its
    /// edges, in pixels.
    #[serde(deserialize_with = "tray_menu_width")]
    pub menu_width: f32,
    #[serde(deserialize_with = "tray_menu_padding")]
    pub menu_padding: f32,
    /// What a click does: "activate", the app's window showing, or "menu".
    #[serde(deserialize_with = "tray_click")]
    pub click: String,
    /// The icons of apps that rest, which most trays leave out.
    pub passive: bool,
    /// The apps whose icons stay off the bar, by name, apart by commas.
    pub hide: String,
}

/// The apps that wait under the tray's chevron, and the panel a click on
/// it opens them in. The room is in pixels.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrayOverflow {
    /// By name, in the order they show there. An app named nowhere shows
    /// on the bar, where its arrival is seen.
    pub apps: Vec<String>,
    pub opens: Overflow,
    /// Between the chevron and the first icon after it.
    #[serde(deserialize_with = "overflow_chevron_gap")]
    pub chevron_gap: f32,
    /// How many icons a row of the panel holds, a whole number.
    #[serde(deserialize_with = "overflow_columns")]
    pub columns: f32,
    /// Round each icon in the panel, which lights under the pointer.
    #[serde(deserialize_with = "overflow_tile")]
    pub tile: f32,
    /// Between two tiles.
    #[serde(deserialize_with = "overflow_gap")]
    pub gap: f32,
    /// Between the tiles and the panel's edges.
    #[serde(deserialize_with = "overflow_padding")]
    pub padding: f32,
}

/// Where a click on the tray's chevron shows the apps under it: in a panel
/// hanging from it, or on the bar beside it, sliding out and pushing the
/// widgets beside the tray along.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Overflow {
    #[default]
    Panel,
    Bar,
}

fn overflow_chevron_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("chevron_gap", 0.0, 24.0, f32::deserialize(d)?)
}

fn overflow_columns<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("columns", 1.0, 8.0, f32::deserialize(d)?).map(f32::round)
}

fn overflow_tile<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("tile", 0.0, 16.0, f32::deserialize(d)?)
}

fn overflow_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("gap", 0.0, 16.0, f32::deserialize(d)?)
}

fn overflow_padding<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("padding", 0.0, 24.0, f32::deserialize(d)?)
}

/// How the tray draws an app's icon: its logo, traced into tonish and
/// drawn as the bar's other icons are, or its first letter on a tile where
/// tonish has none; the app's own icon; or that in the text's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayLook {
    #[default]
    Logos,
    Own,
    Mono,
}

fn tray_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("gap", 0.0, 24.0, f32::deserialize(d)?)
}

fn tray_padding<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("padding", 0.0, 24.0, f32::deserialize(d)?)
}

fn tray_spacing<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("spacing", -12.0, 16.0, f32::deserialize(d)?)
}

fn tray_menu_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("menu_width", 200.0, 400.0, f32::deserialize(d)?)
}

fn tray_menu_padding<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("menu_padding", 0.0, 16.0, f32::deserialize(d)?)
}

fn tray_click<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let text = String::deserialize(d)?;
    match text.as_str() {
        "activate" | "menu" => Ok(text),
        _ => Err(D::Error::custom(format!(
            "click {text:?} is neither \"activate\" nor \"menu\""
        ))),
    }
}

/// The network, "network" in the widget lists: the connection in use, the
/// VPN and Tailscale.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The connection's name after its picture on the bar.
    pub label: bool,
    /// The Wi-Fi signal in dBm after the picture on the bar, which the
    /// network reader then takes from the kernel every few seconds.
    pub signal: bool,
}

/// Updates, "updates" in the widget lists: the packages that have them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdatesSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    pub count: CountStyle,
    /// The count's on the bar, the scheme's accent where it has none of
    /// its own.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
    /// Whether it reads Arch's news.
    pub news: bool,
    /// Minutes between two checks.
    #[serde(deserialize_with = "updates_every")]
    pub every: f32,
    /// Whether it checks the AUR too, with paru or yay where either is
    /// installed.
    pub aur: bool,
    pub colors: UpdatesColors,
    pub update: UpdateSettings,
    pub terminal: UpdateTerminal,
}

/// The update that the panel's Update runs.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateSettings {
    /// What bash runs; blank for the AUR helper's or pacman's own, which
    /// alone leaves out the packages left out on the panel.
    pub command: String,
    /// Whether the blank command asks before it goes on, as pacman does
    /// without `--noconfirm`.
    pub confirm: bool,
    pub run: UpdateRun,
    /// What the panel does once the update has ended well there. One that
    /// failed stays, so that what went wrong can be read.
    pub ended: UpdateEnd,
    /// A notification once the update has ended on the panel, through
    /// whichever program serves them.
    pub notify: bool,
}

/// Where the update runs: in the panel's terminal, or in the terminal app
/// the launcher's `run.terminal` names, which shows its own end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateRun {
    #[default]
    Panel,
    Terminal,
}

/// What the panel does once the update has ended well on it: it stays on
/// the terminal, goes back to the packages, or closes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateEnd {
    #[default]
    Stay,
    Back,
    Close,
}

/// The terminal the panel shows the update in.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateTerminal {
    pub font: TerminalFont,
    /// The tile behind the text, the scheme's raised background where it
    /// has none of its own.
    #[serde(deserialize_with = "paint")]
    pub background: Paint,
    /// How strong the tile is, in per cent.
    #[serde(deserialize_with = "terminal_opacity")]
    pub opacity: f32,
    /// The text's, the scheme's text where it has none of its own.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
    pub size: TerminalSize,
    /// The panel's size while it shows the terminal, for
    /// [`TerminalSize::Own`], in logical pixels before the panel grows.
    #[serde(deserialize_with = "terminal_width")]
    pub width: f32,
    #[serde(deserialize_with = "terminal_height")]
    pub height: f32,
    /// How many of the last lines it keeps.
    #[serde(deserialize_with = "terminal_lines")]
    pub lines: f32,
}

/// The terminal's text, in a family as fontconfig picks a file for it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalFont {
    #[serde(deserialize_with = "family")]
    pub family: String,
    /// In logical pixels to the em, before the panel grows.
    #[serde(deserialize_with = "terminal_font_size")]
    pub size: f32,
}

/// How large the panel is while it shows the terminal: as it was when
/// Update was pressed, or `width` by `height`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalSize {
    #[default]
    Panel,
    Own,
}

fn terminal_opacity<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("opacity", 0.0, 100.0, f32::deserialize(d)?)
}

fn terminal_font_size<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("size", 7.0, 18.0, f32::deserialize(d)?)
}

fn terminal_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("width", 300.0, 1000.0, f32::deserialize(d)?).map(f32::round)
}

fn terminal_height<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("height", 200.0, 800.0, f32::deserialize(d)?).map(f32::round)
}

fn terminal_lines<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("lines", 50.0, 5000.0, f32::deserialize(d)?).map(f32::round)
}

/// The panel's colours for how much an update changes, which take the
/// scheme's unless `custom`, and then each the scheme's where it has none
/// of its own, as [`NetColors`] do.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdatesColors {
    pub custom: bool,
    #[serde(deserialize_with = "paint")]
    pub major: Paint,
    #[serde(deserialize_with = "paint")]
    pub minor: Paint,
    #[serde(deserialize_with = "paint")]
    pub patch: Paint,
    #[serde(deserialize_with = "paint")]
    pub rebuild: Paint,
}

/// Under five minutes, checks only load the mirrors; over twelve hours,
/// the count is too old to go by.
fn updates_every<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("every", 5.0, 720.0, f32::deserialize(d)?).map(f32::round)
}

/// How the bar shows how many packages have updates: small on the box's
/// corner, after the box in the bar's text, or not at all, the box's
/// colour alone saying that some wait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CountStyle {
    #[default]
    Corner,
    Beside,
    Hidden,
}

/// Notifications, "notifications" in the widget lists: the bell on the
/// bar, and the notifications tonish serves, which come out of the bar
/// whether a bar holds the bell or not.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationsSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// tonish serves the session's notifications, once no other program
    /// does.
    pub serve: bool,
    /// The edge of the monitor the column comes out of.
    pub edge: NotificationsEdge,
    /// Where along that edge the column comes out.
    pub from: NotificationsFrom,
    /// How long a notification shows when its app leaves that to tonish,
    /// in seconds.
    #[serde(deserialize_with = "notifications_timeout")]
    pub timeout: f32,
    /// How many show at once.
    #[serde(deserialize_with = "notifications_shown")]
    pub shown: f32,
    /// How many the bell's panel keeps.
    #[serde(deserialize_with = "notifications_history")]
    pub history: f32,
    /// What a notification of low urgency gets.
    pub low: Rule,
    /// How wide a notification is at the shipped text size, which it grows
    /// with as the bar's text does, in pixels.
    #[serde(deserialize_with = "notifications_width")]
    pub width: f32,
    /// How many lines of its body show at most.
    #[serde(deserialize_with = "notifications_lines")]
    pub lines: f32,
    /// The picture an app sends, beside the text.
    pub pictures: bool,
    pub time_left: NotificationsTimeLeft,
    pub dnd: NotificationsDnd,
    /// What plays as one comes out, or comes into the bell's open panel,
    /// unless it would be held back: a sound of the sound theme by its
    /// name, such as "message-new-instant", or a file. The app's own sound
    /// plays in its place, and none where the app asks for silence. While
    /// it is empty or names a sound that isn't there, nothing plays, the
    /// app's own included, since the apps are then told tonish plays none.
    pub sound: String,
}

/// The line along a notification's lower edge that drains as its time
/// goes. A critical one, which stays until it is closed, has it full and
/// still in the scheme's bad colour, in its `look` and `thickness`, even
/// while `show` is off.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationsTimeLeft {
    pub show: bool,
    pub look: TimeLeft,
    /// The scheme's accent where it has none of its own.
    #[serde(deserialize_with = "paint")]
    pub color: Paint,
    /// How strong its colour is, in per cent.
    #[serde(deserialize_with = "time_left_strength")]
    pub strength: f32,
    /// How thick it is, as a share of its look's own thickness.
    #[serde(deserialize_with = "time_left_thickness")]
    pub thickness: f32,
    /// A faint track under the whole of it, where its time has gone.
    pub track: bool,
    pub drains: Drains,
    /// Its colour turns to the scheme's alert over the last 30 % of its
    /// time.
    pub warn: bool,
}

/// How the line along a notification's lower edge looks: thin, on the
/// edge; a pill lifted off the edge, on its track; a band along the whole
/// edge, filling the card's corner at its fixed end and rounding down onto
/// the edge at its moving one; thin, its ends fading; thin under a halo of
/// its colour, as the sound's line glows; or the card's own line round its
/// lower corners, thick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimeLeft {
    Line,
    Pill,
    #[default]
    Edge,
    Soft,
    Glow,
    Rim,
}

/// Where the line along a notification's lower edge drains toward as its
/// time goes: its end moves toward its start, both ends toward its middle,
/// or its start toward its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Drains {
    #[default]
    Start,
    Middle,
    End,
}

/// What Do not disturb holds back besides itself, until when the bell
/// panel's morning button holds it, and when it holds every day. Do not
/// disturb itself is no setting: it holds while tonish runs, as the
/// notifications are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationsDnd {
    /// A fullscreen window on the monitor holds them back too.
    pub fullscreen: bool,
    /// A critical one comes through both.
    pub critical: bool,
    /// The next time of day the bell panel's morning button holds it
    /// until, written "HH:MM" in the settings.
    #[serde(deserialize_with = "time_of_day")]
    pub morning: jiff::civil::Time,
    pub hours: QuietHours,
}

/// Quiet hours: Do not disturb turns on at `from` and off at `to` every
/// day, across midnight where `to` comes before `from`. Both are written
/// "HH:MM" in the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuietHours {
    pub on: bool,
    #[serde(deserialize_with = "time_of_day")]
    pub from: jiff::civil::Time,
    #[serde(deserialize_with = "time_of_day")]
    pub to: jiff::civil::Time,
}

/// The edge of the monitor the notifications' column comes out of: the
/// bar's, or the frame's inside edge along a side of the monitor, which is
/// the monitor's own without a frame. A side the bar lies along is the
/// bar's. `Edge` in the settings, a name that here is the edge a card
/// hangs from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationsEdge {
    #[default]
    Bar,
    Top,
    Right,
    Bottom,
    Left,
}

/// Where along its edge the notifications' column comes out: under the
/// bell, or from the edge's middle, start or end. `From` in the settings,
/// a name that here would hide the `From` trait wherever the settings'
/// types are all brought in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationsFrom {
    /// From the bar's middle where no bar holds the bell.
    #[default]
    Bell,
    Middle,
    Start,
    End,
}

/// What a notification gets: shown, kept quiet, going to the history and
/// the count alone as Do not disturb keeps it, or refused. The spec leaves
/// how low and normal ones show to the server, but has a critical one stay
/// until it is closed, so a rule is for those below critical alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    #[default]
    Show,
    Quietly,
    /// Closed as expired as it comes, which tells the app it is gone, and
    /// kept nowhere.
    Never,
}

fn notifications_timeout<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    seconds("notifications.timeout", f32::deserialize(d)?)
}

fn notifications_shown<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("shown", 1.0, 5.0, f32::deserialize(d)?).map(f32::round)
}

fn notifications_history<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("history", 0.0, 200.0, f32::deserialize(d)?).map(f32::round)
}

fn notifications_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("width", 300.0, 520.0, f32::deserialize(d)?).map(f32::round)
}

fn notifications_lines<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("lines", 1.0, 6.0, f32::deserialize(d)?).map(f32::round)
}

/// Under 10 %, the line can't be told from the card under it.
fn time_left_strength<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("strength", 10.0, 100.0, f32::deserialize(d)?)
}

fn time_left_thickness<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("thickness", 0.5, 3.0, f32::deserialize(d)?)
}

/// Bluetooth, "bluetooth" in the widget lists: the adapter and its devices.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BluetoothSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The connected device's name after the rune on the bar.
    pub label: bool,
}

/// The player, "player" in the widget lists: what any program plays, over
/// MPRIS.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
}

/// The battery, "battery" in the widget lists: UPower's display device on
/// the bar, and the battery's details on its panel.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatterySettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The level in percent below which it shows in the scheme's bad
    /// colour, while it runs on the battery.
    #[serde(deserialize_with = "battery_alert")]
    pub alert: f32,
    /// The level in percent beside the battery, before the time where both
    /// are on.
    pub level: bool,
    /// The time left or to full beside the battery. With `level` off, the
    /// level stands in where UPower tells no time.
    pub time: bool,
}

/// Under 5 %, the warning comes as the machine shuts down; past half, it
/// is no warning.
fn battery_alert<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("alert", 5.0, 50.0, f32::deserialize(d)?).map(f32::round)
}

/// The power mode, "powermode" in the widget lists: power-profiles-daemon's
/// power saver, balanced or performance, which its panel switches, and the
/// NZXT mode the cooler runs in each.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerModeSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    pub nzxt: PowerModeNzxt,
}

/// The NZXT mode the cooler runs in each power mode, while the game mode
/// is off and no mode was picked by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerModeNzxt {
    #[serde(deserialize_with = "nzxt_mode")]
    pub power_saver: NzxtMode,
    #[serde(deserialize_with = "nzxt_mode")]
    pub balanced: NzxtMode,
    #[serde(deserialize_with = "nzxt_mode")]
    pub performance: NzxtMode,
}

impl PowerModeNzxt {
    /// Each power mode's NZXT mode in its own place, as the shipped file
    /// has them, for the cooler's thread before the shell first gives it
    /// the settings.
    pub const OWN: PowerModeNzxt = PowerModeNzxt {
        power_saver: NzxtMode::Quiet,
        balanced: NzxtMode::Normal,
        performance: NzxtMode::Full,
    };

    pub fn of(&self, mode: crate::widgets::powermode::Mode) -> NzxtMode {
        use crate::widgets::powermode::Mode;
        match mode {
            Mode::PowerSaver => self.power_saver,
            Mode::Balanced => self.balanced,
            Mode::Performance => self.performance,
        }
    }
}

/// The video, "video" in the widget lists: a link or a file played with
/// mpv in its card, which `tonish msg video play` starts.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The browser whose YouTube login yt-dlp reads, as its
    /// `--cookies-from-browser` takes it, such as `firefox:~/.zen/<profile>`,
    /// for the recommendations the card shows with nothing playing, and for
    /// mpv; empty shows none.
    pub login: String,
    /// The most a video plays at, which mpv asks yt-dlp for as it starts.
    pub quality: Quality,
    /// Whether mpv decodes on the GPU where it can safely, as its
    /// `hwdec=auto-safe` has it, or always on the CPU, as a video starts.
    pub hardware_decoding: bool,
    /// The volume a video starts at, from 0 to 100, mpv's own.
    #[serde(deserialize_with = "video_volume")]
    pub volume: f32,
    /// The card's width at the shipped size, from 320 to 960, which its
    /// text and its controls grow from with the font, and the video takes
    /// all of but the room at its sides.
    #[serde(deserialize_with = "video_width")]
    pub width: f32,
}

fn video_volume<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("volume", 0.0, 100.0, f32::deserialize(d)?)
}

/// At 320, the buttons under the video leave the volume's track 56 of the
/// 110 it takes at most; any narrower, and it is too short to set by.
fn video_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("width", 320.0, 960.0, f32::deserialize(d)?)
}

/// The most a video plays at, by its picture's height, or the best there
/// is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Quality {
    #[serde(rename = "480p")]
    P480,
    #[serde(rename = "720p")]
    P720,
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "1440p")]
    P1440,
    #[serde(rename = "2160p")]
    P2160,
    #[serde(rename = "best")]
    Best,
}

impl Quality {
    pub const ALL: [Quality; 6] = [
        Quality::P480,
        Quality::P720,
        Quality::P1080,
        Quality::P1440,
        Quality::P2160,
        Quality::Best,
    ];

    /// As the settings write it, under the constant `Quality.<name>`.
    pub fn value(self) -> &'static str {
        match self {
            Quality::P480 => "480p",
            Quality::P720 => "720p",
            Quality::P1080 => "1080p",
            Quality::P1440 => "1440p",
            Quality::P2160 => "2160p",
            Quality::Best => "best",
        }
    }

    /// The picture's height it plays at the most, in pixels; none for the
    /// best there is.
    pub fn height(self) -> Option<u32> {
        match self {
            Quality::P480 => Some(480),
            Quality::P720 => Some(720),
            Quality::P1080 => Some(1080),
            Quality::P1440 => Some(1440),
            Quality::P2160 => Some(2160),
            Quality::Best => None,
        }
    }
}

/// The power menu, "power" in the widget lists: Lock, Log out, the sleeps,
/// Restart, Firmware and Power off, which `tonish msg power` opens too.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The menu's entries, by their names, in the order it lists them, a
    /// divider between two of different groups.
    #[serde(deserialize_with = "power_entries")]
    pub entries: Vec<crate::widgets::power::Entry>,
    /// How many seconds every entry counts down before it runs, 0 to 60; 0
    /// runs them at once.
    #[serde(deserialize_with = "power_countdown")]
    pub countdown: f32,
    /// How many seconds the menu stays open without a key and with the
    /// pointer off it, 0 to 60; 0 keeps it open.
    #[serde(deserialize_with = "power_idle")]
    pub idle: f32,
    /// A line `sh` runs to lock the screen; empty asks logind to lock the
    /// session, which only a locker that listens to logind answers.
    pub lock: String,
    /// A line `sh` runs to log out; empty ends Hyprland where it runs, and
    /// else asks logind to end the session.
    pub logout: String,
}

fn power_entries<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Vec<crate::widgets::power::Entry>, D::Error> {
    use crate::widgets::power::Entry;
    let names = Vec::<String>::deserialize(d)?;
    let mut entries = Vec::new();
    for name in &names {
        let Some(entry) = Entry::from_name(name) else {
            let names: Vec<_> = (Entry::ALL.iter())
                .map(|e| format!("{:?}", e.name()))
                .collect();
            return Err(D::Error::custom(format!(
                "there is no power entry {name:?}, only {}",
                names.join(", ")
            )));
        };
        if entries.contains(&entry) {
            return Err(D::Error::custom(format!("{name:?} is there twice")));
        }
        entries.push(entry);
    }
    if entries.is_empty() {
        return Err(D::Error::custom("the menu needs at least one entry"));
    }
    Ok(entries)
}

fn power_countdown<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("countdown", 0.0, 60.0, f32::deserialize(d)?)
}

fn power_idle<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    within("idle", 0.0, 60.0, f32::deserialize(d)?)
}

/// The workspaces, "workspaces" in the widget lists: Hyprland's workspaces
/// and special workspaces, each in one of the looks below.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspacesSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// Which kind of mark a workspace has, each kind in the look its own
    /// setting picks: "dots", "names" or "apps".
    #[serde(deserialize_with = "workspaces_marks")]
    pub marks: String,
    #[serde(deserialize_with = "workspaces_dots")]
    pub dots: String,
    #[serde(deserialize_with = "workspaces_names")]
    pub names: String,
    #[serde(deserialize_with = "workspaces_apps")]
    pub apps: String,
    /// Which workspaces a bar shows: its monitor's, all, or all by monitor.
    #[serde(deserialize_with = "workspaces_monitors")]
    pub monitors: String,
    /// How the special workspaces show on the bar, and how each is marked.
    #[serde(deserialize_with = "workspaces_special")]
    pub special: String,
    #[serde(deserialize_with = "workspaces_tag")]
    pub tag: String,
    /// Special workspaces without a window, faint, where the rules name them.
    pub empty: bool,
    #[serde(deserialize_with = "workspaces_panel")]
    pub panel: String,
    /// How a switch of workspace moves the widget: the mark of the
    /// workspace in use, and with it the workspaces' lengths.
    #[serde(deserialize_with = "workspaces_motion")]
    pub motion: String,
}

/// The layout, "layout" in the widget lists: how the workspace in view on
/// its monitor tiles, on Hyprland.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutSettings {
    /// A capsule round it on the bar, in the shape `widgets.capsule` gives
    /// every one; `widgets.capsule.show` gives one to every widget.
    pub capsule: bool,
    pub look: WidgetLook,
    /// The layout's name after its picture on the bar.
    pub label: bool,
    /// A change of the layout in view brings its hover out of the bar for a
    /// moment, from the old layout to the new.
    pub announce: bool,
    /// On a scrolling workspace with columns out of view, a tab hanging
    /// from the bar under the picture, with a dash for each column, those
    /// in view in the accent.
    pub columns: bool,
}

/// A deserializer of a word that is one of `words`, for setting `name`.
macro_rules! one_of {
    ($f:ident, $name:literal, [$($word:literal),*]) => {
        fn $f<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
            let text = String::deserialize(d)?;
            let words = [$($word),*];
            if words.contains(&text.as_str()) {
                Ok(text)
            } else {
                let quoted: Vec<String> = words.iter().map(|w| format!("{w:?}")).collect();
                Err(D::Error::custom(format!(
                    "{} {text:?} is none of {}",
                    $name,
                    quoted.join(", ")
                )))
            }
        }
    };
}

one_of!(workspaces_marks, "marks", ["dots", "names", "apps"]);
one_of!(workspaces_dots, "dots", ["dots", "pill", "named", "dashes"]);
one_of!(
    workspaces_names,
    "names",
    ["plain", "tiles", "segments", "pips"]
);
one_of!(workspaces_apps, "apps", ["icons", "faces", "map", "active"]);
one_of!(workspaces_monitors, "monitors", ["own", "all", "grouped"]);
one_of!(
    workspaces_special,
    "special",
    ["chips", "badge", "one", "stage"]
);
one_of!(workspaces_tag, "tag", ["icon", "apps", "initial", "name"]);
one_of!(workspaces_panel, "panel", ["tiles", "list"]);
one_of!(workspaces_motion, "motion", ["glide", "stretch", "none"]);

/// Room on the bar, as often as the lists name it: one of the three
/// spacers, `spacer`, `spacer2` or `spacer3`, each a section of its own.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacer {
    /// Along the bar, the same for every spacer of its kind, so that two
    /// make twice the room.
    #[serde(deserialize_with = "spacer_width")]
    pub width: f32,
}

impl Spacer {
    /// The widest a spacer is, in pixels: room between widgets or at a
    /// part's ends. Wider room comes from the parts themselves, which stand
    /// at the bar's start, middle and end. The settings' window draws each
    /// spacer's width to scale within it.
    pub const MOST: f32 = 40.0;

    /// The spacers' widths past [`Spacer::MOST`] that `width` finds, by
    /// path, each with the width found there. `width` reads a setting by
    /// its path, from a table of settings as a file sets them.
    pub fn too_wide(width: impl Fn(&str) -> Option<f32>) -> Vec<(String, f32)> {
        (crate::widgets::SPACERS.iter())
            .map(|name| format!("{name}.width"))
            .filter_map(|path| (width(&path).filter(|&w| w > Self::MOST)).map(|w| (path, w)))
            .collect()
    }
}

/// A width past the most is read as the most rather than refused: tonish
/// 0.10.0 took spacers up to 400 pixels wide, and its files keep working.
/// This runs for every monitor, and twice at a scale, so the warning that
/// names such a width comes from where a file is read once, through
/// [`Spacer::too_wide`].
fn spacer_width<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let width = f32::deserialize(d)?;
    if width > Spacer::MOST {
        return Ok(Spacer::MOST);
    }
    within("width", 1.0, Spacer::MOST, width)
}
