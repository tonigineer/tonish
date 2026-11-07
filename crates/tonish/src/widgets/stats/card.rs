//! The widgets' panels: a heading with the widget's picture on a badge and
//! the CPU's or the GPU's name; the use and the memory each on a tile, its
//! share large over a line that says more and a graph of the last while;
//! for the system, a bar for each core; then the facts there are, a tile
//! each, a meter on those that are shares; and for the GPU, the programs
//! with the most of its memory, each over a bar of its share.

use renderer::{Point, Rgba, RoundedRect, Scene};

use super::{Kind, Reading, Stats, share};
use crate::fonts::Family;
use crate::units::{duration, gib, gib_of, percent, short};
use crate::widgets::glyphs::Glyph;
use crate::widgets::sheet::{self, FACT, HEADER, PAD, SPACE, Sheet, draw_meter};
use crate::widgets::{Align, Pen};

/// At the shipped size, down the layout: a figure's tile's height, and on
/// it, its name's line, its number's, the line under it and the graph's
/// top and bottom.
const FIGURE: f32 = 124.0;
const FIGURE_NAME: f32 = 18.0;
const FIGURE_VALUE: f32 = 46.0;
const FIGURE_UNDER: f32 = 67.0;
const GRAPH: (f32, f32) = (80.0, 110.0);
/// The cores' tile's height, and its bars' top and bottom on it.
const CORES: f32 = 64.0;
const BARS: (f32, f32) = (28.0, 52.0);
/// The programs' tile: the first row's top on it, how far apart the rows
/// are, where each one's meter is under its line, and how many it lists.
const PROGRAMS_TOP: f32 = 32.0;
const PROGRAM: f32 = 28.0;
const PROGRAM_METER: (f32, f32) = (16.0, 19.0);
const PROGRAMS: usize = 5;
/// The room under the last tile.
const FOOT: f32 = 20.0;
/// The least room between two cores' bars, and the thinnest a bar is
/// before they take two lines.
const CORE_GAP: f32 = 3.0;
const CORE_LEAST: f32 = 3.0;
/// The narrowest a graph's column is, in logical pixels.
const NARROWEST: f32 = 1.5;
/// The temperature a meter is full at, in °C.
const HOT: f32 = 100.0;

