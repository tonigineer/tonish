//! The Sound area, the sound widget's alone.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::sound;

pub(in crate::settings) const AREA: Area = Area {
    name: "Sound",
    symbol: Symbol::Speaker(2),
    parts: &[Part {
        name: "Sound",
        widget: Some("sound"),
        groups: sound::GROUPS,
    }],
};
