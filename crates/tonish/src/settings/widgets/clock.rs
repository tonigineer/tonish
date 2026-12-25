//! The clock's part of the Desktop area: how it shows on the bar, what its
//! panel shows, and the codes its texts take.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;
use crate::widgets::clock;

/// The time codes the clock's texts take most, as strftime has them.
const CODES: &[(&str, &str)] = &[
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

/// The codes as a block of their own, which sets nothing.
const CODES_ROW: Row = Row {
    path: "clock.~codes",
    label: "",
    about: "",
    when: None,
    control: Control::Codes(CODES),
    get: |_| Value::Text(String::new()),
    set: |_, _| {},
};

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("clock.~place", "clock"),
            Row {
                path: "clock.capsule",
                about: "",
                when: None,
                set: |c, v| c.clock.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.clock.capsule),
            },
            Row {
                path: "clock.format",
                about: "Times in braces, as strftime writes them: {:%H:%M}.",
                when: None,
                set: |c, v| c.clock.format = v.text().into(),
                label: "Format",
                control: Control::Text(clock::shows),
                get: |c| Value::Text(c.clock.format.clone()),
            },
            Row {
                path: "clock.hover",
                about: "",
                when: None,
                set: |c, v| c.clock.hover = v.text().into(),
                label: "Hover Format",
                control: Control::Text(clock::shows_hover),
                get: |c| Value::Text(c.clock.hover.clone()),
            },
        ],
    },
    look_group!(clock),
    Group {
        title: group::PANEL,
        rows: &[
            Row {
                path: "clock.panel",
                about: "",
                when: None,
                set: |c, v| c.clock.panel = v.text().into(),
                label: "Panel Format",
                control: Control::Text(clock::shows),
                get: |c| Value::Text(c.clock.panel.clone()),
            },
            Row {
                path: "clock.holidays",
                about: "\"de\" for Germany's, \"de-by\" with Bavaria's, \"\" for none.",
                when: None,
                set: |c, v| c.clock.holidays = v.text().into(),
                label: "Holidays",
                control: Control::Text(clock::holidays::Holidays::shows),
                get: |c| Value::Text(c.clock.holidays.clone()),
            },
        ],
    },
    Group {
        title: "Codes",
        rows: &[CODES_ROW],
    },
];
