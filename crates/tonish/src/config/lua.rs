//! Running the settings' script: in a fresh sandboxed Luau state for
//! every monitor, with `monitor` and the constants as globals, the
//! shipped file's table merged under the user's.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use engine::Output;
use mlua::{Lua, Table, Value, VmState};
use tracing::warn;

use super::*;

/// The global `Orientation`, which `tonish.d.luau` declares too: its
/// constants and the values they stand for, as
/// [`Orientation`](crate::panel::Orientation) reads them. Constants rather
/// than strings, so that luau-lsp completes them.
pub(super) const ORIENTATION: [(&str, &str); 2] =
    [("Horizontal", "horizontal"), ("Vertical", "vertical")];

/// The global `PingStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`PingStyle`].
pub(super) const PING_STYLE: [(&str, &str); 3] =
    [("Below", "below"), ("Behind", "behind"), ("Bars", "bars")];

/// The global `CountStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`CountStyle`].
pub(super) const COUNT_STYLE: [(&str, &str); 3] = [
    ("Corner", "corner"),
    ("Beside", "beside"),
    ("Hidden", "hidden"),
];

/// The global `UpdateRun`, as [`ORIENTATION`] is `Orientation`, for
/// [`UpdateRun`].
pub(super) const UPDATE_RUN: [(&str, &str); 2] = [("Panel", "panel"), ("Terminal", "terminal")];

/// The global `UpdateEnd`, as [`ORIENTATION`] is `Orientation`, for
/// [`UpdateEnd`].
pub(super) const UPDATE_END: [(&str, &str); 3] =
    [("Stay", "stay"), ("Back", "back"), ("Close", "close")];

/// The global `TerminalSize`, as [`ORIENTATION`] is `Orientation`, for
/// [`TerminalSize`].
pub(super) const TERMINAL_SIZE: [(&str, &str); 2] = [("Panel", "panel"), ("Own", "own")];

/// The global `TrayLook`, as [`ORIENTATION`] is `Orientation`, for
/// [`TrayLook`].
pub(super) const TRAY_LOOK: [(&str, &str); 3] =
    [("Logos", "logos"), ("Own", "own"), ("Mono", "mono")];

/// The global `Overflow`, as [`ORIENTATION`] is `Orientation`, for
/// [`Overflow`].
pub(super) const OVERFLOW: [(&str, &str); 2] = [("Panel", "panel"), ("Bar", "bar")];

/// The global `SoundLine`, as [`ORIENTATION`] is `Orientation`, for
/// [`SoundLine`].
pub(super) const SOUND_LINE: [(&str, &str); 3] =
    [("Glow", "glow"), ("Segments", "segments"), ("Sink", "sink")];

/// The global `IndicatorPlace`, as [`ORIENTATION`] is `Orientation`, for
/// [`IndicatorPlace`].
pub(super) const INDICATOR_PLACE: [(&str, &str); 3] =
    [("Top", "top"), ("Middle", "middle"), ("Bottom", "bottom")];

/// The global `SoundFullscreen`, as [`ORIENTATION`] is `Orientation`, for
/// [`SoundFullscreen`].
pub(super) const SOUND_FULLSCREEN: [(&str, &str); 3] = [
    ("Line", "line"),
    ("Indicator", "indicator"),
    ("Nothing", "nothing"),
];

/// The global `LineEdge`, as [`ORIENTATION`] is `Orientation`, for
/// [`LineEdge`].
pub(super) const LINE_EDGE: [(&str, &str); 2] = [("Bottom", "bottom"), ("Top", "top")];

/// The global `Label`, as [`ORIENTATION`] is `Orientation`, for [`Label`].
pub(super) const LABEL: [(&str, &str); 3] = [("Icon", "icon"), ("Text", "text"), ("None", "none")];

/// The global `Meter`, as [`ORIENTATION`] is `Orientation`, for [`Meter`].
pub(super) const METER: [(&str, &str); 4] = [
    ("Beside", "beside"),
    ("Under", "under"),
    ("Upright", "upright"),
    ("None", "none"),
];

/// The global `MeterStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`MeterStyle`].
pub(super) const METER_STYLE: [(&str, &str); 5] = [
    ("Slim", "slim"),
    ("Rail", "rail"),
    ("Duotone", "duotone"),
    ("Broken", "broken"),
    ("Ring", "ring"),
];

/// The global `Position`, as [`ORIENTATION`] is `Orientation`, for
/// [`LauncherPosition`].
pub(super) const POSITION: [(&str, &str); 3] =
    [("Bar", "bar"), ("Top", "top"), ("Center", "center")];

/// The global `Room`, as [`ORIENTATION`] is `Orientation`, for
/// [`LauncherRoom`].
pub(super) const ROOM: [(&str, &str); 3] = [("Over", "over"), ("Rest", "rest"), ("Part", "part")];

/// The global `WindowList`, as [`ORIENTATION`] is `Orientation`, for
/// [`WindowList`].
pub(super) const WINDOW_LIST: [(&str, &str); 4] = [
    ("Mixed", "mixed"),
    ("Grouped", "grouped"),
    ("Under", "under"),
    ("Sign", "sign"),
];

