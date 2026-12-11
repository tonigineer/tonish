//! The video's part of the Sound area: what it shows on the bar. What it
//! plays comes from `tonish msg video play`.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("video.~place", "video"),
            Row {
                path: "video.capsule",
                about: "",
                when: None,
                set: |c, v| c.video.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.video.capsule),
            },
        ],
    },
    look_group!(video),
];
