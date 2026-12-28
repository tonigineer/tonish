//! The settings' areas, a module each, by what a setting is about rather
//! than by the widget that shows it. An area has parts, which the window
//! shows on one page, one after another, under a strip of tabs; a part has
//! groups, and a group is a table of rows: a row names its setting's path,
//! its control, the functions that read and set its value, and what the
//! window says of it, so that a new setting in the window is a row and
//! nothing more.
//!
//! A widget's part comes from its module in `settings/widgets/`, and the
//! area only names it.

use super::presets::{self, Presets};
use crate::changes::{Changes, Value};
use crate::config::{self, Config};
use crate::icons::sets::IconSet;
use crate::icons::symbols::{IconStyle, Symbol};
use crate::looks::Look;
use crate::panel::{Orientation, SHORTEST, SPANS_WITHIN};

mod about;
mod appearance;
mod bar;
mod colours;
mod desktop;
mod drawing;
mod indicator;
mod media;
mod motion;
mod network;
mod notifications;
mod panels;
mod power;
mod screen;
mod system;

pub(super) use appearance::border_left_out;
pub(super) use colours::override_left_out;
pub(super) use screen::window_look_left_out;

/// How a row sets its setting.
#[derive(Clone, Copy, Debug)]
pub(super) enum Control {
    Slider(Slider),
    Toggle,
    /// The labels, and the values they set.
    Choice(&'static [(&'static str, &'static str)]),
    /// Which look a kind of control has, picked from all of them.
    Picker(Kind),
    /// A colour from a few, each a swatch, by its name and how the settings
    /// write it.
    Colors(&'static [(&'static str, &'static str)]),
    /// A colour that follows the scheme's colour named, as
    /// [`scheme_colour`](super::paints::scheme_colour) reads the name, or
    /// is one of its own picked from a sheet of colours.
    Paint(&'static str),
    /// An override of the scheme's colour `role`, on its light side or its
    /// dark: a paint row whose swatch and sheet take the scheme's own
    /// colours of that side, which the overrides are read from, rather
    /// than the pen's theme, which holds the overrides and may be the
    /// other side.
    Override {
        light: bool,
        role: config::Role,
    },
    /// The line under a side's overrides that adds one: it opens the
    /// scheme's colours the side doesn't override yet, and the one picked
    /// opens the sheet of colours on its row, which shows while that sheet
    /// is open and stays once a colour is picked there.
    AddOverride {
        light: bool,
    },
    /// A badge's colour, as [`Control::Paint`] is one, shown on a tile that
    /// holds the badge on its icon as the bar draws it, and named on one
    /// button, which opens the sheet of colours with tonish's for it first.
    Badge(crate::widgets::icon_badge::Kind),
    /// Text typed into a field, which the check says what it shows of,
    /// under the field, or what is wrong with.
    Text(Check),
    /// A path to what the chooser names, typed into a field as
    /// [`Control::Text`] is, beside a button that opens the desktop's file
    /// chooser for it.
    Path(Check, crate::chooser::Choose),
    /// A command sh runs, typed into a field as [`Control::Text`] is, but
    /// on a line of its own under the label and as wide as the group,
    /// since a command is often longer than the room beside a label. It
    /// shows the command alone, which is what it runs: the check says what
    /// an empty one does, faint in the field, or what is wrong with it.
    Command(Check),
    /// Every animation setting at once, or every one of the liquid's or of
    /// the panel's, a segment for each preset, as a choice is; none lit
    /// while the settings are none of them.
    Presets(Presets),
    /// A font family, picked from every one fontconfig has.
    Font,
    /// The colour scheme, picked from every one there is.
    Scheme,
    /// A block of figures on how tonish runs, as they are now, which sets
    /// nothing.
    Board(Board),
    /// A picture of what the rows round it make, drawn whole, as a board
    /// is, which sets nothing.
    Preview(Preview),
    /// The bar's three parts as lists of the widgets' names, beside the
    /// palette of every widget: a widget is dragged within a part, to
    /// another or off the bar, and opens its part at a click.
    Arrange,
    /// Which part of the bar holds the widget named, or none: a segment
    /// each, which sets the bar's three lists together.
    Place(&'static str),
    /// The codes a part's text fields take, by what each is, with what
    /// each shows now. A click on one types it into the field typed into.
    Codes(&'static [(&'static str, &'static str)]),
    /// An NZXT preset's control that no other setting has, as a curve.
    Nzxt(super::nzxt::Block),
    /// A few values of the setting at the path given, which a row of its
    /// own sets as text, a segment each, as a choice is: none lit while the
    /// setting is none of them. The function gives them, as the machine
    /// has them.
    Offers(
        &'static str,
        fn() -> &'static [(&'static str, &'static str)],
    ),
    /// A button with the word given, which does what the function does
    /// with the settings at a press and sets nothing.
    Button(&'static str, fn(&Config)),
}

/// What a text field's text shows, or what is wrong with it.
pub(super) type Check = fn(&str) -> Result<String, String>;

impl Control {
    /// The check of a control whose text is typed into a field.
    pub(super) fn check(self) -> Option<Check> {
        match self {
            Control::Text(check) | Control::Path(check, _) | Control::Command(check) => Some(check),
            _ => None,
        }
    }

    /// What a choice, the colours or the presets offer, by the word or the
    /// name each shows as and the value it sets.
    pub(super) fn options(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Control::Choice(options) | Control::Colors(options) => options.to_vec(),
            Control::Offers(_, offered) => offered().to_vec(),
            Control::Presets(presets) => (presets.all.iter()).map(|p| (p.name, p.name)).collect(),
            Control::Paint(_) | Control::Override { .. } => vec![("Scheme", "scheme")],
            Control::Place(_) => super::arrange::places(),
            _ => Vec::new(),
        }
    }
}

/// The blocks the About area and the game mode's part show how tonish
/// runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Board {
    /// tonish's name in bold type, the version, the commit and the build.
    Build,
    /// Frames a second and frame time, each on a tile over a graph of its
    /// past.
    Now,
    /// The memory in use, as a bar of its parts against the most so far.
    Memory,
    /// Who turned the game mode on, and what Hyprland refused of it.
    Gamemode,
}

impl Board {
    /// Its height at the window's sizes `m`, `width` wide.
    pub(super) fn height(self, m: super::Metrics, width: f32) -> f32 {
        let k = m.small() / 10.5;
        match self {
            Board::Build => 92.0 * k,
            Board::Now => super::board::now_height(width, k),
            Board::Memory => super::board::memory_height(k),
            Board::Gamemode => super::board::gamemode_height(m),
        }
    }
}

/// The pictures of what the settings make, each drawn by the shell's own
/// drawing of it: the Level Indicator area's by the indicator's, and the
/// Notifications area's by the column's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Preview {
    /// The indicator, hanging from a stretch of the monitor's right edge.
    Indicator,
    /// Its line, along an edge of a monitor under a fullscreen window.
    Line,
    /// The test notification, hanging from a stretch of the bar, across
    /// the top of its part.
    Notification,
}

/// What a picker picks the look of: one kind of control, or the family,
/// all three at once, or the icons' style or their set, by the setting it
/// sets: the shell's, `icons.style` and `icons.set`, or a widget's look's,
/// which offers the shell's first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Family,
    Slider,
    Toggle,
    Choice,
    Icons(&'static str),
    IconSet(&'static str),
}

/// The shell's icons' settings, which [`Kind::Icons`] and
/// [`Kind::IconSet`] set where they are not a widget's own.
pub(super) const ICON_STYLE: &str = "icons.style";
pub(super) const ICON_SET: &str = "icons.set";

/// What a widget's pickers and its font list call the shell's set, style
/// or family, which its look takes while it has none of its own.
pub(super) const SHELLS: &str = "The shell's";

/// The forms a hover takes, after the shell's, which a widget's look takes
/// and `hover.form` doesn't.
pub(super) const HOVER_FORMS: &[(&str, &str)] = &[
    (SHELLS, config::SHELL),
    ("Line", "line"),
    ("Card", "card"),
    ("Pictures", "pictures"),
];

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::Family => "Family",
            Kind::Slider => "Slider",
            Kind::Toggle => "Toggle",
            Kind::Choice => "Choice",
            Kind::Icons(_) => "Style",
            Kind::IconSet(_) => "Set",
        }
    }

    /// The widget whose look it sets, none for the shell's settings.
    fn widget(self) -> Option<&'static str> {
        match self {
            Kind::Icons(path) | Kind::IconSet(path) => {
                path.split_once(".look.").map(|(widget, _)| widget)
            }
            _ => None,
        }
    }

