use std::path::PathBuf;
use std::sync::Arc;

use renderer::{Point, Rgba, Shape};

use super::*;
use crate::config::{Config, MeterStyle};
use crate::icons::badge;
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, INK, drawn};
use crate::testing::with_pen;
use crate::theme::Theme;
use crate::widgets::graph::{Span, View};
use crate::widgets::meter::{RING_PICTURE, RING_ROOM, across};

fn system(fit: Fit) -> Stats {
    system_of(&Config::default(), fit, 13.0)
}

fn gpu(fit: Fit) -> Stats {
    gpu_of(&Config::default(), fit, 13.0)
}

/// With `c`'s icons, at the text size `size`.
fn system_of(c: &Config, fit: Fit, size: f32) -> Stats {
    let (symbols, meters) = (Symbols::from_config(c), Meters::from_config(&c.widgets));
    with_pen(|pen| Stats::system(&c.system, &symbols, &meters, fit, size, pen.fonts))
}

fn gpu_of(c: &Config, fit: Fit, size: f32) -> Stats {
    let (symbols, meters) = (Symbols::from_config(c), Meters::from_config(&c.widgets));
    with_pen(|pen| Stats::gpu(&c.gpu, &symbols, &meters, fit, size, pen.fonts))
}

fn disks(fit: Fit) -> Stats {
    disks_of(&Config::default(), fit, 13.0)
}

fn disks_of(c: &Config, fit: Fit, size: f32) -> Stats {
    let (symbols, meters) = (Symbols::from_config(c), Meters::from_config(&c.widgets));
    with_pen(|pen| Stats::disks(&c.disks, &symbols, &meters, fit, size, pen.fonts))
}

/// Every shape `draw` pushes, inside `[p0, p1]` to within half a pixel.
fn drawn_inside(draw: impl FnOnce(&mut Scene), [p0, p1]: [Point; 2]) -> usize {
    let mut scene = Scene::new();
    draw(&mut scene);
    for s in &scene.shapes {
        let [a, b] = s.bounds();
        let inside =
            a.x >= p0.x - 0.5 && a.y >= p0.y - 0.5 && b.x <= p1.x + 0.5 && b.y <= p1.y + 0.5;
        assert!(inside, "{a:?} {b:?} outside {p0:?} {p1:?}");
    }
    scene.shapes.len()
}

/// Every look a meter can take, Ring last, so that the tests of a meter's
/// own room can leave it out: a ring has none.
const STYLES: [MeterStyle; 5] = [
    MeterStyle::Slim,
    MeterStyle::Rail,
    MeterStyle::Duotone,
    MeterStyle::Broken,
    MeterStyle::Ring,
];

/// The widgets with each way the bar can show their figures.
fn every_look(fit: Fit) -> Vec<Stats> {
    let mut all = Vec::new();
    for label in [Label::Icon, Label::Text, Label::None] {
        for meter in [Meter::Beside, Meter::Under, Meter::Upright, Meter::None] {
            for values in [true, false] {
                for style in STYLES {
                    let mut c = Config::default();
                    (c.system.label, c.system.meter, c.system.values) = (label, meter, values);
                    (c.gpu.label, c.gpu.meter, c.gpu.values) = (label, meter, values);
                    (c.disks.label, c.disks.meter, c.disks.values) = (label, meter, values);
                    c.gpu.meter_length = 60.0;
                    c.widgets.meter_style = style;
                    all.push(system_of(&c, fit, 13.0));
                    all.push(gpu_of(&c, fit, 13.0));
                    all.push(disks_of(&c, fit, 13.0));
                }
            }
        }
    }
    all
}

/// The bar's scene of `stats` round (100, 20), and the icons on it.
fn bar_of(stats: &Stats, shares: Option<[f32; 2]>) -> (Scene, Vec<Drawn>) {
    with_pen(|pen| {
        drawn(|| {
            let mut scene = Scene::new();
            stats.draw_bar(&mut scene, Point::new(100.0, 20.0), pen, shares);
            scene
        })
    })
}

/// Each shape's box and colour, to tell two scenes apart.
fn looks(scene: &Scene) -> Vec<([Point; 2], Rgba)> {
    scene
        .shapes
        .iter()
        .map(|s| (s.bounds(), s.color()))
        .collect()
}

/// The shapes that are neither text nor a picture: the meters.
fn meters(scene: &Scene) -> Vec<&dyn Shape> {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_none() && s.pixels().is_none())
        .map(|s| &**s)
        .collect()
}

/// The box round `shapes`.
fn extent(shapes: &[&dyn Shape]) -> [Point; 2] {
    let (mut p0, mut p1) = (
        Point::new(f32::MAX, f32::MAX),
        Point::new(f32::MIN, f32::MIN),
    );
    for [a, b] in shapes.iter().map(|s| s.bounds()) {
        (p0.x, p0.y, p1.x, p1.y) = (p0.x.min(a.x), p0.y.min(a.y), p1.x.max(b.x), p1.y.max(b.y));
    }
    [p0, p1]
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// The CPU alone on a bar thick enough for it, with neither a label nor,
/// unless `values`, a number, and its meter in `style` where `meter` puts
/// it; and the line of its icons.
fn meter_only(style: MeterStyle, meter: Meter, values: bool) -> (Stats, f32) {
    let mut c = Config::default();
    c.widgets.meter_style = style;
    (c.system.memory, c.system.label) = (false, Label::None);
    (c.system.meter, c.system.values) = (meter, values);
    let stats = system_of(&c, Fit::new(Orientation::Horizontal, 40.0), 13.0);
    assert_eq!(stats.k, 1.0, "unscaled");
    let symbols = Symbols::from_config(&c);
    (stats, symbols.line(symbols.side))
}

#[test]
fn the_bar_shows_each_figure_inside_its_length_every_way_on_either_edge() {
    let center = Point::new(500.0, 22.0);
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let fit = Fit::new(orientation, 40.0);
        for stats in every_look(fit) {
            let half = stats.length() / 2.0;
            let room = match orientation {
                Orientation::Horizontal => [
                    Point::new(center.x - half, center.y - 20.0),
                    Point::new(center.x + half, center.y + 20.0),
                ],
                Orientation::Vertical => [
                    Point::new(center.x - 20.0, center.y - half),
                    Point::new(center.x + 20.0, center.y + half),
                ],
            };
            for shares in [Some([0.42, 0.95]), Some([0.0, 1.0]), None] {
                let n = drawn_inside(
                    |scene| with_pen(|pen| stats.draw_bar(scene, center, pen, shares)),
                    room,
                );
                // With nothing else to show, its mark alone, an icon.
                assert!(n >= 1, "{orientation:?}: {n} shapes");
            }
        }
    }
}

#[test]
fn a_bar_with_neither_figure_still_shows_its_mark() {
    let mut c = Config::default();
    (c.system.cpu, c.system.memory) = (false, false);
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let none = system_of(&c, fit, 13.0);
    let both = system(fit);
    assert!(none.length() > 0.0 && none.length() < both.length());
    let center = Point::new(100.0, 22.0);
    let mut scene = Scene::new();
    with_pen(|pen| none.draw_bar(&mut scene, center, pen, Some([0.5, 0.5])));
    let mut mark = Scene::new();
    let white = Rgba::from_hex(0xffffff, 1.0);
    with_pen(|pen| pen.icon(&mut mark, Symbol::Cpu, center, 13.0, white));
    assert_eq!(scene.shapes.len(), mark.shapes.len(), "the mark alone");
    c.system.cpu = true;
    let one = system_of(&c, fit, 13.0);
    assert!(one.length() > none.length() && one.length() < both.length());
}

