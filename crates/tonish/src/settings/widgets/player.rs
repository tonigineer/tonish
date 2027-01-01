//! The player's part of the Media area: what it shows on the bar.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("player.~place", "player"),
            Row {
                path: "player.capsule",
                about: "",
                when: None,
                set: |c, v| c.player.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.player.capsule),
            },
        ],
    },
    look_group!(player),
];
