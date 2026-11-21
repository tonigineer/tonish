//! The updates' settings, which a click on them on the Bar page shows.

use super::super::pages::{Control, Row, rule};
use crate::changes::Value;

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("updates.~bar", "Bar"),
    Row {
        path: "updates.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.updates.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.updates.capsule),
    },
];
