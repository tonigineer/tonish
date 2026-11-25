//! The settings, which a right-click on the bar opens in the middle of the
//! monitor: a modal [card](crate::liquid::Card), laid out as pleama's
//! settings are: a sidebar of pages, and a page of several tabs as one
//! column of their sections, folded until unfolded, under a strip of the
//! tabs, which scrolls, in `scroll.rs`. In each section, groups of rows,
//! each a setting with a slider, a toggle, a choice, a field, or a picker of
//! how the controls look or of the font, in `fontlist.rs`, from the tables
//! in `pages/`, and under each row what its setting does. The groups fill
//! two columns where the card is wide enough, and beside the motions'
//! settings is an animation of what the one under the pointer changes, from
//! `demo/`, which runs only while it is in sight. They grow with the font,
//! by the sizes in `metrics.rs`.
//!
//! What it changes goes to [`Changes`], over the user's file, and applies at
//! once: toggles, choices and picks as they are pressed, sliders as they are
//! let go, so that the bar is not built again at every pixel of a drag. An
//! arrow before a setting it changed drops that change again.
//!
//! One layout, in `layout.rs`, the rows of a page and the rectangles beside
//! them, both draws the panel, in `draw.rs`, and finds what the pointer is
//! on, so that the two never drift apart.

mod board;
mod demo;
mod draw;
mod field;
mod fontlist;
mod layout;
mod metrics;
mod mixer;
mod pages;
mod paints;
mod picker;
mod presets;
mod profiles;
mod schemes;
mod scroll;
#[cfg(test)]
mod tests;

#[cfg(test)]
impl Settings {
    /// For the shell's tests, which press it: the middle of row `path`'s
    /// text field on the card `card`, shown and scrolled to as the settings'
    /// own tests show a row.
    pub(crate) fn field_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::field_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// For the shell's tests: row `path` on a card `size` large, its
    /// section unfolded and scrolled to.
    pub(crate) fn show(&mut self, path: &str, size: (f32, f32)) {
        tests::show_on(self, size, path);
    }

    /// For the shell's tests: how many columns the groups fill on a card
    /// `size` large.
    pub(crate) fn columns_on(&self, size: (f32, f32)) -> usize {
        self.columns(size).len()
    }

    /// As [`Settings::field_on`], the middle of the toggle of row `path`.
    pub(crate) fn toggle_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::toggle_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// As [`Settings::field_on`], the middle of the dot before row `path`,
    /// which the panel shows once it set the row.
    pub(crate) fn unset_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::dot_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// As [`Settings::field_on`], the middle of the button of family row
    /// `path`, which opens the list of fonts.
    pub(crate) fn font_button_on(&mut self, path: &str, card: [Point; 2]) -> (f32, f32) {
        let size = (card[1].x - card[0].x, card[1].y - card[0].y);
        let [a, b] = layout::picker_rect(&tests::show_on(self, size, path));
        (card[0].x + (a.x + b.x) / 2.0, card[0].y + (a.y + b.y) / 2.0)
    }

