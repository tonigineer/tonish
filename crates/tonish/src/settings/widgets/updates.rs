//! The updates' part of the System area: how the bar shows the count, the
//! panel's colours, and what the widget reads and how often.

use super::super::areas::{Control, Group, Row, group, place, slider};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{self, CountStyle};

const COUNTS: &[(&str, &str)] = &[
    ("Corner", "corner"),
    ("Beside", "beside"),
    ("Hidden", "hidden"),
];

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("updates.~place", "updates"),
            Row {
                path: "updates.capsule",
                about: "",
                when: None,
                set: |c, v| c.updates.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.capsule),
            },
            Row {
                path: "updates.count",
                about: "",
                when: None,
                set: |c, v| {
                    c.updates.count = match v.text() {
                        "beside" => CountStyle::Beside,
                        "hidden" => CountStyle::Hidden,
                        _ => CountStyle::Corner,
                    }
                },
                label: "Count",
                control: Control::Choice(COUNTS),
                get: |c| {
                    Value::Text(
                        match c.updates.count {
                            CountStyle::Corner => "corner",
                            CountStyle::Beside => "beside",
                            CountStyle::Hidden => "hidden",
                        }
                        .into(),
                    )
                },
            },
            Row {
                path: "updates.color",
                about: "",
                when: None,
                set: |c, v| {
                    c.updates.color = config::parse_paint(v.text()).unwrap_or(c.updates.color)
                },
                label: "Count Colour",
                control: Control::Paint("accent"),
                get: |c| Value::Text(config::paint_text(c.updates.color)),
            },
        ],
    },
    look_group!(updates),
    Group {
        title: group::PANEL,
        rows: &[
            Row {
                path: "updates.colors.custom",
                about: "",
                when: None,
                set: |c, v| c.updates.colors.custom = *v == Value::Bool(true),
                label: "Own Colours",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.colors.custom),
            },
            Row {
                path: "updates.colors.major",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.major =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.major);
                    c.updates.colors.custom = true;
                },
                label: "Major",
                control: Control::Paint("bad"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.major)),
            },
            Row {
                path: "updates.colors.minor",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.minor =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.minor);
                    c.updates.colors.custom = true;
                },
                label: "Minor",
                control: Control::Paint("alert"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.minor)),
            },
            Row {
                path: "updates.colors.patch",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.patch =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.patch);
                    c.updates.colors.custom = true;
                },
                label: "Patch",
                control: Control::Paint("good"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.patch)),
            },
            Row {
                path: "updates.colors.rebuild",
                about: "",
                when: Some(|c| c.updates.colors.custom),
                set: |c, v| {
                    c.updates.colors.rebuild =
                        config::parse_paint(v.text()).unwrap_or(c.updates.colors.rebuild);
                    c.updates.colors.custom = true;
                },
                label: "Rebuild",
                control: Control::Paint("text"),
                get: |c| Value::Text(config::paint_text(c.updates.colors.rebuild)),
            },
        ],
    },
    Group {
        title: group::READINGS,
        rows: &[
            Row {
                path: "updates.news",
                about: "Arch's news, as a dot on the box and a page of the panel.",
                when: None,
                set: |c, v| c.updates.news = *v == Value::Bool(true),
                label: "News",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.news),
            },
            Row {
                path: "updates.every",
                about: "",
                when: None,
                set: |c, v| c.updates.every = v.number(),
                label: "Read Every",
                control: slider(5.0, 720.0, 5.0, "min"),
                get: |c| Value::Number(c.updates.every),
            },
            Row {
                path: "updates.aur",
                about: "With paru or yay.",
                when: None,
                set: |c, v| c.updates.aur = *v == Value::Bool(true),
                label: "AUR",
                control: Control::Toggle,
                get: |c| Value::Bool(c.updates.aur),
            },
        ],
    },
];