    /// How many options come before its own: the shell's, for a widget's.
    fn before(self) -> usize {
        usize::from(self.widget().is_some())
    }

    /// How many options it picks from.
    pub(super) fn count(self) -> usize {
        self.before()
            + match self {
                Kind::Icons(_) => IconStyle::ALL.len(),
                Kind::IconSet(_) => IconSet::ALL.len(),
                _ => Look::ALL.len(),
            }
    }

    /// Option `i`'s name, as the picker shows it.
    pub(super) fn option_name(self, i: usize) -> &'static str {
        let Some(i) = i.checked_sub(self.before()) else {
            return SHELLS;
        };
        match self {
            Kind::Icons(_) => IconStyle::ALL[i].name(),
            Kind::IconSet(_) => IconSet::ALL[i].name(),
            _ => Look::ALL[i].name(),
        }
    }

    /// Option `i` as the settings write it.
    pub(super) fn option_value(self, i: usize) -> &'static str {
        let Some(i) = i.checked_sub(self.before()) else {
            return config::SHELL;
        };
        match self {
            Kind::Icons(_) => IconStyle::ALL[i].value(),
            Kind::IconSet(_) => IconSet::ALL[i].value(),
            _ => Look::ALL[i].value(),
        }
    }

    /// The set and the style the icons are drawn in now where it sets
    /// them: a widget's, or the shell's.
    pub(super) fn icons(self, config: &Config) -> (IconSet, IconStyle) {
        let own = self.widget().and_then(|w| config.look(w));
        let (set, style) = (config.icons.set, config.icons.style);
        own.map_or((set, style), |l| {
            (l.icons.set.unwrap_or(set), l.icons.style.unwrap_or(style))
        })
    }

    /// What picking option `i` changes.
    pub(super) fn changes(self, i: usize) -> Vec<(&'static str, Value)> {
        let paths: &[&'static str] = match &self {
            Kind::Family => &["controls.slider", "controls.toggle", "controls.choice"],
            Kind::Slider => &["controls.slider"],
            Kind::Toggle => &["controls.toggle"],
            Kind::Choice => &["controls.choice"],
            Kind::Icons(path) | Kind::IconSet(path) => std::slice::from_ref(path),
        };
        let value = self.option_value(i);
        (paths.iter())
            .map(|p| (*p, Value::Text(value.into())))
            .collect()
    }

    /// The option the settings write as `value`.
    pub(super) fn find(self, value: &str) -> Option<usize> {
        (0..self.count()).find(|&i| self.option_value(i) == value)
    }

    /// The option chosen now, which for the family is the look all three
    /// share, and none where they differ.
    pub(super) fn chosen(self, config: &Config) -> Option<usize> {
        let k = config.controls;
        let value = match self {
            Kind::Family => (k.slider == k.toggle && k.toggle == k.choice).then_some(k.slider),
            Kind::Slider => Some(k.slider),
            Kind::Toggle => Some(k.toggle),
            Kind::Choice => Some(k.choice),
            Kind::Icons(_) | Kind::IconSet(_) => {
                let own = self.widget().and_then(|w| config.look(w));
                let value = match (self, own) {
                    (Kind::Icons(_), Some(l)) => l.icons.style.map_or(config::SHELL, |s| s.value()),
                    (Kind::IconSet(_), Some(l)) => l.icons.set.map_or(config::SHELL, |s| s.value()),
                    (Kind::Icons(_), None) => config.icons.style.value(),
                    _ => config.icons.set.value(),
                };
                return self.find(value);
            }
        }?;
        self.find(value.value())
    }

    /// The name of the option the settings write as `value`, or
    /// [`MIXED`] for none.
    pub(super) fn shown(self, value: &str) -> &'static str {
        self.find(value).map_or(MIXED, |i| self.option_name(i))
    }

    /// Its option as the settings write it, "mixed" for a family whose
    /// kinds differ.
    fn value(self, config: &Config) -> Value {
        let chosen = self.chosen(config).map(|i| self.option_value(i));
        Value::Text(chosen.unwrap_or("mixed").into())
    }

    /// For its row's animation, which shows what it picks with other
    /// options. Only the shell's settings: a widget's rows set its look
    /// themselves.
    fn set(self, config: &mut Config, v: &Value) {
        let Some(i) = self.find(v.text()) else {
            return;
        };
        if self.widget().is_some() {
            return;
        }
        let k = &mut config.controls;
        match self {
            Kind::Family => {
                let look = Look::ALL[i];
                (k.slider, k.toggle, k.choice) = (look, look, look);
            }
            Kind::Slider => k.slider = Look::ALL[i],
            Kind::Toggle => k.toggle = Look::ALL[i],
            Kind::Choice => k.choice = Look::ALL[i],
            Kind::Icons(_) => config.icons.style = IconStyle::ALL[i],
            Kind::IconSet(_) => config.icons.set = IconSet::ALL[i],
        }
    }
}

