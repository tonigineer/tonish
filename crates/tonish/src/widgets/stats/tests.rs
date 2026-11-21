use renderer::{Point, Rgba};

use super::*;
use crate::config::Config;
use crate::icons::sets::IconSet;
use crate::icons::symbols::drawn;
use crate::testing::with_pen;

fn system(fit: Fit) -> Stats {
    system_of(&Config::default(), fit, 13.0)
}

fn gpu(fit: Fit) -> Stats {
    gpu_of(&Config::default(), fit, 13.0)
}

/// With `c`'s icons, at the text size `size`.
fn system_of(c: &Config, fit: Fit, size: f32) -> Stats {
    let symbols = Symbols::from_config(c);
    with_pen(|pen| Stats::system(&c.system, &symbols, fit, size, pen.fonts))
}

fn gpu_of(c: &Config, fit: Fit, size: f32) -> Stats {
    let symbols = Symbols::from_config(c);
    with_pen(|pen| Stats::gpu(&c.gpu, &symbols, fit, size, pen.fonts))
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

/// The widgets with each way the bar can show their figures.
fn every_look(fit: Fit) -> Vec<Stats> {
    let mut all = Vec::new();
    for label in [Label::Icon, Label::Text, Label::None] {
        for meter in [Meter::Beside, Meter::Under, Meter::Upright, Meter::None] {
            for values in [true, false] {
                let mut c = Config::default();
                (c.system.label, c.system.meter, c.system.values) = (label, meter, values);
                (c.gpu.label, c.gpu.meter, c.gpu.values) = (label, meter, values);
                c.gpu.meter_length = 60.0;
                all.push(system_of(&c, fit, 13.0));
                all.push(gpu_of(&c, fit, 13.0));
            }
        }
    }
    all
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
    let (cpu, history) = (r.cpu, r.history.clone());
    let memory = crate::units::gib_of(r.memory.used(), r.memory.total);
    let h = stats.hover_of(Reading::System(r)).unwrap();
    let [(_, lead), (_, mem), _] = h.figures()[..] else {
        panic!("{:?}", h.figures());
    };
    assert_eq!((lead, mem), (percent(cpu).as_str(), memory.as_str()));
    let labels: Vec<_> = h.figures().iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["CPU", "Memory", "Load"]);
    let firsts: Vec<_> = history.iter().map(|r| r.unwrap().0).collect();
    assert_eq!(h.trend_values(), Some(&firsts[..]));
    let mut young = SystemReading::made_up(100.0, 30, 2.0);
    young.history[..20].fill(None);
    let h = stats.hover_of(Reading::System(young)).unwrap();
    assert_eq!(h.trend_values(), Some(&firsts[20..]));
    let unread = stats.hover_of(Reading::System(SystemReading::default()));
    let unread = unread.unwrap();
    assert_eq!(unread.figures(), [("CPU", "reading…")]);
    assert!(unread.trend_values().is_none());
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
    assert_eq!(h.trend_values().map(<[f32]>::len), Some(60));
    let none = stats.hover_of(Reading::Gpu(GpuReading::default()));
    assert!(none.is_none());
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
