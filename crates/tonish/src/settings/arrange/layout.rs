//! The editor laid out: where the ruler, the parts and the palette stand,
//! by the room the row has, and each part's heading and entries, a widget
//! a row and spacers side by side a row of lines. Both drawing and finding
//! what a press is on read it.

use super::palette::Palette;
use super::ruler::Ruler;
use super::*;

/// In a row of spacers: the room between two lines; the least a spacer's
/// stretch of the row is across, which a narrow spacer's line keeps beside
/// it, so that a press finds it between its neighbours; and the room
/// between a line's end and the cross.
const LINE_GAP: f32 = 2.0;
const LEAST_STRETCH: f32 = 8.0;
const CROSS_GAP: f32 = 4.0;

/// The editor of a row as laid out: its corner, which the marker is placed
/// from, the ruler over the parts, the bar's three parts, the palette, and
/// how high it is in all.
pub(in crate::settings) struct Editor {
    pub(in crate::settings) origin: Point,
    pub(in crate::settings) ruler: Ruler,
    pub(in crate::settings) parts: [Part; 3],
    pub(in crate::settings) palette: Palette,
    pub(in crate::settings) height: f32,
}

/// A part as laid out: its box, as high as what it holds, and the box a
/// drop lands in, down to the foot of the tallest part beside it, so that
/// dropping at the end of a short part needs no aim; in its heading, the
/// middle of its line, the small bar that lights the part, and the +; each
/// entry's box, which a press finds it by, a spacer's its stretch of its
/// row; each spacer's line, by its entry's place; and the slot an empty
/// part takes a widget in.
pub(in crate::settings) struct Part {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) zone: [Point; 2],
    pub(in crate::settings) head: f32,
    pub(in crate::settings) glyph: [Point; 2],
    pub(in crate::settings) add: [Point; 2],
    pub(in crate::settings) entries: Vec<[Point; 2]>,
    pub(in crate::settings) spacers: Vec<Option<Laid>>,
    pub(in crate::settings) empty: Option<[Point; 2]>,
}

/// A spacer on a part as laid out: its line's start and end across, at its
/// row's middle, as long as its width drawn to scale; the middle of its
/// number, across, in the column of a widget's tile; and the first and the
/// last entry of its row, by their places, the last of which has the
/// cross.
#[derive(Clone, Copy, Debug)]
pub(in crate::settings) struct Laid {
    pub(in crate::settings) line: (f32, f32),
    pub(in crate::settings) middle: f32,
    pub(in crate::settings) number: f32,
    pub(in crate::settings) row: (usize, usize),
}

/// Where the parts and the palette stand across a row: each part's start
/// and end, and whether they stand side by side, rather than each under
/// the one before; the palette's, and whether it stands beside the parts,
/// rather than under them.
pub(in crate::settings) struct Arrangement {
    pub(in crate::settings) parts: [(f32, f32); 3],
    pub(in crate::settings) beside: bool,
    pub(in crate::settings) palette: (f32, f32),
    pub(in crate::settings) palette_beside: bool,
}

impl Settings {
    /// Where the parts and the palette stand in a row that runs `across`:
    /// the three parts side by side where each is at least
    /// [`Metrics::part_w`] wide, which keeps a widget's title readable, and
    /// the palette beside them where a third of the room is at least
    /// [`Metrics::palette_w`], or under them; in a room too narrow for three
    /// parts, each part under the one before, and the palette under them.
    pub(in crate::settings) fn arrangement(&self, (x0, x1): (f32, f32)) -> Arrangement {
        let (x0, x1) = (x0 + self.m.inset(), x1 - self.m.inset());
        let (room, gap) = (x1 - x0, self.m.gap());
        let fits = |w: f32| (w - 2.0 * gap) / 3.0 >= self.m.part_w();
        let share = room / 3.0;
        let palette_beside = share >= self.m.palette_w() && fits(room - share - gap);
        let parts_room = if palette_beside {
            room - share - gap
        } else {
            room
        };
        let beside = fits(parts_room);
        let w = if beside {
            (parts_room - 2.0 * gap) / 3.0
        } else {
            parts_room
        };
        let parts = std::array::from_fn(|k| {
            let x = if beside {
                x0 + k as f32 * (w + gap)
            } else {
                x0
            };
            (x, x + w)
        });
        let palette = if palette_beside {
            (x1 - share, x1)
        } else {
            (x0, x1)
        };
        Arrangement {
            parts,
            beside,
            palette,
            palette_beside,
        }
    }

