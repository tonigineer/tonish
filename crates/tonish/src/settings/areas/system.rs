//! The System area: the machine's figures, its NZXT cooler, its updates
//! and its logo.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{nzxt, os, stats, updates};

pub(in crate::settings) const AREA: Area = Area {
    name: "System",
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
        Part {
            name: "OS Logo",
            widget: Some("os"),
            groups: os::GROUPS,
        },
    ],
};
