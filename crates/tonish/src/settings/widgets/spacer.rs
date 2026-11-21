//! The spacer's settings, which a click on a spacer on the Bar page shows.

use super::super::pages::{Row, slider};
use crate::changes::Value;

pub(in crate::settings) const ROWS: &[Row] = &[Row {
    path: "spacer.width",
    about: "The room every spacer takes along the bar, the same for each. + Spacer makes a new one in the tray, to drag onto the bar from there, and back again to take it off; Delete deletes the one clicked.",
    set: |c, v| c.spacer.width = v.number().round(),
    label: "Width",
    control: slider(1.0, 400.0, 1.0, "px"),
    get: |c| Value::Number(c.spacer.width),
}];