#[test]
fn each_panel_draws_inside_its_card_with_figures_or_without() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let no_gpu = Reading::Gpu(GpuReading {
        tried: true,
        ..GpuReading::default()
    });
    let no_disks = Reading::Disks(DisksReading {
        tried: true,
        ..DisksReading::default()
    });
    let cases = [
        (system(fit), system(fit).made_up(100.0)),
        (system(fit), Reading::System(SystemReading::default())),
        (gpu(fit), gpu(fit).made_up(100.0)),
        (gpu(fit), no_gpu),
        (disks(fit), disks(fit).made_up(100.0)),
        (disks(fit), Reading::Disks(DisksReading::default())),
        (disks(fit), no_disks),
    ];
    for (stats, reading) in cases {
        // The disks' panel is as tall as the reading's lines.
        if let Reading::Disks(r) = &reading {
            disks_reading(r.clone());
        }
        let (w, h) = stats.panel_size();
        let rect = [Point::new(50.0, 60.0), Point::new(50.0 + w, 60.0 + h)];
        // Zoomed into the past too, with its strip and its Live button.
        for window in [opening(&stats), past(&reading)] {
            let n = drawn_inside(
                |scene| {
                    with_pen(|pen| stats.draw_card(scene, rect, 1.0, pen, (&reading, window), None))
                },
                rect,
            );
            assert!(n >= 2);
        }
    }
}

/// The window `stats`'s panel opens with, which follows now.
fn opening(stats: &Stats) -> Span {
    stats.zoom.borrow_mut().window(Instant::now())
}

/// A window of 40 readings that ends 30 before the newest of `r`, the
/// strip from a tenth to a fifth of what is kept.
fn past(r: &Reading) -> Span {
    let taken = match r {
        Reading::System(s) => s.taken,
        Reading::Gpu(g) => g.taken,
        Reading::Disks(d) => d.taken,
    };
    Span {
        places: 40,
        end: End::At(taken.saturating_sub(30)),
        view: View {
            within: [0.1, 0.2],
            live: false,
            moved: true,
        },
    }
}

/// The system's panel on its card at the corner, drawn once as the shell
/// draws it, with a made-up reading 1000 s in, which tells its zoom how
/// many readings there are and where the graph's columns are.
fn system_panel() -> (Stats, [Point; 2]) {
    let stats = system(Fit::new(Orientation::Horizontal, 40.0));
    let (w, h) = stats.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    let window = opening(&stats);
    let reading = stats.made_up(1000.0);
    let mut scene = Scene::new();
    with_pen(|pen| stats.draw_card(&mut scene, rect, 1.0, pen, (&reading, window), None));
    (stats, rect)
}

/// The middle of `[p0, p1]`.
fn middle([p0, p1]: [Point; 2]) -> Point {
    Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
}

/// On the band above the graph, and on the line under it, the wheel
/// zooms nothing.
#[test]
fn the_wheel_over_the_graph_zooms_it_and_elsewhere_does_not() {
    let (stats, rect) = system_panel();
    let frame @ [f0, f1] = stats.graph_frame(rect[0]);
    let x = middle(frame).x;
    for at in [Point::new(x, f0.y - 10.0), Point::new(x, f1.y + 20.0)] {
        assert!(!stats.zoom_panel(at, rect, -1.0), "{at:?}");
        assert!(!stats.panel_moving());
    }
    assert!(stats.zoom_panel(middle(frame), rect, -1.0));
    assert!(stats.panel_moving(), "on its way to the narrower span");
    assert!(!stats.zoom.borrow().following(), "into the past");
    assert_eq!(stats.zoom.borrow_mut().rest().places, 44);
}

#[test]
fn a_press_on_live_follows_now_again() {
    let (stats, rect) = system_panel();
    let frame = stats.graph_frame(rect[0]);
    let live = middle(graph::live_button(frame, stats.size));
    assert!(!stats.pressable(live, rect), "none while it follows now");
    let left = engine::Button::Left;
    assert_eq!(stats.press_panel(live, rect, left), Pressed::Nothing);
    stats.zoom_panel(middle(frame), rect, -1.0);
    assert!(stats.pressable(live, rect));
    assert_eq!(stats.press_panel(live, rect, left), Pressed::Redraw);
    assert!(stats.zoom.borrow().following());
    let w = stats.zoom.borrow_mut().rest();
    assert_eq!((w.places, w.end), (44, End::Behind(0)), "at the same span");
}

/// Ten times a second while its graph follows now, so that its columns
/// glide; at each reading once it shows a window in the past, whose
/// columns stand; and at each reading with the panel shut.
#[test]
fn a_panel_zoomed_into_the_past_is_drawn_at_each_reading() {
    let (stats, rect) = system_panel();
    let now = jiff::Zoned::now();
    assert_eq!(stats.next_change(&now), Some(stats.sample), "shut");
    stats.shown.set(true);
    assert_eq!(stats.next_change(&now), Some(graph::SLIDE_EVERY));
    stats.zoom_panel(middle(stats.graph_frame(rect[0])), rect, -1.0);
    assert_eq!(stats.next_change(&now), Some(stats.sample), "in the past");
}

/// So that the panel opens at `duration`, following now.
#[test]
fn closing_the_panel_forgets_the_zoom() {
    let (stats, rect) = system_panel();
    let frame = stats.graph_frame(rect[0]);
    stats.zoom_panel(middle(frame), rect, -2.0);
    stats.panel_closed();
    assert!(!stats.panel_moving());
    let w = stats.zoom.borrow_mut().window(Instant::now());
    assert_eq!((w.places, w.end), (60, End::Behind(0)));
    assert!(w.view.live && !w.view.moved);
}

/// Between two readings, a graph that follows now slides its columns
/// along, and one in the past keeps them where they are.
#[test]
fn a_window_in_the_past_draws_its_columns_standing() {
    let stats = system(Fit::new(Orientation::Horizontal, 40.0));
    let (w, h) = stats.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    let theme = Theme::builtin();
    let hue = |c: Rgba| (c.r, c.g, c.b);
    let hues = [hue(theme.primary), hue(theme.secondary)];
    let columns = |window: Span, since: f32| {
        let reading = Reading::System(SystemReading {
            at: Some(Instant::now() - Duration::from_secs_f32(since)),
            ..SystemReading::made_up(100.0, 61, 1.0)
        });
        let mut scene = Scene::new();
        with_pen(|pen| stats.draw_card(&mut scene, rect, 1.0, pen, (&reading, window), None));
        let frame = stats.graph_frame(rect[0]);
        (scene.shapes.iter())
            .filter(|s| hues.contains(&hue(s.color())) && inside(frame, s.bounds()[0]))
            .map(|s| s.bounds())
            .collect::<Vec<_>>()
    };
    let following = Span {
        places: 60,
        end: End::Behind(0),
        view: View {
            within: [0.99, 1.0],
            live: true,
            moved: false,
        },
    };
    let standing = Span {
        end: End::At(71),
        view: View {
            within: [0.98, 0.99],
            live: false,
            moved: true,
        },
        ..following
    };
    assert!(!columns(following, 0.2).is_empty());
    assert_ne!(columns(following, 0.2), columns(following, 0.7), "sliding");
    assert_eq!(columns(standing, 0.2), columns(standing, 0.7), "standing");
}

#[test]
fn a_panel_grows_with_the_bar_s_text() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let c = Config::default();
    let small = system(fit);
    let large = system_of(&c, fit, 26.0);
    let (w, h) = small.panel_size();
    assert_eq!(large.panel_size(), (2.0 * w, 2.0 * h));
    let small = disks(fit);
    disks_reading(DisksReading::made_up(100.0, small.graph, 1.0));
    let (w, h) = small.panel_size();
    assert_eq!(disks_of(&c, fit, 26.0).panel_size(), (2.0 * w, 2.0 * h));
}

#[test]
fn the_bar_s_shares_come_from_a_reading_and_none_before_two() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let made = system(fit).made_up(3.0);
    let [cpu, memory] = Stats::shares_of(&made).unwrap();
    assert!((0.0..=1.0).contains(&cpu) && (0.0..=1.0).contains(&memory));
    let first = Reading::System(SystemReading::default());
    assert_eq!(Stats::shares_of(&first), None);
}

/// The CPU and the memory, each by its name, as the bar's marks show
/// them; before two readings, only that it reads.
#[test]
fn the_system_s_line_names_cpu_and_memory() {
    let stats = system(Fit::new(Orientation::Horizontal, 40.0));
    let r = SystemReading::made_up(100.0, stats.minute(), 1.0);
    let memory = crate::units::binary_of(r.memory.used(), r.memory.total);
    let cpu = percent(r.cpu);
    let line = stats.line_of(&Reading::System(r)).unwrap();
    assert_eq!(
        line.figures(),
        [("CPU", cpu.as_str()), ("Memory", memory.as_str())]
    );
    let unread = stats.line_of(&Reading::System(SystemReading::default()));
    assert_eq!(unread.unwrap().figures(), [("CPU", "reading…")]);
}

