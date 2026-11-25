//! The network's settings, which a click on it on the Bar page shows.

use super::super::pages::{Control, Row, rule};
use crate::changes::Value;

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("network.~bar", "Bar"),
    Row {
        path: "network.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.network.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.network.capsule),
    },
    Row {
        path: "network.label",
        about: "The connection's name after its picture on a bar along the top or the bottom, or the wireless network's.",
        set: |c, v| c.network.label = *v == Value::Bool(true),
        label: "Name",
        control: Control::Toggle,
        get: |c| Value::Bool(c.network.label),
    },
    Row {
        path: "network.signal",
        about: "The Wi-Fi network's signal in dBm after its picture on a bar along the top or the bottom, such as -56 dBm: the nearer 0, the stronger. It is read from the kernel every 5 seconds while on Wi-Fi.",
        set: |c, v| c.network.signal = *v == Value::Bool(true),
        label: "Signal",
        control: Control::Toggle,
        get: |c| Value::Bool(c.network.signal),
    },
];
