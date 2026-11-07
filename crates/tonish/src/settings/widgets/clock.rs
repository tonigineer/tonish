//! The clock's settings, which a click on the clock on the Bar page shows.

use super::super::pages::{Control, Row};
use crate::changes::Value;
use crate::widgets::clock;

const FORMATS: &[(&str, &str)] = &[
    ("24 h", "{:%H:%M}"),
    ("12 h", "{:%-I:%M %p}"),
    ("Seconds", "{:%H:%M:%S}"),
    ("Date", "{:%H:%M %a, %d. %b}"),
];

const PANELS: &[(&str, &str)] = &[
    ("Date", "{:%H:%M}\n{:%A, %-d %B %Y}"),
    ("Week", "{:%H:%M}\n{:%A, %-d %B %Y}\nWeek {:%V}"),
    ("12 h", "{:%-I:%M %p}\n{:%A, %-d %B %Y}"),
];

const HOVERS: &[(&str, &str)] = &[
    ("Date", "{:%A, %-d %B %Y}"),
    ("Week", "Week {:%V}, {:%A}"),
    ("None", ""),
];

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
        label: "Bar",
        control: Control::Text {
            examples: FORMATS,
            check: clock::shows,
        },
        get: |c| Value::Text(c.clock.format.clone()),
    },
    Row {
        path: "clock.panel",
        about: "What the clock's panel shows above the month, which a click on the clock opens, as on the bar: a line after each \\n, the first large, such as {:%H:%M}\\n{:%A, %-d %B %Y}.",
        set: |c, v| c.clock.panel = v.text().into(),
        label: "Panel",
        control: Control::Text {
            examples: PANELS,
            check: clock::shows,
        },
        get: |c| Value::Text(c.clock.panel.clone()),
    },
    Row {
        path: "clock.hover",
        about: "What a small card under the clock shows while the pointer rests on it, as on the bar, such as {:%A, %-d %B %Y}, or with nothing, none.",
        set: |c, v| c.clock.hover = v.text().into(),
        label: "Hover",
        control: Control::Text {
            examples: HOVERS,
            check: clock::shows_hover,
        },
        get: |c| Value::Text(c.clock.hover.clone()),
    },
];