/// The global `WindowMark`, as [`ORIENTATION`] is `Orientation`, for
/// [`WindowMark`].
pub(super) const WINDOW_MARK: [(&str, &str); 3] = [
    ("Workspace", "workspace"),
    ("Badge", "badge"),
    ("Both", "both"),
];

/// The global `WindowLine`, as [`ORIENTATION`] is `Orientation`, for
/// [`WindowLine`].
pub(super) const WINDOW_LINE: [(&str, &str); 2] = [("Title", "title"), ("App", "app")];

/// The global `SumShow`, as [`ORIENTATION`] is `Orientation`, for
/// [`SumShow`].
pub(super) const SUM_SHOW: [(&str, &str); 3] =
    [("Row", "row"), ("Large", "large"), ("Field", "field")];

/// The global `Decimals`, as [`ORIENTATION`] is `Orientation`, for
/// [`Decimals`].
pub(super) const DECIMALS: [(&str, &str); 3] =
    [("Typed", "typed"), ("Comma", "comma"), ("Point", "point")];

/// The global `Source`, as [`ORIENTATION`] is `Orientation`, for
/// [`NzxtSource`].
pub(super) const SOURCE: [(&str, &str); 2] = [("Liquid", "liquid"), ("Cpu", "cpu")];

/// The global `Screen`, as [`ORIENTATION`] is `Orientation`, for
/// [`NzxtShows`].
pub(super) const SCREEN: [(&str, &str); 3] = [
    ("Liquid", "liquid"),
    ("Black", "black"),
    ("Picture", "picture"),
];

/// The global `Turn`, as [`ORIENTATION`] is `Orientation`, for
/// [`NzxtTurn`].
pub(super) const TURN: [(&str, &str); 4] = [
    ("None", "none"),
    ("Right", "right"),
    ("Over", "over"),
    ("Left", "left"),
];

/// The global `Hide`, as [`ORIENTATION`] is `Orientation`, for [`Hide`].
pub(super) const HIDE: [(&str, &str); 2] = [("Never", "never"), ("Maximised", "maximised")];

/// The global `Opens`, as [`ORIENTATION`] is `Orientation`, for [`Opens`].
pub(super) const OPENS: [(&str, &str); 6] = [
    ("Auto", "auto"),
    ("Widget", "widget"),
    ("Top", "top"),
    ("Right", "right"),
    ("Bottom", "bottom"),
    ("Left", "left"),
];

/// The global `Along`, as [`ORIENTATION`] is `Orientation`, for [`Along`].
pub(super) const ALONG: [(&str, &str); 3] =
    [("Start", "start"), ("Middle", "middle"), ("End", "end")];

/// The global `Quality`, as [`ORIENTATION`] is `Orientation`, for
/// [`Quality`].
pub(super) const QUALITY: [(&str, &str); 6] = [
    ("P480", "480p"),
    ("P720", "720p"),
    ("P1080", "1080p"),
    ("P1440", "1440p"),
    ("P2160", "2160p"),
    ("Best", "best"),
];

/// The global `Lighting`, as [`ORIENTATION`] is `Orientation`, for
/// [`NzxtEffect`].
pub(super) const LIGHTING: [(&str, &str); 9] = [
    ("Off", "off"),
    ("Fixed", "fixed"),
    ("Breathing", "breathing"),
    ("Fading", "fading"),
    ("Pulse", "pulse"),
    ("Wave", "wave"),
    ("Rainbow", "rainbow"),
    ("Candle", "candle"),
    ("Stars", "stars"),
];

/// The global `Speed`, as [`ORIENTATION`] is `Orientation`, for
/// [`NzxtSpeed`].
pub(super) const SPEED: [(&str, &str); 5] = [
    ("Slowest", "slowest"),
    ("Slower", "slower"),
    ("Normal", "normal"),
    ("Faster", "faster"),
    ("Fastest", "fastest"),
];

/// The global `Hold`, as [`ORIENTATION`] is `Orientation`, for
/// [`GamemodeSettings::power`].
pub(super) const HOLD: [(&str, &str); 3] = [
    ("Off", "off"),
    ("PowerSaver", "power-saver"),
    ("Performance", "performance"),
];

/// The global `NzxtMode`, as [`ORIENTATION`] is `Orientation`, for
/// [`PowerModeNzxt`] and [`GamemodeSettings::nzxt`].
pub(super) const NZXT_MODE: [(&str, &str); 3] =
    [("Quiet", "quiet"), ("Normal", "normal"), ("Full", "full")];

/// The global `Preset`, which `gamemode.nzxt` took before the NZXT modes
/// had names of their own: kept, so that a file written then still runs,
/// and read as the NZXT mode in its place through [`RENAMED`].
pub(super) const PRESET: [(&str, &str); 3] = [
    ("PowerSaver", "power-saver"),
    ("Balanced", "balanced"),
    ("Performance", "performance"),
];

/// The global `Animations`, as [`ORIENTATION`] is `Orientation`, for
/// [`Animations`].
pub(super) const ANIMATIONS: [(&str, &str); 3] =
    [("AsSet", "as-set"), ("Faster", "faster"), ("Off", "off")];

