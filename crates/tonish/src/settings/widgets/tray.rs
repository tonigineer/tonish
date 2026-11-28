//! The tray's settings, which a click on it on the Bar page shows: how its
//! icons sit on the bar, which show and how, the apps under its chevron and
//! the panel they open in, its menus, and what a click does.

use super::super::pages::{Control, Row, Slider, rule, slider};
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

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("tray.~bar", "Bar"),
    Row {
        path: "tray.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.tray.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.tray.capsule),
    },
    Row {
        path: "tray.look",
        about: "How each app's icon looks: its logo, drawn in the style, the set and the colour of the bar's other icons, or its first letter on a tile where tonish has no logo for it; the app's own icon, in its own colours; or that in the colour scheme's text colour.",
        set: |c, v| {
            c.tray.look = match v.text() {
                "own" => TrayLook::Own,
                "mono" => TrayLook::Mono,
                _ => TrayLook::Logos,
            }
        },
        label: "Look",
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
        about: "An icon's size across the bar. Icons makes it as large as the other icons on the bar, which the Icons settings size.",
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
        about: "The room between two icons.",
        set: |c, v| c.tray.gap = v.number(),
        label: "Gap",
        control: slider(0.0, 24.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.gap),
    },
    Row {
        path: "tray.padding",
        about: "The room at either end of the tray, inside its capsule where it has one.",
        set: |c, v| c.tray.padding = v.number(),
        label: "Padding",
        control: slider(0.0, 24.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.padding),
    },
    Row {
        path: "tray.passive",
        about: "The icons of apps that rest, with nothing to tell, which most trays leave out.",
        set: |c, v| c.tray.passive = *v == Value::Bool(true),
        label: "Resting Apps",
        control: Control::Toggle,
        get: |c| Value::Bool(c.tray.passive),
    },
    Row {
        path: "tray.hide",
        about: "The apps whose icons never show, not even under the chevron, by the name their menu shows, apart by commas, such as Nextcloud, Steam.",
        set: |c, v| c.tray.hide = v.text().into(),
        label: "Left Out",
        control: Control::Text(left_out),
        get: |c| Value::Text(c.tray.hide.clone()),
    },
    rule("tray.~hidden", "Hidden Icons"),
    Row {
        path: "tray.overflow.opens",
        about: "Where a click on the chevron shows the hidden icons: in a panel hanging from it, or on the bar beside it, sliding out and pushing the widgets beside the tray along. The switch at the top of an app's menu, or dragging its icon onto the chevron, hides an app there; the switch, or dragging it back onto the bar, brings it back.",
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
        about: "The room between the chevron the hidden icons wait under and the first icon after it.",
        set: |c, v| c.tray.overflow.chevron_gap = v.number(),
        label: "Chevron Gap",
        control: slider(0.0, 24.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.overflow.chevron_gap),
    },
    Row {
        path: "tray.overflow.columns",
        about: "How many icons a row of the hidden icons' panel holds before it starts another.",
        set: |c, v| c.tray.overflow.columns = v.number(),
        label: "Columns",
        control: slider(1.0, 8.0, 1.0, ""),
        get: |c| Value::Number(c.tray.overflow.columns),
    },
    Row {
        path: "tray.overflow.tile",
        about: "The room round each icon in the hidden icons' panel, which lights under the pointer.",
        set: |c, v| c.tray.overflow.tile = v.number(),
        label: "Tile",
        control: slider(0.0, 16.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.overflow.tile),
    },
    Row {
        path: "tray.overflow.gap",
        about: "The room between two tiles of the hidden icons' panel.",
        set: |c, v| c.tray.overflow.gap = v.number(),
        label: "Gap",
        control: slider(0.0, 16.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.overflow.gap),
    },
    Row {
        path: "tray.overflow.padding",
        about: "The room between the tiles of the hidden icons' panel and its edges.",
        set: |c, v| c.tray.overflow.padding = v.number(),
        label: "Padding",
        control: slider(0.0, 24.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.overflow.padding),
    },
    rule("tray.~panel", "Panel"),
    Row {
        path: "tray.spacing",
        about: "The room between two entries of an app's menu. Below 0, the entries sit closer than they are high.",
        set: |c, v| c.tray.spacing = v.number(),
        label: "Entry Spacing",
        control: slider(-12.0, 16.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.spacing),
    },
    Row {
        path: "tray.menu_width",
        about: "How wide an app's menu is.",
        set: |c, v| c.tray.menu_width = v.number(),
        label: "Width",
        control: slider(200.0, 400.0, 5.0, "px"),
        get: |c| Value::Number(c.tray.menu_width),
    },
    Row {
        path: "tray.menu_padding",
        about: "The room between an app's menu's entries and its edges.",
        set: |c, v| c.tray.menu_padding = v.number(),
        label: "Padding",
        control: slider(0.0, 16.0, 1.0, "px"),
        get: |c| Value::Number(c.tray.menu_padding),
    },
    rule("tray.~clicks", "Clicks and Wheel"),
    Row {
        path: "tray.click",
        about: "What a click on an icon does: activate the app, which mostly shows its window, or open its menu, as a right-click does. An app may ask for its menu either way.",
        set: |c, v| c.tray.click = v.text().into(),
        label: "Click",
        control: Control::Choice(CLICKS),
        get: |c| Value::Text(c.tray.click.clone()),
    },
];
