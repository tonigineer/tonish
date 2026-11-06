//! The widgets' panels, laid out as the traffic's: a heading with the CPU's
//! or the GPU's name; its use and its memory large, each with a line under
//! it and a graph of the last while; for the system, a bar for each core;
//! then a row each for what else there is to know, and for the GPU, the
//! programs with the most of its memory.

use renderer::{Circle, Point, Rgba, RoundedRect, Scene};

use super::{Kind, Reading, Stats, gib, percent, share};
use crate::widgets::net::human;
use crate::widgets::{Align, Pen};

/// At the shipped size: the panel's width and the room in from its sides;
/// where its lines are from its top: the heading, the figures' names,
/// their numbers and the lines under them, the graphs' frames and the
/// line under them, the cores' title and bars, the rule and the first
/// row, each `ROW` apart, with `FOOT` under the last.
const WIDTH: f32 = 300.0;
const INSET: f32 = 20.0;
const HEADING: f32 = 28.0;
const NAME: f32 = 54.0;
const FIGURE: f32 = 76.0;
const UNDER: f32 = 96.0;
const GRAPH: (f32, f32) = (110.0, 150.0);
const SPAN: f32 = 162.0;
const CORES_TITLE: f32 = 182.0;
const CORES: (f32, f32) = (190.0, 216.0);
const ROW: f32 = 22.0;
const FOOT: f32 = 16.0;
/// A line under the rule: a row's name and value, or a title over the
/// rows after it.
enum Line {
    Row(String, String),
    Title(&'static str),
}

/// The system's rows, and the GPU's and how many programs it lists.
const SYSTEM_ROWS: usize = 6;
const GPU_ROWS: usize = 4;
const PROGRAMS: usize = 5;
/// The least room between two cores' bars, and the thinnest a bar is
/// before they take two lines.
const CORE_GAP: f32 = 2.0;
const CORE_LEAST: f32 = 3.0;

impl Stats {
    /// Where the rule above the rows is, below the cores for the system.
    fn rule(&self) -> f32 {
        match self.kind {
            Kind::System => CORES.1 + 14.0,
            Kind::Gpu => SPAN + 14.0,
        }
    }

