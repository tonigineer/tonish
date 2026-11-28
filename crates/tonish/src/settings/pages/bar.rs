//! The Bar page: the bar's layout and shape, the widgets' capsules, the
//! icons, and each of the bar's parts with its widgets.

use super::*;

const ORIENTATIONS: &[(&str, &str)] = &[("Horizontal", "horizontal"), ("Vertical", "vertical")];

/// A radius's slider, in whole pixels.
const SLIDER_PX: Slider = Slider {
    min: 0.0,
    max: 40.0,
    step: 1.0,
    unit: "px",
    zero: None,
    fills: false,
    corners: None,
};

/// The widgets there are that no part of the bar holds.
fn unused(c: &Config) -> Vec<String> {
    let on = c.widgets.parts();
    (crate::widgets::KINDS.map(|k| k.name).into_iter())
        .filter(|w| !on.iter().any(|part| part.iter().any(|n| n == w)))
        .map(String::from)
        .collect()
}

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

const APPEARANCE: Tab = Tab {
    name: "Appearance",
    groups: &[
        Group {
            title: "Layout",
            rows: &[
                Row {
                    path: "bar.orientation",
                    about: "Horizontal puts the bar along the top of every monitor, vertical down its left side. Panels open out of the bar's far side, and windows keep clear of it.",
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
                    about: "How deep the bar is from its edge, in pixels. Windows keep clear of it and of its gap, and the logo and the clock sit in its middle.",
                    set: |c, v| c.bar.thickness = v.number(),
                    label: "Thickness",
                    control: slider(10.0, 40.0, 1.0, "px"),
                    get: |c| Value::Number(c.bar.thickness),
                },
                Row {
                    path: "bar.length",
                    about: "How long the bar is along its edge. Full spans the monitor; a shorter bar sits in the middle of its edge, and is never shorter than a twentieth of the monitor. A panel longer than the bar hangs from its middle, and the bar stretches to it while it is open.",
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
                    }),
                    get: |c| Value::Number(c.bar.length),
                },
                Row {
                    path: "bar.gap",
                    about: "How far the bar keeps from its edge, in pixels. With a gap, the bar floats inside the frame, if there is one, rounded at all four corners, and its inverse radius does nothing.",
                    set: |c, v| c.bar.gap = v.number(),
                    label: "Gap",
                    control: slider(0.0, 32.0, 1.0, "px"),
                    get: |c| Value::Number(c.bar.gap),
                },
            ],
        },
        Group {
            title: "Shape",
            rows: &[
                Row {
                    path: "bar.radius",
                    about: "How round the bar's corners are, up to half its thickness, and which of them: a click on a corner of the small bar before the slider rounds it or squares it, and the slider sets the radius of the round ones. In config.luau each corner can have a radius of its own.",
                    set: |c, v| c.bar.radius = round_corners(c.bar.radius, v.number()),
                    label: "Corners",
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
                    about: "For a bar shorter than the monitor and without a gap: the radius of the concave curves where its ends flow out into its edge, or into the frame, so that the bar reads as part of what it hangs from. 0 rounds those corners like the others.",
                    set: |c, v| c.bar.inverse_radius = v.number(),
                    label: "Inverse Radius",
                    control: slider(0.0, 40.0, 1.0, "px"),
                    get: |c| Value::Number(c.bar.inverse_radius),
                },
            ],
        },
        Group {
            title: "Capsules",
            rows: &[
                Row {
                    path: "widgets.capsule.show",
                    about: "A rounded box round every widget on the bar, with a line round it. A widget's own Capsule setting gives one to it alone.",
                    set: |c, v| c.widgets.capsule.show = *v == Value::Bool(true),
                    label: "Capsules",
                    control: Control::Toggle,
                    get: |c| Value::Bool(c.widgets.capsule.show),
                },
                Row {
                    path: "widgets.capsule.border",
                    about: "How wide the line round each capsule is, in pixels. 0 leaves it out.",
                    set: |c, v| c.widgets.capsule.border = v.number(),
                    label: "Border",
                    control: slider(0.0, 4.0, 0.5, "px"),
                    get: |c| Value::Number(c.widgets.capsule.border),
                },
                Row {
                    path: "widgets.capsule.radius",
                    about: "How round a capsule's corners are, in pixels: as round as it is high at most.",
                    set: |c, v| c.widgets.capsule.radius = v.number(),
                    label: "Radius",
                    control: slider(0.0, 20.0, 1.0, "px"),
                    get: |c| Value::Number(c.widgets.capsule.radius),
                },
                Row {
                    path: "widgets.capsule.padding",
                    about: "The room between a widget and its capsule on every side, in pixels, as far as the bar's thickness leaves room.",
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
                    about: "How the system's and the GPU's meters look, sized from the icons beside them. Slim is a pill three of their lines thick, and Rail a line as thin as theirs with the reading over it a little bolder. Duotone is an outline in their line, filled faintly as the Duotone icons are, and Broken that outline without the fill, stopping short at its far end. Ring is an arc round the picture, filled clockwise from the bottom; with a label of text, it is Slim. Each widget's Meter setting says where its meter goes.",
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
                    about: "The colour of a meter's reading. Accent takes the scheme's accent for the CPU and the GPU, and its second colour for the memory; the others colour both alike. From a widget's alert share, it is the scheme's alert colour.",
                    set: |c, v| c.widgets.meter_color = v.text().into(),
                    label: "Colour",
                    control: Control::Choice(METER_COLORS),
                    get: |c| Value::Text(c.widgets.meter_color.clone()),
                },
            ],
        },
    ],
};

