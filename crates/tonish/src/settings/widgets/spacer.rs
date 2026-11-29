//! The spacers' one setting, under the lists of the Bar area's widgets.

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
