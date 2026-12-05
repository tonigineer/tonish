//! The widgets' panels, laid out as the traffic's is, so that the four
//! read alike (`Sheet::band`): the title, with the CPU's or the GPU's name
//! or the drives counted under it, beside the two figures, each large in
//! its colour over a line that says more; one graph of the last while, the
//! first figure above its middle line and the second below on one scale,
//! or for the disks their reads and writes on the traffic's; and under a
//! rule, for the system its cores and its facts, two to a line, for the GPU
//! its facts, its power limit, and the programs with the most of its
//! memory, and for the disks a line for each drive and for each of its
//! filesystems, or in their place, once a drive is pressed, what it holds,
//! and once the Activity figure is, the programs that read and wrote the
//! most.

use renderer::{Point, Rgba, RoundedRect, Scene};

use super::chart;
use super::count;
use super::disks::Space;
use super::pages::{self, Page};
use super::programs;
use super::sample::{DisksReading, Drive, Filesystem};
use super::{Kind, Reading, Stats, heat, no_disks, share};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::units::{binary, binary_of, human, percent, short};
use crate::widgets::graph::{self, Graph, Series, Span, Under};
use crate::widgets::rates::{full, highest, level, value_at};
use crate::widgets::sheet::{
    self, INSET, PAIR_BIG, PAIR_FOOT, PAIR_NAME, PAIR_ROW, PAIR_ROWS, PAIR_RULE, PAIR_UNDER,
    PAIR_WIDTH, ROW, Sheet, draw_meter,
};
use crate::widgets::{Align, Pen};

/// The graph's scale, the same above its middle line and below.
const SHARES: [(f32, &str); 3] = [(0.0, "0"), (0.5, "50%"), (1.0, "100%")];
/// At the shipped size, the GPU's power limit, a line under its facts: how
/// far down from the middle of its name its track's top and bottom are, the
/// room for its value after the track, and how far down the next line is.
const POWER_TRACK: (f32, f32) = (12.0, 18.0);
const POWER_VALUE: f32 = 52.0;
const POWER: f32 = 42.0;
/// The programs: how far down from their caption the first row is, and how
/// many are listed, two to a line.
const PROGRAMS_FIRST: f32 = 18.0;
const PROGRAMS: usize = 4;
/// The cores' bars on their row, at the shipped size: how far above and
/// below its middle they reach, the room between two, and the thinnest a bar
/// is before they take two lines.
const BARS: f32 = 5.5;
const CORE_GAP: f32 = 1.0;
const CORE_LEAST: f32 = 2.0;
/// The temperature a meter is full at, in °C.
const HOT: f32 = 100.0;
/// The least a column of the disks' graph is full at, 1 MiB/s, in bytes a
/// second, so that a drive's few KB/s of writes at rest, such as a
/// journal's, don't fill it as a copy would.
const DISKS_MIN_FULL: f32 = 1_048_576.0;
/// At the shipped size, the disks' lines under the rule: how far down from
/// a drive's line its first filesystem's is, how far apart its filesystems'
/// lines are, and the room after its last before the next drive's.
const DRIVE_FIRST: f32 = 22.0;
const FILESYSTEM_ROW: f32 = 20.0;
const DRIVES_APART: f32 = 8.0;
/// At the shipped size, how far a drive's block, which a press on opens what
/// it holds, reaches over the middle of its line and under that of its last
/// filesystem's, and past the lines at either side.
const BLOCK_OVER: f32 = 12.0;
const BLOCK_UNDER: f32 = 11.0;
const BLOCK_OUT: f32 = 8.0;
/// At the shipped size, a filesystem's line: how far in its mount point
/// is, where its meter starts from the left and how far short of the right
/// it ends, which leaves the room for how much of how much, and how thick
/// it is.
const MOUNT_IN: f32 = 10.0;
const SPACE_FROM: f32 = 80.0;
const SPACE_SHORT: f32 = 124.0;
const SPACE_THICK: f32 = 6.0;

