//! The palette of every widget beside the bar's parts, and the picker a
//! part's + opens, which holds the same lines: first the spacers, then
//! each area that holds a widget's settings, in the sidebar's order, by its
//! symbol and name, and its widgets as chips, in the order of the area's
//! tabs, as many to a line as fit. The categories come from the window's
//! own areas, so that a new widget falls under the area of its settings
//! without a table of its own.

use super::*;
use crate::config::Spacer;
use crate::widgets::KINDS;

/// In a chip: the room before its tile and after its last word, between
/// its tile, its title and its badge, and in a spacer's, between its width
/// and how many the bar holds; and the badge of the part that holds a
/// widget on the bar.
const CHIP_START: f32 = 4.0;
const CHIP_END: f32 = 10.0;
pub(super) const CHIP_SEP: f32 = 7.0;
pub(super) const COUNT_GAP: f32 = 8.0;
pub(in crate::settings) const BADGE: (f32, f32) = (18.0, 16.0);
/// In a line of the palette: the room over and under its chips, and
/// between the column of the area's name and them.
const LINE_PAD: f32 = 5.0;
pub(super) const CATEGORY_GAP: f32 = 10.0;
/// In the palette and the picker: the room under their last line.
const FOOT: f32 = 8.0;

/// What a spacer's chip and the ruler's legend say of a kind the bar
/// holds none of.
pub(super) const UNUSED: &str = "unused";

/// What the palette says under its heading.
pub(super) const NOTE: &str =
    "By the area its settings are in. Dimmed widgets are on the bar already, with their part.";

/// The palette as laid out: its box; the middle of its heading's line;
/// where its note starts and how many lines it takes; the spacers' line;
/// and a line for each area.
pub(in crate::settings) struct Palette {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) head: f32,
    pub(in crate::settings) note: (f32, usize),
    pub(in crate::settings) spacers: SpacerLine,
    pub(in crate::settings) lines: Vec<Line>,
}

/// The spacers' line, over the areas' lines: where it starts, which a rule
/// marks; the middle of its first line of chips, where "Spacers" stands as
/// an area's name does; and a chip for each kind of spacer, in the order
/// of [`SPACERS`], each a source a new spacer of its kind is dragged from.
pub(in crate::settings) struct SpacerLine {
    pub(in crate::settings) top: f32,
    pub(in crate::settings) first: f32,
    pub(in crate::settings) chips: [[Point; 2]; 3],
}

/// An area's line: the area, by its place in the sidebar; where the line
/// starts, which a rule marks; the middle of its first line of chips, where
/// the area's name stands; and its widgets' chips, by name.
pub(in crate::settings) struct Line {
    pub(in crate::settings) area: usize,
    pub(in crate::settings) top: f32,
    pub(in crate::settings) first: f32,
    pub(in crate::settings) chips: Vec<(&'static str, [Point; 2])>,
}

/// The picker a part's + opens, as laid out: its box, the middle of its
/// heading's line, and the palette's lines.
pub(in crate::settings) struct Adding {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) head: f32,
    pub(in crate::settings) spacers: SpacerLine,
    pub(in crate::settings) lines: Vec<Line>,
}

