//! The OS widget's part of the System area: its logo on the bar.

use super::super::areas::{Control, Group, Row, group, place};
use crate::changes::Value;

/// The logo's colours: the distribution's, its own, and the scheme's.
const COLORS: &[(&str, &str)] = &[
    ("Distro", "distro"),
    ("Own", "own"),
    ("Accent", "accent"),
    ("Second", "second"),
    ("Alert", "alert"),
];

pub(in crate::settings) const GROUPS: &[Group] = &[Group {
    title: group::ON_THE_BAR,
    rows: &[
        place("os.~place", "os"),
        Row {
            path: "os.capsule",
            about: "",
            when: None,
            set: |c, v| c.os.capsule = *v == Value::Bool(true),
            label: "Capsule",
            control: Control::Toggle,
            get: |c| Value::Bool(c.os.capsule),
        },
        Row {
            path: "os.logo",
            about: "By its name in the icon theme. Blank takes your distribution's.",
            when: None,
            set: |c, v| c.os.logo = v.text().into(),
            label: "Logo",
            control: Control::Text(logos),
            get: |c| Value::Text(c.os.logo.clone()),
        },
        Row {
            path: "os.color",
            about: "",
            when: None,
            set: |c, v| c.os.color = v.text().into(),
            label: "Colour",
            control: Control::Choice(COLORS),
            get: |c| Value::Text(c.os.color.clone()),
        },
    ],
}];

fn logos(name: &str) -> Result<String, String> {
    Ok(if name.trim().is_empty() {
        "your distribution's logo".into()
    } else {
        format!("the icon {}", name.trim())
    })
}
