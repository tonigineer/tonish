use renderer::{Point, Rgba, Shape};

use super::meter::{RING_PICTURE, RING_ROOM, across};
use super::*;
use crate::config::{Config, MeterStyle};
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, INK, drawn};
use crate::testing::with_pen;
use crate::theme::Theme;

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
                    c.gpu.meter_length = 60.0;
                    c.widgets.meter_style = style;
                    all.push(system_of(&c, fit, 13.0));
                    all.push(gpu_of(&c, fit, 13.0));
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
    let cases = [
        (system(fit), system(fit).made_up(100.0)),
        (system(fit), Reading::System(SystemReading::default())),
        (gpu(fit), gpu(fit).made_up(100.0)),
        (gpu(fit), no_gpu),
    ];
    for (stats, reading) in cases {
        let (w, h) = stats.panel_size();
        let rect = [Point::new(50.0, 60.0), Point::new(50.0 + w, 60.0 + h)];
        let n = drawn_inside(
            |scene| with_pen(|pen| stats.draw_card(scene, rect, 1.0, pen, &reading, None)),
            rect,
        );
        assert!(n >= 2);
    }
}

#[test]
fn a_panel_grows_with_the_bar_s_text() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let c = Config::default();
    let small = system(fit);
    let large = system_of(&c, fit, 26.0);
    let (w, h) = small.panel_size();
    assert_eq!(large.panel_size(), (2.0 * w, 2.0 * h));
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

/// Over a minute of readings at its pace, from the first where there are
/// fewer, with the memory and the load under it; before two readings, only
/// that it reads.
#[test]
fn the_system_s_hover_leads_with_the_cpu_and_its_last_minute() {
    let mut c = Config::default();
    c.system.sample = 2.0;
    let stats = system_of(&c, Fit::new(Orientation::Horizontal, 40.0), 13.0);
    assert_eq!(stats.minute(), 30);
    let r = SystemReading::made_up(100.0, 30, 2.0);
    let (cpu, history, taken) = (r.cpu, r.history.clone(), r.taken);
    let memory = crate::units::gib_of(r.memory.used(), r.memory.total);
    let h = stats.hover_of(Reading::System(r)).unwrap();
    let [(_, lead), (_, mem), _] = h.figures()[..] else {
        panic!("{:?}", h.figures());
    };
    assert_eq!((lead, mem), (percent(cpu).as_str(), memory.as_str()));
    let labels: Vec<_> = h.figures().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["CPU", "Memory", "Load"]);
    let mut firsts: Vec<_> = history.iter().map(|r| r.map(|(cpu, _)| cpu)).collect();
    assert_eq!(h.minute(), Some((&firsts[..], taken)));
    let mut young = SystemReading::made_up(100.0, 30, 2.0);
    young.history[..20].fill(None);
    young.taken = 10;
    let h = stats.hover_of(Reading::System(young)).unwrap();
    firsts[..20].fill(None);
    assert_eq!(
        h.minute(),
        Some((&firsts[..], 10)),
        "the places before kept"
    );
    let unread = stats.hover_of(Reading::System(SystemReading::default()));
    let unread = unread.unwrap();
    assert_eq!(unread.figures(), [("CPU", "reading…")]);
    assert!(unread.minute().is_none());
}