/// Headed by the system and the threads it runs, which `/proc/stat`
/// counts as its CPUs, over the CPU, the memory and the load; before two
/// readings, only that it reads, in every form.
#[test]
fn the_system_s_card_counts_its_threads_in_the_aside() {
    let stats = system(Fit::new(Orientation::Horizontal, 40.0));
    let r = SystemReading::made_up(100.0, stats.minute(), 1.0);
    let card = stats.card_of(&Reading::System(r.clone())).unwrap();
    assert_eq!(card.heading(), ("System", "16 threads"));
    let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["CPU", "Memory", "Load"]);
    let one = SystemReading {
        cores: vec![0.5],
        ..r
    };
    let card = stats.card_of(&Reading::System(one)).unwrap();
    assert_eq!(card.heading().1, "1 thread");
    let unread = Reading::System(SystemReading::default());
    for card in [stats.card_of(&unread), stats.pictures_of(&unread)] {
        let card = card.unwrap();
        assert_eq!(card.heading(), ("System", ""));
        assert_eq!(card.rows(), [("CPU", "reading…")]);
        assert_eq!(card.kinds(), ["row"]);
    }
}

/// Over a minute of readings at its pace, from the first where there are
/// fewer: meters of the CPU, with its minute under it, and of the memory;
/// and once the details have been read twice, the process that took the
/// most of the CPU, as a share of all of it, as the CPU is written.
#[test]
fn the_system_s_pictures_name_the_busiest_process_once_read() {
    let mut c = Config::default();
    c.system.sample = 2.0;
    let stats = system_of(&c, Fit::new(Orientation::Horizontal, 40.0), 13.0);
    assert_eq!(stats.minute(), 30);
    let r = SystemReading {
        busiest: Some(("strata-host".into(), 0.27)),
        ..SystemReading::made_up(100.0, 30, 2.0)
    };
    let (cpu, share) = (r.cpu, r.memory.share());
    let mut firsts: Vec<_> = r.history.iter().map(|h| h.map(|(cpu, _)| cpu)).collect();
    let taken = r.taken;
    let card = stats.pictures_of(&Reading::System(r.clone())).unwrap();
    assert_eq!(card.kinds(), ["meter", "minute", "meter", "row"]);
    assert_eq!(card.shares(), [cpu, share]);
    assert_eq!(card.rows()[2], ("Busiest", "strata-host · 27%"));
    assert_eq!(card.minute_shown(), Some((&firsts[..], taken)));
    let unread = SystemReading { busiest: None, ..r };
    let card = stats.pictures_of(&Reading::System(unread)).unwrap();
    assert_eq!(card.kinds(), ["meter", "minute", "meter"]);
    let mut young = SystemReading::made_up(100.0, 30, 2.0);
    young.history[..20].fill(None);
    young.taken = 10;
    let card = stats.pictures_of(&Reading::System(young)).unwrap();
    firsts[..20].fill(None);
    let minute = card.minute_shown();
    assert_eq!(minute, Some((&firsts[..], 10)), "the places before kept");
}

/// By its name, as its panel's title has it, over its use, its memory,
/// its temperature and its power; and nothing in any form before it gives
/// figures.
#[test]
fn the_gpu_s_card_is_titled_by_its_name() {
    let stats = gpu(Fit::new(Orientation::Horizontal, 40.0));
    let r = GpuReading::made_up(100.0, stats.minute(), 1.0);
    let f = r.figures.clone().unwrap();
    let card = stats.card_of(&Reading::Gpu(r.clone())).unwrap();
    assert_eq!(card.heading(), ("NVIDIA GeForce RTX 4090", ""));
    let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["Usage", "VRAM", "Temperature", "Power"]);
    assert_eq!(card.rows()[0].1, percent(f.usage));
    let power = format!("{:.0} / 450 W", f.details.power.unwrap());
    assert_eq!(card.rows()[3].1, power);
    let line = stats.line_of(&Reading::Gpu(r)).unwrap();
    let labels: Vec<_> = line.figures().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["GPU", "VRAM"]);
    let none = Reading::Gpu(GpuReading::default());
    assert!(stats.line_of(&none).is_none());
    assert!(stats.card_of(&none).is_none());
    assert!(stats.pictures_of(&none).is_none());
}

/// Its temperature in the aside; meters of its use, with its last minute
/// under it, its memory and its power, of its limit; and the process that
/// holds the most of its memory, the first its panel lists.
#[test]
fn the_gpu_s_pictures_name_the_process_with_the_most_memory() {
    let stats = gpu(Fit::new(Orientation::Horizontal, 40.0));
    let r = GpuReading::made_up(100.0, stats.minute(), 1.0);
    let f = r.figures.clone().unwrap();
    let card = stats.pictures_of(&Reading::Gpu(r)).unwrap();
    let hot = format!("{:.0} °C", f.details.temperature.unwrap());
    assert_eq!(card.heading(), ("NVIDIA GeForce RTX 4090", hot.as_str()));
    assert_eq!(card.kinds(), ["meter", "minute", "meter", "meter", "row"]);
    let power = f.details.power.unwrap() / 450.0;
    assert_eq!(card.shares(), [f.usage, share(f.used, f.total), power]);
    assert_eq!(card.rows()[3], ("Most VRAM", "firefox · 1.5 GiB"));
    assert_eq!(
        card.minute_shown().map(|(minute, _)| minute.len()),
        Some(60)
    );
}

/// The system read every 2 s and the GPU every second, right after the
/// start and once their minute is full: a column stands for the same two
/// seconds in both.
#[test]
fn the_system_s_and_the_gpu_s_hovers_draw_the_same_columns() {
    let mut c = Config::default();
    (c.system.sample, c.gpu.sample) = (2.0, 1.0);
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let (system, gpu) = (system_of(&c, fit, 13.0), gpu_of(&c, fit, 13.0));
    assert_eq!((system.minute(), gpu.minute()), (30, 60));
    let color = Rgba::from_hex(0xd9665a, 1.0);
    let columns = |card: crate::widgets::Card| {
        let mut scene = Scene::new();
        let rect = [Point::new(0.0, 0.0), Point::new(156.0, 31.0)];
        let (minute, base) = (card.minute_shown().unwrap(), color.alpha(0.08));
        crate::widgets::graph::columns(&mut scene, minute, rect, color, base, 12.0);
        (scene.shapes.iter())
            .filter(|s| s.color() == color)
            .map(|s| s.bounds().map(|p| p.x))
            .collect::<Vec<_>>()
    };
    // The places before the first reading, as the stats thread leaves
    // them.
    let young = |history: &mut Vec<Option<(f32, f32)>>, taken: u64| {
        let none = history.len().saturating_sub(taken as usize);
        history[..none].fill(None);
    };
    for t in [3.0, 32.0, 100.0] {
        let mut cpu = SystemReading::made_up(t, 30, 2.0);
        young(&mut cpu.history, cpu.taken);
        let mut used = GpuReading::made_up(t, 60, 1.0);
        young(&mut used.history, used.taken);
        let cpu = columns(system.pictures_of(&Reading::System(cpu)).unwrap());
        let used = columns(gpu.pictures_of(&Reading::Gpu(used)).unwrap());
        assert!(!cpu.is_empty());
        assert_eq!(cpu, used, "{t} s in");
    }
}

#[test]
fn a_share_is_of_its_total_and_none_of_nothing() {
    assert_eq!(share(1, 4), 0.25);
    assert_eq!(share(1, 0), 0.0);
}

