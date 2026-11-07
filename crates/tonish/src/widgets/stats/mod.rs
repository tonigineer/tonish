//! The system's and the GPU's figures, two widgets of one kind: on the bar,
//! the share in use of the CPU and the memory, or of the GPU and its
//! memory, each with a small picture or its name, a meter and its number,
//! as the settings choose; on their panels, the same large with a graph of
//! the last while, and what else there is to know, such as the cores, the
//! load, the network's rates, the clocks, the temperature and the programs
//! on the GPU.
//!
//! What they show comes from the thread in `sample.rs`, as a reading,
//! which the settings' demos make up instead.

mod bar;
mod card;
mod gpus;
mod made_up;
mod proc;
mod sample;

use std::time::Duration;

use jiff::Zoned;
use renderer::{Point, Scene};

use super::glyphs::Glyph;
use super::{Fit, Pen, Widget};
use crate::config::{self, Label, Meter};
use crate::fonts::Fonts;
use crate::panel::Orientation;
use crate::units::percent;

pub(crate) use gpus::{Details, Figures};
pub(crate) use proc::Memory;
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
}

impl Stats {
    pub fn system(s: &config::SystemStats, fit: Fit, size: f32, fonts: &mut Fonts) -> Self {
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
            look,
            ((s.duration / s.sample).round(), s.sample),
            fit,
            size,
            fonts,
        )
    }

    pub fn gpu(g: &config::GpuStats, fit: Fit, size: f32, fonts: &mut Fonts) -> Self {
        let look = Look {
            label: g.label,
            meter: g.meter,
            values: g.values,
            meter_length: g.meter_length,
            alert: g.alert / 100.0,
        };
        let shows = [g.usage, g.memory];
        Self::new(
            Kind::Gpu,
            shows,
            look,
            ((g.duration / g.sample).round(), g.sample),
            fit,
            size,
            fonts,
        )
    }

    fn new(
        kind: Kind,
        shows: [bool; 2],
        look: Look,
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
            graph: graph as usize,
            sample: Duration::from_secs_f32(sample),
            size,
            label_w: [0.0; 2],
            value_w: 0.0,
            k: 1.0,
            length: 0.0,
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

    fn glyphs(&self) -> [Glyph; 2] {
        match self.kind {
            Kind::System => [Glyph::Cpu, Glyph::Memory],
            Kind::Gpu => [Glyph::Gpu, Glyph::Memory],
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

    /// The two shares the bar shows, from 0 to 1, or none before there
    /// are any.
    fn shares(&self) -> Option<[f32; 2]> {
        Self::shares_of(&self.reading(0))
    }

    /// The widget on the bar with `shares` rather than the readings: for
    /// the settings' demos, which make their figures up.
    pub(crate) fn draw_shares(
        &self,
        scene: &mut Scene,
        center: Point,
        pen: &mut Pen,
        shares: Option<[f32; 2]>,
    ) {
        self.draw_bar(scene, center, pen, shares);
    }

    /// Its panel as `system` or `gpu` has it, for the settings' demos.
    pub(crate) fn draw_card_reading(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        pen: &mut Pen,
        reading: Reading,
    ) {
        self.draw_card(scene, rect, fade, pen, &reading);
    }

    /// Made-up readings `t` seconds in, for the settings' demos: its own
    /// kind's, with as many readings as its graphs show, as far apart.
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

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    fn hover(&self, _now: &Zoned) -> Option<String> {
        match self.reading(0) {
            Reading::System(r) => Some(r.model).filter(|m| !m.is_empty()),
            Reading::Gpu(r) => r.figures.map(|f| f.name),
        }
    }

    fn draw_panel(
        &self,
        scene: &mut Scene,
        rect: [Point; 2],
        fade: f32,
        _pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        sample::want_details(self.kind == Kind::Gpu);
        self.draw_card(scene, rect, fade, pen, &self.reading(self.graph));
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
