//! Bluetooth's part of the Network area: what it shows on the bar.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("bluetooth.~place", "bluetooth"),
            Row {
                path: "bluetooth.capsule",
                about: "",
                when: None,
                set: |c, v| c.bluetooth.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.bluetooth.capsule),
            },
            Row {
                path: "bluetooth.label",
                about: "",
                when: None,
                set: |c, v| c.bluetooth.label = *v == Value::Bool(true),
                label: "Name",
                control: Control::Toggle,
                get: |c| Value::Bool(c.bluetooth.label),
            },
        ],
    },
    look_group!(bluetooth),
];
