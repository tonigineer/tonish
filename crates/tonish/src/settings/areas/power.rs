//! The Power area: the power menu, the power mode and the game mode.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{gamemode, power, powermode};

pub(in crate::settings) const AREA: Area = Area {
    name: "Power",
    symbol: Symbol::Power,
    parts: &[
        Part {
            name: "Power Menu",
            widget: Some("power"),
            groups: power::GROUPS,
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
