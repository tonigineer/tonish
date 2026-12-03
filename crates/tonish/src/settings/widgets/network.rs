//! The network's part of the Network area: what it shows on the bar.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("network.~place", "network"),
            Row {
                path: "network.capsule",
                about: "",
                when: None,
                set: |c, v| c.network.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.network.capsule),
            },
            Row {
                path: "network.label",
                about: "",
                when: None,
                set: |c, v| c.network.label = *v == Value::Bool(true),
                label: "Name",
                control: Control::Toggle,
                get: |c| Value::Bool(c.network.label),
            },
            Row {
                path: "network.signal",
                about: "",
                when: None,
                set: |c, v| c.network.signal = *v == Value::Bool(true),
                label: "Signal",
                control: Control::Toggle,
                get: |c| Value::Bool(c.network.signal),
            },
        ],
    },
    look_group!(network),
];