/// What a picker shows for a family whose kinds differ.
pub(super) const MIXED: &str = "Mixed";

#[derive(Clone, Copy, Debug)]
pub(super) struct Slider {
    pub(super) min: f32,
    pub(super) max: f32,
    pub(super) step: f32,
    pub(super) unit: &'static str,
    /// Shown for 0, where 0 means something of its own, as a bar's length
    /// of 0 spans the monitor.
    pub(super) zero: Option<&'static str>,
    /// From the shortest a bar gets to the monitor's length along the bar,
    /// whatever `min` and `max` say, which it then fills, as at 0, so that
    /// the slider never goes past what the monitor has, however it is
    /// turned, nor below what the layout makes of it.
    pub(super) fills: bool,
    /// For a radius, which corners it rounds, picked beside it.
    pub(super) corners: Option<Corners>,
    /// For a time of day, which it holds in hours after midnight and shows
    /// as "HH:MM", as the settings write it: hours alone would write a half
    /// hour as 22.5, which reads badly in the file.
    pub(super) clock: bool,
}

impl Slider {
    /// The value at `x` along `track`, on a multiple of the step, or at an
    /// end, which need not be one, as a bar's shortest length is not.
    pub(super) fn at(&self, x: f32, (x0, x1): (f32, f32)) -> f32 {
        let t = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
        let v = self.min + t * (self.max - self.min);
        let stepped = ((v / self.step).round() * self.step).clamp(self.min, self.max);
        [self.min, self.max].into_iter().fold(stepped, |best, end| {
            if (end - v).abs() < (best - v).abs() {
                end
            } else {
                best
            }
        })
    }

