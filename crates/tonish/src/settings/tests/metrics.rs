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

/// At half, once and twice the shipped size, on every part of System from
/// its heading: the heading's line, and the room before it, as high as the
/// font makes them, and the part's groups right under it.
#[test]
fn a_part_s_heading_grows_with_the_font_and_its_groups_start_under_it() {
    let system = area("System");
    for size in [6.5, 13.0, 26.0] {
        let font = font("sans-serif", size);
        let k = size / 13.0;
        for part in 0..AREAS[system].parts.len() {
            let s = drawn_at(&font, (system, part), SCREEN);
            assert_eq!(s.m.heading(), k * m().heading());
            assert_eq!(s.m.heading_text(), k * m().heading_text());
            assert_eq!(s.m.section_gap(), k * m().section_gap());
            let laid = s.lay(SCREEN);
            let (_, [h0, h1]) = laid.headings[part];
            assert_eq!(h1.y - h0.y, s.m.heading(), "{part} at {size}");
            let top = (laid.rows.iter())
                .filter(|p| place(p.row.path).1 == part)
                .fold(f32::MAX, |y, p| y.min(p.group[0].y));
            assert_eq!(top, h1.y, "{part} at {size}");
            if part > 0 {
                let bottom = (laid.rows.iter())
                    .filter(|p| place(p.row.path).1 == part - 1)
                    .fold(f32::MIN, |y, p| y.max(p.group[1].y));
                let gap = h0.y - bottom;
                assert!((gap - s.m.section_gap()).abs() < 0.01, "{part} at {size}");
            }
        }
    }
}

/// Every row of every part, in a window as large as the monitor, and at
/// the shipped size in the window as it opens: from the group's inset, short
/// of the control and of the arrow before it, which shows on any row the
/// window changes. A button's word stays inside the button.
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
                            // A button's word, which grows with the font, as
                            // the button does.
                            let words = match p.row.control {
                                Control::Button(word, _) => vec![word],
                                Control::Path(..) => vec![draw::CHOOSE, draw::CHOOSING],
                                _ => Vec::new(),
                            };
                            let [b0, b1] = button_rect(&p);
                            for word in words {
                                let w = with_pen(|pen| pen.width(word, s.m.small()));
                                assert!(
                                    w + 8.0 <= b1.x - b0.x,
                                    "{word} in {family} at {size}: {w} in {}",
                                    b1.x - b0.x
                                );
                            }
                            let label = with_pen(|pen| pen.width(p.row.label, s.m.label()));
                            if label == 0.0 {
                                // A block, or no font to measure in.
                                continue;
                            }
                            let end = label_x(&p) + label;
                            let control = match p.row.control {
                                Control::Slider(sl) if sl.corners.is_some() => {
                                    corners_rect(&p)[0].x
                                }
                                Control::Slider(_) => p.track.0,
                                Control::Text(_) => continue,
                                // On the line under the label's, which
                                // leaves the label the arrow alone to reach.
                                Control::Command(_) => {
                                    let [field, _] = field_rect(&p);
                                    assert!(field.y > p.middle, "{}", p.row.path);
                                    f32::MAX
                                }
                                _ => {
                                    (targets(&p).iter()).fold(f32::MAX, |x, (_, [a, _])| x.min(a.x))
                                }
                            };
                            let arrow = dot_rect(&p)[0].x;
                            assert!(
                                end < arrow && arrow < control,
                                "{} in {family} at {size} in {window:?}: label to {end}, arrow from {arrow}, control from {control}",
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

/// A tab's name, a row's label with its path, and a widget's title in the
/// palette.
#[test]
fn what_was_measured_is_measured_again_in_a_new_font() {
    let (mut s, size) = drawn(&font("sans-serif", 13.0));
    let name = AREAS[0].parts[0].name;
    let general = s.widths[name];
    let path = (s.rows(size).into_iter())
        .map(|p| p.row)
        .find(|r| shows_path(r))
        .unwrap();
    let before = (s.names[path.path], s.titles["clock"]);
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
        let named = pen.width(path.label, m().label())
            + PATH_GAP
            + pen.width(path.path, super::super::draw::path_size(m()));
        let title = pen.width(crate::widgets::title("clock"), m().small());
        (pen.width(name, m().label()), named, title)
    });
    assert_eq!(
        (s.widths[name], s.names[path.path], s.titles["clock"]),
        mono
    );
    if general > 0.0 && mono.0 > 0.0 {
        assert_ne!(general, mono.0, "sans-serif and monospace differ");
        assert_ne!(before, (mono.1, mono.2));
    }
}

/// On every row with a control, in every part, on the row's first line
/// and a gap before where its control starts, so that it is read with the
/// value it drops; on a command's, whose field has a line of its own, at
/// the end of the label's, over the field's end; and on the editor of the
/// bar's widgets, whose words lead it, at the end of their first line,
/// which they stop short of.
#[test]
fn the_arrow_that_drops_a_change_sits_just_before_its_control() {
    let config = Config::default();
    let mut blocks = 0;
    for (a, area) in AREAS.iter().enumerate() {
        for part in 0..area.parts.len() {
            let s = showing(a, part, &config);
            for p in s.rows(SCREEN) {
                let [d0, d1] = dot_rect(&p);
                let middle = (d0.y + d1.y) / 2.0;
                if p.row.label.is_empty() {
                    let end = p.group[1].x - m().inset();
                    assert_eq!(d1.x, end, "{}", p.row.path);
                    assert_eq!(middle, p.top() + m().about_line() / 2.0);
                    let words = s.words(p.row, (p.group[0].x, p.group[1].x));
                    if !p.row.paths().is_empty() {
                        assert!(label_x(&p) + words <= d0.x, "{}", p.row.path);
                        blocks += 1;
                    }
                    continue;
                }
                let start = match p.row.control {
                    Control::Command(_) => field_rect(&p)[1].x + DOT_GAP,
                    _ => control_start(&p),
                };
                assert_eq!(d1.x, start - DOT_GAP, "{}", p.row.path);
                assert_eq!(d1.x - d0.x, DOT, "{}", p.row.path);
                assert_eq!(middle, p.middle, "{}", p.row.path);
            }
        }
    }
    assert!(blocks >= 1, "the editor of the bar's widgets");
    // The control starts at what takes the pointer first: Thickness's
    // slider, a little before its track, and Radius's corners before that.
    let mut s = Settings::default();
    let p = show(&mut s, "bar.thickness");
    let [(Hit::Slider(_), [slider, _])] = targets(&p)[..] else {
        panic!("Thickness is a slider");
    };
    assert_eq!(control_start(&p), slider.x);
    assert!(slider.x < p.track.0);
    let p = show(&mut s, "bar.radius");
    assert_eq!(control_start(&p), corners_rect(&p)[0].x);
    assert!(control_start(&p) < p.track.0);
}
