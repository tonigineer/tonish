//! The About page, the last, which the sidebar shows at its foot: how this
//! tonish runs, and the switches for how it draws.

use super::*;

/// A row that is a block of figures on how tonish runs, drawn whole.
const fn board(path: &'static str, b: Board) -> Row {
    Row {
        path,
        label: "",
        about: "",
        control: Control::Board(b),
        get: |_| Value::Text(String::new()),
        set: |_, _| {},
    }
}

pub(in crate::settings) const PAGE: Page = Page {
    name: "About",
    tabs: &[Tab {
        name: "About",
        codes: &[],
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
                        about: "Draws every surface again and again, as fast as tonish can, or as often as the frame limit lets it, to see how many frames a second it reaches. As --draw-always does, until tonish ends.",
                        set: |_, _| {},
                        label: "Draw Always",
                        control: Control::Toggle,
                        get: |_| Value::Bool(crate::about::draw_always()),
                    },
                    Row {
                        path: "session.cpu_only",
                        about: "Draws every surface on the CPU and stops the GPU, which frees the memory its driver takes. Turned off, the GPU starts again. As --disable-gpu does, until tonish ends.",
                        set: |_, _| {},
                        label: "CPU Only",
                        control: Control::Toggle,
                        get: |_| Value::Bool(crate::about::cpu_only()),
                    },
                    Row {
                        path: "animation.max_fps",
                        about: "The most frames a second any surface draws, the bars, the panels and their animations, drawing always too. All draws every frame the monitor shows, or as fast as tonish can while it draws always.",
                        set: |c, v| c.animation.max_fps = v.number(),
                        label: "Frame Limit",
                        control: Control::Slider(Slider {
                            min: 0.0,
                            max: 240.0,
                            step: 10.0,
                            unit: "fps",
                            zero: Some("All"),
                            fills: false,
                            corners: None,
                        }),
                        get: |c| Value::Number(c.animation.max_fps),
                    },
                ],
            },
        ],
    }],
};
