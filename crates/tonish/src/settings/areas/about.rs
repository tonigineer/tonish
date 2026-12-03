//! The About area, the last: how this tonish runs, and the switches for
//! how it draws.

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
            Group {
                title: "Drawing",
                rows: &[
                    Row {
                        path: "session.draw_always",
                        about: "To see how many frames a second tonish reaches. Until it ends.",
                        when: None,
                        set: |_, _| {},
                        label: "Draw Always",
                        control: Control::Toggle,
                        get: |_| Value::Bool(crate::about::draw_always()),
                    },
                    Row {
                        path: "session.cpu_only",
                        about: "Stops the GPU and frees its driver's memory. Until tonish ends.",
                        when: None,
                        set: |_, _| {},
                        label: "CPU Only",
                        control: Control::Toggle,
                        get: |_| Value::Bool(crate::about::cpu_only()),
                    },
                ],
            },
        ],
    }],
};