    /// What `v` from the settings comes to on the slider: a bar's length
    /// fills the monitor at 0, or as near it as spans it, and is never
    /// shorter than the layout makes it.
    pub(super) fn value(&self, v: f32) -> f32 {
        match (self.fills, v) {
            (true, _) if v == 0.0 || v >= self.max - SPANS_WITHIN => self.max,
            (true, _) => v.clamp(self.min, self.max),
            (false, _) => v,
        }
    }

    /// What the slider let go at `v` sets. At its far end, a filling one
    /// sets 0, which spans whatever monitor the settings meet: the
    /// monitor's length is a fraction at most zooms, and written to three
    /// places it falls short of the monitor.
    pub(super) fn setting(&self, v: f32) -> f32 {
        if self.fills && v >= self.max { 0.0 } else { v }
    }

    /// As the window shows it beside the slider.
    pub(super) fn show(&self, v: f32) -> String {
        if self.clock {
            return config::time_text(clock_time(v));
        }
        let v = self.value(v);
        if (v == 0.0 || (self.fills && v >= self.max))
            && let Some(zero) = self.zero
        {
            return zero.into();
        }
        // As many places as the step has, so that a step of 0.25 shows
        // 0.75 rather than rounding it to 0.8.
        let places = (0..3)
            .find(|&p| {
                let scaled = self.step * 10f32.powi(p);
                (scaled - scaled.round()).abs() < 1e-3
            })
            .unwrap_or(3) as usize;
        let n = format!("{v:.places$}");
        if self.unit.is_empty() {
            n
        } else {
            format!("{n} {}", self.unit)
        }
    }

    /// As it is on a monitor `screen` large, with the bar `along` it.
    pub(super) fn on(self, screen: (f32, f32), orientation: Orientation) -> Slider {
        if !self.fills {
            return self;
        }
        let along = orientation.along(screen);
        Slider {
            min: SHORTEST * along,
            max: along,
            ..self
        }
    }