/// The global `Edge`, as [`ORIENTATION`] is `Orientation`, for
/// [`NotificationsEdge`].
pub(super) const EDGE: [(&str, &str); 5] = [
    ("Bar", "bar"),
    ("Top", "top"),
    ("Right", "right"),
    ("Bottom", "bottom"),
    ("Left", "left"),
];

/// The global `From`, as [`ORIENTATION`] is `Orientation`, for
/// [`NotificationsFrom`].
pub(super) const FROM: [(&str, &str); 4] = [
    ("Bell", "bell"),
    ("Middle", "middle"),
    ("Start", "start"),
    ("End", "end"),
];

/// The global `Rule`, as [`ORIENTATION`] is `Orientation`, for [`Rule`].
pub(super) const RULE: [(&str, &str); 3] =
    [("Show", "show"), ("Quietly", "quietly"), ("Never", "never")];

/// The global `TimeLeft`, as [`ORIENTATION`] is `Orientation`, for
/// [`TimeLeft`].
pub(super) const TIME_LEFT: [(&str, &str); 6] = [
    ("Line", "line"),
    ("Pill", "pill"),
    ("Edge", "edge"),
    ("Soft", "soft"),
    ("Glow", "glow"),
    ("Rim", "rim"),
];

/// The global `Drains`, as [`ORIENTATION`] is `Orientation`, for
/// [`Drains`].
pub(super) const DRAINS: [(&str, &str); 3] =
    [("Start", "start"), ("Middle", "middle"), ("End", "end")];

/// The global `SettingsWindow`, as [`ORIENTATION`] is `Orientation`, for
/// [`SettingsWindow`].
pub(super) const SETTINGS_WINDOW: [(&str, &str); 3] = [
    ("Maximized", "maximized"),
    ("Fullscreen", "fullscreen"),
    ("Normal", "normal"),
];

