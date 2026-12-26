//! The Motion area: the springs everything moves on, and the liquid that
//! joins a panel to its edge.

use super::*;
use crate::icons::symbols::Symbol;

const PANEL_SHAPES: &[(&str, &str)] = &[
    ("Drop", "drop"),
    ("Round", "round"),
    ("Bell", "bell"),
    ("Waist", "waist"),
    ("Arch", "arch"),
];

pub(in crate::settings) const AREA: Area = Area {
    name: "Motion",
    section: Section::Look,
    symbol: Symbol::Activity,
    parts: &[
        Part {
            name: "Springs",
            widget: None,
            groups: &[
                Group {
                    title: "Preset",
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
                    title: "Wobble",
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
                            label: "Amount",
                            control: slider(0.0, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.wobble.amount),
                        },
                        Row {
                            path: "animation.wobble.stiffness",
                            about: "",
                            when: None,
                            set: |c, v| c.animation.wobble.stiffness = v.number(),
                            label: "Speed",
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
