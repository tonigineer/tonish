//! The Power area: the power menu and the power mode.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{power, powermode};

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
    ],
};