/// A fact: its name, its value, and what its colour says.
type Fact = (&'static str, String, Tone);

/// A line under the rule of the disks' panel.
enum Line<'r> {
    Drive(&'r Drive),
    Filesystem(&'r Filesystem),
}

/// The lines under the rule of the disks' panel as `r` has them, each with
/// its middle down the layout at the shipped size: each drive's, and under
/// it one for each of its filesystems. Both the panel's height and its
/// drawing come from here, so that the two agree.
fn lines(r: &DisksReading) -> Vec<(Line<'_>, f32)> {
    let mut out = Vec::new();
    let mut y = PAIR_ROWS;
    for d in &r.drives {
        out.push((Line::Drive(d), y));
        y += DRIVE_FIRST;
        for f in r.filesystems.iter().filter(|f| f.drive == d.name) {
            out.push((Line::Filesystem(f), y));
            y += FILESYSTEM_ROW;
        }
        y += DRIVES_APART;
    }
    out
}

/// Each drive with a filesystem mounted, and from where to where down the
/// layout at the shipped size its block of lines reaches, its own and its
/// filesystems': what a press on it is on, and what the pointer lights.
fn drive_blocks(r: &DisksReading) -> Vec<(&Drive, f32, f32)> {
    let mut out: Vec<(&Drive, f32, f32)> = Vec::new();
    for (line, y) in lines(r) {
        match line {
            Line::Drive(d) => out.push((d, y - BLOCK_OVER, y + BLOCK_UNDER)),
            Line::Filesystem(_) => {
                if let Some(block) = out.last_mut() {
                    block.2 = y + BLOCK_UNDER;
                }
            }
        }
    }
    out.retain(|(d, ..)| r.filesystems.iter().any(|f| f.drive == d.name));
    out
}

/// The drive whose block is at `x`, `y` across and down the panel at the
/// shipped size.
fn drive_at(r: &DisksReading, x: f32, y: f32) -> Option<&Drive> {
    if !(INSET - BLOCK_OUT..PAIR_WIDTH - INSET + BLOCK_OUT).contains(&x) {
        return None;
    }
    (drive_blocks(r).into_iter())
        .find(|&(_, top, bottom)| (top..bottom).contains(&y))
        .map(|(d, ..)| d)
}

/// From where to where across and down the panel at the shipped size the
/// disks' Activity figure reaches, its name, its figure and the line under
/// it, with the room round it that a drive's block has: what a press on it
/// is on, which turns the page under the rule to the programs, and what the
/// pointer lights. It reaches as far right as a drive's block, so that the
/// two tiles end in line.
fn activity_block() -> [[f32; 2]; 2] {
    let [x0, _] = sheet::pair_figure_across(1);
    [
        [x0 - BLOCK_OUT, PAIR_WIDTH - INSET + BLOCK_OUT],
        [PAIR_NAME - BLOCK_OVER, PAIR_UNDER + BLOCK_UNDER],
    ]
}

/// Whether `x`, `y` across and down the panel at the shipped size is on the
/// disks' Activity figure.
fn on_activity(x: f32, y: f32) -> bool {
    let [[x0, x1], [y0, y1]] = activity_block();
    (x0..x1).contains(&x) && (y0..y1).contains(&y)
}

/// The space of the filesystems on `drive`, as `df` counts it, all of them
/// together; none where it has none mounted.
pub(super) fn space_of(r: &DisksReading, drive: &str) -> Option<Space> {
    (r.filesystems.iter().filter(|f| f.drive == drive)).fold(None, |sum, f| {
        let Space { used, available } = sum.unwrap_or_default();
        Some(Space {
            used: used + f.space.used,
            available: available + f.space.available,
        })
    })
}

/// What a press on the disks' panel does, beside the graph's.
pub(super) enum DisksHit {
    /// Shows what the drive holds, by its kernel name.
    Drive(String),
    /// Shows the programs that read and wrote the most.
    Programs,
    Back,
    /// Goes into the folder by this name.
    Enter(String),
}

/// What a fact's colour says.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tone {
    /// How full something is that may fill: good below the settings' alert,
    /// so-so from it on, bad once full.
    Share(f32),
    /// A figure that is neither good nor bad, in the second colour.
    Figure,
    /// Nothing to say, as for a figure not read.
    Plain,
}

impl Stats {
    /// The middle of the GPU's power limit's name, under its facts' two lines.
    fn power_top(&self) -> f32 {
        PAIR_ROWS + 2.0 * PAIR_ROW
    }

    /// The middle of the caption over the GPU's programs.
    fn programs_top(&self) -> f32 {
        self.power_top() + POWER
    }

    pub(super) fn card_size(&self) -> (f32, f32) {
        let last = match self.kind {
            // The cores and the three facts, two to a line.
            Kind::System => PAIR_ROWS + PAIR_ROW,
            Kind::Gpu => {
                let lines = PROGRAMS.div_ceil(2) as f32;
                self.programs_top() + PROGRAMS_FIRST + PAIR_ROW * (lines - 1.0)
            }
            Kind::Disks => match (self.reading(0), Page::now()) {
                (Reading::Disks(r), Page::Drives) => {
                    lines(&r).last().map_or(PAIR_ROWS, |(_, y)| *y)
                }
                (Reading::Disks(_), Page::Programs) => programs::height() - PAIR_FOOT,
                (Reading::Disks(r), Page::Chart(shown)) => {
                    let space = space_of(&r, &shown.drive);
                    chart::layout(&shown, space).height - PAIR_FOOT
                }
                _ => PAIR_ROWS,
            },
        };
        (self.grown(PAIR_WIDTH), self.grown(last + PAIR_FOOT))
    }

    /// `at` on the panel whose top left corner is `p0`, at the shipped size.
    fn local(&self, at: Point, p0: Point) -> (f32, f32) {
        (
            (at.x - p0.x) / self.grown(1.0),
            (at.y - p0.y) / self.grown(1.0),
        )
    }

    /// What a press at `at` on the disks' panel whose top left corner is `p0`
    /// does, where it does something.
    pub(super) fn disks_hit(&self, at: Point, p0: Point) -> Option<DisksHit> {
        let reading = self.reading(0);
        let Reading::Disks(r) = &reading else {
            return None;
        };
        let (x, y) = self.local(at, p0);
        let page = Page::now();
        // Not on the programs' page, which it would only turn to again.
        let opens = !matches!(page, Page::Programs) && self.figures(&reading).is_some();
        if opens && on_activity(x, y) {
            return Some(DisksHit::Programs);
        }
        match page {
            Page::Drives => drive_at(r, x, y).map(|d| DisksHit::Drive(d.name.clone())),
            Page::Programs => pages::on_back(x, y).then_some(DisksHit::Back),
            Page::Chart(shown) => {
                let l = chart::layout(&shown, space_of(r, &shown.drive));
                match chart::hit(&l, x, y)? {
                    chart::Hit::Back => Some(DisksHit::Back),
                    hit => chart::enters(&l, hit).map(|name| DisksHit::Enter(name.to_owned())),
                }
            }
        }
    }

    /// The power limit's track on the panel whose top left corner is `p0`.
    pub(super) fn power_track(&self, p0: Point) -> [Point; 2] {
        let g = |v| self.grown(v);
        let (x0, x1) = (p0.x + g(INSET), p0.x + g(PAIR_WIDTH - INSET - POWER_VALUE));
        let top = self.power_top();
        [
            Point::new(x0, p0.y + g(top + POWER_TRACK.0)),
            Point::new(x1, p0.y + g(top + POWER_TRACK.1)),
        ]
    }

    /// The power limit at `x` on its track, from the least it may be to the
    /// most, in steps of 5 W.
    pub(super) fn power_at(&self, p0: Point, x: f32, l: &super::power::Limits) -> f32 {
        let [t0, t1] = self.power_track(p0);
        let share = ((x - t0.x) / (t1.x - t0.x)).clamp(0.0, 1.0);
        (((l.min + share * (l.cap() - l.min)) / 5.0).round() * 5.0).clamp(l.min, l.cap())
    }

    /// The buttons on the power limit's line while a new limit waits to be
    /// set: Cancel, then Set, at its right.
    pub(super) fn power_buttons(&self, p0: Point) -> [[Point; 2]; 2] {
        let g = |v| self.grown(v);
        let (h, gap) = (g(18.0), g(6.0));
        let top = p0.y + g(self.power_top()) - h / 2.0;
        let right = p0.x + g(PAIR_WIDTH - INSET);
        let set = [Point::new(right - g(44.0), top), Point::new(right, top + h)];
        let x = set[0].x - gap;
        let cancel = [Point::new(x - g(56.0), top), Point::new(x, top + h)];
        [cancel, set]
    }

    /// Its graph shows the `window` its zoom draws, which `r` has the
    /// readings of.
    pub(super) fn draw_card(
        &self,
        scene: &mut Scene,
        [p0, p1]: [Point; 2],
        fade: f32,
        pen: &mut Pen,
        (r, window): (&Reading, Span),
        pointer: Option<Point>,
    ) {
        if fade <= 0.0 {
            return;
        }
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(PAIR_WIDTH);
        let primary = s.pen.theme.primary;
        let (title, name) = match r {
            Reading::System(r) => ("System", r.model.clone()),
            Reading::Gpu(r) => (
                "GPU",
                (r.figures.as_ref()).map_or_else(String::new, |f| f.name.clone()),
            ),
            Reading::Disks(r) => {
                let n = r.drives.len();
                let total = r.drives.iter().map(|d| d.size).sum();
                let drives = if n == 1 { "drive" } else { "drives" };
                ("Disks", format!("{n} {drives} · {}", binary(total)))
            }
        };
        let symbol = self.symbols()[0];
        let face = Family::Sans.into();
        let big = s.g(PAIR_BIG);
        let Some(figures) = self.figures(r) else {
            let line = match r {
                Reading::Gpu(g) if g.tried => "Neither NVIDIA's NVML nor amdgpu has this GPU",
                Reading::Disks(d) if no_disks(d) => "No filesystem on a drive found",
                _ => "Reading…",
            };
            s.band((symbol, title, Some(line)), &[], face, big);
            return;
        };
        let colors = [0, 1].map(|i| self.figure_color(s.pen, i, figures[i].1));
        let shares = figures.each_ref().map(|f| percent(f.1));
        let pair = [0, 1].map(|i| {
            let (name, _, under) = &figures[i];
            (*name, shares[i].as_str(), under.as_str(), colors[i])
        });
        let disks = matches!(r, Reading::Disks(_));
        let on = |at: Point| {
            let (x, y) = self.local(at, p0);
            on_activity(x, y)
        };
        if disks && !programs::shown() && pointer.is_some_and(on) {
            let [[x0, x1], [y0, y1]] = activity_block();
            s.tile(p0.x + s.g(x0), p0.x + s.g(x1), y0, y1);
        }
        s.band((symbol, title, Some(&name)), &pair, face, big);
        if disks {
            s.figure_opens(1, figures[1].0);
        }

        // The first figure above the middle line and the second below, on
        // one scale, as the traffic's upload and download are, sliding along
        // as the traffic's do: the first reading is the one sliding out, and
        // the newest slides in over the time to the next.
        let (history, taken) = self.history(r);
        let n = history.len().saturating_sub(1);
        let every = self.sample.as_secs_f32();
        let at = match r {
            Reading::System(s) => s.at,
            Reading::Gpu(g) => g.at,
            Reading::Disks(d) => d.at,
        };
        let shift = at.map_or(1.0, |at| {
            (at.elapsed().as_secs_f32() / every).clamp(0.0, 1.0)
        });
        let frame = self.graph_frame(p0);
        // The disks' reads and writes, in the graph's colours rather than
        // their figures', on the traffic's scale, which the busiest of the
        // readings shown fills.
        let rated = matches!(r, Reading::Disks(_));
        let full = rated.then(|| full(&history[1.min(n + 1)..], DISKS_MIN_FULL));
        let levels: Vec<Option<(f32, f32)>> = (history.iter())
            .map(|h| {
                h.map(|(a, b)| match full {
                    Some(full) => (level(a, full, 0.0), level(b, full, 0.0)),
                    None => (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0)),
                })
            })
            .collect();
        let rates = full.map(|full| [0.5, 1.0].map(|l| short(value_at(l, full))));
        let rate_marks = (rates.as_ref())
            .map(|[half, top]| [(0.0, "0"), (0.5, half.as_str()), (1.0, top.as_str())]);
        let marks = rate_marks.as_ref().map_or(&SHARES[..], |m| &m[..]);
        let theme = s.pen.theme;
        let columns = if rated {
            [theme.primary, theme.secondary]
        } else {
            colors
        };
        let (view, end) = (window.view, window.end.of(taken));
        let (behind, ago) = window.behind(taken, shift);
        let ago = ago * every;
        let graph = Graph {
            frame,
            series: Series::Mirrored(&levels),
            marks,
            under: Under::Times {
                span: n as f32 * every,
                ago,
            },
            colors: columns,
            shift: view.live.then_some(shift),
            wash: true,
            taken: end,
            view: Some(view),
        };
        let across = graph.across(&mut s);
        self.zoom.borrow_mut().drawn(taken, across);
        let lit = graph.draw(&mut s, pointer);
        // The line under the graph tells what the lit column was, so that the
        // large figures above stay the ones now.
        let (said, (a, b)) = match &lit {
            Some(k) => {
                let ago = ((n + 1 - k.end) as f32 + behind + shift) * every;
                (graph::ago(ago), highest(&history[k.clone()]))
            }
            None => (
                graph::spanned(n as f32 * every, ago),
                highest(&history[1.min(n + 1)..]),
            ),
        };
        let write = |v: f32| if rated { human(v, "B/s") } else { percent(v) };
        let values = [(write(a), columns[0]), (write(b), columns[1])];
        // Who read and wrote the most over the lit column, as the programs'
        // page can't tell of a moment past.
        let top = match (r, &lit) {
            (Reading::Disks(d), Some(k)) => d.top_program(k.clone()),
            _ => None,
        };
        let named = top.map_or_else(Vec::new, |p| {
            vec![
                (p.name.to_string(), theme.on_surface.alpha(0.92)),
                (short(p.read), columns[0]),
                (short(p.written), columns[1]),
            ]
        });
        graph::readout(&mut s, frame, &said, &named, &values, face, lit.is_none());

        s.rule(PAIR_RULE);
        let mut k = 0;
        if let Reading::System(r) = r {
            let ([x0, x1], y) = s.pair_cell(k, PAIR_ROWS);
            let w = s.cell_name(x0, y, "Cores");
            let middle = p0.y + s.g(y);
            let room = [
                Point::new(x0 + w + s.g(12.0), middle - s.g(BARS)),
                Point::new(x1, middle + s.g(BARS)),
            ];
            let (gap, least, track) = (s.g(CORE_GAP), s.g(CORE_LEAST), s.ink(0.06));
            let shades: Vec<Rgba> = (r.cores.iter())
                .map(|&c| self.figure_color(s.pen, 0, c).faded(fade))
                .collect();
            cores(
                s.scene,
                room,
                &r.cores,
                shades.into_iter(),
                gap,
                least,
                track,
            );
            k += 1;
        }
        for (name, value, tone) in self.facts(r) {
            let (xs, y) = s.pair_cell(k, PAIR_ROWS);
            let tone = self.tone(s.pen.theme, tone);
            s.cell(xs, y, name, &value, tone);
            k += 1;
        }
        if let Reading::Gpu(g) = r {
            self.power(&mut s, primary);
            let processes = (g.figures.as_ref()).map_or(&[][..], |f| &f.details.processes[..]);
            self.programs(&mut s, processes);
        }
        if let Reading::Disks(d) = r {
            self.disks_pages(&mut s, d, columns, pointer, p1.y);
        }
    }

    /// Under the disks' rule, the drives' lines, the programs or what a
    /// drive holds, turning from one page to the next, down to `bottom` on
    /// the monitor, where the card ends as it grows or shrinks.
    fn disks_pages(
        &self,
        s: &mut Sheet,
        r: &DisksReading,
        columns: [Rgba; 2],
        pointer: Option<Point>,
        bottom: f32,
    ) {
        // Its drive pulled out, or its filesystems unmounted.
        if count::shown().is_some_and(|c| r.tried && space_of(r, &c.drive).is_none()) {
            count::stop();
        }
        let page = Page::now();
        let (from, e) = self.turned.now();
        let way = match &from {
            Some(from) if from.depth() > page.depth() => -1.0,
            _ => 1.0,
        };
        // Past the card's bottom, which the panel's own clip fades out.
        let window = [
            s.at(s.p0.x, PAIR_RULE + 1.0),
            Point::new(s.p0.x + s.g(PAIR_WIDTH), bottom + s.g(PAIR_FOOT)),
        ];
        let at = pointer.map(|at| self.local(at, s.p0));
        let old = from.map(|from| move |s: &mut Sheet| self.disks_page(s, r, &from, columns, None));
        let new = |s: &mut Sheet| self.disks_page(s, r, &page, columns, at);
        sheet::turn(s, window, (way, e), old, new);
    }

    /// `page` under the disks' rule, with the pointer `at` across and down
    /// the panel at the shipped size.
    fn disks_page(
        &self,
        s: &mut Sheet,
        r: &DisksReading,
        page: &Page,
        columns: [Rgba; 2],
        at: Option<(f32, f32)>,
    ) {
        match page {
            Page::Drives => {
                let lit = at.and_then(|(x, y)| drive_at(r, x, y));
                self.drives(s, r, columns, lit.map(|d| d.name.as_str()));
            }
            Page::Programs => {
                let lit = at.is_some_and(|(x, y)| pages::on_back(x, y));
                programs::draw(s, r.programs.as_deref(), columns, lit);
            }
            Page::Chart(shown) => {
                let space = space_of(r, &shown.drive);
                let l = chart::layout(shown, space);
                let lit = at.and_then(|(x, y)| chart::hit(&l, x, y));
                let drive = r.drives.iter().find(|d| d.name == shown.drive);
                let model = drive.map_or(&shown.drive, |d| d.model.as_ref().unwrap_or(&d.name));
                chart::draw(s, shown, &l, (model, space), lit);
            }
        }
    }

    /// The disks' lines under the rule: each drive's model at the left,
    /// and at the right its rates, read in the graph's upper colour and
    /// written in its lower, after its temperature in its heat's tone; and
    /// under it each of its filesystems, its mount point, a meter of its
    /// space in its share's tone, and how much of how much. A drive with a
    /// filesystem mounted has a chevron after its model, which says that a
    /// press opens what it holds, and the block of `lit`'s lines, under the
    /// pointer, is on a tile.
    fn drives(&self, s: &mut Sheet, r: &DisksReading, [up, down]: [Rgba; 2], lit: Option<&str>) {
        let (left, right) = (s.left(), s.right());
        let theme = s.pen.theme;
        let blocks = drive_blocks(r);
        if let Some(&(_, top, bottom)) = blocks.iter().find(|(d, ..)| Some(&*d.name) == lit) {
            let out = s.g(BLOCK_OUT);
            s.tile(left - out, right + out, top, bottom);
        }
        for (line, y) in lines(r) {
            match line {
                Line::Drive(d) => {
                    let small = s.g(9.5);
                    let mut x = right;
                    for (rate, color) in [(d.written, down), (d.read, up)] {
                        let (text, at, ink) = (short(rate), s.at(x, y), s.faded(color));
                        s.pen.write(s.scene, &text, at, Align::End, small, ink);
                        x -= s.pen.width(&text, small) + s.g(8.0);
                    }
                    x -= s.g(6.0);
                    let size = s.g(10.0);
                    let (text, tone) = match d.temperature {
                        Some(t) => (format!("{t:.0} °C"), Tone::Share(heat(t, d.limit))),
                        None => ("–".to_owned(), Tone::Plain),
                    };
                    let ink = self
                        .tone(theme, tone)
                        .map_or_else(|| s.ink(0.4), |c| s.faded(c));
                    let at = s.at(x, y);
                    s.pen.write(s.scene, &text, at, Align::End, size, ink);
                    x -= s.pen.width(&text, size) + s.g(4.0);
                    if d.temperature.is_some() {
                        let side = s.g(11.0);
                        let middle = s.pen.capitals(s.p0.y + s.g(y), size);
                        let at = Point::new(x - side / 2.0, middle);
                        s.pen.icon(s.scene, Symbol::Thermometer, at, side, ink);
                        x -= side;
                    }
                    let size = s.g(ROW);
                    let opens = blocks.iter().any(|(b, ..)| b.name == d.name);
                    let chevron = if opens { s.g(16.0) } else { 0.0 };
                    let model = d.model.as_deref().unwrap_or(&d.name);
                    let room = x - left - s.g(10.0) - chevron;
                    let model = s.pen.fit_in(Family::Sans, model, room, size);
                    let (at, ink) = (s.at(left, y), s.ink(0.92));
                    s.pen.write(s.scene, &model, at, Align::Start, size, ink);
                    if opens {
                        let middle = s.pen.capitals(s.p0.y + s.g(y), size);
                        let x = left + s.pen.width(&model, size) + s.g(9.0);
                        let ink = s.ink(0.45);
                        let at = Point::new(x, middle);
                        s.pen
                            .icon(s.scene, Symbol::ChevronRight, at, s.g(10.0), ink);
                    }
                }
                Line::Filesystem(f) => {
                    let size = s.g(10.5);
                    let room = s.g(SPACE_FROM - MOUNT_IN - 6.0);
                    let point = s.pen.fit_in(Family::Sans, &f.point, room, size);
                    let (at, ink) = (s.at(left + s.g(MOUNT_IN), y), s.ink(0.6));
                    s.pen.write(s.scene, &point, at, Align::Start, size, ink);
                    let share = f.space.share();
                    let middle = s.pen.capitals(s.p0.y + s.g(y), size);
                    let half = s.g(SPACE_THICK) / 2.0;
                    let meter = [
                        Point::new(left + s.g(SPACE_FROM), middle - half),
                        Point::new(right - s.g(SPACE_SHORT), middle + half),
                    ];
                    let color = self.tone(theme, Tone::Share(share)).unwrap_or(theme.good);
                    let (track, fill) = (s.ink(0.06), s.faded(color));
                    draw_meter(s.scene, meter, Some(share), track, fill);
                    let Space { used, available } = f.space;
                    let of = binary_of(used, used + available);
                    let (at, ink) = (s.at(right, y), s.ink(0.92));
                    s.pen.write(s.scene, &of, at, Align::End, size, ink);
                }
            }
        }
    }

    /// The GPU's power limit, across both columns under its facts: its name,
    /// with what it may be or what is happening at the right, or Cancel and
    /// Set while a new limit waits, over a track from the least it may be to
    /// the most, with a mark at its default and the limit at its end. A
    /// press or a drag on the track picks a new one, which Set sets, and
    /// Cancel forgets; greyed, with why, where it may not be set here.
    fn power(&self, s: &mut Sheet, color: Rgba) {
        use super::power::State;
        let (left, right) = (s.left(), s.right());
        let top = self.power_top();
        let state = super::power::state(self.device);
        let pending = self.pending.get();
        let track = self.power_track(s.p0);
        let (size, small) = (s.g(11.0), s.g(9.0));
        let value_at = Point::new(right, (track[0].y + track[1].y) / 2.0);
        let title_ink = if matches!(state, State::Ready { .. }) {
            0.6
        } else {
            0.35
        };
        let (at, ink) = (s.at(left, top), s.ink(title_ink));
        s.pen
            .write(s.scene, "Power limit", at, Align::Start, s.g(11.0), ink);
        let note_at = s.at(right, top);
        let Some((limits, setting, told)) = (match state {
            State::Ready {
                limits,
                setting,
                told,
            } => Some((limits, setting, told)),
            State::Reading => {
                let ink = s.ink(0.35);
                s.pen
                    .write(s.scene, "reading…", note_at, Align::End, small, ink);
                None
            }
            State::Off(why) => {
                let room = right - left - s.g(90.0);
                let why = s.pen.fit_in(Family::Sans, &why, room, small);
                let ink = s.ink(0.35);
                s.pen.write(s.scene, &why, note_at, Align::End, small, ink);
                None
            }
        }) else {
            // Greyed: the track alone, and the limit the readings give.
            draw_meter(s.scene, track, Some(0.0), s.ink(0.035), s.ink(0.0));
            let ink = s.ink(0.3);
            s.pen.write(s.scene, "–", value_at, Align::End, size, ink);
            return;
        };

        let cap = limits.cap();
        let share = |w: f32| ((w - limits.min) / (cap - limits.min)).clamp(0.0, 1.0);
        // Over the default, in the scheme's red.
        let over = |w: f32| w > limits.default + 0.5;
        let red = s.pen.theme.bad;
        let waiting = pending.filter(|p| (p - limits.limit).abs() >= 1.0 && setting.is_none());
        // The limit now, faint while a new one waits, which the handle
        // shows where it would be.
        let now = if waiting.is_some() {
            color.faded(0.4 * s.fade)
        } else {
            s.faded(color)
        };
        draw_meter(s.scene, track, Some(share(limits.limit)), s.ink(0.06), now);
        let [t0, t1] = track;
        let x_of = |w: f32| t0.x + (t1.x - t0.x) * share(w);
        let mid = (t0.y + t1.y) / 2.0;
        // The stretch past the default: faintly red, and red as far as the
        // limit reaches into it, its end round as the meter's.
        let (d, r) = (x_of(limits.default), (t1.y - t0.y) / 2.0);
        if d < t1.x - 1.0 {
            s.scene.push(renderer::RoundedRect {
                p0: Point::new(d, t0.y),
                p1: t1,
                radii: [0.0, r, r, 0.0],
                color: red.faded(0.22 * s.fade),
            });
        }
        if over(limits.limit) {
            let faint = if waiting.is_some() { 0.4 } else { 1.0 };
            s.scene.push(renderer::RoundedRect {
                p0: Point::new(d, t0.y),
                p1: Point::new(x_of(limits.limit).max(d + r), t1.y),
                radii: [0.0, r, r, 0.0],
                color: red.faded(faint * s.fade),
            });
        }
        let mark = s.ink(0.45);
        s.scene.push(renderer::RoundedRect {
            p0: Point::new(x_of(limits.default) - 0.75, mid - s.g(6.0)),
            p1: Point::new(x_of(limits.default) + 0.75, mid + s.g(6.0)),
            radii: [0.0; 4],
            color: mark,
        });
        if let Some(w) = waiting.or(setting) {
            let r = s.g(5.5);
            let at = Point::new(x_of(w), mid);
            s.scene.push(renderer::Circle {
                center: at,
                r: r + 1.5,
                color: s.pen.theme.surface.faded(s.fade),
            });
            let fill = if over(w) { red } else { color };
            s.scene.push(renderer::Circle {
                center: at,
                r,
                color: s.faded(fill),
            });
        }
        let (value, ink) = match waiting.or(setting) {
            Some(w) if over(w) => (format!("{w:.0} W"), s.faded(red)),
            Some(w) => (format!("{w:.0} W"), s.faded(color)),
            None if over(limits.limit) => (format!("{:.0} W", limits.limit), s.faded(red)),
            None => (format!("{:.0} W", limits.limit), s.ink(0.92)),
        };
        s.pen
            .write(s.scene, &value, value_at, Align::End, size, ink);

        if let Some(w) = setting {
            let (note, ink) = (format!("setting {w:.0} W…"), s.ink(0.5));
            s.pen.write(s.scene, &note, note_at, Align::End, small, ink);
        } else if waiting.is_some() {
            let [cancel, set] = self.power_buttons(s.p0);
            let pill = |s: &mut Sheet, [a, b]: [Point; 2], fill: Rgba| {
                s.scene.push(renderer::RoundedRect {
                    p0: a,
                    p1: b,
                    radii: [(b.y - a.y) / 2.0; 4],
                    color: fill,
                });
            };
            pill(s, cancel, s.ink(0.08));
            let warn = waiting.is_some_and(over);
            pill(s, set, s.faded(if warn { red } else { color }));
            let middle = |[a, b]: [Point; 2]| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            let ink = s.ink(0.8);
            s.pen
                .write(s.scene, "Cancel", middle(cancel), Align::Middle, small, ink);
            let on = s.pen.theme.surface.faded(s.fade);
            s.pen
                .write(s.scene, "Set", middle(set), Align::Middle, small, on);
        } else {
            let (note, ink) = match told {
                Some(Ok(w)) => (format!("set to {w:.0} W"), s.faded(color)),
                Some(Err(e)) => (e, s.faded(s.pen.theme.alert)),
                None => (
                    format!(
                        "{:.0} – {:.0} W · default {:.0} W",
                        limits.min, cap, limits.default
                    ),
                    s.ink(0.35),
                ),
            };
            let room = right - left - s.g(90.0);
            let note = s.pen.fit_in(Family::Sans, &note, room, small);
            s.pen.write(s.scene, &note, note_at, Align::End, small, ink);
        }
    }

    /// The programs with the most of the GPU's memory, under a caption, two
    /// to a line, each with how much of it it holds.
    fn programs(&self, s: &mut Sheet, processes: &[(String, u64)]) {
        let top = self.programs_top();
        let (left, right) = (s.left(), s.right());
        let (at, ink) = (s.at(left, top), s.ink(0.55));
        s.pen
            .write(s.scene, "Programs", at, Align::Start, s.g(10.0), ink);
        let (at, ink) = (s.at(right, top), s.ink(0.35));
        s.pen
            .write(s.scene, "memory", at, Align::End, s.g(9.0), ink);
        if processes.is_empty() {
            let ([x0, _], y) = s.pair_cell(0, top + PROGRAMS_FIRST);
            let (at, ink) = (s.at(x0, y), s.ink(0.4));
            s.pen
                .write(s.scene, "None listed", at, Align::Start, s.g(10.0), ink);
            return;
        }
        for (k, (name, used)) in processes.iter().take(PROGRAMS).enumerate() {
            let (xs, y) = s.pair_cell(k, top + PROGRAMS_FIRST);
            s.cell(xs, y, name, &binary(*used), None);
        }
    }

    /// The two figures, by name, with their shares and the lines under
    /// them, or none before there are any.
    fn figures(&self, r: &Reading) -> Option<[(&'static str, f32, String); 2]> {
        match r {
            Reading::System(s) => s.read.then(|| {
                let [a, b, c] = s.load;
                let m = &s.memory;
                [
                    ("CPU", s.cpu, format!("load {a:.2} · {b:.2} · {c:.2}")),
                    ("Memory", m.share(), binary_of(m.used(), m.total)),
                ]
            }),
            Reading::Gpu(g) => g.figures.as_ref().map(|f| {
                let clock = (f.details.clock).map_or_else(String::new, |c| format!("at {c} MHz"));
                [
                    ("Use", f.usage, clock),
                    ("Memory", share(f.used, f.total), binary_of(f.used, f.total)),
                ]
            }),
            Reading::Disks(d) => d.fullest().filter(|_| d.read).map(|f| {
                let Space { used, available } = f.space;
                let read = d.drives.iter().map(|d| d.read).sum();
                let written = d.drives.iter().map(|d| d.written).sum();
                [
                    (
                        "Space",
                        f.space.share(),
                        format!("{} on {}", binary_of(used, used + available), f.point),
                    ),
                    (
                        "Activity",
                        d.busiest(),
                        format!("{} read · {} write", short(read), short(written)),
                    ),
                ]
            }),
        }
    }

    /// The readings its graphs show, and how many were taken.
    fn history<'r>(&self, r: &'r Reading) -> (&'r [Option<(f32, f32)>], u64) {
        match r {
            Reading::System(s) => (&s.history, s.taken),
            Reading::Gpu(g) => (&g.history, g.taken),
            Reading::Disks(d) => (&d.history, d.taken),
        }
    }

    /// The colour of a fact's `tone` in `theme`, none for a plain one.
    fn tone(&self, theme: &crate::theme::Theme, tone: Tone) -> Option<Rgba> {
        match tone {
            Tone::Share(s) if s >= 1.0 => Some(theme.bad),
            Tone::Share(s) if s >= self.look.alert => Some(theme.alert),
            Tone::Share(_) => Some(theme.good),
            Tone::Figure => Some(theme.secondary),
            Tone::Plain => None,
        }
    }

    /// The facts under the rule: what a panel of this kind always shows,
    /// a dash for what is not known.
    fn facts(&self, r: &Reading) -> Vec<Fact> {
        let unknown = || "–".to_owned();
        let degrees = |c: Option<f32>| {
            let value = c.map_or_else(unknown, |c| format!("{c:.0} °C"));
            (value, c.map_or(Tone::Plain, |c| Tone::Share(c / HOT)))
        };
        match r {
            Reading::System(s) => {
                let m = &s.memory;
                let (swap, swap_share) = if m.swap_total == 0 {
                    ("none".to_owned(), Tone::Plain)
                } else {
                    let used = m.swap_used();
                    let full = Tone::Share(share(used, m.swap_total));
                    (binary_of(used, m.swap_total), full)
                };
                let (temperature, heat) = degrees(s.temperature);
                let (clock, fast) = match s.frequency {
                    Some(mhz) => (format!("{:.2} GHz", mhz / 1000.0), Tone::Figure),
                    None => (unknown(), Tone::Plain),
                };
                vec![
                    ("Swap", swap, swap_share),
                    ("Temperature", temperature, heat),
                    ("Clock", clock, fast),
                ]
            }
            Reading::Gpu(g) => {
                let d = (g.figures.as_ref())
                    .map(|f| f.details.clone())
                    .unwrap_or_default();
                let (temperature, heat) = degrees(d.temperature);
                let (power, drawn) = match (d.power, d.limit) {
                    (Some(p), Some(l)) => (format!("{p:.0} of {l:.0} W"), Tone::Share(p / l)),
                    (Some(p), None) => (format!("{p:.0} W"), Tone::Figure),
                    _ => (unknown(), Tone::Plain),
                };
                let (clocks, fast) = match (d.clock, d.memory_clock) {
                    (Some(c), Some(m)) => (format!("{c} · {m}"), Tone::Figure),
                    (Some(c), None) => (c.to_string(), Tone::Figure),
                    _ => (unknown(), Tone::Plain),
                };
                // A fan's speed is neither good nor bad: a quiet one may be
                // a card at rest or one that stops its fans below a heat.
                vec![
                    ("Temperature", temperature, heat),
                    ("Power", power, drawn),
                    ("Clocks, MHz", clocks, fast),
                    ("Fan", d.fan.map_or_else(unknown, percent), Tone::Plain),
                ]
            }
            // Its drives' lines take the place of facts.
            Reading::Disks(_) => Vec::new(),
        }
    }
}

