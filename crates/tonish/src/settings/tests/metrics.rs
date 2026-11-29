//! The settings' sizes, which grow with the font, and their labels, which
//! keep clear of their controls whatever the font.

use super::*;
use crate::config::Font;

fn font(family: &str, size: f32) -> Font {
    Font {
        family: family.into(),
        size,
        weight: 400,
    }
}

/// Part `part` of area `area` drawn once in `font`, which measures the
/// names and the lines in it, in a window `size` large.
fn drawn_at(font: &Font, (area, part): (usize, usize), size: (f32, f32)) -> Settings {
    let config = Config {
        font: font.clone(),
        ..Config::default()
    };
    let mut s = showing(area, part, &config);
    let mut scene = Scene::new();
    with_pen(|pen| {
        pen.fonts.choose(&config.font);
        let now = Instant::now();
        s.draw(
            &mut scene,
            window(size),
            1.0,
            &config,
            SCREEN,
            &none(),
            pen,
            now,
        )
    });
    s
}

/// As [`drawn_at`], the first part, in a window as large as the monitor.
fn drawn(font: &Font) -> (Settings, (f32, f32)) {
    (drawn_at(font, (0, 0), SCREEN), SCREEN)
}

#[test]
fn the_sizes_grow_with_the_font_within_half_and_twice_its_size() {
    let big = Metrics::new(&font("sans-serif", 19.5));
    assert_eq!((big.row(), big.label()), (51.0, 18.0));
    let huge = Metrics::new(&font("sans-serif", 99.0));
    assert_eq!(huge.row(), 2.0 * m().row());
    let (s, _) = drawn(&font("sans-serif", 26.0));
    assert_eq!(
        s.m.row(),
        2.0 * m().row(),
        "the settings lay out at their font"
    );
}

/// Every row of every part, in a window as large as the monitor, and at
/// the shipped size in the window as it opens.
#[test]
fn a_label_never_reaches_its_control_whatever_the_font_and_its_size() {
    for family in ["sans-serif", "serif", "monospace"] {
        for size in [8.0, 13.0, 18.0, 24.0] {
            let font = font(family, size);
            for (a, area) in AREAS.iter().enumerate() {
                for part in 0..area.parts.len() {
                    // As it opens, at the shipped size alone: a larger font
                    // wants a wider window.
                    let floating = (size == 13.0).then_some(FLOATING);
                    for window in [SCREEN].into_iter().chain(floating) {
                        let s = drawn_at(&font, (a, part), window);
                        for p in s.rows(window) {
                            let label = with_pen(|pen| pen.width(p.row.label, s.m.label()));
                            if label == 0.0 {
                                // A block, or no font to measure in.
                                continue;
                            }
                            let end = p.group[0].x + s.m.lead() + p.indent + label;
                            let control = match p.row.control {
                                Control::Slider(sl) if sl.corners.is_some() => {
                                    corners_rect(&p)[0].x
                                }
                                Control::Slider(_) => p.track.0,
                                Control::Text(_) => continue,
                                _ => {
                                    (targets(&p).iter()).fold(f32::MAX, |x, (_, [a, _])| x.min(a.x))
                                }
                            };
                            assert!(
                                end < control,
                                "{} in {family} at {size} in {window:?}: label to {end}, control from {control}",
                                p.row.path
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Whatever their labels, so that they read down the column as one.
#[test]
fn the_sliders_tracks_in_a_column_start_together() {
    let config = Config::default();
    let mut columns = 0;
    for (a, area) in AREAS.iter().enumerate() {
        for part in 0..area.parts.len() {
            let s = showing(a, part, &config);
            let rows = s.rows(size());
            let mut tracks: HashMap<(u32, u32), Vec<f32>> = HashMap::new();
            for p in &rows {
                if matches!(p.row.control, Control::Slider(_)) {
                    let across = (p.group[0].x.to_bits(), p.group[1].x.to_bits());
                    tracks.entry(across).or_default().push(p.track.0);
                }
            }
            for tracks in tracks.values() {
                assert!(tracks.iter().all(|&t| t == tracks[0]), "{tracks:?}");
                columns += 1;
            }
        }
    }
    assert!(columns > 10);
}

#[test]
fn what_was_measured_is_measured_again_in_a_new_font() {
    let (mut s, size) = drawn(&font("sans-serif", 13.0));
    let name = AREAS[0].parts[0].name;
    let general = s.widths[name];
    let config = Config {
        font: font("monospace", 13.0),
        ..Config::default()
    };
    let card = window(size);
    let mut scene = Scene::new();
    let mono = with_pen(|pen| {
        pen.fonts.choose(&config.font);
        s.draw(
            &mut scene,
            card,
            1.0,
            &config,
            SCREEN,
            &none(),
            pen,
            Instant::now(),
        );
        pen.width(name, m().label())
    });
    assert_eq!(s.widths[name], mono);
    if general > 0.0 && mono > 0.0 {
        assert_ne!(general, mono, "sans-serif and monospace differ");
    }
}

#[test]
fn the_arrow_that_drops_a_change_keeps_room_on_either_side() {
    let mut s = Settings::default();
    let p = show(&mut s, "bar.thickness");
    let [a, b] = dot_rect(&p);
    let x0 = p.group[0].x;
    let middle = (a.x + b.x) / 2.0;
    assert_eq!(middle - x0, m().lead() / 2.0, "halfway to the label");
    // The arrow is some 10 across.
    assert!(middle - 5.0 - x0 >= 8.0 && x0 + m().lead() - (middle + 5.0) >= 8.0);
}
