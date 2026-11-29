//! The Power area, the power menu's alone.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::power;

pub(in crate::settings) const AREA: Area = Area {
    name: "Power",
    symbol: Symbol::Power,
    parts: &[Part {
        name: "Power Menu",
        widget: Some("power"),
        groups: power::GROUPS,
    }],
};
