//! The system's, the GPU's and the disks' figures, three widgets of one
//! kind: on the bar, two shares, of the CPU and the memory in use, of the
//! GPU and its memory, or of the fullest filesystem's space and of the time
//! the busiest drive was busy, each with a small picture or its name, a
//! meter and its number, as the settings choose; on their panels, the same
//! large with a graph of the last while, and what else there is to know,
//! such as the cores, the load, the clocks, the temperature, the programs on
//! the GPU and its power limit, and each drive with its filesystems, which
//! a press opens a chart of what it holds, and behind the disks' Activity
//! the programs that read and write the most.
//!
//! What they show comes from the thread in `sample.rs`, as a reading,
//! which the tests make up instead, and what a drive holds from the one in
//! `count.rs`.

mod bar;
mod card;
mod chart;
mod count;
mod disks;
mod gpus;
#[cfg(test)]
mod made_up;
mod meter;
mod pages;
mod power;
pub(crate) mod proc;
mod programs;
mod sample;

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Point, Scene};

use super::graph::{self, End, Zoom};
use super::sheet::{Turning, clip, inside, pair_graph};
use super::{Fit, Pen, Pressed, Widget};
use crate::config::{self, Label, Meter};
use crate::fonts::Fonts;
use crate::icons::symbols::{Symbol, Symbols};
use crate::panel::Orientation;
use crate::units::percent;

pub use meter::Meters;
pub(crate) use sample::{DisksReading, GpuReading, SystemReading};

/// The disks widget's name, in the settings and in messages.
pub(crate) const DISKS: &str = "disks";

/// Which figures a widget shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The CPU and the memory: `system`.
    System,
    /// The GPU and its memory: `gpu`.
    Gpu,
    /// The fullest filesystem's space and the busiest drive's activity:
    /// `disks`.
    Disks,
}

