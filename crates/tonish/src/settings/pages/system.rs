//! The System page: the figures in the corner of every monitor.

use super::*;

pub(in crate::settings) const PAGE: Page = Page {
    name: "System",
    tabs: &[Tab {
        name: "System",
        codes: &[],
        groups: &[Group {
            title: "Figures",
            rows: &[Row {
                path: "hud.show",
                about: "The figures in the top left corner of every monitor: frames a second, how long a frame takes and where it is drawn, CPU and memory. tonish msg hud shows or hides them until the settings change.",
                set: |c, v| c.hud.show = *v == Value::Bool(true),
                label: "Show",
                control: Control::Toggle,
                get: |c| Value::Bool(c.hud.show),
            }],
        }],
    }],
};
