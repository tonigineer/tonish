//! The system's and the GPU's figures, two widgets of one kind: on the bar,
//! the share in use of the CPU and the memory, or of the GPU and its
//! memory, each with a small picture or its name, a meter and its number,
//! as the settings choose; on their panels, the same large with a graph of
//! the last while, and what else there is to know, such as the cores, the
//! load, the clocks, the temperature, and the programs on the GPU and its
//! power limit.
//!
//! What they show comes from the thread in `sample.rs`, as a reading,
//! which the tests make up instead.

mod bar;
mod card;
mod gpus;
#[cfg(test)]
mod made_up;
mod meter;
mod power;
pub(crate) mod proc;
mod sample;

use std::cell::Cell;
use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Scene};

use super::{Fit, Pen, Pressed, Widget};
use crate::config::{self, Label, Meter};
use crate::fonts::Fonts;
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::units::percent;

pub use meter::Meters;
pub(crate) use sample::{GpuReading, SystemReading};

/// Which figures a widget shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The CPU and the memory: `system`.
    System,
    /// The GPU and its memory: `gpu`.
    Gpu,
}

/// How the bar shows each figure.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    label: Label,
    meter: Meter,
    values: bool,
    /// At the shipped text size.
    meter_length: f32,
    /// From 0 to 1.
    alert: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    kind: Kind,
    orientation: Orientation,
    /// Which of its two figures the bar shows: the CPU's or the GPU's use,
    /// and the memory's.
    shows: [bool; 2],
    look: Look,
    meters: Meters,
    /// The icons' box, which the pictures fill, and their line and one of
    /// the 24 units of their drawing there, which the meters are sized
    /// from, all before scaling.
    side: f32,
    line: f32,
    unit: f32,
    /// The readings its panel's graphs show, and how far apart they are.
    graph: usize,
    sample: Duration,
    /// The bar's text size, which the panel grows with, as the clock's.
    size: f32,
    /// How wide a figure's label and its number are at the bar's size,
    /// measured as the widget is made.
    label_w: [f32; 2],
    value_w: f32,
    /// What fitting the bar scales it by, and its length along the bar.
    k: f32,
    length: f32,
    /// The GPU's number, whose power limit its panel sets.
    device: usize,
    /// The power limit picked on the panel's track, which waits for Set,
    /// and whether the track is held, so that a drag picks too.
    pending: Cell<Option<f32>>,
    dragging: Cell<bool>,
}

/// What a press on the GPU panel's power limit lands on.
enum PowerHit {
    /// Its track, at this limit.
    Track(f32),
    Set,
    Cancel,
}

impl Stats {
    pub fn system(
        s: &config::SystemStats,
        symbols: &Symbols,
        meters: &Meters,
        fit: Fit,
        size: f32,
        fonts: &mut Fonts,
    ) -> Self {
        let look = Look {
            label: s.label,
            meter: s.meter,
            values: s.values,
            meter_length: s.meter_length,
            alert: s.alert / 100.0,
        };
        let shows = [s.cpu, s.memory];
        Self::new(
            Kind::System,
            shows,
            (look, symbols, meters),
            ((s.duration / s.sample).round(), s.sample),
            fit,
            size,
            fonts,
        )
    }

    pub fn gpu(
        g: &config::GpuStats,
        symbols: &Symbols,
        meters: &Meters,
        fit: Fit,
        size: f32,
        fonts: &mut Fonts,
    ) -> Self {
        let look = Look {
            label: g.label,
            meter: g.meter,
            values: g.values,
            meter_length: g.meter_length,
            alert: g.alert / 100.0,
        };
        let shows = [g.usage, g.memory];
        let device = g.device as usize;
        let gpu = Self::new(
            Kind::Gpu,
            shows,
            (look, symbols, meters),
            ((g.duration / g.sample).round(), g.sample),
            fit,
            size,
            fonts,
        );
        Self { device, ..gpu }
    }

    /// What a press at `at` on the panel whose top left is `p0` lands on of
    /// the power limit, on a GPU whose limit may be set and is not being
    /// set: the buttons while a limit waits, or the track.
    fn power_hit(&self, at: Point, p0: Point) -> Option<PowerHit> {
        if self.kind != Kind::Gpu {
            return None;
        }
        let power::State::Ready {
            limits,
            setting: None,
            ..
        } = power::state(self.device)
        else {
            return None;
        };
        let inside = |[a, b]: [Point; 2], slack: f32| {
            (a.x - slack..=b.x + slack).contains(&at.x)
                && (a.y - slack..=b.y + slack).contains(&at.y)
        };
        let waiting = (self.pending.get()).is_some_and(|p| (p - limits.limit).abs() >= 1.0);
        if waiting {
            let [cancel, set] = self.power_buttons(p0);
            if inside(set, 0.0) {
                return Some(PowerHit::Set);
            }
            if inside(cancel, 0.0) {
                return Some(PowerHit::Cancel);
            }
        }
        let track = self.power_track(p0);
        inside(track, self.grown(8.0)).then(|| PowerHit::Track(self.power_at(p0, at.x, &limits)))
    }

