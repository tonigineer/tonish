//! The Panels & Motion area: the panels that open from the bar, the
//! hovers under its widgets, how both move, and the liquid that joins a
//! panel to its edge.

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

const PANEL_SHAPES: &[(&str, &str)] = &[
    ("Drop", "drop"),
    ("Round", "round"),
    ("Bell", "bell"),
    ("Waist", "waist"),
    ("Arch", "arch"),
];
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
            }],
        },
        Part {
            name: "Motion",
            widget: None,
            groups: &[
                Group {
                    title: "Springs",
                    rows: &[Row {
                        path: "animation",
                        about: "Sets every spring at once.",
                        when: None,
                        set: |c, v| presets::MOTIONS.apply(&mut c.animation, v.text()),
                        label: "Preset",
                        control: Control::Presets(presets::MOTIONS),
                        get: |c| {
                            let p = presets::MOTIONS.which(&c.animation);
                            Value::Text(p.map_or(CUSTOM, |p| p.name).into())
                        },
                    }],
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
        Part {
            name: "Liquid",
            widget: None,
            groups: &[
                Group {
                    title: "The liquid",
                    rows: &[
                        Row {
                            path: "animation.liquid",
                            about: "A liquid to start from, which sets everything below.",
                            when: None,
                            set: |c, v| presets::LIQUIDS.apply(&mut c.animation, v.text()),
                            label: "Preset",
                            control: Control::Presets(presets::LIQUIDS),
                            get: |c| {
                                let p = presets::LIQUIDS.which(&c.animation);
                                Value::Text(p.map_or(CUSTOM, |p| p.name).into())
                            },
                        },
                        Row {
                            path: "animation.liquid.viscosity",
                            about: "How thick the liquid is: thin as water, or slow as honey.",
                            when: None,
                            set: |c, v| c.animation.liquid.viscosity = v.number(),
                            label: "Viscosity",
                            control: slider(0.2, 4.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.liquid.viscosity),
                        },
                        Row {
                            path: "animation.detaching.thickness",
                            about: "How long it stays wide as a panel is pulled.",
                            when: None,
                            set: |c, v| c.animation.detaching.thickness = v.number(),
                            label: "Thickness",
                            control: slider(0.4, 2.5, 0.1, "×"),
                            get: |c| Value::Number(c.animation.detaching.thickness),
                        },
                        Row {
                            path: "animation.liquid.spread",
                            about: "How far it runs out along the bar as it is drawn out.",
                            when: None,
                            set: |c, v| c.animation.liquid.spread = v.number(),
                            label: "Spread",
                            control: slider(0.0, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.liquid.spread),
                        },
                        Row {
                            path: "animation.liquid.roundness",
                            about: "How round the drops are that it parts into.",
                            when: None,
                            set: |c, v| c.animation.liquid.roundness = v.number(),
                            label: "Roundness",
                            control: slider(0.4, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.liquid.roundness),
                        },
                    ],
                },
                Group {
                    title: "The panel",
                    rows: &[
                        Row {
                            path: "animation.wobble",
                            about: "How a panel behaves as it is pulled and moved.",
                            when: None,
                            set: |c, v| presets::PANELS.apply(&mut c.animation, v.text()),
                            label: "Preset",
                            control: Control::Presets(presets::PANELS),
                            get: |c| {
                                let p = presets::PANELS.which(&c.animation);
                                Value::Text(p.map_or(CUSTOM, |p| p.name).into())
                            },
                        },
                        Row {
                            path: "animation.wobble.shape",
                            about: "What it gives into as the liquid pulls at it.",
                            when: None,
                            set: |c, v| {
                                let all = config::PanelShape::ALL;
                                let shape = all.into_iter().find(|s| s.value() == v.text());
                                let own = &mut c.animation.wobble.shape;
                                *own = shape.unwrap_or(*own);
                            },
                            label: "Shape",
                            control: Control::Choice(PANEL_SHAPES),
                            get: |c| Value::Text(c.animation.wobble.shape.value().into()),
                        },
                        Row {
                            path: "animation.wobble.deform",
                            about: "How much its shape gives to the liquid and as it moves.",
                            when: None,
                            set: |c, v| c.animation.wobble.deform = v.number(),
                            label: "Deform",
                            control: slider(0.0, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.wobble.deform),
                        },
                        Row {
                            path: "animation.wobble.amount",
                            about: "How much it squashes and stretches as it moves.",
                            when: None,
                            set: |c, v| c.animation.wobble.amount = v.number(),
                            label: "Wobble",
                            control: slider(0.0, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.wobble.amount),
                        },
                        Row {
                            path: "animation.wobble.stiffness",
                            about: "",
                            when: None,
                            set: |c, v| c.animation.wobble.stiffness = v.number(),
                            label: "Wobble Speed",
                            control: slider(40.0, 900.0, 20.0, ""),
                            get: |c| Value::Number(c.animation.wobble.stiffness),
                        },
                        Row {
                            path: "animation.wobble.damping",
                            about: "",
                            when: None,
                            set: |c, v| c.animation.wobble.damping = v.number(),
                            label: "Settling",
                            control: slider(0.1, 1.2, 0.02, ""),
                            get: |c| Value::Number(c.animation.wobble.damping),
                        },
                    ],
                },
                Group {
                    title: "The bar's edge",
                    rows: &[
                        Row {
                            path: "animation.ripples.height",
                            about: "The waves along the bar's edge as a panel comes off.",
                            when: None,
                            set: |c, v| c.animation.ripples.height = v.number(),
                            label: "Ripples",
                            control: slider(0.0, 20.0, 1.0, "px"),
                            get: |c| Value::Number(c.animation.ripples.height),
                        },
                        Row {
                            path: "animation.ripples.reach",
                            about: "",
                            when: None,
                            set: |c, v| c.animation.ripples.reach = v.number(),
                            label: "Reach",
                            control: slider(0.0, 300.0, 10.0, "px"),
                            get: |c| Value::Number(c.animation.ripples.reach),
                        },
                        Row {
                            path: "animation.ripples.duration",
                            about: "",
                            when: None,
                            set: |c, v| c.animation.ripples.duration = v.number(),
                            label: "Duration",
                            control: slider(0.2, 3.0, 0.1, "s"),
                            get: |c| Value::Number(c.animation.ripples.duration),
                        },
                        Row {
                            path: "animation.detaching.kick",
                            about: "How hard the bar's edge springs back as a panel comes off.",
                            when: None,
                            set: |c, v| c.animation.detaching.kick = v.number(),
                            label: "Recoil",
                            control: slider(0.0, 600.0, 20.0, "px/s"),
                            get: |c| Value::Number(c.animation.detaching.kick),
                        },
                    ],
                },
            ],
        },
    ],
};
