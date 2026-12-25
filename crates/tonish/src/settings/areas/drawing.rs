//! The Settings & Drawing area: how this window opens and how its own
//! controls look, and the switches for how tonish draws.

use super::*;
use crate::config::SettingsWindow;
use crate::icons::symbols::Symbol;

const WINDOW: &[(&str, &str)] = &[
    ("Maximized", "maximized"),
    ("Fullscreen", "fullscreen"),
    ("Normal", "normal"),
];

pub(in crate::settings) const AREA: Area = Area {
    name: "Settings & Drawing",
    section: Section::Tonish,
    symbol: Symbol::Gear,
    parts: &[
        Part {
            name: "This Window",
            widget: None,
            groups: &[
                Group {
                    title: "Opening",
                    rows: &[Row {
                        path: "settings.window",
                        about: "Maximized keeps the bar, gaps and border in sight. Fullscreen covers them; Escape closes it.",
                        when: None,
                        set: |c, v| {
                            c.settings.window = match v.text() {
                                "fullscreen" => SettingsWindow::Fullscreen,
                                "normal" => SettingsWindow::Normal,
                                _ => SettingsWindow::Maximized,
                            }
                        },
                        label: "Opens As",
                        control: Control::Choice(WINDOW),
                        get: |c| {
                            Value::Text(
                                match c.settings.window {
                                    SettingsWindow::Maximized => "maximized",
                                    SettingsWindow::Fullscreen => "fullscreen",
                                    SettingsWindow::Normal => "normal",
                                }
                                .into(),
                            )
                        },
                    }],
                },
                Group {
                    title: "Controls",
                    rows: &[
                        Row {
                            path: "controls",
                            about: "",
                            when: None,
                            set: |c, v| Kind::Family.set(c, v),
                            label: "Family",
                            control: Control::Picker(Kind::Family),
                            get: |c| Kind::Family.value(c),
                        },
                        Row {
                            path: "controls.slider",
                            about: "",
                            when: None,
                            set: |c, v| Kind::Slider.set(c, v),
                            label: "Slider",
                            control: Control::Picker(Kind::Slider),
                            get: |c| Kind::Slider.value(c),
                        },
                        Row {
                            path: "controls.toggle",
                            about: "",
                            when: None,
                            set: |c, v| Kind::Toggle.set(c, v),
                            label: "Toggle",
                            control: Control::Picker(Kind::Toggle),
                            get: |c| Kind::Toggle.value(c),
                        },
                        Row {
                            path: "controls.choice",
                            about: "",
                            when: None,
                            set: |c, v| Kind::Choice.set(c, v),
                            label: "Choice",
                            control: Control::Picker(Kind::Choice),
                            get: |c| Kind::Choice.value(c),
                        },
                    ],
                },
            ],
        },
        Part {
            name: "Drawing",
            widget: None,
            groups: &[
                Group {
                    title: "Session",
                    rows: &[
                        Row {
                            path: "session.draw_always",
                            about: "To see how many frames a second tonish reaches. Until it ends.",
                            when: None,
                            set: |_, _| {},
                            label: "Draw Always",
                            control: Control::Toggle,
                            get: |_| Value::Bool(crate::about::draw_always()),
                        },
                        Row {
                            path: "session.cpu_only",
                            about: "Stops the GPU and frees its driver's memory. Until tonish ends.",
                            when: None,
                            set: |_, _| {},
                            label: "CPU Only",
                            control: Control::Toggle,
                            get: |_| Value::Bool(crate::about::cpu_only()),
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