    /// While the track is held, the limit under the pointer `at` on the
    /// panel whose top left is `p0`.
    fn drag_power(&self, at: Point, p0: Point) {
        if !self.dragging.get() {
            return;
        }
        if let power::State::Ready { limits, .. } = power::state(self.device) {
            self.pending.set(Some(self.power_at(p0, at.x, &limits)));
        }
    }

    fn new(
        kind: Kind,
        shows: [bool; 2],
        (look, symbols, meters): (Look, &Symbols, &Meters),
        (graph, sample): (f32, f32),
        fit: Fit,
        size: f32,
        fonts: &mut Fonts,
    ) -> Self {
        let mut out = Self {
            kind,
            orientation: fit.orientation,
            shows,
            look,
            meters: meters.clone(),
            side: symbols.side,
            line: symbols.line(symbols.side),
            unit: symbols.unit(symbols.side),
            graph: graph as usize,
            sample: Duration::from_secs_f32(sample),
            size,
            label_w: [0.0; 2],
            value_w: 0.0,
            k: 1.0,
            length: 0.0,
            device: 0,
            pending: Cell::new(None),
            dragging: Cell::new(false),
        };
        out.measure(fit, fonts);
        out
    }

    /// The figures' labels on the bar, as `show` names them too.
    fn labels(&self) -> [&'static str; 2] {
        match self.kind {
            Kind::System => ["CPU", "MEM"],
            Kind::Gpu => ["GPU", "VRAM"],
        }
    }

    /// The figures' pictures, on the bar, the panel and the hover.
    fn symbols(&self) -> [Symbol; 2] {
        match self.kind {
            Kind::System => [Symbol::Cpu, Symbol::Memory],
            Kind::Gpu => [Symbol::Gpu, Symbol::Memory],
        }
    }

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// The latest reading of its kind, with the last `history` of them for
    /// the graphs.
    fn reading(&self, history: usize) -> Reading {
        match self.kind {
            Kind::System => Reading::System(sample::system(history)),
            Kind::Gpu => Reading::Gpu(sample::gpu(history)),
        }
    }

    /// How many readings at its pace make the minute a hover's columns
    /// show, and two at the least, which columns need.
    fn minute(&self) -> usize {
        (60.0 / self.sample.as_secs_f32()).round().max(2.0) as usize
    }

    /// The hover of `r`, a reading with the last minute's history.
    pub(crate) fn hover_of(&self, r: Reading) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        use crate::units::gib_of;
        // In the bar's colours: the accent, the second for memory, and the
        // alert colour from the settings' share on.
        let tone = |share: f32, base: Tone| {
            if share >= self.look.alert {
                Tone::Alert
            } else {
                base
            }
        };
        let [label, _] = self.labels();
        let [symbol, _] = self.symbols();
        let lead = |share: f32| {
            super::Hover::lead(
                Mark::Symbol(symbol),
                tone(share, Tone::Accent),
                label,
                percent(share),
            )
        };
        let firsts = |history: &[Option<(f32, f32)>]| -> Vec<Option<f32>> {
            history.iter().map(|h| h.map(|(first, _)| first)).collect()
        };
        match r {
            Reading::System(r) => {
                if !r.read {
                    return Some(super::Hover::lead(
                        Mark::Symbol(symbol),
                        Tone::Faint,
                        label,
                        "reading…",
                    ));
                }
                let [a, b, c] = r.load;
                let m = &r.memory;
                Some(
                    lead(r.cpu)
                        .trend(firsts(&r.history), r.taken, percent)
                        .fact(
                            Mark::Symbol(Symbol::Memory),
                            tone(m.share(), Tone::Second),
                            "Memory",
                            gib_of(m.used(), m.total),
                        )
                        .fact(
                            Mark::Dot,
                            Tone::Faint,
                            "Load",
                            format!("{a:.2} · {b:.2} · {c:.2}"),
                        ),
                )
            }
            Reading::Gpu(r) => {
                let f = r.figures?;
                let d = &f.details;
                let memory = share(f.used, f.total);
                let trend = firsts(&r.history);
                let mut h = lead(f.usage).trend(trend, r.taken, percent).fact(
                    Mark::Symbol(Symbol::Memory),
                    tone(memory, Tone::Second),
                    "VRAM",
                    gib_of(f.used, f.total),
                );
                if let Some(t) = d.temperature {
                    let hot = if t >= 80.0 {
                        Tone::Bad
                    } else if t >= 65.0 {
                        Tone::Alert
                    } else {
                        Tone::Good
                    };
                    h = h.fact(
                        Mark::Symbol(Symbol::Thermometer),
                        hot,
                        "Temperature",
                        format!("{t:.0} °C"),
                    );
                }
                if let (Some(p), Some(l)) = (d.power, d.limit) {
                    h = h.fact(
                        Mark::Symbol(Symbol::Bolt),
                        Tone::Alert,
                        "Power",
                        format!("{p:.0} / {l:.0} W"),
                    );
                }
                Some(h)
            }
        }
    }

    /// The two shares the bar shows, from 0 to 1, or none before there
    /// are any.
    fn shares(&self) -> Option<[f32; 2]> {
        Self::shares_of(&self.reading(0))
    }

    /// Made-up readings `t` seconds in, for the tests: its own kind's, with
    /// as many readings as its graphs show, as far apart.
    #[cfg(test)]
    pub(crate) fn made_up(&self, t: f32) -> Reading {
        let apart = self.sample.as_secs_f32();
        // Read as often as the settings say, as a reading would be.
        let t = (t / apart).floor() * apart;
        match self.kind {
            Kind::System => Reading::System(SystemReading::made_up(t, self.graph, apart)),
            Kind::Gpu => Reading::Gpu(GpuReading::made_up(t, self.graph, apart)),
        }
    }

    /// The shares the bar shows in `r`.
    pub(crate) fn shares_of(r: &Reading) -> Option<[f32; 2]> {
        match r {
            Reading::System(s) => s.read.then_some([s.cpu, s.memory.share()]),
            Reading::Gpu(g) => g
                .figures
                .as_ref()
                .map(|f| [f.usage, share(f.used, f.total)]),
        }
    }
}

