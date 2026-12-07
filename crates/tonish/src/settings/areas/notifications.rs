//! The Notifications area: the bell and the notifications it shows, and
//! Do not disturb.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::notifications;

pub(in crate::settings) const AREA: Area = Area {
    name: "Notifications",
    symbol: Symbol::Bell,
    parts: &[
        Part {
            name: "Notifications",
            widget: Some("notifications"),
            groups: notifications::GROUPS,
        },
        Part {
            name: "Do Not Disturb",
            widget: None,
            groups: notifications::DND_GROUPS,
        },
    ],
};
