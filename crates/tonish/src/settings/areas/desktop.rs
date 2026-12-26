//! The Desktop area: the workspaces and how their windows tile, the
//! launcher, the tray, the clock and the logo.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{clock, launcher, layout, os, tray, workspaces};

pub(in crate::settings) const AREA: Area = Area {
    name: "Desktop",
    section: Section::Widgets,
    symbol: Symbol::LayoutMaster,
    parts: &[
        Part {
            name: "Workspaces",
            widget: Some("workspaces"),
            groups: workspaces::GROUPS,
        },
        Part {
            name: "Layout",
            widget: Some("layout"),
            groups: layout::GROUPS,
        },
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
            name: "Clock",
            widget: Some("clock"),
            groups: clock::GROUPS,
        },
        Part {
            name: "OS Logo",
            widget: Some("os"),
            groups: os::GROUPS,
        },
    ],
};
