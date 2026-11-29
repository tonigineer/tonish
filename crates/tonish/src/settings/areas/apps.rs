//! The Apps area: the launcher, the tray and the notifications.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{launcher, notifications, tray};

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
        Part {
            name: "Notifications",
            widget: Some("notifications"),
            groups: notifications::GROUPS,
        },
    ],
};
