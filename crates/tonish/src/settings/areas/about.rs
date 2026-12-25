//! The About area, the last: how this tonish runs. It sets nothing.

use super::*;
use crate::icons::symbols::Symbol;

/// A row that is a block of figures on how tonish runs, drawn whole.
const fn board(path: &'static str, b: Board) -> Row {
    Row {
        path,
        label: "",
        about: "",
        when: None,
        control: Control::Board(b),
        get: |_| Value::Text(String::new()),
        set: |_, _| {},
    }
}

pub(in crate::settings) const AREA: Area = Area {
    name: "About",
    section: Section::Tonish,
    symbol: Symbol::Info,
    parts: &[Part {
        name: "About",
        widget: None,
        groups: &[
            Group {
                title: "Build",
                rows: &[board("about.build", Board::Build)],
            },
            Group {
                title: "Now",
                rows: &[board("about.now", Board::Now)],
            },
            Group {
                title: "Memory",
                rows: &[board("about.memory", Board::Memory)],
            },
        ],
    }],
};
