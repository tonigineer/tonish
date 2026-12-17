//! The NZXT widget's part of the System area: what it shows on the bar,
//! how the Kraken's screen is turned, whether tonish runs the presets and
//! each NZXT mode's preset, and how often the cooler is read. The screen's
//! pictures have no row of their own: they are added and taken off among
//! the cells of each preset's Screen group. A preset's rows come once for
//! each mode, of which the window shows the mode's that its switch picks:
//! [`crate::settings::nzxt`] has their blocks. Which mode each power mode
//! runs is the power mode's part's.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::super::nzxt::{Block, Channel};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{
    NzxtEffect, NzxtMode, NzxtShows, NzxtSource, NzxtSpeed, NzxtTurn, parse_color,
};

/// The NZXT modes, by the words the chips show and the names the settings
/// write, which the game mode's part and the power mode's choose from.
pub(in crate::settings) const NZXT_MODES: &[(&str, &str)] =
    &[("Quiet", "quiet"), ("Normal", "normal"), ("Full", "full")];

/// Whether an NZXT mode would do nothing: with `nzxt.control` off, or no
/// Kraken found. The rows that pick one are left out then.
pub(in crate::settings) fn no_modes(config: &crate::config::Config) -> bool {
    !config.nzxt.control || !crate::widgets::nzxt::kraken()
}

const SOURCES: &[(&str, &str)] = &[("Liquid", "liquid"), ("CPU", "cpu")];
const TURNS: &[(&str, &str)] = &[
    ("None", "none"),
    ("Right", "right"),
    ("Over", "over"),
    ("Left", "left"),
];
const SPEEDS: &[(&str, &str)] = &[
    ("Slowest", "slowest"),
    ("Slower", "slower"),
    ("Normal", "normal"),
    ("Faster", "faster"),
    ("Fastest", "fastest"),
];

/// Whether row `path` sets the lighting, with no RGB Controller found to
/// show it. The window leaves it out, as [`super::gamemode::lacking`] does
/// its rows, and its group with it.
pub(in crate::settings) fn lacking(path: &str) -> bool {
    path.starts_with("nzxt.") && path.contains(".lighting.") && crate::widgets::nzxt::rgb_missing()
}

fn source(v: &Value) -> NzxtSource {
    match v.text() {
        "cpu" => NzxtSource::Cpu,
        _ => NzxtSource::Liquid,
    }
}

fn source_value(s: NzxtSource) -> Value {
    Value::Text(
        match s {
            NzxtSource::Liquid => "liquid",
            NzxtSource::Cpu => "cpu",
        }
        .into(),
    )
}

fn shows(v: &Value) -> NzxtShows {
    match v.text() {
        "black" => NzxtShows::Black,
        "picture" => NzxtShows::Picture,
        _ => NzxtShows::Liquid,
    }
}

fn shows_value(s: NzxtShows) -> Value {
    Value::Text(
        match s {
            NzxtShows::Liquid => "liquid",
            NzxtShows::Black => "black",
            NzxtShows::Picture => "picture",
        }
        .into(),
    )
}

/// The effect `v` names, or `was` where it names none.
fn effect(v: &Value, was: NzxtEffect) -> NzxtEffect {
    (NzxtEffect::ALL.into_iter())
        .find(|e| e.value() == v.text())
        .unwrap_or(was)
}

fn turn(v: &Value, was: NzxtTurn) -> NzxtTurn {
    (NzxtTurn::ALL.into_iter())
        .find(|t| t.value() == v.text())
        .unwrap_or(was)
}

fn speed(v: &Value, was: NzxtSpeed) -> NzxtSpeed {
    (NzxtSpeed::ALL.into_iter())
        .find(|s| s.value() == v.text())
        .unwrap_or(was)
}

/// The colours `v` lists, or `was` where it lists none that reads.
fn colors(v: &Value, was: &[renderer::Rgba]) -> Vec<renderer::Rgba> {
    let read: Vec<_> = v.list().iter().filter_map(|t| parse_color(t)).collect();
    if read.is_empty() { was.to_vec() } else { read }
}