#[test]
fn a_made_up_reading_follows_the_pace_it_is_read_at() {
    let mut c = Config::default();
    c.system.sample = 2.0;
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let stats = system_of(&c, fit, 13.0);
    let shares = |t: f32| Stats::shares_of(&stats.made_up(t));
    assert_eq!(shares(10.1), shares(11.9), "one reading for two seconds");
    assert_ne!(shares(10.1), shares(12.1));
    match stats.made_up(10.0) {
        Reading::System(s) => assert_eq!(s.history.len(), stats.graph),
        Reading::Gpu(_) | Reading::Disks(_) => unreachable!(),
    }
    // As many readings as the graphs' duration holds at that pace.
    assert_eq!(stats.graph as f32, c.system.duration / 2.0);
    c.system.duration = 300.0;
    let longer = system_of(&c, fit, 13.0);
    assert_eq!(longer.graph, 150);
}

#[test]
fn an_upright_meter_stands_after_its_figure_along_the_top_and_lies_beside_it_down_a_side() {
    let length = |meter, orientation| {
        let mut c = Config::default();
        c.system.meter = meter;
        let fit = Fit::new(orientation, 40.0);
        system_of(&c, fit, 13.0).length()
    };
    let along = Orientation::Horizontal;
    assert!(length(Meter::Upright, along) > length(Meter::None, along));
    assert!(length(Meter::Upright, along) < length(Meter::Beside, along));
    let down = Orientation::Vertical;
    assert_eq!(length(Meter::Upright, down), length(Meter::Beside, down));
}

#[test]
fn a_bar_with_nothing_to_show_for_a_figure_shows_its_mark() {
    let mut c = Config::default();
    (c.gpu.label, c.gpu.meter, c.gpu.values) = (Label::None, Meter::None, false);
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let bare = gpu_of(&c, fit, 13.0);
    let mut scene = Scene::new();
    let center = Point::new(100.0, 22.0);
    with_pen(|pen| bare.draw_bar(&mut scene, center, pen, Some([0.5, 0.5])));
    let mut mark = Scene::new();
    let white = Rgba::from_hex(0xffffff, 1.0);
    with_pen(|pen| pen.icon(&mut mark, Symbol::Gpu, center, 13.0, white));
    assert_eq!(scene.shapes.len(), mark.shapes.len());
    assert!(bare.length() > 0.0 && bare.length() < gpu(fit).length());
}

#[test]
fn a_meter_under_a_figure_makes_the_bar_no_longer_but_taller() {
    let fit = Fit::new(Orientation::Horizontal, 20.0);
    let mut c = Config::default();
    c.system.meter = Meter::None;
    let plain = system_of(&c, fit, 13.0);
    c.system.meter = Meter::Under;
    let under = system_of(&c, fit, 13.0);
    c.system.meter = Meter::Beside;
    let beside = system_of(&c, fit, 13.0);
    // On a bar too thin for it, the taller widget is scaled down further.
    assert!(under.length() < plain.length());
    assert!(beside.length() > plain.length());
}

#[test]
fn the_alert_colour_starts_at_the_settings_share() {
    let mut c = Config::default();
    c.system.alert = 60.0;
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let stats = system_of(&c, fit, 13.0);
    with_pen(|pen| {
        assert_eq!(stats.figure_color(pen, 0, 0.59), pen.theme.primary);
        assert_eq!(stats.figure_color(pen, 1, 0.59), pen.theme.secondary);
        assert_eq!(stats.figure_color(pen, 0, 0.6), pen.theme.alert);
    });
}

#[test]
fn a_long_history_draws_no_more_columns_than_the_traffic_s_step_leaves_room_for() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let shapes = |duration: f32| {
        let mut c = Config::default();
        c.system.duration = duration;
        let stats = system_of(&c, fit, 13.0);
        let (w, h) = stats.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let mut scene = Scene::new();
        let reading = stats.made_up(100.0);
        let window = opening(&stats);
        with_pen(|pen| stats.draw_card(&mut scene, rect, 1.0, pen, (&reading, window), None));
        scene.shapes.len()
    };
    // One graph 400 pixels wide, a column at most every 3.5 of them, each
    // up to four shapes: its halves above and below the middle line, and
    // the wash behind each.
    let most = 4 * (400.0 / 3.5) as usize;
    assert!(shapes(3600.0) - shapes(20.0) < most);
    assert!(shapes(300.0) > shapes(20.0));
}

/// A press or a drag on the power limit's track only picks a limit; Cancel
/// forgets it, and Set sets it, once.
#[test]
fn the_power_limit_picked_on_its_track_is_set_only_by_set() {
    use super::power::{
        Limits, pretend,
        tests::{ready, smi},
    };
    let folder = crate::testing::Folder::new("power-panel");
    let smi = smi(&folder);
    let limits = Limits {
        limit: 500.0,
        min: 150.0,
        max: 600.0,
        default: 500.0,
    };
    pretend(92, limits, &smi);
    ready(92);
    let mut c = Config::default();
    c.gpu.device = 92.0;
    let fit = Fit::new(crate::panel::Orientation::Horizontal, 28.0);
    let g = gpu_of(&c, fit, 13.0);
    let (w, h) = g.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    let [t0, t1] = g.power_track(rect[0]);
    let mid = (t0.y + t1.y) / 2.0;
    // The share of the track to the cap, 550, at 5 W.
    let at = |watts: f32| Point::new(t0.x + (t1.x - t0.x) * (watts - 150.0) / 400.0, mid);
    let ran = || std::fs::read_to_string(folder.path().join("args")).unwrap_or_default();

    assert_eq!(
        g.press_panel(at(300.0), rect, engine::Button::Left),
        Pressed::Redraw
    );
    assert_eq!(g.pending.get(), Some(300.0));
    g.drag_power(at(350.0), rect[0]);
    assert_eq!(g.pending.get(), Some(350.0), "a drag picks too");
    g.release_panel();
    g.drag_power(at(400.0), rect[0]);
    assert_eq!(g.pending.get(), Some(350.0), "not once let go");
    assert_eq!(ran(), "", "nothing set yet");

    let [cancel, set] = g.power_buttons(rect[0]);
    let middle = |[a, b]: [Point; 2]| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    assert_eq!(
        g.press_panel(middle(cancel), rect, engine::Button::Left),
        Pressed::Redraw
    );
    assert_eq!(g.pending.get(), None);
    assert!(
        !g.pressable(middle(set), rect),
        "no buttons without a limit picked"
    );

    g.press_panel(at(450.0), rect, engine::Button::Left);
    g.release_panel();
    assert_eq!(
        g.press_panel(middle(set), rect, engine::Button::Left),
        Pressed::Redraw
    );
    assert_eq!(g.pending.get(), None);
    ready(92);
    assert_eq!(ran(), "-i 92 -pl 450\n");
}

/// The band's picture, the panel's one icon.
#[test]
fn the_stats_panel_s_picture_takes_the_set() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let stats = system(fit);
    let (w, h) = stats.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    let reading = stats.made_up(100.0);
    let ((), icons) = with_pen(|pen| {
        pen.icons.set = IconSet::Lucide;
        let window = opening(&stats);
        drawn(|| stats.draw_card(&mut Scene::new(), rect, 1.0, pen, (&reading, window), None))
    });
    assert!(icons.iter().all(|d| d.set == IconSet::Lucide));
    let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
    assert_eq!(symbols, [Symbol::Cpu]);
}

/// The box is what the settings make it, and the picture fills it on a
/// bar thick enough, as every widget's does.
#[test]
fn the_bar_s_picture_fills_the_icons_box() {
    let mut c = Config::default();
    c.icons.size = 16.0;
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let stats = system_of(&c, fit, 13.0);
    let ((), icons) = with_pen(|pen| {
        drawn(|| {
            stats.draw_bar(
                &mut Scene::new(),
                Point::new(100.0, 20.0),
                pen,
                Some([0.5, 0.5]),
            )
        })
    });
    let sides: Vec<_> = icons.iter().map(|d| d.side).collect();
    assert_eq!(sides, [16.0, 16.0], "the CPU's and the memory's");
}

/// Upright, it stands as tall as the icon's ink, 18.5 of its box's 24
/// units, rather than the box, and as wide as its style is thick.
#[test]
fn an_upright_meter_is_as_tall_as_the_icon_s_ink() {
    let side = Symbols::from_config(&Config::default()).side;
    for style in &STYLES[..4] {
        let (stats, line) = meter_only(*style, Meter::Upright, false);
        let (scene, _) = bar_of(&stats, Some([1.0, 1.0]));
        let [p0, p1] = extent(&meters(&scene));
        assert!(close(p1.y - p0.y, INK * side), "{style:?}: {}", p1.y - p0.y);
        assert!(close(p1.x - p0.x, across(*style, line)), "{style:?}");
    }
}

