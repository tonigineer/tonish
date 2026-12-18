//! The spacers' settings, in the Bar area's Widgets group, which the
//! ruler over the bar's parts sets rather than the part shows them: each
//! is the width of every spacer of its kind, and the ruler keeps them in
//! order. The search and the command line still find them as sliders,
//! which can leave them out of order, until the ruler's next press.

use super::super::areas::{Row, slider};
use crate::changes::Value;
use crate::config::Spacer;

/// Each spacer's width, in the order of
/// [`SPACERS`](crate::widgets::SPACERS).
pub(in crate::settings) const WIDTHS: [Row; 3] = [
    Row {
        path: "spacer.width",
        about: "",
        when: None,
        set: |c, v| c.spacer.width = v.number().round(),
        label: "Spacer 1 Width",
        control: slider(1.0, Spacer::MOST, 1.0, "px"),
        get: |c| Value::Number(c.spacer.width),
    },
    Row {
        path: "spacer2.width",
        about: "",
        when: None,
        set: |c, v| c.spacer2.width = v.number().round(),
        label: "Spacer 2 Width",
        control: slider(1.0, Spacer::MOST, 1.0, "px"),
        get: |c| Value::Number(c.spacer2.width),
    },
    Row {
        path: "spacer3.width",
        about: "",
        when: None,
        set: |c, v| c.spacer3.width = v.number().round(),
        label: "Spacer 3 Width",
        control: slider(1.0, Spacer::MOST, 1.0, "px"),
        get: |c| Value::Number(c.spacer3.width),
    },
];
