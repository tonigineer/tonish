//! The layout's part of the Workspaces area: what it shows on the bar, and
//! its sizes and colours.

use super::super::areas::{Control, Group, Row, Slider, group, place, slider};
use crate::changes::Value;

/// The picture's colours offered here: the bar's icons', the text's at two
/// strengths, and two of the scheme's. The file takes any role or hex.
const COLORS: &[(&str, &str)] = &[
    ("Icons", "icons"),
    ("Text", "text"),
    ("Dimmed", "dimmed"),
    ("Accent", "accent"),
    ("Second", "second"),
];

/// The name's, as the picture's, but faint for the bar's icons'.
const LABEL_COLORS: &[(&str, &str)] = &[
    ("Faint", "faint"),
    ("Text", "text"),
    ("Dimmed", "dimmed"),
    ("Accent", "accent"),
    ("Second", "second"),
];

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
    Group {
        title: "Size and Colour",
        rows: &[
            Row {
                path: "layout.icon_size",
                about: "",
                when: None,
                set: |c, v| c.layout.icon_size = v.number(),
                label: "Picture Size",
                control: Control::Slider(Slider {
                    min: 0.0,
                    max: 24.0,
                    step: 0.5,
                    unit: "px",
                    zero: Some("Icons"),
                    fills: false,
                    corners: None,
                }),
                get: |c| Value::Number(c.layout.icon_size),
            },
            Row {
                path: "layout.text_size",
                about: "",
                when: None,
                set: |c, v| c.layout.text_size = v.number(),
                label: "Name Size",
                control: slider(0.6, 1.5, 0.05, "×"),
                get: |c| Value::Number(c.layout.text_size),
            },
            Row {
                path: "layout.color",
                about: "",
                when: None,
                set: |c, v| c.layout.color = v.text().into(),
                label: "Picture Colour",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.layout.color.clone()),
            },
            Row {
                path: "layout.label_color",
                about: "",
                when: None,
                set: |c, v| c.layout.label_color = v.text().into(),
                label: "Name Colour",
                control: Control::Choice(LABEL_COLORS),
                get: |c| Value::Text(c.layout.label_color.clone()),
            },
        ],
    },
];
