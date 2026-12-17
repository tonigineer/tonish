//! The power mode's part of the Power area: what it shows on the bar, and
//! the NZXT mode the cooler runs in each power mode. The mode itself is
//! power-profiles-daemon's, which the widget's panel switches.

use super::super::areas::{Control, Group, Row, group, place};
use super::look::look_group;
use crate::changes::Value;
use crate::config::{Config, NzxtMode};

/// Whether row `path` picks an NZXT mode that would do nothing, as the
/// game mode's does in [`super::gamemode::lacking`], which leaves it out
/// alike.
pub(in crate::settings) fn lacking(path: &str, config: &Config) -> bool {
    path.starts_with("powermode.nzxt.") && super::nzxt::no_modes(config)
}

/// The NZXT mode power mode `$m` names, as a row.
macro_rules! runs {
    ($m:ident, $label:expr, $about:expr) => {
        Row {
            path: concat!("powermode.nzxt.", stringify!($m)),
            about: $about,
            when: None,
            set: |c, v| {
                if let Some(mode) = NzxtMode::from_name(v.text()) {
                    c.powermode.nzxt.$m = mode;
                }
            },
            label: $label,
            control: Control::Choice(super::nzxt::NZXT_MODES),
            get: |c| Value::Text(c.powermode.nzxt.$m.name().into()),
        }
    };
}

pub(in crate::settings) const GROUPS: &[Group] = &[
    Group {
        title: group::ON_THE_BAR,
        rows: &[
            place("powermode.~place", "powermode"),
            Row {
                path: "powermode.capsule",
                about: "",
                when: None,
                set: |c, v| c.powermode.capsule = *v == Value::Bool(true),
                label: "Capsule",
                control: Control::Toggle,
                get: |c| Value::Bool(c.powermode.capsule),
            },
        ],
    },
    look_group!(powermode),
    Group {
        title: "NZXT",
        rows: &[
            runs!(
                power_saver,
                "Power Saver Runs",
                "The mode the NZXT cooler runs in each power mode, whose presets System, NZXT sets."
            ),
            runs!(balanced, "Balanced Runs", ""),
            runs!(performance, "Performance Runs", ""),
        ],
    },
];