    /// From 0 to 1 along it.
    pub(super) fn share(&self, v: f32) -> f32 {
        ((self.value(v) - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }
}

/// The time of day `hours` after midnight, to the minute, as a clock's
/// slider holds it.
pub(super) fn clock_time(hours: f32) -> jiff::civil::Time {
    let minutes = (hours * 60.0).round().clamp(0.0, 24.0 * 60.0 - 1.0) as i32;
    jiff::civil::Time::new((minutes / 60) as i8, (minutes % 60) as i8, 0, 0)
        .expect("a minute within the day is a time")
}

/// Time of day `t` in hours after midnight, for a clock's slider.
pub(super) fn clock_hours(t: jiff::civil::Time) -> f32 {
    f32::from(t.hour()) + f32::from(t.minute()) / 60.0
}

/// The four corners a radius slider rounds, top left first as CSS orders
/// them: their paths in the settings, which the window sets together, and
/// their radii now. The slider's value goes to the round ones, and a corner
/// at 0 stays square.
#[derive(Clone, Copy, Debug)]
pub(super) struct Corners {
    pub(super) paths: [&'static str; 4],
    pub(super) get: fn(&Config) -> [f32; 4],
}

impl Corners {
    pub(super) fn changes(&self, radii: [f32; 4]) -> Vec<(&'static str, Value)> {
        (self.paths.iter().zip(radii))
            .map(|(path, r)| (*path, Value::Number(r)))
            .collect()
    }
}

/// `r` for the corners of `radii` that are round, or for all four where
/// none is, so that a slider moved from 0 rounds the whole bar.
pub(super) fn round_corners(radii: [f32; 4], r: f32) -> [f32; 4] {
    let any = radii.iter().any(|&q| q > 0.0);
    radii.map(|q| if !any || q > 0.0 { r } else { 0.0 })
}

/// What a square corner picked beside its slider gets while every corner
/// is square, and the slider at 0 has no radius to give it.
pub(super) const CORNER: f32 = 12.0;

/// One setting in the window.
#[derive(Clone, Copy)]
pub(super) struct Row {
    /// In the settings, as in `changes.luau`.
    pub(super) path: &'static str,
    pub(super) label: &'static str,
    /// What it does, in a line under its label, where the label can't say
    /// it; empty for most.
    pub(super) about: &'static str,
    /// Whether it applies with the settings as they are, for a row that
    /// hangs on another setting, as the ping's host on the ping: it shows
    /// only then, set in under the row it hangs on, so that a part holds
    /// no control that changes nothing. None for a row that always applies.
    pub(super) when: Option<fn(&Config) -> bool>,
    pub(super) control: Control,
    pub(super) get: fn(&Config) -> Value,
    /// For a motion's animation, which shows the settings with other
    /// values, and a slider held, which shows the one under the pointer.
    pub(super) set: fn(&mut Config, &Value),
}

impl std::fmt::Debug for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.path)
    }
}

impl Row {
    /// What its arrow drops: its setting, each setting its presets set, or
    /// the bar's lists with the spacers' widths. None for a widget's part
    /// of the bar, whose arrow would drop every widget's with it, for the
    /// few values of a setting whose own row has its arrow, and for what
    /// sets nothing.
    pub(super) fn paths(&self) -> Vec<&'static str> {
        match self.control {
            Control::Presets(presets) => presets.paths(),
            Control::Arrange => super::arrange::list_paths(),
            Control::Place(_)
            | Control::Board(_)
            | Control::Preview(_)
            | Control::Codes(_)
            | Control::Offers(..)
            | Control::Button(..)
            | Control::AddOverride { .. }
            | Control::Nzxt(super::nzxt::Block::Modes) => Vec::new(),
            Control::Nzxt(block) => [self.path].into_iter().chain(block.also()).collect(),
            _ => vec![self.path],
        }
    }

    /// Whether the window set anything it sets, which its arrow drops.
    pub(super) fn set_here(&self, changes: &Changes) -> bool {
        self.paths().iter().any(|p| changes.sets(p))
    }

    /// Whether it is a setting to find by its words, rather than a block
    /// that belongs to its part alone.
    pub(super) fn found(&self) -> bool {
        !matches!(
            self.control,
            Control::Arrange
                | Control::Place(_)
                | Control::Board(_)
                | Control::Preview(_)
                | Control::Codes(_)
                | Control::Nzxt(super::nzxt::Block::Modes)
        )
    }
}

pub(super) struct Group {
    pub(super) title: &'static str,
    pub(super) rows: &'static [Row],
}

impl Group {
    /// Whether it holds previews alone, as the one across the top of the
    /// Notifications part does, which comes before [`GROUPS`].
    pub(super) fn previews(&self) -> bool {
        (self.rows.iter()).all(|r| matches!(r.control, Control::Preview(_)))
    }
}

/// The groups every widget's part has alike, by the one name each goes by,
/// in the order they come in a part, after a group of previews where it
/// has one. What is a widget's own comes between the panel's and the
/// readings'.
pub(super) const GROUPS: [&str; 5] = [
    "On the bar",
    "Look",
    "Panel",
    "Readings",
    "Wheel and clicks",
];

