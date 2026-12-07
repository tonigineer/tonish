//! The palette of every widget beside the bar's parts, and the picker a
//! part's + opens, which holds the same lines: each area that holds a
//! widget's settings, in the sidebar's order, by its symbol and name, and
//! its widgets as chips, in the order of the area's tabs, as many to a line
//! as fit. The categories come from the window's own areas, so that a new
//! widget falls under the area of its settings without a table of its own.

use super::*;
use crate::widgets::KINDS;

/// In a chip: the room before its tile and after its last word, between
/// its tile, its title and its badge; and the badge of the part that holds
/// a widget on the bar.
const CHIP_START: f32 = 4.0;
const CHIP_END: f32 = 10.0;
const CHIP_SEP: f32 = 7.0;
pub(super) const BADGE: (f32, f32) = (18.0, 16.0);
/// In a line of the palette: the room over and under its chips, and
/// between the column of the area's name and them.
const LINE_PAD: f32 = 5.0;
const CATEGORY_GAP: f32 = 10.0;
/// In the palette and the picker: the room under their last line.
const FOOT: f32 = 8.0;

/// What the palette says under its heading.
pub(super) const NOTE: &str =
    "By the area its settings are in. Dimmed widgets are on the bar already, with their part.";

/// The palette as laid out: its box; the middle of its heading's line, and
/// the Spacer at its end; where its note starts and how many lines it
/// takes; and a line for each area.
pub(in crate::settings) struct Palette {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) head: f32,
    pub(in crate::settings) spacer: [Point; 2],
    pub(in crate::settings) note: (f32, usize),
    pub(in crate::settings) lines: Vec<Line>,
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
/// heading's line, the Spacer at its end, and the palette's lines.
pub(in crate::settings) struct Adding {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) head: f32,
    pub(in crate::settings) spacer: [Point; 2],
    pub(in crate::settings) lines: Vec<Line>,
}

/// Each area that holds a widget's settings, by its place in the sidebar,
/// with its widgets in the order of its tabs. The spacer has no settings of
/// its own, and stands in the palette's heading instead.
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

    /// The Spacer chip, which ends at `end` across, its middle at `middle`.
    fn spacer_chip(&self, end: f32, middle: f32) -> [Point; 2] {
        let w = CHIP_START + self.m.chip_tile() + CHIP_SEP + self.title_w(SPACER) + CHIP_END;
        let half = self.m.chip() / 2.0;
        rect(end - w, middle - half, end, middle + half)
    }

    /// The palette's lines from `top` down, between `x0` and `x1`, and where
    /// the last ends.
    fn lines_in(&self, (x0, x1): (f32, f32), top: f32) -> (Vec<Line>, f32) {
        let m = self.m;
        let start = x0 + m.category() + CATEGORY_GAP;
        let mut y = top;
        let lines = (categories().into_iter())
            .map(|(area, names)| {
                let line_top = y;
                let (mut x, mut row) = (start, y + LINE_PAD);
                let chips = (names.into_iter())
                    .map(|name| {
                        let w = self.chip_w(name);
                        if x + w > x1 && x > start {
                            x = start;
                            row += m.chip() + m.chip_gap();
                        }
                        let r = rect(x, row, x + w, row + m.chip());
                        x += w + m.chip_gap();
                        (name, r)
                    })
                    .collect();
                y = row + m.chip() + LINE_PAD;
                Line {
                    area,
                    top: line_top,
                    first: line_top + LINE_PAD + m.chip() / 2.0,
                    chips,
                }
            })
            .collect();
        (lines, y)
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
        let (lines, bottom) = self.lines_in((a, b), note_top + note as f32 * m.about_line() + 6.0);
        Palette {
            r: rect(x0, top, x1, bottom + FOOT),
            head,
            spacer: self.spacer_chip(b, head),
            note: (note_top, note),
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
    /// its chip writes it, and the lines of the palette's note, in the font.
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
        let (lines, bottom) = self.lines_in((a, b), s0.y + m.entry_pad() + m.palette_head());
        Adding {
            r: rect(s0.x, s0.y, s1.x, bottom + FOOT),
            head,
            spacer: self.spacer_chip(b, head),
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
    pub(super) fn adding_hit(&self, sheet: [Point; 2], local: (f32, f32)) -> Hit {
        let laid = self.laid_adding(sheet);
        if contains(laid.spacer, local) {
            return Hit::PickSpacer;
        }
        (laid.lines.iter())
            .flat_map(|line| &line.chips)
            .find(|(_, r)| contains(*r, local))
            .map_or(Hit::Sheet, |&(name, _)| Hit::Pick(name))
    }

    /// A press on `hit` while part `k`'s picker is open: a widget goes to
    /// the end of the part, from wherever it was, or stays where it is in
    /// the part already, and Spacer adds one there. Any press but one
    /// between the picker's chips closes it.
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
            Some(Hit::PickSpacer) => self.add_spacer(k),
            _ => Response::Redraw,
        }
    }
}
