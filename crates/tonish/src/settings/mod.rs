//! The settings, in a window of their own, which the shell opens at a
//! right-click on the bar. They take the box they are laid out in, the window,
//! and know nothing of windows: a sidebar with the profile and the areas, from
//! `areas/`, each section's under its heading, of which the Widgets one opens
//! an index of every widget, in `index.rs`; and beside it the area that shows,
//! as one page that scrolls, in `scroll.rs`, each of its parts under a
//! heading, with a strip of tabs over the page that marks them, an area of one
//! part's too, so that every area starts alike. A part is groups of rows, each
//! a setting with a slider, a toggle, a choice, a field, or a picker of how
//! the controls look or of the font, in `fontlist.rs`. A row shows only where
//! it applies, and says what it does only where its label can't. The groups
//! run in one column, centred beside the sidebar, and narrow, the sidebar
//! folds behind a button. Ctrl+F brings a bar down over the page that finds a
//! setting, in `search.rs`. An ✕ at the end of the line with the area's name
//! closes the window, as `:q` does on the shell's command line, which `:`
//! opens. Where the window is wide enough, a card beside the column describes
//! the row under the pointer, in place of the lines under each label. After
//! the column, a gauge with a stretch for each part shows what of the page is
//! in sight, with the parts' names beside it where the window has the room,
//! and how far the view is through the part at the top. Above each part's
//! motions is an animation of what the one under the pointer changes, from
//! `demo/`, which runs only while it is in sight, and stays at the top of the
//! room while the part's rows scroll under it, where the room is high enough.
//! The Level Indicator area and the Notifications area hold previews of what
//! they set, from `preview.rs`. The settings grow with the font, by the sizes
//! in `metrics.rs`.
//!
//! What they change goes to [`Changes`], over the user's file, and applies
//! at once: toggles, choices and picks as they are pressed, sliders as they
//! are let go, so that the bar is not built again at every pixel of a drag.
//! An arrow on the row of a setting they changed drops that change again:
//! in one column down the page, a gap before the page's leftmost control,
//! or in the group's margin where the card shows, whose Reset drops it too.
//!
//! One layout, in `layout.rs`, the rows that show and the rectangles
//! beside them, both draws the window, in `draw.rs`, and finds what the
//! pointer is on, so that the two never drift apart.

mod areas;
mod arrange;
mod board;
mod change;
mod demo;
mod draw;
mod field;
mod fontlist;
mod index;
mod layout;
mod metrics;
mod mixer;
mod nzxt;
mod offer;
mod overrides;
mod paints;
mod picker;
mod presets;
mod preview;
mod profiles;
mod schemes;
mod scroll;
mod search;
mod steps;
#[cfg(test)]
mod tests;

#[cfg(test)]
impl Settings {
    /// For the shell's tests, which press it: the middle of row `path`'s
    /// text field in the window `card`, shown and scrolled to as the
    /// settings' own tests show a row.
    pub(crate) fn field_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::field_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// For the shell's tests: row `path` in a window `size` large, on its
    /// area and scrolled to.
    pub(crate) fn show(&mut self, path: &str, size: (f32, f32)) {
        tests::show_on(self, size, path);
    }

    /// For the shell's tests: the area and the part of it shown.
    pub(crate) fn showing(&self) -> (&'static str, &'static str) {
        (self.area().name, self.part().name)
    }

    /// For the shell's tests: whether a window `size` large has the room
    /// for the card beside the column, at the font the settings were last
    /// drawn in.
    pub(crate) fn beside_on(&self, size: (f32, f32)) -> bool {
        self.beside(size)
    }

