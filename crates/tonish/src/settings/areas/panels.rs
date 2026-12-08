//! The Panels & Motion area: the panels that open from the bar, the
//! hovers under its widgets, and how both move.

use super::*;
use crate::icons::symbols::Symbol;

const HOVER_DETAILS: &[(&str, &str)] = &[("Simple", "simple"), ("Detailed", "detailed")];

const HOVER_STYLES: &[(&str, &str)] = &[
    ("Drop", "drop"),
    ("Underlined", "underlined"),
    ("Outlined", "outlined"),
];

pub(in crate::settings) const AREA: Area = Area {
    name: "Panels & Motion",
    symbol: Symbol::Layers,
    parts: &[
        Part {
            name: "Panels",
            widget: None,
            groups: &[Group {
                title: "Panels",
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
                    Row {
                        path: "panel.close_after",
                        about: "Once the pointer has left it. 0 keeps it until a click elsewhere.",
                        when: None,
                        set: |c, v| c.panel.close_after = v.number(),
                        label: "Closes After",
                        control: slider(0.0, 5.0, 0.1, "s"),
                        get: |c| Value::Number(c.panel.close_after),
                    },
                ],
            }],
        },
        Part {
            name: "Hovers",
            widget: None,
            groups: &[Group {
                title: "Hovers",
                rows: &[
                    Row {
                        path: "hover.delay",
                        about: "",
                        when: None,
                        set: |c, v| c.hover.delay = v.number(),
                        label: "Shows After",
                        control: slider(0.0, 3.0, 0.05, "s"),
                        get: |c| Value::Number(c.hover.delay),
                    },
                    Row {
                        path: "hover.detail",
                        about: "Detailed adds the last minute's low, mean and high, and a few facts.",
                        when: None,
                        set: |c, v| {
                            c.hover.detail = match v.text() {
                                "simple" => config::HoverDetail::Simple,
                                _ => config::HoverDetail::Detailed,
                            }
                        },
                        label: "Detail",
                        control: Control::Choice(HOVER_DETAILS),
                        get: |c| {
                            Value::Text(
                                match c.hover.detail {
                                    config::HoverDetail::Simple => "simple",
                                    config::HoverDetail::Detailed => "detailed",
                                }
                                .into(),
                            )
                        },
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
            }],
        },
        Part {
            name: "Motion",
            widget: None,
            groups: &[
                Group {
                    title: "Springs",
                    rows: &[
                        Row {
                            path: "animation",
                            about: "Sets every spring at once.",
                            when: None,
                            set: |c, v| {
                                if let Some(p) = presets::named(v.text()) {
                                    presets::apply(&mut c.animation, p);
                                }
                            },
                            label: "Preset",
                            control: Control::Presets(presets::PRESETS),
                            get: |c| {
                                let p = presets::which(&c.animation);
                                Value::Text(p.map_or(CUSTOM, |p| p.name).into())
                            },
                        },
                        Row {
                            path: "animation.wobble.amount",
                            about: "How much a panel squashes and stretches as it moves.",
                            when: None,
                            set: |c, v| c.animation.wobble.amount = v.number(),
                            label: "Wobble",
                            control: slider(0.0, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.wobble.amount),
                        },
                    ],
                },
                Group {
                    title: "Pulling off",
                    rows: &[
                        Row {
                            path: "animation.detaching.distance",
                            about: "How far a panel is pulled before it comes off the bar.",
                            when: None,
                            set: |c, v| c.animation.detaching.distance = v.number(),
                            label: "Distance",
                            control: slider(20.0, 300.0, 10.0, "px"),
                            get: |c| Value::Number(c.animation.detaching.distance),
                        },
                        Row {
                            path: "animation.detaching.pull",
                            about: "How much the bar holds it back until then.",
                            when: None,
                            set: |c, v| c.animation.detaching.pull = v.number(),
                            label: "Hold",
                            control: slider(0.0, 0.9, 0.05, ""),
                            get: |c| Value::Number(c.animation.detaching.pull),
                        },
                        Row {
                            path: "animation.ripples.height",
                            about: "The waves along the bar's edge as it comes off.",
                            when: None,
                            set: |c, v| c.animation.ripples.height = v.number(),
                            label: "Ripples",
                            control: slider(0.0, 20.0, 1.0, "px"),
                            get: |c| Value::Number(c.animation.ripples.height),
                        },
                    ],
                },
                Group {
                    title: "Frames",
                    rows: &[Row {
                        path: "animation.max_fps",
                        about: "Fewer spares the GPU on a fast monitor.",
                        when: None,
                        set: |c, v| c.animation.max_fps = v.number(),
                        label: "Frames a Second",
                        control: Control::Slider(Slider {
                            min: 0.0,
                            max: 240.0,
                            step: 10.0,
                            unit: "fps",
                            zero: Some("All"),
                            fills: false,
                            corners: None,
                            clock: false,
                        }),
                        get: |c| Value::Number(c.animation.max_fps),
                    }],
                },
            ],
        },
    ],
};
