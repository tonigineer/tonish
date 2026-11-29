//! The Workspaces area: the workspaces and how their windows tile.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{layout, workspaces};

pub(in crate::settings) const AREA: Area = Area {
    name: "Workspaces",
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
    ],
};
