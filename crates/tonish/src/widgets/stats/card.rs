//! The widgets' panels: a heading with the widget's picture on a badge and
//! the CPU's or the GPU's name; the use and the memory each on a tile, its
//! share large over a line that says more and a graph of the last while;
//! for the system, a bar for each core; then the facts there are, a tile
//! each, a meter on those that are shares; and for the GPU, the programs
//! with the most of its memory, each over a bar of its share.

use renderer::{Point, Rgba, RoundedRect, Scene};

use super::{Kind, Reading, Stats, share};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::units::{gib, gib_of, percent};
use crate::widgets::sheet::{self, FACT, HEADER, PAD, SPACE, Sheet, draw_meter};
use crate::widgets::{Align, Pen};

/// At the shipped size, down the layout: a figure's tile's height, and on
/// it, its name's line, its number's, the line under it and the graph's
/// top and bottom.
const FIGURE: f32 = 182.0;
const FIGURE_NAME: f32 = 18.0;
const FIGURE_VALUE: f32 = 46.0;
const FIGURE_UNDER: f32 = 67.0;
const GRAPH: (f32, f32) = (78.0, 138.0);
/// Under the graph, the line its seconds are on, and the room its shares
/// take at its left, as the traffic's graph has them.
const SECONDS: f32 = 150.0;
/// The line under the seconds, which tells the graph's while and its peak,
/// or the reading under the cursor, as the traffic's does.
const READOUT: f32 = 168.0;
const SCALE_W: f32 = 28.0;
/// The panel's width, as wide as the sound's and the workspaces' list.
pub(super) const WIDE: f32 = 340.0;
/// The GPU's power limit's tile, its track's top and bottom on it, and
/// the room for its value after the track.
const POWER: f32 = 56.0;
const POWER_TRACK: (f32, f32) = (34.0, 40.0);
const POWER_VALUE: f32 = 64.0;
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
            Kind::System => 3,
            Kind::Gpu => 4,
        }
    }

    /// The system's three facts share one row.
    fn fact_columns(&self) -> usize {
        match self.kind {
            Kind::System => 3,
            Kind::Gpu => 2,
        }
    }

    /// Below the facts: the GPU's power limit.
    fn power_top(&self) -> f32 {
        let rows = self.fact_count().div_ceil(self.fact_columns()) as f32;
        self.facts_top() + rows * (FACT + SPACE)
    }

    fn programs_top(&self) -> f32 {
        match self.kind {
            Kind::System => self.power_top(),
            Kind::Gpu => self.power_top() + POWER + SPACE,
        }
    }

    pub(super) fn card_size(&self) -> (f32, f32) {
        let height = match self.kind {
            Kind::System => self.programs_top() - SPACE,
            Kind::Gpu => self.programs_top() + PROGRAMS_TOP + PROGRAM * PROGRAMS as f32,
        };
        (self.grown(WIDE), self.grown(height + FOOT))
    }

    /// The power limit's track on the panel whose top left corner is `p0`.
    pub(super) fn power_track(&self, p0: Point) -> [Point; 2] {
        let g = |v| self.grown(v);
        let (x0, x1) = (
            p0.x + g(sheet::INSET + PAD),
            p0.x + g(WIDE - sheet::INSET - PAD - POWER_VALUE),
        );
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

    /// The buttons on the power limit's title line while a new limit waits
    /// to be set: Cancel, then Set, at the tile's right.
    pub(super) fn power_buttons(&self, p0: Point) -> [[Point; 2]; 2] {
        let g = |v| self.grown(v);
        let top = p0.y + g(self.power_top() + 8.0);
        let (h, gap) = (g(18.0), g(6.0));
        let right = p0.x + g(WIDE - sheet::INSET - PAD);
        let set = [Point::new(right - g(44.0), top), Point::new(right, top + h)];
        let x = set[0].x - gap;
        let cancel = [Point::new(x - g(56.0), top), Point::new(x, top + h)];
        [cancel, set]
    }

    pub(super) fn draw_card(
        &self,
        scene: &mut Scene,
        [p0, _]: [Point; 2],
        fade: f32,
        pen: &mut Pen,
        r: &Reading,
        pointer: Option<Point>,
    ) {
        if fade <= 0.0 {
            return;
        }
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDE);
        let t = s.pen.theme.clone();
        let (title, name) = match r {
            Reading::System(r) => ("System", r.model.clone()),
            Reading::Gpu(r) => (
                "GPU",
                (r.figures.as_ref()).map_or_else(String::new, |f| f.name.clone()),
            ),
        };
        let symbol = self.symbols()[0];
        let Some(figures) = self.figures(r) else {
            let line = if matches!(r, Reading::Gpu(g) if g.tried) {
                "Neither NVIDIA's NVML nor amdgpu has this GPU"
            } else {
                "Reading…"
            };
            s.header(symbol, title, line, t.primary);
            return;
        };
        s.header(symbol, title, &name, t.primary);

        let (left, right) = (s.left(), s.right());
        let half = (right - left - s.g(SPACE)) / 2.0;
        let history = self.history(r);
        let span = self.span();
        let every = self.sample.as_secs_f32();
        for (i, (name, share, under)) in figures.into_iter().enumerate() {
            let x0 = left + (half + s.g(SPACE)) * i as f32;
            let color = self.figure_color(s.pen, i, share);
            let symbol = self.symbols()[i];
            figure(
                &mut s,
                [x0, x0 + half],
                (symbol, name, share, &under),
                &span,
                color,
                (history, i, every),
                pointer,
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
        let columns = self.fact_columns();
        let gap = s.g(SPACE);
        let wide = (right - left - gap * (columns - 1) as f32) / columns as f32;
        for (k, (name, value, meter)) in self.facts(r).into_iter().enumerate() {
            let x0 = left + (wide + gap) * (k % columns) as f32;
            let y = top + (k / columns) as f32 * (FACT + SPACE);
            let meter = meter.map(|m| (m, self.figure_color(s.pen, 1, m)));
            s.fact([x0, x0 + wide], y, name, &value, meter);
        }

        if let Reading::Gpu(g) = r {
            self.power(&mut s, t.primary);
            let processes = (g.figures.as_ref()).map_or(&[][..], |f| &f.details.processes[..]);
            let total = g.figures.as_ref().map_or(0, |f| f.total);
            self.programs(&mut s, processes, total, t.secondary);
        }
    }

    /// The GPU's power limit on a tile, over a track from the least it may
    /// be to the most, with a mark at its default. A press or a drag on the
    /// track picks a new one, which Set sets, and Cancel forgets; greyed,
    /// with why, where it may not be set here.
    fn power(&self, s: &mut Sheet, color: Rgba) {
        use super::power::State;
        let (left, right) = (s.left(), s.right());
        let top = self.power_top();
        s.tile(left, right, top, top + POWER);
        let state = super::power::state(self.device);
        let pending = self.pending.get();
        let track = self.power_track(s.p0);
        let (size, small) = (s.g(11.0), s.g(9.0));
        let value_at = Point::new(right - s.g(PAD), (track[0].y + track[1].y) / 2.0);
        let title_ink = if matches!(state, State::Ready { .. }) {
            0.6
        } else {
            0.35
        };
        let (at, ink) = (s.at(left + s.g(PAD), top + 17.0), s.ink(title_ink));
        s.pen
            .write(s.scene, "Power limit", at, Align::Start, s.g(10.0), ink);
        let note_at = s.at(right - s.g(PAD), top + 17.0);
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
                let room = right - left - s.g(2.0 * PAD + 80.0);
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
            let room = right - left - s.g(2.0 * PAD + 80.0);
            let note = s.pen.fit_in(Family::Sans, &note, room, small);
            s.pen.write(s.scene, &note, note_at, Align::End, small, ink);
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
                vec![
                    ("Swap", swap, swap_share),
                    ("Temperature", temperature, heat),
                    ("Clock", clock, None),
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
    (symbol, name, share, under): (Symbol, &str, f32, &str),
    span: &str,
    color: Rgba,
    (history, i, every): (&[Option<(f32, f32)>], usize, f32),
    pointer: Option<Point>,
) {
    let top = HEADER;
    let pad = s.g(PAD);
    let frame = [
        Point::new(x0 + pad, s.p0.y + s.g(top + GRAPH.0)),
        Point::new(x1 - pad, s.p0.y + s.g(top + GRAPH.1)),
    ];
    let pick = |(a, b)| if i == 0 { a } else { b };
    let cursor = pointer.and_then(|p| cursor_at(s, frame, history, pick, every, p));
    s.tile(x0, x1, top, top + FIGURE);
    let pad = s.g(PAD);
    let line = s.p0.y + s.g(top + FIGURE_NAME);
    let middle = s.pen.capitals(line, s.g(10.0));
    let side = s.g(12.0);
    let (at, ink) = (Point::new(x0 + pad + side / 2.0, middle), s.faded(color));
    s.pen.icon(s.scene, symbol, at, side, ink);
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

    let color = s.faded(color);
    graph(
        s,
        frame,
        top + SECONDS,
        history,
        pick,
        color,
        every,
        cursor.as_ref().map(|c| c.x),
    );

    // Under the graph, its while and the most it reached, or with the
    // pointer on it, how long ago the reading under it was and what it
    // was: the large figure above stays the one now.
    let small = s.g(9.5);
    let (said, value) = readout(cursor.as_ref(), history, pick, span);
    let (at, faint) = (s.at(x0 + pad, top + READOUT), s.ink(0.4));
    s.pen.write(s.scene, &said, at, Align::Start, small, faint);
    let value = crate::units::percent(value);
    let at = s.at(x1 - pad, top + READOUT);
    s.pen.write(s.scene, &value, at, Align::End, small, color);
    if cursor.is_none() {
        let w = s.pen.width(&value, small) + s.g(6.0);
        let at = s.at(x1 - pad - w, top + READOUT);
        s.pen.write(s.scene, "peak", at, Align::End, small, faint);
    }
}

/// The column under the pointer, as the traffic's cursor reads it: where
/// its middle is, its share, and how long ago its last reading was.
struct Cursor {
    x: f32,
    share: f32,
    ago: f32,
}

/// Where a graph in `frame` of `n` readings draws: its left and right, its
/// top and bottom, and its columns, how many, how far apart and how wide.
struct Plot {
    gl: f32,
    gr: f32,
    top: f32,
    bottom: f32,
    cols: usize,
    step: f32,
    w: f32,
}

impl Plot {
    fn new(s: &Sheet, [f0, f1]: [Point; 2], n: usize) -> Self {
        let (gl, gr) = (f0.x + s.g(SCALE_W), f1.x - s.g(6.0));
        // Columns no narrower than `NARROWEST`, each the highest of the
        // readings it stands for, so that a long history keeps its peaks.
        let cols = n.min(((gr - gl) / NARROWEST).max(1.0) as usize).max(1);
        let step = (gr - gl) / cols as f32;
        Self {
            gl,
            gr,
            top: f0.y + s.g(6.0),
            bottom: f1.y - s.g(6.0),
            cols,
            step,
            w: (step * 0.6).max(0.75),
        }
    }

    /// The readings of `history`, of `n`, that column `k` stands for.
    fn readings<'h>(
        &self,
        history: &'h [Option<(f32, f32)>],
        k: usize,
    ) -> &'h [Option<(f32, f32)>] {
        let n = history.len();
        &history[k * n / self.cols..(k + 1) * n / self.cols]
    }

    fn highest(
        &self,
        history: &[Option<(f32, f32)>],
        k: usize,
        pick: impl Fn((f32, f32)) -> f32,
    ) -> Option<f32> {
        (self.readings(history, k).iter().flatten())
            .map(|&r| pick(r).clamp(0.0, 1.0))
            .reduce(f32::max)
    }
}

/// The column of the graph in `frame` under `at`, where it has a reading.
fn cursor_at(
    s: &Sheet,
    [f0, f1]: [Point; 2],
    history: &[Option<(f32, f32)>],
    pick: impl Fn((f32, f32)) -> f32,
    every: f32,
    at: Point,
) -> Option<Cursor> {
    let n = history.len();
    let on = (f0.x..f1.x).contains(&at.x) && (f0.y..f1.y).contains(&at.y);
    if n == 0 || !on {
        return None;
    }
    let plot = Plot::new(s, [f0, f1], n);
    let k = ((at.x - plot.gl) / plot.step)
        .floor()
        .clamp(0.0, plot.cols as f32 - 1.0) as usize;
    let share = plot.highest(history, k, pick)?;
    let last = (k + 1) * n / plot.cols - 1;
    Some(Cursor {
        x: plot.gl + (k as f32 + 0.5) * plot.step,
        share,
        ago: (n - 1 - last) as f32 * every,
    })
}

/// What the line under a graph tells: with the cursor on it, how long ago
/// the reading under it was and its share; without, the graph's while and
/// the most of `history` that `pick` takes.
fn readout(
    cursor: Option<&Cursor>,
    history: &[Option<(f32, f32)>],
    pick: impl Fn((f32, f32)) -> f32,
    span: &str,
) -> (String, f32) {
    match cursor {
        Some(c) => (ago(c.ago), c.share),
        None => {
            let peak = (history.iter().flatten())
                .map(|&r| pick(r))
                .fold(0.0f32, f32::max);
            (format!("last {span}"), peak)
        }
    }
}

/// How long ago a reading `seconds` old was, as the cursor tells it.
fn ago(seconds: f32) -> String {
    match seconds.round() as u64 {
        0 => "now".to_owned(),
        a if a >= 120 => format!("{} min ago", a / 60),
        a => format!("{a} s ago"),
    }
}

/// `history`, oldest first, `every` seconds apart, in `frame` as the
/// traffic's graph is drawn: a faint frame, the shares along its left with
/// a faint line across at half and at all of it, the seconds under it,
/// marked at most six times, and a column for each reading, as high as the
/// share `pick` takes from it, in `color`. `seconds` is the line the
/// seconds are on, down the layout.
fn graph(
    s: &mut Sheet,
    [f0, f1]: [Point; 2],
    seconds: f32,
    history: &[Option<(f32, f32)>],
    pick: impl Fn((f32, f32)) -> f32,
    color: Rgba,
    every: f32,
    cursor: Option<f32>,
) {
    let line = |s: &mut Sheet, x: f32, y: f32, w: f32, h: f32, a: f32| {
        let color = s.ink(a);
        s.scene.push(RoundedRect {
            p0: Point::new(x, y),
            p1: Point::new(x + w, y + h),
            radii: [0.0; 4],
            color,
        });
    };
    let color_frame = s.ink(0.035);
    s.scene.push(RoundedRect {
        p0: f0,
        p1: f1,
        radii: [s.g(8.0); 4],
        color: color_frame,
    });
    let n = history.len();
    let plot = Plot::new(s, [f0, f1], n);
    let (gl, gr, top, bottom) = (plot.gl, plot.gr, plot.top, plot.bottom);
    let (tiny, faint) = (s.g(7.5), s.ink(0.35));
    let scale_x = gl - s.g(5.0);
    for (share, label) in [(0.0, "0"), (0.5, "50%"), (1.0, "100%")] {
        let y = bottom - (bottom - top) * share;
        if share > 0.0 {
            line(s, gl, y - 0.5, gr - gl, 1.0, 0.045);
        }
        let at = Point::new(scale_x, y);
        s.pen.write(s.scene, label, at, Align::End, tiny, faint);
    }
    if n == 0 {
        line(s, gl, bottom - 0.5, gr - gl, 1.0, 0.1);
        return;
    }
    let step = (gr - gl) / n as f32;
    // Its seconds under it, as the traffic's: now at its right.
    let span = (n as f32 * every).round() as usize;
    let tick = [5, 10, 15, 30, 60, 120, 300]
        .into_iter()
        .find(|t| span / t <= 5)
        .unwrap_or(300);
    for ago in (0..=span).step_by(tick) {
        let x = gr - ago as f32 / every * step;
        if ago > 0 {
            line(s, x - 0.5, top, 1.0, bottom - top, 0.045);
        }
        let label = match ago {
            0 => "now".to_owned(),
            a if a >= 120 && a % 60 == 0 => format!("{}m", a / 60),
            a => format!("{a}s"),
        };
        let align = if ago == 0 { Align::End } else { Align::Middle };
        let at = s.at(x, seconds);
        s.pen.write(s.scene, &label, at, align, tiny, faint);
    }
    line(s, gl, bottom - 0.5, gr - gl, 1.0, 0.1);
    let (step, w) = (plot.step, plot.w);
    for k in 0..plot.cols {
        let Some(share) = plot.highest(history, k, &pick).filter(|v| *v > 0.0) else {
            continue;
        };
        let x = gl + k as f32 * step + (step - w) / 2.0;
        let y = bottom - (bottom - top) * share;
        s.scene.push(RoundedRect {
            p0: Point::new(x, y),
            p1: Point::new(x + w, bottom),
            radii: [0.0; 4],
            color,
        });
    }
    if let Some(x) = cursor {
        line(
            s,
            x - 0.5,
            f0.y + s.g(4.0),
            1.0,
            f1.y - f0.y - s.g(8.0),
            0.45,
        );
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
    fn the_cursor_tells_how_long_ago_in_seconds_or_minutes() {
        assert_eq!(ago(0.2), "now");
        assert_eq!(ago(12.0), "12 s ago");
        assert_eq!(ago(300.0), "5 min ago");
    }

    /// The column under the pointer gives the reading it stands for and
    /// how long ago it was, and one without a reading gives none.
    #[test]
    fn the_cursor_reads_the_column_under_the_pointer() {
        let mut history = vec![None; 10];
        history[7] = Some((0.25, 0.5));
        history[9] = Some((0.75, 0.1));
        let frame = [Point::new(0.0, 0.0), Point::new(240.0, 60.0)];
        with_pen(|pen| {
            let mut scene = Scene::new();
            let s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), 13.0, 1.0);
            let plot = Plot::new(&s, frame, history.len());
            let column = |k: usize| Point::new(plot.gl + (k as f32 + 0.5) * plot.step, 30.0);
            let read = |k, pick: fn((f32, f32)) -> f32| {
                cursor_at(&s, frame, &history, pick, 2.0, column(k)).map(|c| (c.share, c.ago))
            };
            assert_eq!(read(9, |(a, _)| a), Some((0.75, 0.0)));
            assert_eq!(
                read(7, |(_, b)| b),
                Some((0.5, 4.0)),
                "two readings back, two seconds apart"
            );
            assert_eq!(read(3, |(a, _)| a), None, "no reading there");
            let off = cursor_at(
                &s,
                frame,
                &history,
                |(a, _)| a,
                2.0,
                Point::new(300.0, 30.0),
            );
            assert!(off.is_none());
        });
    }

    /// Under the graph, as under the traffic's: the while and the peak, or
    /// the reading under the cursor, while the large figure stays now's.
    #[test]
    fn the_line_under_a_graph_tells_the_peak_or_the_reading_under_the_cursor() {
        let history = [None, Some((0.25, 0.5)), Some((0.75, 0.1)), Some((0.4, 0.2))];
        let cpu = |(a, _): (f32, f32)| a;
        let memory = |(_, b): (f32, f32)| b;
        assert_eq!(
            readout(None, &history, cpu, "60 s"),
            ("last 60 s".into(), 0.75)
        );
        assert_eq!(readout(None, &history, memory, "60 s").1, 0.5);
        let c = Cursor {
            x: 0.0,
            share: 0.25,
            ago: 4.0,
        };
        assert_eq!(
            readout(Some(&c), &history, cpu, "60 s"),
            ("4 s ago".into(), 0.25)
        );
    }

    #[test]
    fn the_system_s_three_facts_share_one_row() {
        let c = Config::default();
        let fit = Fit::new(crate::panel::Orientation::Horizontal, 28.0);
        let (symbols, meters) = (Symbols::from_config(&c), Meters::from_config(&c.widgets));
        let system =
            with_pen(|pen| Stats::system(&c.system, &symbols, &meters, fit, 13.0, pen.fonts));
        let facts = system.facts(&system.made_up(10.0));
        let names: Vec<_> = facts.iter().map(|f| f.0).collect();
        assert_eq!(names, ["Swap", "Temperature", "Clock"]);
        assert_eq!(system.fact_count().div_ceil(system.fact_columns()), 1);
    }
}