/// The icons' colours offered here: the text's at two strengths, and two
/// of the scheme's. The file takes any role or hex, as `os.color` does.
const ICON_COLORS: &[(&str, &str)] = &[
    ("Text", "text"),
    ("Dimmed", "dimmed"),
    ("Accent", "accent"),
    ("Second", "second"),
];

const ICONS: Tab = Tab {
    name: "Icons",
    groups: &[
        Group {
            title: "Drawing",
            rows: &[
                Row {
                    path: "icons.set",
                    about: "Who draws tonish's icons, on the bar, on the panels and on their buttons: tonish itself, or one of eight open sets, each in a hand of its own. Where a set lacks an icon, tonish makes one from the set's others, or uses its own.",
                    set: |c, v| Kind::IconSet.set(c, v),
                    label: "Set",
                    control: Control::Picker(Kind::IconSet),
                    get: |c| Kind::IconSet.value(c),
                },
                Row {
                    path: "icons.style",
                    about: "How tonish's own icons look: lines of four weights, a line over a fill, solid shapes, or a line with a glow in the accent. A set keeps its own drawing, but takes the glow unless it keeps its own colours.",
                    set: |c, v| Kind::Icons.set(c, v),
                    label: "Style",
                    control: Control::Picker(Kind::Icons),
                    get: |c| Kind::Icons.value(c),
                },
            ],
        },
        Group {
            title: "Size and colour",
            rows: &[
                Row {
                    path: "icons.size",
                    about: "The box the icons on the bar fit, in pixels, and the distribution's logo with them; the workspaces keep sizes of their own. Text makes it as large as the bar's text, and follows the font's size. On a bar too thin for it, the widgets shrink to fit.",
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
                    about: "The colour the icons on the bar take at rest: the text's, the text's but fainter, or one from the colour scheme. A muted speaker, a connected device, updates waiting and the workspaces keep their own, and Fluent Emoji and Kameleon keep theirs.",
                    set: |c, v| c.icons.color = v.text().into(),
                    label: "Colour",
                    control: Control::Choice(ICON_COLORS),
                    get: |c| Value::Text(c.icons.color.clone()),
                },
                Row {
                    path: "icons.badge_size",
                    about: "How large the badges on the corners of the icons on the bar are, as a share of their icon: an app that plays on the speaker, a connected device on Bluetooth, the VPN and Tailscale on the network, the power limit on the GPU, unread news on the updates, the count of unseen notifications on the bell and the cup on the power symbol while tonish keeps the machine awake.",
                    set: |c, v| c.icons.badge_size = v.number(),
                    label: "Badge Size",
                    control: slider(0.3, 0.7, 0.05, "×"),
                    get: |c| Value::Number(c.icons.badge_size),
                },
                Row {
                    path: "icons.badge_border",
                    about: "How thick the ring of the bar's colour round each badge is, in pixels, which keeps the icon's lines apart from it. 0 leaves it out, and the badge lies straight on its icon.",
                    set: |c, v| c.icons.badge_border = v.number(),
                    label: "Badge Ring",
                    control: slider(0.0, 3.0, 0.1, "px"),
                    get: |c| Value::Number(c.icons.badge_border),
                },
            ],
        },
        Group {
            title: "Badge Colours",
            rows: &[
                Row {
                    path: "icons.badge_colors.vpn",
                    about: "The colour of the shield on the network while a VPN carries the traffic: the scheme's good colour first, which a click goes back to, then a button that opens colours to pick its own from.",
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
                    about: "The colour of Tailscale's mark on the network while Tailscale is up, as the VPN's, from the scheme's second colour.",
                    set: |c, v| {
                        let colors = &mut c.icons.badge_colors;
                        colors.tailnet = config::parse_paint(v.text()).unwrap_or(colors.tailnet);
                    },
                    label: "Tailscale",
                    control: Control::Paint("second"),
                    get: |c| Value::Text(config::paint_text(c.icons.badge_colors.tailnet)),
                },
                Row {
                    path: "icons.badge_colors.device",
                    about: "The colour of each device connected over Bluetooth, on its rune, as the VPN's, from the scheme's accent.",
                    set: |c, v| {
                        let colors = &mut c.icons.badge_colors;
                        colors.device = config::parse_paint(v.text()).unwrap_or(colors.device);
                    },
                    label: "Device",
                    control: Control::Paint("accent"),
                    get: |c| Value::Text(config::paint_text(c.icons.badge_colors.device)),
                },
                Row {
                    path: "icons.badge_colors.news",
                    about: "The colour of the dot on the updates' box while some news is unread, as the VPN's, from the scheme's alert colour.",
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
                    about: "The colour of the count of unseen notifications on the bell, as the VPN's, from the scheme's bad colour. Under Do not disturb, it fades toward the bar's colour.",
                    set: |c, v| {
                        let colors = &mut c.icons.badge_colors;
                        colors.unseen = config::parse_paint(v.text()).unwrap_or(colors.unseen);
                    },
                    label: "Notifications",
                    control: Control::Paint("bad"),
                    get: |c| Value::Text(config::paint_text(c.icons.badge_colors.unseen)),
                },
                Row {
                    path: "icons.badge_colors.power_under",
                    about: "The colour of the bolt on the GPU's chip while its power limit is set under its default, as the VPN's, from the scheme's alert colour.",
                    set: |c, v| {
                        let colors = &mut c.icons.badge_colors;
                        colors.power_under =
                            config::parse_paint(v.text()).unwrap_or(colors.power_under);
                    },
                    label: "Power Limit Under",
                    control: Control::Paint("alert"),
                    get: |c| Value::Text(config::paint_text(c.icons.badge_colors.power_under)),
                },
                Row {
                    path: "icons.badge_colors.power_over",
                    about: "The colour of the bolt on the GPU's chip while its power limit is set over its default, as the VPN's, from the scheme's bad colour.",
                    set: |c, v| {
                        let colors = &mut c.icons.badge_colors;
                        colors.power_over =
                            config::parse_paint(v.text()).unwrap_or(colors.power_over);
                    },
                    label: "Power Limit Over",
                    control: Control::Paint("bad"),
                    get: |c| Value::Text(config::paint_text(c.icons.badge_colors.power_over)),
                },
                Row {
                    path: "icons.badge_colors.awake",
                    about: "The colour of the cup on the power symbol while tonish keeps the machine awake, as the VPN's, from the scheme's alert colour.",
                    set: |c, v| {
                        let colors = &mut c.icons.badge_colors;
                        colors.awake = config::parse_paint(v.text()).unwrap_or(colors.awake);
                    },
                    label: "Staying Awake",
                    control: Control::Paint("alert"),
                    get: |c| Value::Text(config::paint_text(c.icons.badge_colors.awake)),
                },
            ],
        },
    ],
};

