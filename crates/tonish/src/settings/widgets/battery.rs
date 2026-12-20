//! The battery's part of the Power area: what it shows on the bar, and
//! from what level it warns. The charge limit is the firmware's, which the
//! widget's panel shows but doesn't set.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("battery.~place", "battery"),
            Row {
                path: "battery.capsule",
                about: "",
                when: None,
                set: |c, v| c.battery.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.battery.capsule),
            },
            Row {
                path: "battery.time",
                about: "The time left, or to full while it charges, beside the ring, rather than the level.",
                when: None,
                set: |c, v| c.battery.time = *v == Value::Bool(true),
                label: "Time",
                control: Control::Toggle,
                get: |c| Value::Bool(c.battery.time),
            },
            Row {
                path: "battery.alert",
                about: "Below this level, on battery, the ring and the text show in the bad colour.",
                when: None,
                set: |c, v| c.battery.alert = v.number(),
                label: "Alert",
                control: slider(5.0, 50.0, 5.0, "%"),
                get: |c| Value::Number(c.battery.alert),
            },
        ],
    },
    look_group!(battery),
];
