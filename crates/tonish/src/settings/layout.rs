use std::time::Instant;

use renderer::Point;

use super::areas::{AREAS, Area, Board, Control, Kind, Part, Preview, Row};
use super::picker::look_rect;
use super::scroll::{Run, Scroll, slide};
use super::*;
use crate::changes::Changes;
use crate::looks;

/// What the pointer is on: what a press does, and what lights up under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    /// An area in the sidebar, a part's tab over the page, and the button
    /// the sidebar folds behind in a narrow window.
    Area(usize),
    /// The Widgets heading in the sidebar, which opens the widgets' index,
    /// and a widget's tile in it, by the widget's name.
    Index,
    Tile(&'static str),
    Tab(usize),
    Menu,
    /// The ✕ at the end of the title's line, which closes the window.
    Quit,
    /// The find bar, which finds a setting, while Ctrl+F has brought it
    /// down over the page.
    Search,
    /// The button that opens the list of fonts, and a family in it.
    FontButton(&'static str),
    FontItem(usize),
    /// A scrollbar, the page's or the list of fonts'.
    Bar(Bar),
    /// A part's stretch of the gauge at the column's end, by the part's
    /// place.
    Gauge(usize),
    /// In the editor of the bar's widgets: a kind of spacer's flag on the
    /// ruler, by its kind; entry `usize` of part `usize`, a widget or a
    /// spacer; the cross that removes a spacer, by its part and its place
    /// there; a part's +; a widget's chip in the palette, by its name, and
    /// a spacer's, by its kind; and in the picker a part's + opens, a
    /// widget and a spacer.
    Ruler(usize),
    Entry(usize, usize),
    RemoveSpacer(usize, usize),
    Add(usize),
    Palette(&'static str),
    PaletteSpacer(usize),
    Pick(&'static str),
    PickSpacer(usize),
    Slider(&'static str),
    Toggle(&'static str),
    Segment(&'static str, usize),
    Picker(Kind),
    /// The arrow that drops what the window changed in a setting: in the
    /// page's column of arrows, in its group's margin beside the card, or
    /// the card's Reset.
    Unset(&'static str),
    /// A row's label and the path after it, which shows the path while the
    /// pointer is on it, and does nothing at a press.
    Label(&'static str),
    /// Corner `usize`, top left first, of the small bar before a radius's
    /// slider.
    Corner(&'static str, usize),
    /// A text field.
    Field(&'static str),
    /// The button beside a path's text field that opens the file chooser
    /// for it.
    Choose(&'static str),
    /// A button row's button.
    Button(&'static str),
    /// One of the codes a part's text fields take.
    Code(usize),
    /// One of the looks in the open picker.
    Look(usize),
    /// A part of the memory in the About area, which a press opens and
    /// closes.
    MemPart(usize),
    /// A figure's graph in the About area, by its place, which lights the
    /// column under the pointer and zooms at the wheel; and the Live button
    /// of one zoomed into the past.
    Plot(usize),
    Live(usize),
    /// One of the previews, which a press plays again.
    Preview(Preview),
    /// The button that opens the colour schemes, and a scheme in them.
    SchemeButton,
    Scheme(usize),
    /// The button that opens the profiles; in them, a profile by its line,
    /// the button that makes a new one, a line's Rename and Delete, and
    /// the field its name is typed into.
    ProfilesButton,
    Profile(usize),
    ProfileNew,
    ProfileRename(usize),
    ProfileDelete(usize),
    ProfileField,
    /// The button that opens the sheet of colours for a setting, and a
    /// colour in it.
    PaintButton(&'static str),
    Paint(usize),
    /// A side's Add override, the light side's where true, and in the
    /// sheet it opens, one of the scheme's colours, by its role.
    AddOverride(bool),
    Override(crate::config::Role),
    /// In the sheet of colours: the + beside Yours, which opens the picker
    /// of any colour, a part of the picker, a button of it that changes its
    /// colour by a step along an axis, a step on where true, the field of
    /// its hex, and its button that keeps the colour among the user's own.
    AnyColour,
    Mix(super::mixer::Mix),
    Step(super::steps::Axis, bool),
    HexField,
    Keep,
    /// The open picker, between its looks.
    Sheet,
    /// On one of the NZXT presets' blocks.
    Nzxt(super::nzxt::Hit),
}

/// What a scrollbar scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bar {
    Rows,
    Fonts,
    /// The page's again, by the gauge of its parts.
    Gauge,
}

/// A row as laid out: its group's box, the middle of its first line, where
/// its label and its control are, its height with the line of what it does
/// below, and its slider's track, if it has one.
pub(super) struct Placed {
    pub(super) row: &'static Row,
    pub(super) group: [Point; 2],
    pub(super) middle: f32,
    pub(super) height: f32,
    pub(super) lines: usize,
    pub(super) track: (f32, f32),
    /// How wide each of its choice's segments is, as
    /// [`Settings::segment`] gives it.
    pub(super) segment: f32,
    /// How far its label is set in, for a row that hangs on another.
    pub(super) indent: f32,
    /// Where the arrow that drops its change ends across, where the window
    /// has no room for the card, as [`Settings::line_up_arrows`] gives it.
    pub(super) arrow: f32,
    top_y: f32,
    /// The window's sizes it was laid out at.
    pub(super) m: Metrics,
}

impl Placed {
    pub(super) fn top(&self) -> f32 {
        self.top_y
    }

    fn moved(mut self, dy: f32) -> Self {
        let [a, b] = self.group;
        self.group = rect(a.x, a.y + dy, b.x, b.y + dy);
        self.middle += dy;
        self.top_y += dy;
        self
    }
}

/// A group as it shows: under its title, the rows of it that apply.
pub(super) struct Shown {
    pub(super) title: String,
    pub(super) rows: Vec<&'static Row>,
}

/// A run of groups, laid out under everything before it: a part of the
/// area, by its place among the area's, under its heading; or, with no
/// part, what the search found.
pub(super) struct Section {
    pub(super) part: Option<usize>,
    pub(super) groups: Vec<Shown>,
}

/// What shows in the window's main column, laid out from the window's
/// top-left corner and scrolled as far as it is: the parts' headings, by
/// the parts' places, the groups, by their titles, their rows, and the
/// motions' animation.
pub(super) struct Laid {
    pub(super) headings: Vec<(usize, [Point; 2])>,
    pub(super) groups: Vec<(String, [Point; 2])>,
    pub(super) rows: Vec<Placed>,
    /// Where each part that holds motions shows their animation, by the
    /// part's place.
    pub(super) stages: Vec<(usize, [Point; 2])>,
    /// The top of the room, where the rows scroll away under an animation
    /// held there, so that it stays in sight of every slider it shows.
    pub(super) held: Option<[Point; 2]>,
    /// Where each part's heading starts down the page, unscrolled.
    pub(super) starts: Vec<(usize, f32)>,
    /// How high the page's groups are together, without the room after
    /// the last part that `run` holds.
    pub(super) content: f32,
    pub(super) run: Run,
}

/// The card beside the column that describes a row, laid out from the
/// window's top-left corner: the middle of its label's line and of its
/// path's, where the row shows one; where what the row does starts, and
/// its lines; what the row's setting is shipped with and what it takes,
/// where it has a value to type; and its Reset, where the window changed
/// it.
pub(super) struct Described {
    pub(super) row: &'static Row,
    pub(super) rect: [Point; 2],
    pub(super) label: f32,
    pub(super) path: Option<f32>,
    pub(super) about: (f32, usize),
    pub(super) facts: Option<Facts>,
    pub(super) reset: Option<[Point; 2]>,
}

/// A setting's shipped value and what it takes, in words, each with where
/// its lines start down the card and how many it takes, beside its name
/// from `x` across.
pub(super) struct Facts {
    pub(super) x: f32,
    pub(super) shipped: (String, f32, usize),
    pub(super) takes: (String, f32, usize),
}

/// A part's name beside its stretch of the gauge, where the window has the
/// room: its box, which takes the pointer.
pub(super) struct Mark {
    pub(super) part: usize,
    pub(super) name: [Point; 2],
}

/// A part's stretch of the gauge at the column's end: where it starts and
/// ends down the window, and where the part's heading and its end are down
/// the page, unscrolled.
pub(super) struct Stretch {
    pub(super) part: usize,
    pub(super) span: (f32, f32),
    pub(super) page: (f32, f32),
}

/// How wide the gauge of a page's parts is drawn, and how far after it
/// the parts' names start.
pub(super) const GAUGE: f32 = 8.0;
const NAME_GAP: f32 = 12.0;
/// How far after the column the gauge's middle runs down.
const GAUGE_AFTER: f32 = 7.0;
/// The widest figure the gauge's tag has, which its room is kept for.
pub(super) const THROUGH: &str = "100 %";

/// The names of a card's facts, before each.
pub(super) const SHIPPED: &str = "Shipped";
pub(super) const TAKES: &str = "Takes";

impl Laid {
    /// How far the page scrolls for part `part` to show from its heading,
    /// right under the strip: for a part none of whose rows applies, which
    /// has no heading, from the next part's; past the last heading, at the
    /// end; and on a page without headings, at the top.
    pub(super) fn start(&self, part: usize) -> f32 {
        let most = self.run.most();
        match self.starts.iter().find(|&&(p, _)| p >= part) {
            Some(&(_, start)) => start.min(most),
            None if self.starts.is_empty() => 0.0,
            None => most,
        }
    }

    /// The part at the top of the page scrolled `at`, as [`Settings::follow`]
    /// marks it; none on a page without headings.
    fn part_at(&self, at: f32) -> Option<usize> {
        let most = self.run.most();
        let (part, _) = if most > 0.0 && at >= most {
            self.starts.last()?
        } else {
            // A heading within a pixel of the strip is there, to the eye.
            self.starts.iter().rfind(|&&(_, start)| start <= at + 1.0)?
        };
        Some(*part)
    }
}

pub(super) fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> [Point; 2] {
    [Point::new(x0, y0), Point::new(x1, y1)]
}

pub(super) fn contains([p0, p1]: [Point; 2], (x, y): (f32, f32)) -> bool {
    (p0.x..p1.x).contains(&x) && (p0.y..p1.y).contains(&y)
}

/// `at` from the top-left corner of the window `[p0, p1]`, and the
/// window's size, which the layout follows.
pub(super) fn local(at: (f32, f32), [p0, p1]: [Point; 2]) -> ((f32, f32), (f32, f32)) {
    ((at.0 - p0.x, at.1 - p0.y), (p1.x - p0.x, p1.y - p0.y))
}

/// Where row `p`'s label starts across: at its group's inset, further in
/// for a row that hangs on another, and past a badge's tile.
pub(super) fn label_x(p: &Placed) -> f32 {
    p.group[0].x + p.m.inset() + p.indent + tile_room(p.row, p.m)
}

/// The room a badge's row keeps before its label and its words for its
/// tile; none on any other row.
fn tile_room(row: &Row, m: Metrics) -> f32 {
    match row.control {
        Control::Badge(_) => m.badge_tile() + m.badge_gap(),
        _ => 0.0,
    }
}

/// Badge row `p`'s tile, at its group's inset, level with the middle of
/// the label and its words together.
pub(super) fn tile_rect(p: &Placed) -> [Point; 2] {
    let (x, side) = (p.group[0].x + p.m.inset() + p.indent, p.m.badge_tile());
    let y = p.top() + (p.height - side) / 2.0;
    rect(x, y, x + side, y + side)
}

/// Where row `p`'s control starts across: the leftmost of what takes the
/// pointer, or its track, which a control without targets of its own has.
pub(super) fn control_start(p: &Placed) -> f32 {
    if let Control::Nzxt(block) = p.row.control {
        return super::nzxt::control_start(p, block);
    }
    (targets(p).iter())
        .map(|(_, [a, _])| a.x)
        .fold(p.track.0, f32::min)
}

/// The middle of row `p`'s first line, down the window: its label's, or
/// a block's, whose words lead it, their first line's.
pub(super) fn first_line(p: &Placed) -> f32 {
    if p.row.label.is_empty() {
        p.top() + p.m.about_line() / 2.0
    } else {
        p.middle
    }
}

/// The arrow that drops a changed setting where the window has no room
/// for the card: on the row's first line, where
/// [`Settings::line_up_arrows`] puts its end.
pub(super) fn arrow_rect(p: &Placed) -> [Point; 2] {
    let middle = first_line(p);
    rect(p.arrow - ARROW, middle - 10.0, p.arrow, middle + 10.0)
}

/// The arrow that drops a changed setting beside the card: in its group's
/// margin, before the label and a badge's tile, where the arrows of a
/// page stand in one column whatever their rows hold, and level with the
/// row's first line.
pub(super) fn margin_arrow_rect(p: &Placed) -> [Point; 2] {
    let (x, y) = (p.group[0].x + p.m.inset() / 2.0, first_line(p));
    let half = p.m.margin_arrow() / 2.0;
    rect(x - half, y - half, x + half, y + half)
}

pub(super) fn toggle_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let (w, h) = looks::TOGGLE;
    rect(x1 - w, p.middle - h / 2.0, x1, p.middle + h / 2.0)
}

pub(super) fn segment_rect(p: &Placed, i: usize, n: usize) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let x0 = x1 - n as f32 * p.segment + i as f32 * p.segment;
    let h = looks::CHOICE / 2.0;
    rect(x0, p.middle - h, x0 + p.segment, p.middle + h)
}

/// Whether `control` is a row of segments with a word each, as a choice is.
pub(super) fn segmented(control: Control) -> bool {
    matches!(
        control,
        Control::Choice(_) | Control::Presets(_) | Control::Place(_) | Control::Offers(..)
    )
}

/// The small bar before a radius's slider, whose corners pick which of the
/// bar's it rounds.
pub(super) fn corners_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.track.0 - CORNERS_GAP;
    let (w, h) = CORNERS_BOX;
    rect(x1 - w, p.middle - h / 2.0, x1, p.middle + h / 2.0)
}

/// The quarter of [`corners_rect`] that takes the pointer for corner `i`,
/// top left first.
pub(super) fn corner_rect(p: &Placed, i: usize) -> [Point; 2] {
    let [a, b] = corners_rect(p);
    let m = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    match i {
        0 => [a, m],
        1 => rect(m.x, a.y, b.x, m.y),
        2 => [m, b],
        _ => rect(a.x, m.y, m.x, b.y),
    }
}

/// The middle of swatch `i` of `n` at the end of its row, and the box round
/// it that takes the pointer.
pub(super) fn swatch(p: &Placed, i: usize, n: usize) -> (Point, [Point; 2]) {
    let x1 = p.group[1].x - p.m.inset();
    let x = x1 - (n - i) as f32 * SWATCH + SWATCH / 2.0;
    let half = SWATCH / 2.0;
    (
        Point::new(x, p.middle),
        rect(x - half, p.middle - 11.0, x + half, p.middle + 11.0),
    )
}

/// A text field, from its start to the end of its row; a command's on the
/// line under its label, from where the label starts.
pub(super) fn field_rect(p: &Placed) -> [Point; 2] {
    let end = p.group[1].x - p.m.inset();
    let x1 = match p.row.control {
        Control::Path(..) => end - p.m.button_w() - CHOOSE_GAP,
        Control::Command(_) => {
            let (top, _) = command_lines(p.m);
            let top = p.top() + top;
            return rect(label_x(p), top, end, top + p.m.field_h());
        }
        _ => end,
    };
    rect(
        p.track.0,
        p.middle - p.m.field_h() / 2.0,
        x1,
        p.middle + p.m.field_h() / 2.0,
    )
}

/// Down a command's row from its top: where its field starts, close under
/// the label's line, so that the two read as one, and where what the row
/// does starts under the field.
fn command_lines(m: Metrics) -> (f32, f32) {
    let field = m.row() - 2.0;
    (field, field + m.field_h() + 4.0)
}

/// Where what command row `p` does starts down the window, under its
/// field.
pub(super) fn command_said(p: &Placed) -> f32 {
    p.top() + command_lines(p.m).1
}

/// The button with a word on it at the end of row `p`, as high as a text
/// field: a button row's, or the one beside a path's field that opens the
/// file chooser.
pub(super) fn button_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let half = p.m.field_h() / 2.0;
    rect(x1 - p.m.button_w(), p.middle - half, x1, p.middle + half)
}

/// A badge's button is narrower than the others, as [`Metrics::badge_tile`]
/// says why.
pub(super) fn picker_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let (w, h) = p.m.picker();
    let w = match p.row.control {
        Control::Badge(_) => p.m.badge_button(),
        _ => w,
    };
    rect(x1 - w, p.middle - h / 2.0, x1, p.middle + h / 2.0)
}

/// What a press on row `p`'s control is on, by where each part of the
/// control takes the pointer.
pub(super) fn targets(p: &Placed) -> Vec<(Hit, [Point; 2])> {
    let path = p.row.path;
    let options = p.row.control.options();
    let n = options.len();
    match p.row.control {
        Control::Slider(s) => {
            let corners = s.corners.map_or(0, |_| 4);
            let (x0, x1) = p.track;
            // A little past the track's ends and the knob's height, where a
            // hand aiming at the knob lands.
            let r = rect(x0 - 8.0, p.middle - 10.0, x1 + 8.0, p.middle + 10.0);
            (0..corners)
                .map(|i| (Hit::Corner(path, i), corner_rect(p, i)))
                .chain([(Hit::Slider(path), r)])
                .collect()
        }
        Control::Toggle => vec![(Hit::Toggle(path), toggle_rect(p))],
        Control::Choice(_) | Control::Presets(_) | Control::Place(_) | Control::Offers(..) => (0
            ..n)
            .map(|i| (Hit::Segment(path, i), segment_rect(p, i, n)))
            .collect(),
        Control::Colors(_) => (0..n)
            .map(|i| (Hit::Segment(path, i), swatch(p, i, n).1))
            .collect(),
        Control::Badge(_) => vec![(Hit::PaintButton(path), picker_rect(p))],
        Control::Paint(_) | Control::Override { .. } => {
            let (scheme, button) = super::paints::paint_rects(p);
            vec![
                (Hit::Segment(path, 0), scheme),
                (Hit::PaintButton(path), button),
            ]
        }
        Control::Picker(kind) => vec![(Hit::Picker(kind), picker_rect(p))],
        Control::Font => vec![(Hit::FontButton(path), picker_rect(p))],
        Control::Scheme => vec![(Hit::SchemeButton, picker_rect(p))],
        Control::Board(Board::Memory) => {
            // As `draw_board` places the block.
            let k = p.m.small() / 10.5;
            let (x0, x1) = (p.group[0].x + p.m.inset(), p.group[1].x - p.m.inset());
            let boxes = super::board::part_boxes(p.top() + 2.0, k);
            (0..3)
                .map(|i| {
                    let (top, h) = boxes[i];
                    let head = if crate::about::mem_open(i) {
                        super::board::HEAD * k
                    } else {
                        h
                    };
                    (Hit::MemPart(i), rect(x0, top, x1, top + head))
                })
                .collect()
        }
        // Without the plots' Live buttons, which show only on a plot zoomed
        // into the past: `Settings::live_at` finds those.
        Control::Board(Board::Now) => (super::board::plot_frames(p).into_iter().enumerate())
            .map(|(i, frame)| (Hit::Plot(i), frame))
            .collect(),
        Control::Board(_) => Vec::new(),
        // What a chip is depends on the widgets the bar has, which the
        // window, not the row, knows; the codes are laid out with it too,
        // the previews with the boxes the window measured, and the NZXT
        // presets' blocks with the settings it took.
        Control::Arrange | Control::Codes(_) | Control::Preview(_) | Control::Nzxt(_) => Vec::new(),
        Control::Text(_) | Control::Command(_) => vec![(Hit::Field(path), field_rect(p))],
        Control::Path(..) => vec![
            (Hit::Field(path), field_rect(p)),
            (Hit::Choose(path), button_rect(p)),
        ],
        Control::Button(..) => vec![(Hit::Button(path), button_rect(p))],
        Control::AddOverride { light } => {
            vec![(Hit::AddOverride(light), super::overrides::add_rect(p))]
        }
    }
}

impl Settings {
    // ── What shows ───────────────────────────────────────────────────────────

    pub(super) fn area(&self) -> &'static Area {
        &AREAS[self.area.min(AREAS.len() - 1)]
    }

    /// The part whose tab is marked, by its place among the area's.
    pub(super) fn part_index(&self) -> usize {
        let parts = self.area().parts.len();
        self.part[self.area.min(AREAS.len() - 1)].min(parts.saturating_sub(1))
    }

    #[cfg(test)]
    pub(super) fn part(&self) -> &'static Part {
        &self.area().parts[self.part_index()]
    }

    /// The area's parts as tabs, an area of one part's too, so that every
    /// area starts alike; none over what the search found, which is of
    /// every area, nor over the widgets' index, which is of none.
    pub(super) fn tabs(&self) -> &'static [Part] {
        if self.searching() || self.index {
            &[]
        } else {
            self.area().parts
        }
    }

    pub(super) fn tabbed(&self) -> bool {
        !self.tabs().is_empty()
    }

    /// Keeps what laying out and finding a press need of the settings the
    /// window is drawn with, since neither has them: the bar's lists and
    /// the spacers' widths, the user's own colours, the scheme as its
    /// palette has it, the length of the indicator's preview and the depth
    /// of the bar the notification's hangs from, the NZXT presets', and the
    /// rows that don't apply, which the layout leaves out, as it does those
    /// of the presets the window doesn't show, the overrides it doesn't,
    /// those of what the machine lacks, and those of the styles of a line
    /// the border doesn't draw.
    pub(super) fn take(&mut self, config: &Config) {
        self.take_lists(config);
        self.previews.take(config);
        self.take_presets(config);
        self.palette = (config.theme.palette).of(&config.theme.scheme).to_vec();
        self.own = Some(crate::theme::schemes::named(&config.theme.scheme));
        self.left_out = (areas::rows())
            .filter(|r| {
                r.when.is_some_and(|applies| !applies(config))
                    || self.another_preset(r.path)
                    || areas::override_left_out(r, config, self.painting)
                    || super::widgets::gamemode::lacking(r.path, config)
                    || super::widgets::powermode::lacking(r.path, config)
                    || super::widgets::nzxt::lacking(r.path)
                    || areas::window_look_left_out(r.path, config)
                    || areas::border_left_out(r.path, config)
            })
            .map(|r| r.path)
            .collect();
    }

    /// The rows of `rows` that apply with the settings as they were last
    /// drawn with.
    pub(super) fn applying(&self, rows: &'static [Row]) -> Vec<&'static Row> {
        (rows.iter())
            .filter(|r| !self.left_out.contains(r.path))
            .collect()
    }

    /// The groups in the main column: what the search found, while it
    /// holds text, and else the area's, in a section for each part, each
    /// with the rows that apply. A group none of whose rows applies is left
    /// out with them, and a section with no group left, with its heading.
    /// None while the widgets' index shows in their place.
    pub(super) fn shown(&self) -> Vec<Section> {
        let sections = if self.searching() {
            vec![Section {
                part: None,
                groups: self.found(),
            }]
        } else if self.index {
            Vec::new()
        } else {
            (self.area().parts.iter().enumerate())
                .map(|(i, part)| Section {
                    part: Some(i),
                    groups: self.groups_of(part),
                })
                .collect()
        };
        sections
            .into_iter()
            .filter(|s| !s.groups.is_empty())
            .collect()
    }

    /// The groups of `part` with a row that applies, each with those rows.
    fn groups_of(&self, part: &Part) -> Vec<Shown> {
        // A row the ruler of the spacers' widths sets stays in its group,
        // where the search and the command line find it, but not in the
        // part.
        (part.groups.iter())
            .map(|g| Shown {
                title: g.title.to_owned(),
                rows: (self.applying(g.rows).into_iter())
                    .filter(|r| !super::arrange::ROWS.contains(&r.path))
                    .collect(),
            })
            .filter(|s| !s.rows.is_empty())
            .collect()
    }

    /// Every row in the main column.
    pub(super) fn shown_rows(&self) -> Vec<&'static Row> {
        (self.shown().into_iter())
            .flat_map(|s| s.groups)
            .flat_map(|g| g.rows)
            .collect()
    }

    /// How far what shows is scrolled: the area, each of which keeps its
    /// own, what the search found, or the widgets' index.
    pub(super) fn scrolled(&self) -> Scroll {
        if self.searching() {
            return self.found_scroll;
        }
        if self.index {
            return self.index_scroll;
        }
        self.scroll[self.area.min(AREAS.len() - 1)]
    }

    pub(super) fn scrolled_mut(&mut self) -> &mut Scroll {
        if self.searching() {
            return &mut self.found_scroll;
        }
        if self.index {
            return &mut self.index_scroll;
        }
        &mut self.scroll[self.area.min(AREAS.len() - 1)]
    }

    /// Marks the tab of the part at the top of the page as `laid` lays it
    /// out, as the page is scrolled by hand: the last part whose heading
    /// has reached the strip, or the last part once the page is at its end.
    pub(super) fn follow(&mut self, laid: &Laid) {
        if let Some(part) = laid.part_at(self.scrolled().at) {
            self.part[self.area] = part;
        }
    }

    /// Whether a sheet or a list is open over the page: a picker, the
    /// colour schemes, the profiles, the sheet of colours, the colours an
    /// override can be added for, the list of fonts, or the picker of the
    /// bar's widgets, which then alone takes the pointer.
    pub(super) fn sheet_open(&self) -> bool {
        self.picking.is_some()
            || self.schemes
            || self.profile_list.is_some()
            || self.painting.is_some()
            || self.overriding.is_some()
            || self.font_list.is_some()
            || self.adding.is_some()
    }

    // ── The sidebar ──────────────────────────────────────────────────────────

    /// Whether a window `size` large is too narrow for the sidebar beside
    /// the page, which then folds behind a button.
    pub(super) fn folded(&self, (w, _): (f32, f32)) -> bool {
        w < FOLD
    }

    /// Whether the sidebar shows: beside the page, or, folded, over it
    /// while its button has brought it out.
    pub(super) fn sidebar(&self, size: (f32, f32)) -> bool {
        !self.folded(size) || self.drawer
    }

    /// The sidebar's own box, which lies over the page while it is folded
    /// and out.
    pub(super) fn side_rect(&self, (_, h): (f32, f32)) -> [Point; 2] {
        rect(0.0, 0.0, self.m.sidebar().1 + self.m.margin(), h)
    }

    /// The profiles' button at the sidebar's top, since a profile changes
    /// every area: only beside a settings file, which alone has profiles.
    pub(super) fn profile_rect(&self) -> Option<[Point; 2]> {
        let (x0, x1) = self.m.sidebar();
        let top = self.m.margin();
        (self.has_profiles()).then(|| rect(x0, top, x1, top + self.m.picker().1))
    }

    /// The room the areas show in, under the profiles' button, down to the
    /// window's margin, which in a short window is less than they take, so
    /// that they scroll.
    pub(super) fn areas_view(&self, (_, h): (f32, f32)) -> [Point; 2] {
        let (x0, x1) = self.m.sidebar();
        let top = (self.profile_rect()).map_or(self.m.margin(), |[_, b]| b.y + 10.0);
        rect(x0, top, x1, (h - self.m.margin()).max(top))
    }

    /// How far down the sidebar's list area `i` starts, or, for the areas'
    /// count, the list ends: past the areas before it and the heading of
    /// every section that has started by then, its own too.
    fn area_top(&self, i: usize) -> f32 {
        let headings = (0..AREAS.len())
            .filter(|&j| j <= i && starts_section(j))
            .count();
        i as f32 * self.m.item() + headings as f32 * self.m.side_heading()
    }

    /// How far the areas scroll in a window `size` large.
    pub(super) fn areas_most(&self, size: (f32, f32)) -> f32 {
        let [v0, v1] = self.areas_view(size);
        (self.area_top(AREAS.len()) - (v1.y - v0.y)).max(0.0)
    }

    pub(super) fn area_rect(&self, i: usize, size: (f32, f32)) -> [Point; 2] {
        let [v0, v1] = self.areas_view(size);
        let at = self.side_scroll.clamp(0.0, self.areas_most(size));
        let y = v0.y + self.area_top(i) - at;
        rect(v0.x, y, v1.x, y + self.m.item() - 2.0)
    }

    /// The heading of `section` in the sidebar, over the first of its
    /// areas, with which it scrolls.
    pub(super) fn section_rect(
        &self,
        section: super::areas::Section,
        size: (f32, f32),
    ) -> Option<[Point; 2]> {
        let first = AREAS.iter().position(|a| a.section == section)?;
        let [a, b] = self.area_rect(first, size);
        Some(rect(a.x, a.y - self.m.side_heading(), b.x, a.y))
    }

    /// What of the sidebar is at `local`.
    fn side_hit(&self, local: (f32, f32), size: (f32, f32)) -> Option<Hit> {
        if self.profile_rect().is_some_and(|r| contains(r, local)) {
            return Some(Hit::ProfilesButton);
        }
        if !contains(self.areas_view(size), local) {
            return None;
        }
        if let Some(i) = (0..AREAS.len()).find(|&i| contains(self.area_rect(i, size), local)) {
            return Some(Hit::Area(i));
        }
        // Of the headings, only the widgets' takes a press.
        self.section_rect(super::areas::Section::Widgets, size)
            .filter(|r| contains(*r, local))
            .map(|_| Hit::Index)
    }

    // ── The main column ──────────────────────────────────────────────────────

    /// The button the folded sidebar comes out at, before the area's name.
    pub(super) fn menu_rect(&self) -> [Point; 2] {
        let (x, y) = (self.m.margin(), self.m.header());
        rect(x, y - 14.0, x + 30.0, y + 14.0)
    }

    /// The button that closes a window `size` large, at the end of the
    /// title's line, as the menu button is at its start.
    pub(super) fn quit_rect(&self, (w, _): (f32, f32)) -> [Point; 2] {
        let (x, y) = (w - self.m.margin(), self.m.header());
        rect(x - 30.0, y - 14.0, x, y + 14.0)
    }

    /// Where the area's name starts across, in a window `size` large: over
    /// the column, as the tabs under it are.
    pub(super) fn title_at(&self, size: (f32, f32)) -> f32 {
        if self.folded(size) {
            self.menu_rect()[1].x + 10.0
        } else {
            self.column(size).0
        }
    }

    /// Where the area's name ends across at the most, in a window `size`
    /// large: short of the quit button, as it starts past the menu button.
    pub(super) fn title_end(&self, size: (f32, f32)) -> f32 {
        self.quit_rect(size)[0].x - 10.0
    }

    /// The find bar, in a window `size` large: in the middle of the room
    /// the title's line leaves, which keeps the menu button and the quit
    /// button free, as wide as [`find`](Metrics::find) at the most, and as
    /// far down as it has come. It lies over the title rather than pushing
    /// the page down, so that nothing under it moves as it comes.
    pub(super) fn search_rect(&self, size: (f32, f32)) -> [Point; 2] {
        let x0 = self.title_at(size);
        let x1 = self.column(size).1.min(self.title_end(size));
        let room = (x1 - x0).max(0.0);
        let w = room.min(self.m.find());
        let x0 = x0 + (room - w) / 2.0;
        rect(
            x0,
            self.find_drop - self.m.field_h(),
            x0 + w,
            self.find_drop,
        )
    }

    /// Where the rows show from, down the window: below the tabs, or in
    /// their room over what the search found, which has none.
    pub(super) fn top(&self) -> f32 {
        if self.tabbed() {
            self.m.top() + self.m.tabs() + self.m.below_tabs()
        } else {
            self.m.top()
        }
    }

    /// The room the rows show in, in a window `size` large: the column,
    /// down to the window's margin.
    pub(super) fn view(&self, size: (f32, f32)) -> [Point; 2] {
        let (x0, x1) = self.column(size);
        let top = self.top();
        rect(x0, top, x1, (size.1 - self.m.margin()).max(top))
    }

    /// Whether a window `size` large has the room after the column for the
    /// parts' names beside the gauge and the card that describes a row
    /// after them. Without it, each row says what it does under its label.
    pub(super) fn beside(&self, size: (f32, f32)) -> bool {
        if self.folded(size) {
            return false;
        }
        let m = self.m;
        let room = size.0 - m.margin() - m.content();
        room >= m.part_names() + m.content_max() + m.card_gap() + m.card()
    }

    /// Where the rows run across, in a window `size` large: the room from
    /// past the sidebar, or from the window's margin where the sidebar is
    /// folded, to the window's other margin, or as much of it as the
    /// column runs at the most, in its middle. Where the middle leaves the
    /// parts' names and the card too little room after it, the column
    /// moves before the middle as far as they need, which [`beside`] keeps
    /// clear of the sidebar.
    ///
    /// On a page with a gauge and no room for the names, the column moves
    /// before that place by what the gauge's tag lacks after it, as far as
    /// the room before the column goes.
    ///
    /// [`beside`]: Settings::beside
    pub(super) fn column(&self, size: (f32, f32)) -> (f32, f32) {
        let (x0, x1) = self.resting(size);
        let back = self.tag_lacks(size).min(x0 - self.column_start(size));
        (x0 - back, x1 - back)
    }

    /// Where the column's room starts across, in a window `size` large:
    /// past the sidebar, or at the window's margin where it is folded.
    fn column_start(&self, size: (f32, f32)) -> f32 {
        if self.folded(size) {
            self.m.margin()
        } else {
            self.m.content()
        }
    }

    /// The column's place before the gauge's tag moves it.
    fn resting(&self, size: (f32, f32)) -> (f32, f32) {
        let start = self.column_start(size);
        let end = size.0 - self.m.margin();
        let room = (end - start).max(0.0);
        let w = room.min(self.m.content_max());
        let mut x0 = start + (room - w) / 2.0;
        if self.beside(size) {
            let after = self.m.part_names() + self.m.card_gap() + self.m.card();
            x0 = x0.min(end - after - w);
        }
        (x0, x0 + w)
    }

    /// How much room the gauge's tag lacks after the column at its resting
    /// place, in a window `size` large. The room is for the widest tag the
    /// page can have and is kept while the page has its parts, whether the
    /// tag shows or not, so that the column stays still as the page
    /// scrolls and the tag comes and goes. Nothing where the names stand
    /// beside the gauge, or the page has no parts to tell apart.
    fn tag_lacks(&self, size: (f32, f32)) -> f32 {
        if self.tabs().len() < 2 || self.gauge_named(size) {
            return 0.0;
        }
        let pad = self.m.tab_pad();
        let name = (self.tabs().iter())
            .map(|p| self.text_width(p.name))
            .fold(0.0, f32::max);
        let tag = name + PATH_GAP + self.text_width(THROUGH) + 2.0 * pad;
        let end = self.resting(size).1 + GAUGE_AFTER + GAUGE / 2.0 + pad + tag + pad;
        (end - size.0).max(0.0)
    }

    /// Whether the gauge's tag stands after the gauge, in a window `size`
    /// large: where the column could move far enough for it. Without that
    /// room, the tag stands before the gauge, over the rows.
    pub(super) fn tag_after(&self, size: (f32, f32)) -> bool {
        self.tag_lacks(size) <= self.resting(size).0 - self.column_start(size)
    }

    /// How high the animation of a page of `shown` is, `w` wide: the line
    /// that names its setting, and the picture.
    fn stage_height(&self, w: f32, shown: &[Shown]) -> f32 {
        let rows = shown.iter().flat_map(|s| s.rows.iter().copied());
        self.m.tabs() + self.m.below_tabs() + demo::height(w, rows)
    }

    /// A row's height in a group that runs `across`, with `lines` of what
    /// it does under its label, and with room under a text field for what
    /// its text comes to. A command's lines are under its field, and keep
    /// at least one, which what is wrong with its text takes the place of.
    /// A block's is its own: it has no label's line.
    fn row_height(&self, row: &Row, lines: usize, across: (f32, f32)) -> f32 {
        let m = self.m;
        let about = lines as f32 * m.about_line() + if lines > 0 { 6.0 } else { 0.0 };
        let height = m.row() + about;
        match row.control {
            Control::Text(_) | Control::Path(..) => height.max(m.row() + m.result() + 4.0),
            Control::Command(_) => command_lines(m).1 + lines.max(1) as f32 * m.about_line() + 6.0,
            Control::Board(b) => {
                let (x0, x1) = across;
                b.height(m, x1 - x0 - 2.0 * m.inset()) + 4.0
            }
            Control::Preview(which) => {
                let (x0, x1) = across;
                self.preview_height(which, x1 - x0 - 2.0 * m.inset()) + 4.0
            }
            Control::Arrange => about + self.editor_height(across) + 6.0,
            Control::Codes(codes) => self.codes_height(codes.len(), across),
            Control::Nzxt(block) => self.block_height(block, lines, across),
            _ => height,
        }
    }

    /// What shows, laid out in a window `size` large and moved up by the
    /// scroll: the groups one under another down the column, with the
    /// motions' animation at the top of their part.
    pub(super) fn lay(&self, size: (f32, f32)) -> Laid {
        let (mut groups, mut rows) = (Vec::new(), Vec::new());
        let (x0, x1) = self.column(size);
        let beside = self.beside(size);
        let track = (
            self.controls((x0, x1)),
            x1 - self.m.inset() - self.m.value(),
        );
        // From the top of what shows, and moved by the scroll once its
        // height, and so how far it scrolls, is known.
        let mut bottom = 0.0;
        let (mut stages, mut headings, mut starts) = (Vec::new(), Vec::new(), Vec::new());
        for (n, section) in self.shown().into_iter().enumerate() {
            // The room under the last group holds one group's gap already,
            // which the gap between sections takes the place of.
            let mut top = bottom;
            if n > 0 {
                top += self.m.section_gap() - self.m.gap();
            }
            if let Some(part) = section.part {
                headings.push((part, rect(x0, top, x1, top + self.m.heading())));
                starts.push((part, top));
                top += self.m.heading();
            }
            bottom = top;
            let shown = section.groups;
            // No wider than its pictures read well side by side.
            if let Some(part) = section.part.filter(|_| animated(&shown)) {
                let w = (x1 - x0).min(STAGE);
                let h = self.stage_height(w, &shown);
                stages.push((part, rect(x0, top, x0 + w, top + h), 0.0));
                bottom = top + h + self.m.gap();
            }
            let own = animated(&shown).then(|| stages.len().wrapping_sub(1));
            for s in shown {
                let top = bottom;
                let first = rows.len();
                let mut row_top = top + self.m.title();
                for row in s.rows {
                    // Beside the column, the card says what a row with a
                    // label does; a block's words lead it, and stay.
                    let lines = if beside && !row.label.is_empty() {
                        0
                    } else {
                        self.lines_of(row, self.words(row, (x0, x1)))
                    };
                    let height = self.row_height(row, lines, (x0, x1));
                    let indent = row.when.map_or(0.0, |_| self.m.indent());
                    rows.push(Placed {
                        row,
                        group: rect(x0, top, x1, top),
                        middle: row_top + self.m.row() / 2.0,
                        height,
                        lines,
                        track,
                        segment: self.segment(row, indent, (x0, x1)),
                        indent,
                        arrow: 0.0,
                        top_y: row_top,
                        m: self.m,
                    });
                    row_top += height;
                }
                let g = rect(x0, top, x1, row_top + 6.0);
                for p in &mut rows[first..] {
                    p.group = g;
                }
                groups.push((s.title, g));
                bottom = g[1].y + self.m.gap();
                if let Some((.., end)) = own.and_then(|i| stages.get_mut(i)) {
                    *end = g[1].y;
                }
            }
        }
        self.line_up_arrows(&mut rows);
        let height = bottom;
        let [v0, v1] = self.view(size);
        // The widgets' index shows in the rows' room, and scrolls as they
        // do.
        let content = (height - self.m.gap()).max(0.0);
        let run = if self.indexing() {
            self.index_run(size)
        } else {
            let view = (v1.y - v0.y).max(0.0);
            // A page of several parts runs on past its last part as far as
            // brings that part's heading up to the strip, as every other
            // part's comes there, however short the part is.
            let last = starts.last().map_or(0.0, |&(_, start)| start);
            let room = if last > 0.0 { last + view } else { 0.0 };
            Run {
                height: content.max(room),
                view,
            }
        };
        let dy = v0.y - self.scrolled().at.clamp(0.0, run.most());
        let moved = |[a, b]: [Point; 2]| rect(a.x, a.y + dy, b.x, b.y + dy);
        // An animation scrolled past the top stays there until its part ends,
        // where it leaves the rows at least as much of the room as it takes.
        let mut held = None;
        let stages = (stages.into_iter())
            .map(|(part, stage, end)| {
                let [a, b] = moved(stage);
                let room = b.y - a.y + self.m.gap();
                if a.y >= v0.y || end + dy <= v0.y || 2.0 * room > v1.y - v0.y {
                    return (part, [a, b]);
                }
                let top = v0.y.min(end + dy - room);
                held = Some(rect(x0, v0.y, x1, top + room));
                (part, rect(a.x, top, b.x, top + b.y - a.y))
            })
            .collect();
        Laid {
            headings: (headings.into_iter()).map(|(i, h)| (i, moved(h))).collect(),
            groups: (groups.into_iter()).map(|(t, g)| (t, moved(g))).collect(),
            rows: rows.into_iter().map(|p| p.moved(dy)).collect(),
            stages,
            held,
            starts,
            content,
            run,
        }
    }

    /// Where the gauge of the page's parts runs down, in a window `size`
    /// large: in the room after the column, where the scrollbar of a page
    /// without parts is.
    pub(super) fn gauge_x(&self, size: (f32, f32)) -> f32 {
        self.view(size)[1].x + GAUGE_AFTER
    }

    /// Whether a window `size` large has the room after the column for the
    /// parts' names beside the gauge. Without it, a tag by the gauge names
    /// the part at the top while the page scrolls.
    pub(super) fn gauge_named(&self, size: (f32, f32)) -> bool {
        // By the column's resting place: the names' room mustn't depend
        // on the move that their absence causes.
        size.0 - self.m.margin() - self.resting(size).1 >= self.m.part_names()
    }

    /// Whether the gauge of the page `laid` out in a window `size` large
    /// has its tag while the page scrolls: a gauge without names beside it.
    pub(super) fn tags(&self, laid: &Laid, size: (f32, f32)) -> bool {
        laid.starts.len() > 1 && !self.gauge_named(size)
    }

    /// The gauge of an area's page in a window `size` large: a stretch
    /// for each part that shows, one under another down the view. None for
    /// a page of one part, for what the search found and for the widgets'
    /// index, none of which has parts to tell apart.
    pub(super) fn gauge(&self, size: (f32, f32)) -> Vec<Stretch> {
        let laid = self.lay(size);
        if laid.starts.len() < 2 {
            return Vec::new();
        }
        let [v0, v1] = self.view(size);
        let next = (laid.starts.iter().skip(1)).map(|&(_, start)| start);
        // A part ends where its groups do, short of the empty room the
        // page runs on by after the last.
        let ends = next.chain([laid.content]);
        let pages: Vec<(usize, f32, f32)> = (laid.starts.iter().zip(ends))
            .map(|(&(part, start), end)| (part, start, end.max(start)))
            .collect();
        let extents: Vec<f32> = pages.iter().map(|&(_, start, end)| end - start).collect();
        (super::scroll::stretches((v0.y, v1.y), &extents).into_iter())
            .zip(pages)
            .map(|(span, (part, start, end))| Stretch {
                part,
                span,
                page: (start, end),
            })
            .collect()
    }

    /// The room stretch `s` of the gauge takes the pointer in, in a window
    /// `size` large: wider than it is drawn, for a hand to find, and half
    /// the gap to the next one, so that no press falls between two.
    pub(super) fn stretch_rect(&self, s: &Stretch, size: (f32, f32)) -> [Point; 2] {
        let x = self.gauge_x(size);
        let half = GAUGE / 2.0 + 3.0;
        let reach = super::scroll::STRETCH_GAP / 2.0;
        rect(x - half, s.span.0 - reach, x + half, s.span.1 + reach)
    }

    /// The scrollbar's room, wider than it is drawn, for a hand to find: in
    /// the room after the rows, where a page of several parts has its
    /// gauge instead.
    pub(super) fn rows_bar(&self, size: (f32, f32)) -> [Point; 2] {
        let [v0, v1] = self.view(size);
        rect(v1.x + 1.0, v0.y, v1.x + 12.0, v1.y)
    }

    /// Each part's name beside the `gauge`, in a window `size` large with
    /// the room for them: level with its stretch's middle, pushed apart
    /// from the names of short parts close by, so that each reads and
    /// takes a press, within the room the names have after the gauge. None
    /// for a page without a gauge.
    pub(super) fn marks(&self, size: (f32, f32), gauge: &[Stretch]) -> Vec<Mark> {
        if !self.gauge_named(size) {
            return Vec::new();
        }
        let [v0, v1] = self.view(size);
        let x0 = self.gauge_x(size) + GAUGE / 2.0 + NAME_GAP;
        let x1 = v1.x + self.m.part_names();
        let h = self.m.about_line();
        let mut marks: Vec<Mark> = (gauge.iter())
            .map(|s| {
                let middle = (s.span.0 + s.span.1) / 2.0;
                let name = rect(x0, middle - h / 2.0, x1, middle + h / 2.0);
                Mark { part: s.part, name }
            })
            .collect();
        let mut floor = v0.y - h / 2.0;
        for m in &mut marks {
            let top = m.name[0].y.max(floor);
            m.name = rect(x0, top, x1, top + h);
            floor = top + h;
        }
        let mut ceiling = v1.y + h / 2.0;
        for m in marks.iter_mut().rev() {
            let bottom = m.name[1].y.min(ceiling);
            m.name = rect(x0, bottom - h, x1, bottom);
            ceiling = bottom - h;
        }
        marks
    }

    /// The scrollbar's thumb, down the window, while what shows scrolls.
    pub(super) fn rows_thumb(&self, size: (f32, f32)) -> Option<(f32, f32)> {
        let run = self.lay(size).run;
        let most = run.most();
        let [v0, v1] = self.view(size);
        let at = self.scrolled().at.clamp(0.0, most);
        super::scroll::thumb((v0.y, v1.y), run.view, run.height, at, most)
    }

    pub(super) fn rows(&self, size: (f32, f32)) -> Vec<Placed> {
        self.lay(size).rows
    }

    /// Row `path`, where what shows has it, scrolled out of sight or not.
    pub(super) fn placed(&self, size: (f32, f32), path: &str) -> Option<Placed> {
        self.rows(size).into_iter().find(|p| p.row.path == path)
    }

    /// How wide `text` is as the window draws it, a part's name, a row's
    /// label or the gauge's widest figure: as measured when the window was
    /// drawn, or reckoned before.
    fn text_width(&self, text: &str) -> f32 {
        (self.widths.get(text).copied())
            .unwrap_or_else(|| text.chars().count() as f32 * self.m.tab_char())
    }

    /// Each tab's start and end along the strip, from its start: as wide as
    /// its part's name.
    pub(super) fn spans(&self) -> Vec<(f32, f32)> {
        let mut x = 0.0;
        (self.tabs().iter())
            .map(|t| {
                let name = self.text_width(t.name);
                let span = (x, x + name + 2.0 * self.m.tab_pad());
                x = span.1 + self.m.tab_gap();
                span
            })
            .collect()
    }

    /// How far the strip of tabs slides in a window `size` large, for the
    /// tab marked to stay in sight where the tabs are wider than their
    /// room.
    pub(super) fn strip(&self, size: (f32, f32)) -> f32 {
        let (x0, x1) = self.column(size);
        slide(&self.spans(), self.part_index(), x1 - x0)
    }

    /// Where the area's tabs are, in a strip over its rows, each as far as
    /// it is in the strip's room.
    pub(super) fn tab_rects(&self, size: (f32, f32)) -> Vec<(usize, [Point; 2])> {
        let (x0, x1) = self.column(size);
        let slid = self.strip(size);
        (self.spans().into_iter().enumerate())
            .map(|(i, (a, b))| {
                let (a, b) = ((x0 + a - slid).max(x0), (x0 + b - slid).min(x1));
                (i, rect(a, self.m.top(), b, self.m.top() + self.m.tabs()))
            })
            .filter(|(_, [a, b])| a.x < b.x)
            .collect()
    }

    /// An open picker's or sheet's box: hanging from the button that
    /// opened it, below it, or above it where there is more room there.
    /// The controls' picker spans the column, as many looks to a line as
    /// fit, and only as high as their lines need; the icons' is only as
    /// wide as its boxes; the sheet of colours, the profiles and Add
    /// override's sheet are as high as what they hold; the others keep a
    /// size of their own, so that what they hold keeps its size.
    pub(super) fn sheet(&self, size: (f32, f32)) -> [Point; 2] {
        if let Some(r) = self.adding_rect(size) {
            return r;
        }
        // The profiles' hangs from their button in the sidebar, and may run
        // on over the page.
        let profiles = self.profile_list.is_some();
        let (x0, x1) = if profiles {
            (self.m.sidebar().0, size.0 - self.m.margin())
        } else {
            self.column(size)
        };
        let [_, v1] = self.view(size);
        let opener = |row: &Row| match (self.picking, row.control) {
            (Some(kind), Control::Picker(k)) => kind == k,
            (None, Control::Font) => self.font_list.is_some() && self.font_row() == row.path,
            (None, Control::Scheme) => self.schemes,
            (None, Control::Paint(_) | Control::Override { .. } | Control::Badge(_)) => {
                self.painting == Some(row.path)
            }
            (None, Control::AddOverride { light }) => self.overriding == Some(light),
            _ => false,
        };
        let (w, h) = if let Some(kind) = self.picking {
            let column = x1 - x0;
            let w = super::picker::picker_width(kind, column);
            (w, super::picker::picker_height(kind, column))
        } else if self.painting.is_some() {
            let w = super::paints::sheet_width().min(x1 - x0);
            (w, self.sheet_height())
        } else if self.profile_list.is_some() {
            (self.m.column().min(x1 - x0), self.profiles_height())
        } else if let Some(light) = self.overriding {
            (
                self.m.override_w().min(x1 - x0),
                self.overriding_height(light),
            )
        } else {
            (self.m.column().min(x1 - x0), self.m.sheet())
        };
        let button = if profiles {
            self.profile_rect()
        } else {
            (self.rows(size).into_iter())
                .find(|p| opener(p.row))
                .map(|p| match p.row.control {
                    Control::AddOverride { .. } => super::overrides::add_rect(&p),
                    _ => picker_rect(&p),
                })
        };
        let Some([b0, b1]) = button else {
            return rect(x0, self.m.top(), x0 + w, self.m.top() + h);
        };
        // Add override's line runs across its group, and its words, which
        // the sheet hangs under, stand at the line's start.
        let left = if profiles {
            x0
        } else if self.overriding.is_some() {
            b0.x.min(x1 - w)
        } else {
            (b1.x - w).max(x0)
        };
        let (below, above) = (v1.y - b1.y - SHEET_GAP, b0.y - SHEET_GAP - self.m.top());
        // The sheet of colours with its picker can be taller than either
        // side of its row in a short window, and a picker cut short can't
        // be used, so it stays whole, over the row where it must.
        if self.painting.is_some() && h > below.max(above) {
            let top = (b1.y + SHEET_GAP).min(v1.y - h).max(self.m.top());
            return rect(left, top, left + w, top + h);
        }
        self.hang(size, [b0, b1], left, (w, h))
    }

    /// A sheet `w` by `h` from `left` across, hanging from `button` in a
    /// window `size` large: below it, or above it where there is more room
    /// there, and cut to the room it has.
    pub(super) fn hang(
        &self,
        size: (f32, f32),
        [b0, b1]: [Point; 2],
        left: f32,
        (w, h): (f32, f32),
    ) -> [Point; 2] {
        let [_, v1] = self.view(size);
        let (below, above) = (v1.y - b1.y - SHEET_GAP, b0.y - SHEET_GAP - self.m.top());
        if below >= h || below >= above {
            rect(
                left,
                b1.y + SHEET_GAP,
                left + w,
                b1.y + SHEET_GAP + h.min(below),
            )
        } else {
            rect(
                left,
                b0.y - SHEET_GAP - h.min(above),
                left + w,
                b0.y - SHEET_GAP,
            )
        }
    }

    /// Where the arrows of a page's `rows` end across, where the window
    /// has no room for the card: in one column, a gap before the page's
    /// leftmost control on a label's line, so that they read down the page
    /// as one, as the arrows in the margin do beside the card. A command's
    /// field has a line of its own, which leaves its label's line to the
    /// arrow, in the column too, or at the line's end on a page with no
    /// other control. A label that reaches past the column keeps its arrow
    /// just after it, which [`Settings::segment`] keeps the room for
    /// before a choice; and a block, whose words lead it, has its arrow at
    /// the end of their first line, which they stop short of.
    fn line_up_arrows(&self, rows: &mut [Placed]) {
        let column = (rows.iter())
            .filter(|p| !p.row.label.is_empty() && !matches!(p.row.control, Control::Command(_)))
            .map(|p| control_start(p) - ARROW_GAP)
            .reduce(f32::min);
        for p in rows {
            p.arrow = match column {
                Some(column) if !p.row.label.is_empty() => {
                    let label = label_x(p) + self.text_width(p.row.label);
                    column.max(label + ARROW_GAP + ARROW)
                }
                _ => p.group[1].x - p.m.inset(),
            };
        }
    }

    /// The row at `local`, all of its lines, where the rows show.
    pub(super) fn row_at(&self, local: (f32, f32), size: (f32, f32)) -> Option<&'static Row> {
        let laid = self.lay(size);
        if !contains(self.view(size), local) || laid.held.is_some_and(|h| contains(h, local)) {
            return None;
        }
        (laid.rows.into_iter())
            .find(|p| {
                let [g0, g1] = p.group;
                contains(rect(g0.x, p.top(), g1.x, p.top() + p.height), local)
            })
            .map(|p| p.row)
    }

    /// The setting whose animation shows in part `part` of the area, and
    /// since when: the motion of its own the pointer was last on, or else its
    /// first.
    pub(super) fn focused(&self, part: usize) -> Option<(&'static Row, Option<Instant>)> {
        let rows = self.motions(part);
        let looked_at = rows.iter().find_map(|row| {
            let (_, since) = self.focus.iter().find(|(path, _)| *path == row.path)?;
            Some((*row, Some(*since)))
        });
        looked_at.or_else(|| Some((*rows.first()?, None)))
    }

    /// The settings of part `part` of the area that have an animation.
    fn motions(&self, part: usize) -> Vec<&'static Row> {
        (self.shown().into_iter())
            .filter(|s| s.part == Some(part))
            .flat_map(|s| s.groups)
            .flat_map(|g| g.rows)
            .filter(|r| demo::shows(r.path))
            .collect()
    }

    /// Shows what `row`'s motion does in the part that holds it, from `now`.
    pub(super) fn look_at(&mut self, row: &'static Row, now: Instant) {
        let part = (0..self.area().parts.len())
            .map(|part| self.motions(part))
            .find(|rows| rows.iter().any(|r| r.path == row.path));
        for other in part.into_iter().flatten() {
            self.focus.retain(|(path, _)| *path != other.path);
        }
        self.focus.push((row.path, now));
    }

    /// Show what each part's first motion does, from now, where the page has
    /// any.
    pub(super) fn refocus(&mut self) {
        let now = Instant::now();
        let first = (0..self.area().parts.len())
            .filter_map(|part| Some((self.motions(part).first()?.path, now)))
            .collect();
        self.focus = first;
    }

    /// What is at `local`, from the top-left corner of a window `size`
    /// large, with the window's `changes`. Over an open picker only the
    /// picker is; with the sidebar folded out, only the sidebar and the
    /// quit button; and of the rows only those in sight.
    pub(super) fn hit(
        &self,
        local: (f32, f32),
        size: (f32, f32),
        changes: &Changes,
    ) -> Option<Hit> {
        if let Some(top) = self.font_list {
            if !contains(self.sheet(size), local) {
                return None;
            }
            let list = self.list(size);
            if contains(list.bar_rect(), local) {
                return Some(Hit::Bar(Bar::Fonts));
            }
            return Some(list.item_at(local, top).map_or(Hit::Sheet, Hit::FontItem));
        }
        if self.painting.is_some() {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            return Some(self.paint_hit(sheet, local));
        }
        if self.schemes {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            let card = super::schemes::card_at(sheet, local);
            return Some(card.map_or(Hit::Sheet, Hit::Scheme));
        }
        if self.profile_list.is_some() {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            return Some(self.profile_hit(sheet, local));
        }
        if let Some(light) = self.overriding {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            return Some(self.overriding_hit(light, sheet, local));
        }
        if let Some(kind) = self.picking {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            let look = (0..kind.count()).find(|&i| contains(look_rect(sheet, kind, i), local));
            return Some(look.map_or(Hit::Sheet, Hit::Look));
        }
        if self.adding.is_some() {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            return Some(self.adding_hit(sheet, local));
        }
        // Folded out, the sidebar is drawn over the ✕, which it reaches in a
        // window narrow for the font, as one under 442 wide at twice the
        // shipped size.
        let under_side = self.drawer && self.folded(size) && contains(self.side_rect(size), local);
        if !under_side && contains(self.quit_rect(size), local) {
            return Some(Hit::Quit);
        }
        if self.sidebar(size) {
            let side = self.side_hit(local, size);
            if side.is_some() || self.folded(size) {
                return side;
            }
        } else if contains(self.menu_rect(), local) {
            return Some(Hit::Menu);
        }
        if self.finding() && contains(self.search_rect(size), local) {
            return Some(Hit::Search);
        }
        if let Some((i, _)) = (self.tab_rects(size).into_iter()).find(|&(_, r)| contains(r, local))
        {
            return Some(Hit::Tab(i));
        }
        // The gauge stands where the scrollbar would, which a page with
        // one has none of.
        let gauge = self.gauge(size);
        if let Some(s) = (gauge.iter()).find(|s| contains(self.stretch_rect(s, size), local)) {
            return Some(Hit::Gauge(s.part));
        }
        // A part's name beside the gauge glides there, as its tab does.
        let mut marks = self.marks(size, &gauge).into_iter();
        if let Some(m) = marks.find(|m| contains(m.name, local)) {
            return Some(Hit::Tab(m.part));
        }
        if gauge.is_empty()
            && self.rows_thumb(size).is_some()
            && contains(self.rows_bar(size), local)
        {
            return Some(Hit::Bar(Bar::Rows));
        }
        if let Some(d) = self.card(size, changes) {
            if d.reset.is_some_and(|r| contains(r, local)) {
                return Some(Hit::Unset(d.row.path));
            }
            if contains(d.rect, local) {
                return None;
            }
        }
        if !contains(self.view(size), local) {
            return None;
        }
        if self.indexing() {
            let mut tiles = self.index_tiles(size).into_iter();
            return (tiles.find(|t| contains(t.rect, local))).map(|t| Hit::Tile(t.name));
        }
        // Beside the column, a row with a label leaves its path to the
        // card, and every row's arrow stands in its group's margin.
        let beside = self.beside(size);
        let laid = self.lay(size);
        if laid.held.is_some_and(|h| contains(h, local)) {
            return None;
        }
        for p in laid.rows {
            let carded = beside && !p.row.label.is_empty();
            if beside && p.row.set_here(changes) && contains(margin_arrow_rect(&p), local) {
                return Some(Hit::Unset(p.row.path));
            }
            if let Some(hit) = self.editor_at(&p, local) {
                return Some(hit);
            }
            if let Some(i) = (self.code_rects(&p).iter()).position(|r| contains(*r, local)) {
                return Some(Hit::Code(i));
            }
            if !beside && p.row.set_here(changes) && contains(arrow_rect(&p), local) {
                return Some(Hit::Unset(p.row.path));
            }
            if let Some(hit) = self.block_at(&p, local) {
                return Some(hit);
            }
            if let Some(i) = self.live_at(&p, local) {
                return Some(Hit::Live(i));
            }
            if let Control::Preview(which) = p.row.control
                && contains(self.preview_area(&p, which), local)
            {
                return Some(Hit::Preview(which));
            }
            if let Some((hit, _)) = targets(&p).into_iter().find(|&(_, r)| contains(r, local)) {
                return Some(hit);
            }
            if !carded && self.label_rect(&p).is_some_and(|r| contains(r, local)) {
                return Some(Hit::Label(p.row.path));
            }
        }
        None
    }

    /// Row `p`'s label and its path after it, on its first line, which
    /// takes the pointer to show the path; none for a row that shows no
    /// path. As wide as the two were measured in the font, or reckoned
    /// before, as the lines of what a row says are.
    pub(super) fn label_rect(&self, p: &Placed) -> Option<[Point; 2]> {
        if !shows_path(p.row) {
            return None;
        }
        let w = (self.names.get(p.row.path).copied()).unwrap_or_else(|| {
            let chars = p.row.label.chars().count() + p.row.path.chars().count();
            chars as f32 * self.m.tab_char() + PATH_GAP
        });
        let (x, half) = (label_x(p), self.m.row() / 2.0);
        Some(rect(x, p.middle - half, x + w, p.middle + half))
    }

    /// How wide the lines of what `row` does are in a group that runs
    /// `across`: from its label to the group's inset end, under the
    /// controls too, which leave the first line to the label. A block's
    /// words lead it, and stop short of its arrow; a text field's stop
    /// short of the field, whose second line says what its text comes to,
    /// while a command's run under its field, which has a line of its own;
    /// and an NZXT effect's and colours' short of the chips beside them.
    pub(super) fn words(&self, row: &Row, (x0, x1): (f32, f32)) -> f32 {
        let start = x0
            + self.m.inset()
            + row.when.map_or(0.0, |_| self.m.indent())
            + tile_room(row, self.m);
        let beside = match row.control {
            Control::Nzxt(block) => super::nzxt::words_end(block, x1 - self.m.inset(), self.m),
            _ => None,
        };
        let end = beside.unwrap_or_else(|| match row.control {
            Control::Text(_) | Control::Path(..) => self.controls((x0, x1)) - self.m.inset(),
            _ if row.label.is_empty() && !row.paths().is_empty() => {
                x1 - self.m.inset() - ARROW - ARROW_GAP
            }
            _ => x1 - self.m.inset(),
        });
        (end - start).max(160.0)
    }

    /// Where a slider's track starts in rows from `x0` to `x1`:
    /// [`Metrics::track`] from the end, or in a narrow window less, which
    /// leaves the words beside it the room for fewer lines.
    fn controls(&self, (x0, x1): (f32, f32)) -> f32 {
        let track = self.m.track().min(0.3 * (x1 - x0));
        (x1 - self.m.inset() - self.m.value() - track).max(x0 + self.m.slider())
    }

    /// How wide each segment of choice `row`, set in `indent`, is in a group
    /// that runs from `x0` to `x1`: [`SEGMENT`], or wider where its widest
    /// word needs more room, the control then starting further in, into
    /// the room its label leaves free. It is no wider than lets the control
    /// end at the group's inset with its arrow and its label before it: in
    /// a narrow window its words come closer to its sides, and where even
    /// [`SEGMENT_PAD_LEAST`] is too much, they are cut short, rather than
    /// run into each other or the label.
    pub(super) fn segment(&self, row: &Row, indent: f32, (x0, x1): (f32, f32)) -> f32 {
        if !segmented(row.control) {
            return SEGMENT;
        }
        let n = row.control.options().len().max(1) as f32;
        let m = self.m;
        let widest = (self.widest.get(row.path).copied()).unwrap_or_else(|| {
            // As the lines of what a row does are reckoned before the font
            // measures them, at the size of a choice's words.
            let chars = (row.control.options().iter())
                .map(|(word, _)| word.chars().count())
                .max()
                .unwrap_or(0);
            chars as f32 * m.about_char() / m.about_size() * looks::WORD
        });
        let label = if row.label.is_empty() {
            0.0
        } else {
            self.text_width(row.label) + ARROW_GAP
        };
        let start = x0 + m.inset() + indent + tile_room(row, m) + label + ARROW + ARROW_GAP;
        let room = (x1 - m.inset() - start).max(0.0);
        SEGMENT.max(widest + 2.0 * SEGMENT_PAD).min(room / n)
    }

    /// How many lines what `row` does takes `words` wide: as measured in the
    /// font, or reckoned before it is.
    fn lines_of(&self, row: &Row, words: f32) -> usize {
        match self.lines.get(&(row.path, words as u32)) {
            Some(&n) => n,
            None => {
                (row.about.chars().count() as f32 * self.m.about_char() / words).ceil() as usize
            }
        }
    }

    // ── The card ─────────────────────────────────────────────────────────────

    /// The card that describes the row the pointer was last on in the
    /// column, in a window `size` large with the window's `changes`: past
    /// the column, and past the parts' names where the page has its gauge,
    /// level with the row's top as far as the view lets it, and only while
    /// the row is in sight.
    pub(super) fn card(&self, size: (f32, f32), changes: &Changes) -> Option<Described> {
        if !self.beside(size) {
            return None;
        }
        let path = self.described?;
        let laid = self.lay(size);
        let gauged = laid.starts.len() > 1;
        let p = laid.rows.into_iter().find(|p| p.row.path == path)?;
        let [v0, v1] = self.view(size);
        if p.top() + p.height <= v0.y || p.top() >= v1.y {
            return None;
        }
        let m = self.m;
        let row = p.row;
        let names = if gauged { m.part_names() } else { 0.0 };
        let x0 = self.column(size).1 + names + m.card_gap();
        let (inner, width) = self.card_widths();
        // Down the card from its top, which is known once its height is.
        let mut y = m.gap();
        let label = y + m.about_line() / 2.0 + 1.0;
        y += m.about_line() + 2.0;
        let path = shows_path(row).then(|| {
            let middle = y + m.about_line() / 2.0;
            y += m.about_line();
            middle
        });
        let about = if row.about.is_empty() {
            (y, 0)
        } else {
            y += 6.0;
            let lines = self.said_lines(row.about, inner);
            let at = (y, lines);
            y += lines as f32 * m.about_line();
            at
        };
        let shipped = self.shipped.as_deref().filter(|_| shows_path(row));
        let facts = shipped
            .and_then(|c| super::offer::Offer::of(row, c))
            .map(|o| {
                y += 8.0;
                let now = o.shown();
                let now = if now.is_empty() {
                    "nothing".to_owned()
                } else {
                    now
                };
                let n = self.said_lines(&now, width);
                let shipped = (now, y, n);
                y += n as f32 * m.about_line();
                let takes = o.takes();
                let n = self.said_lines(&takes, width);
                let takes = (takes, y, n);
                y += n as f32 * m.about_line();
                Facts {
                    x: x0 + m.card() - m.inset() - width,
                    shipped,
                    takes,
                }
            });
        let reset = row.set_here(changes).then(|| {
            y += 10.0;
            let top = y;
            y += m.field_h();
            (top, top + m.field_h())
        });
        let h = y + m.gap();
        let top = p.top().min(v1.y - h).max(v0.y);
        let x = x0 + m.inset();
        Some(Described {
            row,
            rect: rect(x0, top, x0 + m.card(), top + h),
            label: top + label,
            path: path.map(|y| top + y),
            about: (top + about.0, about.1),
            facts: facts.map(|f| Facts {
                shipped: (f.shipped.0, top + f.shipped.1, f.shipped.2),
                takes: (f.takes.0, top + f.takes.1, f.takes.2),
                ..f
            }),
            reset: reset.map(|(a, b)| rect(x, top + a, x + m.button_w(), top + b)),
        })
    }

    /// How wide the card's lines run: what the row does, across the card
    /// within its insets, and a fact's value, past the facts' names, whose
    /// width is reckoned as the lines are before the font measures them.
    pub(super) fn card_widths(&self) -> (f32, f32) {
        let inner = self.m.card() - 2.0 * self.m.inset();
        let key = SHIPPED.chars().count() as f32 * self.m.about_char() + self.m.inset();
        (inner, inner - key)
    }

    /// How many lines `text` takes on the card `width` wide: as measured
    /// in the font, or reckoned before it is.
    fn said_lines(&self, text: &str, width: f32) -> usize {
        match self.said.get(&(text.to_owned(), width as u32)) {
            Some(&n) => n,
            None => {
                ((text.chars().count() as f32 * self.m.about_char() / width).ceil() as usize).max(1)
            }
        }
    }

    /// The row the card is to describe with the pointer at `local` in a
    /// window `size` large: the row with a label under it in the column;
    /// the last one while the pointer is elsewhere in the window, so that
    /// it can cross to the card, or between the rows; and none once that
    /// row is out of sight. A sheet open over the rows, or what the pointer
    /// holds, keeps it on its row.
    pub(super) fn describing(&self, local: (f32, f32), size: (f32, f32)) -> Option<&'static str> {
        if self.sheet_open() || self.holding() {
            return self.described;
        }
        if !self.beside(size) {
            return None;
        }
        let under = (self.row_at(local, size)).filter(|r| !r.label.is_empty());
        let path = under.map(|r| r.path).or(self.described)?;
        let [v0, v1] = self.view(size);
        let p = self
            .lay(size)
            .rows
            .into_iter()
            .find(|p| p.row.path == path)?;
        (p.top() + p.height > v0.y && p.top() < v1.y).then_some(path)
    }

    // ── A part's codes ───────────────────────────────────────────────────────

    /// How many of a part's codes fit a line in a group that runs `across`.
    fn codes_across(&self, (x0, x1): (f32, f32)) -> usize {
        let room = x1 - x0 - 2.0 * self.m.inset();
        ((room / self.m.code_w()).floor() as usize).max(1)
    }

    fn codes_height(&self, count: usize, across: (f32, f32)) -> f32 {
        count.div_ceil(self.codes_across(across)) as f32 * self.m.code_row() + 6.0
    }

    /// Each code's box in row `p`, where it holds a part's codes: as many
    /// to a line as fit at their narrowest, each line across the group.
    pub(super) fn code_rects(&self, p: &Placed) -> Vec<[Point; 2]> {
        let Control::Codes(codes) = p.row.control else {
            return Vec::new();
        };
        let (g0, g1) = (p.group[0].x, p.group[1].x);
        let per = self.codes_across((g0, g1));
        let (x0, x1) = (g0 + self.m.inset(), g1 - self.m.inset());
        let w = (x1 - x0) / per as f32;
        (0..codes.len())
            .map(|i| {
                let x = x0 + (i % per) as f32 * w;
                let y = p.top() + (i / per) as f32 * self.m.code_row();
                rect(x, y, x + w - 6.0, y + self.m.code_row())
            })
            .collect()
    }

    /// The codes the part's text fields take, where it lists any.
    pub(super) fn codes(&self) -> &'static [(&'static str, &'static str)] {
        (self.shown_rows().into_iter())
            .find_map(|r| match r.control {
                Control::Codes(codes) => Some(codes),
                _ => None,
            })
            .unwrap_or(&[])
    }
}

