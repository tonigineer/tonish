//! The brightness's settings, which a click on it on the Bar page shows.

use super::super::pages::{Control, Row, rule, slider};
use crate::changes::Value;

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("brightness.~bar", "Bar"),
    Row {
        path: "brightness.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.brightness.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.brightness.capsule),
    },
    Row {
        path: "brightness.percent",
        about: "The level of the monitor the bar is on as a figure after the sun on the bar. Without it, the sun alone shows.",
        set: |c, v| c.brightness.percent = *v == Value::Bool(true),
        label: "Level Figure",
        control: Control::Toggle,
        get: |c| Value::Bool(c.brightness.percent),
    },
    rule("brightness.~clicks", "Wheel and Keys"),
    Row {
        path: "brightness.step",
        about: "How far a notch of the wheel over the sun on the bar, or over a monitor's row on the panel, turns that monitor, and how far tonish msg brightness up and down turn the focused one.",
        set: |c, v| c.brightness.step = v.number(),
        label: "Step",
        control: slider(1.0, 25.0, 1.0, "%"),
        get: |c| Value::Number(c.brightness.step),
    },
];
