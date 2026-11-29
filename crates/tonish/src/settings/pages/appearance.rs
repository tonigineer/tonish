//! The Appearance page: the colours, the scale and the font, the panels,
//! the frame, the animations and how the controls look.

use super::*;

/// What may show outside the monitor's round corners: the black of the
/// screen's edge, the bar's colour, which the frame has too, and a few more.
const CORNERS: &[(&str, &str)] = &[
    ("Black", "#000000"),
    ("Bar", "#111318"),
    ("Graphite", "#24262b"),
    ("Slate", "#3a3e48"),
    ("Sand", "#c9a96e"),
    ("White", "#ffffff"),
];

const MODES: &[(&str, &str)] = &[("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];

const HOVER_DETAILS: &[(&str, &str)] = &[("Simple", "simple"), ("Detailed", "detailed")];

const HOVER_STYLES: &[(&str, &str)] = &[
    ("Drop", "drop"),
    ("Underlined", "underlined"),
    ("Outlined", "outlined"),
];

pub(in crate::settings) const PAGE: Page = Page {
    name: "Appearance",
    tabs: &[
        Tab {
            name: "General",
            groups: &[
                Group {
                    title: "Colour Scheme",
                    rows: &[
                        Row {
                            path: "theme.mode",
                            about: "Light or dark, or Auto: as the desktop prefers, its color-scheme, which the settings portal tells apps, and following it when it changes.",
                            set: |c, v| {
                                c.theme.mode = match v.text() {
                                    "light" => config::Mode::Light,
                                    "dark" => config::Mode::Dark,
                                    _ => config::Mode::Auto,
                                }
                            },
                            label: "Mode",
                            control: Control::Choice(MODES),
                            get: |c| {
                                Value::Text(
                                    match c.theme.mode {
                                        config::Mode::Auto => "auto",
                                        config::Mode::Light => "light",
                                        config::Mode::Dark => "dark",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "theme.scheme",
                            about: "The colours of the bar, the panels and the frame: tonish's own, one of Noctalia's built-in schemes, or a palette on this machine in Noctalia's format, from ~/.config/noctalia/palettes, where skwd-wall writes the wallpaper's, or Noctalia's community ones as downloaded. Each in its light or its dark, as Mode says.",
                            set: |c, v| c.theme.scheme = v.text().into(),
                            label: "Scheme",
                            control: Control::Scheme,
                            get: |c| Value::Text(c.theme.scheme.clone()),
                        },
                    ],
                },
                Group {
                    title: "Profile",
                    rows: &[Row {
                        path: "profile",
                        about: "Which of your profiles applies: each its own set of what this panel changes, over config.luau, which sees its name as profile. The button lists them; a click switches to one at once, and New makes a copy of the active one to change.",
                        set: |_, _| {},
                        label: "Profile",
                        control: Control::Profiles,
                        get: |_| Value::Text(String::new()),
                    }],
                },
                Group {
                    title: "Scale",
                    rows: &[Row {
                        path: "scale",
                        about: "How large tonish draws everything, on top of the monitor's own scale: the bar, the panels, the frame, their text and this panel too. 1.5 makes them half as large again. Every size in these settings is in tonish's pixels, which this sets.",
                        set: |c, v| c.scale = v.number(),
                        label: "Scale",
                        control: slider(0.5, 2.0, 0.05, "×"),
                        get: |c| Value::Number(c.scale),
                    }],
                },
                Group {
                    title: "Font",
                    rows: &[
                        Row {
                            path: "font.family",
                            about: "The family of the text on the bar and on every panel, picked from every family fontconfig has, or sans-serif, serif or monospace, which fontconfig picks a font for. The list shows a line in the family under the pointer; the wheel scrolls it.",
                            set: |c, v| c.font.family = v.text().into(),
                            label: "Font",
                            control: Control::Font,
                            get: |c| Value::Text(c.font.family.clone()),
                        },
                        Row {
                            path: "font.size",
                            about: "How large the text is, such as the clock's, in pixels. The clock's panel and its hover grow with it, and so does this panel, all of it.",
                            set: |c, v| c.font.size = v.number(),
                            label: "Size",
                            control: slider(8.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.font.size),
                        },
                        Row {
                            path: "font.weight",
                            about: "How heavy the text is, from 100, thin, to 900, black: 400 is regular and 700 bold. What describes a setting here is two steps lighter, down to 300, light, and as heavy as the text below that. A family without that weight shows the nearest it has.",
                            set: |c, v| {
                                c.font.weight = v.number().round().clamp(1.0, 1000.0) as u16
                            },
                            label: "Base Weight",
                            control: slider(100.0, 900.0, 100.0, ""),
                            get: |c| Value::Number(f32::from(c.font.weight)),
                        },
                    ],
                },
            ],
        },
        Tab {
            name: "Panels",
            groups: &[
                Group {
                    title: "Shape",
                    rows: &[
                        Row {
                            path: "panel.radius",
                            about: "How round the corners of every panel that opens from the bar are, away from the bar, such as this one's and the clock's.",
                            set: |c, v| c.panel.radius = [v.number(); 4],
                            label: "Corner Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(largest(c.panel.radius)),
                        },
                        Row {
                            path: "panel.inverse_radius",
                            about: "The radius of the concave curves where a panel flows out of the bar. No line runs between the two: the bar's line turns into the panel's. 0 meets the bar in a sharp corner.",
                            set: |c, v| c.panel.inverse_radius = v.number(),
                            label: "Inverse Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.panel.inverse_radius),
                        },
                        Row {
                            path: "panel.close_after",
                            about: "How long a panel hanging from the bar stays once the pointer has gone from it and from the bar without a click, before it closes. 0 keeps it open until a click elsewhere; a panel pulled off the bar stays either way, and the power menu closes after its own Idle time instead.",
                            set: |c, v| c.panel.close_after = v.number(),
                            label: "Close After",
                            control: slider(0.0, 5000.0, 100.0, "ms"),
                            get: |c| Value::Number(c.panel.close_after),
                        },
                    ],
                },
                Group {
                    title: "Borders",
                    rows: &[Row {
                        path: "border",
                        about: "The width of the line round the bar, the frame and every panel, in pixels: one width for all of them, so that the bar's line runs on round the panels that open from it. 0 draws none.",
                        set: |c, v| c.border = v.number(),
                        label: "Width",
                        control: slider(0.0, 4.0, 0.5, "px"),
                        get: |c| Value::Number(c.border),
                    }],
                },
                Group {
                    title: "Hovers",
                    rows: &[
                        Row {
                            path: "hover.delay",
                            about: "How long the pointer rests on a widget before its hover shows.",
                            set: |c, v| c.hover.delay = v.number(),
                            label: "Delay",
                            control: slider(0.0, 3000.0, 50.0, "ms"),
                            get: |c| Value::Number(c.hover.delay),
                        },
                        Row {
                            path: "hover.detail",
                            about: "Simple shows the widget's lead figure on one line, with its last minute where the widget keeps one. Detailed sets it under a heading, with a wider line of its last minute, its low, mean and high, and a few facts under it.",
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
                            path: "hover.style",
                            about: "The badge the hover hangs from the bar on. Drop is in the bar's colour and swells out of it as a panel does. Underlined slides out from behind the bar, with a line in the colour of its lead figure along its far side. Outlined slides out with a line round it and a shadow under it.",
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
                            path: "hover.size",
                            about: "The hover's text, as a share of the bar's.",
                            set: |c, v| c.hover.size = v.number(),
                            label: "Size",
                            control: slider(0.6, 1.5, 0.05, "×"),
                            get: |c| Value::Number(c.hover.size),
                        },
                        Row {
                            path: "hover.radius",
                            about: "How round the corners of the hover's badge are, away from the bar: at most half as deep as the badge.",
                            set: |c, v| c.hover.radius = v.number(),
                            label: "Radius",
                            control: slider(0.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.hover.radius),
                        },
                        Row {
                            path: "hover.inverse_radius",
                            about: "The radius of the concave curves where the hover's badge flows out of the bar, at most as deep as the badge. 0 meets the bar in a sharp corner.",
                            set: |c, v| c.hover.inverse_radius = v.number(),
                            label: "Inverse Radius",
                            control: slider(0.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.hover.inverse_radius),
                        },
                        Row {
                            path: "hover.border",
                            about: "The width of the line round an outlined badge; 0 draws none.",
                            set: |c, v| c.hover.border = v.number(),
                            label: "Border",
                            control: slider(0.0, 3.0, 0.5, "px"),
                            get: |c| Value::Number(c.hover.border),
                        },
                        Row {
                            path: "hover.shadow",
                            about: "How dark the shadow under an outlined badge is; 0 draws none.",
                            set: |c, v| c.hover.shadow = v.number(),
                            label: "Shadow",
                            control: slider(0.0, 1.0, 0.05, ""),
                            get: |c| Value::Number(c.hover.shadow),
                        },
                        Row {
                            path: "hover.colors",
                            about: "The hover's figures each by a picture or a dot in the colour scheme's colours, or all in its text's.",
                            set: |c, v| c.hover.colors = *v == Value::Bool(true),
                            label: "Colours",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.hover.colors),
                        },
                    ],
                },
            ],
        },
        Tab {
            name: "Frame",
            groups: &[
                Group {
                    title: "Frame",
                    rows: &[
                        Row {
                            path: "frame.width",
                            about: "A frame this wide along every edge of the monitor, which windows keep inside. The bar takes its place along its edge, unless a gap keeps the bar off it. 0 leaves out the frame's sides, and only its curved corners show.",
                            set: |c, v| c.frame.width = v.number(),
                            label: "Width",
                            control: slider(0.0, 48.0, 1.0, "px"),
                            get: |c| Value::Number(c.frame.width),
                        },
                        Row {
                            path: "frame.inverse_radius",
                            about: "How round the frame's inside corners are: where two of its sides meet, and where it meets a bar that spans the monitor. Beside a bar with a gap, it is at most half the gap.",
                            set: |c, v| c.frame.inverse_radius = v.number(),
                            label: "Inverse Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.frame.inverse_radius),
                        },
                    ],
                },
                Group {
                    title: "Screen Corners",
                    rows: &[
                        Row {
                            path: "corners.radius",
                            about: "Rounds the monitor's own corners over everything on it, the frame and the bar too, as on a screen whose glass is round there.",
                            set: |c, v| c.corners.radius = v.number(),
                            label: "Radius",
                            control: slider(0.0, 40.0, 1.0, "px"),
                            get: |c| Value::Number(c.corners.radius),
                        },
                        Row {
                            path: "corners.color",
                            about: "What shows outside the round corners: black, as the screen's edge is, or the bar's colour, so that the bar and the frame run on round them. config.luau takes any colour, with its opacity too.",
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
                            about: "Whether the round corners stay over a window that is fullscreen on the monitor, such as a game or a video. Off leaves the whole picture to it, as it does the frame and the bar, and lets Hyprland pass it straight to the monitor.",
                            set: |c, v| c.corners.over_fullscreen = *v == Value::Bool(true),
                            label: "Over Fullscreen",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.corners.over_fullscreen),
                        },
                    ],
                },
            ],
        },
        Tab {
            name: "Animations",
            groups: &[
                Group {
                    title: "Motion",
                    rows: &[
                        Row {
                            path: "animation",
                            about: "Sets every spring at once: how panels grow, fold, follow the pointer, break off the bar and dock, how much they wobble and how high the ripples rise. Snappy settles at once without bouncing, Calm moves softly, Default is as shipped, and Jelly bounces and wobbles. A change to any of them after leaves none lit.",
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
                            path: "animation.max_fps",
                            about: "The most frames a second an animation draws, such as 60 to spare the GPU on a fast monitor. All draws every frame the monitor shows.",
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
                            }),
                            get: |c| Value::Number(c.animation.max_fps),
                        },
                        Row {
                            path: "animation.wobble.amount",
                            about: "How much a panel squashes and stretches as it moves: it stretches along its way while it is fast, wobbles back into shape once it stops, sags as it lands and shakes as it breaks off and docks. 0 keeps it rigid.",
                            set: |c, v| c.animation.wobble.amount = v.number(),
                            label: "Wobble",
                            control: slider(0.0, 2.0, 0.1, "×"),
                            get: |c| Value::Number(c.animation.wobble.amount),
                        },
                    ],
                },
                Group {
                    title: "Pulling Off",
                    rows: &[
                        Row {
                            path: "animation.detaching.distance",
                            about: "How far, in pixels, a panel pulled off the bar by its grip goes before the neck of goo between them breaks. Let go before that, it springs back to the bar; past it, it stays where it is let go.",
                            set: |c, v| c.animation.detaching.distance = v.number(),
                            label: "Distance",
                            control: slider(20.0, 300.0, 10.0, "px"),
                            get: |c| Value::Number(c.animation.detaching.distance),
                        },
                        Row {
                            path: "animation.detaching.pull",
                            about: "How much the bar holds a panel back while the neck holds: from 0, which lets it follow the pointer, to 0.9, which keeps it near the bar until the neck has all but broken.",
                            set: |c, v| c.animation.detaching.pull = v.number(),
                            label: "Hold",
                            control: slider(0.0, 0.9, 0.05, ""),
                            get: |c| Value::Number(c.animation.detaching.pull),
                        },
                        Row {
                            path: "animation.ripples.height",
                            about: "How high, in pixels, the waves rise that run along the bar's edge where a panel leaves it or joins it. 0 leaves the edge still.",
                            set: |c, v| c.animation.ripples.height = v.number(),
                            label: "Ripples",
                            control: slider(0.0, 20.0, 1.0, "px"),
                            get: |c| Value::Number(c.animation.ripples.height),
                        },
                    ],
                },
            ],
        },
        Tab {
            name: "Controls",
            groups: &[Group {
                title: "Controls",
                rows: &[
                    Row {
                        path: "controls",
                        about: "How the controls on this panel look: its sliders, toggles and choices, all three in one of eighteen families. Each kind can have a family of its own, below.",
                        set: |c, v| Kind::Family.set(c, v),
                        label: "Family",
                        control: Control::Picker(Kind::Family),
                        get: |c| Kind::Family.value(c),
                    },
                    Row {
                        path: "controls.slider",
                        about: "How the sliders on this panel look.",
                        set: |c, v| Kind::Slider.set(c, v),
                        label: "Slider",
                        control: Control::Picker(Kind::Slider),
                        get: |c| Kind::Slider.value(c),
                    },
                    Row {
                        path: "controls.toggle",
                        about: "How the toggles on this panel look.",
                        set: |c, v| Kind::Toggle.set(c, v),
                        label: "Toggle",
                        control: Control::Picker(Kind::Toggle),
                        get: |c| Kind::Toggle.value(c),
                    },
                    Row {
                        path: "controls.choice",
                        about: "How the choices between a few options on this panel look.",
                        set: |c, v| Kind::Choice.set(c, v),
                        label: "Choice",
                        control: Control::Picker(Kind::Choice),
                        get: |c| Kind::Choice.value(c),
                    },
                ],
            }],
        },
    ],
};
