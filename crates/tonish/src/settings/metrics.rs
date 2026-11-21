//! The settings' sizes, which grow with the font's size, so that a larger
//! font makes larger settings rather than crowding the same ones, as the
//! `scale` setting grows all of tonish. In logical pixels, from the card's
//! top-left corner, at the size the settings were drawn for last, which is
//! what a press then lands on.
//!
//! What draws a control in its look, from `looks.rs`, and the motions'
//! animation keep their own sizes.

use crate::config::Font;

/// The font size the sizes below are for.
use crate::fonts::SHIPPED;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The font's size over [`SHIPPED`], which every size is multiplied by.
    k: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Self { k: 1.0 }
    }
}

macro_rules! sizes {
    ($($(#[$doc:meta])* $name:ident = $v:expr;)*) => {
        impl Metrics {
            $($(#[$doc])* pub(super) fn $name(self) -> f32 {
                $v * self.k
            })*
        }
    };
}

impl Metrics {
    /// For text `font` large, within a half and twice the shipped size,
    /// beyond which the settings would leave the monitor or their controls.
    pub fn new(font: &Font) -> Self {
        Self {
            k: (font.size / SHIPPED).clamp(0.5, 2.0),
        }
    }

    /// Where the sidebar starts and ends across.
    pub(super) fn sidebar(self) -> (f32, f32) {
        (14.0 * self.k, 146.0 * self.k)
    }

    /// A picker's button, at the end of its row.
    pub(super) fn picker(self) -> (f32, f32) {
        (204.0 * self.k, 28.0 * self.k)
    }
}

sizes! {
    /// The middle of the header's line, where the widgets' panels have
    /// their headings', below their grip.
    header = 36.0;
    /// Where the sidebar and the page start, and the room they keep from
    /// the card's bottom and right side.
    top = 64.0;
    margin = 14.0;
    /// Where the page starts across, and the widest it runs from there: on
    /// a wide monitor, rows across the whole of it would put a setting's
    /// control too far from its label to read the two together. Two columns
    /// of about 630 each fit, beside the sidebar where the page starts, so
    /// that it stays where it is as the monitor grows, rather than moving
    /// as it would centred.
    content = 160.0;
    content_max = 1280.0;
    /// The tabs' strip, and the room below it.
    tabs = 28.0;
    below_tabs = 8.0;
    /// A tab's room either side of its name, the room between two tabs, and
    /// how wide a character of a name is reckoned before the names are
    /// measured.
    tab_pad = 7.0;
    tab_gap = 2.0;
    tab_char = 7.0;
    /// The line of a tab's name over its section, on a page of several.
    heading = 32.0;
    /// An open picker's width, and a slider's track, at the end of its row as
    /// the other controls are, rather than across the whole row.
    column = 440.0;
    track = 320.0;
    /// What a setting does under its label: the size of its words, the widest
    /// its lines get, the room they keep from the controls, and the room for
    /// each line. Until the rows are drawn, which measures them in the font,
    /// the layout reckons the lines from a character this wide on average, as
    /// wide as the widest of the usual sans-serif fonts.
    about_size = 11.5;
    about = 560.0;
    about_gap = 40.0;
    about_line = 17.0;
    about_char = 6.6;
    /// An open picker's height.
    sheet = 322.0;
    /// A page's line in the sidebar, a group's title above its rows, a row,
    /// and the room between two groups.
    item = 30.0;
    title = 26.0;
    row = 34.0;
    gap = 10.0;
    /// In from a group's sides.
    inset = 14.0;
    /// Where a row's label starts, from its group's side, with room before
    /// it for the arrow that drops a change, as much on either side.
    lead = 30.0;
    /// Where the sliders' tracks start at the least, from the group's side,
    /// and the room a slider's value takes at its end.
    slider = 132.0;
    value = 58.0;
    /// A text field's height, the room its text keeps from its sides, the
    /// size of its text, and the line under it, which says what the text
    /// comes to.
    field_h = 26.0;
    field_pad = 8.0;
    field_text = 11.5;
    result = 16.0;
    /// The line of a rule's caption, a label with no control beside it.
    label_line = 18.0;
    /// The column of codes beside the clock's panel: its width, the room
    /// between it and the rows, its title's line, and each code's line.
    codes_w = 112.0;
    codes_gap = 12.0;
    codes_title = 22.0;
    code_row = 20.0;
    /// The text of labels, and of what is smaller.
    label = 12.0;
    small = 10.5;
    /// The list of fonts: a family's line, and below the sheet's top the
    /// middle of its title's line, of the family's name and of the line of
    /// text set in it, the size of those two, and where the list starts.
    list_item = 26.0;
    list_title = 16.0;
    list_name = 40.0;
    list_sample = 62.0;
    name_size = 15.0;
    sample_size = 12.0;
    list_top = 86.0;
    /// A widget's chip on the Bar page: the room either side of its name,
    /// and between two chips.
    chip_pad = 12.0;
    chip_gap = 8.0;
}
