//! The power mode's part of the Power area: what it shows on the bar. The
//! mode itself is power-profiles-daemon's, which the widget's panel
//! switches.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("powermode.~place", "powermode"),
            Row {
                path: "powermode.capsule",
                about: "",
                when: None,
                set: |c, v| c.powermode.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.powermode.capsule),
            },
        ],
    },
    look_group!(powermode),
];