/// A fact: its name, its value, and a share for its meter, if it is one.
type Fact = (&'static str, String, Option<f32>);

impl Stats {
    /// Where the tiles of facts start, below the cores for the system.
    fn facts_top(&self) -> f32 {
        let figures = HEADER + FIGURE + SPACE;
        match self.kind {
            Kind::System => figures + CORES + SPACE,
            Kind::Gpu => figures,
        }
    }

    /// How many facts a panel of this kind shows: always as many, so that
    /// the panel keeps its size.
    fn fact_count(&self) -> usize {
        match self.kind {
            Kind::System => 6,
            Kind::Gpu => 4,
        }
    }

    fn programs_top(&self) -> f32 {
        let rows = self.fact_count().div_ceil(2) as f32;
        self.facts_top() + rows * (FACT + SPACE)
    }

    pub(super) fn card_size(&self) -> (f32, f32) {
        let height = match self.kind {
            Kind::System => self.programs_top() - SPACE,
            Kind::Gpu => self.programs_top() + PROGRAMS_TOP + PROGRAM * PROGRAMS as f32,
        };
        (self.grown(sheet::WIDTH), self.grown(height + FOOT))
    }

    pub(super) fn draw_card(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pen: &mut Pen,
        r: &Reading,
    ) {
        if fade <= 0.0 {
            return;
        }
        let mut s = Sheet::new(scene, pen, p0, self.size, fade);
        let t = s.pen.theme.clone();
        let (title, name) = match r {
            Reading::System(r) => ("System", r.model.clone()),
            Reading::Gpu(r) => (
                "GPU",
                (r.figures.as_ref()).map_or_else(String::new, |f| f.name.clone()),
            ),
        };
        let glyph = self.glyphs()[0];
        let Some(figures) = self.figures(r) else {
            let line = if matches!(r, Reading::Gpu(g) if g.tried) {
                "Neither NVIDIA's NVML nor amdgpu has this GPU"
            } else {
                "Reading…"
            };
            s.header(glyph, title, line, t.primary);
            return;
        };
        s.header(glyph, title, &name, t.primary);

        let (left, right) = (s.left(), s.right());
        let half = (right - left - s.g(SPACE)) / 2.0;
        let history = self.history(r);
        let span = self.span();
        for (i, (name, share, under)) in figures.into_iter().enumerate() {
            let x0 = left + (half + s.g(SPACE)) * i as f32;
            let color = self.figure_color(s.pen, i, share);
            let glyph = self.glyphs()[i];
            figure(
                &mut s,
                [x0, x0 + half],
                (glyph, name, share, &under),
                &span,
                color,
                (history, i),
            );
        }

        if let Reading::System(r) = r {
            let top = HEADER + FIGURE + SPACE;
            s.tile(left, right, top, top + CORES);
            let note = format!("{} threads", r.cores.len());
            s.tile_title(left, right, top, "Cores", &note);
            let pad = s.g(PAD);
            let room = [
                Point::new(left + pad, p0.y + s.g(top + BARS.0)),
                Point::new(right - pad, p0.y + s.g(top + BARS.1)),
            ];
            let (gap, least) = (s.g(CORE_GAP), s.g(CORE_LEAST));
            let track = s.ink(0.06);
            let colors = (r.cores.iter()).map(|&c| self.figure_color(s.pen, 0, c).faded(fade));
            cores(s.scene, room, &r.cores, colors, gap, least, track);
        }

        let top = self.facts_top();
        for (k, (name, value, meter)) in self.facts(r).into_iter().enumerate() {
            let x0 = left + (half + s.g(SPACE)) * (k % 2) as f32;
            let y = top + (k / 2) as f32 * (FACT + SPACE);
            let meter = meter.map(|m| (m, self.figure_color(s.pen, 1, m)));
            s.fact([x0, x0 + half], y, name, &value, meter);
        }

        if let Reading::Gpu(g) = r {
            let processes = (g.figures.as_ref()).map_or(&[][..], |f| &f.details.processes[..]);
            let total = g.figures.as_ref().map_or(0, |f| f.total);
            self.programs(&mut s, processes, total, t.secondary);
        }
    }

    /// The programs with the most of the GPU's memory on a tile, each over
    /// a meter of its share of `total`.
    fn programs(&self, s: &mut Sheet, processes: &[(String, u64)], total: u64, color: Rgba) {
        let (left, right) = (s.left(), s.right());
        let top = self.programs_top();
        let bottom = top + PROGRAMS_TOP + PROGRAM * PROGRAMS as f32;
        s.tile(left, right, top, bottom);
        s.tile_title(left, right, top, "Programs", "memory");
        let pad = s.g(PAD);
        let (x0, x1) = (left + pad, right - pad);
        if processes.is_empty() {
            let (at, size, ink) = (s.at(x0, top + PROGRAMS_TOP + 7.0), s.g(10.0), s.ink(0.4));
            s.pen
                .write(s.scene, "None listed", at, Align::Start, size, ink);
            return;
        }
        let (size, track, color) = (s.g(11.0), s.ink(0.06), s.faded(color));
        for (k, (name, used)) in processes.iter().take(PROGRAMS).enumerate() {
            let y = top + PROGRAMS_TOP + k as f32 * PROGRAM;
            let value = gib(*used);
            let room = x1 - x0 - s.pen.width(&value, size) - s.g(10.0);
            let name = s.pen.fit_in(Family::Sans, name, room, size);
            let (at, ink) = (s.at(x0, y + 7.0), s.ink(0.8));
            s.pen.write(s.scene, &name, at, Align::Start, size, ink);
            let (at, ink) = (s.at(x1, y + 7.0), s.ink(0.92));
            s.pen.write(s.scene, &value, at, Align::End, size, ink);
            let room = [
                Point::new(x0, s.p0.y + s.g(y + PROGRAM_METER.0)),
                Point::new(x1, s.p0.y + s.g(y + PROGRAM_METER.1)),
            ];
            draw_meter(s.scene, room, Some(share(*used, total)), track, color);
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
                    ("Memory", m.share(), gib_of(m.used(), m.total)),
                ]
            }),
            Reading::Gpu(g) => g.figures.as_ref().map(|f| {
                let clock = (f.details.clock).map_or_else(String::new, |c| format!("at {c} MHz"));
                [
                    ("Use", f.usage, clock),
                    ("Memory", share(f.used, f.total), gib_of(f.used, f.total)),
                ]
            }),
        }
    }

    fn history<'r>(&self, r: &'r Reading) -> &'r [Option<(f32, f32)>] {
        match r {
            Reading::System(s) => &s.history,
            Reading::Gpu(g) => &g.history,
        }
    }

    /// What the graphs span: "60 s", "5 min".
    fn span(&self) -> String {
        let secs = (self.graph as f32 * self.sample.as_secs_f32()).round() as u64;
        if secs < 120 {
            format!("{secs} s")
        } else {
            format!("{} min", (secs as f32 / 60.0).round())
        }
    }

    /// The facts on the tiles: what a panel of this kind always shows, a
    /// dash for what is not known.
    fn facts(&self, r: &Reading) -> Vec<Fact> {
        let unknown = || "–".to_owned();
        let degrees = |c: Option<f32>| {
            let value = c.map_or_else(unknown, |c| format!("{c:.0} °C"));
            (value, c.map(|c| c / HOT))
        };
        match r {
            Reading::System(s) => {
                let m = &s.memory;
                let (swap, swap_share) = if m.swap_total == 0 {
                    ("none".to_owned(), None)
                } else {
                    let used = m.swap_used();
                    (gib_of(used, m.swap_total), Some(share(used, m.swap_total)))
                };
                let (temperature, heat) = degrees(s.temperature);
                let clock =
                    (s.frequency).map_or_else(unknown, |mhz| format!("{:.2} GHz", mhz / 1000.0));
                let net = format!("↓ {}  ↑ {}", short(s.net.0), short(s.net.1));
                vec![
                    ("Swap", swap, swap_share),
                    ("Temperature", temperature, heat),
                    ("Clock", clock, None),
                    ("Up", duration(s.uptime), None),
                    (
                        "Tasks running",
                        format!("{} of {}", s.tasks.0, s.tasks.1),
                        None,
                    ),
                    ("Network /s", net, None),
                ]
            }
            Reading::Gpu(g) => {
                let d = (g.figures.as_ref())
                    .map(|f| f.details.clone())
                    .unwrap_or_default();
                let (temperature, heat) = degrees(d.temperature);
                let (power, drawn) = match (d.power, d.limit) {
                    (Some(p), Some(l)) => (format!("{p:.0} of {l:.0} W"), Some(p / l)),
                    (Some(p), None) => (format!("{p:.0} W"), None),
                    _ => (unknown(), None),
                };
                let clocks = match (d.clock, d.memory_clock) {
                    (Some(c), Some(m)) => format!("{c} · {m}"),
                    (Some(c), None) => c.to_string(),
                    _ => unknown(),
                };
                vec![
                    ("Temperature", temperature, heat),
                    ("Power", power, drawn),
                    ("Clocks, MHz", clocks, None),
                    ("Fan", d.fan.map_or_else(unknown, percent), d.fan),
                ]
            }
        }
    }
}