/// [`GROUPS`] by name, for the tables.
pub(super) mod group {
    use super::GROUPS;

    pub(in crate::settings) const ON_THE_BAR: &str = GROUPS[0];
    pub(in crate::settings) const LOOK: &str = GROUPS[1];
    pub(in crate::settings) const PANEL: &str = GROUPS[2];
    pub(in crate::settings) const READINGS: &str = GROUPS[3];
    pub(in crate::settings) const WHEEL_AND_CLICKS: &str = GROUPS[4];
}

/// A part of an area, on the area's page under its heading, which its tab
/// glides to.
pub(super) struct Part {
    pub(super) name: &'static str,
    pub(super) groups: &'static [Group],
    /// The widget it holds the settings of, by its name, which a click on
    /// the widget's name among the bar's opens it for.
    pub(super) widget: Option<&'static str>,
}

/// The sections the sidebar lists the areas in, each under its heading:
/// how tonish looks, the shell's own surfaces, the bar's widgets, and
/// tonish itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Section {
    Look,
    Shell,
    Widgets,
    Tonish,
}

impl Section {
    pub(super) const ALL: [Section; 4] = [
        Section::Look,
        Section::Shell,
        Section::Widgets,
        Section::Tonish,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Section::Look => "Look",
            Section::Shell => "Shell",
            Section::Widgets => "Widgets",
            Section::Tonish => "tonish",
        }
    }
}

pub(super) struct Area {
    pub(super) name: &'static str,
    pub(super) section: Section,
    pub(super) symbol: Symbol,
    pub(super) parts: &'static [Part],
}

/// A slider from `min` to `max` in `step`s, with the `unit` it shows.
pub(super) const fn slider(min: f32, max: f32, step: f32, unit: &'static str) -> Control {
    Control::Slider(Slider {
        min,
        max,
        step,
        unit,
        zero: None,
        fills: false,
        corners: None,
        clock: false,
    })
}

/// Which part of the bar holds `widget`, the row every widget's part
/// starts with. `path` only tells it apart from the other rows: the three
/// lists it sets are settings of the bar's.
pub(super) const fn place(path: &'static str, widget: &'static str) -> Row {
    Row {
        path,
        label: "Part of the Bar",
        about: "",
        when: None,
        control: Control::Place(widget),
        get: |_| Value::Text(String::new()),
        set: |_, _| {},
    }
}

/// A row that is preview `which`, drawn whole, which shows while `when`
/// holds. Its path is no setting's.
pub(super) const fn preview(path: &'static str, which: Preview, when: fn(&Config) -> bool) -> Row {
    Row {
        path,
        label: "",
        about: "",
        when: Some(when),
        control: Control::Preview(which),
        get: |_| Value::Text(String::new()),
        set: |_, _| {},
    }
}

/// What a row of presets is while the settings they set are none of them.
pub(super) const CUSTOM: &str = "Custom";

pub(super) fn largest(radii: [f32; 4]) -> f32 {
    radii.iter().fold(0.0f32, |m, &r| m.max(r))
}

/// The About area, the last.
pub(super) const ABOUT: usize = AREAS.len() - 1;

/// The areas, in the sidebar's order: each section's together, in the
/// order of [`Section::ALL`].
pub(super) const AREAS: [Area; 15] = [
    appearance::AREA,
    colours::AREA,
    motion::AREA,
    bar::AREA,
    screen::AREA,
    panels::AREA,
    indicator::AREA,
    notifications::AREA,
    desktop::AREA,
    media::AREA,
    network::AREA,
    system::AREA,
    power::AREA,
    drawing::AREA,
    about::AREA,
];

/// Every row, of every part of every area.
pub(super) fn rows() -> impl Iterator<Item = &'static Row> {
    (AREAS.iter())
        .flat_map(|a| a.parts)
        .flat_map(|p| p.groups)
        .flat_map(|g| g.rows)
}

/// The row of setting `path`, in any area.
pub(super) fn row_of(path: &str) -> Option<&'static Row> {
    rows().find(|r| r.path == path)
}

/// Where widget `name`'s settings are: the area and its part.
pub(super) fn part_of(name: &str) -> Option<(usize, usize)> {
    AREAS.iter().enumerate().find_map(|(a, area)| {
        let p = (area.parts.iter()).position(|p| p.widget == Some(name))?;
        Some((a, p))
    })
}
