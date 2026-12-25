//! The Appearance area: the colours and the text, the icons with their
//! badges, and how this window's own controls look.

use super::*;
use crate::config::SettingsWindow;
use crate::icons::symbols::Symbol;
use crate::widgets::icon_badge;

const MODES: &[(&str, &str)] = &[("Auto", "auto"), ("Light", "light"), ("Dark", "dark")];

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

const WINDOW: &[(&str, &str)] = &[
    ("Maximized", "maximized"),
    ("Fullscreen", "fullscreen"),
    ("Normal", "normal"),
];

/// Side `$s`'s override of each of the scheme's colours, as rows, the light
/// side's where `$light`, and the line under them that adds one.
macro_rules! overrides {
    ($s:ident, $light:expr) => {
        overrides!(@rows $s, $light,
            accent Accent "Accent" "",
            second Second "Second" "",
            alert Alert "Alert" "",
            good Good "Good" "",
            bad Bad "Bad" "",
            text Text "Text" "",
            surface Surface "Surface" "The background of the bar, the frame and every panel.",
            raised Raised "Raised" "",
            shadow Shadow "Shadow" "",
            outline Outline "Outline" ""
        )
    };
    (@rows $s:ident, $light:expr, $($field:ident $role:ident $label:literal $about:literal),*) => {
        &[$(Row {
            path: concat!("theme.overrides.", stringify!($s), ".", stringify!($field)),
            about: $about,
            when: None,
            set: |c, v| {
                let side = &mut c.theme.overrides.$s;
                side.$field = config::parse_paint(v.text()).unwrap_or(side.$field);
            },
            label: $label,
            control: Control::Override {
                light: $light,
                role: config::Role::$role,
            },
            get: |c| Value::Text(config::paint_text(c.theme.overrides.$s.$field)),
        }),*, Row {
            path: concat!("theme.overrides.", stringify!($s), ".~add"),
            about: "",
            when: None,
            set: |_, _| {},
            label: "",
            control: Control::AddOverride { light: $light },
            get: |_| Value::Text(String::new()),
        }]
    };
}

/// Whether the layout leaves out `row`, one of the overrides' rows, with
/// `config`: the other side's while the mode shows one; an override that
/// follows the scheme, unless its sheet of colours is open, `painting`,
/// since Add override has just added it; and Add override once its side
/// overrides every colour. Auto shows both sides, since the side the
/// desktop prefers isn't in the settings the rows are laid out by.
pub(in crate::settings) fn override_left_out(
    row: &Row,
    config: &Config,
    painting: Option<&str>,
) -> bool {
    let set = |light: bool, role: config::Role| {
        config.theme.overrides.side(light).get(role) != config::Paint::Scheme
    };
    let (light, shows) = match row.control {
        Control::Override { light, role } => {
            (light, set(light, role) || painting == Some(row.path))
        }
        Control::AddOverride { light } => {
            (light, config::Role::ALL.iter().any(|&r| !set(light, r)))
        }
        _ => return false,
    };
    let other_side = match config.theme.mode {
        config::Mode::Auto => false,
        config::Mode::Light => !light,
        config::Mode::Dark => light,
    };
    other_side || !shows
}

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
                        Row {
                            path: "theme.wallpaper",
                            about: "In the pictures of the desktop here, a JPEG or a PNG. Blank for your wallpaper program's.",
                            when: None,
                            set: |c, v| c.theme.wallpaper = v.text().into(),
                            label: "Wallpaper",
                            control: Control::Path(
                                crate::wallpaper::shows,
                                crate::chooser::Choose::Picture,
                            ),
                            get: |c| Value::Text(c.theme.wallpaper.clone()),
                        },
                    ],
                },
                Group {
                    title: "Dark Overrides",
                    rows: overrides!(dark, false),
                },
                Group {
                    title: "Light Overrides",
                    rows: overrides!(light, true),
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
                    rows: &[
                        Row {
                            path: "border",
                            about: "Round the bar, the frame and every panel.",
                            when: None,
                            set: |c, v| c.border = v.number(),
                            label: "Border",
                            control: slider(0.0, 4.0, 0.5, "px"),
                            get: |c| Value::Number(c.border),
                        },
                        Row {
                            path: "border_color",
                            about: "",
                            when: None,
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
                },
                Group {
                    title: "Badges",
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
                            label: "Badge Scale",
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
                    ],
                },
            ],
        },
        Part {
            name: "Controls",
            widget: None,
            groups: &[
                Group {
                    title: "This window",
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
                },
            ],
        },
    ],
};
