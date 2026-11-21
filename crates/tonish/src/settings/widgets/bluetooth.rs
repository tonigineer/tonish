//! Bluetooth's settings, which a click on it on the Bar page shows.

use super::super::pages::{Control, Row, rule};
use crate::changes::Value;

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("bluetooth.~bar", "Bar"),
    Row {
        path: "bluetooth.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.bluetooth.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.bluetooth.capsule),
    },
    Row {
        path: "bluetooth.label",
        about: "The connected device's name after the rune on a bar along the top or the bottom.",
        set: |c, v| c.bluetooth.label = *v == Value::Bool(true),
        label: "Name",
        control: Control::Toggle,
        get: |c| Value::Bool(c.bluetooth.label),
    },
];
