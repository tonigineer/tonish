//! The Clock area, the clock's alone.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::clock;

pub(in crate::settings) const AREA: Area = Area {
    name: "Clock",
    symbol: Symbol::Clock,
    parts: &[Part {
        name: "Clock",
        widget: Some("clock"),
        groups: clock::GROUPS,
    }],
};