    pub(super) fn card_size(&self) -> (f32, f32) {
        let rows = match self.kind {
            Kind::System => SYSTEM_ROWS,
            // Its rows, the programs' title and the programs.
            Kind::Gpu => GPU_ROWS + 1 + PROGRAMS,
        };
        let height = self.rule() + 20.0 + ROW * (rows - 1) as f32 + FOOT;
        (self.grown(WIDTH), self.grown(height))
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
        let g = |v: f32| self.grown(v);
        let (left, right) = (p0.x + g(INSET), p0.x + g(WIDTH - INSET));
        let at = |x: f32, y: f32| Point::new(x, p0.y + g(y));
        let on = pen.theme.on_surface;
        let ink = |a: f32| on.alpha(a * fade);
        let t = pen.theme.clone();
        let colors = [t.primary, t.secondary].map(|c| c.alpha(fade));

        let (title, name) = match r {
            Reading::System(s) => ("SYSTEM", s.model.clone()),
            Reading::Gpu(s) => (
                "GPU",
                s.figures
                    .as_ref()
                    .map_or_else(String::new, |f| f.name.clone()),
            ),
        };
        pen.write(
            scene,
            title,
            at(left, HEADING),
            Align::Start,
            g(10.0),
            ink(0.5),
        );
        let title_w = pen.width(title, g(10.0)) + g(12.0);
        let name = pen.fit_in(
            crate::fonts::Family::Sans,
            &name,
            right - left - title_w,
            g(10.0),
        );
        pen.write(
            scene,
            &name,
            at(right, HEADING),
            Align::End,
            g(10.0),
            ink(0.5),
        );

        let Some(figures) = self.figures(r) else {
            let line = if matches!(r, Reading::Gpu(g) if g.tried) {
                "No figures: neither NVIDIA's NVML nor amdgpu has this GPU."
            } else {
                "Reading…"
            };
            let line = pen.fit_in(crate::fonts::Family::Sans, line, right - left, g(10.5));
            pen.write(
                scene,
                &line,
                at(left, NAME),
                Align::Start,
                g(10.5),
                ink(0.6),
            );
            return;
        };

        // The two figures, each with its line and its graph under it.
        let half = (right - left) / 2.0;
        let dot_y = pen.capitals(p0.y + g(NAME), g(10.5));
        let history = self.history(r);
        for (i, (name, share, under)) in figures.into_iter().enumerate() {
            let x = left + half * i as f32;
            scene.push(Circle {
                center: Point::new(x + g(3.0), dot_y),
                r: g(3.0),
                color: colors[i],
            });
            pen.write(
                scene,
                name,
                at(x + g(11.0), NAME),
                Align::Start,
                g(10.5),
                ink(0.6),
            );
            let color = if share >= 0.9 {
                t.alert.alpha(fade)
            } else {
                ink(0.95)
            };
            pen.write(
                scene,
                &percent(share),
                at(x, FIGURE),
                Align::Start,
                g(20.0),
                color,
            );
            let under = pen.fit_in(crate::fonts::Family::Sans, &under, half - g(10.0), g(9.5));
            pen.write(scene, &under, at(x, UNDER), Align::Start, g(9.5), ink(0.5));
            let frame = [
                Point::new(x, p0.y + g(GRAPH.0)),
                Point::new(x + half - g(10.0), p0.y + g(GRAPH.1)),
            ];
            let series: Vec<Option<f32>> = (history.iter())
                .map(|s| s.map(|(a, b)| if i == 0 { a } else { b }))
                .collect();
            graph(scene, frame, &series, colors[i], ink(0.05));
        }
        let span = self.span();
        pen.write(scene, &span, at(left, SPAN), Align::Start, g(9.0), ink(0.4));
        pen.write(
            scene,
            "now",
            at(right - g(10.0), SPAN),
            Align::End,
            g(9.0),
            ink(0.4),
        );

        if let Reading::System(s) = r {
            pen.write(
                scene,
                "CORES",
                at(left, CORES_TITLE),
                Align::Start,
                g(9.0),
                ink(0.45),
            );
            let room = [
                Point::new(left, p0.y + g(CORES.0)),
                Point::new(right, p0.y + g(CORES.1)),
            ];
            cores(scene, room, &s.cores, g(CORE_GAP), g(CORE_LEAST), &t, fade);
        }

        // The rule, then the rows.
        scene.push(RoundedRect {
            p0: Point::new(left, p0.y + g(self.rule())),
            p1: Point::new(right, p0.y + g(self.rule() + 1.0)),
            radii: [0.0; 4],
            color: ink(0.08),
        });
        let mut y = self.rule() + 20.0;
        for line in self.lines(r) {
            match line {
                Line::Row(name, value) => {
                    let name = pen.fit_in(
                        crate::fonts::Family::Sans,
                        &name,
                        (right - left) * 0.6,
                        g(10.0),
                    );
                    pen.write(scene, &name, at(left, y), Align::Start, g(10.0), ink(0.5));
                    let room = right - left - pen.width(&name, g(10.0)) - g(12.0);
                    let value = pen.fit_in(crate::fonts::Family::Sans, &value, room, g(10.0));
                    pen.write(scene, &value, at(right, y), Align::End, g(10.0), ink(0.85));
                }
                Line::Title(title) => {
                    pen.write(scene, title, at(left, y), Align::Start, g(9.0), ink(0.45))
                }
            }
            y += ROW;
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
                    (
                        "Memory",
                        m.share(),
                        format!("{} of {}", gib(m.used()), gib(m.total)),
                    ),
                ]
            }),
            Reading::Gpu(g) => g.figures.as_ref().map(|f| {
                let clock = f
                    .details
                    .clock
                    .map_or_else(String::new, |c| format!("{c} MHz"));
                [
                    ("Use", f.usage, clock),
                    (
                        "Memory",
                        share(f.used, f.total),
                        format!("{} of {}", gib(f.used), gib(f.total)),
                    ),
                ]
            }),
        }
    }

    fn history(&self, r: &Reading) -> Vec<Option<(f32, f32)>> {
        match r {
            Reading::System(s) => s.history.clone(),
            Reading::Gpu(g) => g.history.clone(),
        }
    }

    /// What the graphs span: "last 60 s", "last 5 min".
    fn span(&self) -> String {
        let secs = (self.graph as f32 * self.sample.as_secs_f32()).round() as u64;
        if secs < 120 {
            format!("last {secs} s")
        } else {
            format!("last {} min", (secs as f32 / 60.0).round())
        }
    }

    /// The lines under the rule: what a panel of this kind always shows,
    /// a dash for what is not known, so that the panel keeps its size.
    fn lines(&self, r: &Reading) -> Vec<Line> {
        let unknown = || "–".to_owned();
        let row = |name: &str, value: String| Line::Row(name.to_owned(), value);
        match r {
            Reading::System(s) => {
                let m = &s.memory;
                let swap = if m.swap_total == 0 {
                    "none".to_owned()
                } else {
                    format!("{} of {}", gib(m.swap_used()), gib(m.swap_total))
                };
                let net = format!("↓ {}   ↑ {}", human(s.net.0, "B/s"), human(s.net.1, "B/s"));
                let clock = s
                    .frequency
                    .map_or_else(unknown, |mhz| format!("{:.2} GHz", mhz / 1000.0));
                vec![
                    row("Swap", swap),
                    row("Tasks", format!("{} running of {}", s.tasks.0, s.tasks.1)),
                    row("Up", uptime(s.uptime)),
                    row("Network", net),
                    row("Clock", clock),
                    row(
                        "Temperature",
                        s.temperature.map_or_else(unknown, |c| format!("{c:.0} °C")),
                    ),
                ]
            }
            Reading::Gpu(g) => {
                let d = g
                    .figures
                    .as_ref()
                    .map(|f| f.details.clone())
                    .unwrap_or_default();
                let power = match (d.power, d.limit) {
                    (Some(p), Some(l)) => format!("{p:.0} W of {l:.0} W"),
                    (Some(p), None) => format!("{p:.0} W"),
                    _ => unknown(),
                };
                let clocks = match (d.clock, d.memory_clock) {
                    (Some(c), Some(m)) => format!("{c} · {m} MHz"),
                    (Some(c), None) => format!("{c} MHz"),
                    _ => unknown(),
                };
                let mut lines = vec![
                    row(
                        "Temperature",
                        d.temperature.map_or_else(unknown, |c| format!("{c:.0} °C")),
                    ),
                    row("Power", power),
                    row("Clocks", clocks),
                    row("Fan", d.fan.map_or_else(unknown, percent)),
                    Line::Title("PROGRAMS"),
                ];
                for k in 0..PROGRAMS {
                    lines.push(match d.processes.get(k) {
                        Some((name, used)) => row(name, gib(*used)),
                        None if k == 0 => row("", "none listed".to_owned()),
                        None => row("", String::new()),
                    });
                }
                lines
            }
        }
    }
}

