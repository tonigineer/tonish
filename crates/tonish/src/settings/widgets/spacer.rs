//! The spacers' one setting, in the Bar area's Widgets group, which a
//! spacer's sheet shows rather than the part, since it is the width of
//! every spacer and is set where a spacer is.

use super::super::areas::{Row, slider};
use crate::changes::Value;

pub(in crate::settings) const WIDTH: Row = Row {
    path: "spacer.width",
    about: "",
    when: None,
    set: |c, v| c.spacer.width = v.number().round(),
    label: "Spacer Width",
    control: slider(1.0, 400.0, 1.0, "px"),
    get: |c| Value::Number(c.spacer.width),
};