    /// The editor in row `p`, under the lines of what the row says.
    pub(in crate::settings) fn editor(&self, p: &Placed) -> Editor {
        let said = p.lines as f32 * self.m.about_line() + if p.lines > 0 { 6.0 } else { 0.0 };
        self.editor_in((p.group[0].x, p.group[1].x), p.top() + said)
    }

    /// How high the editor is in a row that runs `across`.
    pub(in crate::settings) fn editor_height(&self, across: (f32, f32)) -> f32 {
        self.editor_in(across, 0.0).height
    }

    /// The editor in a row that runs `across`, from `top` down: the ruler
    /// across the parts' room, from the first part's start to the last
    /// part's end where they stand side by side, the parts under it, and a
    /// palette beside them level with the ruler.
    fn editor_in(&self, across: (f32, f32), top: f32) -> Editor {
        let a = self.arrangement(across);
        let gap = self.m.gap();
        let room = if a.beside {
            (a.parts[0].0, a.parts[2].1)
        } else {
            a.parts[0]
        };
        let ruler = self.ruler_in(room, top);
        let parts_top = ruler.r[1].y;
        let mut y = parts_top;
        let mut parts: [Part; 3] = std::array::from_fn(|k| {
            let part = self.part_in(k, a.parts[k], if a.beside { parts_top } else { y });
            y = part.r[1].y + gap;
            part
        });
        let foot = (parts.iter()).fold(parts_top, |foot, p| foot.max(p.r[1].y));
        if a.beside {
            for part in &mut parts {
                part.zone[1].y = foot;
            }
        }
        let palette_top = if a.palette_beside { top } else { foot + gap };
        let palette = self.palette_in(a.palette, palette_top);
        Editor {
            origin: Point::new(across.0, top),
            height: palette.r[1].y.max(foot) - top,
            ruler,
            parts,
            palette,
        }
    }

    /// Across an entry that starts at `a`: the middle of a widget's tile,
    /// where a spacer's number stands, and where a widget's title starts,
    /// where a spacer's line does.
    pub(in crate::settings) fn columns(&self, a: f32) -> (f32, f32) {
        let tile = a + 3.0 + self.m.handle() + 9.0;
        (tile + self.m.tile() / 2.0, tile + self.m.tile() + 9.0)
    }

    /// Part `k` from `x0` to `x1`, from `top` down: its heading, then its
    /// entries one under the other, a widget a row, and spacers side by
    /// side in the list a row of their lines, as many as the row holds
    /// before the cross, each as long as its width as the window shows it.
    fn part_in(&self, k: usize, (x0, x1): (f32, f32), top: f32) -> Part {
        let m = self.m;
        let pad = m.entry_pad();
        let (a, b) = (x0 + pad, x1 - pad);
        let head = top + m.part_head() / 2.0;
        let widths = self.spacer_widths();
        let (number, start) = self.columns(a);
        let end = Self::cross(rect(a, top, b, top))[0].x - CROSS_GAP;
        let mut y = top + m.part_head();
        let n = self.lists[k].len();
        let mut entries = vec![rect(a, y, b, y); n];
        let mut spacers: Vec<Option<Laid>> = vec![None; n];
        // The places of the spacers in the row being laid out, and where its
        // last line's stretch ends.
        let mut row: Vec<usize> = Vec::new();
        let mut x = start;
        for (i, name) in self.lists[k].iter().enumerate() {
            let Some(kind) = spacer_kind(name) else {
                y = self.end_row(&mut row, (a, b), number, y, (&mut entries, &mut spacers));
                entries[i] = rect(a, y, b, y + m.entry());
                y += m.entry() + m.entry_gap();
                continue;
            };
            // Short of the cross, which the widest spacer's line would reach
            // in a part at its narrowest at the smallest font.
            let length = m.to_scale(widths[kind]).min((end - start).max(1.0));
            let mut from = if row.is_empty() { start } else { x + LINE_GAP };
            if !row.is_empty() && from + length > end {
                y = self.end_row(&mut row, (a, b), number, y, (&mut entries, &mut spacers));
                from = start;
            }
            spacers[i] = Some(Laid {
                line: (from, from + length),
                middle: y + m.spacer() / 2.0,
                number,
                row: (i, i),
            });
            row.push(i);
            x = from + length.max(LEAST_STRETCH);
        }
        y = self.end_row(&mut row, (a, b), number, y, (&mut entries, &mut spacers));
        let empty = entries.is_empty().then(|| {
            let r = rect(x0 + pad, y, x1 - pad, y + m.entry());
            y += m.entry() + m.entry_gap();
            r
        });
        let r = rect(x0, top, x1, y - m.entry_gap() + pad);
        let gx = x0 + m.inset();
        let glyph = rect(
            gx,
            head - m.glyph_h() / 2.0,
            gx + m.glyph_w(),
            head + m.glyph_h() / 2.0,
        );
        let end = x1 - pad - 2.0;
        let add = rect(
            end - m.add(),
            head - m.add() / 2.0,
            end,
            head + m.add() / 2.0,
        );
        Part {
            r,
            zone: r,
            head,
            glyph,
            add,
            entries,
            spacers,
            empty,
        }
    }

