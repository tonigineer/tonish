//! The settings' sizes, which grow with the font's size, so that a larger
//! font makes larger settings rather than crowding the same ones, as the
//! `scale` setting grows all of tonish. In tonish's pixels, from the
//! window's top-left corner, at the size the settings were drawn for last,
//! which is what a press then lands on.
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
    /// beyond which the settings would outgrow a monitor, or fall short of
    /// their controls, which keep their own size.
    pub fn new(font: &Font) -> Self {
        Self {
            k: (font.size / SHIPPED).clamp(0.5, 2.0),
        }
    }

    /// Where what the sidebar holds starts and ends across.
    pub(super) fn sidebar(self) -> (f32, f32) {
        (14.0 * self.k, 178.0 * self.k)
    }

    /// A picker's button, at the end of its row.
    pub(super) fn picker(self) -> (f32, f32) {
        (204.0 * self.k, 28.0 * self.k)
    }

    /// A length from the settings, such as a spacer's width, drawn to
    /// scale among the sizes here.
    pub(super) fn to_scale(self, length: f32) -> f32 {
        length * self.k
    }
}

sizes! {
    /// The middle of the line of the area's name, over its page.
    header = 28.0;
    /// Where the page starts, under that line, and the room everything
    /// keeps from the window's sides.
    top = 52.0;
    margin = 14.0;
    /// Where the room for the page starts across, past the sidebar, and the
    /// widest its column runs, in the middle of that room, or before the
    /// middle as far as the parts' names and the card after it need: in a
    /// wide window, rows across the whole of it would put a setting's
    /// control too far from its label to read the two together.
    content = 196.0;
    content_max = 760.0;
    /// Where the window is wide enough, after the column: the room for the
    /// parts' names beside the gauge, then the card that describes the row
    /// under the pointer, and the room before the card.
    part_names = 200.0;
    card = 340.0;
    card_gap = 28.0;
    /// The tabs' strip, and the room below it.
    tabs = 28.0;
    below_tabs = 8.0;
    /// On an area's page: the line of a part's heading, the size of its
    /// name, and the room above it after the part before.
    heading = 40.0;
    heading_text = 14.0;
    section_gap = 24.0;
    /// A tab's room either side of its name, the room between two tabs, and
    /// how wide a character of a name is reckoned before the names are
    /// measured.
    tab_pad = 7.0;
    tab_gap = 2.0;
    tab_char = 7.0;
    /// An open picker's width, and a slider's track, at the end of its row as
    /// the other controls are, rather than across the whole row.
    column = 440.0;
    track = 320.0;
    /// What a setting does under its label: the size of its words, the room
    /// for each line, and the widest a description is written to be, which a
    /// test holds them to, so that one takes a line in the column at the
    /// monitor's size, though the lines run as wide as their group.
    /// Until the rows are drawn, which measures them in the font, the layout
    /// reckons the lines from a character this wide on average, as wide as
    /// the widest of the usual sans-serif fonts.
    about_size = 11.5;
    about_line = 17.0;
    #[cfg(test)]
    about = 560.0;
    about_char = 6.6;
    /// An open picker's height.
    sheet = 322.0;
    /// The width of the sheet of the colours an override can be added for,
    /// which holds two to a line.
    override_w = 260.0;
    /// On a badge's row, the tile before the label that shows the badge on
    /// its icon, the room between the two, and the button at the row's end.
    /// The button names a colour in a few words, and is narrower than a
    /// picker's, so that it starts no further in than the sliders' tracks,
    /// which every label stops short of, at the largest font. The tile is
    /// no larger so that the longest label, Power Limit Lowered, still ends
    /// short of them there in a monospace font.
    badge_tile = 34.0;
    badge_gap = 10.0;
    badge_button = 172.0;
    /// An area's line in the sidebar, a group's title above its rows, a
    /// row, and the room between two groups.
    item = 30.0;
    /// A section's heading in the sidebar, over the first of its areas.
    side_heading = 24.0;
    /// In the widgets' index, a tile's height, and the least it is wide,
    /// which says how many stand in a line.
    index_tile = 48.0;
    index_across = 230.0;
    title = 26.0;
    row = 34.0;
    gap = 10.0;
    /// In from a group's sides.
    inset = 14.0;
    /// The arrow that drops a row's change in its group's margin, beside
    /// the card. It grows with the font, as the margin it stands in does,
    /// where the arrows of a narrow window's column keep the controls' own
    /// size.
    margin_arrow = 11.0;
    /// How much further in the label of a row is that hangs on another.
    indent = 14.0;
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
    /// The widest the find bar is, which Ctrl+F brings down over the page.
    find = 420.0;
    /// A button with a word on it at the end of its row, such as a path's
    /// Choose… or Send a Test, wide enough for "Choosing…" and "Send a
    /// Test", whose words grow with it.
    button_w = 84.0;
    /// A code among a part's codes: the narrowest its box is, and its
    /// line.
    code_w = 132.0;
    code_row = 22.0;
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
    /// The editor of the bar's widgets: the narrowest a part is, the line of
    /// its heading, the small bar there that lights the part, and the +
    /// at its end.
    part_w = 180.0;
    part_head = 40.0;
    glyph_w = 46.0;
    glyph_h = 12.0;
    add = 26.0;
    /// The ruler of the spacers' widths over the parts: how high it is;
    /// below its top, the middle of its name, of the line under its name,
    /// and of the legend's first line, and the track's line; from one line
    /// of the legend to the next, which the lines under its name keep too;
    /// how long its track is at most, 40 pixels of spacer; and a kind's
    /// flag on it.
    ruler = 62.0;
    ruler_name = 16.0;
    ruler_said = 31.0;
    legend_top = 14.0;
    ruler_line = 34.0;
    legend_line = 16.0;
    ruler_track = 390.0;
    flag = 16.0;
    /// In a part: a widget's row, and a row of spacers, which holds a
    /// spacer's line or the lines of spacers side by side; the room between
    /// two and in from the part's sides, a widget's handle, and the tile
    /// its icon stands on.
    entry = 38.0;
    spacer = 10.0;
    entry_gap = 3.0;
    entry_pad = 6.0;
    handle = 12.0;
    tile = 28.0;
    /// The palette of every widget: the narrowest it is beside the parts,
    /// the line of its heading, the column of an area's name, a widget's
    /// chip, its tile, the room between two chips, and the widest the
    /// picker that hangs from a part's + is.
    palette_w = 340.0;
    palette_head = 34.0;
    category = 104.0;
    chip = 30.0;
    chip_tile = 22.0;
    chip_gap = 5.0;
    adding_w = 470.0;
}
