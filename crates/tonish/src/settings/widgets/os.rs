//! The OS widget's settings, which a click on it on the Bar page shows.

use super::super::pages::{Control, Row, rule};
use crate::changes::Value;

/// The logo's colours: the distribution's, its own, and the scheme's.
const COLORS: &[(&str, &str)] = &[
    ("Distro", "distro"),
    ("Own", "own"),
    ("Accent", "accent"),
    ("Second", "second"),
    ("Alert", "alert"),
];

pub(in crate::settings) const ROWS: &[Row] = &[
    rule("os.~bar", "Bar"),
    Row {
        path: "os.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.os.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.os.capsule),
    },
    Row {
        path: "os.logo",
        about: "The icon the widget shows, by its name in the icon theme, such as archlinux-logo. Blank shows the logo your distribution names in /etc/os-release.",
        set: |c, v| c.os.logo = v.text().into(),
        label: "Logo",
        control: Control::Text(logos),
        get: |c| Value::Text(c.os.logo.clone()),
    },
    Row {
        path: "os.color",
        about: "The colour the logo and the marks on its panel take: the one your distribution gives in /etc/os-release, such as Arch's blue, one from the colour scheme, or the logo's own colours, with the distribution's on the panel.",
        set: |c, v| c.os.color = v.text().into(),
        label: "Colour",
        control: Control::Choice(COLORS),
        get: |c| Value::Text(c.os.color.clone()),
    },
];

fn logos(name: &str) -> Result<String, String> {
    Ok(if name.trim().is_empty() {
        "your distribution's logo".into()
    } else {
        format!("the icon {}", name.trim())
    })
}
