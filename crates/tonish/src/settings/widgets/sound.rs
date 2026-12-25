//! The sound's part of the Media area: what it shows on the bar and on its
//! panel, and what the wheel does. The indicator's rows are an area's own,
//! in `areas/indicator.rs`, since the indicator is no widget's.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;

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