fn points(v: &Value, was: &[(f32, f32)]) -> Vec<(f32, f32)> {
    match v {
        Value::Points(p) if p.len() >= 2 => p.clone(),
        _ => was.to_vec(),
    }
}

fn colors_value(colors: &[renderer::Rgba]) -> Value {
    Value::List(
        colors
            .iter()
            .map(|&c| crate::config::color_text(c))
            .collect(),
    )
}

/// What a channel of mode `$m`'s preset follows, as a row: `$c` is the
/// channel, as a field of the preset and in the path.
macro_rules! follows {
    ($label:literal, $m:ident, $c:ident) => {
        Row {
            path: concat!("nzxt.", stringify!($m), ".", stringify!($c), ".source"),
            about: "",
            when: None,
            set: |c, v| c.nzxt.$m.$c.source = source(v),
            label: $label,
            control: Control::Choice(SOURCES),
            get: |c| source_value(c.nzxt.$m.$c.source),
        }
    };
}

/// A channel's curve on source `$s` of mode `$m`'s preset, as a row, which
/// shows while the channel follows the source.
macro_rules! curve {
    ($m:ident, $c:ident, $s:ident, $source:expr, $mode:expr, $channel:expr, $about:expr) => {
        Row {
            path: concat!(
                "nzxt.",
                stringify!($m),
                ".",
                stringify!($c),
                ".",
                stringify!($s)
            ),
            about: $about,
            when: Some(|c| c.nzxt.$m.$c.source == $source),
            set: |c, v| c.nzxt.$m.$c.$s = points(v, &c.nzxt.$m.$c.$s),
            label: "",
            control: Control::Nzxt(Block::Curve($mode, $channel, $source)),
            get: |c| Value::Points(c.nzxt.$m.$c.$s.clone()),
        }
    };
}

/// What the pump's curves say, which the fan's, under them, need not say
/// again.
const DRAG: &str =
    "Drag a point to move it, press the line to add one, and right-click a point to take it away.";

/// The cooling's rows of each mode's preset, the pump's and then the
/// fan's.
macro_rules! cooling {
    ($($m:ident: $mode:expr),*) => {
        &[$(
            follows!("Pump Follows", $m, pump),
            curve!($m, pump, liquid, NzxtSource::Liquid, $mode, Channel::Pump, DRAG),
            curve!($m, pump, cpu, NzxtSource::Cpu, $mode, Channel::Pump, DRAG),
            follows!("Fan Follows", $m, fan),
            curve!($m, fan, liquid, NzxtSource::Liquid, $mode, Channel::Fan, ""),
            curve!($m, fan, cpu, NzxtSource::Cpu, $mode, Channel::Fan, ""),
        )*]
    };
}

/// The screen's rows of each mode's preset: the brightness only for a
/// screen that isn't black, whose backlight is off whatever it says.
macro_rules! screen {
    ($($m:ident: $mode:expr),*) => {
        &[$(
            Row {
                path: concat!("nzxt.", stringify!($m), ".screen.show"),
                about: "The liquid's temperature, as the Kraken draws it, black, or one of your pictures. + adds pictures, and a picture's × takes it off the list.",
                when: None,
                set: |c, v| c.nzxt.$m.screen.show = shows(v),
                label: "",
                control: Control::Nzxt(Block::Shows($mode)),
                get: |c| shows_value(c.nzxt.$m.screen.show),
            },
            Row {
                path: concat!("nzxt.", stringify!($m), ".screen.brightness"),
                about: "",
                when: Some(|c| c.nzxt.$m.screen.show != NzxtShows::Black),
                set: |c, v| c.nzxt.$m.screen.brightness = v.number(),
                label: "Brightness",
                control: slider(0.0, 100.0, 5.0, "%"),
                get: |c| Value::Number(c.nzxt.$m.screen.brightness),
            },
        )*]
    };
}

