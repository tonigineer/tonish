//! The Screens area: how large tonish draws on a monitor and how bright
//! the monitor is, and the frame and the corners round it.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::brightness;

/// What may show outside the monitor's round corners: the black of the
/// screen's edge, the bar's colour, which the frame has too, and a few more.
/// Slate and Lavender are Tonish's outline and accent on its dark side,
/// whichever side shows, since the corners meet the screen's black edge.
const CORNERS: &[(&str, &str)] = &[
    ("Black", "#000000"),
    ("Bar", "#111318"),
    ("Graphite", "#24262b"),
    ("Slate", "#66676e"),
    ("Lavender", "#9998b3"),
    ("White", "#ffffff"),
];

pub(in crate::settings) const AREA: Area = Area {
    name: "Screens",
    symbol: Symbol::Display,
    parts: &[
        Part {
            name: "Scale & Brightness",
            widget: Some("brightness"),
            groups: &[
                Group {
                    title: "Scale",
                    rows: &[Row {
                        path: "scale",
                        about: "On top of the monitor's own scale.",
                        when: None,
                        set: |c, v| c.scale = v.number(),
                        label: "Scale",
                        control: slider(0.5, 2.0, 0.05, "×"),
                        get: |c| Value::Number(c.scale),
                    }],
                },
                Group {
                    title: "Brightness on the bar",
                    rows: brightness::ON_THE_BAR,
                },
                brightness::LOOK,
                Group {
                    title: "Brightness: Wheel and clicks",
                    rows: brightness::WHEEL_AND_CLICKS,
                },
            ],
        },
        Part {
            name: "Frame & Corners",
            widget: None,
            groups: &[
                Group {
                    title: "Frame",
                    rows: &[
                        Row {
                            path: "frame.width",
                            about: "Windows keep inside it.",
                            when: None,
                            set: |c, v| c.frame.width = v.number(),
                            label: "Width",
                            control: slider(0.0, 48.0, 1.0, "px"),
                            get: |c| Value::Number(c.frame.width),
                        },
                        Row {
                            path: "frame.inverse_radius",
                            about: "",
                            when: None,
                            set: |c, v| c.frame.inverse_radius = v.number(),
                            label: "Inverse Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.frame.inverse_radius),
                        },
                    ],
                },
                Group {
                    title: "Screen corners",
                    rows: &[
                        Row {
                            path: "corners.radius",
                            about: "",
                            when: None,
                            set: |c, v| c.corners.radius = v.number(),
                            label: "Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.corners.radius),
                        },
                        Row {
                            path: "corners.color",
                            about: "",
                            when: Some(|c| c.corners.radius > 0.0),
                            set: |c, v| {
                                c.corners.color =
                                    config::parse_color(v.text()).unwrap_or(c.corners.color)
                            },
                            label: "Colour",
                            control: Control::Colors(CORNERS),
                            get: |c| Value::Text(config::color_text(c.corners.color)),
                        },
                        Row {
                            path: "corners.over_fullscreen",
                            about: "Off lets Hyprland pass a fullscreen window straight to the monitor.",
                            when: Some(|c| c.corners.radius > 0.0),
                            set: |c, v| c.corners.over_fullscreen = *v == Value::Bool(true),
                            label: "Over Fullscreen",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.corners.over_fullscreen),
                        },
                    ],
                },
            ],
        },
    ],
};