/// A figure on its tile from `x0` to `x1`: its picture and name, the span
/// of its graph at the right, its share large over the line `under`, and
/// its graph of the `i`th of the figures in `history`, oldest first, in
/// `color`.
fn figure(
    s: &mut Sheet,
    [x0, x1]: [f32; 2],
    (glyph, name, share, under): (Glyph, &str, f32, &str),
    span: &str,
    color: Rgba,
    (history, i): (&[Option<(f32, f32)>], usize),
) {
    let top = HEADER;
    s.tile(x0, x1, top, top + FIGURE);
    let pad = s.g(PAD);
    let line = s.p0.y + s.g(top + FIGURE_NAME);
    let middle = s.pen.capitals(line, s.g(10.0));
    let side = s.g(12.0);
    glyph.draw(
        s.scene,
        Point::new(x0 + pad + side / 2.0, middle),
        side,
        s.faded(color),
    );
    let (at, size, ink) = (
        s.at(x0 + pad + side + s.g(6.0), top + FIGURE_NAME),
        s.g(10.0),
        s.ink(0.6),
    );
    s.pen.write(s.scene, name, at, Align::Start, size, ink);
    let (at, size, ink) = (s.at(x1 - pad, top + FIGURE_NAME), s.g(9.0), s.ink(0.35));
    s.pen.write(s.scene, span, at, Align::End, size, ink);

    let number = format!("{:.0}", (share * 100.0).clamp(0.0, 100.0));
    let (big, small) = (s.g(26.0), s.g(13.0));
    let at = s.at(x0 + pad, top + FIGURE_VALUE);
    let ink = s.ink(0.95);
    s.pen.write(s.scene, &number, at, Align::Start, big, ink);
    let w = s.pen.width(&number, big);
    let at = s.at(x0 + pad + w + s.g(1.0), top + FIGURE_VALUE + 4.0);
    let faint = s.ink(0.5);
    s.pen.write(s.scene, "%", at, Align::Start, small, faint);
    s.under(x0 + pad, top + FIGURE_UNDER, under, x1 - x0 - 2.0 * pad);

    let frame = [
        Point::new(x0 + pad, s.p0.y + s.g(top + GRAPH.0)),
        Point::new(x1 - pad, s.p0.y + s.g(top + GRAPH.1)),
    ];
    let baseline = s.ink(0.08);
    let pick = |(a, b)| if i == 0 { a } else { b };
    graph(s.scene, frame, history, pick, s.faded(color), baseline);
}

