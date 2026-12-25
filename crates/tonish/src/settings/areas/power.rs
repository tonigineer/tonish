//! The Power area: the power menu, the battery, the power mode and the
//! game mode.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{battery, gamemode, power, powermode};

pub(in crate::settings) const AREA: Area = Area {
    name: "Power",
    section: Section::Widgets,
    symbol: Symbol::Power,
    parts: &[
        Part {
            name: "Power Menu",
            widget: Some("power"),
            groups: power::GROUPS,
        },
        Part {
            name: "Battery",
            widget: Some("battery"),
            groups: battery::GROUPS,
        },
        Part {
            name: "Power Mode",
            widget: Some("powermode"),
            groups: powermode::GROUPS,
        },
        Part {
            name: "Game Mode",
            widget: Some("gamemode"),
            groups: gamemode::GROUPS,
        },
    ],
};
