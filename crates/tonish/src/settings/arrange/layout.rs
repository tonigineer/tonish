//! The editor laid out: where the parts and the palette stand, by the
//! room the row has, and each part's heading and entries. Both drawing and
//! finding what a press is on read it.

use super::palette::Palette;
use super::*;

/// The editor of a row as laid out: its corner, which the marker is placed
/// from, the bar's three parts, the palette, and how high it is in all.
pub(in crate::settings) struct Editor {
    pub(in crate::settings) origin: Point,
    pub(in crate::settings) parts: [Part; 3],
    pub(in crate::settings) palette: Palette,
    pub(in crate::settings) height: f32,
}

/// A part as laid out: its box, as high as what it holds, and the box a
/// drop lands in, down to the foot of the tallest part beside it, so that
/// dropping at the end of a short part needs no aim; in its heading, the
/// middle of its line, the small bar that lights the part, and the +; and
/// each entry's box, or the slot an empty part takes a widget in.
pub(in crate::settings) struct Part {
    pub(in crate::settings) r: [Point; 2],
    pub(in crate::settings) zone: [Point; 2],
    pub(in crate::settings) head: f32,
    pub(in crate::settings) glyph: [Point; 2],
    pub(in crate::settings) add: [Point; 2],
    pub(in crate::settings) entries: Vec<[Point; 2]>,
    pub(in crate::settings) empty: Option<[Point; 2]>,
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

    /// The editor in a row that runs `across`, from `top` down.
    fn editor_in(&self, across: (f32, f32), top: f32) -> Editor {
        let a = self.arrangement(across);
        let gap = self.m.gap();
        let mut y = top;
        let mut parts: [Part; 3] = std::array::from_fn(|k| {
            let part = self.part_in(k, a.parts[k], if a.beside { top } else { y });
            y = part.r[1].y + gap;
            part
        });
        let foot = (parts.iter()).fold(top, |foot, p| foot.max(p.r[1].y));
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
            parts,
            palette,
        }
    }

    /// Part `k` from `x0` to `x1`, from `top` down: its heading, then its
    /// entries one under the other, a widget's taller than a spacer's.
    fn part_in(&self, k: usize, (x0, x1): (f32, f32), top: f32) -> Part {
        let m = self.m;
        let pad = m.entry_pad();
        let head = top + m.part_head() / 2.0;
        let mut y = top + m.part_head();
        let entries: Vec<_> = (self.lists[k].iter())
            .map(|name| {
                let h = if is_spacer(name) {
                    m.spacer()
                } else {
                    m.entry()
                };
                let r = rect(x0 + pad, y, x1 - pad, y + h);
                y += h + m.entry_gap();
                r
            })
            .collect();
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
            empty,
        }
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
        for (k, part) in editor.parts.iter().enumerate() {
            if contains(part.add, local) {
                return Some(Hit::Add(k));
            }
            let Some(i) = part.entries.iter().position(|r| contains(*r, local)) else {
                continue;
            };
            if is_spacer(&self.lists[k][i]) && contains(Self::cross(part.entries[i]), local) {
                return Some(Hit::RemoveSpacer(k, i));
            }
            return Some(Hit::Entry(k, i));
        }
        let palette = &editor.palette;
        if contains(palette.spacer, local) {
            return Some(Hit::PaletteSpacer);
        }
        (palette.lines.iter())
            .flat_map(|line| &line.chips)
            .find(|(_, r)| contains(*r, local))
            .map(|&(name, _)| Hit::Palette(name))
    }
}
