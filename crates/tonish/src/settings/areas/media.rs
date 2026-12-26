//! The Media area: the sound, the monitors' brightness and the video.

use super::*;
use crate::icons::symbols::Symbol;
use crate::settings::widgets::{brightness, sound, video};

pub(in crate::settings) const AREA: Area = Area {
    name: "Media",
    section: Section::Widgets,
    symbol: Symbol::Speaker(2),
    parts: &[
        Part {
            name: "Sound",
            widget: Some("sound"),
            groups: sound::GROUPS,
        },
        Part {
            name: "Brightness",
            widget: Some("brightness"),
            groups: brightness::GROUPS,
        },
        Part {
            name: "Video",
            widget: Some("video"),
            groups: video::GROUPS,
        },
    ],
};