/// `history`, oldest first, as columns in `frame`, each as high as the
/// share `pick` takes from it: a faint body under a line of `color` at its
/// top, which reads as the curve of the figure, over a `baseline`.
fn graph(
    scene: &mut Scene,
    [f0, f1]: [Point; 2],
    history: &[Option<(f32, f32)>],
    pick: impl Fn((f32, f32)) -> f32,
    color: Rgba,
    baseline: Rgba,
) {
    scene.push(RoundedRect {
        p0: Point::new(f0.x, f1.y - 1.0),
        p1: f1,
        radii: [0.0; 4],
        color: baseline,
    });
    let n = history.len();
    if n == 0 {
        return;
    }
    // Columns no narrower than `NARROWEST`, each the highest of the readings
    // it stands for, so that a long history costs a column for every pixel
    // and a half rather than two shapes for every reading, and keeps its
    // peaks.
    let cols = n.min(((f1.x - f0.x) / NARROWEST).max(1.0) as usize);
    let step = (f1.x - f0.x) / cols as f32;
    // A gap of a pixel between columns, which keeps them from blending into
    // seams where two antialiased edges meet, and none where they would
    // be thinner than it.
    let w = if step > 2.5 { step - 1.0 } else { step };
    let body = color.faded(0.28);
    let cap = 1.5;
    for k in 0..cols {
        let readings = &history[k * n / cols..(k + 1) * n / cols];
        let highest = (readings.iter().flatten())
            .map(|&r| pick(r))
            .reduce(f32::max);
        let Some(s) = highest.map(|s| s.clamp(0.0, 1.0)).filter(|s| *s > 0.0) else {
            continue;
        };
        let x = f0.x + k as f32 * step;
        let top = f1.y - (f1.y - f0.y) * s;
        scene.push(RoundedRect {
            p0: Point::new(x, top),
            p1: Point::new(x + w, f1.y),
            radii: [0.0; 4],
            color: body,
        });
        scene.push(RoundedRect {
            p0: Point::new(x, top),
            p1: Point::new(x + w, (top + cap).min(f1.y)),
            radii: [0.0; 4],
            color,
        });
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
