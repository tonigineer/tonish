//! The layout's part of the Workspaces area: what it shows on the bar.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("layout.~place", "layout"),
            Row {
                path: "layout.capsule",
                about: "",
                when: None,
                set: |c, v| c.layout.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.layout.capsule),
            },
            Row {
                path: "layout.label",
                about: "",
                when: None,
                set: |c, v| c.layout.label = *v == Value::Bool(true),
                label: "Name",
                control: Control::Toggle,
                get: |c| Value::Bool(c.layout.label),
            },
            Row {
                path: "layout.announce",
                about: "A change of layout brings its hover out for a moment.",
                when: None,
                set: |c, v| c.layout.announce = *v == Value::Bool(true),
                label: "Show Changes",
                control: Control::Toggle,
                get: |c| Value::Bool(c.layout.announce),
            },
            Row {
                path: "layout.columns",
                about: "A tab under the picture, with a dash for each column of a scrolling workspace.",
                when: None,
                set: |c, v| c.layout.columns = *v == Value::Bool(true),
                label: "Show Columns",
                control: Control::Toggle,
                get: |c| Value::Bool(c.layout.columns),
            },
        ],
    },
    look_group!(layout),
];
