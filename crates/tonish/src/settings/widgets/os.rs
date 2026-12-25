//! The OS widget's part of the Desktop area: its logo on the bar.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;

/// The logo's colours while its look has none of its own: the
/// distribution's, or the logo's own.
const COLORS: &[(&str, &str)] = &[("Distro", "distro"), ("Own", "own")];

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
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
                about: "While its look's colour is the scheme's.",
                when: None,
                set: |c, v| c.os.color = v.text().into(),
                label: "Logo Colours",
                control: Control::Choice(COLORS),
                get: |c| Value::Text(c.os.color.clone()),
            },
        ],
    },
    look_group!(os),
];

fn logos(name: &str) -> Result<String, String> {
    Ok(if name.trim().is_empty() {
        "your distribution's logo".into()
    } else {
        format!("the icon {}", name.trim())
    })
}