/// A widget's reading, of either kind.
pub(crate) enum Reading {
    System(SystemReading),
    Gpu(GpuReading),
}

/// `used` of `total`, from 0 to 1.
fn share(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        used as f32 / total as f32
    }
}

/// The GPU's name, as its readings have it while a widget on a bar follows
/// them, and none otherwise.
pub(crate) fn gpu_name() -> Option<String> {
    sample::gpu(0).figures.map(|f| f.name)
}

/// Has the readings follow `system` and `gpu`, the settings of the first
/// bars that hold each widget, or rest for none.
pub fn follow(system: Option<&config::SystemStats>, gpu: Option<&config::GpuStats>) {
    sample::follow(system, gpu);
}

impl Widget for Stats {
    fn name(&self) -> &'static str {
        match self.kind {
            Kind::System => "system",
            Kind::Gpu => "gpu",
        }
    }

    fn length(&self) -> f32 {
        self.length
    }

    fn draw(&self, scene: &mut Scene, center: Point, pen: &mut Pen) {
        self.draw_bar(scene, center, pen, self.shares());
    }

    fn show(&self, _now: &Zoned) -> String {
        let [a, b] = self.labels();
        match self.shares() {
            Some([x, y]) => format!(
                "{} {} {} {}",
                a.to_lowercase(),
                percent(x),
                b.to_lowercase(),
                percent(y)
            ),
            None if self.kind == Kind::Gpu && sample::gpu(0).tried => "no figures".into(),
            None => "reading".into(),
        }
    }

    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = crate::widgets::sheet::BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        self.hover_of(self.reading(self.minute()))
    }

    /// A press on the GPU's power limit's track picks a limit there, and
    /// holds the track for a drag; only Set sets it.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2]) -> Pressed {
        match self.power_hit(at, p0) {
            Some(PowerHit::Track(watts)) => {
                self.pending.set(Some(watts));
                self.dragging.set(true);
                Pressed::Redraw
            }
            Some(PowerHit::Set) => {
                if let Some(watts) = self.pending.take() {
                    power::set(self.device, watts);
                }
                Pressed::Redraw
            }
            Some(PowerHit::Cancel) => {
                self.pending.set(None);
                Pressed::Redraw
            }
            None => Pressed::Nothing,
        }
    }

    fn release_panel(&self) {
        self.dragging.set(false);
    }

    fn pressable(&self, at: Point, [p0, _]: [Point; 2]) -> bool {
        self.power_hit(at, p0).is_some()
    }

    fn panel_closed(&self) {
        self.pending.set(None);
        self.dragging.set(false);
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        if let Some(at) = pointer {
            self.drag_power(at, rect[0]);
        }
        sample::want_details(self.kind == Kind::Gpu);
        let reading = self.reading(self.graph);
        self.draw_card(scene, rect, fade, pen, &reading, pointer);
    }

    /// For the graphs' lit column.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// At every reading.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        Some(self.sample)
    }
}

#[cfg(test)]
mod tests;

/// tonish's own reader of its GPU use, while the About page shows it.
static OWN: std::sync::Mutex<Option<gpus::Own>> = std::sync::Mutex::new(None);

/// tonish's own share of the GPU, from 0 to 1, and its bytes there; none
/// where nothing counts them. The first call loads NVML, where there is
/// one.
pub(crate) fn own_gpu() -> Option<(f32, u64)> {
    let mut own = crate::sync::lock(&OWN);
    own.get_or_insert_with(gpus::Own::open).read()
}

/// Lets go of what [`own_gpu`] opened, and of the memory it took.
pub(crate) fn release_own() {
    if crate::sync::lock(&OWN).take().is_some() {
        engine::trim();
    }
}
