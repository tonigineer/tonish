//! The Bar area: the bar's own size, position and corners first, then
//! which widgets it holds and in what order, and the capsules and the
//! meters every widget on it shares, so that what is the bar's stands
//! apart from what the widgets share.

use super::*;
use crate::config::Hide;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::spacer;

const ORIENTATIONS: &[(&str, &str)] = &[("Horizontal", "horizontal"), ("Vertical", "vertical")];

const HIDES: &[(&str, &str)] = &[("Never", "never"), ("Maximised", "maximised")];

/// A radius's slider, in whole pixels.
const SLIDER_PX: Slider = Slider {
    min: 0.0,
    max: 40.0,
    step: 1.0,
    unit: "px",
    zero: None,
    fills: false,
    corners: None,
    clock: false,
};

const METER_STYLES: &[(&str, &str)] = &[
    ("Slim", "slim"),
    ("Rail", "rail"),
    ("Duotone", "duotone"),
    ("Broken", "broken"),
    ("Ring", "ring"),
];

/// The meters' colours offered here: the accent paired with the second
/// colour, the second alone, and the text's at two strengths. The file
/// takes any of `icons.color`'s words, or a hex.
const METER_COLORS: &[(&str, &str)] = &[
    ("Accent", "accent"),
    ("Second", "second"),
    ("Text", "text"),
    ("Dimmed", "dimmed"),
];

/// The editor of the bar's widgets, which holds no value of its own: the
/// three lists it sets are settings of theirs.
const ARRANGE: Row = Row {
    path: "widgets",
    label: "",
    about: "Drag a widget within its part, to another, or onto Add a widget to take it off the bar. A part's + adds a widget at its end, and a click on a widget opens its settings. The ruler sets the spacers' widths, 1 the narrowest.",
    when: None,
    control: Control::Arrange,
    get: |_| Value::Text(String::new()),
    set: |_, _| {},
};