/// `meter_length` long, whatever the style, and as thick as the style is.
#[test]
fn a_meter_beside_is_meter_length_long_in_every_style() {
    for style in &STYLES[..4] {
        let (stats, line) = meter_only(*style, Meter::Beside, false);
        let (scene, _) = bar_of(&stats, Some([1.0, 1.0]));
        let [p0, p1] = extent(&meters(&scene));
        let length = Config::default().system.meter_length;
        assert!(close(p1.x - p0.x, length), "{style:?}: {}", p1.x - p0.x);
        assert!(close(p1.y - p0.y, across(*style, line)), "{style:?}");
    }
}

/// Under its number, a meter is as thick as it is beside, and the widget
/// grows across the bar by its thickness and the gap above it.
#[test]
fn a_meter_under_is_as_thick_as_its_style() {
    let across_of = |style, meter| meter_only(style, meter, true).0.across();
    let gap = across_of(MeterStyle::Slim, Meter::Under) - across_of(MeterStyle::Slim, Meter::None);
    for style in &STYLES[..4] {
        let (stats, line) = meter_only(*style, Meter::Under, true);
        let (scene, _) = bar_of(&stats, Some([1.0, 1.0]));
        let [p0, p1] = extent(&meters(&scene));
        assert!(close(p1.y - p0.y, across(*style, line)), "{style:?}");
        let grown = across_of(*style, Meter::Under) - across_of(*style, Meter::None);
        let thicker = across(*style, line) - across(MeterStyle::Slim, line);
        assert!(close(grown, gap + thicker), "{style:?}: {grown}");
    }
}

/// The ring's room is the picture's, which grows by a pixel on either side
/// and draws the picture at 0.8 of its box: a widget with rings is that
/// much longer than one with no meter, and no more.
#[test]
fn a_ring_goes_round_the_picture_and_takes_no_room_of_its_own() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let mut c = Config::default();
    c.widgets.meter_style = MeterStyle::Ring;
    let ring = system_of(&c, fit, 13.0);
    let no_meter = |meter| {
        let mut c = Config::default();
        c.system.meter = meter;
        system_of(&c, fit, 13.0).length()
    };
    assert!(close(
        ring.length() - no_meter(Meter::None),
        2.0 * 2.0 * RING_ROOM
    ));
    assert!(ring.length() < no_meter(Meter::Upright));
    let (scene, icons) = bar_of(&ring, Some([0.5, 0.5]));
    let side = Symbols::from_config(&c).side;
    assert_eq!(icons.len(), 2);
    let rings = meters(&scene);
    assert_eq!(rings.len(), 2 * 2, "a track and a reading each");
    for (icon, ring) in icons.iter().zip(rings.chunks(2)) {
        assert!(close(icon.side, side * RING_PICTURE));
        let half = side / 2.0 + RING_ROOM;
        let room = [
            Point::new(icon.center.x - half, icon.center.y - half),
            Point::new(icon.center.x + half, icon.center.y + half),
        ];
        let [p0, p1] = extent(ring);
        let edges = [
            (p0.x, room[0].x),
            (p0.y, room[0].y),
            (p1.x, room[1].x),
            (p1.y, room[1].y),
        ];
        for (edge, room) in edges {
            assert!(close(edge, room), "{edge} against {room}");
        }
    }
}

/// With a label of text or none there is no picture to go round, and the
/// figures are drawn as in Slim.
#[test]
fn a_ring_without_a_picture_is_drawn_slim() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    for label in [Label::Text, Label::None] {
        let of = |style| {
            let mut c = Config::default();
            (c.widgets.meter_style, c.system.label) = (style, label);
            system_of(&c, fit, 13.0)
        };
        let (ring, slim) = (of(MeterStyle::Ring), of(MeterStyle::Slim));
        assert_eq!(ring.length(), slim.length(), "{label:?}");
        let shares = Some([0.3, 0.7]);
        let (ring, slim) = (bar_of(&ring, shares).0, bar_of(&slim, shares).0);
        assert_eq!(looks(&ring), looks(&slim), "{label:?}");
    }
}

/// Without a meter, the pictures keep their box, and nothing goes round
/// them.
#[test]
fn no_meter_means_no_ring() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let of = |style| {
        let mut c = Config::default();
        (c.widgets.meter_style, c.system.meter) = (style, Meter::None);
        system_of(&c, fit, 13.0)
    };
    let (ring, slim) = (of(MeterStyle::Ring), of(MeterStyle::Slim));
    assert_eq!(ring.length(), slim.length());
    let ((ring, icons), (slim, _)) = (
        bar_of(&ring, Some([0.5, 0.5])),
        bar_of(&slim, Some([0.5, 0.5])),
    );
    assert!(meters(&ring).is_empty());
    assert_eq!(looks(&ring), looks(&slim));
    let side = Symbols::from_config(&Config::default()).side;
    assert!(icons.iter().all(|i| i.side == side));
}

/// From the widget's `alert` share, a figure's meter is in the scheme's
/// alert colour, its track as its picture turns too, whatever colour
/// `widgets.meter_color` gives its reading below it.
#[test]
fn the_alert_colour_wins_from_the_alert_share() {
    let mut c = Config::default();
    (c.system.alert, c.system.label, c.system.values) = (60.0, Label::None, false);
    c.widgets.meter_color = "#3080c0".into();
    let stats = system_of(&c, Fit::new(Orientation::Horizontal, 40.0), 13.0);
    let (scene, _) = bar_of(&stats, Some([0.59, 0.6]));
    let colors: Vec<_> = scene.shapes.iter().map(|s| s.color()).collect();
    let t = Theme::builtin();
    let rest = with_pen(|pen| pen.icons.rest(pen.theme));
    let own = Rgba::from_hex(0x3080c0, 1.0);
    assert_eq!(colors, [rest.faded(0.3), own, t.alert.faded(0.3), t.alert]);
}

/// The GPU, GPU number `device`, its power limit read as `limit` watts of
/// a default of 500.
fn gpu_at_limit(device: usize, limit: f32) -> Stats {
    use super::power::{Limits, pretend, tests::ready};
    let limits = Limits {
        limit,
        min: 150.0,
        max: 600.0,
        default: 500.0,
    };
    pretend(device, limits, std::path::Path::new("nvidia-smi"));
    ready(device);
    let mut c = Config::default();
    c.gpu.device = device as f32;
    gpu_of(
        &c,
        Fit::new(crate::panel::Orientation::Horizontal, 28.0),
        13.0,
    )
}

#[test]
fn the_gpu_s_badge_takes_the_colour_of_its_shift() {
    use crate::widgets::icon_badge::{Kind, color, corner};
    let [under, over] = with_pen(|pen| [Kind::PowerUnder, Kind::PowerOver].map(|k| color(pen, k)));
    let on = with_pen(|pen| pen.icons.badge_corner);
    assert_ne!(under, over);
    for (device, limit, want, not) in [(101, 350.0, under, over), (102, 550.0, over, under)] {
        let gpu = gpu_at_limit(device, limit);
        let ((scene, icons), glyphs) = badge::drawn(|| bar_of(&gpu, None));
        let chip = icons[0];
        let [bolt] = glyphs[..] else {
            panic!("{limit} W: {glyphs:?}");
        };
        assert_eq!(Some(bolt.glyph), badge::glyph(Symbol::Bolt), "{limit} W");
        let at = badge::seat(corner(chip.center, chip.side, on), bolt.side, 1.0);
        assert_eq!(bolt.center, at, "seated on the badges' corner of the chip");
        let colors: Vec<Rgba> = scene.shapes.iter().map(|s| s.color()).collect();
        assert!(
            colors.contains(&want) && !colors.contains(&not),
            "{limit} W"
        );
    }
}

#[test]
fn at_its_default_the_gpu_shows_no_badge() {
    let gpu = gpu_at_limit(103, 500.0);
    let ((_, icons), glyphs) = badge::drawn(|| bar_of(&gpu, None));
    assert!(!icons.is_empty());
    assert_eq!(glyphs, [], "no bolt");
}

