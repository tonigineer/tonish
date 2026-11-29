//! The power menu's settings, which a click on it on the Bar page shows.
//! Its entries have no row: they are a list of names in an order, which no
//! control here takes, and the settings file sets them.

use super::super::pages::{Control, Row, Slider, rule};
use crate::changes::Value;

/// What a command's field shows: the command, or what runs without one.
fn lock(t: &str) -> Result<String, String> {
    Ok(match t.trim() {
        "" => "logind locks the session".into(),
        command => command.into(),
    })
}

fn logout(t: &str) -> Result<String, String> {
    Ok(match t.trim() {
        "" => "Hyprland ends, or else logind ends the session".into(),
        command => command.into(),
    })
}

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("power.~bar", "Bar"),
    Row {
        path: "power.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.power.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.power.capsule),
    },
    rule("power.~menu", "Menu"),
    Row {
        path: "power.countdown",
        about: "How many seconds every entry counts down once picked before it runs, a line under its row filling and its key's cap showing the seconds left. Its key or Enter again runs it at once; a click on its row, Stop or Escape stops it. 0 runs them at once.",
        set: |c, v| c.power.countdown = v.number(),
        label: "Countdown",
        control: Control::Slider(Slider {
            min: 0.0,
            max: 60.0,
            step: 1.0,
            unit: "s",
            zero: Some("Off"),
            fills: false,
            corners: None,
        }),
        get: |c| Value::Number(c.power.countdown),
    },
    Row {
        path: "power.idle",
        about: "How many seconds the menu stays open without a key and with the pointer off it, before it closes. The time starts again at each key and as the pointer leaves the menu; while the pointer rests on it, or an entry counts down, it stays. 0 keeps it open until a click outside it, Escape or an entry.",
        set: |c, v| c.power.idle = v.number(),
        label: "Idle",
        control: Control::Slider(Slider {
            min: 0.0,
            max: 60.0,
            step: 1.0,
            unit: "s",
            zero: Some("Off"),
            fills: false,
            corners: None,
        }),
        get: |c| Value::Number(c.power.idle),
    },
    Row {
        path: "power.lock",
        about: "A command that locks the screen, which sh runs, such as hyprlock. Blank asks logind to lock the session, which only a locker that listens to logind does, as hypridle's lock_cmd does. Enter sets it, Escape leaves it as it was.",
        set: |c, v| c.power.lock = v.text().into(),
        label: "Lock",
        control: Control::Text(lock),
        get: |c| Value::Text(c.power.lock.clone()),
    },
    Row {
        path: "power.logout",
        about: "A command that logs out, which sh runs. Blank ends Hyprland where it runs, and else asks logind to end the session. Enter sets it, Escape leaves it as it was.",
        set: |c, v| c.power.logout = v.text().into(),
        label: "Log out",
        control: Control::Text(logout),
        get: |c| Value::Text(c.power.logout.clone()),
    },
];
