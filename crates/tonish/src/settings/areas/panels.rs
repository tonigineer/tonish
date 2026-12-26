//! The Panels & Hovers area: the panels that open from the bar, and the
//! hovers under its widgets.

use super::*;
use crate::config::{Along, Opens};
use crate::icons::symbols::Symbol;

const OPENS: &[(&str, &str)] = &[
    ("Auto", "auto"),
    ("Widget", "widget"),
    ("Top", "top"),
    ("Right", "right"),
    ("Bottom", "bottom"),
    ("Left", "left"),
];
const ALONG: &[(&str, &str)] = &[("Start", "start"), ("Middle", "middle"), ("End", "end")];

const HOVER_STYLES: &[(&str, &str)] = &[
    ("Drop", "drop"),
    ("Underlined", "underlined"),
    ("Outlined", "outlined"),
];

pub(in crate::settings) const AREA: Area = Area {
    name: "Panels & Hovers",
    section: Section::Shell,
    symbol: Symbol::Layers,
    parts: &[
        Part {
            name: "Panels",
            widget: None,
            groups: &[
                Group {
                    title: "Shape",
                    rows: &[
                        Row {
                            path: "panel.radius",
                            about: "",
                            when: None,
                            set: |c, v| c.panel.radius = [v.number(); 4],
                            label: "Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(largest(c.panel.radius)),
                        },
                        Row {
                            path: "panel.inverse_radius",
                            about: "The concave curve where a panel flows out of the bar.",
                            when: None,
                            set: |c, v| c.panel.inverse_radius = v.number(),
                            label: "Inverse Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.panel.inverse_radius),
                        },
                    ],
                },
                Group {
                    title: "Opening",
                    rows: &[
                        Row {
                            path: "panel.close_after",
                            about: "Once the pointer has left it. 0 keeps it until a click elsewhere.",
                            when: None,
                            set: |c, v| c.panel.close_after = v.number(),
                            label: "Closes After",
                            control: slider(0.0, 5.0, 0.1, "s"),
                            get: |c| Value::Number(c.panel.close_after),
                        },
                        Row {
                            path: "panel.opens",
                            about: "Auto: at the widget, or for a bar down a side, in the top corner away from it.",
                            when: None,
                            set: |c, v| {
                                c.panel.opens = match v.text() {
                                    "widget" => Opens::Widget,
                                    "top" => Opens::Top,
                                    "right" => Opens::Right,
                                    "bottom" => Opens::Bottom,
                                    "left" => Opens::Left,
                                    _ => Opens::Auto,
                                }
                            },
                            label: "Opens At",
                            control: Control::Choice(OPENS),
                            get: |c| {
                                Value::Text(
                                    match c.panel.opens {
                                        Opens::Auto => "auto",
                                        Opens::Widget => "widget",
                                        Opens::Top => "top",
                                        Opens::Right => "right",
                                        Opens::Bottom => "bottom",
                                        Opens::Left => "left",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "panel.unheld",
                            about: "For a widget the bar doesn't hold. Auto: as Opens At. Widget: from the bar's middle.",
                            when: None,
                            set: |c, v| {
                                c.panel.unheld = match v.text() {
                                    "widget" => Opens::Widget,
                                    "top" => Opens::Top,
                                    "right" => Opens::Right,
                                    "bottom" => Opens::Bottom,
                                    "left" => Opens::Left,
                                    _ => Opens::Auto,
                                }
                            },
                            label: "Without A Widget",
                            control: Control::Choice(OPENS),
                            get: |c| {
                                Value::Text(
                                    match c.panel.unheld {
                                        Opens::Auto => "auto",
                                        Opens::Widget => "widget",
                                        Opens::Top => "top",
                                        Opens::Right => "right",
                                        Opens::Bottom => "bottom",
                                        Opens::Left => "left",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "panel.along",
                            about: "",
                            when: Some(|c| {
                                let edge = |o| !matches!(o, Opens::Auto | Opens::Widget);
                                edge(c.panel.opens) || edge(c.panel.unheld)
                            }),
                            set: |c, v| {
                                c.panel.along = match v.text() {
                                    "start" => Along::Start,
                                    "middle" => Along::Middle,
                                    _ => Along::End,
                                }
                            },
                            label: "Along",
                            control: Control::Choice(ALONG),
                            get: |c| {
                                Value::Text(
                                    match c.panel.along {
                                        Along::Start => "start",
                                        Along::Middle => "middle",
                                        Along::End => "end",
                                    }
                                    .into(),
                                )
                            },
                        },
                    ],
                },
            ],
        },
        Part {
            name: "Hovers",
            widget: None,
            groups: &[
                Group {
                    title: "Look",
                    rows: &[
                        Row {
                            path: "hover.form",
                            about: "Line: the figures on one line. Card: a heading and rows. Pictures: meters, the minute, the month.",
                            when: None,
                            set: |c, v| {
                                let all = config::HoverForm::ALL;
                                let form = all.into_iter().find(|f| f.value() == v.text());
                                c.hover.form = form.unwrap_or(c.hover.form);
                            },
                            label: "Form",
                            control: Control::Choice(HOVER_FORMS.split_at(1).1),
                            get: |c| Value::Text(c.hover.form.value().into()),
                        },
                        Row {
                            path: "hover.colors",
                            about: "Each figure in a colour of the scheme, or all in the text's.",
                            when: None,
                            set: |c, v| c.hover.colors = *v == Value::Bool(true),
                            label: "Colours",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.hover.colors),
                        },
                        Row {
                            path: "hover.size",
                            about: "",
                            when: None,
                            set: |c, v| c.hover.size = v.number(),
                            label: "Scale",
                            control: slider(0.6, 1.5, 0.05, "×"),
                            get: |c| Value::Number(c.hover.size),
                        },
                        Row {
                            path: "hover.style",
                            about: "",
                            when: None,
                            set: |c, v| {
                                c.hover.style = match v.text() {
                                    "underlined" => config::HoverStyle::Underlined,
                                    "outlined" => config::HoverStyle::Outlined,
                                    _ => config::HoverStyle::Drop,
                                }
                            },
                            label: "Style",
                            control: Control::Choice(HOVER_STYLES),
                            get: |c| {
                                Value::Text(
                                    match c.hover.style {
                                        config::HoverStyle::Drop => "drop",
                                        config::HoverStyle::Underlined => "underlined",
                                        config::HoverStyle::Outlined => "outlined",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "hover.radius",
                            about: "",
                            when: None,
                            set: |c, v| c.hover.radius = v.number(),
                            label: "Radius",
                            control: slider(0.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.hover.radius),
                        },
                        Row {
                            path: "hover.inverse_radius",
                            about: "",
                            when: None,
                            set: |c, v| c.hover.inverse_radius = v.number(),
                            label: "Inverse Radius",
                            control: slider(0.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.hover.inverse_radius),
                        },
                        Row {
                            path: "hover.border",
                            about: "",
                            when: Some(|c| c.hover.style == config::HoverStyle::Outlined),
                            set: |c, v| c.hover.border = v.number(),
                            label: "Border",
                            control: slider(0.0, 3.0, 0.5, "px"),
                            get: |c| Value::Number(c.hover.border),
                        },
                        Row {
                            path: "hover.shadow",
                            about: "A share of the shadow's strength. 0 casts none under the hovers.",
                            when: None,
                            set: |c, v| c.hover.shadow = v.number(),
                            label: "Shadow",
                            control: slider(0.0, 1.0, 0.05, ""),
                            get: |c| Value::Number(c.hover.shadow),
                        },
                    ],
                },
                Group {
                    title: "Behaviour",
                    rows: &[Row {
                        path: "hover.delay",
                        about: "",
                        when: None,
                        set: |c, v| c.hover.delay = v.number(),
                        label: "Shows After",
                        control: slider(0.0, 3.0, 0.05, "s"),
                        get: |c| Value::Number(c.hover.delay),
                    }],
                },
            ],
        },
    ],
};