/// The disks, a reading of them as `r`, which the thread would give them.
fn disks_reading(r: DisksReading) {
    sample::pretend_disks(r);
}

/// `tonish msg disks`: before two readings, that it reads, and on a
/// machine without disks, so.
#[test]
fn msg_disks_prints_the_fullest_filesystem_s_share_and_the_busiest_drive_s_activity() {
    let stats = disks(Fit::new(Orientation::Horizontal, 40.0));
    let now = Zoned::now();
    disks_reading(DisksReading::default());
    assert_eq!(stats.show(&now), "reading");
    let r = DisksReading::made_up(100.0, 60, 1.0);
    let (space, busy) = (r.fullest().unwrap().space.share(), r.busiest());
    disks_reading(r);
    let said = format!("disk {} i/o {}", percent(space), percent(busy));
    assert_eq!(stats.show(&now), said);
    disks_reading(DisksReading {
        tried: true,
        ..DisksReading::default()
    });
    assert_eq!(stats.show(&now), "no disks");
}

/// The first two filesystems as the panel lists them, by their drives,
/// each by its mount and what is free on it; before a reading, or without
/// disks, only that, in every form.
#[test]
fn the_disks_line_says_what_is_free_on_the_first_two() {
    let stats = disks(Fit::new(Orientation::Horizontal, 40.0));
    let r = DisksReading::made_up(100.0, stats.minute(), 1.0);
    let line = stats.line_of(&Reading::Disks(r.clone())).unwrap();
    let free = |point: &str| {
        let f = r.filesystems.iter().find(|f| f.point == point).unwrap();
        format!("{} free", crate::units::binary(f.space.available))
    };
    let first: Vec<_> = (r.drives.iter())
        .flat_map(|d| r.filesystems.iter().filter(move |f| f.drive == d.name))
        .take(2)
        .map(|f| (f.point.clone(), free(&f.point)))
        .collect();
    let figures: Vec<_> = (line.figures().into_iter())
        .map(|(l, v)| (l.to_owned(), v.to_owned()))
        .collect();
    assert_eq!(figures, first);
    let unread = Reading::Disks(DisksReading { read: false, ..r });
    let none = Reading::Disks(DisksReading {
        tried: true,
        ..DisksReading::default()
    });
    for (reading, said) in [(unread, "reading…"), (none, "no disks")] {
        assert_eq!(
            stats.line_of(&reading).unwrap().figures(),
            [("Disks", said)]
        );
        for card in [stats.card_of(&reading), stats.pictures_of(&reading)] {
            let card = card.unwrap();
            assert_eq!(
                (card.heading().0, &card.rows()[..]),
                ("Disks", &[("Disks", said)][..])
            );
        }
    }
}

/// A meter for each filesystem as the panel lists them, by its mount and
/// what is free, filled to its share used, under the rates in the aside;
/// and the program that read or wrote the most; the card the first three,
/// what is free of their size, and the rates.
#[test]
fn the_disks_pictures_fill_a_meter_to_each_filesystem_s_share() {
    let stats = disks(Fit::new(Orientation::Horizontal, 40.0));
    let r = DisksReading::made_up(100.0, stats.minute(), 1.0);
    let ordered: Vec<_> = (r.drives.iter())
        .flat_map(|d| r.filesystems.iter().filter(move |f| f.drive == d.name))
        .collect();
    let card = stats.pictures_of(&Reading::Disks(r.clone())).unwrap();
    assert!(
        card.heading().1.starts_with("read "),
        "{:?}",
        card.heading()
    );
    let shares: Vec<_> = ordered.iter().map(|f| f.space.share()).collect();
    assert_eq!(card.shares(), shares);
    let points: Vec<_> = ordered.iter().map(|f| f.point.as_str()).collect();
    let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels[..points.len()], points[..]);
    let top = r.programs.as_ref().unwrap()[0].name.clone();
    assert!(labels.last() == Some(&"Busiest"), "{labels:?}");
    assert!(card.rows().last().unwrap().1.starts_with(&*top));
    assert!(card.minute_shown().is_none(), "no minute");
    let card = stats.card_of(&Reading::Disks(r.clone())).unwrap();
    let labels: Vec<_> = card.rows().iter().map(|(label, _)| *label).collect();
    let mut want: Vec<_> = points.iter().take(3).copied().collect();
    want.push("Read · write");
    assert_eq!(labels, want);
    assert!(card.rows()[0].1.contains(" free of "), "{:?}", card.rows());
}

// ── The disks' pages ─────────────────────────────────────────────────────────

/// The made-up drives, with models short enough to be written whole, and
/// a stick with nothing mounted on it.
fn drives_reading() -> DisksReading {
    let mut r = DisksReading::made_up(100.0, 60, 1.0);
    for (d, model) in r.drives.iter_mut().zip(["System", "Data", "Scratch"]) {
        d.model = Some(model.into());
    }
    r.drives.push(sample::Drive {
        name: "sdc".into(),
        model: Some("Stick".into()),
        ..sample::Drive::default()
    });
    r
}

/// The disks' panel on [`drives_reading`], at the shipped size.
fn disks_panel() -> Stats {
    disks_reading(drives_reading());
    disks(Fit::new(Orientation::Horizontal, 40.0))
}

/// The disks' panel at the corner, as tall as the page it shows, drawn with
/// the pointer at `pointer` once its page has slid in: the scene, the icons
/// on it, and its rect.
fn disks_drawn(stats: &Stats, pointer: Option<Point>) -> (Scene, Vec<Drawn>, [Point; 2]) {
    stats.turned.end();
    let (w, h) = stats.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    let (scene, icons) = with_pen(|pen| {
        drawn(|| {
            let mut scene = Scene::new();
            stats.draw_panel(&mut scene, rect, 1.0, pointer, pen);
            scene
        })
    });
    (scene, icons, rect)
}

/// The middle of the one place `text` is written on `scene`, at `size`.
fn written_at(scene: &Scene, text: &str, size: f32) -> Point {
    let lines = crate::testing::written_in(scene, crate::fonts::Family::Sans, text, size).unwrap();
    assert_eq!(lines.len(), 1, "{text} at {lines:?}");
    middle(lines[0])
}

/// A press at `at` on the disks' panel drawn now.
fn press_disks(stats: &Stats, at: Point) -> Pressed {
    let (w, h) = stats.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    stats.press_panel(at, rect, engine::Button::Left)
}

fn chevrons(icons: &[Drawn], symbol: Symbol) -> Vec<Point> {
    (icons.iter())
        .filter(|d| d.symbol == symbol)
        .map(|d| d.center)
        .collect()
}

/// What a count found on the system's drive: `home`, which may be gone
/// into and holds `toni`, a swap file, and `etc`, a folder too small to
/// look into.
fn found_on_root() -> count::Folder {
    let entry = |name: &str, size: u64, slot, folder| count::Entry {
        name: name.into(),
        size,
        slot,
        folder,
    };
    let home = count::Folder {
        size: 320 << 30,
        largest: vec![entry("toni", 319 << 30, 0, None)],
    };
    count::Folder {
        size: 700 << 30,
        largest: vec![
            entry("home", 320 << 30, 0, Some(Arc::new(home))),
            entry("swapfile", 64 << 30, 1, None),
            entry("etc", 900 << 10, 2, None),
        ],
    }
}

/// The page shown, the drive's chart.
fn chart_shown() -> count::Shown {
    match pages::Page::now() {
        pages::Page::Chart(shown) => shown,
        page => panic!("{page:?}"),
    }
}

