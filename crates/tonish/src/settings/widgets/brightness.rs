//! The brightness's part of the Media area: what it shows on the bar, and
//! its step.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("brightness.~place", "brightness"),
            Row {
                path: "brightness.capsule",
                about: "",
                when: None,
                set: |c, v| c.brightness.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.brightness.capsule),
            },
            Row {
                path: "brightness.percent",
                about: "",
                when: None,
                set: |c, v| c.brightness.percent = *v == Value::Bool(true),
                label: "Figure",
                control: Control::Toggle,
                get: |c| Value::Bool(c.brightness.percent),
            },
        ],
    },
    look_group!(brightness),
    Group {
        title: group::WHEEL_AND_CLICKS,
        rows: &[Row {
            path: "brightness.step",
            about: "For the wheel, and for tonish msg brightness up and down.",
            when: None,
            set: |c, v| c.brightness.step = v.number(),
            label: "Wheel Step",
            control: slider(1.0, 25.0, 1.0, "%"),
            get: |c| Value::Number(c.brightness.step),
        }],
    },
];
