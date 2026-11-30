//! The sound's part of the Sound area: what it shows on the bar and on its
//! panel, the indicator that comes out as the volume changes, and what the
//! wheel does.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{self, SoundLine};

const LINES: &[(&str, &str)] = &[("Glow", "glow"), ("Segments", "segments"), ("Sink", "sink")];

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("sound.~place", "sound"),
            Row {
                path: "sound.capsule",
                about: "",
                when: None,
                set: |c, v| c.sound.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.sound.capsule),
            },
            Row {
                path: "sound.percent",
                about: "",
                when: None,
                set: |c, v| c.sound.percent = *v == Value::Bool(true),
                label: "Figure",
                control: Control::Toggle,
                get: |c| Value::Bool(c.sound.percent),
            },
        ],
    },
    look_group!(sound),
    Group {
        title: group::PANEL,
        rows: &[
            Row {
                path: "sound.apps",
                about: "",
                when: None,
                set: |c, v| c.sound.apps = *v == Value::Bool(true),
                label: "Apps",
                control: Control::Toggle,
                get: |c| Value::Bool(c.sound.apps),
            },
            Row {
                path: "sound.input",
                about: "",
                when: None,
                set: |c, v| c.sound.input = *v == Value::Bool(true),
                label: "Input",
                control: Control::Toggle,
                get: |c| Value::Bool(c.sound.input),
            },
        ],
    },
    Group {
        title: "Indicator",
        rows: &[
            Row {
                path: "sound.indicator",
                about: "Shows the levels at the right edge when the volume changes.",
                when: None,
                set: |c, v| c.sound.indicator = *v == Value::Bool(true),
                label: "Indicator",
                control: Control::Toggle,
                get: |c| Value::Bool(c.sound.indicator),
            },
            Row {
                path: "sound.edge",
                about: "Resting the pointer on the right edge brings it out.",
                when: Some(|c| c.sound.indicator),
                set: |c, v| c.sound.edge = *v == Value::Bool(true),
                label: "Right Edge",
                control: Control::Toggle,
                get: |c| Value::Bool(c.sound.edge),
            },
            Row {
                path: "sound.indicator_padding",
                about: "",
                when: Some(|c| c.sound.indicator),
                set: |c, v| c.sound.indicator_padding = v.number(),
                label: "Padding",
                control: slider(0.0, 24.0, 1.0, "px"),
                get: |c| Value::Number(c.sound.indicator_padding),
            },
            Row {
                path: "sound.line",
                about: "Over a fullscreen window, it is a line along the bottom instead.",
                when: Some(|c| c.sound.indicator),
                set: |c, v| {
                    c.sound.line = match v.text() {
                        "segments" => SoundLine::Segments,
                        "sink" => SoundLine::Sink,
                        _ => SoundLine::Glow,
                    }
                },
                label: "Line",
                control: Control::Choice(LINES),
                get: |c| {
                    Value::Text(
                        match c.sound.line {
                            SoundLine::Glow => "glow",
                            SoundLine::Segments => "segments",
                            SoundLine::Sink => "sink",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "sound.level_stiffness",
                about: "",
                when: Some(|c| c.sound.indicator),
                set: |c, v| c.sound.level_stiffness = v.number(),
                label: "Level Speed",
                control: slider(100.0, 800.0, 10.0, ""),
                get: |c| Value::Number(c.sound.level_stiffness),
            },
            Row {
                path: "sound.amplified_color",
                about: "",
                when: Some(|c| c.sound.indicator),
                set: |c, v| {
                    c.sound.amplified_color =
                        config::parse_paint(v.text()).unwrap_or(c.sound.amplified_color)
                },
                label: "Past 100 %",
                control: Control::Paint("alert"),
                get: |c| Value::Text(config::paint_text(c.sound.amplified_color)),
            },
        ],
    },
    Group {
        title: group::WHEEL_AND_CLICKS,
        rows: &[
            Row {
                path: "sound.step",
                about: "",
                when: None,
                set: |c, v| c.sound.step = v.number(),
                label: "Wheel Step",
                control: slider(1.0, 25.0, 1.0, "%"),
                get: |c| Value::Number(c.sound.step),
            },
            Row {
                path: "sound.most",
                about: "Past 100 %, the sound server amplifies, and may distort.",
                when: None,
                set: |c, v| c.sound.most = v.number(),
                label: "Loudest",
                control: slider(100.0, 150.0, 5.0, "%"),
                get: |c| Value::Number(c.sound.most),
            },
        ],
    },
];
