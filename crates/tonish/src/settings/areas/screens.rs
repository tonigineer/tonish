//! The Screens area: how large tonish draws on a monitor and how bright
//! the monitor is, the frame and the corners round it, and Hyprland's
//! windows inside it.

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

/// The rows of the borders of Hyprland's windows, which are a group of
/// their own.
const BORDERS: [&str; 3] = [
    "hyprland.border_size",
    "hyprland.active_border",
    "hyprland.inactive_border",
];

/// Whether row `path` sets one of Hyprland's window looks where it would
/// do nothing: outside Hyprland, and a border's while `hyprland.apply` is
/// off. The window leaves it out, as it does the game mode's looks outside
/// Hyprland, and a row whose `when` says it doesn't apply: but a border's
/// row hangs on no row of its group, which `when` would set it in under.
pub(in crate::settings) fn window_look_left_out(path: &str, config: &Config) -> bool {
    path.starts_with("hyprland.")
        && (!crate::hyprland::present() || !config.hyprland.apply && BORDERS.contains(&path))
}

/// A size of Hyprland's windows, in its own pixels, up to `$most`, which
/// hangs on `hyprland.apply` where `$when` says so.
macro_rules! window_size {
    ($field:ident, $label:expr, $most:expr, $when:expr) => {
        Row {
            path: concat!("hyprland.", stringify!($field)),
            about: "",
            when: $when,
            set: |c, v| c.hyprland.$field = v.number(),
            label: $label,
            control: slider(0.0, $most, 1.0, "px"),
            get: |c| Value::Number(c.hyprland.$field),
        }
    };
}

/// The colour of a border of Hyprland's windows, the scheme's `$role`
/// where it has none of its own.
macro_rules! window_border {
    ($field:ident, $label:expr, $role:expr) => {
        Row {
            path: concat!("hyprland.", stringify!($field)),
            about: "",
            when: None,
            set: |c, v| {
                c.hyprland.$field = config::parse_paint(v.text()).unwrap_or(c.hyprland.$field)
            },
            label: $label,
            control: Control::Paint($role),
            get: |c| Value::Text(config::paint_text(c.hyprland.$field)),
        }
    };
}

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
        Part {
            name: "Windows",
            widget: None,
            groups: &[
                Group {
                    title: "Hyprland's windows",
                    rows: &[
                        Row {
                            path: "hyprland.apply",
                            about: "Off leaves them to Hyprland's own settings.",
                            when: None,
                            set: |c, v| c.hyprland.apply = *v == Value::Bool(true),
                            label: "Set by Tonish",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.hyprland.apply),
                        },
                        window_size!(gaps_in, "Gap Between", 40.0, Some(|c| c.hyprland.apply)),
                        window_size!(gaps_out, "Gap Around", 60.0, Some(|c| c.hyprland.apply)),
                        Row {
                            path: "hyprland.follow_frame",
                            about: "Their corners run parallel to the frame's.",
                            when: Some(|c| c.hyprland.apply),
                            set: |c, v| c.hyprland.follow_frame = *v == Value::Bool(true),
                            label: "Rounding Follows the Frame",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.hyprland.follow_frame),
                        },
                        Row {
                            path: "hyprland.rounding",
                            about: "",
                            when: Some(|c| {
                                c.hyprland.apply && !(c.hyprland.follow_frame && c.frame.shown())
                            }),
                            set: |c, v| c.hyprland.rounding = v.number(),
                            label: "Rounding",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.hyprland.rounding),
                        },
                    ],
                },
                Group {
                    title: "Borders",
                    rows: &[
                        window_size!(border_size, "Width", 10.0, None),
                        window_border!(active_border, "Colour in Focus", "accent"),
                        window_border!(inactive_border, "Colour of the Others", "surface"),
                    ],
                },
            ],
        },
    ],
};
