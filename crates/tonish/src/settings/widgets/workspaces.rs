//! The workspaces' part of the Workspaces area: how a workspace is marked
//! on the bar, in a look for each kind of mark, the panel, and how the
//! special workspaces show.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

const MARKS: &[(&str, &str)] = &[("Dots", "dots"), ("Names", "names"), ("Apps", "apps")];
const DOTS: &[(&str, &str)] = &[
    ("Dots", "dots"),
    ("Pill", "pill"),
    ("Named", "named"),
    ("Dashes", "dashes"),
];
const NAMES: &[(&str, &str)] = &[
    ("Plain", "plain"),
    ("Tiles", "tiles"),
    ("Segments", "segments"),
    ("Pips", "pips"),
];
const APPS: &[(&str, &str)] = &[
    ("Icons", "icons"),
    ("Faces", "faces"),
    ("Map", "map"),
    ("Active", "active"),
];
const MONITORS: &[(&str, &str)] = &[("Own", "own"), ("All", "all"), ("Grouped", "grouped")];
const SPECIAL: &[(&str, &str)] = &[
    ("Chips", "chips"),
    ("Badge", "badge"),
    ("One", "one"),
    ("Stage", "stage"),
];
const TAG: &[(&str, &str)] = &[
    ("Icon", "icon"),
    ("Apps", "apps"),
    ("Initial", "initial"),
    ("Name", "name"),
];
const PANEL: &[(&str, &str)] = &[("Tiles", "tiles"), ("List", "list")];
const MOTION: &[(&str, &str)] = &[("Glide", "glide"), ("Stretch", "stretch"), ("None", "none")];

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("workspaces.~place", "workspaces"),
            Row {
                path: "workspaces.capsule",
                about: "",
                when: None,
                set: |c, v| c.workspaces.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.workspaces.capsule),
            },
            Row {
                path: "workspaces.monitors",
                about: "All shows the other monitors' faint. Grouped sorts them by monitor.",
                when: None,
                set: |c, v| c.workspaces.monitors = v.text().into(),
                label: "Monitors",
                control: Control::Choice(MONITORS),
                get: |c| Value::Text(c.workspaces.monitors.clone()),
            },
            Row {
                path: "workspaces.marks",
                about: "",
                when: None,
                set: |c, v| c.workspaces.marks = v.text().into(),
                label: "Marks",
                control: Control::Choice(MARKS),
                get: |c| Value::Text(c.workspaces.marks.clone()),
            },
            Row {
                path: "workspaces.dots",
                about: "",
                when: Some(|c| c.workspaces.marks == "dots"),
                set: |c, v| c.workspaces.dots = v.text().into(),
                label: "Dots",
                control: Control::Choice(DOTS),
                get: |c| Value::Text(c.workspaces.dots.clone()),
            },
            Row {
                path: "workspaces.names",
                about: "",
                when: Some(|c| c.workspaces.marks == "names"),
                set: |c, v| c.workspaces.names = v.text().into(),
                label: "Names",
                control: Control::Choice(NAMES),
                get: |c| Value::Text(c.workspaces.names.clone()),
            },
            Row {
                path: "workspaces.apps",
                about: "",
                when: Some(|c| c.workspaces.marks == "apps"),
                set: |c, v| c.workspaces.apps = v.text().into(),
                label: "Apps",
                control: Control::Choice(APPS),
                get: |c| Value::Text(c.workspaces.apps.clone()),
            },
            Row {
                path: "workspaces.motion",
                about: "",
                when: None,
                set: |c, v| c.workspaces.motion = v.text().into(),
                label: "Motion",
                control: Control::Choice(MOTION),
                get: |c| Value::Text(c.workspaces.motion.clone()),
            },
        ],
    },
    look_group!(workspaces, without hover),
    Group {
        title: group::PANEL,
        rows: &[Row {
            path: "workspaces.panel",
            about: "",
            when: None,
            set: |c, v| c.workspaces.panel = v.text().into(),
            label: "Panel",
            control: Control::Choice(PANEL),
            get: |c| Value::Text(c.workspaces.panel.clone()),
        }],
    },
    Group {
        title: "Special Workspaces",
        rows: &[
            Row {
                path: "workspaces.special",
                about: "",
                when: None,
                set: |c, v| c.workspaces.special = v.text().into(),
                label: "Special Workspaces",
                control: Control::Choice(SPECIAL),
                get: |c| Value::Text(c.workspaces.special.clone()),
            },
            Row {
                path: "workspaces.tag",
                about: "",
                when: None,
                set: |c, v| c.workspaces.tag = v.text().into(),
                label: "Mark",
                control: Control::Choice(TAG),
                get: |c| Value::Text(c.workspaces.tag.clone()),
            },
            Row {
                path: "workspaces.empty",
                about: "Special workspaces without a window, faint.",
                when: None,
                set: |c, v| c.workspaces.empty = *v == Value::Bool(true),
                label: "Empty Ones",
                control: Control::Toggle,
                get: |c| Value::Bool(c.workspaces.empty),
            },
        ],
    },
];