/// Whether `row` shows its path in `config.luau` after its label: not a
/// block, and not a row that stands for no setting of the file's, a
/// widget's part of the bar or the session's switches, which hold only
/// while tonish runs.
pub(super) fn shows_path(row: &Row) -> bool {
    !row.label.is_empty() && !row.path.contains('~') && !row.path.starts_with("session.")
}

/// Between a row's label and its path, and between a part's name in its
/// heading and where the bar holds its widget.
pub(super) const PATH_GAP: f32 = 10.0;

/// The room between a path's field and its button.
const CHOOSE_GAP: f32 = 8.0;

/// Whether area `i` is the first of its section, which the section's
/// heading stands before in the sidebar.
fn starts_section(i: usize) -> bool {
    i == 0 || AREAS[i].section != AREAS[i - 1].section
}

/// Whether what shows holds motions, whose animation shows with them.
fn animated(shown: &[Shown]) -> bool {
    (shown.iter()).any(|s| s.rows.iter().any(|r| demo::shows(r.path)))
}

/// The widget `part` is the whole of, whose heading says where the bar
/// holds it: one that starts with the widget's place on the bar, after the
/// preview across its top where it has one.
pub(super) fn whole_widget(part: &Part) -> Option<&'static str> {
    let first = part.groups.iter().find(|g| !g.previews())?;
    part.widget
        .filter(|_| first.title == super::areas::group::ON_THE_BAR)
}
