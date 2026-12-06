//! The Apps area: the launcher and the tray.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{launcher, tray};

pub(in crate::settings) const AREA: Area = Area {
    name: "Apps",
    symbol: Symbol::Search,
    parts: &[
        Part {
            name: "Launcher",
            widget: Some("launcher"),
            groups: launcher::GROUPS,
        },
        Part {
            name: "Tray",
            widget: Some("tray"),
            groups: tray::GROUPS,
        },
    ],
};
