//! The layout's settings, which a click on it on the Bar page shows.

use super::super::pages::{Control, Row, Slider, rule, slider};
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

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("layout.~bar", "Bar"),
    Row {
        path: "layout.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.layout.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.layout.capsule),
    },
    Row {
        path: "layout.label",
        about: "The layout's name, such as master or scrolling, after its picture on a bar along the top or the bottom.",
        set: |c, v| c.layout.label = *v == Value::Bool(true),
        label: "Name",
        control: Control::Toggle,
        get: |c| Value::Bool(c.layout.label),
    },
    Row {
        path: "layout.announce",
        about: "A change of the layout in view, or a switch to a workspace that tiles another way, brings the hover out of the bar for a moment, from the old layout to the new.",
        set: |c, v| c.layout.announce = *v == Value::Bool(true),
        label: "Show Changes",
        control: Control::Toggle,
        get: |c| Value::Bool(c.layout.announce),
    },
    Row {
        path: "layout.columns",
        about: "On a scrolling workspace with columns out of view, a low tab hangs from the bar under the picture, with a dash for each column, those in view in the accent, so that it shows whether the view is at the start of the row, in the middle or at the end.",
        set: |c, v| c.layout.columns = *v == Value::Bool(true),
        label: "Show Columns",
        control: Control::Toggle,
        get: |c| Value::Bool(c.layout.columns),
    },
    rule("layout.~look", "Size and Colour"),
    Row {
        path: "layout.icon_size",
        about: "The box the picture fits, in pixels. Icons makes it as large as the other icons on the bar, which the Icons settings size. On a bar too thin for it, the widget shrinks to fit.",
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
        about: "The name's size, as a share of the bar's text.",
        set: |c, v| c.layout.text_size = v.number(),
        label: "Name Size",
        control: slider(0.6, 1.5, 0.05, "×"),
        get: |c| Value::Number(c.layout.text_size),
    },
    Row {
        path: "layout.color",
        about: "The picture's colour: the one the Icons settings give the other icons on the bar, the text's, the text's but fainter, or one from the colour scheme.",
        set: |c, v| c.layout.color = v.text().into(),
        label: "Picture Colour",
        control: Control::Choice(COLORS),
        get: |c| Value::Text(c.layout.color.clone()),
    },
    Row {
        path: "layout.label_color",
        about: "The name's colour: the text's at its faintest, the text's, the text's but fainter, or one from the colour scheme.",
        set: |c, v| c.layout.label_color = v.text().into(),
        label: "Name Colour",
        control: Control::Choice(LABEL_COLORS),
        get: |c| Value::Text(c.layout.label_color.clone()),
    },
];
