//! The settings panel's pages, a module each, and the rows they are
//! tables of: a row names its setting's path, its control, the functions
//! that read and set its value, and what the panel says of it, so that a
//! new setting on the panel is a row and nothing more.

use super::presets::{self, Preset};
use crate::changes::{Changes, Value};
use crate::config::{self, Config};
use crate::icons::sets::IconSet;
use crate::icons::symbols::IconStyle;
use crate::looks::Look;
use crate::panel::{Orientation, SHORTEST, SPANS_WITHIN};

mod about;
mod appearance;
mod bar;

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
    /// A colour that follows the scheme's role named, or is one of its own
    /// picked from a sheet of colours.
    Paint(&'static str),
    /// Text typed into a field, which the check says what it shows of,
    /// under the field, or what is wrong with.
    Text(Check),
    /// Every animation setting at once, a segment for each preset, as a
    /// choice is; none lit while the settings are none of them.
    Presets(&'static [Preset]),
    /// A font family, picked from every one fontconfig has.
    Font,
    /// The colour scheme, picked from every one there is.
    Scheme,
    /// The active profile, picked from the profiles, which a sheet also
    /// makes, renames and deletes.
    Profiles,
    /// A block of figures on how tonish runs, as they are now, which sets
    /// nothing.
    Board(Board),
    /// The widgets in part `usize` of the bar, left, center or right, each
    /// a chip that shows its settings at a click and can be dragged.
    Widgets(usize),
    /// The bar's three parts side by side as one bar, and the widgets on
    /// none in a tray above it, each a chip that shows its settings at a
    /// click and can be dragged to another part.
    Strip,
    /// A line across the group that starts a part of it, its label a
    /// caption before the line. It sets nothing.
    Rule,
}

/// What a text field's text shows, or what is wrong with it.
pub(super) type Check = fn(&str) -> Result<String, String>;

impl Control {
    /// What a choice, the colours or the presets offer, by the word or the
    /// name each shows as and the value it sets.
    pub(super) fn options(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Control::Choice(options) | Control::Colors(options) => options.to_vec(),
            Control::Presets(presets) => presets.iter().map(|p| (p.name, p.name)).collect(),
            Control::Paint(_) => vec![("Scheme", "scheme")],
            _ => Vec::new(),
        }
    }
}

/// The About page's blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Board {
    /// tonish's name in bold type, the version, the commit and the build.
    Build,
    /// Frames, frame time, CPU and how long tonish has run, with their
    /// last seconds as bars.
    Now,
    /// The memory in use, as a bar of its parts against the most so far.
    Memory,
}

impl Board {
    /// Its height at the panel's sizes `m`.
    pub(super) fn height(self, m: super::Metrics) -> f32 {
        let k = m.small() / 10.5;
        match self {
            Board::Build => 92.0 * k,
            Board::Now => (super::board::SPAN_ROW + 2.0 * 84.0 + 8.0 + 4.0) * k,
            Board::Memory => super::board::memory_height(k),
        }
    }
}

/// What a picker picks the look of: one kind of control, or the family,
/// all three at once, or the icons' style or their set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Family,
    Slider,
    Toggle,
    Choice,
    Icons,
    IconSet,
}

impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Kind::Family => "Family",
            Kind::Slider => "Slider",
            Kind::Toggle => "Toggle",
            Kind::Choice => "Choice",
            Kind::Icons => "Style",
            Kind::IconSet => "Set",
        }
    }

    /// How many options it picks from.
    pub(super) fn count(self) -> usize {
        match self {
            Kind::Icons => IconStyle::ALL.len(),
            Kind::IconSet => IconSet::ALL.len(),
            _ => Look::ALL.len(),
        }
    }

    /// Option `i`'s name, as the picker shows it.
    pub(super) fn option_name(self, i: usize) -> &'static str {
        match self {
            Kind::Icons => IconStyle::ALL[i].name(),
            Kind::IconSet => IconSet::ALL[i].name(),
            _ => Look::ALL[i].name(),
        }
    }

    /// Option `i` as the settings write it.
    fn option_value(self, i: usize) -> &'static str {
        match self {
            Kind::Icons => IconStyle::ALL[i].value(),
            Kind::IconSet => IconSet::ALL[i].value(),
            _ => Look::ALL[i].value(),
        }
    }

    /// What picking option `i` changes.
    pub(super) fn changes(self, i: usize) -> Vec<(&'static str, Value)> {
        let paths: &[&'static str] = match self {
            Kind::Family => &["controls.slider", "controls.toggle", "controls.choice"],
            Kind::Slider => &["controls.slider"],
            Kind::Toggle => &["controls.toggle"],
            Kind::Choice => &["controls.choice"],
            Kind::Icons => &["icons.style"],
            Kind::IconSet => &["icons.set"],
        };
        let value = self.option_value(i);
        (paths.iter())
            .map(|p| (*p, Value::Text(value.into())))
            .collect()
    }

    /// The option the settings write as `value`.
    fn find(self, value: &str) -> Option<usize> {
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
            Kind::Icons => return self.find(config.icons.style.value()),
            Kind::IconSet => return self.find(config.icons.set.value()),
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
    /// options.
    fn set(self, config: &mut Config, v: &Value) {
        let Some(i) = self.find(v.text()) else {
            return;
        };
        let k = &mut config.controls;
        match self {
            Kind::Family => {
                let look = Look::ALL[i];
                (k.slider, k.toggle, k.choice) = (look, look, look);
            }
            Kind::Slider => k.slider = Look::ALL[i],
            Kind::Toggle => k.toggle = Look::ALL[i],
            Kind::Choice => k.choice = Look::ALL[i],
            Kind::Icons => config.icons.style = IconStyle::ALL[i],
            Kind::IconSet => config.icons.set = IconSet::ALL[i],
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

    /// As the panel shows it beside the slider.
    pub(super) fn show(&self, v: f32) -> String {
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

/// The four corners a radius slider rounds, top left first as CSS orders
/// them: their paths in the settings, which the panel sets together, and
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

/// One setting on the panel.
#[derive(Clone, Copy)]
pub(super) struct Row {
    /// In the settings, as in `changes.luau`.
    pub(super) path: &'static str,
    pub(super) label: &'static str,
    /// What it does, which the settings show under its label.
    pub(super) about: &'static str,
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
    /// What it sets: its setting, or each setting its presets set.
    pub(super) fn paths(&self) -> Vec<&'static str> {
        match self.control {
            Control::Presets(_) => presets::paths(),
            _ => vec![self.path],
        }
    }

    /// Whether the panel set anything it sets, which its dot drops.
    pub(super) fn set_here(&self, changes: &Changes) -> bool {
        if matches!(self.control, Control::Rule) {
            return false;
        }
        self.paths().iter().any(|p| changes.sets(p))
    }
}

pub(super) struct Group {
    pub(super) title: &'static str,
    pub(super) rows: &'static [Row],
}

pub(super) struct Tab {
    pub(super) name: &'static str,
    pub(super) groups: &'static [Group],
}

/// A page with a single tab shows no tabs.
pub(super) struct Page {
    pub(super) name: &'static str,
    pub(super) tabs: &'static [Tab],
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
    })
}

/// A line that starts a part of a group, `label` before it. `path` only
/// tells it apart from the other rows.
pub(super) const fn rule(path: &'static str, label: &'static str) -> Row {
    Row {
        path,
        label,
        about: "",
        control: Control::Rule,
        get: |_| Value::Text(String::new()),
        set: |_, _| {},
    }
}

/// What the presets' row is while the animation settings are none of them.
pub(super) const CUSTOM: &str = "Custom";

pub(super) fn largest(radii: [f32; 4]) -> f32 {
    radii.iter().fold(0.0f32, |m, &r| m.max(r))
}

/// The About page, the last, which the sidebar shows at its foot.
pub(super) const ABOUT: usize = PAGES.len() - 1;

pub(super) const PAGES: &[Page] = &[appearance::PAGE, bar::PAGE, about::PAGE];

/// The Bar page as it shows, with its parts as one strip.
pub(super) const BAR: &Page = &bar::SHOWN;

/// Every row, on every page, and of every widget.
pub(super) fn rows() -> impl Iterator<Item = &'static Row> {
    (PAGES.iter())
        .flat_map(|p| p.tabs)
        .flat_map(|t| t.groups)
        .flat_map(|g| g.rows)
        .chain(super::widgets::all_rows())
}

/// The row of setting `path`, on any page.
pub(super) fn row_of(path: &str) -> Option<&'static Row> {
    rows().find(|r| r.path == path)
}
