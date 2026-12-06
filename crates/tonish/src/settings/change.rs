//! What a row set to a value changes, which the window's controls and the
//! launcher's command line both ask, so that a radius's corners, a preset's
//! springs, a picker's kinds and a widget's part of the bar are set one way
//! whichever of the two sets them.

use super::areas::{Control, Row, Slider, clock_time, round_corners, row_of};
use super::presets;
use crate::changes::Value;
use crate::config::{self, Config};

/// What setting the row of `path` to `value` changes, with the settings as
/// `config` has them, which a radius's square corners and the bar's lists
/// are read from. A path that no row has changes itself alone.
pub(crate) fn change(
    path: &'static str,
    value: Value,
    config: &Config,
) -> Vec<(&'static str, Value)> {
    match row_of(path) {
        Some(row) => of(row, value, config),
        None => vec![(path, value)],
    }
}

/// As [`change`], for `row`. A value that none of a preset's, a picker's or
/// a part's options writes changes nothing, nor does a row that sets
/// nothing of its own.
pub(super) fn of(row: &Row, value: Value, config: &Config) -> Vec<(&'static str, Value)> {
    match row.control {
        Control::Slider(Slider {
            corners: Some(c), ..
        }) => c.changes(round_corners((c.get)(config), value.number())),
        Control::Slider(Slider { clock: true, .. }) => {
            let time = config::time_text(clock_time(value.number()));
            vec![(row.path, Value::Text(time))]
        }
        Control::Presets(all) => (all.iter())
            .find(|p| p.name == value.text())
            .map_or_else(Vec::new, |p| presets::changes(&p.animation)),
        Control::Picker(kind) => kind
            .find(value.text())
            .map_or_else(Vec::new, |i| kind.changes(i)),
        Control::Place(widget) => super::arrange::place(widget, value.text(), config),
        Control::Offers(path, _) => vec![(path, value)],
        Control::Board(_)
        | Control::Preview(_)
        | Control::Arrange
        | Control::Codes(_)
        | Control::Button(..)
        | Control::Nzxt(super::nzxt::Block::Modes) => Vec::new(),
        _ => vec![(row.path, value)],
    }
}