pub(in crate::settings) const AREA: Area = Area {
    name: "Bar",
    section: Section::Shell,
    symbol: Symbol::Bar,
    parts: &[
        Part {
            name: "Size & Position",
            widget: None,
            groups: &[Group {
                title: "Placement",
                rows: &[
                    Row {
                        path: "bar.orientation",
                        about: "",
                        when: None,
                        set: |c, v| {
                            c.bar.orientation = if v.text() == "vertical" {
                                Orientation::Vertical
                            } else {
                                Orientation::Horizontal
                            }
                        },
                        label: "Orientation",
                        control: Control::Choice(ORIENTATIONS),
                        get: |c| {
                            Value::Text(
                                match c.bar.orientation {
                                    Orientation::Horizontal => "horizontal",
                                    Orientation::Vertical => "vertical",
                                }
                                .into(),
                            )
                        },
                    },
                    Row {
                        path: "bar.thickness",
                        about: "",
                        when: None,
                        set: |c, v| c.bar.thickness = v.number(),
                        label: "Thickness",
                        // Past the shipped 44, so that it can be set back.
                        control: slider(10.0, 64.0, 1.0, "px"),
                        get: |c| Value::Number(c.bar.thickness),
                    },
                    Row {
                        path: "bar.length",
                        about: "",
                        when: None,
                        set: |c, v| c.bar.length = v.number(),
                        label: "Length",
                        control: Control::Slider(Slider {
                            min: 0.0,
                            max: 0.0,
                            step: 10.0,
                            unit: "px",
                            zero: Some("Full"),
                            fills: true,
                            corners: None,
                            clock: false,
                        }),
                        get: |c| Value::Number(c.bar.length),
                    },
                    Row {
                        path: "bar.gap",
                        about: "With a gap, the bar floats off its edge.",
                        when: None,
                        set: |c, v| c.bar.gap = v.number(),
                        label: "Gap",
                        control: slider(0.0, 32.0, 1.0, "px"),
                        get: |c| Value::Number(c.bar.gap),
                    },
                    Row {
                        path: "bar.hide",
                        about: "On Hyprland, the bar hides over a tiled window that fills the monitor.",
                        when: None,
                        set: |c, v| {
                            c.bar.hide = match v.text() {
                                "maximised" => Hide::Maximised,
                                _ => Hide::Never,
                            }
                        },
                        label: "Auto-hide",
                        control: Control::Choice(HIDES),
                        get: |c| {
                            Value::Text(
                                match c.bar.hide {
                                    Hide::Never => "never",
                                    Hide::Maximised => "maximised",
                                }
                                .into(),
                            )
                        },
                    },
                ],
            }],
        },
        Part {
            name: "Corners",
            widget: None,
            groups: &[Group {
                title: "Shape",
                rows: &[
                    Row {
                        path: "bar.radius",
                        about: "",
                        when: None,
                        set: |c, v| c.bar.radius = round_corners(c.bar.radius, v.number()),
                        label: "Radius",
                        control: Control::Slider(Slider {
                            corners: Some(Corners {
                                paths: [
                                    "bar.radius.top_left",
                                    "bar.radius.top_right",
                                    "bar.radius.bottom_right",
                                    "bar.radius.bottom_left",
                                ],
                                get: |c| c.bar.radius,
                            }),
                            ..SLIDER_PX
                        }),
                        get: |c| Value::Number(largest(c.bar.radius)),
                    },
                    Row {
                        path: "bar.inverse_radius",
                        about: "The concave curve where a shorter bar meets its edge.",
                        when: None,
                        set: |c, v| c.bar.inverse_radius = v.number(),
                        label: "Inverse Radius",
                        control: slider(0.0, 40.0, 1.0, "px"),
                        get: |c| Value::Number(c.bar.inverse_radius),
                    },
                ],
            }],
        },
        Part {
            name: "Widgets",
            widget: None,
            groups: &[Group {
                title: "Arrange",
                rows: &[
                    ARRANGE,
                    spacer::WIDTHS[0],
                    spacer::WIDTHS[1],
                    spacer::WIDTHS[2],
                ],
            }],
        },
        Part {
            name: "Capsules & Meters",
            widget: None,
            groups: &[
                Group {
                    title: "Capsules",
                    rows: &[
                        Row {
                            path: "widgets.capsule.show",
                            about: "A rounded box round every widget. Each widget can also have one alone.",
                            when: None,
                            set: |c, v| c.widgets.capsule.show = *v == Value::Bool(true),
                            label: "Capsules",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.widgets.capsule.show),
                        },
                        Row {
                            path: "widgets.capsule.radius",
                            about: "",
                            when: None,
                            set: |c, v| c.widgets.capsule.radius = v.number(),
                            label: "Radius",
                            control: slider(0.0, 20.0, 1.0, "px"),
                            get: |c| Value::Number(c.widgets.capsule.radius),
                        },
                        Row {
                            path: "widgets.capsule.border",
                            about: "",
                            when: None,
                            set: |c, v| c.widgets.capsule.border = v.number(),
                            label: "Border",
                            control: slider(0.0, 4.0, 0.5, "px"),
                            get: |c| Value::Number(c.widgets.capsule.border),
                        },
                        Row {
                            path: "widgets.capsule.padding",
                            about: "",
                            when: None,
                            set: |c, v| c.widgets.capsule.padding = v.number(),
                            label: "Padding",
                            control: slider(0.0, 16.0, 1.0, "px"),
                            get: |c| Value::Number(c.widgets.capsule.padding),
                        },
                    ],
                },
                Group {
                    title: "Meters",
                    rows: &[
                        Row {
                            path: "widgets.meter_style",
                            about: "",
                            when: None,
                            set: |c, v| {
                                c.widgets.meter_style = match v.text() {
                                    "rail" => config::MeterStyle::Rail,
                                    "duotone" => config::MeterStyle::Duotone,
                                    "broken" => config::MeterStyle::Broken,
                                    "ring" => config::MeterStyle::Ring,
                                    _ => config::MeterStyle::Slim,
                                }
                            },
                            label: "Style",
                            control: Control::Choice(METER_STYLES),
                            get: |c| {
                                Value::Text(
                                    match c.widgets.meter_style {
                                        config::MeterStyle::Slim => "slim",
                                        config::MeterStyle::Rail => "rail",
                                        config::MeterStyle::Duotone => "duotone",
                                        config::MeterStyle::Broken => "broken",
                                        config::MeterStyle::Ring => "ring",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "widgets.meter_color",
                            about: "",
                            when: None,
                            set: |c, v| c.widgets.meter_color = v.text().into(),
                            label: "Colour",
                            control: Control::Choice(METER_COLORS),
                            get: |c| Value::Text(c.widgets.meter_color.clone()),
                        },
                    ],
                },
            ],
        },
    ],
};
