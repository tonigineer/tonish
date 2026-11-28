//! The clock's settings, which a click on the clock on the Bar page shows.

use super::super::pages::{Control, Row, rule};
use crate::changes::Value;
use crate::widgets::clock;

/// The time codes the clock's texts take most, as strftime has them.
pub(in crate::settings) const CODES: &[(&str, &str)] = &[
    ("%H", "hour"),
    ("%M", "minute"),
    ("%S", "second"),
    ("%-I", "hour of 12"),
    ("%p", "AM or PM"),
    ("%a", "weekday"),
    ("%A", "weekday, long"),
    ("%d", "day"),
    ("%-d", "day, short"),
    ("%b", "month"),
    ("%B", "month, long"),
    ("%m", "month, number"),
    ("%Y", "year"),
    ("%V", "week"),
];

/// The clock's settings, which a click on the clock on the Bar page shows.
pub(in crate::settings) const ROWS: &[Row] = &[
    rule("clock.~bar", "Bar"),
    Row {
        path: "clock.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.clock.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.clock.capsule),
    },
    Row {
        path: "clock.format",
        about: "What the clock on the bar shows: text with times in braces, each as strftime writes one, such as {:%H:%M} for 14:05 or {:%H:%M %a, %d. %b} for 14:05 Wed, 04. Nov. Enter sets it, Escape leaves it as it was.",
        set: |c, v| c.clock.format = v.text().into(),
        label: "Format",
        control: Control::Text(clock::shows),
        get: |c| Value::Text(c.clock.format.clone()),
    },
    Row {
        path: "clock.hover",
        about: "What a small card under the clock shows while the pointer rests on it, as on the bar, such as {:%A, %-d %B %Y}, or with nothing, none.",
        set: |c, v| c.clock.hover = v.text().into(),
        label: "Hover",
        control: Control::Text(clock::shows_hover),
        get: |c| Value::Text(c.clock.hover.clone()),
    },
    rule("clock.~panel", "Panel"),
    Row {
        path: "clock.panel",
        about: "What the clock's panel shows, which a click on the clock opens, as on the bar: a line after each \\n, the first large at its top beside the week, the second under it, the others above the month, such as {:%H:%M}\\n{:%A, %-d %B %Y}.",
        set: |c, v| c.clock.panel = v.text().into(),
        label: "Format",
        control: Control::Text(clock::shows),
        get: |c| Value::Text(c.clock.panel.clone()),
    },
];