    /// The middle of family `i`'s line in the open list of fonts, on the
    /// card `card`.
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
use field::Edit;
use layout::{Hit, local};
use pages::{CORNER, Control, Kind, PAGES, Row, Slider, largest, round_corners, row_of};
use scroll::Scroll;

pub use metrics::Metrics;

/// How far in from the edges of their room the rows and the tabs fade, at
/// most: the rows where more of them lie beyond, the tabs where the strip
/// runs on past its room.
const ROWS_FADE: f32 = 16.0;
const STRIP_FADE: f32 = 28.0;
/// The narrowest each of two columns of groups is, and the widest the motions'
/// animation is alone in a column. They keep their size as the font grows, as
/// the controls do.
const TWO_COLUMNS: f32 = 520.0;
const STAGE: f32 = 640.0;
/// A choice's segment, the small bar of corners before a radius's slider
/// and the room between it and the track, and a colour's swatch, its
/// radius and the room each takes along its row: controls, which keep their
/// own size.
const SEGMENT: f32 = 70.0;
const CORNERS_BOX: (f32, f32) = (30.0, 18.0);
const CORNERS_GAP: f32 = 12.0;
const SWATCH: f32 = 26.0;
const SWATCH_R: f32 = 8.0;
/// Between an open picker and the button it hangs from.
const SHEET_GAP: f32 = 6.0;

/// What a press on the panel does.
#[derive(Clone, Debug, PartialEq)]
pub enum Response {
    Nothing,
    /// Something on the panel changed, and only on it.
    Redraw,
    Close,
    /// Set these settings, together.
    Change(Vec<(&'static str, Value)>),
    /// Drop what the panel set for these settings, and what is inside each,
    /// so that the user's file decides again.
    Unset(Vec<&'static str>),
    /// Change the profiles, which the shell owns.
    Profile(crate::profiles::Act),
}

/// The panel's own state: the page it shows and how far each page is
/// scrolled, a slider while it is held, a picker while it is open, and what
/// the pointer is on.
#[derive(Debug, Default)]
pub struct Settings {
    page: usize,
    /// The sizes the panel was last drawn at, which a press lands on.
    m: Metrics,
    /// Each page's, kept while another page shows.
    scroll: [Scroll; PAGES.len()],
    /// The time the scroll last moved at, for its next step.
    stepped: Option<Instant>,
    /// The width of each tab's name, measured as the panel is drawn.
    widths: HashMap<&'static str, f32>,
    /// The width of each row's label, by its path, measured likewise.
    labels: HashMap<&'static str, f32>,
    /// The font, its weight and its size, that the names' widths and the
    /// lines of what each setting does were measured in.
    measured: Option<(String, u16, u32)>,
    /// The sections unfolded, by page and tab; all are folded at first.
    open: HashSet<(usize, usize)>,
    /// The motion whose animation shows, by its path, and since when: the last
    /// one the pointer was on, which stays as the pointer goes to read about
    /// it.
    focus: Option<(&'static str, Instant)>,
    /// Whether the motions' animation was in sight as the panel was last
    /// drawn.
    staged: bool,
    /// The lines what each row does takes, by its path and the width it is
    /// set in, measured as the rows are drawn, so that
    /// the layout, which hit-testing needs without a font, gives each row
    /// the room its words take.
    lines: HashMap<(&'static str, u32), usize>,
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
    /// On the Bar page: how long each widget is in the strip, which draws it as
    /// the bar does, measured as the panel was drawn.
    widget_lengths: HashMap<String, f32>,
    /// The bar's thickness, as the parts were last taken, which the strip
    /// draws the bar at.
    bar_thickness: f32,
    /// The workspaces' kind of mark, as the parts were last taken, which
    /// picks the one of their looks' rows that shows.
    marks: String,
    /// The chip last clicked, by its part and its place there, which a
    /// name can't tell among spacers of one width.
    chosen: Option<(usize, usize)>,
    /// The size of the panel of the widget whose settings show, measured as
    /// it was drawn.
    preview_size: Option<(f32, f32)>,
    /// Whether it shows a widget's panel, whose figures change as it is
    /// drawn.
    previewing: bool,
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
    /// The colours the panel was last drawn in, and the user's own, as the
    /// parts were last taken, which the sheet of colours offers.
    theme: Option<crate::theme::Theme>,
    palette: Vec<renderer::Rgba>,
    /// The colour the picker of any colour shows, while it is open in the
    /// sheet, the part of it held, and its pixels as last drawn.
    mixing: Option<mixer::Hsv>,
    held_mix: Option<mixer::Mix>,
    swatches: Option<mixer::Swatches>,
    /// Whether the traffic and the updates' levels have colours of their
    /// own, as the parts were last taken, which shows their colours' rows.
    net_custom: bool,
    updates_custom: bool,
    /// How far down each memory part's list is scrolled, in pixels.
    mem_scroll: [f32; 3],
    /// While the list of fonts is open, how far it is scrolled, and the
    /// family's row that opened it, by its path.
    font_list: Option<f32>,
    font_row: Option<&'static str>,
    /// The scrollbar held, while its thumb is dragged.
    bar: Option<layout::Bar>,
    /// The widgets in the bar's parts, as the panel was last drawn, the
    /// widget whose settings show, by its name, and a chip while dragged.
    /// The fourth, the widgets on no part.
    parts: [Vec<String>; 4],
    selected: Option<String>,
    dragging: Option<widgets::Drag>,
    hovered: Option<Hit>,
    /// Where the pointer is on the monitor, while it is on the card.
    pointer: Option<(f32, f32)>,
}

impl Settings {
    pub fn show_about(&mut self) {
        self.page = pages::ABOUT;
    }

    /// Whether it shows the About page, whose figures change as it is
    /// drawn.
    pub fn live(&self) -> bool {
        self.page == pages::ABOUT || self.previewing
    }

    /// Where their heading has the button that closes them, from the top
    /// right corner of their card, `width` wide.
    pub fn button(&self, width: f32) -> (f32, f32) {
        let [c0, c1] = layout::close_rect(self.m, width);
        (width - (c0.x + c1.x) / 2.0, (c0.y + c1.y) / 2.0)
    }

    /// The motions' animation runs while it is in sight.
    pub fn animating(&self) -> bool {
        self.staged
    }

    pub fn holding(&self) -> bool {
        self.held.is_some()
            || self.bar.is_some()
            || self.dragging.is_some()
            || self.held_mix.is_some()
    }

    /// The value under the pointer while row `path`'s slider is held.
    fn held(&self, path: &str) -> Option<f32> {
        self.held
            .filter(|(row, ..)| row.path == path)
            .map(|(_, _, v)| v)
    }

    /// Whether a press at `at`, on the card `card`, does something, for the
    /// cursor that says so.
    pub fn pressable(&self, at: (f32, f32), card: [Point; 2], changes: &Changes) -> bool {
        let (local, size) = local(at, card);
        !matches!(self.hit(local, size, changes), None | Some(Hit::Sheet))
    }

    /// The pointer moved to `at` on the card `card`, or with `None` left it.
    /// Returns whether what lights up under it changed, which needs a frame.
    pub fn hover(&mut self, at: Option<(f32, f32)>, card: [Point; 2], changes: &Changes) -> bool {
        self.pointer = at;
        let (local, size) = local(at.unwrap_or((-1.0, -1.0)), card);
        let hit = at.and_then(|_| self.hit(local, size, changes));
        let mut changed = std::mem::replace(&mut self.hovered, hit) != hit;
        // A slider held keeps its own, wherever the drag goes.
        if self.picking.is_none()
            && !self.schemes
            && self.profile_list.is_none()
            && self.painting.is_none()
            && self.held.is_none()
            && let Some(row) = self.row_at(local, size)
            && demo::shows(row.path)
            && self.focus.is_none_or(|(path, _)| path != row.path)
        {
            self.focus = Some((row.path, Instant::now()));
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

    /// A press at `at` on the monitor, `screen` large, on the card
    /// `[p0, _]`.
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
            return self.commit(false);
        }
        if let Some(kind) = self.picking {
            return self.press_picker(kind, hit);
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
        if let Some(Hit::Bar(bar)) = hit {
            self.bar = Some(bar);
            self.drag_bar(bar, local, size);
            return Response::Redraw;
        }
        if let Some(Hit::Chip(part, i)) = hit {
            self.press_chip(part, i, local, size);
            return Response::Redraw;
        }
        if let Some(Hit::AddSpacer) = hit {
            return self.add_spacer();
        }
        if let Some(Hit::RemoveSpacer) = hit {
            return self.remove_spacer();
        }
        if self.font_list.is_some() {
            return self.press_fonts(hit);
        }
        match hit {
            None | Some(Hit::Sheet) | Some(Hit::Look(_)) | Some(Hit::Scheme(_))
            | Some(Hit::Paint(_)) => Response::Nothing,
            Some(Hit::AnyColour | Hit::Mix(_) | Hit::HexField | Hit::Keep) => Response::Nothing,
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
            Some(Hit::Unset(path)) => {
                // Reset, it has nothing to compare any more.
                if self.changed.as_ref().is_some_and(|(p, _)| *p == path) {
                    self.changed = None;
                }
                Response::Unset(row_of(path).map_or(vec![path], Row::paths))
            }
            Some(Hit::Page(i)) if i == self.page => Response::Nothing,
            Some(Hit::Page(i)) => {
                self.page = i;
                self.refocus(self.tab(size));
                Response::Redraw
            }
            Some(Hit::Tab(i)) if self.show_section(i, size) => Response::Redraw,
            Some(Hit::Tab(_)) => Response::Nothing,
            Some(Hit::Heading(i)) => {
                self.fold(i, size);
                Response::Redraw
            }
            Some(Hit::Span(i)) => {
                crate::about::set_span(i);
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
            Some(Hit::FontItem(_)) | Some(Hit::Bar(_)) | Some(Hit::Chip(..)) => Response::Nothing,
            Some(Hit::AddSpacer | Hit::RemoveSpacer) => Response::Nothing,
            Some(Hit::Code(i)) => self.press_code(i, size, config),
            Some(Hit::Field(path)) => self.press_field(path, local, size, config),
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
                Response::Change(vec![(path, Value::Bool(!on))])
            }
            Some(Hit::Segment(path, i)) => {
                let Some(p) = self.placed(size, path) else {
                    return Response::Nothing;
                };
                let Some(&(_, value)) = p.row.control.options().get(i) else {
                    return Response::Nothing;
                };
                let chosen = Value::Text(value.into());
                let change = match p.row.control {
                    Control::Presets(presets) => presets::changes(&presets[i].animation),
                    _ => vec![(path, chosen.clone())],
                };
                if (p.row.get)(config) == chosen {
                    Response::Nothing
                } else {
                    Response::Change(change)
                }
            }
        }
    }

    /// The scrollbar `bar` held with the pointer at `local` on a card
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
        }
    }

    /// The pointer moved to `at` while a slider, the picker of colours, the
    /// scrollbar or a chip is held: what it holds follows. Returns whether
    /// that needs a frame.
    pub fn drag(&mut self, at: (f32, f32), card: [Point; 2]) -> bool {
        if let Some(part) = self.held_mix {
            let (local, size) = local(at, card);
            return self.mix_to(part, local, self.sheet(size));
        }
        if self.dragging.is_some() {
            let (local, size) = local(at, card);
            return self.drag_chip(local, size);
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

    /// The button went up: a slider or the picker of colours held sets its
    /// setting to where it was let go.
    pub fn release(&mut self, config: &Config) -> Response {
        if self.held_mix.is_some() {
            return self.let_go_mix();
        }
        if self.bar.take().is_some() {
            return Response::Redraw;
        }
        if self.dragging.is_some() {
            return self.drop_chip();
        }
        match self.held.take() {
            Some((
                _,
                Slider {
                    corners: Some(c), ..
                },
                v,
            )) => Response::Change(c.changes(round_corners((c.get)(config), v))),
            Some((row, s, v)) => {
                let now = Value::Number(s.setting(v));
                // What it was, for its animation to show beside what it is.
                let was = (row.get)(config);
                if was != now {
                    self.changed = Some((row.path, was));
                }
                Response::Change(vec![(row.path, now)])
            }
            None => Response::Nothing,
        }
    }
}