/// The lighting's rows of each mode's preset: the colours only for an
/// effect that takes some, as a colour it ignores would only mislead, and
/// the speed for any but Off.
macro_rules! lighting {
    ($($m:ident: $mode:expr),*) => {
        &[$(
            Row {
                path: concat!("nzxt.", stringify!($m), ".lighting.effect"),
                about: "",
                when: None,
                set: |c, v| {
                    let l = &mut c.nzxt.$m.lighting;
                    l.effect = effect(v, l.effect);
                },
                label: "Effect",
                control: Control::Nzxt(Block::Effect($mode)),
                get: |c| Value::Text(c.nzxt.$m.lighting.effect.value().into()),
            },
            Row {
                path: concat!("nzxt.", stringify!($m), ".lighting.colors"),
                about: "A right click on a colour takes it away.",
                when: Some(|c| c.nzxt.$m.lighting.effect.colors() > 0),
                set: |c, v| {
                    let l = &mut c.nzxt.$m.lighting;
                    l.colors = colors(v, &l.colors);
                },
                label: "Colours",
                control: Control::Nzxt(Block::Colours($mode)),
                get: |c| colors_value(&c.nzxt.$m.lighting.colors),
            },
            Row {
                path: concat!("nzxt.", stringify!($m), ".lighting.speed"),
                about: "",
                when: Some(|c| c.nzxt.$m.lighting.effect != NzxtEffect::Off),
                set: |c, v| {
                    let l = &mut c.nzxt.$m.lighting;
                    l.speed = speed(v, l.speed);
                },
                label: "Speed",
                control: Control::Choice(SPEEDS),
                get: |c| Value::Text(c.nzxt.$m.lighting.speed.value().into()),
            },
        )*]
    };
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("nzxt.~place", "nzxt"),
            Row {
                path: "nzxt.capsule",
                about: "",
                when: None,
                set: |c, v| c.nzxt.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.nzxt.capsule),
            },
        ],
    },
    look_group!(nzxt),
    Group {
        title: "Kraken",
        rows: &[Row {
            path: "nzxt.orientation",
            about: "As the Kraken is mounted, the same in every mode.",
            when: None,
            set: |c, v| c.nzxt.orientation = turn(v, c.nzxt.orientation),
            label: "Screen Turned",
            control: Control::Choice(TURNS),
            get: |c| Value::Text(c.nzxt.orientation.value().into()),
        }],
    },
    Group {
        title: "Presets",
        rows: &[
            Row {
                path: "nzxt.control",
                about: "Off leaves the devices to another program, such as CoolerControl: tonish only reads them.",
                when: None,
                set: |c, v| c.nzxt.control = *v == Value::Bool(true),
                label: "Run the Presets",
                control: Control::Toggle,
                get: |c| Value::Bool(c.nzxt.control),
            },
            Row {
                path: "nzxt.~preset",
                about: "Each power mode names the one the devices run, under Power, Power Mode: a change to the running one shows at once.",
                when: None,
                set: |_, _| {},
                label: "",
                control: Control::Nzxt(Block::Modes),
                get: |_| Value::Text(String::new()),
            },
        ],
    },
    Group {
        title: "Cooling",
        rows: cooling!(
            quiet: NzxtMode::Quiet,
            normal: NzxtMode::Normal,
            full: NzxtMode::Full
        ),
    },
    Group {
        title: "Screen",
        rows: screen!(
            quiet: NzxtMode::Quiet,
            normal: NzxtMode::Normal,
            full: NzxtMode::Full
        ),
    },
    Group {
        title: "Lighting",
        rows: lighting!(
            quiet: NzxtMode::Quiet,
            normal: NzxtMode::Normal,
            full: NzxtMode::Full
        ),
    },
    Group {
        title: group::READINGS,
        rows: &[Row {
            path: "nzxt.sample",
            about: "And how often a curve on the CPU sets the duty.",
            when: None,
            set: |c, v| c.nzxt.sample = v.number(),
            label: "Read Every",
            control: slider(0.5, 10.0, 0.5, "s"),
            get: |c| Value::Number(c.nzxt.sample),
        }],
    },
];
