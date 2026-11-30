//! The Appearance area: the colours and the text, the icons with their
//! badges, and how this window's own controls look.

use super::*;
use crate::icons::symbols::Symbol;

const MODES: &[(&str, &str)] = &[("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];

/// The icons' colours offered here: the text's at two strengths, and two
/// of the scheme's. The file takes any role or hex, as `os.color` does.
const ICON_COLORS: &[(&str, &str)] = &[
    ("Text", "text"),
    ("Dimmed", "dimmed"),
    ("Accent", "accent"),
    ("Second", "second"),
];

pub(in crate::settings) const AREA: Area = Area {
    name: "Appearance",
    symbol: Symbol::Palette,
    parts: &[
        Part {
            name: "Colours & Text",
            widget: None,
            groups: &[
                Group {
                    title: "Colours",
                    rows: &[
                        Row {
                            path: "theme.mode",
                            about: "",
                            when: None,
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
                            about: "",
                            when: None,
                            set: |c, v| c.theme.scheme = v.text().into(),
                            label: "Scheme",
                            control: Control::Scheme,
                            get: |c| Value::Text(c.theme.scheme.clone()),
                        },
                    ],
                },
                Group {
                    title: "Text",
                    rows: &[
                        Row {
                            path: "font.family",
                            about: "",
                            when: None,
                            set: |c, v| c.font.family = v.text().into(),
                            label: "Font",
                            control: Control::Font,
                            get: |c| Value::Text(c.font.family.clone()),
                        },
                        Row {
                            path: "font.size",
                            about: "",
                            when: None,
                            set: |c, v| c.font.size = v.number(),
                            label: "Size",
                            control: slider(8.0, 24.0, 1.0, "px"),
                            get: |c| Value::Number(c.font.size),
                        },
                        Row {
                            path: "font.weight",
                            about: "",
                            when: None,
                            set: |c, v| {
                                c.font.weight = v.number().round().clamp(1.0, 1000.0) as u16
                            },
                            label: "Base Weight",
                            control: slider(100.0, 900.0, 100.0, ""),
                            get: |c| Value::Number(f32::from(c.font.weight)),
                        },
                    ],
                },
                Group {
                    title: "Lines",
                    rows: &[Row {
                        path: "border",
                        about: "Round the bar, the frame and every panel.",
                        when: None,
                        set: |c, v| c.border = v.number(),
                        label: "Border",
                        control: slider(0.0, 4.0, 0.5, "px"),
                        get: |c| Value::Number(c.border),
                    }],
                },
            ],
        },
        Part {
            name: "Icons",
            widget: None,
            groups: &[
                Group {
                    title: "Icons",
                    rows: &[
                        Row {
                            path: ICON_SET,
                            about: "",
                            when: None,
                            set: |c, v| Kind::IconSet(ICON_SET).set(c, v),
                            label: "Set",
                            control: Control::Picker(Kind::IconSet(ICON_SET)),
                            get: |c| Kind::IconSet(ICON_SET).value(c),
                        },
                        Row {
                            path: ICON_STYLE,
                            about: "",
                            when: None,
                            set: |c, v| Kind::Icons(ICON_STYLE).set(c, v),
                            label: "Style",
                            control: Control::Picker(Kind::Icons(ICON_STYLE)),
                            get: |c| Kind::Icons(ICON_STYLE).value(c),
                        },
                        Row {
                            path: "icons.size",
                            about: "",
                            when: None,
                            set: |c, v| c.icons.size = v.number(),
                            label: "Size",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 24.0,
                                step: 0.5,
                                unit: "px",
                                zero: Some("Text"),
                                fills: false,
                                corners: None,
                            }),
                            get: |c| Value::Number(c.icons.size),
                        },
                        Row {
                            path: "icons.color",
                            about: "",
                            when: None,
                            set: |c, v| c.icons.color = v.text().into(),
                            label: "Colour",
                            control: Control::Choice(ICON_COLORS),
                            get: |c| Value::Text(c.icons.color.clone()),
                        },
                    ],
                },
                Group {
                    title: "Badges",
                    rows: &[
                        Row {
                            path: "icons.badge_size",
                            about: "",
                            when: None,
                            set: |c, v| c.icons.badge_size = v.number(),
                            label: "Badge Scale",
                            control: slider(0.3, 0.7, 0.05, "×"),
                            get: |c| Value::Number(c.icons.badge_size),
                        },
                        Row {
                            path: "icons.badge_border",
                            about: "",
                            when: None,
                            set: |c, v| c.icons.badge_border = v.number(),
                            label: "Badge Border",
                            control: slider(0.0, 3.0, 0.1, "px"),
                            get: |c| Value::Number(c.icons.badge_border),
                        },
                        Row {
                            path: "icons.badge_colors.vpn",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.vpn = config::parse_paint(v.text()).unwrap_or(colors.vpn);
                            },
                            label: "VPN",
                            control: Control::Paint("good"),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.vpn)),
                        },
                        Row {
                            path: "icons.badge_colors.tailnet",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.tailnet =
                                    config::parse_paint(v.text()).unwrap_or(colors.tailnet);
                            },
                            label: "Tailscale",
                            control: Control::Paint("second"),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.tailnet)),
                        },
                        Row {
                            path: "icons.badge_colors.device",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.device =
                                    config::parse_paint(v.text()).unwrap_or(colors.device);
                            },
                            label: "Device",
                            control: Control::Paint("accent"),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.device)),
                        },
                        Row {
                            path: "icons.badge_colors.news",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.news = config::parse_paint(v.text()).unwrap_or(colors.news);
                            },
                            label: "News",
                            control: Control::Paint("alert"),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.news)),
                        },
                        Row {
                            path: "icons.badge_colors.unseen",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.unseen =
                                    config::parse_paint(v.text()).unwrap_or(colors.unseen);
                            },
                            label: "Notifications",
                            control: Control::Paint("bad"),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.unseen)),
                        },
                        Row {
                            path: "icons.badge_colors.power_under",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.power_under =
                                    config::parse_paint(v.text()).unwrap_or(colors.power_under);
                            },
                            label: "Power Limit Under",
                            control: Control::Paint("alert"),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.power_under))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.power_over",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.power_over =
                                    config::parse_paint(v.text()).unwrap_or(colors.power_over);
                            },
                            label: "Power Limit Over",
                            control: Control::Paint("bad"),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.power_over))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.awake",
                            about: "",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.awake =
                                    config::parse_paint(v.text()).unwrap_or(colors.awake);
                            },
                            label: "Staying Awake",
                            control: Control::Paint("alert"),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.awake)),
                        },
                    ],
                },
            ],
        },
        Part {
            name: "Controls",
            widget: None,
            groups: &[Group {
                title: "This window's controls",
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
            }],
        },
    ],
};