    /// As [`Settings::field_on`], the middle of the toggle of row `path`.
    pub(crate) fn toggle_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::toggle_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// As [`Settings::field_on`], the middle of the arrow that drops row
    /// `path`'s change, which the window shows once it set the row: in its
    /// group's margin beside the card, or else in the page's column of
    /// arrows.
    pub(crate) fn unset_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let p = tests::show_on(self, size, path);
        let [a, b] = if self.beside(size) {
            layout::margin_arrow_rect(&p)
        } else {
            layout::arrow_rect(&p)
        };
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// As [`Settings::field_on`], the middle of the button of family row
    /// `path`, which opens the list of fonts.
    pub(crate) fn font_button_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::picker_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// As [`Settings::field_on`], the middle of the graph of the About
    /// area's figure `i`.
    pub(crate) fn plot_on(&mut self, i: usize, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = board::plot_frames(&tests::show_on(self, size, "about.now"))[i];
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// For the shell's tests: how many samples the graph of the About
    /// area's figure `i` spans once its zoom has come to rest, and whether
    /// it follows now.
    pub(crate) fn plot_span(&mut self, i: usize) -> (usize, bool) {
        let zoom = &mut self.plots.0[i];
        (zoom.rest().places, zoom.following())
    }

    /// For the shell's tests, which press it: the middle of the ✕ that
    /// closes the window `card`.
    pub(crate) fn quit_on(&self, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = self.quit_rect(size);
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// The middle of family `i`'s line in the open list of fonts, in the
    /// window `card`.
    pub(crate) fn font_item_on(&self, i: usize, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let top = self.font_list.unwrap_or(0.0);
        let [a, b] = self.list(size).item_rect(i, top);
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }
}
mod widgets;

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use renderer::Point;

use crate::changes::{Changes, Value};
use crate::config::Config;
use areas::{AREAS, CORNER, Control, Kind, Row, Slider, largest, row_of};
use field::Edit;
use layout::{Hit, local};
use scroll::Scroll;

pub(crate) use change::change;
pub(crate) use field::{Field, chosen};
pub use metrics::Metrics;
pub use offer::{Entry, Offer, PARTS, Widget, offer, widgets};

/// How far in from the edges of their room the rows and the tabs fade, at
/// most: the rows where more of them lie beyond, the tabs where the strip
/// runs on past its room.
const ROWS_FADE: f32 = 16.0;
const STRIP_FADE: f32 = 28.0;
/// The widest the motions' animation is. It keeps its size as the font
/// grows, as the controls do.
const STAGE: f32 = 640.0;
/// Narrower than this, the window has no room for the sidebar beside a
/// column of groups with their controls, and folds it behind a button.
const FOLD: f32 = 640.0;
/// A choice's segment, unless its words need more room or its row has less,
/// and the room its word keeps from either side of it, or in a row with
/// less, at the least before the word is cut short; the small bar of
/// corners before a radius's slider and the room between it and the track;
/// and a colour's swatch, its radius and the room each takes along its row:
/// controls, which keep their own size.
const SEGMENT: f32 = 70.0;
const SEGMENT_PAD: f32 = 8.0;
const SEGMENT_PAD_LEAST: f32 = 2.0;
const CORNERS_BOX: (f32, f32) = (30.0, 18.0);
const CORNERS_GAP: f32 = 12.0;
const SWATCH: f32 = 26.0;
const SWATCH_R: f32 = 8.0;
/// Between an open picker and the button it hangs from.
const SHEET_GAP: f32 = 6.0;
/// The box of the arrow that drops a change where the window has no room
/// for the card, which keeps its own size as the controls it stands before
/// do, and the room it keeps from them.
const ARROW: f32 = 22.0;
const ARROW_GAP: f32 = 8.0;

/// Whether a press on `hit` does something: not beside everything, not
/// between a sheet's parts, and not on a graph, which zooms at the wheel,
/// nor on a row's label, which only shows its path.
fn presses(hit: Option<Hit>) -> bool {
    !matches!(hit, None | Some(Hit::Sheet | Hit::Plot(_) | Hit::Label(_)))
}

/// What a press or a key on the window asks of the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum Response {
    Nothing,
    /// Something in the window changed, and only in it.
    Redraw,
    /// Close the window, which leaves tonish running.
    Close,
    /// Open the shell's command line, as `tonish msg vim` does, from which
    /// `:q` closes the window.
    CommandLine,
    /// Set these settings, together.
    Change(Vec<(&'static str, Value)>),
    /// Drop what the window set for these settings, and what is inside
    /// each, so that the user's file decides again.
    Unset(Vec<&'static str>),
    /// Change the profiles, which the shell owns.
    Profile(crate::profiles::Act),
}

/// The window's own state: the area that shows, the tab marked in each
/// and how far each is scrolled, what the search holds, a slider while it
/// is held, a picker while it is open, and what the pointer is on.
#[derive(Debug, Default)]
pub struct Settings {
    area: usize,
    /// The part of each area whose tab is marked, kept while another area
    /// shows. It is stored rather than worked out from the scroll, which
    /// would need the window's size wherever the part is asked for:
    /// [`Settings::follow`] moves it as a hand scrolls the page.
    part: [usize; AREAS.len()],
    /// The sizes the window was last drawn at, which a press lands on.
    m: Metrics,
    /// How far each area is scrolled, kept while another shows; what the
    /// search found; and the areas, in a window too short for them all.
    scroll: [Scroll; AREAS.len()],
    found_scroll: Scroll,
    side_scroll: f32,
    /// The widgets' index shows in the page's room, in place of the area's
    /// parts, and how far it is scrolled.
    index: bool,
    index_scroll: Scroll,
    /// The time the scroll last moved at, for its next step.
    stepped: Option<Instant>,
    /// What the search's field holds, which the main column shows the rows
    /// found by while it is not blank.
    query: String,
    /// How far the find bar's bottom edge has come down from the window's
    /// top: 0 with the bar wholly above the window, and
    /// [`Settings::find_out`] out.
    find_drop: f32,
    /// The find bar is on its way, as of the last frame or of the Ctrl+F
    /// that sent it: a bar that starts to move without either takes its
    /// first step in no time, since the time since the last frame, which
    /// may be long, would leap most of the way.
    find_going: bool,
    /// The sidebar, folded behind its button in a narrow window, is out
    /// over the page.
    drawer: bool,
    /// Measured as the window is drawn: the width of each part's name, for
    /// its tab, and of each row's label, for the room it leaves its
    /// control, by the text, both at the labels' size; of each row's label
    /// with its path after it, by the row's path, for the room that shows
    /// the path; and of the widest word of each choice, by its row's path,
    /// for its segments.
    widths: HashMap<&'static str, f32>,
    names: HashMap<&'static str, f32>,
    widest: HashMap<&'static str, f32>,
    /// The font, its weight and its size, that the names' widths and the
    /// lines of what each setting does were measured in.
    measured: Option<(String, u16, u32)>,
    /// The rows that don't apply with the settings the window was last
    /// drawn with, by their paths, which the layout leaves out: it has no
    /// settings to ask a row's `when` with, as finding what a press is on
    /// has none.
    left_out: HashSet<&'static str>,
    /// The motions whose animation shows, by their paths, and since when, one
    /// at the most for each part: the last of its own the pointer was on,
    /// which stays as the pointer goes to read about it.
    focus: Vec<(&'static str, Instant)>,
    /// Whether an animation of the motions was in sight as the window was
    /// last drawn.
    staged: bool,
    /// The lines what each row does takes, by its path and the width it is
    /// set in, and the palette's note, by its words, measured as the rows
    /// are drawn, so that the layout, which hit-testing needs without a
    /// font, gives each row the room its words take.
    lines: HashMap<(&'static str, u32), usize>,
    /// The width of each widget's title in its chip in the palette, by the
    /// widget's name, and of what a spacer's chip says of a kind the bar
    /// holds none of, by the words, measured as the window is drawn.
    titles: HashMap<&'static str, f32>,
    /// The text field being typed into, if one is, and the one typed into
    /// last, which a click on a code types into.
    editing: Option<Edit>,
    last: Option<&'static str>,
    /// Where the caret goes between the characters of the field being typed
    /// into, from the start of its text, as its font set them at its last
    /// draw, for a press in it, which has no font.
    carets: Vec<f32>,
    /// A slider while it is held, as it was on the monitor when pressed,
    /// and the value under the pointer.
    held: Option<(&'static Row, Slider, f32)>,
    /// The setting last changed with a slider, and what it was before.
    changed: Option<(&'static str, Value)>,
    picking: Option<Kind>,
    /// The colour schemes are open.
    schemes: bool,
    /// The shell's profiles, as it last handed them over; none with the
    /// built-in settings.
    profiles: Option<crate::profiles::Profiles>,
    /// The profiles' sheet is open, with the profiles, the active one
    /// first, as listed when it opened or the profiles last changed.
    profile_list: Option<Vec<String>>,
    /// The sheet of colours is open, for the row of this setting.
    painting: Option<&'static str>,
    /// The colours an override can be added for are open, the light
    /// side's where true.
    overriding: Option<bool>,
    /// The colours the window was last drawn in, and the user's own, as
    /// the settings were last taken, which the sheet of colours offers.
    theme: Option<crate::theme::Theme>,
    palette: Vec<renderer::Rgba>,
    /// The scheme the settings name, as its palette has it, without the
    /// overrides, as the settings were last taken: the overrides' rows and
    /// their sheet show its colours.
    own: Option<crate::theme::schemes::Scheme>,
    /// The colour the picker of any colour shows, while it is open in the
    /// sheet, the part of it held, and its pixels as last drawn.
    mixing: Option<mixer::Hsv>,
    /// The colour the picker's steps' buttons started from, and the steps
    /// they have made from it: as many steps back give that colour again,
    /// which a step from each colour on the way, rounded to its channels,
    /// would not.
    stepped_from: Option<(renderer::Rgba, steps::Steps)>,
    held_mix: Option<mixer::Mix>,
    swatches: Option<mixer::Swatches>,
    /// How far down each memory part's list is scrolled, in pixels.
    mem_scroll: [f32; 3],
    /// What the list of fonts keeps while it is open, from its opening, and
    /// what its keys set last, which may wait for them to rest.
    font_open: fontlist::Opened,
    font_keyed: Option<fontlist::Keyed>,
    /// While the list of fonts is open, how far it is scrolled, and the
    /// family's row that opened it, by its path.
    font_list: Option<f32>,
    font_row: Option<&'static str>,
    /// The scrollbar held, while its thumb is dragged.
    bar: Option<layout::Bar>,
    /// Where down the window the gauge of the page's parts was pressed,
    /// until the pointer leaves that spot: the press glides to a part, and
    /// only a drag from it takes the page along.
    gauge_from: Option<f32>,
    /// The seconds left of the tag by the gauge that names the part at the
    /// top, in a window too narrow for the names beside the gauge: it
    /// shows while the page scrolls and a moment after.
    tag_left: f32,
    /// The widgets in the bar's parts, and the spacers' widths, as the
    /// window was last drawn; a spacer's flag on the ruler while it is
    /// held; a widget or a spacer while it is dragged, and the line that
    /// marks where it would go; the part whose picker is open; and the kind
    /// of spacer a click on a spacer or a press on its flag lit.
    lists: arrange::Lists,
    spacers: [f32; 3],
    flag_held: Option<arrange::Held>,
    dragging: Option<arrange::Drag>,
    marker: Option<arrange::Marker>,
    adding: Option<usize>,
    spacer_lit: Option<usize>,
    hovered: Option<Hit>,
    /// Where the pointer is on the window, while it is on it.
    pointer: Option<(f32, f32)>,
    /// The row the card beside the column describes, by its path, where
    /// the window has room for it: the last the pointer was on in the
    /// column, which stays while the pointer crosses to the card.
    described: Option<&'static str>,
    /// The shipped settings, which the card says a setting's shipped value
    /// from: evaluated once for each opening of the window, as the card
    /// first shows, rather than for every row it describes.
    shipped: Option<Box<Config>>,
    /// The lines each text on the card takes, by the text and the width it
    /// is set in, measured as the card is drawn, as `lines` are of the rows.
    said: HashMap<(String, u32), usize>,
    /// The zooms of the About area's graphs, and whether the graphs were in
    /// sight as the window was last drawn.
    plots: board::Plots,
    plotted: bool,
    previews: preview::Previews,
    presets: nzxt::Presets,
}

impl Settings {
    pub fn show_about(&mut self) {
        self.area = areas::ABOUT;
        self.index = false;
        self.clear_search();
    }

    /// Shows widget `name`'s part, from its heading, as a click on the
    /// widget among the bar's does, in a window `size` large: a panel's
    /// button opens it for what the panel has no room for.
    pub fn show_widget(&mut self, name: &str, size: (f32, f32)) {
        self.clear_search();
        self.drawer = false;
        self.open_widget(name, size);
    }

    /// Whether it shows the About area, whose figures change as it is
    /// drawn.
    pub fn live(&self) -> bool {
        self.area == areas::ABOUT && !self.searching() && !self.index
    }

    /// The motions' animation runs while it is in sight, a graph of the
    /// About area zooms until it has come to rest, a preview in sight
    /// replays until it has, and a GIF under the pointer plays.
    pub fn animating(&self) -> bool {
        self.staged
            || (self.plotted && self.plots.moving())
            || self.previews.moving()
            || crate::widgets::nzxt::previewing()
    }

    /// Whether a graph of the About area slides as time passes: one in
    /// sight that follows now, which has the window drawn as often as a
    /// panel's graph slides.
    pub fn sliding(&self) -> bool {
        self.live() && self.plotted && self.plots.following()
    }

    pub fn holding(&self) -> bool {
        self.held.is_some()
            || self.bar.is_some()
            || self.dragging.is_some()
            || self.held_mix.is_some()
            || self.holding_block()
            || self.flag_held.is_some()
    }

    /// The value under the pointer while row `path`'s slider is held.
    fn held(&self, path: &str) -> Option<f32> {
        self.held
            .filter(|(row, ..)| row.path == path)
            .map(|(_, _, v)| v)
    }

    /// The preset or the choice of `row` whose button the pointer is on,
    /// where its animation shows one of them at a time.
    fn tried(&self, row: &Row) -> Option<Value> {
        (demo::one_at_a_time(row)
            .then(|| row.control.options())?
            .iter())
        .enumerate()
        .find(|&(i, _)| self.lit(Hit::Segment(row.path, i)))
        .map(|(_, (_, v))| Value::Text((*v).into()))
    }

    /// Whether a press at `at`, on the window `card`, does something, where
    /// [`Settings::cursor`] shows a hand.
    #[cfg(test)]
    pub fn pressable(&self, at: (f32, f32), card: [Point; 2], changes: &Changes) -> bool {
        let (local, size) = local(at, card);
        presses(self.hit(local, size, changes))
    }

    /// The cursor at `at` on the window `card`: a hand that grabs over what
    /// can be dragged, a closed one while it is, and a pointing one over
    /// what a press does something with.
    pub fn cursor(&self, at: (f32, f32), card: [Point; 2], changes: &Changes) -> engine::Cursor {
        if self.dragging.as_ref().is_some_and(arrange::Drag::moved)
            || self.holding_block()
            || self.flag_held.is_some()
        {
            return engine::Cursor::Grabbing;
        }
        let (local, size) = local(at, card);
        match self.hit(local, size, changes) {
            Some(Hit::Ruler(_) | Hit::Entry(..) | Hit::Palette(_) | Hit::PaletteSpacer(_)) => {
                engine::Cursor::Grab
            }
            Some(Hit::Nzxt(nzxt::Hit::Curve(_, nzxt::curve::Hit::Handle(_)))) => {
                engine::Cursor::Grab
            }
            hit if presses(hit) => engine::Cursor::Pointer,
            _ => engine::Cursor::Default,
        }
    }

    /// The pointer moved to `at` on the window `card`, or with `None` left
    /// it.
    /// Returns whether what lights up under it changed, which needs a frame.
    pub fn hover(&mut self, at: Option<(f32, f32)>, card: [Point; 2], changes: &Changes) -> bool {
        self.pointer = at;
        let (local, size) = local(at.unwrap_or((-1.0, -1.0)), card);
        // Before what is under the pointer, which may be the card's Reset.
        let described = at.and_then(|_| self.describing(local, size));
        let mut changed = std::mem::replace(&mut self.described, described) != described;
        let hit = at.and_then(|_| self.hit(local, size, changes));
        changed |= std::mem::replace(&mut self.hovered, hit) != hit;
        // The pointer moves the list of fonts' highlight, which the keys
        // move on from, and which stays where the pointer leaves the lines.
        if let Some(Hit::FontItem(i)) = hit {
            changed |= self.font_open.line.replace(i) != Some(i);
        }
        // A graph lights the column under the pointer, another as it moves.
        changed |= matches!(hit, Some(Hit::Plot(_)));
        // A slider held keeps its own, wherever the drag goes.
        if !self.sheet_open()
            && self.held.is_none()
            && let Some(row) = self.row_at(local, size)
            && demo::shows(row.path)
            && !self.focus.iter().any(|(path, _)| *path == row.path)
        {
            self.look_at(row, Instant::now());
            // Another motion looked at drops the last one's comparison.
            if self
                .changed
                .as_ref()
                .is_some_and(|(path, _)| *path != row.path)
            {
                self.changed = None;
            }
            changed = true;
        }
        changed
    }

    /// The wheel's `notches` at `at` on the window `card`, down being
    /// positive, zoom the graph of the About area under the pointer, as
    /// [`Widget::zoom_panel`](crate::widgets::Widget::zoom_panel) zooms a
    /// panel's. Returns whether a graph was there, which keeps the wheel
    /// from scrolling the page too.
    pub fn zoom(
        &mut self,
        at: (f32, f32),
        card: [Point; 2],
        notches: f32,
        changes: &Changes,
    ) -> bool {
        let (local, size) = local(at, card);
        let Some(Hit::Plot(i) | Hit::Live(i)) = self.hit(local, size, changes) else {
            return false;
        };
        self.plots.0[i].wheel(notches, at.0);
        true
    }

    /// A press at `at` on the window `card`, on a monitor `screen` large.
    pub fn press(
        &mut self,
        at: (f32, f32),
        card: [Point; 2],
        config: &Config,
        screen: (f32, f32),
        changes: &Changes,
    ) -> Response {
        let (local, size) = local(at, card);
        let hit = self.hit(local, size, changes);
        // A press elsewhere than in the field being typed into sets what it
        // says, as Enter would, or where that is wrong, leaves it as it was.
        if let Some(edit) = &self.editing
            && hit != Some(edit.hit())
            && !matches!(hit, Some(Hit::Code(_)))
        {
            if edit.field != field::Field::Search {
                return self.commit(false);
            }
            // The search has taken every key already, so the press only
            // leaves its field, and does what it lands on besides. The find
            // bar's ring goes, and the bar itself where it holds nothing,
            // which a press on what does nothing would leave undrawn.
            self.editing = None;
            return match self.press_on(hit, local, size, config, screen) {
                Response::Nothing => Response::Redraw,
                response => response,
            };
        }
        self.press_on(hit, local, size, config, screen)
    }

    /// A press on `hit`, at `local` in a window `size` large, once it has
    /// left the text field it may have been typed into.
    fn press_on(
        &mut self,
        hit: Option<Hit>,
        local: (f32, f32),
        size: (f32, f32),
        config: &Config,
        screen: (f32, f32),
    ) -> Response {
        let out = self.put_out(hit);
        match self.press_hit(hit, local, size, config, screen) {
            Response::Nothing if out => Response::Redraw,
            response => response,
        }
    }

    /// As [`Settings::press_on`], once the lit kind of spacer is out where
    /// the press is elsewhere.
    fn press_hit(
        &mut self,
        hit: Option<Hit>,
        local: (f32, f32),
        size: (f32, f32),
        config: &Config,
        screen: (f32, f32),
    ) -> Response {
        // Folded out over the page, the sidebar goes back at a press beside
        // it, which does no more than that.
        if self.drawer && self.folded(size) && !self.sheet_open() && hit.is_none() {
            self.drawer = false;
            return Response::Redraw;
        }
        if let Some(kind) = self.picking {
            return self.press_picker(kind, hit, config);
        }
        if self.schemes {
            return self.press_schemes(hit);
        }
        if self.profile_list.is_some() {
            return self.press_profiles(hit, local, size);
        }
        if let Some(path) = self.painting {
            return self.press_paint(path, hit, local, size, config);
        }
        if self.overriding.is_some() {
            return self.press_overriding(hit);
        }
        if let Some(k) = self.adding {
            return self.press_adding(k, hit);
        }
        if let Some(Hit::Bar(bar)) = hit {
            self.bar = Some(bar);
            self.drag_bar(bar, local, size);
            return Response::Redraw;
        }
        match hit {
            Some(Hit::Ruler(kind)) => return self.press_flag(kind, local),
            Some(Hit::Entry(part, i)) => {
                self.press_entry(part, i, local, size);
                return Response::Redraw;
            }
            Some(Hit::Palette(name)) => {
                self.press_chip(name, local, size);
                return Response::Redraw;
            }
            Some(Hit::PaletteSpacer(kind)) => {
                self.press_new_spacer(kind, local, size);
                return Response::Redraw;
            }
            Some(Hit::Add(part)) => {
                self.adding = Some(part);
                return Response::Redraw;
            }
            Some(Hit::RemoveSpacer(part, i)) => return self.remove_spacer(part, i),
            _ => {}
        }
        if self.font_list.is_some() {
            return self.press_fonts(hit);
        }
        match hit {
            None | Some(Hit::Sheet) | Some(Hit::Look(_)) | Some(Hit::Scheme(_))
            | Some(Hit::Paint(_)) | Some(Hit::Label(_)) => Response::Nothing,
            Some(Hit::AnyColour | Hit::Mix(_) | Hit::HexField | Hit::Keep | Hit::Step(..)) => {
                Response::Nothing
            }
            Some(Hit::SchemeButton) => {
                self.schemes = true;
                Response::Redraw
            }
            Some(Hit::ProfilesButton) => {
                self.open_profiles();
                Response::Redraw
            }
            Some(
                Hit::Profile(_)
                | Hit::ProfileNew
                | Hit::ProfileRename(_)
                | Hit::ProfileDelete(_)
                | Hit::ProfileField,
            ) => Response::Nothing,
            Some(Hit::PaintButton(path)) => {
                self.painting = Some(path);
                Response::Redraw
            }
            Some(Hit::AddOverride(light)) => {
                self.overriding = Some(light);
                Response::Redraw
            }
            Some(Hit::Override(_)) => Response::Nothing,
            Some(Hit::Unset(path)) => {
                // Reset, it has nothing to compare any more.
                if self.changed.as_ref().is_some_and(|(p, _)| *p == path) {
                    self.changed = None;
                }
                Response::Unset(row_of(path).map_or(vec![path], Row::paths))
            }
            Some(Hit::Area(i)) => {
                // The About area left, its graphs open as they first did
                // once it shows again, as a panel's does once it closed.
                if i != self.area {
                    self.plots.reset();
                    self.previews.reset();
                }
                self.area = i;
                // An area picked shows itself, in place of what the search
                // found or the widgets' index, and without the sidebar
                // over it.
                self.index = false;
                self.clear_search();
                self.drawer = false;
                self.refocus();
                Response::Redraw
            }
            Some(Hit::Index) => self.open_index(),
            Some(Hit::Tile(name)) => {
                self.open_widget(name, size);
                Response::Redraw
            }
            Some(Hit::Tab(i)) => self.glide_to(i, size),
            Some(Hit::Gauge(i)) => {
                self.bar = Some(layout::Bar::Gauge);
                self.gauge_from = Some(local.1);
                self.glide_to(i, size);
                Response::Redraw
            }
            Some(Hit::Menu) => {
                self.drawer = !self.drawer;
                Response::Redraw
            }
            Some(Hit::Quit) => Response::Close,
            Some(Hit::Search) => {
                self.press_search(local.0, size);
                Response::Redraw
            }
            Some(Hit::Plot(_)) => Response::Nothing,
            Some(Hit::Live(i)) => {
                self.plots.0[i].live();
                Response::Redraw
            }
            Some(Hit::Preview(which)) => {
                self.previews.replay(which);
                Response::Redraw
            }
            Some(Hit::MemPart(i)) => {
                crate::about::toggle_mem(i);
                self.mem_scroll[i] = 0.0;
                Response::Redraw
            }
            Some(Hit::Picker(kind)) => {
                self.picking = Some(kind);
                Response::Redraw
            }
            Some(Hit::FontButton(path)) => {
                self.open_fonts(size, config, path);
                Response::Redraw
            }
            Some(Hit::FontItem(_) | Hit::Bar(_)) => Response::Nothing,
            Some(
                Hit::Ruler(_)
                | Hit::Entry(..)
                | Hit::RemoveSpacer(..)
                | Hit::Add(_)
                | Hit::Palette(_)
                | Hit::PaletteSpacer(_)
                | Hit::Pick(_)
                | Hit::PickSpacer(_),
            ) => Response::Nothing,
            Some(Hit::Code(i)) => self.press_code(i, size, config),
            Some(Hit::Nzxt(hit)) => self.press_block(hit, config, size),
            Some(Hit::Field(path)) => self.press_field(path, local, size, config),
            Some(Hit::Choose(path)) => {
                let Some(Row {
                    control: Control::Path(_, choose),
                    get,
                    ..
                }) = row_of(path)
                else {
                    return Response::Nothing;
                };
                crate::chooser::open(path, *choose, get(config).text());
                Response::Redraw
            }
            Some(Hit::Button(path)) => {
                if let Some(Row {
                    control: Control::Button(_, press),
                    ..
                }) = row_of(path)
                {
                    press(config);
                }
                Response::Nothing
            }
            Some(Hit::Slider(path)) => {
                let Some(p) = self.placed(size, path) else {
                    return Response::Nothing;
                };
                let Control::Slider(s) = p.row.control else {
                    return Response::Nothing;
                };
                let s = s.on(screen, config.bar.orientation);
                self.held = Some((p.row, s, s.at(local.0, p.track)));
                Response::Redraw
            }
            Some(Hit::Corner(path, i)) => {
                let Some(Control::Slider(Slider {
                    corners: Some(corners),
                    ..
                })) = self.placed(size, path).map(|p| p.row.control)
                else {
                    return Response::Nothing;
                };
                let mut radii = (corners.get)(config);
                let most = largest(radii);
                radii[i] = match radii[i] {
                    r if r > 0.0 => 0.0,
                    _ if most > 0.0 => most,
                    _ => CORNER,
                };
                Response::Change(corners.changes(radii))
            }
            Some(Hit::Toggle(path)) => {
                let Some(p) = self.placed(size, path) else {
                    return Response::Nothing;
                };
                let on = (p.row.get)(config) == Value::Bool(true);
                Response::Change(change::of(p.row, Value::Bool(!on), config))
            }
            Some(Hit::Segment(path, i)) => {
                let Some(p) = self.placed(size, path) else {
                    return Response::Nothing;
                };
                if let Control::Place(widget) = p.row.control {
                    return self.set_place(widget, i);
                }
                let Some(&(_, value)) = p.row.control.options().get(i) else {
                    return Response::Nothing;
                };
                let chosen = Value::Text(value.into());
                if (p.row.get)(config) == chosen {
                    Response::Nothing
                } else {
                    Response::Change(change::of(p.row, chosen, config))
                }
            }
        }
    }

    /// A press on part `part`'s tab, its name beside the gauge or its
    /// stretch of the gauge, in a window `size` large: the page glides to
    /// the part's heading, and its tab is marked.
    fn glide_to(&mut self, part: usize, size: (f32, f32)) -> Response {
        let start = self.lay(size).start(part);
        if part == self.part_index() && self.scrolled().to == start {
            return Response::Nothing;
        }
        self.part[self.area] = part;
        self.pick(start);
        self.refocus();
        Response::Redraw
    }

    /// The scrollbar `bar` held with the pointer at `local` in a window
    /// `size` large: what it scrolls follows the thumb. Returns whether it
    /// moved.
    fn drag_bar(&mut self, bar: layout::Bar, (_, y): (f32, f32), size: (f32, f32)) -> bool {
        match bar {
            layout::Bar::Fonts => {
                let Some(top) = self.font_list else {
                    return false;
                };
                let now = self.list(size).dragged(top, y);
                self.font_list = Some(now);
                now != top
            }
            layout::Bar::Rows => self.drag_rows(y, size),
            layout::Bar::Gauge => self.drag_gauge(y, size),
        }
    }

    /// The pointer moved to `at` while a slider, the picker of colours, the
    /// scrollbar, a widget or a spacer's flag is held: what it holds
    /// follows. Returns whether that needs a frame.
    pub fn drag(&mut self, at: (f32, f32), card: [Point; 2]) -> bool {
        if let Some(part) = self.held_mix {
            let (local, size) = local(at, card);
            return self.mix_to(part, local, self.sheet(size));
        }
        if self.dragging.is_some() {
            let (local, size) = local(at, card);
            return self.drag_widget(local, size);
        }
        if self.flag_held.is_some() {
            let (local, size) = local(at, card);
            return self.drag_flag(local, size);
        }
        if self.holding_block() {
            let (local, size) = local(at, card);
            return self.drag_block(local, size);
        }
        if let Some(bar) = self.bar {
            let (local, size) = local(at, card);
            return self.drag_bar(bar, local, size);
        }
        let Some((row, s, v)) = self.held else {
            return false;
        };
        let (local, size) = local(at, card);
        let Some(p) = self.placed(size, row.path) else {
            return false;
        };
        let now = s.at(local.0, p.track);
        self.held = Some((row, s, now));
        now != v
    }

    /// The button went up: a slider, the picker of colours or a spacer's
    /// flag held sets its setting to where it was let go.
    pub fn release(&mut self, config: &Config) -> Response {
        if self.held_mix.is_some() {
            return self.let_go_mix();
        }
        if self.bar.take().is_some() {
            return Response::Redraw;
        }
        if self.dragging.is_some() {
            return self.drop_widget();
        }
        if let Some(response) = self.release_block() {
            return response;
        }
        if let Some(response) = self.release_flag(config) {
            return response;
        }
        let Some((row, s, v)) = self.held.take() else {
            return Response::Nothing;
        };
        let now = Value::Number(s.setting(v));
        // What it was, for its animation to show beside what it is. A
        // radius has none.
        let was = (row.get)(config);
        if s.corners.is_none() && was != now {
            self.changed = Some((row.path, was));
        }
        Response::Change(change::of(row, now, config))
    }
}
