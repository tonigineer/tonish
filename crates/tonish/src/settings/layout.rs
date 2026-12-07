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
    Tab(usize),
    Menu,
    /// The field that finds a setting.
    Search,
    /// The button that opens the list of fonts, and a family in it.
    FontButton(&'static str),
    FontItem(usize),
    /// A scrollbar, the page's or the list of fonts'.
    Bar(Bar),
    /// In the editor of the bar's widgets: entry `usize` of part `usize`,
    /// a widget or a spacer; the cross on a spacer, or Remove in its sheet,
    /// by its part and its place there; a part's +; a widget's chip in the
    /// palette, by its name, and the palette's Spacer; and in the picker a
    /// part's + opens, a widget and Spacer.
    Entry(usize, usize),
    RemoveSpacer(usize, usize),
    Add(usize),
    Palette(&'static str),
    PaletteSpacer,
    Pick(&'static str),
    PickSpacer,
    Slider(&'static str),
    Toggle(&'static str),
    Segment(&'static str, usize),
    Picker(Kind),
    /// The arrow before a setting the window changed.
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
    /// In the sheet of colours: the + beside Yours, which opens the picker
    /// of any colour, a part of the picker, the field of its hex, and its
    /// button that keeps the colour among the user's own.
    AnyColour,
    Mix(super::mixer::Mix),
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
    /// How far its label is set in, for a row that hangs on another.
    pub(super) indent: f32,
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
    /// Where the motions' part shows their animation.
    pub(super) stage: Option<[Point; 2]>,
    /// Where each part's heading starts down the page, unscrolled.
    pub(super) starts: Vec<(usize, f32)>,
    pub(super) run: Run,
}

impl Laid {
    /// How far the page scrolls for part `part` to show from its heading,
    /// right under the strip, as far as the page scrolls: for a part none
    /// of whose rows applies, which has no heading, from the next part's;
    /// past the last heading, at the end; and on a page without headings,
    /// at the top.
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

/// The arrow that drops a changed setting: on the row's first line, just
/// before its control, so that it is read with the value it drops. A
/// block, whose words lead it, has it at the end of their first line,
/// which they stop short of.
pub(super) fn dot_rect(p: &Placed) -> [Point; 2] {
    let (end, middle) = match p.row.control {
        _ if p.row.label.is_empty() => {
            (p.group[1].x - p.m.inset(), p.top() + p.m.about_line() / 2.0)
        }
        // A command's field has a line of its own, which leaves the
        // label's line to the arrow, at its end, over the field's end.
        Control::Command(_) => (p.group[1].x - p.m.inset(), p.middle),
        _ => (control_start(p) - DOT_GAP, p.middle),
    };
    rect(end - DOT, middle - 10.0, end, middle + 10.0)
}

pub(super) fn toggle_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let (w, h) = looks::TOGGLE;
    rect(x1 - w, p.middle - h / 2.0, x1, p.middle + h / 2.0)
}

pub(super) fn segment_rect(p: &Placed, i: usize, n: usize) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let x0 = x1 - n as f32 * SEGMENT + i as f32 * SEGMENT;
    let h = looks::CHOICE / 2.0;
    rect(x0, p.middle - h, x0 + SEGMENT, p.middle + h)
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
        Control::Paint(_) => {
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
    /// every area.
    pub(super) fn tabs(&self) -> &'static [Part] {
        if self.searching() {
            &[]
        } else {
            self.area().parts
        }
    }

    pub(super) fn tabbed(&self) -> bool {
        !self.tabs().is_empty()
    }

    /// Keeps what laying out and finding a press need of the settings the
    /// window is drawn with, since neither has them: the bar's lists, the
    /// user's own colours, the length of the indicator's preview and the
    /// depth of the bar the notification's hangs from, the NZXT presets',
    /// and the rows that don't apply, which the layout leaves out, as it
    /// does those of the presets the window doesn't show and those of what
    /// the machine lacks.
    pub(super) fn take(&mut self, config: &Config) {
        self.take_lists(config);
        self.previews.take(config);
        self.take_presets(config);
        self.palette = config.theme.palette.clone();
        self.left_out = (areas::rows())
            .filter(|r| {
                r.when.is_some_and(|applies| !applies(config))
                    || self.another_preset(r.path)
                    || super::widgets::gamemode::lacking(r.path, config)
                    || super::widgets::nzxt::lacking(r.path)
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
    pub(super) fn shown(&self) -> Vec<Section> {
        let sections = if self.searching() {
            vec![Section {
                part: None,
                groups: self.found(),
            }]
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
        // A row shown in a sheet of its own stays in its group, where the
        // search and the command line find it, but not in the part.
        (part.groups.iter())
            .map(|g| Shown {
                title: g.title.to_owned(),
                rows: (self.applying(g.rows).into_iter())
                    .filter(|r| !super::arrange::IN_SHEETS.contains(&r.path))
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
    /// own, or what the search found.
    pub(super) fn scrolled(&self) -> Scroll {
        if self.searching() {
            return self.found_scroll;
        }
        self.scroll[self.area.min(AREAS.len() - 1)]
    }

    pub(super) fn scrolled_mut(&mut self) -> &mut Scroll {
        if self.searching() {
            return &mut self.found_scroll;
        }
        &mut self.scroll[self.area.min(AREAS.len() - 1)]
    }

    /// Marks the tab of the part at the top of the page as `laid` lays it
    /// out, as the page is scrolled by hand: the last part whose heading
    /// has reached the strip, or the last part once the page is at its end,
    /// where a short last part's heading never reaches the strip.
    pub(super) fn follow(&mut self, laid: &Laid) {
        if let Some(part) = laid.part_at(self.scrolled().at) {
            self.part[self.area] = part;
        }
    }

    /// Whether a sheet or a list is open over the page: a picker, the
    /// colour schemes, the profiles, the sheet of colours, the list of
    /// fonts, or one of the bar's widgets' sheets, which then alone takes
    /// the pointer.
    pub(super) fn sheet_open(&self) -> bool {
        self.picking.is_some()
            || self.schemes
            || self.profile_list.is_some()
            || self.painting.is_some()
            || self.font_list.is_some()
            || self.adding.is_some()
            || self.spacer_sheet.is_some()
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

    pub(super) fn search_rect(&self) -> [Point; 2] {
        let (x0, x1) = self.m.sidebar();
        let top = (self.profile_rect()).map_or(self.m.margin(), |[_, b]| b.y + 8.0);
        rect(x0, top, x1, top + self.m.field_h())
    }

    /// The room the areas show in, down to the window's margin, which in a
    /// short window is less than they take, so that they scroll.
    pub(super) fn areas_view(&self, (_, h): (f32, f32)) -> [Point; 2] {
        let (x0, x1) = self.m.sidebar();
        let [_, s1] = self.search_rect();
        let top = s1.y + 10.0;
        rect(x0, top, x1, (h - self.m.margin()).max(top))
    }

    /// How far the areas scroll in a window `size` large.
    pub(super) fn areas_most(&self, size: (f32, f32)) -> f32 {
        let [v0, v1] = self.areas_view(size);
        (AREAS.len() as f32 * self.m.item() - (v1.y - v0.y)).max(0.0)
    }

    pub(super) fn area_rect(&self, i: usize, size: (f32, f32)) -> [Point; 2] {
        let [v0, v1] = self.areas_view(size);
        let at = self.side_scroll.clamp(0.0, self.areas_most(size));
        let y = v0.y + i as f32 * self.m.item() - at;
        rect(v0.x, y, v1.x, y + self.m.item() - 2.0)
    }

    /// What of the sidebar is at `local`.
    fn side_hit(&self, local: (f32, f32), size: (f32, f32)) -> Option<Hit> {
        if self.profile_rect().is_some_and(|r| contains(r, local)) {
            return Some(Hit::ProfilesButton);
        }
        if contains(self.search_rect(), local) {
            return Some(Hit::Search);
        }
        if !contains(self.areas_view(size), local) {
            return None;
        }
        (0..AREAS.len())
            .find(|&i| contains(self.area_rect(i, size), local))
            .map(Hit::Area)
    }

    // ── The main column ──────────────────────────────────────────────────────

    /// The button the folded sidebar comes out at, before the area's name.
    pub(super) fn menu_rect(&self) -> [Point; 2] {
        let (x, y) = (self.m.margin(), self.m.header());
        rect(x, y - 14.0, x + 30.0, y + 14.0)
    }

    /// Where the area's name starts across, in a window `size` large.
    pub(super) fn title_at(&self, size: (f32, f32)) -> f32 {
        if self.folded(size) {
            self.menu_rect()[1].x + 10.0
        } else {
            self.m.content()
        }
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

    /// Where the rows run across, in a window `size` large: from past the
    /// sidebar, or from the window's margin where the sidebar is folded, to
    /// the window's other margin, or as far as the page runs at the most.
    pub(super) fn column(&self, size: (f32, f32)) -> (f32, f32) {
        let x0 = if self.folded(size) {
            self.m.margin()
        } else {
            self.m.content()
        };
        let x1 = (size.0 - self.m.margin()).min(x0 + self.m.content_max());
        (x0, x1.max(x0))
    }

    /// The columns the groups fill, in a window `size` large: two side by
    /// side where each is at least [`TWO_COLUMNS`] wide, which keeps a
    /// row's label and its control near enough to read together; otherwise
    /// the column alone.
    pub(super) fn columns(&self, size: (f32, f32)) -> Vec<(f32, f32)> {
        let (x0, x1) = self.column(size);
        let half = (x1 - x0 - self.m.gap()) / 2.0;
        if half >= TWO_COLUMNS {
            vec![(x0, x0 + half), (x1 - half, x1)]
        } else {
            vec![(x0, x1)]
        }
    }

    /// How high the animation is, `w` wide: the line that names its
    /// setting, and the picture.
    fn stage_height(&self, w: f32) -> f32 {
        self.m.tabs() + self.m.below_tabs() + demo::height(w)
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
    /// scroll. In a wide window the groups fill two columns, each group the
    /// shorter one so far: the motions have their animation at the top of
    /// the second, and a group that runs across both, as the bar's widgets
    /// do, has the groups under it in order down the columns. Each section
    /// starts under everything before it.
    pub(super) fn lay(&self, size: (f32, f32)) -> Laid {
        let (mut groups, mut rows) = (Vec::new(), Vec::new());
        let columns = self.columns(size);
        // Where the tracks run in a column from `x0` to `x1`.
        let tracks = |(x0, x1): (f32, f32)| {
            let end = x1 - self.m.inset() - self.m.value();
            (self.controls((x0, x1)), end)
        };
        // From the top of what shows, and moved by the scroll once its
        // height, and so how far it scrolls, is known.
        let mut bottoms = vec![0.0; columns.len()];
        let (mut stage, mut headings, mut starts) = (None, Vec::new(), Vec::new());
        for (n, section) in self.shown().into_iter().enumerate() {
            // The room under the tallest column holds one group's gap
            // already, which the gap between sections takes the place of.
            let mut top = bottoms.iter().copied().fold(0.0, f32::max);
            if n > 0 {
                top += self.m.section_gap() - self.m.gap();
            }
            if let Some(part) = section.part {
                let across = (columns[0].0, columns[columns.len() - 1].1);
                headings.push((part, rect(across.0, top, across.1, top + self.m.heading())));
                starts.push((part, top));
                top += self.m.heading();
            }
            bottoms.iter_mut().for_each(|b| *b = top);
            let shown = section.groups;
            // The motions' animation at the top of the last column, no wider
            // than its pictures read well side by side.
            if !self.searching() && animated(&shown) {
                let last = columns.len() - 1;
                let (sx0, sx1) = columns[last];
                let w = (sx1 - sx0).min(STAGE);
                let h = self.stage_height(w);
                stage = Some(rect(sx0, top, sx0 + w, top + h));
                bottoms[last] = top + h + self.m.gap();
            }
            let under = self.under_whole(&shown, &columns);
            for (i, s) in shown.into_iter().enumerate() {
                let whole = whole(&s);
                let shorter = (0..columns.len())
                    .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
                    .unwrap_or(0);
                let k = under.map_or(shorter, |(after, first)| {
                    if i <= after {
                        shorter
                    } else {
                        usize::from(i > after + first).min(columns.len() - 1)
                    }
                });
                // A group that runs across every column goes under all
                // before it.
                let ((x0, x1), top) = if whole {
                    let top = bottoms.iter().copied().fold(0.0, f32::max);
                    ((columns[0].0, columns[columns.len() - 1].1), top)
                } else {
                    (columns[k], bottoms[k])
                };
                let track = tracks((x0, x1));
                let first = rows.len();
                let mut row_top = top + self.m.title();
                for row in s.rows {
                    let lines = self.lines_of(row, self.words(row, (x0, x1)));
                    let height = self.row_height(row, lines, (x0, x1));
                    rows.push(Placed {
                        row,
                        group: rect(x0, top, x1, top),
                        middle: row_top + self.m.row() / 2.0,
                        height,
                        lines,
                        track,
                        indent: row.when.map_or(0.0, |_| self.m.indent()),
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
                let bottom = g[1].y + self.m.gap();
                if whole {
                    bottoms.iter_mut().for_each(|b| *b = bottom);
                } else {
                    bottoms[k] = bottom;
                }
            }
        }
        let height = bottoms.into_iter().fold(0.0, f32::max);
        let [v0, v1] = self.view(size);
        let run = Run {
            height: (height - self.m.gap()).max(0.0),
            view: (v1.y - v0.y).max(0.0),
        };
        let dy = v0.y - self.scrolled().at.clamp(0.0, run.most());
        let moved = |[a, b]: [Point; 2]| rect(a.x, a.y + dy, b.x, b.y + dy);
        Laid {
            headings: (headings.into_iter()).map(|(i, h)| (i, moved(h))).collect(),
            groups: (groups.into_iter()).map(|(t, g)| (t, moved(g))).collect(),
            rows: rows.into_iter().map(|p| p.moved(dy)).collect(),
            stage: stage.map(moved),
            starts,
            run,
        }
    }

    /// For the groups under one that runs across every column, which keep
    /// their order down the columns rather than each going to the shorter
    /// column, so that a column holds what belongs together at any font:
    /// that group's place in `shown`, and how many of those under it the
    /// first column takes, as many as leaves the two most even. None where
    /// no group runs across.
    fn under_whole(&self, shown: &[Shown], columns: &[(f32, f32)]) -> Option<(usize, usize)> {
        let after = shown.iter().position(whole)?;
        let heights: Vec<f32> = (shown[after + 1..].iter())
            .map(|s| self.group_height(s, columns[0]))
            .collect();
        let total: f32 = heights.iter().sum();
        let first = (0..=heights.len())
            .min_by(|&a, &b| {
                let uneven = |n: usize| {
                    let left: f32 = heights[..n].iter().sum();
                    (2.0 * left - total).abs()
                };
                uneven(a).total_cmp(&uneven(b))
            })
            .unwrap_or(0);
        Some((after, first))
    }

    /// How high group `s` is in a group that runs `across`, as [`lay`]
    /// stacks it, with the room under it.
    ///
    /// [`lay`]: Settings::lay
    pub(super) fn group_height(&self, s: &Shown, across: (f32, f32)) -> f32 {
        let rows: f32 = (s.rows.iter())
            .map(|row| {
                let lines = self.lines_of(row, self.words(row, across));
                self.row_height(row, lines, across)
            })
            .sum();
        self.m.title() + rows + 6.0 + self.m.gap()
    }

    /// The scrollbar's room, in the window's margin beside the rows, wider
    /// than it is drawn, for a hand to find.
    pub(super) fn rows_bar(&self, size: (f32, f32)) -> [Point; 2] {
        let [v0, v1] = self.view(size);
        rect(v1.x + 1.0, v0.y, v1.x + 12.0, v1.y)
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

    /// Row `path`, where what shows has it, scrolled out of sight or not,
    /// or in the sheet open over it.
    pub(super) fn placed(&self, size: (f32, f32), path: &str) -> Option<Placed> {
        if let Some(p) = self.sheet_row(size).filter(|p| p.row.path == path) {
            return Some(p);
        }
        self.rows(size).into_iter().find(|p| p.row.path == path)
    }

    /// Each tab's start and end along the strip, from its start: as wide as
    /// its part's name, measured as the window was drawn, or reckoned
    /// before.
    pub(super) fn spans(&self) -> Vec<(f32, f32)> {
        let mut x = 0.0;
        (self.tabs().iter())
            .map(|t| {
                let name = (self.widths.get(t.name).copied())
                    .unwrap_or(t.name.chars().count() as f32 * self.m.tab_char());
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

    /// An open picker's box, the looks', the icons' or the fonts': hanging
    /// from the button that opened it, below it, or above it where there is
    /// more room there. The controls' picker spans both columns, as many
    /// looks to a line as fit, and only as high as their lines need; the
    /// icons' is only as wide as its boxes; the others keep a size of their
    /// own, so that what they hold keeps its size.
    pub(super) fn sheet(&self, size: (f32, f32)) -> [Point; 2] {
        if let Some(r) = self.arrange_sheet(size) {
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
            (None, Control::Paint(_) | Control::Badge(_)) => self.painting == Some(row.path),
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
        } else {
            (self.m.column().min(x1 - x0), self.m.sheet())
        };
        let button = if profiles {
            self.profile_rect()
        } else {
            (self.rows(size).into_iter())
                .find(|p| opener(p.row))
                .map(|p| picker_rect(&p))
        };
        let Some([b0, b1]) = button else {
            return rect(x0, self.m.top(), x0 + w, self.m.top() + h);
        };
        let left = if profiles { x0 } else { (b1.x - w).max(x0) };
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

    /// Row `row` laid out in a sheet `[s0, s1]` from `top` down, as it would
    /// be in a group that box wide, for a row a sheet shows in place of its
    /// part: its control takes the pointer, draws and is held as anywhere.
    pub(super) fn placed_in(&self, row: &'static Row, [s0, s1]: [Point; 2], top: f32) -> Placed {
        let end = s1.x - self.m.inset() - self.m.value();
        Placed {
            row,
            group: [s0, s1],
            middle: top + self.m.row() / 2.0,
            height: self.m.row(),
            lines: 0,
            track: (self.controls((s0.x, s1.x)), end),
            indent: 0.0,
            top_y: top,
            m: self.m,
        }
    }

    /// The row at `local`, all of its lines, where the rows show.
    pub(super) fn row_at(&self, local: (f32, f32), size: (f32, f32)) -> Option<&'static Row> {
        if !contains(self.view(size), local) {
            return None;
        }
        (self.rows(size).into_iter())
            .find(|p| {
                let [g0, g1] = p.group;
                contains(rect(g0.x, p.top(), g1.x, p.top() + p.height), local)
            })
            .map(|p| p.row)
    }

    /// The setting whose animation shows, and since when: the motion the
    /// pointer was last on, or else the first on the page.
    pub(super) fn focused(&self) -> Option<(&'static Row, Option<Instant>)> {
        let rows = self.shown_rows();
        let mut animated = rows.into_iter().filter(|r| demo::shows(r.path));
        let first = animated.next()?;
        let Some((path, since)) = self.focus else {
            return Some((first, None));
        };
        if first.path == path {
            return Some((first, Some(since)));
        }
        Some(match animated.find(|r| r.path == path) {
            Some(row) => (row, Some(since)),
            None => (first, None),
        })
    }

    /// Show what the page's first motion does, from now, where it has
    /// one.
    pub(super) fn refocus(&mut self) {
        let first = (self.shown_rows().into_iter()).find(|r| demo::shows(r.path));
        if let Some(row) = first {
            self.focus = Some((row.path, Instant::now()));
        }
    }

    /// What is at `local`, from the top-left corner of a window `size`
    /// large, with the window's `changes`. Over an open picker only the
    /// picker is; over the sidebar folded out, only the sidebar; and of the
    /// rows only those in sight.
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
        if let Some(kind) = self.picking {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            let look = (0..kind.count()).find(|&i| contains(look_rect(sheet, kind, i), local));
            return Some(look.map_or(Hit::Sheet, Hit::Look));
        }
        if self.adding.is_some() || self.spacer_sheet.is_some() {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            return Some(self.arrange_hit(size, local, changes));
        }
        if self.sidebar(size) {
            let side = self.side_hit(local, size);
            if side.is_some() || self.folded(size) {
                return side;
            }
        } else if contains(self.menu_rect(), local) {
            return Some(Hit::Menu);
        }
        if let Some((i, _)) = (self.tab_rects(size).into_iter()).find(|&(_, r)| contains(r, local))
        {
            return Some(Hit::Tab(i));
        }
        if self.rows_thumb(size).is_some() && contains(self.rows_bar(size), local) {
            return Some(Hit::Bar(Bar::Rows));
        }
        if !contains(self.view(size), local) {
            return None;
        }
        for p in self.lay(size).rows {
            if let Some(hit) = self.editor_at(&p, local) {
                return Some(hit);
            }
            if let Some(i) = (self.code_rects(&p).iter()).position(|r| contains(*r, local)) {
                return Some(Hit::Code(i));
            }
            if p.row.set_here(changes) && contains(dot_rect(&p), local) {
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
            if self.label_rect(&p).is_some_and(|r| contains(r, local)) {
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
                x1 - self.m.inset() - DOT - DOT_GAP
            }
            _ => x1 - self.m.inset(),
        });
        (end - start).max(160.0)
    }

    /// Where the groups of `s` run across, among `columns`: one that runs
    /// across them all, as the bar's widgets do, across every column, any
    /// other in one, all of which are as wide.
    pub(super) fn across(&self, s: &Shown, columns: &[(f32, f32)]) -> (f32, f32) {
        if whole(s) {
            (columns[0].0, columns[columns.len() - 1].1)
        } else {
            columns[0]
        }
    }

    /// Where a slider's track starts in rows from `x0` to `x1`:
    /// [`Metrics::track`] from the end, or in a narrow window less, which
    /// leaves the words beside it the room for fewer lines.
    fn controls(&self, (x0, x1): (f32, f32)) -> f32 {
        let track = self.m.track().min(0.3 * (x1 - x0));
        (x1 - self.m.inset() - self.m.value() - track).max(x0 + self.m.slider())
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

/// Whether group `s` runs across every column: the bar's widgets, whose
/// lists want the room, the notification's preview, which shows a stretch
/// of the bar the column hangs from, and the NZXT presets' switch, which
/// heads the groups of the preset it picks, kept in order under it.
fn whole(s: &Shown) -> bool {
    (s.rows.iter()).any(|r| {
        matches!(
            r.control,
            Control::Arrange
                | Control::Preview(Preview::Notification)
                | Control::Nzxt(super::nzxt::Block::Modes)
        )
    })
}

/// Whether `row` shows its path in `config.luau` after its label: not a
/// block, and not a row that stands for no setting of the file's, a
/// widget's part of the bar or the About area's switches, which hold only
/// while tonish runs.
pub(super) fn shows_path(row: &Row) -> bool {
    !row.label.is_empty() && !row.path.contains('~') && !row.path.starts_with("session.")
}

/// Between a row's label and its path, and between a part's name in its
/// heading and where the bar holds its widget.
pub(super) const PATH_GAP: f32 = 10.0;

/// The room between a path's field and its button.
const CHOOSE_GAP: f32 = 8.0;

/// Whether what shows holds motions, whose animation shows with them.
fn animated(shown: &[Shown]) -> bool {
    (shown.iter()).any(|s| s.rows.iter().any(|r| demo::shows(r.path)))
}

/// The widget `part` is the whole of, whose heading says where the bar
/// holds it: one that starts with the widget's place on the bar, after the
/// preview across its top where it has one. Scale & Brightness, whose
/// brightness comes after the scale of every surface, is none.
pub(super) fn whole_widget(part: &Part) -> Option<&'static str> {
    let first = part.groups.iter().find(|g| !g.previews())?;
    part.widget
        .filter(|_| first.title == super::areas::group::ON_THE_BAR)
}
