//! The Appearance area: how large tonish draws, its text and the shadow of
//! what it draws, the border's line and its styles, the icons, and the
//! badges on them.

use super::*;
use crate::icons::symbols::Symbol;
use crate::widgets::icon_badge;

/// The icons' colours offered here: the text's at two strengths, and two
/// of the scheme's. The file takes any role or hex, as `os.color` does.
const ICON_COLORS: &[(&str, &str)] = &[
    ("Text", "text"),
    ("Dimmed", "dimmed"),
    ("Accent", "accent"),
    ("Second", "second"),
];

const BADGE_CORNERS: &[(&str, &str)] = &[
    ("Top Left", "top_left"),
    ("Top Right", "top_right"),
    ("Bottom Left", "bottom_left"),
    ("Bottom Right", "bottom_right"),
];

const BADGE_STYLES: &[(&str, &str)] = &[
    ("Filled", "filled"),
    ("Outlined", "outlined"),
    ("Symbol", "symbol"),
];

/// What a slider shows at 0 where 0 draws nothing.
const NONE: &str = "None";

/// The sections of the styles of the border's line, each a group of the
/// Border part.
const STYLES: [&str; 4] = [
    "border_glow.",
    "border_gradient.",
    "border_pulse.",
    "border_light.",
];

/// Whether row `path` sets a style of the border's line while there is no
/// line for it. The window leaves it out, as it does a row whose `when`
/// says it doesn't apply: but a style's first row hangs on no row of its
/// group, which `when` would set it in under, and a group's other rows
/// are set in under that one.
pub(in crate::settings) fn border_left_out(path: &str, config: &Config) -> bool {
    config.border <= 0.0 && STYLES.iter().any(|style| path.starts_with(style))
}

