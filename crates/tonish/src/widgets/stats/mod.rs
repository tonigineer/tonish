//! The system's and the GPU's figures, two widgets of one kind: on the bar,
//! the share in use of the CPU and the memory, or of the GPU and its
//! memory, each a number over a thin meter; on their panels, the same
//! large with a graph of the last while, and what else there is to know,
//! such as the cores, the load, the network's rates, the clocks, the
//! temperature and the programs on the GPU.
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

use super::{Fit, Pen, Widget};
use crate::config;
use crate::fonts::Fonts;
use crate::panel::Orientation;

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

#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    kind: Kind,
    orientation: Orientation,
    /// Which of its two figures the bar shows: the CPU's or the GPU's use,
    /// and the memory's.
    shows: [bool; 2],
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
        let shows = [s.cpu, s.memory];
        Self::new(Kind::System, shows, (s.graph, s.sample), fit, size, fonts)
    }

    pub fn gpu(g: &config::GpuStats, fit: Fit, size: f32, fonts: &mut Fonts) -> Self {
        let shows = [g.usage, g.memory];
        Self::new(Kind::Gpu, shows, (g.graph, g.sample), fit, size, fonts)
    }

    fn new(
        kind: Kind,
        shows: [bool; 2],
        (graph, sample): (f32, f32),
        fit: Fit,
        size: f32,
        fonts: &mut Fonts,
    ) -> Self {
        let mut out = Self {
            kind,
            orientation: fit.orientation,
            shows,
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

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        v * self.size / super::clock::SHIPPED
    }

    /// The two shares the bar shows, from 0 to 1, or none before there
    /// are any.
    fn shares(&self) -> Option<[f32; 2]> {
        match self.kind {
            Kind::System => {
                let r = sample::system(0);
                r.read.then_some([r.cpu, r.memory.share()])
            }
            Kind::Gpu => sample::gpu(0)
                .figures
                .map(|f| [f.usage, share(f.used, f.total)]),
        }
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

    /// Its panel's size, as the settings' demos ask it with a reading of
    /// their own; the same for every reading, so that the panel keeps its
    /// size as figures come and go.
    pub(crate) fn panel_size_of(&self, _r: &Reading) -> (f32, f32) {
        self.card_size()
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
        match self.reading() {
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
        self.draw_card(scene, rect, fade, pen, &self.reading());
    }

    /// At every reading.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        Some(self.sample)
    }
}

impl Stats {
    fn reading(&self) -> Reading {
        match self.kind {
            Kind::System => Reading::System(sample::system(self.graph)),
            Kind::Gpu => Reading::Gpu(sample::gpu(self.graph)),
        }
    }
}

/// A share as the bar shows it: "7%".
pub(crate) fn percent(share: f32) -> String {
    format!("{:.0}%", (share * 100.0).clamp(0.0, 100.0))
}

/// Bytes as the panel shows them: "10.8 GiB".
pub(crate) fn gib(bytes: u64) -> String {
    let g = bytes as f64 / (1u64 << 30) as f64;
    if g >= 100.0 {
        format!("{g:.0} GiB")
    } else if g >= 1.0 {
        format!("{g:.1} GiB")
    } else {
        format!("{:.0} MiB", bytes as f64 / (1u64 << 20) as f64)
    }
}

#[cfg(test)]
mod tests;
