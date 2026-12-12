//! The power menu's part of the Power area. Its entries have no row: they
//! are a list of names in an order, which no control here takes, and the
//! settings file sets them.

use super::super::areas::{Control, Group, Row, Slider, group, place};
use super::look::look_group;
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

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("power.~place", "power"),
            Row {
                path: "power.capsule",
                about: "",
                when: None,
                set: |c, v| c.power.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.power.capsule),
            },
        ],
    },
    look_group!(power, without hover),
    Group {
        title: group::PANEL,
        rows: &[
            Row {
                path: "power.countdown",
                about: "Before an entry runs. Escape stops it.",
                when: None,
                set: |c, v| c.power.countdown = v.number(),
                label: "Counts Down",
                control: Control::Slider(Slider {
                    min: 0.0,
                    max: 60.0,
                    step: 1.0,
                    unit: "s",
                    zero: Some("Off"),
                    fills: false,
                    corners: None,
                    clock: false,
                }),
                get: |c| Value::Number(c.power.countdown),
            },
            Row {
                path: "power.idle",
                about: "Without a key, and with the pointer off the menu.",
                when: None,
                set: |c, v| c.power.idle = v.number(),
                label: "Closes After",
                control: Control::Slider(Slider {
                    min: 0.0,
                    max: 60.0,
                    step: 1.0,
                    unit: "s",
                    zero: Some("Off"),
                    fills: false,
                    corners: None,
                    clock: false,
                }),
                get: |c| Value::Number(c.power.idle),
            },
            Row {
                path: "power.lock",
                about: "A command, such as hyprlock. Blank asks logind.",
                when: None,
                set: |c, v| c.power.lock = v.text().into(),
                label: "Lock",
                control: Control::Text(lock),
                get: |c| Value::Text(c.power.lock.clone()),
            },
            Row {
                path: "power.logout",
                about: "A command. Blank ends Hyprland, or asks logind.",
                when: None,
                set: |c, v| c.power.logout = v.text().into(),
                label: "Log out",
                control: Control::Text(logout),
                get: |c| Value::Text(c.power.logout.clone()),
            },
        ],
    },
];