/// The panel grows or shrinks to the page that slides in, which starts
/// with the drive's model, and what is not counted and what is free while
/// nothing has been counted yet.
#[test]
fn a_click_on_a_drive_shows_what_it_holds() {
    let stats = disks_panel();
    let (scene, _, _) = disks_drawn(&stats, None);
    let drives = stats.panel_size();
    let system = written_at(&scene, "System", 11.0);
    assert_eq!(press_disks(&stats, system), Pressed::Redraw);
    assert_eq!(chart_shown().drive, "nvme2n1");
    assert!(stats.panel_moving(), "it slides in");
    assert_ne!(stats.panel_size(), drives);
    let (scene, _, _) = disks_drawn(&stats, None);
    written_at(&scene, "System", 11.0);
    written_at(&scene, "Not counted", 10.5);
    written_at(&scene, "Free", 10.5);
    // A filesystem's line opens its drive too.
    count::stop();
    let (scene, _, _) = disks_drawn(&stats, None);
    press_disks(&stats, written_at(&scene, "/scratch", 10.5));
    assert_eq!(chart_shown().drive, "nvme1n1");
}

/// It has no chevron after its model, nor a tile under the pointer, and a
/// press on it does nothing.
#[test]
fn a_drive_with_nothing_mounted_is_not_pressable() {
    let stats = disks_panel();
    let (scene, icons, rect) = disks_drawn(&stats, None);
    let stick = written_at(&scene, "Stick", 11.0);
    assert!(!stats.pressable(stick, rect));
    assert_eq!(press_disks(&stats, stick), Pressed::Nothing);
    assert_eq!(pages::Page::now(), pages::Page::Drives);
    let (lit, ..) = disks_drawn(&stats, Some(stick));
    assert_eq!(lit.shapes.len(), scene.shapes.len(), "no tile");
    assert!(stats.pressable(written_at(&scene, "Data", 11.0), rect));
    // The three drives' and Activity's.
    assert_eq!(chevrons(&icons, Symbol::ChevronRight).len(), 4);
    assert!(
        chevrons(&icons, Symbol::ChevronRight)
            .iter()
            .all(|c| (c.y - stick.y).abs() > 6.0)
    );
}

/// Everything used that the count didn't find: what only root may read,
/// snapshots, and deleted files still open, as long as it counts, and none
/// where it found more than is used. Inside a folder, the pie is the
/// folder's alone.
#[test]
fn what_was_not_counted_makes_up_the_space_used() {
    let r = drives_reading();
    let space = card::space_of(&r, "nvme2n1").unwrap();
    let parts = |done: bool, size: u64| {
        let found = count::Folder {
            size,
            ..found_on_root()
        };
        count::pretend("nvme2n1", "/", found, done);
        let l = chart::layout(&chart_shown(), Some(space));
        assert_eq!(l.total, space.used.max(size) + space.available);
        (l.parts.into_iter())
            .map(|(part, size, _)| (part, size))
            .filter(|(part, _)| matches!(part, chart::Part::Uncounted | chart::Part::Free))
            .collect::<Vec<_>>()
    };
    let counted = 700 << 30;
    let left = vec![
        (chart::Part::Uncounted, space.used - counted),
        (chart::Part::Free, space.available),
    ];
    assert_eq!(parts(true, counted), left);
    assert_eq!(parts(false, counted), left);
    let shared = vec![
        (chart::Part::Uncounted, 0),
        (chart::Part::Free, space.available),
    ];
    assert_eq!(parts(true, space.used + (1 << 30)), shared);
    // It says it counts until the count ends.
    disks_reading(r);
    let stats = disks(Fit::new(Orientation::Horizontal, 40.0));
    count::pretend("nvme2n1", "/", found_on_root(), false);
    let (scene, ..) = disks_drawn(&stats, None);
    written_at(&scene, "counting…", 10.0);
    count::enter("home");
    let l = chart::layout(&chart_shown(), Some(space));
    assert_eq!(l.total, 320 << 30, "home's alone");
}

/// And lets go of what was counted, from the pie and from the programs.
#[test]
fn closed_the_panel_goes_back_to_the_drives() {
    let stats = disks_panel();
    let (scene, ..) = disks_drawn(&stats, None);
    press_disks(&stats, written_at(&scene, "Data", 11.0));
    assert!(count::shown().is_some());
    stats.panel_closed();
    assert_eq!(pages::Page::now(), pages::Page::Drives);
    assert!(count::shown().is_none() && !stats.panel_moving());
    press_disks(&stats, written_at(&scene, "Activity", 10.5));
    assert_eq!(pages::Page::now(), pages::Page::Programs);
    stats.panel_closed();
    assert_eq!(pages::Page::now(), pages::Page::Drives);
}

/// Or its filesystems unmounted, which leave nothing to show of it, and
/// the count ends.
#[test]
fn a_drive_pulled_out_takes_the_panel_back_to_the_drives() {
    let stats = disks_panel();
    count::pretend("sdc", "/run/media/stick", found_on_root(), false);
    assert!(matches!(pages::Page::now(), pages::Page::Chart(_)));
    disks_drawn(&stats, None);
    assert_eq!(pages::Page::now(), pages::Page::Drives);
    assert!(count::shown().is_none());
}

/// Its line, with a chevron, as its slice, and the button back, at the left
/// of the top row, up a folder, then from the drive to the drives.
#[test]
fn a_click_on_a_folder_goes_into_it_and_the_arrow_back_up() {
    let stats = disks_panel();
    count::pretend("nvme2n1", "/", found_on_root(), true);
    let (scene, ..) = disks_drawn(&stats, None);
    assert_eq!(
        press_disks(&stats, written_at(&scene, "home", 10.5)),
        Pressed::Redraw
    );
    let shown = chart_shown();
    assert_eq!((shown.path, shown.deep), (Some(PathBuf::from("/home")), 1));
    assert_eq!(shown.folder.largest[0].name, "toni");
    let (scene, icons, _) = disks_drawn(&stats, None);
    written_at(&scene, "/home", 11.0);
    let back = chevrons(&icons, Symbol::ChevronLeft);
    assert_eq!(back.len(), 1);
    assert_eq!(press_disks(&stats, back[0]), Pressed::Redraw);
    assert_eq!((chart_shown().path, chart_shown().deep), (None, 0));
    assert_eq!(press_disks(&stats, back[0]), Pressed::Redraw);
    assert_eq!(pages::Page::now(), pages::Page::Drives);
    assert!(!count::counting());
}

/// A press anywhere on a slice is on what its line stands for, and the
/// slice is in the colour of its line's dot.
#[test]
fn the_slices_and_their_lines_are_pressed_where_they_are_drawn() {
    let stats = disks_panel();
    count::pretend("nvme2n1", "/", found_on_root(), true);
    let (scene, ..) = disks_drawn(&stats, None);
    let l = chart::layout(&chart_shown(), card::space_of(&drives_reading(), "nvme2n1"));
    let on_top = |p: Point| {
        let shape = scene.shapes.iter().rev().find(|s| s.distance(p) < 0.0);
        shape.map(|s| s.color()).unwrap()
    };
    let mut from = -std::f32::consts::FRAC_PI_2;
    let mut checked = 0;
    for (i, (part, size, _)) in l.parts.iter().enumerate() {
        let turn = std::f32::consts::TAU * *size as f32 / l.total as f32;
        let middle = from + turn / 2.0;
        from += turn;
        // Too thin to be drawn.
        if turn < 0.1 {
            continue;
        }
        let name = match part {
            chart::Part::Entry { name, .. } => name.as_str(),
            chart::Part::Other => "Other",
            chart::Part::Uncounted => "Not counted",
            chart::Part::Free => "Free",
        };
        let line = written_at(&scene, name, 10.5);
        // Well inside the pie, whose radius is larger.
        let (sin, cos) = middle.sin_cos();
        let slice = Point::new(l.center.0 + 30.0 * cos, l.center.1 + 30.0 * sin);
        assert_eq!(chart::hit(&l, slice.x, slice.y), Some(chart::Hit::Part(i)));
        assert_eq!(chart::hit(&l, line.x, line.y), Some(chart::Hit::Part(i)));
        // The dot, ten pixels before the name.
        let dot = Point::new(written_left(&scene, name) - 10.0, line.y);
        assert_eq!(on_top(slice), on_top(dot), "{name}");
        checked += 1;
    }
    assert_eq!(
        checked, 5,
        "home, the swap file, the rest, not counted and free"
    );
}

/// Where `text`, written once at 10.5, starts across.
fn written_left(scene: &Scene, text: &str) -> f32 {
    let lines = crate::testing::written_in(scene, crate::fonts::Family::Sans, text, 10.5).unwrap();
    lines[0][0].x
}

