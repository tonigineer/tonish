//! The tray's part of the Apps area: how its icons sit on the bar and
//! which show, its menus' panel, the apps under its chevron, and what a
//! click does.

use super::super::areas::{Control, Group, Row, Slider, group, place, slider};
use crate::changes::Value;
use crate::config::{Overflow, TrayLook};

const CLICKS: &[(&str, &str)] = &[("Activate", "activate"), ("Menu", "menu")];

const OPENS: &[(&str, &str)] = &[("Panel", "panel"), ("On the Bar", "bar")];

const LOOKS: &[(&str, &str)] = &[
    ("Logos", "logos"),
    ("Own Colours", "own"),
    ("One Colour", "mono"),
];

fn left_out(t: &str) -> Result<String, String> {
    let names: Vec<&str> = t
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    Ok(match names.len() {
        0 => "every app shows".into(),
        1 => format!("leaves {} out", names[0]),
        n => format!("leaves {n} apps out"),
    })
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("tray.~place", "tray"),
            Row {
                path: "tray.capsule",
                about: "",
                when: None,
                set: |c, v| c.tray.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.tray.capsule),
            },
            Row {
                path: "tray.look",
                about: "Logos draws each app's logo in the bar's icon style.",
                when: None,
                set: |c, v| {
                    c.tray.look = match v.text() {
                        "own" => TrayLook::Own,
                        "mono" => TrayLook::Mono,
                        _ => TrayLook::Logos,
                    }
                },
                label: "Icons",
                control: Control::Choice(LOOKS),
                get: |c| {
                    Value::Text(
                        match c.tray.look {
                            TrayLook::Logos => "logos",
                            TrayLook::Own => "own",
                            TrayLook::Mono => "mono",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "tray.size",
                about: "",
                when: None,
                set: |c, v| c.tray.size = v.number(),
                label: "Icon Size",
                control: Control::Slider(Slider {
                    min: 0.0,
                    max: 24.0,
                    step: 1.0,
                    unit: "px",
                    zero: Some("Icons"),
                    fills: false,
                    corners: None,
                }),
                get: |c| Value::Number(c.tray.size),
            },
            Row {
                path: "tray.gap",
                about: "",
                when: None,
                set: |c, v| c.tray.gap = v.number(),
                label: "Gap",
                control: slider(0.0, 24.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.gap),
            },
            Row {
                path: "tray.padding",
                about: "",
                when: None,
                set: |c, v| c.tray.padding = v.number(),
                label: "Padding",
                control: slider(0.0, 24.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.padding),
            },
            Row {
                path: "tray.passive",
                about: "Icons of apps with nothing to tell, which most trays leave out.",
                when: None,
                set: |c, v| c.tray.passive = *v == Value::Bool(true),
                label: "Resting Apps",
                control: Control::Toggle,
                get: |c| Value::Bool(c.tray.passive),
            },
            Row {
                path: "tray.hide",
                about: "Apps whose icons never show, by name, apart by commas.",
                when: None,
                set: |c, v| c.tray.hide = v.text().into(),
                label: "Left Out",
                control: Control::Text(left_out),
                get: |c| Value::Text(c.tray.hide.clone()),
            },
        ],
    },
    Group {
        title: group::PANEL,
        rows: &[
            Row {
                path: "tray.spacing",
                about: "Below 0, the entries sit closer than they are high.",
                when: None,
                set: |c, v| c.tray.spacing = v.number(),
                label: "Entry Spacing",
                control: slider(-12.0, 16.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.spacing),
            },
            Row {
                path: "tray.menu_width",
                about: "",
                when: None,
                set: |c, v| c.tray.menu_width = v.number(),
                label: "Width",
                control: slider(200.0, 400.0, 5.0, "px"),
                get: |c| Value::Number(c.tray.menu_width),
            },
            Row {
                path: "tray.menu_padding",
                about: "",
                when: None,
                set: |c, v| c.tray.menu_padding = v.number(),
                label: "Padding",
                control: slider(0.0, 16.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.menu_padding),
            },
        ],
    },
    Group {
        title: "Hidden Icons",
        rows: &[
            Row {
                path: "tray.overflow.opens",
                about: "",
                when: None,
                set: |c, v| {
                    c.tray.overflow.opens = match v.text() {
                        "bar" => Overflow::Bar,
                        _ => Overflow::Panel,
                    }
                },
                label: "Opens",
                control: Control::Choice(OPENS),
                get: |c| {
                    Value::Text(
                        match c.tray.overflow.opens {
                            Overflow::Panel => "panel",
                            Overflow::Bar => "bar",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "tray.overflow.chevron_gap",
                about: "",
                when: None,
                set: |c, v| c.tray.overflow.chevron_gap = v.number(),
                label: "Chevron Gap",
                control: slider(0.0, 24.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.overflow.chevron_gap),
            },
            Row {
                path: "tray.overflow.columns",
                about: "",
                when: Some(|c| c.tray.overflow.opens == Overflow::Panel),
                set: |c, v| c.tray.overflow.columns = v.number(),
                label: "Columns",
                control: slider(1.0, 8.0, 1.0, ""),
                get: |c| Value::Number(c.tray.overflow.columns),
            },
            Row {
                path: "tray.overflow.tile",
                about: "",
                when: Some(|c| c.tray.overflow.opens == Overflow::Panel),
                set: |c, v| c.tray.overflow.tile = v.number(),
                label: "Tile",
                control: slider(0.0, 16.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.overflow.tile),
            },
            Row {
                path: "tray.overflow.gap",
                about: "",
                when: Some(|c| c.tray.overflow.opens == Overflow::Panel),
                set: |c, v| c.tray.overflow.gap = v.number(),
                label: "Gap",
                control: slider(0.0, 16.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.overflow.gap),
            },
            Row {
                path: "tray.overflow.padding",
                about: "",
                when: Some(|c| c.tray.overflow.opens == Overflow::Panel),
                set: |c, v| c.tray.overflow.padding = v.number(),
                label: "Padding",
                control: slider(0.0, 24.0, 1.0, "px"),
                get: |c| Value::Number(c.tray.overflow.padding),
            },
        ],
    },
    Group {
        title: group::WHEEL_AND_CLICKS,
        rows: &[Row {
            path: "tray.click",
            about: "",
            when: None,
            set: |c, v| c.tray.click = v.text().into(),
            label: "Click",
            control: Control::Choice(CLICKS),
            get: |c| Value::Text(c.tray.click.clone()),
        }],
    },
];