/// A bar for each core in `room`, each over a `track` and in its colour
/// from `colors`, on one line, or two where one would make them thinner
/// than `least`.
fn cores(
    scene: &mut Scene,
    [r0, r1]: [Point; 2],
    shares: &[f32],
    colors: impl Iterator<Item = Rgba>,
    gap: f32,
    least: f32,
    track: Rgba,
) {
    let n = shares.len();
    if n == 0 {
        return;
    }
    let width = r1.x - r0.x;
    let fits = |per: usize| (width - gap * (per as f32 - 1.0)) / per as f32 >= least;
    let lines = if fits(n) { 1 } else { 2 };
    let per = n.div_ceil(lines);
    let w = (width - gap * (per as f32 - 1.0)) / per as f32;
    let line_h = (r1.y - r0.y - gap * (lines as f32 - 1.0)) / lines as f32;
    let r = (w / 2.0).min(3.0);
    for (k, (&s, color)) in shares.iter().zip(colors).enumerate() {
        let (line, col) = (k / per, k % per);
        let x = r0.x + col as f32 * (w + gap);
        let y0 = r0.y + line as f32 * (line_h + gap);
        let y1 = y0 + line_h;
        scene.push(RoundedRect {
            p0: Point::new(x, y0),
            p1: Point::new(x + w, y1),
            radii: [r; 4],
            color: track,
        });
        let s = s.clamp(0.0, 1.0);
        if s > 0.0 {
            // Never lower than its round ends, as a meter's fill.
            let top = (y1 - (y1 - y0) * s).min(y1 - 2.0 * r);
            scene.push(RoundedRect {
                p0: Point::new(x, top),
                p1: Point::new(x + w, y1),
                radii: [r; 4],
                color,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::icons::symbols::Symbols;
    use crate::testing::with_pen;
    use crate::widgets::Fit;
    use crate::widgets::stats::Meters;

    #[test]
    fn the_system_s_cores_and_three_facts_take_two_lines() {
        let c = Config::default();
        let fit = Fit::new(crate::panel::Orientation::Horizontal, 28.0);
        let (symbols, meters) = (Symbols::from_config(&c), Meters::from_config(&c.widgets));
        let system =
            with_pen(|pen| Stats::system(&c.system, &symbols, &meters, fit, 13.0, pen.fonts));
        let facts = system.facts(&system.made_up(10.0));
        let names: Vec<_> = facts.iter().map(|f| f.0).collect();
        assert_eq!(names, ["Swap", "Temperature", "Clock"]);
        let lines = (1 + facts.len()).div_ceil(2) as f32;
        let height = PAIR_ROWS + PAIR_ROW * (lines - 1.0) + PAIR_FOOT;
        assert_eq!(system.card_size().1, height);
    }

    fn disks() -> Stats {
        let c = Config::default();
        let fit = Fit::new(crate::panel::Orientation::Horizontal, 28.0);
        let (symbols, meters) = (Symbols::from_config(&c), Meters::from_config(&c.widgets));
        with_pen(|pen| Stats::disks(&c.disks, &symbols, &meters, fit, 13.0, pen.fonts))
    }

    /// Its card ends a foot under the last filesystem's line, and nothing
    /// is drawn past it, now that the programs have a page of their own.
    #[test]
    fn the_drives_page_ends_after_the_last_drive() {
        let r = DisksReading::made_up(100.0, 60, 1.0);
        let stats = disks();
        super::super::sample::pretend_disks(r.clone());
        let last = lines(&r).last().unwrap().1;
        let (w, h) = stats.card_size();
        assert_eq!(h, last + PAIR_FOOT);
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let reading = Reading::Disks(r);
        let window = stats.zoom.borrow_mut().window(std::time::Instant::now());
        let lowest = with_pen(|pen| {
            let mut scene = Scene::new();
            stats.draw_card(&mut scene, rect, 1.0, pen, (&reading, window), None);
            (scene.shapes.iter())
                .map(|s| s.bounds()[1].y)
                .fold(0.0, f32::max)
        });
        assert!(lowest > last && lowest < last + ROW, "{lowest} for {last}");
    }

    /// Down the panel, a line for each drive and under it one for each
    /// filesystem on it; a drive with none, as a stick not mounted, keeps
    /// its line alone. The panel takes the lines of a drive plugged in.
    #[test]
    fn the_disks_panel_has_a_line_for_each_drive_and_each_filesystem() {
        let mut r = DisksReading::made_up(100.0, 60, 1.0);
        let stick = Drive {
            name: "sdc".into(),
            ..Drive::default()
        };
        let count = |r: &DisksReading| {
            let (mut drives, mut filesystems, mut under, mut down) = (0, 0, None, f32::MIN);
            for (line, y) in lines(r) {
                assert!(y > down, "down the panel");
                down = y;
                match line {
                    Line::Drive(d) => (drives, under) = (drives + 1, Some(d.name.clone())),
                    Line::Filesystem(f) => {
                        filesystems += 1;
                        assert_eq!(
                            Some(&f.drive),
                            under.as_ref(),
                            "{} under its drive",
                            f.point
                        );
                    }
                }
            }
            (drives, filesystems)
        };
        let (drives, filesystems) = (r.drives.len(), r.filesystems.len());
        assert_eq!(count(&r), (drives, filesystems));
        let stats = disks();
        super::super::sample::pretend_disks(r.clone());
        let (_, before) = stats.card_size();
        r.drives.push(stick);
        assert_eq!(count(&r), (drives + 1, filesystems), "a drive alone");
        r.filesystems.push(Filesystem {
            point: "/run/media/stick".into(),
            drive: "sdc".into(),
            space: Space::default(),
        });
        assert_eq!(count(&r), (drives + 1, filesystems + 1));
        super::super::sample::pretend_disks(r);
        assert!(stats.card_size().1 > before);
    }
}