/// Nor a file, which has no chevron either.
#[test]
fn a_folder_too_small_to_look_into_is_not_pressable() {
    let stats = disks_panel();
    count::pretend("nvme2n1", "/", found_on_root(), true);
    let (scene, icons, rect) = disks_drawn(&stats, None);
    for small in ["etc", "swapfile"] {
        let at = written_at(&scene, small, 10.5);
        assert!(!stats.pressable(at, rect), "{small}");
        assert_eq!(press_disks(&stats, at), Pressed::Nothing);
    }
    assert!(stats.pressable(written_at(&scene, "home", 10.5), rect));
    // Home's and Activity's.
    assert_eq!(chevrons(&icons, Symbol::ChevronRight).len(), 2);
    assert_eq!(chart_shown().deep, 0);
}

/// From the drives and from a drive's pie, whose count it ends; its
/// button back turns back to the drives.
#[test]
fn a_press_on_activity_turns_to_the_programs_and_back() {
    let stats = disks_panel();
    let (scene, ..) = disks_drawn(&stats, None);
    let activity = written_at(&scene, "Activity", 10.5);
    assert_eq!(press_disks(&stats, activity), Pressed::Redraw);
    assert_eq!(pages::Page::now(), pages::Page::Programs);
    assert!(stats.panel_moving(), "it slides in");
    let (scene, icons, _) = disks_drawn(&stats, None);
    written_at(&scene, "Programs", 11.0);
    let back = chevrons(&icons, Symbol::ChevronLeft);
    assert_eq!(press_disks(&stats, back[0]), Pressed::Redraw);
    assert_eq!(pages::Page::now(), pages::Page::Drives);
    count::pretend("nvme2n1", "/", found_on_root(), false);
    assert_eq!(press_disks(&stats, activity), Pressed::Redraw);
    assert_eq!(pages::Page::now(), pages::Page::Programs);
    assert!(count::shown().is_none(), "the count ended");
}

/// On a tile, with the hand over it, where a press turns to the programs,
/// and not on the programs' page, where it would only turn to it again.
#[test]
fn activity_lights_under_the_pointer_but_not_on_the_programs_page() {
    let stats = disks_panel();
    let (unlit, _, rect) = disks_drawn(&stats, None);
    let activity = written_at(&unlit, "Activity", 10.5);
    // Under its figure, on the line beneath, too.
    let under = Point::new(activity.x, activity.y + 34.0);
    for at in [activity, under] {
        assert!(stats.pressable(at, rect), "{at:?}");
        let (lit, ..) = disks_drawn(&stats, Some(at));
        assert_eq!(lit.shapes.len(), unlit.shapes.len() + 1, "{at:?}");
    }
    programs::show(true);
    let (unlit, _, rect) = disks_drawn(&stats, None);
    let (lit, ..) = disks_drawn(&stats, Some(activity));
    assert_eq!(lit.shapes.len(), unlit.shapes.len());
    assert!(!stats.pressable(activity, rect));
    assert_eq!(press_disks(&stats, activity), Pressed::Nothing);
}

/// However many programs read and write, so that it doesn't grow and
/// shrink as they start and stop.
#[test]
fn the_programs_page_keeps_the_room_of_six() {
    let stats = disks_panel();
    programs::show(true);
    let program = |name: &str| sample::Program {
        name: name.into(),
        read: 1000.0,
        written: 10.0,
    };
    let six: Vec<_> = ["a", "b", "c", "d", "e", "f"].map(program).to_vec();
    for programs in [None, Some(Vec::new()), Some(six[..2].to_vec()), Some(six)] {
        disks_reading(DisksReading {
            programs: programs.clone(),
            ..drives_reading()
        });
        assert_eq!(stats.panel_size().1, 364.0, "{programs:?}");
        let (scene, _, rect) = disks_drawn(&stats, None);
        let lowest = (scene.shapes.iter())
            .map(|s| s.bounds()[1].y)
            .fold(0.0, f32::max);
        assert!(lowest < rect[1].y, "{lowest} past {:?}", rect[1]);
    }
}

/// So that a program that does a little still shows beside one that does
/// much, its reads in the read colour, then its writes in the write
/// colour, each as much of its bar as of its bytes.
#[test]
fn a_program_s_bar_is_the_square_root_of_its_bytes_over_the_busiest_s() {
    let stats = disks_panel();
    programs::show(true);
    let program = |name: &str, read, written| sample::Program {
        name: name.into(),
        read,
        written,
    };
    disks_reading(DisksReading {
        programs: Some(vec![
            program("cargo", 400e6, 0.0),
            program("zen", 50e6, 50e6),
        ]),
        ..drives_reading()
    });
    let (scene, ..) = disks_drawn(&stats, None);
    let theme = Theme::builtin();
    let pieces = |color: Rgba| -> Vec<[Point; 2]> {
        // As thick as a bar, unlike the graph's columns in the same colours.
        let thick = |[p0, p1]: [Point; 2]| (p1.y - p0.y - 4.0).abs() < 1e-3;
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_none() && s.color() == color)
            .map(|s| s.bounds())
            .filter(|b| thick(*b))
            .collect()
    };
    let (read, written) = (pieces(theme.primary), pieces(theme.secondary));
    assert_eq!((read.len(), written.len()), (2, 1), "{read:?} {written:?}");
    let width = |[p0, p1]: [Point; 2]| p1.x - p0.x;
    let (busiest, other) = (read[0], read[1]);
    assert!(busiest[0].y < other[0].y, "the busiest first");
    let zen = width(other) + width(written[0]);
    assert!(
        (zen / width(busiest) - 0.5).abs() < 0.01,
        "{zen} of {}",
        width(busiest)
    );
    assert!((width(other) - width(written[0])).abs() < 0.5);
    assert_eq!(other[1].x, written[0][0].x, "the writes after the reads");
}

/// The time, a dot, the name, and its read and written rates in the
/// graph's colours.
#[test]
fn the_readout_names_the_program_of_the_lit_column() {
    let stats = disks_panel();
    let mut r = drives_reading();
    let top = sample::Program {
        name: "cargo".into(),
        read: 129.0 * 1024.0 * 1024.0,
        written: 64.0 * 1024.0 * 1024.0,
    };
    r.top_programs = vec![Some(top); r.history.len()];
    disks_reading(r);
    let frame = stats.graph_frame(Point::new(0.0, 0.0));
    let (scene, ..) = disks_drawn(&stats, Some(middle(frame)));
    let theme = Theme::builtin();
    let [name, dot, read, written] = [
        ("cargo", None),
        ("·", None),
        ("129M", Some(theme.primary)),
        ("64M", Some(theme.secondary)),
    ]
    .map(|(text, color)| {
        let at = written_at(&scene, text, 9.5);
        if let Some(color) = color {
            // The text's own shape, by its box: the pixel at its middle
            // may fall between two glyphs, as it does in "64M" with Noto
            // Sans, and has no ink of it there.
            let line = crate::testing::written_in(&scene, crate::fonts::Family::Sans, text, 9.5);
            let line = line.unwrap()[0];
            let shape = (scene.shapes.iter())
                .find(|s| s.coverage().is_some() && s.bounds() == line && s.color() == color);
            assert!(shape.is_some(), "{text} in its colour");
        }
        at
    });
    assert!(dot.x < name.x && name.x < read.x && read.x < written.x);
    assert!((dot.y - name.y).abs() < 1.0 && (read.y - name.y).abs() < 1.0);
    assert!(name.y > frame[1].y, "under the graph");
}

/// Only its time, without a dot or a program after it.
#[test]
fn a_column_without_a_program_reads_as_before() {
    let stats = disks_panel();
    let mut r = drives_reading();
    r.top_programs = vec![None; r.history.len()];
    disks_reading(r);
    let frame = stats.graph_frame(Point::new(0.0, 0.0));
    let (scene, ..) = disks_drawn(&stats, Some(middle(frame)));
    let small = |text: &str| {
        crate::testing::written_in(&scene, crate::fonts::Family::Sans, text, 9.5).unwrap()
    };
    assert!(small("·").is_empty() && small("cargo").is_empty() && small("zen").is_empty());
}
