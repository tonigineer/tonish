//! The tray's settings, which a click on it on the Bar page shows: how its
//! icons sit on the bar, which show and how, and what a click does.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;

const CLICKS: &[(&str, &str)] = &[("Activate", "activate"), ("Menu", "menu")];

fn hidden(t: &str) -> Result<String, String> {
    let names: Vec<&str> = t
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    Ok(match names.len() {
        0 => "every app shows".into(),
        1 => format!("hides {}", names[0]),
        n => format!("hides {n} apps"),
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
        path: "tray.size",
        about: "An icon's size across the bar.",
        set: |c, v| c.tray.size = v.number(),
        label: "Icon Size",
        control: slider(6.0, 24.0, 1.0, "px"),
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
        path: "tray.mono",
        about: "Every icon in the colour scheme's text colour, as a symbolic icon is, rather than in its own colours.",
        set: |c, v| c.tray.mono = *v == Value::Bool(true),
        label: "One Colour",
        control: Control::Toggle,
        get: |c| Value::Bool(c.tray.mono),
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
        about: "The apps whose icons stay off the bar, by the name their menu shows, apart by commas, such as Nextcloud, Steam.",
        set: |c, v| c.tray.hide = v.text().into(),
        label: "Hidden",
        control: Control::Text(hidden),
        get: |c| Value::Text(c.tray.hide.clone()),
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
