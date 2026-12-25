//! The Network area: the connection, Bluetooth and the traffic.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{bluetooth, net, network};

pub(in crate::settings) const AREA: Area = Area {
    name: "Network",
    section: Section::Widgets,
    symbol: Symbol::Wifi(3),
    parts: &[
        Part {
            name: "Connection",
            widget: Some("network"),
            groups: network::GROUPS,
        },
        Part {
            name: "Bluetooth",
            widget: Some("bluetooth"),
            groups: bluetooth::GROUPS,
        },
        Part {
            name: "Traffic",
            widget: Some("net"),
            groups: net::GROUPS,
        },
    ],
};
