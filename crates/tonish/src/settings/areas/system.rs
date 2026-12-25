//! The System area: the machine's figures, its NZXT cooler and its
//! updates.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{nzxt, stats, updates};

pub(in crate::settings) const AREA: Area = Area {
    name: "System",
    section: Section::Widgets,
    symbol: Symbol::Cpu,
    parts: &[
        Part {
            name: "CPU & Memory",
            widget: Some("system"),
            groups: stats::SYSTEM,
        },
        Part {
            name: "GPU",
            widget: Some("gpu"),
            groups: stats::GPU,
        },
        Part {
            name: "Disks",
            widget: Some("disks"),
            groups: stats::DISKS,
        },
        Part {
            name: "NZXT",
            widget: Some("nzxt"),
            groups: nzxt::GROUPS,
        },
        Part {
            name: "Updates",
            widget: Some("updates"),
            groups: updates::GROUPS,
        },
    ],
};
