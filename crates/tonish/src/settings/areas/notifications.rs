//! The Notifications area: the bell and the notifications it shows, how
//! they look as they show, and Do not disturb.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::notifications;

pub(in crate::settings) const AREA: Area = Area {
    name: "Notifications",
    section: Section::Shell,
    symbol: Symbol::Bell,
    parts: &[
        Part {
            name: "Notifications",
            widget: Some("notifications"),
            groups: notifications::GROUPS,
        },
        Part {
            name: "As They Show",
            widget: None,
            groups: notifications::AS_THEY_SHOW,
        },
        Part {
            name: "Do Not Disturb",
            widget: None,
            groups: notifications::DND_GROUPS,
        },
    ],
};
