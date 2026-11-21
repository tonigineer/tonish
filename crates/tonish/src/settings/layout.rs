use std::time::Instant;

use renderer::Point;

use super::pages::{ABOUT, Control, Kind, PAGES, Row, Tab};
use super::picker::look_rect;
use super::scroll::{Run, slide};
use super::*;
use crate::changes::Changes;
use crate::looks::{self, Look};

/// What the pointer is on: what a press does, and what lights up under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    Full,
    Page(usize),
    Tab(usize),
    /// The heading over a section, which folds or unfolds it.
    Heading(usize),
    /// The button that opens the list of fonts, and a family in it.
    FontButton(&'static str),
    FontItem(usize),
    /// A scrollbar, the page's or the list of fonts'.
    Bar(Bar),
    /// Widget `usize` of the bar's part `usize`, as a chip on the Bar page.
    Chip(usize, usize),
    /// The strip's buttons that add a spacer to the bar, and take the one
    /// last clicked off it.
    AddSpacer,
    RemoveSpacer,
    Slider(&'static str),
    Toggle(&'static str),
    Segment(&'static str, usize),
    Picker(Kind),
    /// The arrow before a setting the panel changed.
    Unset(&'static str),
    /// Corner `usize`, top left first, of the small bar before a radius's
    /// slider.
    Corner(&'static str, usize),
    /// A text field.
    Field(&'static str),
    /// One of the codes beside a tab's text fields.
    Code(usize),
    /// One of the looks in the open picker.
    Look(usize),
    /// A part of the memory on the About page, which a press opens and
    /// closes.
    MemPart(usize),
    /// A span the About page's bars can show, by its place.
    Span(usize),
    /// The button that opens the colour schemes, and a scheme in them.
    SchemeButton,
    Scheme(usize),
    /// The button that opens the sheet of colours for a setting, and a
    /// colour in it.
    PaintButton(&'static str),
    Paint(usize),
    /// The open picker, between its looks.
    Sheet,
}

/// What a scrollbar scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bar {
    Rows,
    Fonts,
}

/// A row as laid out: its group's box, the middle of its first line, where
/// its label and its control are, its height with the lines of what it does
/// below, filling the monitor, and its slider's track, if it has one.
pub(super) struct Placed {
    pub(super) row: &'static Row,
    pub(super) group: [Point; 2],
    pub(super) middle: f32,
    pub(super) height: f32,
    pub(super) lines: usize,
    pub(super) track: (f32, f32),
    /// Where a text field starts across, and its middle down: under its
    /// label as a panel, which leaves the field the row's width.
    pub(super) field: f32,
    pub(super) field_y: f32,
    /// The middle of the label's line, which is the control's, `middle`,
    /// but where the two don't fit side by side, and the label goes above.
    pub(super) label_y: f32,
    top_y: f32,
    /// The panel's sizes it was laid out at.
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
        self.field_y += dy;
        self.label_y += dy;
        self.top_y += dy;
        self
    }
}

/// The page as laid out from the card's top-left corner, scrolled as far
/// as it is: each tab's heading, where the page has several, by its name
/// and the top of its line; the groups, by their titles; the rows; the
/// animation and the widget's panel; and the sections unscrolled, for the
/// scroll.
pub(super) struct Laid {
    pub(super) headings: Vec<(&'static str, f32)>,
    pub(super) groups: Vec<(&'static str, [Point; 2])>,
    pub(super) rows: Vec<Placed>,
    /// Filling the monitor, where the motions' section shows their
    /// animation, while it is unfolded.
    pub(super) stage: Option<[Point; 2]>,
    /// Filling the monitor, where the panel of the widget whose settings
    /// show is, beside them.
    pub(super) preview: Option<[Point; 2]>,
    /// The strip's group, among the groups, where the page has one.
    pub(super) strip: Option<usize>,
    /// Where the strip ends while it stays at the top of the room, the
    /// page scrolling on beneath it: what lies above shows nowhere.
    pub(super) pin: Option<f32>,
    pub(super) run: Run,
}

/// A row's height, with `lines` of what it does under its label, and with
/// room under a text field for what its text comes to, the field under its
/// label where it is `stacked`.
fn row_height(m: Metrics, row: &Row, lines: usize, stacked: bool) -> f32 {
    let height = m.row() + lines as f32 * m.about_line() + if lines > 0 { 6.0 } else { 0.0 };
    match row.control {
        Control::Text(_) if stacked => m.label_line() + m.field_h() + m.result() + 10.0,
        Control::Text(_) => height.max(m.row() + m.result() + 4.0),
        Control::Board(b) => b.height(m) + 4.0,
        Control::Strip => super::widgets::strip_height(height) + 6.0,
        Control::Rule => m.label_line() + 12.0,
        _ => height,
    }
}

pub(super) fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> [Point; 2] {
    [Point::new(x0, y0), Point::new(x1, y1)]
}

pub(super) fn contains([p0, p1]: [Point; 2], (x, y): (f32, f32)) -> bool {
    (p0.x..p1.x).contains(&x) && (p0.y..p1.y).contains(&y)
}

/// `at` on the monitor from the card's top-left corner, and the card's
/// size, which the layout follows.
pub(super) fn local(at: (f32, f32), [p0, p1]: [Point; 2]) -> ((f32, f32), (f32, f32)) {
    ((at.0 - p0.x, at.1 - p0.y), (p1.x - p0.x, p1.y - p0.y))
}

/// Page `i`'s button in the sidebar of a card `h` high: About at its foot,
/// the rest from its top.
pub(super) fn page_rect(m: Metrics, i: usize, h: f32) -> [Point; 2] {
    let y = if i == ABOUT {
        h - m.margin() - m.item()
    } else {
        m.top() + i as f32 * m.item()
    };
    rect(m.sidebar().0, y, m.sidebar().1, y + m.item() - 2.0)
}

/// The header's buttons, from the card's right side `w` in.
pub(super) fn close_rect(m: Metrics, w: f32) -> [Point; 2] {
    rect(w - 40.0, m.header() - 12.0, w - 12.0, m.header() + 12.0)
}

pub(super) fn full_rect(m: Metrics, w: f32) -> [Point; 2] {
    rect(w - 70.0, m.header() - 12.0, w - 42.0, m.header() + 12.0)
}

/// The arrow before a changed setting's label, between its group's side
/// and the label.
pub(super) fn dot_rect(p: &Placed) -> [Point; 2] {
    let x0 = p.group[0].x;
    rect(
        x0 + 4.0,
        p.label_y - 10.0,
        x0 + p.m.lead() - 4.0,
        p.label_y + 10.0,
    )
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

/// A text field, from its start to the end of its row.
pub(super) fn field_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    rect(
        p.field,
        p.field_y - p.m.field_h() / 2.0,
        x1,
        p.field_y + p.m.field_h() / 2.0,
    )
}

pub(super) fn picker_rect(p: &Placed) -> [Point; 2] {
    let x1 = p.group[1].x - p.m.inset();
    let (w, h) = p.m.picker();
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
        Control::Choice(_) | Control::Presets(_) => (0..n)
            .map(|i| (Hit::Segment(path, i), segment_rect(p, i, n)))
            .collect(),
        Control::Colors(_) => (0..n)
            .map(|i| (Hit::Segment(path, i), swatch(p, i, n).1))
            .collect(),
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
        Control::Board(super::pages::Board::Memory) => {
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
        Control::Board(super::pages::Board::Now) => {
            let k = p.m.small() / 10.5;
            let x1 = p.group[1].x - p.m.inset();
            (super::board::span_rects(x1, p.top() + 2.0, k)
                .into_iter()
                .enumerate())
            .map(|(i, r)| (Hit::Span(i), r))
            .collect()
        }
        Control::Board(_) | Control::Rule => Vec::new(),
        // What a chip is depends on the widgets the bar has, which the
        // panel, not the row, knows.
        Control::Widgets(_) | Control::Strip => Vec::new(),
        Control::Text(_) => vec![(Hit::Field(path), field_rect(p))],
    }
}

impl Settings {
    /// The page's sections: filling the monitor, the Bar page's parts are
    /// one strip, in a section of their own.
    pub(super) fn tabs(&self) -> &'static [Tab] {
        let page = &PAGES[self.page];
        match (page.name, self.full) {
            ("Bar", true) => super::pages::BAR_FULL.tabs,
            ("Bar", false) => super::pages::BAR_PANEL.tabs,
            _ => page.tabs,
        }
    }

    /// As a panel, the Bar page's appearance shows from the start, and its
    /// widgets open it filling the monitor.
    pub(super) fn bar_panel_opens(&self, i: usize) -> bool {
        std::ptr::eq(self.tabs(), super::pages::BAR_PANEL.tabs) && i == 0
    }

    pub(super) fn bar_panel_opener(&self, i: usize) -> bool {
        !self.full && std::ptr::eq(self.tabs(), super::pages::BAR_PANEL.tabs) && i == 1
    }

    pub(super) fn tabbed(&self) -> bool {
        self.tabs().len() > 1
    }

    /// The tab whose section is read now, on a card `size` large.
    pub(super) fn tab(&self, size: (f32, f32)) -> usize {
        self.lay(size).run.section(self.scroll[self.page].at)
    }

    /// Where the rows show from, down the card: below the tabs where the
    /// page has them.
    pub(super) fn top(&self) -> f32 {
        if self.tabbed() {
            self.m.top() + self.m.tabs() + self.m.below_tabs()
        } else {
            self.m.top()
        }
    }

    /// The room the rows show in, on a card `size` large: the column, down
    /// to the card's margin.
    pub(super) fn view(&self, size: (f32, f32)) -> [Point; 2] {
        let (x0, x1) = self.column(size);
        rect(x0, self.top(), x1, size.1 - self.m.margin())
    }

    /// Where the rows run across, on a card `w` wide: across the page, but
    /// for the codes beside them on a panel whose page has text fields.
    pub(super) fn column(&self, (w, _): (f32, f32)) -> (f32, f32) {
        let x1 = w - self.m.margin();
        if self.codes().is_empty() || self.full {
            (self.m.content(), x1)
        } else {
            (self.m.content(), x1 - self.m.codes_w() - self.m.codes_gap())
        }
    }

    /// The columns the groups fill, on a card `size` large: filling the
    /// monitor, two side by side where each is at least [`TWO_COLUMNS`]
    /// wide, which keeps the lines of what a row does short enough to read
    /// with its control in sight; otherwise the column alone.
    pub(super) fn columns(&self, size: (f32, f32)) -> Vec<(f32, f32)> {
        let (x0, x1) = self.column(size);
        let half = (x1 - x0 - self.m.gap()) / 2.0;
        if self.full && half >= TWO_COLUMNS {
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

    /// The codes the page's text fields take: the clock's while its
    /// settings show, which only fill the monitor; as a panel, a page's.
    pub(super) fn codes(&self) -> &'static [(&'static str, &'static str)] {
        if self.selected.as_deref() == Some("clock") {
            return super::widgets::clock::CODES;
        }
        if self.full {
            return &[];
        }
        let codes = self.tabs().iter().map(|t| t.codes);
        codes.into_iter().find(|c| !c.is_empty()).unwrap_or(&[])
    }

    /// Where the column of codes starts across and down, on a card `size`
    /// large: as a panel, at the card's right under the tabs; filling the
    /// monitor, beside the clock's panel and level with its top, which stay
    /// in sight as the settings scroll. None filling the monitor without
    /// room there, where the column would lie over the strip.
    fn codes_at(&self, size: (f32, f32)) -> Option<(f32, f32)> {
        let right = size.0 - self.m.margin() - self.m.codes_w();
        if !self.full {
            return Some((right, self.m.top()));
        }
        let [a, b] = self.lay(size).preview?;
        let x = b.x + self.m.codes_gap();
        (x <= right).then_some((x, a.y))
    }

    /// Each code's box in the column of codes, on a card `size` large.
    pub(super) fn code_rects(&self, size: (f32, f32)) -> Vec<[Point; 2]> {
        let Some((x0, top)) = self.codes_at(size) else {
            return Vec::new();
        };
        (0..self.codes().len())
            .map(|i| {
                let y = top + self.m.codes_title() + i as f32 * self.m.code_row();
                rect(x0 + 6.0, y, x0 + self.m.codes_w(), y + self.m.code_row())
            })
            .collect()
    }

    /// The page on a card `size` large: its sections one under the other,
    /// each under its tab's name, moved up by the scroll. Filling a wide
    /// monitor, a section's groups fill two columns, each group the shorter
    /// one so far: a section of motions has their animation at the top of
    /// the second, the strip runs across both, and a widget's settings keep
    /// to the first, beside its panel in the second.
    pub(super) fn lay(&self, size: (f32, f32)) -> Laid {
        let (mut headings, mut groups, mut rows) = (Vec::new(), Vec::new(), Vec::new());
        let mut stage = None;
        let mut preview = None;
        let mut strip = None;
        let columns = self.columns(size);
        let label = |row: &Row| {
            (self.labels.get(row.path).copied())
                .unwrap_or(row.label.chars().count() as f32 * self.m.label() * 0.62)
        };
        // What a slider's label takes before its track, with the box of
        // corners some have between the two.
        let before = |row: &Row| match row.control {
            Control::Slider(s) => {
                let corners = s.corners.map_or(0.0, |_| CORNERS_BOX.0 + CORNERS_GAP);
                label(row) + self.m.label_gap() + corners
            }
            _ => 0.0,
        };
        let widest = self.page_rows().map(before).fold(0.0, f32::max);
        // Where the tracks run in a column from `x0` to `x1`: as a panel,
        // after the page's widest slider's label, as long as that leaves
        // them room, so that they start together.
        let tracks = |(x0, x1): (f32, f32)| {
            let end = x1 - self.m.inset() - self.m.value();
            if self.full {
                (self.controls((x0, x1)), end)
            } else {
                let start = (x0 + self.m.lead() + widest).max(x0 + self.m.slider());
                (start.min(end - self.m.min_track()), end)
            }
        };
        // How wide a control at the row's end is.
        let control = |row: &Row| match row.control {
            Control::Choice(_) | Control::Presets(_) => {
                row.control.options().len() as f32 * SEGMENT
            }
            Control::Colors(_) => row.control.options().len() as f32 * SWATCH,
            Control::Paint(_) => SWATCH + 8.0 + super::paints::BUTTON_W,
            Control::Picker(_) | Control::Font | Control::Scheme => self.m.picker().0,
            Control::Toggle => crate::looks::TOGGLE.0,
            _ => 0.0,
        };
        // As a panel, a row whose label and control don't fit side by side
        // takes two lines.
        let two_lines = |row: &Row, (x0, x1): (f32, f32), track: (f32, f32)| {
            !self.full
                && match row.control {
                    Control::Slider(_) => x0 + self.m.lead() + before(row) > track.0 + 0.5,
                    Control::Text(_) | Control::Board(_) | Control::Rule => false,
                    _ => {
                        x0 + self.m.lead() + label(row) + self.m.label_gap()
                            > x1 - self.m.inset() - control(row)
                    }
                }
        };
        let words = self.words(size);
        // As a panel, a text field goes under its label, as wide as the row.
        let stacked = !self.full;
        let tabbed = self.tabbed();
        // From the top of the page, and moved by the scroll once the page's
        // height, and so how far it scrolls, is known.
        let (mut y, mut starts) = (0.0, Vec::new());
        for (i, tab) in self.tabs().iter().enumerate() {
            starts.push(y);
            if tabbed {
                headings.push((tab.name, y));
                y += self.m.heading();
                if !self.unfolded(i) {
                    continue;
                }
            }
            let shown = (tab.groups.iter())
                .map(|g| (g.title, g.rows))
                .chain(self.widget_group(i));
            let mut bottoms = vec![y; columns.len()];
            // The motions' animation at the top of the last column, no wider
            // than its pictures read well side by side.
            if self.full && animated(tab) {
                let last = columns.len() - 1;
                let (sx0, sx1) = columns[last];
                let w = (sx1 - sx0).min(STAGE);
                let h = self.stage_height(w);
                stage = Some(rect(sx0, y, sx0 + w, y + h));
                bottoms[last] = y + h + self.m.gap();
            }
            // A widget's settings keep to the first column, and its panel
            // to the second, level with them.
            let panel_beside = self.preview_size.is_some() && self.strip_of(i) && columns.len() > 1;
            for (title, group_rows) in shown {
                // The strip runs across both columns, under all before it.
                if group_rows
                    .iter()
                    .any(|r| matches!(r.control, Control::Strip))
                {
                    let top = bottoms.iter().copied().fold(y, f32::max);
                    let (x0, x1) = (columns[0].0, columns[columns.len() - 1].1);
                    let first = rows.len();
                    let mut row_top = top + self.m.title();
                    for row in group_rows {
                        let lines = if self.full {
                            self.lines_of(row, words)
                        } else {
                            0
                        };
                        let height = row_height(self.m, row, lines, stacked);
                        let middle = row_top + self.m.row() / 2.0;
                        rows.push(Placed {
                            row,
                            group: rect(x0, top, x1, top),
                            middle,
                            height,
                            lines,
                            track: tracks((x0, x1)),
                            field: x0,
                            field_y: middle,
                            label_y: middle,
                            top_y: row_top,
                            m: self.m,
                        });
                        row_top += height;
                    }
                    let g = rect(x0, top, x1, row_top + 6.0);
                    for p in &mut rows[first..] {
                        p.group = g;
                    }
                    strip = Some(groups.len());
                    groups.push((title, g));
                    bottoms.iter_mut().for_each(|b| *b = g[1].y + self.m.gap());
                    continue;
                }
                if let Some((pw, ph)) = self.preview_size.filter(|_| panel_beside)
                    && preview.is_none()
                {
                    let (px0, _) = columns[1];
                    let top = bottoms[1];
                    preview = Some(rect(px0, top, px0 + pw, top + ph));
                    bottoms[1] = top + ph + self.m.gap();
                }
                let k = if panel_beside {
                    0
                } else {
                    (0..columns.len())
                        .min_by(|&a, &b| bottoms[a].total_cmp(&bottoms[b]))
                        .unwrap_or(0)
                };
                let (x0, x1) = columns[k];
                let track = tracks((x0, x1));
                let top = bottoms[k];
                let first = rows.len();
                let mut row_top = top + self.m.title();
                for row in group_rows {
                    let lines = if self.full {
                        self.lines_of(row, words)
                    } else {
                        0
                    };
                    let mut height = row_height(self.m, row, lines, stacked);
                    let mut middle = row_top + self.m.row() / 2.0;
                    let mut label_y = middle;
                    let mut row_track = track;
                    let (mut field, mut field_y) = (track.0, middle);
                    if stacked && matches!(row.control, Control::Text(_)) {
                        middle = row_top + self.m.label_line() / 2.0 + 2.0;
                        label_y = middle;
                        field = x0 + self.m.lead();
                        field_y = row_top + self.m.label_line() + 4.0 + self.m.field_h() / 2.0;
                    } else if two_lines(row, (x0, x1), track) {
                        label_y = row_top + self.m.label_line() / 2.0 + 4.0;
                        middle = row_top + self.m.label_line() + 4.0 + self.m.row() / 2.0;
                        height = self.m.label_line() + 4.0 + self.m.row();
                        let corners = match row.control {
                            Control::Slider(s) if s.corners.is_some() => {
                                CORNERS_BOX.0 + CORNERS_GAP
                            }
                            _ => 0.0,
                        };
                        row_track = (x0 + self.m.lead() + corners, track.1);
                    }
                    rows.push(Placed {
                        row,
                        group: rect(x0, top, x1, top),
                        middle,
                        height,
                        lines,
                        track: row_track,
                        field,
                        field_y,
                        label_y,
                        top_y: row_top,
                        m: self.m,
                    });
                    row_top += height;
                }
                let g = rect(x0, top, x1, row_top + 6.0);
                for p in &mut rows[first..] {
                    p.group = g;
                }
                groups.push((title, g));
                bottoms[k] = g[1].y + self.m.gap();
            }
            y = bottoms.into_iter().fold(y, f32::max);
        }
        let [v0, v1] = self.view(size);
        let run = Run {
            starts,
            height: (y - self.m.gap()).max(0.0),
            view: (v1.y - v0.y).max(0.0),
        };
        let s = self.scroll[self.page];
        let dy = v0.y - s.at.clamp(0.0, s.most(&run));
        let moved = |[a, b]: [Point; 2]| rect(a.x, a.y + dy, b.x, b.y + dy);
        let mut groups: Vec<_> = (groups.into_iter()).map(|(t, g)| (t, moved(g))).collect();
        let mut rows: Vec<_> = rows.into_iter().map(|p| p.moved(dy)).collect();
        let mut preview = preview.map(moved);
        // Filling the monitor, the strip stays at the top of the room once
        // it gets there, and the panel beside a widget's settings under it,
        // so that both stay in sight while the settings scroll beneath.
        let mut pin = None;
        if let Some(i) = strip.filter(|_| self.full) {
            let g = groups[i].1;
            let by = v0.y - g[0].y;
            if by > 0.0 {
                let stuck = rect(g[0].x, g[0].y + by, g[1].x, g[1].y + by);
                rows = (rows.into_iter())
                    .map(|p| if p.group == g { p.moved(by) } else { p })
                    .collect();
                groups[i].1 = stuck;
                pin = Some(stuck[1].y);
                if let Some([a, b]) = preview {
                    let top = a.y.max(stuck[1].y + self.m.gap());
                    preview = Some(rect(a.x, top, b.x, top + (b.y - a.y)));
                }
            }
        }
        Laid {
            headings: (headings.into_iter()).map(|(n, y)| (n, y + dy)).collect(),
            groups,
            rows,
            stage: stage.map(moved),
            preview,
            strip,
            pin,
            run,
        }
    }

    /// The page's scrollbar's room, in the card's margin beside the rows,
    /// wider than it is drawn, for a hand to find.
    pub(super) fn rows_bar(&self, size: (f32, f32)) -> [Point; 2] {
        let [v0, v1] = self.view(size);
        rect(v1.x + 1.0, v0.y, v1.x + 12.0, v1.y)
    }

    /// The page's scrollbar's thumb, down the card, while the page scrolls.
    pub(super) fn rows_thumb(&self, size: (f32, f32)) -> Option<(f32, f32)> {
        let run = self.lay(size).run;
        let s = self.scroll[self.page];
        let most = s.most(&run);
        let [v0, v1] = self.view(size);
        let length = run.height + s.slack;
        super::scroll::thumb((v0.y, v1.y), run.view, length, s.at.clamp(0.0, most), most)
    }

    /// Whether section `i` of the page shows its rows: a part of the bar's
    /// does until folded, as it holds a row and no more, and the rest only
    /// once unfolded.
    pub(super) fn unfolded(&self, i: usize) -> bool {
        let open = self.part_of(i).is_some() || self.strip_of(i) || self.bar_panel_opens(i);
        !self.tabbed() || self.open.contains(&(self.page, i)) != open
    }

    pub(super) fn rows(&self, size: (f32, f32)) -> Vec<Placed> {
        self.lay(size).rows
    }

    /// Row `path`, where the page has it, scrolled out of sight or not.
    pub(super) fn placed(&self, size: (f32, f32), path: &str) -> Option<Placed> {
        self.rows(size).into_iter().find(|p| p.row.path == path)
    }

    /// Each tab's start and end along the strip, from its start: as wide as
    /// its name, measured as the panel was drawn, or reckoned before.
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

    /// How far the strip of tabs slides, and where it is read, on a card
    /// `size` large, the page laid out as `run`.
    pub(super) fn strip(&self, size: (f32, f32), run: &Run) -> (f32, f32) {
        let (x0, x1) = self.column(size);
        let reading = run.reading(self.scroll[self.page].at);
        (slide(&self.spans(), reading, x1 - x0), reading)
    }

    /// Where the page's tabs are, in a strip over its rows, each as far as
    /// it is in the strip's room.
    pub(super) fn tab_rects(&self, size: (f32, f32)) -> Vec<(usize, [Point; 2])> {
        if !self.tabbed() {
            return Vec::new();
        }
        let (x0, x1) = self.column(size);
        let (slid, _) = self.strip(size, &self.lay(size).run);
        (self.spans().into_iter().enumerate())
            .map(|(i, (a, b))| {
                let (a, b) = ((x0 + a - slid).max(x0), (x0 + b - slid).min(x1));
                (i, rect(a, self.m.top(), b, self.m.top() + self.m.tabs()))
            })
            .filter(|(_, [a, b])| a.x < b.x)
            .collect()
    }

    /// An open picker's box, the looks' or the fonts': as a panel, over the
    /// whole page; filling the monitor, hanging from the button that opened
    /// it, below it, or above it where there is more room there. There the
    /// looks' picker spans both columns, as many looks to a line as fit, and
    /// only as high as their lines need; the others are as large as on a
    /// panel, so that what they hold keeps its size.
    pub(super) fn sheet(&self, size: (f32, f32)) -> [Point; 2] {
        let (x0, x1) = self.column(size);
        let [_, v1] = self.view(size);
        if !self.full {
            return rect(x0, self.m.top(), x1, v1.y);
        }
        let opener = |row: &Row| match (self.picking, row.control) {
            (Some(kind), Control::Picker(k)) => kind == k,
            (None, Control::Font) => self.font_list.is_some() && self.font_row() == row.path,
            (None, Control::Scheme) => self.schemes,
            (None, Control::Paint(_)) => self.painting == Some(row.path),
            _ => false,
        };
        let (w, h) = if self.picking.is_some() {
            let w = x1 - x0;
            (w, super::picker::picker_height(w))
        } else if self.painting.is_some() {
            let w = super::paints::sheet_width().min(x1 - x0);
            (w, super::paints::sheet_height())
        } else {
            (self.m.column().min(x1 - x0), self.m.sheet())
        };
        let button = (self.rows(size).into_iter()).find(|p| opener(p.row));
        let Some([b0, b1]) = button.map(|p| picker_rect(&p)) else {
            return rect(x0, self.m.top(), x0 + w, self.m.top() + h);
        };
        let left = (b1.x - w).max(x0);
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
    /// pointer was last on, or else the first of the page's.
    pub(super) fn focused(&self) -> Option<(&'static Row, Option<Instant>)> {
        let animated = |r: &&Row| demo::shows(r.path);
        if let Some((path, since)) = self.focus
            && let Some(row) = self.page_rows().filter(animated).find(|r| r.path == path)
        {
            return Some((row, Some(since)));
        }
        self.page_rows().find(animated).map(|row| (row, None))
    }

    /// Every row of the page, in every section, and of the widget whose
    /// settings show.
    pub(super) fn page_rows(&self) -> impl Iterator<Item = &'static Row> + use<> {
        let widget = self
            .selected
            .as_deref()
            .map_or(&[][..], |n| self.rows_of(n));
        (self.tabs().iter())
            .flat_map(|t| t.groups)
            .flat_map(|g| g.rows)
            .chain(widget)
    }

    /// Show what tab `tab`'s first setting does, from now, where that is a
    /// motion.
    pub(super) fn refocus(&mut self, tab: usize) {
        if let Some(row) = first_row(self.tabs(), tab).filter(|r| demo::shows(r.path)) {
            self.focus = Some((row.path, Instant::now()));
        }
    }

    /// What is at `local`, from the top-left corner of a card `size` large,
    /// with the panel's `changes`. Over an open picker only the picker, and
    /// the header's buttons, are, and of the rows only those in sight.
    pub(super) fn hit(
        &self,
        local: (f32, f32),
        size: (f32, f32),
        changes: &Changes,
    ) -> Option<Hit> {
        if contains(full_rect(self.m, size.0), local) {
            return Some(Hit::Full);
        }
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
            return Some(super::paints::paint_at(sheet, local).map_or(Hit::Sheet, Hit::Paint));
        }
        if self.schemes {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            let card = super::schemes::card_at(sheet, local);
            return Some(card.map_or(Hit::Sheet, Hit::Scheme));
        }
        if self.picking.is_some() {
            let sheet = self.sheet(size);
            if !contains(sheet, local) {
                return None;
            }
            let look = (0..Look::ALL.len()).find(|&i| contains(look_rect(sheet, i), local));
            return Some(look.map_or(Hit::Sheet, Hit::Look));
        }
        if let Some(i) = (0..PAGES.len()).find(|&i| contains(page_rect(self.m, i, size.1), local)) {
            return Some(Hit::Page(i));
        }
        if let Some((i, _)) = (self.tab_rects(size).into_iter()).find(|&(_, r)| contains(r, local))
        {
            return Some(Hit::Tab(i));
        }
        if let Some(i) = (self.code_rects(size).into_iter()).position(|r| contains(r, local)) {
            return Some(Hit::Code(i));
        }
        if self.rows_thumb(size).is_some() && contains(self.rows_bar(size), local) {
            return Some(Hit::Bar(Bar::Rows));
        }
        if !contains(self.view(size), local) {
            return None;
        }
        let laid = self.lay(size);
        let (x0, x1) = self.column(size);
        // What scrolled under the strip, where it stays at the top, is out
        // of reach as it is out of sight.
        let under = laid.pin.is_some_and(|pin| local.1 < pin);
        let strip = laid.strip.map(|i| laid.groups[i].1);
        if let Some(i) = (laid.headings.iter())
            .position(|&(_, y)| contains(heading_rect(self.m, x0, x1, y), local))
            .filter(|_| !under)
        {
            return Some(Hit::Heading(i));
        }
        for p in laid.rows {
            if under && Some(p.group) != strip {
                continue;
            }
            if let Some(chip) = self.chip_at(&p, local) {
                return Some(chip);
            }
            if p.row.set_here(changes) && contains(dot_rect(&p), local) {
                return Some(Hit::Unset(p.row.path));
            }
            if let Some((hit, _)) = targets(&p).into_iter().find(|&(_, r)| contains(r, local)) {
                return Some(hit);
            }
        }
        None
    }

    /// How wide the lines of what a row does are: short of the controls,
    /// and no wider than a line reads well.
    pub(super) fn words(&self, size: (f32, f32)) -> f32 {
        let (x0, x1) = self.columns(size)[0];
        let controls = self.controls((x0, x1));
        (controls - self.m.about_gap() - (x0 + self.m.inset())).clamp(160.0, self.m.about())
    }

    /// Filling the monitor, where a slider's track starts in rows from `x0`
    /// to `x1`: [`Metrics::track`] from the end, or on a narrow monitor less, which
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
}

/// The heading over a section whose line starts `y` down, across the column
/// from `x0` to `x1`.
pub(super) fn heading_rect(m: Metrics, x0: f32, x1: f32, y: f32) -> [Point; 2] {
    rect(x0, y + 2.0, x1, y + m.heading() - 2.0)
}

/// Whether section `tab` holds motions, whose animation it shows.
fn animated(tab: &Tab) -> bool {
    (tab.groups.iter()).any(|g| g.rows.iter().any(|r| demo::shows(r.path)))
}

fn first_row(tabs: &'static [Tab], tab: usize) -> Option<&'static Row> {
    let tab: &Tab = tabs.get(tab)?;
    tab.groups.iter().flat_map(|g| g.rows).next()
}