/// Each area that holds a widget's settings, by its place in the sidebar,
/// with its widgets in the order of its tabs. The spacers have no part of
/// their own in an area, and stand in a line of their own instead.
pub(super) fn categories() -> Vec<(usize, Vec<&'static str>)> {
    let mut placed: Vec<_> = (KINDS.iter())
        .filter(|k| !is_spacer(k.name))
        .filter_map(|k| Some((areas::part_of(k.name)?, k.name)))
        .collect();
    placed.sort_by_key(|&(at, _)| at);
    let mut all: Vec<(usize, Vec<&'static str>)> = Vec::new();
    for ((area, _), name) in placed {
        match all.last_mut() {
            Some((a, names)) if *a == area => names.push(name),
            _ => all.push((area, vec![name])),
        }
    }
    all
}

impl Settings {
    /// How wide widget `name`'s title is in a chip, as measured in the font,
    /// or reckoned before.
    fn title_w(&self, name: &str) -> f32 {
        self.titles.get(name).copied().unwrap_or_else(|| {
            let chars = crate::widgets::title(name).chars().count() as f32;
            chars * self.m.tab_char() * self.m.small() / self.m.label()
        })
    }

    /// How wide widget `name`'s chip is: its tile, its title, and its part's
    /// badge while it is on the bar.
    pub(super) fn chip_w(&self, name: &str) -> f32 {
        let badge = if list_of(&self.lists, name).is_some() {
            CHIP_SEP + BADGE.0
        } else {
            0.0
        };
        CHIP_START + self.m.chip_tile() + CHIP_SEP + self.title_w(name) + badge + CHIP_END
    }

    /// How wide what a spacer's chip says of a kind the bar holds none of
    /// is, as measured in the font, or reckoned before.
    fn unused_w(&self) -> f32 {
        self.titles.get(UNUSED).copied().unwrap_or_else(|| {
            let chars = UNUSED.chars().count() as f32;
            chars * self.m.tab_char() * self.m.small() / self.m.label()
        })
    }

    /// How wide a spacer's chip is: its tile, room for the widest spacer's
    /// width drawn to scale, and for how many the bar holds, which "unused"
    /// is the widest of, so that the three chips are as wide whatever their
    /// widths and counts, and stay where they are as either changes.
    pub(super) fn source_w(&self) -> f32 {
        let most = self.m.to_scale(Spacer::MOST);
        let count = COUNT_GAP + self.unused_w();
        CHIP_START + self.m.chip_tile() + CHIP_SEP + most + count + CHIP_END
    }

    /// A line's chips, `widths` wide, from `top` down, after the column of
    /// the areas' names from `x0`, as many to a line as fit before `x1`;
    /// and where the line ends.
    fn chips_in(&self, (x0, x1): (f32, f32), top: f32, widths: &[f32]) -> (Vec<[Point; 2]>, f32) {
        let m = self.m;
        let start = x0 + m.category() + CATEGORY_GAP;
        let (mut x, mut row) = (start, top + LINE_PAD);
        let chips = (widths.iter())
            .map(|&w| {
                if x + w > x1 && x > start {
                    x = start;
                    row += m.chip() + m.chip_gap();
                }
                let r = rect(x, row, x + w, row + m.chip());
                x += w + m.chip_gap();
                r
            })
            .collect();
        (chips, row + m.chip() + LINE_PAD)
    }

    /// The palette's lines from `top` down, between the ends of `across`,
    /// the spacers' first, and where the last ends.
    fn lines_in(&self, across: (f32, f32), top: f32) -> (SpacerLine, Vec<Line>, f32) {
        let first = |top: f32| top + LINE_PAD + self.m.chip() / 2.0;
        let widths = [self.source_w(); 3];
        let (chips, mut y) = self.chips_in(across, top, &widths);
        let spacers = SpacerLine {
            top,
            first: first(top),
            chips: std::array::from_fn(|k| chips[k]),
        };
        let lines = (categories().into_iter())
            .map(|(area, names)| {
                let line_top = y;
                let widths: Vec<_> = names.iter().map(|name| self.chip_w(name)).collect();
                let (chips, bottom) = self.chips_in(across, line_top, &widths);
                y = bottom;
                Line {
                    area,
                    top: line_top,
                    first: first(line_top),
                    chips: names.into_iter().zip(chips).collect(),
                }
            })
            .collect();
        (spacers, lines, y)
    }

    /// How many lines the palette's note takes `w` wide, as measured in the
    /// font, or reckoned before, as a row's description is.
    fn note_lines(&self, w: f32) -> usize {
        self.lines
            .get(&(NOTE, w as u32))
            .copied()
            .unwrap_or_else(|| {
                let char_w = self.m.about_char() * self.m.small() / self.m.about_size();
                (NOTE.chars().count() as f32 * char_w / w).ceil() as usize
            })
    }

    /// The palette from `x0` to `x1`, from `top` down.
    pub(super) fn palette_in(&self, (x0, x1): (f32, f32), top: f32) -> Palette {
        let m = self.m;
        let (a, b) = (x0 + m.inset(), x1 - m.inset());
        let head = top + m.entry_pad() + m.palette_head() / 2.0;
        let note_top = top + m.entry_pad() + m.palette_head();
        let note = self.note_lines(b - a);
        let lines_top = note_top + note as f32 * m.about_line() + 6.0;
        let (spacers, lines, bottom) = self.lines_in((a, b), lines_top);
        Palette {
            r: rect(x0, top, x1, bottom + FOOT),
            head,
            note: (note_top, note),
            spacers,
            lines,
        }
    }

    /// The width the palette's note is set in, in a window `size` large,
    /// where the editor shows.
    fn note_width(&self, size: (f32, f32)) -> Option<f32> {
        let arranged = (self.shown().into_iter())
            .flat_map(|s| s.groups)
            .any(|s| s.rows.iter().any(|r| matches!(r.control, Control::Arrange)));
        if !arranged {
            return None;
        }
        let (x0, x1) = self.arrangement(self.column(size)).palette;
        Some(x1 - x0 - 2.0 * self.m.inset())
    }

    /// For the layout, in a window `size` large: every widget's title, as
    /// its chip writes it, what a spacer's chip says of a kind the bar
    /// holds none of, and the lines of the palette's note, in the font.
    pub(in crate::settings) fn measure_editor(
        &mut self,
        size: (f32, f32),
        pen: &mut crate::widgets::Pen,
    ) {
        for kind in &KINDS {
            (self.titles)
                .entry(kind.name)
                .or_insert_with(|| pen.width(kind.title, self.m.small()));
        }
        (self.titles)
            .entry(UNUSED)
            .or_insert_with(|| pen.width(UNUSED, self.m.small()));
        if let Some(w) = self.note_width(size) {
            self.lines
                .entry((NOTE, w as u32))
                .or_insert_with(|| super::super::draw::wrap(pen, NOTE, w, self.m.small()).len());
        }
    }

    // ── The picker ───────────────────────────────────────────────────────────

    /// The picker laid out in the box `[s0, s1]`, as high as it needs.
    pub(in crate::settings) fn laid_adding(&self, [s0, s1]: [Point; 2]) -> Adding {
        let m = self.m;
        let (a, b) = (s0.x + m.inset(), s1.x - m.inset());
        let head = s0.y + m.entry_pad() + m.palette_head() / 2.0;
        let lines_top = s0.y + m.entry_pad() + m.palette_head();
        let (spacers, lines, bottom) = self.lines_in((a, b), lines_top);
        Adding {
            r: rect(s0.x, s0.y, s1.x, bottom + FOOT),
            head,
            spacers,
            lines,
        }
    }

    /// The open picker's box, in a window `size` large: under its part's +,
    /// or over it where there is more room there, at the part's start, its
    /// middle or its end, as the part stands on the bar.
    pub(in crate::settings) fn adding_rect(&self, size: (f32, f32)) -> Option<[Point; 2]> {
        let k = self.adding?;
        let p = self.editor_row(size)?;
        let part = &self.editor(&p).parts[k];
        let (x0, x1) = self.column(size);
        let w = self.m.adding_w().min(x1 - x0);
        let h = self.laid_adding(rect(0.0, 0.0, w, 0.0)).r[1].y;
        let [r0, r1] = part.r;
        let left = match k {
            0 => r0.x,
            1 => (r0.x + r1.x - w) / 2.0,
            _ => r1.x - w,
        };
        Some(self.hang(size, part.add, left.clamp(x0, x1 - w), (w, h)))
    }

    /// What is at `local` in the open picker `sheet`.
    pub(in crate::settings) fn adding_hit(&self, sheet: [Point; 2], local: (f32, f32)) -> Hit {
        let laid = self.laid_adding(sheet);
        if let Some(kind) = (laid.spacers.chips.iter()).position(|&r| contains(r, local)) {
            return Hit::PickSpacer(kind);
        }
        (laid.lines.iter())
            .flat_map(|line| &line.chips)
            .find(|(_, r)| contains(*r, local))
            .map_or(Hit::Sheet, |&(name, _)| Hit::Pick(name))
    }

    /// A press on `hit` while part `k`'s picker is open: a widget goes to
    /// the end of the part, from wherever it was, or stays where it is in
    /// the part already, and a spacer's chip adds one of its kind there.
    /// Any press but one between the picker's chips closes it.
    pub(in crate::settings) fn press_adding(&mut self, k: usize, hit: Option<Hit>) -> Response {
        if hit == Some(Hit::Sheet) {
            return Response::Nothing;
        }
        self.adding = None;
        match hit {
            Some(Hit::Pick(name)) if list_of(&self.lists, name) != Some(k) => {
                let lists = put(&self.lists, name, Some(k));
                self.change_lists(lists)
            }
            Some(Hit::PickSpacer(kind)) => self.add_spacer(k, kind),
            _ => Response::Redraw,
        }
    }
}