/// Its use over the last minute, then its memory, its temperature and its
/// power, and nothing before it gives figures.
#[test]
fn the_gpu_s_hover_leads_with_its_use_and_its_last_minute() {
    let stats = gpu(Fit::new(Orientation::Horizontal, 40.0));
    let r = GpuReading::made_up(100.0, stats.minute(), 1.0);
    let usage = r.figures.as_ref().unwrap().usage;
    let h = stats.hover_of(Reading::Gpu(r)).unwrap();
    let labels: Vec<_> = h.figures().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["GPU", "VRAM", "Temperature", "Power"]);
    assert_eq!(h.figures()[0].1, percent(usage));
    assert_eq!(h.minute().map(|(minute, _)| minute.len()), Some(60));
    let none = stats.hover_of(Reading::Gpu(GpuReading::default()));
    assert!(none.is_none());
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
    let columns = |h: super::super::Hover| {
        let mut scene = Scene::new();
        let rect = [Point::new(0.0, 0.0), Point::new(156.0, 31.0)];
        let (minute, base) = (h.minute().unwrap(), color.alpha(0.08));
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
        let cpu = columns(system.hover_of(Reading::System(cpu)).unwrap());
        let used = columns(gpu.hover_of(Reading::Gpu(used)).unwrap());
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
        Reading::Gpu(_) => unreachable!(),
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
fn a_long_history_draws_a_column_for_every_pixel_and_a_half_at_most() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let shapes = |duration: f32| {
        let mut c = Config::default();
        c.system.duration = duration;
        let stats = system_of(&c, fit, 13.0);
        let (w, h) = stats.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let mut scene = Scene::new();
        let reading = stats.made_up(100.0);
        with_pen(|pen| stats.draw_card(&mut scene, rect, 1.0, pen, &reading, None));
        scene.shapes.len()
    };
    // Two graphs about a hundred pixels wide, two shapes a column.
    assert!(shapes(300.0) - shapes(20.0) < 2 * 2 * 70);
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

    assert_eq!(g.press_panel(at(300.0), rect), Pressed::Redraw);
    assert_eq!(g.pending.get(), Some(300.0));
    g.drag_power(at(350.0), rect[0]);
    assert_eq!(g.pending.get(), Some(350.0), "a drag picks too");
    g.release_panel();
    g.drag_power(at(400.0), rect[0]);
    assert_eq!(g.pending.get(), Some(350.0), "not once let go");
    assert_eq!(ran(), "", "nothing set yet");

    let [cancel, set] = g.power_buttons(rect[0]);
    let middle = |[a, b]: [Point; 2]| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    assert_eq!(g.press_panel(middle(cancel), rect), Pressed::Redraw);
    assert_eq!(g.pending.get(), None);
    assert!(
        !g.pressable(middle(set), rect),
        "no buttons without a limit picked"
    );

    g.press_panel(at(450.0), rect);
    g.release_panel();
    assert_eq!(g.press_panel(middle(set), rect), Pressed::Redraw);
    assert_eq!(g.pending.get(), None);
    ready(92);
    assert_eq!(ran(), "-i 92 -pl 450\n");
}

/// The heading and the two tiles' marks, the CPU's and the memory's.
#[test]
fn the_stats_tiles_take_the_set() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let stats = system(fit);
    let (w, h) = stats.panel_size();
    let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
    let reading = stats.made_up(100.0);
    let ((), icons) = with_pen(|pen| {
        pen.icons.set = IconSet::Plump;
        drawn(|| stats.draw_card(&mut Scene::new(), rect, 1.0, pen, &reading, None))
    });
    assert!(icons.iter().all(|d| d.set == IconSet::Plump));
    let symbols: Vec<_> = icons.iter().map(|d| d.symbol).collect();
    assert_eq!(symbols[..3], [Symbol::Cpu, Symbol::Cpu, Symbol::Memory]);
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

/// `meter_length` long, as before there were styles, and as thick as the
/// style is.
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
    use crate::widgets::icon_badge::{Corner, Kind, color, corner};
    let [under, over] = with_pen(|pen| [Kind::PowerUnder, Kind::PowerOver].map(|k| color(pen, k)));
    assert_ne!(under, over);
    for (device, limit, want, not) in [(101, 350.0, under, over), (102, 550.0, over, under)] {
        let (scene, icons) = bar_of(&gpu_at_limit(device, limit), None);
        let chip = icons[0];
        let bolt = icons.iter().find(|d| d.symbol == Symbol::Bolt);
        let bolt = bolt.unwrap_or_else(|| panic!("{limit} W"));
        let at = corner(chip.center, chip.side, Corner::TopRight);
        assert_eq!(bolt.center, at, "on the chip's top right");
        let colors: Vec<Rgba> = scene.shapes.iter().map(|s| s.color()).collect();
        assert!(
            colors.contains(&want) && !colors.contains(&not),
            "{limit} W"
        );
    }
}

#[test]
fn at_its_default_the_gpu_shows_no_badge() {
    let (_, icons) = bar_of(&gpu_at_limit(103, 500.0), None);
    assert!(!icons.is_empty());
    assert!(!icons.iter().any(|d| d.symbol == Symbol::Bolt));
}