pub(in crate::settings) const AREA: Area = Area {
    name: "Appearance",
    section: Section::Look,
    symbol: Symbol::Palette,
    parts: &[
        Part {
            name: "General",
            widget: None,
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
                    title: "Shadow",
                    rows: &[
                        Row {
                            path: "shadow.strength",
                            about: "How dark it is at its darkest. 0 draws none.",
                            when: None,
                            set: |c, v| c.shadow.strength = v.number(),
                            label: "Strength",
                            control: slider(0.0, 1.0, 0.05, ""),
                            get: |c| Value::Number(c.shadow.strength),
                        },
                        Row {
                            path: "shadow.softness",
                            about: "",
                            when: None,
                            set: |c, v| c.shadow.softness = v.number(),
                            label: "Softness",
                            control: slider(0.0, 32.0, 1.0, "px"),
                            get: |c| Value::Number(c.shadow.softness),
                        },
                        Row {
                            path: "shadow.direction",
                            about: "0 falls straight down, 90 to the right.",
                            when: None,
                            set: |c, v| c.shadow.direction = v.number(),
                            label: "Direction",
                            control: slider(-180.0, 180.0, 5.0, "°"),
                            get: |c| Value::Number(c.shadow.direction),
                        },
                        Row {
                            path: "shadow.distance",
                            about: "",
                            when: None,
                            set: |c, v| c.shadow.distance = v.number(),
                            label: "Distance",
                            control: slider(0.0, 16.0, 0.5, "px"),
                            get: |c| Value::Number(c.shadow.distance),
                        },
                    ],
                },
            ],
        },
        Part {
            name: "Border",
            widget: None,
            groups: &[
                Group {
                    title: "Line",
                    rows: &[
                        Row {
                            path: "border",
                            about: "Round the bar, the frame and every panel. Its glow, gradient, pulse and lights need one.",
                            when: None,
                            set: |c, v| c.border = v.number(),
                            label: "Width",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 4.0,
                                step: 0.5,
                                unit: "px",
                                zero: Some(NONE),
                                fills: false,
                                corners: None,
                                clock: false,
                            }),
                            get: |c| Value::Number(c.border),
                        },
                        Row {
                            path: "border_color",
                            about: "",
                            when: Some(|c| c.border > 0.0),
                            set: |c, v| {
                                c.border_color =
                                    config::parse_paint(v.text()).unwrap_or(c.border_color)
                            },
                            label: "Colour",
                            control: Control::Paint("outline"),
                            get: |c| Value::Text(config::paint_text(c.border_color)),
                        },
                    ],
                },
                Group {
                    title: "Glow",
                    rows: &[
                        Row {
                            path: "border_glow.width",
                            about: "How far it fades out from the line, to either side.",
                            when: None,
                            set: |c, v| c.border_glow.width = v.number(),
                            label: "Width",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 32.0,
                                step: 1.0,
                                unit: "px",
                                zero: Some(NONE),
                                fills: false,
                                corners: None,
                                clock: false,
                            }),
                            get: |c| Value::Number(c.border_glow.width),
                        },
                        Row {
                            path: "border_glow.strength",
                            about: "",
                            when: Some(|c| c.border_glow.width > 0.0),
                            set: |c, v| c.border_glow.strength = v.number(),
                            label: "Strength",
                            control: slider(0.0, 1.0, 0.05, ""),
                            get: |c| Value::Number(c.border_glow.strength),
                        },
                        Row {
                            path: "border_glow.color",
                            about: "Scheme is the line's own colour, its gradient too.",
                            when: Some(|c| c.border_glow.width > 0.0),
                            set: |c, v| {
                                let own = &mut c.border_glow;
                                own.color = config::parse_paint(v.text()).unwrap_or(own.color);
                            },
                            label: "Colour",
                            control: Control::Paint("outline"),
                            get: |c| Value::Text(config::paint_text(c.border_glow.color)),
                        },
                    ],
                },
                Group {
                    title: "Gradient",
                    rows: &[
                        Row {
                            path: "border_gradient.on",
                            about: "The line runs from its colour to a second one, across the whole monitor.",
                            when: None,
                            set: |c, v| c.border_gradient.on = *v == Value::Bool(true),
                            label: "Gradient",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.border_gradient.on),
                        },
                        Row {
                            path: "border_gradient.to",
                            about: "",
                            when: Some(|c| c.border_gradient.on),
                            set: |c, v| {
                                let own = &mut c.border_gradient;
                                own.to = config::parse_paint(v.text()).unwrap_or(own.to);
                            },
                            label: "Runs To",
                            control: Control::Paint("accent"),
                            get: |c| Value::Text(config::paint_text(c.border_gradient.to)),
                        },
                        Row {
                            path: "border_gradient.angle",
                            about: "0 runs down the monitor, 90 to the right.",
                            when: Some(|c| c.border_gradient.on),
                            set: |c, v| c.border_gradient.angle = v.number(),
                            label: "Angle",
                            control: slider(-180.0, 180.0, 5.0, "°"),
                            get: |c| Value::Number(c.border_gradient.angle),
                        },
                    ],
                },
                Group {
                    title: "Pulse",
                    rows: &[
                        Row {
                            path: "border_pulse.notification",
                            about: "The line flashes in the pulse's colour, with a glow that swells and fades.",
                            when: None,
                            set: |c, v| c.border_pulse.notification = *v == Value::Bool(true),
                            label: "On a Notification",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.border_pulse.notification),
                        },
                        Row {
                            path: "border_pulse.urgent",
                            about: "When a window asks for attention, which only Hyprland tells of.",
                            when: None,
                            set: |c, v| c.border_pulse.urgent = *v == Value::Bool(true),
                            label: "On an Urgent Window",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.border_pulse.urgent),
                        },
                        Row {
                            path: "border_pulse.color",
                            about: "",
                            when: Some(|c| c.border_pulse.on()),
                            set: |c, v| {
                                let own = &mut c.border_pulse;
                                own.color = config::parse_paint(v.text()).unwrap_or(own.color);
                            },
                            label: "Colour",
                            control: Control::Paint("alert"),
                            get: |c| Value::Text(config::paint_text(c.border_pulse.color)),
                        },
                        Row {
                            path: "border_pulse.duration",
                            about: "",
                            when: Some(|c| c.border_pulse.on()),
                            set: |c, v| c.border_pulse.duration = v.number(),
                            label: "Duration",
                            control: slider(0.2, 5.0, 0.1, "s"),
                            get: |c| Value::Number(c.border_pulse.duration),
                        },
                        Row {
                            path: "border_pulse.width",
                            about: "How far its glow reaches at its widest. 0 colours the line alone.",
                            when: Some(|c| c.border_pulse.on()),
                            set: |c, v| c.border_pulse.width = v.number(),
                            label: "Glow Width",
                            control: slider(0.0, 32.0, 1.0, "px"),
                            get: |c| Value::Number(c.border_pulse.width),
                        },
                    ],
                },
                Group {
                    title: "Light",
                    rows: &[
                        Row {
                            path: "border_light.count",
                            about: "Streaks with fading tails that run round the line, evenly apart.",
                            when: None,
                            set: |c, v| c.border_light.count = v.number(),
                            label: "Lights",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 4.0,
                                step: 1.0,
                                unit: "",
                                zero: Some(NONE),
                                fills: false,
                                corners: None,
                                clock: false,
                            }),
                            get: |c| Value::Number(c.border_light.count),
                        },
                        Row {
                            path: "border_light.color",
                            about: "",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| {
                                let own = &mut c.border_light;
                                own.color = config::parse_paint(v.text()).unwrap_or(own.color);
                            },
                            label: "Colour",
                            control: Control::Paint("text"),
                            get: |c| Value::Text(config::paint_text(c.border_light.color)),
                        },
                        Row {
                            path: "border_light.length",
                            about: "",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.length = v.number(),
                            label: "Length",
                            control: slider(20.0, 600.0, 10.0, "px"),
                            get: |c| Value::Number(c.border_light.length),
                        },
                        Row {
                            path: "border_light.width",
                            about: "",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.width = v.number(),
                            label: "Width",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 8.0,
                                step: 0.5,
                                unit: "px",
                                zero: Some("The line's"),
                                fills: false,
                                corners: None,
                                clock: false,
                            }),
                            get: |c| Value::Number(c.border_light.width),
                        },
                        Row {
                            path: "border_light.glow",
                            about: "",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.glow = v.number(),
                            label: "Glow",
                            control: Control::Slider(Slider {
                                min: 0.0,
                                max: 32.0,
                                step: 1.0,
                                unit: "px",
                                zero: Some(NONE),
                                fills: false,
                                corners: None,
                                clock: false,
                            }),
                            get: |c| Value::Number(c.border_light.glow),
                        },
                        Row {
                            path: "border_light.speed",
                            about: "",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.speed = v.number(),
                            label: "Speed",
                            control: slider(50.0, 3000.0, 50.0, "px/s"),
                            get: |c| Value::Number(c.border_light.speed),
                        },
                        Row {
                            path: "border_light.clockwise",
                            about: "",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.clockwise = *v == Value::Bool(true),
                            label: "Clockwise",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.border_light.clockwise),
                        },
                        Row {
                            path: "border_light.fps",
                            about: "They draw for as long as they run: fewer frames cost less.",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.fps = v.number(),
                            label: "Frame Rate",
                            control: slider(10.0, 160.0, 5.0, "fps"),
                            get: |c| Value::Number(c.border_light.fps),
                        },
                        Row {
                            path: "border_light.on_battery",
                            about: "They stand still on battery otherwise.",
                            when: Some(|c| c.border_light.lights() > 0),
                            set: |c, v| c.border_light.on_battery = *v == Value::Bool(true),
                            label: "On Battery",
                            control: Control::Toggle,
                            get: |c| Value::Bool(c.border_light.on_battery),
                        },
                    ],
                },
            ],
        },
        Part {
            name: "Icons",
            widget: None,
            groups: &[Group {
                title: "Look",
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
                            clock: false,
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
            }],
        },
        Part {
            name: "Badges",
            widget: None,
            groups: &[
                Group {
                    title: "Look",
                    rows: &[
                        Row {
                            path: "icons.badge_corner",
                            about: "",
                            when: None,
                            set: |c, v| {
                                c.icons.badge_corner = match v.text() {
                                    "top_left" => config::BadgeCorner::TopLeft,
                                    "top_right" => config::BadgeCorner::TopRight,
                                    "bottom_left" => config::BadgeCorner::BottomLeft,
                                    _ => config::BadgeCorner::BottomRight,
                                }
                            },
                            label: "Corner",
                            control: Control::Choice(BADGE_CORNERS),
                            get: |c| {
                                Value::Text(
                                    match c.icons.badge_corner {
                                        config::BadgeCorner::TopLeft => "top_left",
                                        config::BadgeCorner::TopRight => "top_right",
                                        config::BadgeCorner::BottomLeft => "bottom_left",
                                        config::BadgeCorner::BottomRight => "bottom_right",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "icons.badge_style",
                            about: "",
                            when: None,
                            set: |c, v| {
                                c.icons.badge_style = match v.text() {
                                    "outlined" => config::BadgeStyle::Outlined,
                                    "symbol" => config::BadgeStyle::Symbol,
                                    _ => config::BadgeStyle::Filled,
                                }
                            },
                            label: "Style",
                            control: Control::Choice(BADGE_STYLES),
                            get: |c| {
                                Value::Text(
                                    match c.icons.badge_style {
                                        config::BadgeStyle::Filled => "filled",
                                        config::BadgeStyle::Outlined => "outlined",
                                        config::BadgeStyle::Symbol => "symbol",
                                    }
                                    .into(),
                                )
                            },
                        },
                        Row {
                            path: "icons.badge_outline",
                            about: "",
                            when: Some(|c| c.icons.badge_style == config::BadgeStyle::Outlined),
                            set: |c, v| c.icons.badge_outline = v.number(),
                            label: "Outline",
                            control: slider(0.5, 3.0, 0.1, "px"),
                            get: |c| Value::Number(c.icons.badge_outline),
                        },
                        Row {
                            path: "icons.badge_roundness",
                            about: "",
                            when: None,
                            set: |c, v| c.icons.badge_roundness = v.number(),
                            label: "Roundness",
                            control: slider(0.0, 1.0, 0.05, ""),
                            get: |c| Value::Number(c.icons.badge_roundness),
                        },
                        Row {
                            path: "icons.badge_size",
                            about: "",
                            when: None,
                            set: |c, v| c.icons.badge_size = v.number(),
                            label: "Scale",
                            control: slider(0.3, 0.7, 0.05, "×"),
                            get: |c| Value::Number(c.icons.badge_size),
                        },
                        Row {
                            path: "icons.badge_border",
                            about: "The bar's colour round each badge, where the icon's lines stop short of it.",
                            when: None,
                            set: |c, v| c.icons.badge_border = v.number(),
                            label: "Ring",
                            control: slider(0.0, 3.0, 0.1, "px"),
                            get: |c| Value::Number(c.icons.badge_border),
                        },
                        Row {
                            path: "icons.badge_offset",
                            about: "Past the icon's corner; below 0, onto it.",
                            when: None,
                            set: |c, v| c.icons.badge_offset = v.number(),
                            label: "Offset",
                            control: slider(-3.0, 6.0, 0.5, "px"),
                            get: |c| Value::Number(c.icons.badge_offset),
                        },
                    ],
                },
                Group {
                    title: "Colours",
                    rows: &[
                        Row {
                            path: "icons.badge_colors.vpn",
                            about: "On the network, while a VPN or Tailscale's exit node carries your traffic.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.vpn = config::parse_paint(v.text()).unwrap_or(colors.vpn);
                            },
                            label: "VPN Shield",
                            control: Control::Badge(icon_badge::Kind::Vpn),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.vpn)),
                        },
                        Row {
                            path: "icons.badge_colors.tailnet",
                            about: "On the network, while Tailscale is up.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.tailnet =
                                    config::parse_paint(v.text()).unwrap_or(colors.tailnet);
                            },
                            label: "Tailscale Mark",
                            control: Control::Badge(icon_badge::Kind::Tailnet),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.tailnet)),
                        },
                        Row {
                            path: "icons.badge_colors.device",
                            about: "On Bluetooth's rune, for each device connected.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.device =
                                    config::parse_paint(v.text()).unwrap_or(colors.device);
                            },
                            label: "Device",
                            control: Control::Badge(icon_badge::Kind::Device),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.device)),
                        },
                        Row {
                            path: "icons.badge_colors.news",
                            about: "On the updates' box, while Arch's news has an item unread.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.news = config::parse_paint(v.text()).unwrap_or(colors.news);
                            },
                            label: "News Dot",
                            control: Control::Badge(icon_badge::Kind::News),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.news)),
                        },
                        Row {
                            path: "icons.badge_colors.unseen",
                            about: "On the bell, how many notifications you haven't seen.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.unseen =
                                    config::parse_paint(v.text()).unwrap_or(colors.unseen);
                            },
                            label: "Unseen Count",
                            control: Control::Badge(icon_badge::Kind::Unseen),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.unseen)),
                        },
                        Row {
                            path: "icons.badge_colors.power_under",
                            about: "On the GPU's card, while its power limit is under its default.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.power_under =
                                    config::parse_paint(v.text()).unwrap_or(colors.power_under);
                            },
                            label: "Power Limit Lowered",
                            control: Control::Badge(icon_badge::Kind::PowerUnder),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.power_under))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.power_over",
                            about: "On the GPU's card, while its power limit is over its default.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.power_over =
                                    config::parse_paint(v.text()).unwrap_or(colors.power_over);
                            },
                            label: "Power Limit Raised",
                            control: Control::Badge(icon_badge::Kind::PowerOver),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.power_over))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.awake",
                            about: "On the power symbol, while tonish keeps the machine awake.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.awake =
                                    config::parse_paint(v.text()).unwrap_or(colors.awake);
                            },
                            label: "Staying Awake",
                            control: Control::Badge(icon_badge::Kind::Awake),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.awake)),
                        },
                        Row {
                            path: "icons.badge_colors.battery_charging",
                            about: "On the battery, while it charges.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.battery_charging = config::parse_paint(v.text())
                                    .unwrap_or(colors.battery_charging);
                            },
                            label: "Charging",
                            control: Control::Badge(icon_badge::Kind::BatteryCharging),
                            get: |c| {
                                Value::Text(config::paint_text(
                                    c.icons.badge_colors.battery_charging,
                                ))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.battery_low",
                            about: "On the battery, while it is below its alert level and off the mains.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.battery_low =
                                    config::parse_paint(v.text()).unwrap_or(colors.battery_low);
                            },
                            label: "Battery Low",
                            control: Control::Badge(icon_badge::Kind::BatteryLow),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.battery_low))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.battery_full",
                            about: "On the battery, when it is full on the mains.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.battery_full =
                                    config::parse_paint(v.text()).unwrap_or(colors.battery_full);
                            },
                            label: "Battery Full",
                            control: Control::Badge(icon_badge::Kind::BatteryFull),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.battery_full))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.battery_held",
                            about: "On the battery, while the charge limit holds it.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.battery_held =
                                    config::parse_paint(v.text()).unwrap_or(colors.battery_held);
                            },
                            label: "Charge Held",
                            control: Control::Badge(icon_badge::Kind::BatteryHeld),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.battery_held))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.synced",
                            about: "On Nextcloud's logo in the tray, when it is synced.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.synced =
                                    config::parse_paint(v.text()).unwrap_or(colors.synced);
                            },
                            label: "Synced",
                            control: Control::Badge(icon_badge::Kind::Synced),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.synced)),
                        },
                        Row {
                            path: "icons.badge_colors.syncing",
                            about: "On Nextcloud's logo in the tray, while it syncs.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.syncing =
                                    config::parse_paint(v.text()).unwrap_or(colors.syncing);
                            },
                            label: "Syncing",
                            control: Control::Badge(icon_badge::Kind::Syncing),
                            get: |c| Value::Text(config::paint_text(c.icons.badge_colors.syncing)),
                        },
                        Row {
                            path: "icons.badge_colors.sync_held",
                            about: "On Nextcloud's logo in the tray, while its sync is paused or offline.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.sync_held =
                                    config::parse_paint(v.text()).unwrap_or(colors.sync_held);
                            },
                            label: "Sync Paused",
                            control: Control::Badge(icon_badge::Kind::SyncHeld),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.sync_held))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.sync_warning",
                            about: "On Nextcloud's logo in the tray, at a warning of its sync.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.sync_warning =
                                    config::parse_paint(v.text()).unwrap_or(colors.sync_warning);
                            },
                            label: "Sync Warning",
                            control: Control::Badge(icon_badge::Kind::SyncWarning),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.sync_warning))
                            },
                        },
                        Row {
                            path: "icons.badge_colors.sync_error",
                            about: "On Nextcloud's logo in the tray, at an error of its sync.",
                            when: None,
                            set: |c, v| {
                                let colors = &mut c.icons.badge_colors;
                                colors.sync_error =
                                    config::parse_paint(v.text()).unwrap_or(colors.sync_error);
                            },
                            label: "Sync Error",
                            control: Control::Badge(icon_badge::Kind::SyncError),
                            get: |c| {
                                Value::Text(config::paint_text(c.icons.badge_colors.sync_error))
                            },
                        },
                    ],
                },
            ],
        },
    ],
};