impl Kind {
    /// In the settings and in messages.
    fn name(self) -> &'static str {
        match self {
            Kind::System => "system",
            Kind::Gpu => "gpu",
            Kind::Disks => DISKS,
        }
    }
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
    /// or the space, and the memory's or the activity.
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
    /// Whether its panel shows, while which it is drawn as often as its
    /// graph slides, and only at each reading otherwise.
    shown: Cell<bool>,
    /// The panel's graph's.
    zoom: RefCell<Zoom>,
    /// The disks' page before, while the one turned to slides in.
    turned: Turning<pages::Page>,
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

    pub fn disks(
        d: &config::DiskStats,
        symbols: &Symbols,
        meters: &Meters,
        fit: Fit,
        size: f32,
        fonts: &mut Fonts,
    ) -> Self {
        let look = Look {
            label: d.label,
            meter: d.meter,
            values: d.values,
            meter_length: d.meter_length,
            alert: d.alert / 100.0,
        };
        Self::new(
            Kind::Disks,
            [d.space, d.activity],
            (look, symbols, meters),
            ((d.duration / d.sample).round(), d.sample),
            fit,
            size,
            fonts,
        )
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
            shown: Cell::new(false),
            zoom: RefCell::new(Zoom::new(kind.name(), graph as usize, sample, sample::KEPT)),
            turned: Turning::new(),
        };
        out.measure(fit, fonts);
        out
    }

    /// The figures' labels on the bar, as `show` names them too.
    fn labels(&self) -> [&'static str; 2] {
        match self.kind {
            Kind::System => ["CPU", "MEM"],
            Kind::Gpu => ["GPU", "VRAM"],
            Kind::Disks => ["DISK", "I/O"],
        }
    }

    /// The figures' pictures, on the bar, the panel and the hover.
    fn symbols(&self) -> [Symbol; 2] {
        match self.kind {
            Kind::System => [Symbol::Cpu, Symbol::Memory],
            Kind::Gpu => [Symbol::Gpu, Symbol::Memory],
            Kind::Disks => [Symbol::Drive, Symbol::Activity],
        }
    }

    /// `v` from the panel's layout at the shipped size, at the bar's.
    fn grown(&self, v: f32) -> f32 {
        super::grown(self.size, v)
    }

    /// The latest reading of its kind, with the last `history` of them for
    /// the graphs.
    fn reading(&self, history: usize) -> Reading {
        self.reading_to(history, End::Behind(0))
    }

    /// The latest reading of its kind, with the `history` of them that end
    /// at `end`, for its panel's graph.
    fn reading_to(&self, history: usize, end: End) -> Reading {
        match self.kind {
            Kind::System => Reading::System(sample::system(history, end)),
            Kind::Gpu => Reading::Gpu(sample::gpu(history, end)),
            Kind::Disks => Reading::Disks(sample::disks(history, end)),
        }
    }

    /// Its panel's graph's frame, on the panel whose top left corner is
    /// `p0`.
    fn graph_frame(&self, p0: Point) -> [Point; 2] {
        pair_graph(p0, self.size)
    }

    /// Whether `at` is on its graph's Live button, which shows while the
    /// graph doesn't follow now, on the panel whose top left corner is `p0`.
    fn on_live(&self, at: Point, p0: Point) -> bool {
        !self.zoom.borrow().following()
            && inside(graph::live_button(self.graph_frame(p0), self.size), at)
    }

    /// How many readings at its pace make the minute a hover's columns
    /// show, and two at the least, which columns need.
    fn minute(&self) -> usize {
        (60.0 / self.sample.as_secs_f32()).round().max(2.0) as usize
    }

    /// The hover of `r`, a reading with the last minute's history.
    pub(crate) fn hover_of(&self, r: Reading) -> Option<super::Hover> {
        use super::hover::{Mark, Tone};
        use crate::units::{binary_of, short};
        // In the bar's colours: the accent, the second for memory, and the
        // alert colour from the settings' share on.
        let tone = |share: f32, base: Tone| {
            if share >= self.look.alert {
                Tone::Alert
            } else {
                base
            }
        };
        // How full something is that may fill, as the panel's facts say it.
        let filling = |share: f32| match share {
            s if s >= 1.0 => Tone::Bad,
            s if s >= self.look.alert => Tone::Alert,
            _ => Tone::Good,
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
                            binary_of(m.used(), m.total),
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
                    binary_of(f.used, f.total),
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
            Reading::Disks(r) => {
                let Some(fullest) = r.fullest().filter(|_| r.read) else {
                    let said = if no_disks(&r) {
                        "no disks"
                    } else {
                        "reading…"
                    };
                    return Some(super::Hover::lead(
                        Mark::Symbol(symbol),
                        Tone::Faint,
                        label,
                        said,
                    ));
                };
                // No trend under the lead: space hardly moves in a minute,
                // and its columns would be a flat line.
                let space = fullest.space.share();
                let busy = r.busiest();
                let read: f32 = r.drives.iter().map(|d| d.read).sum();
                let written: f32 = r.drives.iter().map(|d| d.written).sum();
                let mut h = super::Hover::lead(
                    Mark::Symbol(symbol),
                    tone(space, Tone::Accent),
                    &fullest.point,
                    percent(space),
                )
                .fact(
                    Mark::Symbol(Symbol::Activity),
                    tone(busy, Tone::Second),
                    "Activity",
                    percent(busy),
                )
                // In four characters each, as the bar writes a rate: the
                // hover keeps the width it opened with, and words that grow
                // from "0 B/s" to "120 MB/s" would run into the label.
                .fact(
                    Mark::Dot,
                    Tone::Second,
                    "Read · write",
                    format!("{} · {}/s", short(read), short(written)),
                );
                let mut others: Vec<_> = (r.filesystems.iter())
                    .filter(|f| f.point != fullest.point)
                    .collect();
                others.sort_by(|a, b| b.space.share().total_cmp(&a.space.share()));
                for f in others {
                    let share = f.space.share();
                    h = h.fact(Mark::Dot, filling(share), &f.point, percent(share));
                }
                let hottest = (r.drives.iter())
                    .filter_map(|d| Some((d.temperature?, d.limit)))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((t, limit)) = hottest {
                    h = h.fact(
                        Mark::Symbol(Symbol::Thermometer),
                        filling(heat(t, limit)),
                        "Hottest",
                        format!("{t:.0} °C"),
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
            Kind::Disks => Reading::Disks(DisksReading::made_up(t, self.graph, apart)),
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
            Reading::Disks(d) => (d.fullest())
                .filter(|_| d.read)
                .map(|f| [f.space.share(), d.busiest()]),
        }
    }
}

/// A widget's reading, of any kind.
pub(crate) enum Reading {
    System(SystemReading),
    Gpu(GpuReading),
    Disks(DisksReading),
}

/// How hot a drive at `t` °C is, as a share of the heat it warns from,
/// `limit`, or where it gives none, of [`WARM`].
fn heat(t: f32, limit: Option<f32>) -> f32 {
    t / limit.unwrap_or(WARM)
}

/// The heat a drive's temperature is measured against where the drive
/// gives no limit of its own, in °C.
const WARM: f32 = 70.0;

/// `used` of `total`, from 0 to 1.
fn share(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        used as f32 / total as f32
    }
}

/// Whether `r` was read and found no filesystem on a drive.
fn no_disks(r: &DisksReading) -> bool {
    r.tried && r.filesystems.is_empty()
}

/// The GPU's name, as its readings have it while the widget, on a bar or
/// in a card that shows its panel, follows them, and none otherwise.
pub(crate) fn gpu_name() -> Option<String> {
    sample::gpu(0, End::Behind(0)).figures.map(|f| f.name)
}

/// Has the readings follow `system`, `gpu` and `disks`, the settings of the
/// first bar that holds each widget, or else of the monitor a card shows its
/// panel on, or rest for none.
pub fn follow(
    system: Option<&config::SystemStats>,
    gpu: Option<&config::GpuStats>,
    disks: Option<&config::DiskStats>,
) {
    sample::follow(system, gpu, disks);
}

/// Whether the drives or the filesystems listed, or the lines of what a
/// drive holds, changed since this was last asked, which the disks' open
/// panel grows or shrinks with.
pub(crate) fn disks_changed() -> bool {
    // Both asked, so that neither change waits for the next.
    let listed = sample::disks_changed();
    let counted = count::changed();
    listed || counted
}

impl Widget for Stats {
    fn name(&self) -> &'static str {
        self.kind.name()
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
            None if self.kind == Kind::Gpu && sample::gpu(0, End::Behind(0)).tried => {
                "no figures".into()
            }
            None if self.kind == Kind::Disks && no_disks(&sample::disks(0, End::Behind(0))) => {
                "no disks".into()
            }
            None => "reading".into(),
        }
    }

    fn panel_button(&self) -> (f32, f32) {
        let (x, y) = crate::widgets::sheet::PAIR_BUTTON;
        (self.grown(x), self.grown(y))
    }

    fn panel_size(&self) -> (f32, f32) {
        self.card_size()
    }

    fn hover(&self, _now: &Zoned) -> Option<super::Hover> {
        self.hover_of(self.reading(self.minute()))
    }

    /// A press on the graph's Live button has it follow now again. One on
    /// the GPU's power limit's track picks a limit there, and holds the
    /// track for a drag; only Set sets it. One on a drive shows what it
    /// holds, and one on a folder there goes into it; one on the disks'
    /// Activity shows the programs that read and write the most.
    fn press_panel(&self, at: Point, [p0, _]: [Point; 2], button: engine::Button) -> Pressed {
        if button != engine::Button::Left {
            return Pressed::Nothing;
        }
        if self.on_live(at, p0) {
            self.zoom.borrow_mut().live();
            return Pressed::Redraw;
        }
        if let Some(hit) = (self.kind == Kind::Disks)
            .then(|| self.disks_hit(at, p0))
            .flatten()
        {
            let before = pages::Page::now();
            match hit {
                card::DisksHit::Drive(drive) => count::start(&drive),
                card::DisksHit::Programs => {
                    count::stop();
                    programs::show(true);
                }
                card::DisksHit::Back if matches!(before, pages::Page::Programs) => {
                    programs::show(false);
                }
                card::DisksHit::Back => count::back(),
                card::DisksHit::Enter(name) => count::enter(&name),
            }
            self.turned.start(before);
            return Pressed::Redraw;
        }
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
        self.on_live(at, p0)
            || self.power_hit(at, p0).is_some()
            || (self.kind == Kind::Disks && self.disks_hit(at, p0).is_some())
    }

    fn zoom_panel(&self, at: Point, [p0, _]: [Point; 2], notches: f32) -> bool {
        let over = inside(self.graph_frame(p0), at);
        if over {
            self.zoom.borrow_mut().wheel(notches, at.x);
        }
        over
    }

    fn panel_moving(&self) -> bool {
        self.zoom.borrow().moving() || self.turned.turns()
    }

    /// The disks' panel opens on the drives again, and what a drive holds
    /// is let go of.
    fn panel_closed(&self) {
        self.pending.set(None);
        self.dragging.set(false);
        self.shown.set(false);
        self.zoom.borrow_mut().reset();
        if self.kind == Kind::Disks {
            count::stop();
            programs::show(false);
            self.turned.end();
        }
    }

    /// The disks', so that what a drive holds grows or shrinks with the card
    /// as one page turns to the other.
    fn draws_resize(&self) -> bool {
        self.kind == Kind::Disks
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
        sample::want_details(self.kind);
        self.shown.set(true);
        // The reading sliding out of the graph too, as the newest slides in.
        let window = self.zoom.borrow_mut().window(Instant::now());
        let reading = self.reading_to(window.places + 1, window.end);
        // As the disks' card grows or shrinks, what it holds is cut to it.
        let before = (self.kind == Kind::Disks).then(|| {
            let fade = [0.0, 0.0, 0.0, self.grown(14.0)];
            clip(scene, rect, fade)
        });
        self.draw_card(scene, rect, fade, pen, (&reading, window), pointer);
        if let Some(before) = before {
            scene.set_window(before);
        }
    }

    /// For the graphs' lit column.
    fn follows_pointer(&self) -> bool {
        true
    }

    /// At every reading, and while its panel shows a graph that follows
    /// now, or a drive being counted, as often as its graph slides. A
    /// window zoomed into the past has its columns standing, so the panel
    /// is drawn at each reading then, as the bar is; its times step a
    /// reading's width at a time rather than glide.
    fn next_change(&self, _now: &Zoned) -> Option<Duration> {
        let counting = self.kind == Kind::Disks && count::counting();
        let sliding = self.shown.get() && (self.zoom.borrow().following() || counting);
        Some(if sliding {
            crate::widgets::graph::SLIDE_EVERY
        } else {
            self.sample
        })
    }
}

#[cfg(test)]
mod tests;