pub(in crate::settings) const PAGE: Page = Page {
    name: "Bar",
    tabs: &[
        APPEARANCE,
        ICONS,
        Tab {
            name: "Left",
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets.left",
                    about: "The widgets at the bar's start, its top on a bar down a side, in order. A click on one shows its settings below it; drag one along here, or to another part of the bar.",
                    set: |c, v| c.widgets.left = v.list().to_vec(),
                    label: "",
                    control: Control::Widgets(0),
                    get: |c| Value::List(c.widgets.left.clone()),
                }],
            }],
        },
        Tab {
            name: "Center",
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets.center",
                    about: "The widgets round the bar's middle, in order. A click on one shows its settings below it; drag one along here, or to another part of the bar.",
                    set: |c, v| c.widgets.center = v.list().to_vec(),
                    label: "",
                    control: Control::Widgets(1),
                    get: |c| Value::List(c.widgets.center.clone()),
                }],
            }],
        },
        Tab {
            name: "Right",
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets.right",
                    about: "The widgets toward the bar's end, its bottom on a bar down a side, in order. A click on one shows its settings below it; drag one along here, or to another part of the bar.",
                    set: |c, v| c.widgets.right = v.list().to_vec(),
                    label: "",
                    control: Control::Widgets(2),
                    get: |c| Value::List(c.widgets.right.clone()),
                }],
            }],
        },
        Tab {
            name: "Unused",
            groups: &[Group {
                title: "Widgets",
                rows: &[Row {
                    path: "widgets",
                    about: "The widgets on no part of the bar. Drag one into a part to put it on the bar, or one from a part here to take it off.",
                    set: |_, _| {},
                    label: "",
                    control: Control::Widgets(3),
                    get: |c| Value::List(unused(c)),
                }],
            }],
        },
    ],
};

/// The page as it shows: the bar's three parts side by side as one bar,
/// with the widgets on none in a tray above it, where a widget is dragged
/// from part to part, and the settings of the one clicked below them.
pub(in crate::settings) const SHOWN: Page = Page {
    name: "Bar",
    tabs: &[
        APPEARANCE,
        ICONS,
        Tab {
            name: "Widgets",
            groups: &[Group {
                title: "On the bar",
                rows: &[Row {
                    path: "widgets",
                    about: "Drag a widget along the bar, from one part to another, or up into the tray beside this to take it off; one from the tray onto the bar puts it on. A click on one shows its settings below.",
                    set: |_, _| {},
                    label: "",
                    control: Control::Strip,
                    get: |c| Value::List(unused(c)),
                }],
            }],
        },
    ],
};