/// The global `Mode`, as [`ORIENTATION`] is `Orientation`, for [`Mode`].
pub(super) const MODE: [(&str, &str); 3] = [("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];

/// The global `Look`, as [`ORIENTATION`] is `Orientation`, for
/// [`Look`](crate::looks::Look): its constants are the looks' names.
pub(super) const LOOK: [(&str, &str); 12] = [
    ("Soft", "soft"),
    ("Wave", "wave"),
    ("Glass", "glass"),
    ("Line", "line"),
    ("Tuner", "tuner"),
    ("Field", "field"),
    ("Hardware", "hardware"),
    ("Brutal", "brutal"),
    ("Retro", "retro"),
    ("Pixel", "pixel"),
    ("Matrix", "matrix"),
    ("Terminal", "terminal"),
];

/// The constants of the looks that went, each with the value of the look
/// that took its place, so that a settings file that names one still reads.
pub(super) const OLD_LOOK: [(&str, &str); 11] = [
    ("Bold", "soft"),
    ("Capsule", "soft"),
    ("Labels", "soft"),
    ("Material", "wave"),
    ("Outline", "wave"),
    ("Neumorph", "glass"),
    ("Glow", "hardware"),
    ("Square", "pixel"),
    ("Dots", "matrix"),
    ("Bars", "matrix"),
    ("Minimal", "line"),
];

/// The global `IconStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`IconStyle`](crate::icons::symbols::IconStyle).
pub(super) const ICON_STYLE: [(&str, &str); 8] = [
    ("Thin", "thin"),
    ("Line", "line"),
    ("Bold", "bold"),
    ("Square", "square"),
    ("Duotone", "duotone"),
    ("AccentDuotone", "accent_duotone"),
    ("Filled", "filled"),
    ("Glow", "glow"),
];

/// The constant of the style that went, with the value of the style that
/// took its place, so that a settings file that names it still reads.
pub(super) const OLD_ICON_STYLE: [(&str, &str); 1] = [("Soft", "filled")];

/// The global `HoverStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`HoverStyle`].
pub(super) const HOVER_STYLE: [(&str, &str); 3] = [
    ("Drop", "drop"),
    ("Underlined", "underlined"),
    ("Outlined", "outlined"),
];

/// The global `HoverForm`, as [`ORIENTATION`] is `Orientation`, for
/// [`HoverForm`].
pub(super) const HOVER_FORM: [(&str, &str); 3] =
    [("Line", "line"), ("Card", "card"), ("Pictures", "pictures")];

/// The global `PanelShape`, as [`ORIENTATION`] is `Orientation`, for
/// [`PanelShape`].
pub(super) const PANEL_SHAPE: [(&str, &str); 5] = [
    ("Drop", "drop"),
    ("Round", "round"),
    ("Bell", "bell"),
    ("Waist", "waist"),
    ("Arch", "arch"),
];

/// The global `BadgeCorner`, as [`ORIENTATION`] is `Orientation`, for
/// [`BadgeCorner`].
pub(super) const BADGE_CORNER: [(&str, &str); 4] = [
    ("TopLeft", "top_left"),
    ("TopRight", "top_right"),
    ("BottomLeft", "bottom_left"),
    ("BottomRight", "bottom_right"),
];

/// The global `BadgeStyle`, as [`ORIENTATION`] is `Orientation`, for
/// [`BadgeStyle`].
pub(super) const BADGE_STYLE: [(&str, &str); 3] = [
    ("Filled", "filled"),
    ("Outlined", "outlined"),
    ("Symbol", "symbol"),
];

/// The global `IconSet`, as [`ORIENTATION`] is `Orientation`, for
/// [`IconSet`](crate::icons::sets::IconSet).
pub(super) const ICON_SET: [(&str, &str); 8] = [
    ("Tonish", "tonish"),
    ("Lucide", "lucide"),
    ("PhosphorThin", "phosphor_thin"),
    ("PhosphorFill", "phosphor_fill"),
    ("Picon", "picon"),
    ("SolarDuotone", "solar_duotone"),
    ("Pixelarticons", "pixelarticons"),
    ("GlyphsPoly", "glyphs_poly"),
];

/// The constants of the sets that went, each with the value of the set
/// that took its place, so that a settings file that names one still reads.
pub(super) const OLD_ICON_SET: [(&str, &str); 11] = [
    ("Tabler", "lucide"),
    ("Phosphor", "lucide"),
    ("MaterialSymbols", "lucide"),
    ("Solar", "lucide"),
    ("Plump", "lucide"),
    ("IconPark", "lucide"),
    ("Pepicons", "lucide"),
    ("Freehand", "phosphor_thin"),
    ("GameIcons", "picon"),
    ("FluentEmoji", "glyphs_poly"),
    ("Kameleon", "glyphs_poly"),
];

/// Settings take a few lines of arithmetic at most, so a script that runs
/// this long is stuck, and would freeze the shell.
pub(super) const TIME: Duration = Duration::from_millis(500);
/// The same, for a script that keeps allocating.
pub(super) const MEMORY: usize = 64 << 20;

/// Runs the script for `monitor`, in the profile named `profile`, whose
/// changes, `changes`, go over it. `name` is the chunk name its errors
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
    profile: &str,
    changes: Option<&str>,
) -> Result<Config, String> {
    let config = evaluate_once(text, name, monitor, profile, changes)?;
    if config.scale == 1.0 {
        return Ok(config);
    }
    let monitor = Output {
        size: scaled(monitor.size, config.scale),
        ..monitor.clone()
    };
    Ok(Config {
        scale: config.scale,
        ..evaluate_once(text, name, &monitor, profile, changes)?
    })
}

/// A monitor `size` large in logical pixels, in tonish's at `scale`.
pub fn scaled((w, h): (f32, f32), scale: f32) -> (f32, f32) {
    (w / scale, h / scale)
}

pub(super) fn evaluate_once(
    text: &str,
    name: &str,
    monitor: &Output,
    profile: &str,
    changes: Option<&str>,
) -> Result<Config, String> {
    let lua = state(monitor, profile).map_err(|e| format!("cannot run the settings: {e}"))?;
    let shipped = run(&lua, DEFAULT, "=default-config.luau")?;
    // Before any file goes over them, so that `changes.luau` converts its
    // sizes as `Changes` does, which knows of no other file.
    let sizes = Sizes::of(&shipped);
    let mine = run(&lua, text, name)?;
    rename(&lua, &mine, sizes, name)?;
    retire(&mine)?;
    retire_widgets(&mine)?;
    merge(&shipped, &mine).map_err(message)?;
    // What the settings' window changed, over the user's.
    if let Some(changes) = changes {
        let theirs = run(&lua, changes, "=changes.luau")?;
        rename(&lua, &theirs, sizes, "=changes.luau")?;
        retire(&theirs)?;
        retire_widgets(&theirs)?;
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
pub(super) fn state(monitor: &Output, profile: &str) -> mlua::Result<Lua> {
    let lua = Lua::new();
    let m = lua.create_table()?;
    m.set("name", monitor.name.clone())?;
    m.set("width", monitor.size.0)?;
    m.set("height", monitor.size.1)?;
    m.set("scale", monitor.scale)?;
    // Before the sandbox, which makes the globals read-only.
    lua.globals().set("monitor", m)?;
    lua.globals().set("profile", profile)?;
    constants(&lua, "Orientation", &ORIENTATION)?;
    constants(&lua, "Hide", &HIDE)?;
    constants(&lua, "Opens", &OPENS)?;
    constants(&lua, "Along", &ALONG)?;
    constants(&lua, "Look", &LOOK)?;
    // Set after the table has its guard, so that a misspelt look is told
    // the looks there are and not the old names beside them.
    let looks: mlua::Table = lua.globals().get("Look")?;
    for (constant, value) in OLD_LOOK {
        looks.set(constant, value)?;
    }
    // `Shell` among them for a widget's look, which takes the shell's set,
    // style or form for it, and which `icons.set`, `icons.style` and
    // `hover.form` don't take.
    let shell = [("Shell", SHELL)];
    constants(&lua, "IconStyle", &[&ICON_STYLE[..], &shell].concat())?;
    constants(&lua, "IconSet", &[&ICON_SET[..], &shell].concat())?;
    // After the guard, as the old looks are.
    let styles: mlua::Table = lua.globals().get("IconStyle")?;
    for (constant, value) in OLD_ICON_STYLE {
        styles.set(constant, value)?;
    }
    let sets: mlua::Table = lua.globals().get("IconSet")?;
    for (constant, value) in OLD_ICON_SET {
        sets.set(constant, value)?;
    }
    constants(&lua, "HoverForm", &[&HOVER_FORM[..], &shell].concat())?;
    constants(&lua, "HoverStyle", &HOVER_STYLE)?;
    constants(&lua, "PanelShape", &PANEL_SHAPE)?;
    constants(&lua, "BadgeCorner", &BADGE_CORNER)?;
    constants(&lua, "BadgeStyle", &BADGE_STYLE)?;
    constants(&lua, "PingStyle", &PING_STYLE)?;
    constants(&lua, "CountStyle", &COUNT_STYLE)?;
    constants(&lua, "UpdateRun", &UPDATE_RUN)?;
    constants(&lua, "UpdateEnd", &UPDATE_END)?;
    constants(&lua, "TerminalSize", &TERMINAL_SIZE)?;
    constants(&lua, "IndicatorPlace", &INDICATOR_PLACE)?;
    constants(&lua, "SoundFullscreen", &SOUND_FULLSCREEN)?;
    constants(&lua, "SoundLine", &SOUND_LINE)?;
    constants(&lua, "LineEdge", &LINE_EDGE)?;
    constants(&lua, "TrayLook", &TRAY_LOOK)?;
    constants(&lua, "Overflow", &OVERFLOW)?;
    constants(&lua, "Label", &LABEL)?;
    constants(&lua, "Meter", &METER)?;
    constants(&lua, "MeterStyle", &METER_STYLE)?;
    constants(&lua, "Mode", &MODE)?;
    constants(&lua, "Position", &POSITION)?;
    constants(&lua, "Room", &ROOM)?;
    constants(&lua, "WindowList", &WINDOW_LIST)?;
    constants(&lua, "WindowMark", &WINDOW_MARK)?;
    constants(&lua, "WindowLine", &WINDOW_LINE)?;
    constants(&lua, "SumShow", &SUM_SHOW)?;
    constants(&lua, "Decimals", &DECIMALS)?;
    constants(&lua, "Source", &SOURCE)?;
    constants(&lua, "Turn", &TURN)?;
    constants(&lua, "Screen", &SCREEN)?;
    constants(&lua, "Lighting", &LIGHTING)?;
    constants(&lua, "Speed", &SPEED)?;
    constants(&lua, "Hold", &HOLD)?;
    constants(&lua, "NzxtMode", &NZXT_MODE)?;
    constants(&lua, "Preset", &PRESET)?;
    constants(&lua, "Animations", &ANIMATIONS)?;
    constants(&lua, "Edge", &EDGE)?;
    constants(&lua, "From", &FROM)?;
    constants(&lua, "Rule", &RULE)?;
    constants(&lua, "TimeLeft", &TIME_LEFT)?;
    constants(&lua, "Drains", &DRAINS)?;
    constants(&lua, "SettingsWindow", &SETTINGS_WINDOW)?;
    constants(&lua, "Quality", &QUALITY)?;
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
pub(super) fn constants(lua: &Lua, name: &str, values: &[(&str, &str)]) -> mlua::Result<()> {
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

pub(super) fn run(lua: &Lua, text: &str, name: &str) -> Result<Table, String> {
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

/// A setting that has a new name, which a file may still set by its old
/// one, so that a file written for an older tonish keeps working: its old
/// path and its new, and what its old values come to.
pub struct Renamed {
    pub old: &'static str,
    pub new: &'static str,
    /// Each old text with the new one it stands for, where they differ.
    values: &'static [(&'static str, &'static str)],
    /// The old texts that stay under the old name, which still takes them.
    kept: &'static [&'static str],
    /// Whether a value the two lists don't name carries over as it is, for
    /// the new setting's check to judge, rather than being an error that
    /// names those `values` does.
    carried: bool,
}

/// What a value set by a [`Renamed`] setting's old name comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    /// It goes under the new name, as this text.
    As(&'static str),
    /// It goes under the new name as it is.
    Carried,
    /// It stays under the old name.
    Kept,
    /// The old name never took it.
    Wrong,
}

/// `hover.layout` said how the old hover was laid out, a column of meters
/// or a row, and `hover.detail`, after it, how much it showed: the one
/// figure on a line, or a few under a heading, which `hover.form` says as
/// the line or the card. `hover.detail` comes first, so that a file that
/// sets both has it win over the older name, as `put` keeps the first
/// value set. The others went into a widget's own look: the layout's
/// name's size, its colour, the OS's logo's colour where it was a colour,
/// and the traffic's font. The OS keeps `distro` and `own`, which no other
/// widget has, and the tray's `look` gives its name to the tray's look,
/// and says how its apps' icons look as `app_icons`. `gamemode.nzxt` keeps
/// its name and took the power modes' names for the NZXT mode in their
/// place, before the NZXT modes had names of their own; a value it doesn't
/// know carries over, so that its own error names the NZXT modes.
pub const RENAMED: &[Renamed] = &[
    Renamed {
        old: "hover.detail",
        new: "hover.form",
        values: &[("detailed", "card"), ("simple", "line")],
        kept: &[],
        carried: false,
    },
    Renamed {
        old: "hover.layout",
        new: "hover.form",
        values: &[("column", "card"), ("row", "line")],
        kept: &[],
        carried: false,
    },
    Renamed {
        old: "layout.text_size",
        new: "layout.look.scale",
        values: &[],
        kept: &[],
        carried: true,
    },
    Renamed {
        old: "layout.color",
        new: "layout.look.color",
        values: &[("icons", "scheme"), ("dimmed", "scheme")],
        kept: &[],
        carried: true,
    },
    Renamed {
        old: "os.color",
        new: "os.look.color",
        values: &[],
        kept: &["distro", "own"],
        carried: true,
    },
    Renamed {
        old: "net.font.family",
        new: "net.look.font.family",
        values: &[],
        kept: &[],
        carried: true,
    },
    Renamed {
        old: "net.font.weight",
        new: "net.look.font.weight",
        values: &[],
        kept: &[],
        carried: true,
    },
    Renamed {
        old: "tray.look",
        new: "tray.app_icons",
        values: &[],
        kept: &[],
        carried: true,
    },
    Renamed {
        old: "gamemode.nzxt",
        new: "gamemode.nzxt",
        values: &[
            ("power-saver", "quiet"),
            ("balanced", "normal"),
            ("performance", "full"),
        ],
        kept: &["quiet", "normal", "full"],
        carried: true,
    },
];

/// Sections that have a new name, which a file may still set by its old
/// one, as [`RENAMED`] has settings: the NZXT modes' presets, which were
/// the power modes' before the NZXT modes had names of their own, in the
/// same order.
pub const RENAMED_SECTIONS: &[(&str, &str)] = &[
    ("nzxt.power_saver", "nzxt.quiet"),
    ("nzxt.balanced", "nzxt.normal"),
    ("nzxt.performance", "nzxt.full"),
];

impl Renamed {
    /// What an old value comes to under the new name, `text` where it is
    /// a text.
    pub fn moved(&self, text: Option<&str>) -> Moved {
        if let Some(t) = text {
            if self.kept.contains(&t) {
                return Moved::Kept;
            }
            if let Some(&(_, to)) = self.values.iter().find(|(from, _)| *from == t) {
                return Moved::As(to);
            }
        }
        if self.carried {
            Moved::Carried
        } else {
            Moved::Wrong
        }
    }

    /// The old texts it takes, for its error.
    fn known(&self) -> String {
        let names: Vec<_> = (self.values.iter())
            .map(|(from, _)| format!("{from:?}"))
            .collect();
        names.join(" nor ")
    }
}

/// A size in pixels an older tonish had, which a widget's `look.scale`
/// says now, as a share of the size it was set beside: its old path and
/// its new, and that size, from `font.size` and `icons.size`.
pub struct Resized {
    pub old: &'static str,
    pub new: &'static str,
    of: fn(f32, f32) -> f32,
}

/// The traffic's font size, a share of the rates' at a scale of 1, and the
/// tray's icons' size, a share of the bar's icons' box.
pub const RESIZED: &[Resized] = &[
    Resized {
        old: "net.font.size",
        new: "net.look.scale",
        of: |font, _| font * crate::widgets::net::RATES,
    },
    Resized {
        old: "tray.size",
        new: "tray.look.scale",
        of: |font, icons| if icons > 0.0 { icons } else { font },
    },
];

impl Resized {
    /// The scale `size` comes to beside `font.size` and `icons.size`, in
    /// the scale's range and to two places, as the settings show it; 1 for
    /// 0, which was the shell's size.
    pub fn share(&self, size: f32, font: f32, icons: f32) -> f32 {
        if size <= 0.0 {
            return 1.0;
        }
        let share = (size / (self.of)(font, icons)).clamp(0.5, 2.0);
        (share * 100.0).round() / 100.0
    }
}

/// Settings an older tonish had and this one doesn't, which a file may
/// still set: left out, rather than an error, so that a file written for
/// that tonish keeps working, as [`RENAMED`] keeps a renamed one working.
/// `hover.gap` set how far the hover floated from the bar, before it hung
/// from it. `switch` set the button that ended tonish for another shell,
/// which went with it. `vpn` set the VPN's widget, which the network's took
/// in. `tray.mono` drew the tray's icons in the text's colour, which
/// `tray.app_icons` does: a renamed setting would take it, but `RENAMED`
/// maps texts, and `mono` was a boolean. `layout.icon_size` and
/// `layout.label_color` set the layout's picture and name apart, which share
/// the one scale and colour of its look, as every widget's do.
/// `spacer.unused` kept spacers in the settings' list of the widgets on no
/// part, which gave way to the palette: a spacer taken off the bar is gone,
/// as it drew nothing there. It was a count, or a list in an older tonish,
/// which `retire` takes out alike.
pub const RETIRED: &[&str] = &[
    "hover.gap",
    "switch",
    "vpn",
    "tray.mono",
    "layout.icon_size",
    "layout.label_color",
    "spacer.unused",
];

/// The settings that are tables of numbers by name, which `changes.luau`
/// holds whole, as [`Value::Map`](crate::changes::Value::Map)s: their keys
/// are names, which may hold any character, rather than settings to read as
/// a section, and an empty one is a table rather than an empty list.
pub const MAPS: &[&str] = &["sound.ceilings"];

/// The settings that are tables of lists by name, which `changes.luau`
/// holds whole, as [`Value::Lists`](crate::changes::Value::Lists), for
/// the reason [`MAPS`] are. One that is a plain list there is read as one.
pub const LISTS: &[&str] = &["theme.palette"];

/// Widgets an older tonish had and this one doesn't, which a part of the
/// bar may still name: left out of it, as [`RETIRED`] are, rather than an
/// error that would cost the file every other setting. The shipped file
/// had the switch on the right, so every copy of it still names one; the
/// VPN's is the network's now.
pub const RETIRED_WIDGETS: &[&str] = &["switch", "vpn"];

/// The table at `path` in `settings`, such as `hover` or `animation.popout`,
/// if it sets one there.
fn section(settings: &Table, path: &str) -> Option<Table> {
    (path.split('.').filter(|key| !key.is_empty())).try_fold(settings.clone(), |t, key| {
        t.raw_get::<Option<Table>>(key).ok().flatten()
    })
}

/// Each setting `mine`, from the file `name`, sets by its old name, under
/// its new one, and each of [`RENAMED_SECTIONS`] it sets. Before the merge,
/// since the shipped table sets the new name, which would win over the old
/// one in the table merged. A file that sets both has the new one win, and
/// of two sections, the old one fills in only what the new one leaves out.
///
/// The sizes of [`RESIZED`] become their shares too, of `font.size` and
/// `icons.size` as `mine` sets them, or else as `shipped` has them. A
/// section the moves leave empty goes, as the shipped table has none by
/// that name, and would take an empty one in and fail.
fn rename(lua: &Lua, mine: &Table, shipped: Sizes, name: &str) -> Result<(), String> {
    let file = name.trim_start_matches(['@', '=']);
    for &(old, new) in RENAMED_SECTIONS {
        let (path, key) = old.rsplit_once('.').unwrap_or_default();
        let Some(from) = section(mine, path) else {
            continue;
        };
        let value: Value = from.raw_get(key).map_err(message)?;
        if value.is_nil() {
            continue;
        }
        from.raw_set(key, Value::Nil).map_err(message)?;
        match (section(mine, new), value) {
            (Some(to), Value::Table(settings)) => fill(&to, &settings).map_err(message)?,
            (_, value) => put(lua, mine, new, value)?,
        }
    }
    let mut left = Vec::new();
    for r in RENAMED {
        let (path, old) = r.old.rsplit_once('.').unwrap_or_default();
        let Some(from) = section(mine, path) else {
            continue;
        };
        let value: Value = from.raw_get(old).map_err(message)?;
        // A table is a section of settings by that name, as the tray's
        // look is, rather than the old setting.
        if value.is_nil() || value.is_table() {
            continue;
        }
        let text = value.as_string().map(|t| t.to_string_lossy());
        let to = match r.moved(text.as_deref()) {
            Moved::Kept => continue,
            Moved::As(to) => Value::String(lua.create_string(to).map_err(message)?),
            Moved::Carried => value,
            Moved::Wrong => {
                let shown = text.map_or_else(|| value.type_name().to_owned(), |t| format!("{t:?}"));
                return Err(format!(
                    "{file}: {}: {old} {shown} is neither {}",
                    r.old,
                    r.known()
                ));
            }
        };
        from.raw_set(old, Value::Nil).map_err(message)?;
        put(lua, mine, r.new, to)?;
        left.push(path);
    }
    let own = Sizes::of(mine);
    let font = own.font.or(shipped.font).unwrap_or(0.0);
    let icons = own.icons.or(shipped.icons).unwrap_or(0.0);
    for r in RESIZED {
        let (path, old) = r.old.rsplit_once('.').unwrap_or_default();
        let Some(size) = number(mine, r.old) else {
            continue;
        };
        let share = r.share(size, font, icons);
        if let Some(from) = section(mine, path) {
            from.raw_set(old, Value::Nil).map_err(message)?;
        }
        put(lua, mine, r.new, Value::Number(f64::from(share)))?;
        left.push(path);
    }
    for path in left {
        let Some((parent, key)) = path.rsplit_once('.') else {
            continue;
        };
        let empty = section(mine, path).is_some_and(|t| t.pairs::<Value, Value>().next().is_none());
        if let (true, Some(parent)) = (empty, section(mine, parent)) {
            parent.raw_set(key, Value::Nil).map_err(message)?;
        }
    }
    Ok(())
}

/// The sizes a size of [`RESIZED`] becomes a share of, as a table of
/// settings sets them.
#[derive(Clone, Copy)]
struct Sizes {
    font: Option<f32>,
    icons: Option<f32>,
}

impl Sizes {
    fn of(settings: &Table) -> Self {
        Self {
            font: number(settings, "font.size"),
            icons: number(settings, "icons.size"),
        }
    }
}

fn number(settings: &Table, path: &str) -> Option<f32> {
    let (path, key) = path.rsplit_once('.')?;
    section(settings, path)?.raw_get::<Option<f32>>(key).ok()?
}

/// `value` at `path` in `settings`, with the sections on the way made where
/// it sets none, unless it sets it already, which wins over an old name.
fn put(lua: &Lua, settings: &Table, path: &str, value: Value) -> Result<(), String> {
    let mut table = settings.clone();
    let mut keys = path.split('.').peekable();
    while let Some(key) = keys.next() {
        let here: Value = table.raw_get(key).map_err(message)?;
        if keys.peek().is_none() {
            if here.is_nil() {
                table.raw_set(key, value).map_err(message)?;
            }
            return Ok(());
        }
        table = match here {
            Value::Table(t) => t,
            Value::Nil => {
                let t = lua.create_table().map_err(message)?;
                table.raw_set(key, &t).map_err(message)?;
                t
            }
            // Not a section, which the settings name as wrong.
            _ => return Ok(()),
        };
    }
    Ok(())
}

/// Each setting of the section `old` that the section `new` doesn't set,
/// at every depth, as [`put`] keeps the first value set. A list, such as a
/// curve's points, is one value, as [`merge`] has it.
fn fill(new: &Table, old: &Table) -> mlua::Result<()> {
    for pair in old.pairs::<Value, Value>() {
        let (key, value) = pair?;
        match (new.raw_get::<Value>(key.clone())?, &value) {
            (Value::Nil, _) => new.raw_set(key, value)?,
            (Value::Table(n), Value::Table(o)) if n.raw_len() == 0 && o.raw_len() == 0 => {
                fill(&n, o)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Takes each of [`RETIRED`] that `mine` sets out of it, before the merge,
/// where the shipped table, which doesn't know them, would take them in and
/// fail. Returns those it took out.
pub(super) fn retire(mine: &Table) -> Result<Vec<&'static str>, String> {
    let mut retired = Vec::new();
    for &setting in RETIRED {
        let (path, key) = setting.rsplit_once('.').unwrap_or(("", setting));
        let Some(section) = section(mine, path) else {
            continue;
        };
        if !section.raw_get::<Value>(key).map_err(message)?.is_nil() {
            section.raw_set(key, Value::Nil).map_err(message)?;
            retired.push(setting);
        }
    }
    Ok(retired)
}

/// Takes each of [`RETIRED_WIDGETS`] that a part of the bar in `mine` names
/// out of it, before the merge, as [`retire`] does. Returns the part and
/// the widget of each it took out.
pub(super) fn retire_widgets(mine: &Table) -> Result<Vec<(&'static str, String)>, String> {
    let mut retired = Vec::new();
    let Some(widgets) = section(mine, "widgets") else {
        return Ok(retired);
    };
    for part in ["left", "center", "right"] {
        let Some(names) = widgets.raw_get::<Option<Table>>(part).ok().flatten() else {
            continue;
        };
        // From the end, since each removal moves the rest down.
        for i in (1..=names.raw_len()).rev() {
            let name: Value = names.raw_get(i).map_err(message)?;
            let Some(name) = name.as_string().map(|n| n.to_string_lossy()) else {
                continue;
            };
            if RETIRED_WIDGETS.contains(&name.as_str()) {
                names.raw_remove(i).map_err(message)?;
                retired.push((part, name));
            }
        }
    }
    Ok(retired)
}

/// Section by section, at every depth, so that a section the script sets in
/// part keeps the shipped values of the rest. A radius is one value even as
/// a table: the corners it leaves out are square, not the shipped ones.
pub(super) fn merge(shipped: &Table, mine: &Table) -> mlua::Result<()> {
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
pub(super) fn message(e: mlua::Error) -> String {
    match e {
        mlua::Error::SyntaxError { message, .. } | mlua::Error::RuntimeError(message) => message,
        mlua::Error::MemoryError(_) => {
            format!("the settings used more than {} MiB of memory", MEMORY >> 20)
        }
        mlua::Error::CallbackError { cause, .. } => message((*cause).clone()),
        e => e.to_string(),
    }
}

/// Also checks that it runs, for the stand-in monitor, and names each
/// retired setting it sets and each spacer's width past [`Spacer::MOST`]:
/// here, where a file is read once at every save, rather than as it runs,
/// once for every monitor and twice at a scale.
pub fn read(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = chunk(path);
    evaluate(&text, &name, &stand_in(), DEFAULT_PROFILE, None)?;
    let lua =
        state(&stand_in(), DEFAULT_PROFILE).map_err(|e| format!("cannot run the settings: {e}"))?;
    let mine = run(&lua, &text, &name)?;
    for setting in retire(&mine)? {
        warn!(setting = %setting, file = %path.display(), "a setting tonish no longer has is left out");
    }
    for (part, widget) in retire_widgets(&mine)? {
        warn!(widget = %widget, part = %part, file = %path.display(), "a widget tonish no longer has is left out");
    }
    for (setting, width) in Spacer::too_wide(|path| number(&mine, path)) {
        warn_too_wide(&setting, width, path);
    }
    Ok(text)
}

/// One message for the settings file and the changes files alike, which
/// [`read`] and [`Changes::read`](crate::changes::Changes::read) give for
/// each width [`Spacer::too_wide`] finds in them.
pub fn warn_too_wide(setting: &str, width: f32, file: &Path) {
    warn!(setting = %setting, width = ?width, widest = ?Spacer::MOST, file = %file.display(), "a spacer wider than the widest is read as the widest");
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
