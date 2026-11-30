//! The notifications' part of the Apps area: the bell on the bar, then
//! how the notifications come out.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("notifications.~place", "notifications"),
            Row {
                path: "notifications.capsule",
                about: "",
                when: None,
                set: |c, v| c.notifications.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.capsule),
            },
        ],
    },
    look_group!(notifications),
    Group {
        title: "Notifications",
        rows: &[
            Row {
                path: "notifications.serve",
                about: "Off leaves them to another program, such as mako.",
                when: None,
                set: |c, v| c.notifications.serve = *v == Value::Bool(true),
                label: "Show Notifications",
                control: Control::Toggle,
                get: |c| Value::Bool(c.notifications.serve),
            },
            Row {
                path: "notifications.timeout",
                about: "Where the app leaves it to tonish. Critical ones stay.",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.timeout = v.number(),
                label: "Shows For",
                control: slider(1.0, 30.0, 0.5, "s"),
                get: |c| Value::Number(c.notifications.timeout),
            },
            Row {
                path: "notifications.shown",
                about: "",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.shown = v.number(),
                label: "At Once",
                control: slider(1.0, 5.0, 1.0, ""),
                get: |c| Value::Number(c.notifications.shown),
            },
            Row {
                path: "notifications.history",
                about: "",
                when: Some(|c| c.notifications.serve),
                set: |c, v| c.notifications.history = v.number(),
                label: "Kept",
                control: slider(0.0, 200.0, 5.0, ""),
                get: |c| Value::Number(c.notifications.history),
            },
        ],
    },
];
