use renderer::Point;

use super::*;
use crate::config::Config;
use crate::testing::with_pen;

fn system(fit: Fit) -> Stats {
    let c = Config::default();
    with_pen(|pen| Stats::system(&c.system, fit, 13.0, pen.fonts))
}

fn gpu(fit: Fit) -> Stats {
    let c = Config::default();
    with_pen(|pen| Stats::gpu(&c.gpu, fit, 13.0, pen.fonts))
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

#[test]
fn the_bar_shows_each_figure_inside_its_length_and_the_bar_on_either_edge() {
    let center = Point::new(500.0, 22.0);
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let fit = Fit::new(orientation, 40.0);
        for stats in [system(fit), gpu(fit)] {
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
                    |scene| with_pen(|pen| stats.draw_shares(scene, center, pen, shares)),
                    room,
                );
                assert!(n >= 4, "{orientation:?}: {n} shapes");
            }
        }
    }
}

#[test]
fn a_bar_with_neither_figure_still_shows_its_mark() {
    let mut c = Config::default();
    (c.system.cpu, c.system.memory) = (false, false);
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let none = with_pen(|pen| Stats::system(&c.system, fit, 13.0, pen.fonts));
    let both = system(fit);
    assert!(none.length() > 0.0 && none.length() < both.length());
    let center = Point::new(100.0, 22.0);
    let mut scene = Scene::new();
    with_pen(|pen| none.draw_shares(&mut scene, center, pen, Some([0.5, 0.5])));
    assert_eq!(scene.shapes.len(), 2, "the mark alone");
    c.system.cpu = true;
    let one = with_pen(|pen| Stats::system(&c.system, fit, 13.0, pen.fonts));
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
        let (w, h) = stats.panel_size_of(&reading);
        let rect = [Point::new(50.0, 60.0), Point::new(50.0 + w, 60.0 + h)];
        let n = drawn_inside(
            |scene| with_pen(|pen| stats.draw_card_reading(scene, rect, 1.0, pen, reading)),
            rect,
        );
        assert!(n >= 2);
    }
}

#[test]
fn a_panel_grows_with_the_bar_s_text_and_keeps_its_size_as_figures_come() {
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let c = Config::default();
    let small = system(fit);
    let large = with_pen(|pen| Stats::system(&c.system, fit, 26.0, pen.fonts));
    let (w, h) = small.panel_size_of(&Reading::System(SystemReading::default()));
    assert_eq!(large.panel_size_of(&small.made_up(5.0)), (2.0 * w, 2.0 * h));
    assert_eq!(small.panel_size_of(&small.made_up(5.0)), (w, h));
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

#[test]
fn figures_read_as_the_panel_shows_them() {
    assert_eq!(percent(0.071), "7%");
    assert_eq!(percent(1.7), "100%");
    assert_eq!(gib(11_596_411_699), "10.8 GiB");
    assert_eq!(gib(512 << 20), "512 MiB");
    assert_eq!(gib(250 << 30), "250 GiB");
    assert_eq!(share(1, 4), 0.25);
    assert_eq!(share(1, 0), 0.0);
}

#[test]
fn a_made_up_reading_follows_the_pace_it_is_read_at() {
    let mut c = Config::default();
    c.system.sample = 2.0;
    let fit = Fit::new(Orientation::Horizontal, 40.0);
    let stats = with_pen(|pen| Stats::system(&c.system, fit, 13.0, pen.fonts));
    let shares = |t: f32| Stats::shares_of(&stats.made_up(t));
    assert_eq!(shares(10.1), shares(11.9), "one reading for two seconds");
    assert_ne!(shares(10.1), shares(12.1));
    match stats.made_up(10.0) {
        Reading::System(s) => assert_eq!(s.history.len(), stats.graph),
        Reading::Gpu(_) => unreachable!(),
    }
}