    /// The row of spacers at places `row` ended, from `y` down, between `a`
    /// and `b`: each spacer's box its stretch of the row, from the row's
    /// start or halfway from the line before, to halfway to the next line
    /// or the row's end, and the spacers' numbers side by side, centred on
    /// `number`. Returns where the next entry starts, and leaves `row`
    /// empty for the next.
    fn end_row(
        &self,
        row: &mut Vec<usize>,
        (a, b): (f32, f32),
        number: f32,
        y: f32,
        (entries, spacers): (&mut [[Point; 2]], &mut [Option<Laid>]),
    ) -> f32 {
        let (Some(&first), Some(&last)) = (row.first(), row.last()) else {
            return y;
        };
        let m = self.m;
        let lines: Vec<(f32, f32)> = (row.iter())
            .filter_map(|&i| spacers[i].map(|s| s.line))
            .collect();
        // A digit's width and a little, at the numbers' size.
        let apart = m.small() * 2.0 / 3.0;
        let numbers = number - (row.len() - 1) as f32 * apart / 2.0;
        for (j, &i) in row.iter().enumerate() {
            let from = j
                .checked_sub(1)
                .map_or(a, |p| (lines[p].1 + lines[j].0) / 2.0);
            let to = lines
                .get(j + 1)
                .map_or(b, |next| (lines[j].1 + next.0) / 2.0);
            entries[i] = rect(from, y, to, y + m.spacer());
            if let Some(laid) = &mut spacers[i] {
                laid.number = numbers + j as f32 * apart;
                laid.row = (first, last);
            }
        }
        row.clear();
        y + m.spacer() + m.entry_gap()
    }

    /// The cross at the end of a spacer's entry `[a, b]`, which removes it.
    pub(in crate::settings) fn cross([a, b]: [Point; 2]) -> [Point; 2] {
        let (end, middle) = (b.x - 8.0, (a.y + b.y) / 2.0);
        rect(end - 20.0, middle - 10.0, end, middle + 10.0)
    }

    /// What of the editor in row `p` is at `local`.
    pub(in crate::settings) fn editor_at(&self, p: &Placed, local: (f32, f32)) -> Option<Hit> {
        if !matches!(p.row.control, Control::Arrange) {
            return None;
        }
        let editor = self.editor(p);
        if let Some(kind) = editor.ruler.at(local) {
            return Some(Hit::Ruler(kind));
        }
        for (k, part) in editor.parts.iter().enumerate() {
            if contains(part.add, local) {
                return Some(Hit::Add(k));
            }
            let Some(i) = part.entries.iter().position(|r| contains(*r, local)) else {
                continue;
            };
            // A row's cross is its last spacer's, whose stretch holds the
            // row's end, so that it removes the spacer lit under it.
            let last = part.spacers[i].is_some_and(|s| s.row.1 == i);
            if last && contains(Self::cross(part.entries[i]), local) {
                return Some(Hit::RemoveSpacer(k, i));
            }
            return Some(Hit::Entry(k, i));
        }
        let palette = &editor.palette;
        if let Some(kind) = (palette.spacers.chips.iter()).position(|&r| contains(r, local)) {
            return Some(Hit::PaletteSpacer(kind));
        }
        (palette.lines.iter())
            .flat_map(|line| &line.chips)
            .find(|(_, r)| contains(*r, local))
            .map(|&(name, _)| Hit::Palette(name))
    }
}