/// How long since boot: "3 d 4 h", "2 h 5 min", "12 min".
fn uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m} min"),
        (0, h) => format!("{h} h {m} min"),
        (d, h) => format!("{d} d {h} h"),
    }
}

/// `series`, oldest first, as columns in `frame`, each as high as its
/// share, over a faint ground.
fn graph(
    scene: &mut Scene,
    [f0, f1]: [Point; 2],
    series: &[Option<f32>],
    color: Rgba,
    ground: Rgba,
) {
    scene.push(RoundedRect {
        p0: f0,
        p1: f1,
        radii: [4.0; 4],
        color: ground,
    });
    let n = series.len().max(1) as f32;
    let step = (f1.x - f0.x) / n;
    let w = (step - 1.0).max(1.0).min(step);
    for (i, s) in series.iter().enumerate() {
        let Some(s) = s.map(|s| s.clamp(0.0, 1.0)).filter(|s| *s > 0.0) else {
            continue;
        };
        let x = f0.x + i as f32 * step;
        let h = (f1.y - f0.y) * s;
        scene.push(RoundedRect {
            p0: Point::new(x, f1.y - h),
            p1: Point::new(x + w, f1.y),
            radii: [0.0; 4],
            color: color.alpha(color.a as f32 / 255.0 * 0.8),
        });
    }
}

/// A bar for each core in `room`, on one line, or two where one would make
/// them thinner than `least`.
fn cores(
    scene: &mut Scene,
    [r0, r1]: [Point; 2],
    shares: &[f32],
    gap: f32,
    least: f32,
    t: &crate::theme::Theme,
    fade: f32,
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
    for (k, &s) in shares.iter().enumerate() {
        let (line, col) = (k / per, k % per);
        let x = r0.x + col as f32 * (w + gap);
        let y0 = r0.y + line as f32 * (line_h + gap);
        let y1 = y0 + line_h;
        scene.push(RoundedRect {
            p0: Point::new(x, y0),
            p1: Point::new(x + w, y1),
            radii: [w.min(2.0); 4],
            color: t.on_surface.alpha(0.07 * fade),
        });
        let s = s.clamp(0.0, 1.0);
        if s > 0.0 {
            let color = if s >= 0.9 { t.alert } else { t.primary };
            scene.push(RoundedRect {
                p0: Point::new(x, y1 - (y1 - y0) * s),
                p1: Point::new(x + w, y1),
                radii: [w.min(2.0); 4],
                color: color.alpha(fade),
            });
        }
    }
}
