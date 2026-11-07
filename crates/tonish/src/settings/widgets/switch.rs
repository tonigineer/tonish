//! The switch's settings, which a click on the switch on the Bar page shows.

use super::super::pages::{Control, Row};
use crate::changes::Value;

/// The switch's settings, which a click on the switch shows.
pub(in crate::settings) const ROWS: &[Row] = &[
    Row {
        path: "switch.capsule",
        about: "A capsule round this widget on the bar, in the border, radius and padding the Capsules settings give every one. Capsules on there gives one to every widget.",
        set: |c, v| c.switch.capsule = *v == Value::Bool(true),
        label: "Capsule",
        control: Control::Toggle,
        get: |c| Value::Bool(c.switch.capsule),
    },
    Row {
        path: "switch.command",
        about: "What the switch runs, with sh -c, in place of tonish, such as another shell: a click on it starts the command, and tonish ends once it has. Blank leaves the switch off the bar.",
        set: |c, v| c.switch.command = v.text().into(),
        label: "Command",
        control: Control::Text {
            examples: COMMANDS,
            check: switches,
        },
        get: |c| Value::Text(c.switch.command.clone()),
    },
    Row {
        path: "switch.label",
        about: "What the switch shows on the bar, in the font, as the clock's time is.",
        set: |c, v| c.switch.label = v.text().into(),
        label: "Label",
        control: Control::Text {
            examples: LABELS,
            check: labels,
        },
        get: |c| Value::Text(c.switch.label.clone()),
    },
];

const COMMANDS: &[(&str, &str)] = &[("None", ""), ("A terminal", "foot")];
const LABELS: &[(&str, &str)] = &[("Arrows", "⇄"), ("Word", "Switch")];

/// What the switch's command does with it.
fn switches(command: &str) -> Result<String, String> {
    Ok(if command.trim().is_empty() {
        "no switch on the bar".into()
    } else {
        format!("a switch that runs {}", command.trim())
    })
}

fn labels(label: &str) -> Result<String, String> {
    if label.trim().is_empty() {
        Err("a blank label shows nothing".into())
    } else {
        Ok(label.to_owned())
    }
}
