//! The settings' sizes, which grow with the font, and their labels, which
//! keep clear of their controls whatever the font.

use super::*;
use crate::config::Font;
use crate::icons::symbols::Symbol;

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
    measure(&mut s, font, size);
    s
}

/// What `s` shows drawn once in `font`, which measures the names and the
/// lines in it, in a window `size` large.
fn measure(s: &mut Settings, font: &Font, size: (f32, f32)) {
    let config = Config {
        font: font.clone(),
        ..Config::default()
    };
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
        );
    });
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
                            let [arrow, to] = arrow_rect(&p).map(|a| a.x);
                            assert!(
                                end < arrow && to <= control,
                                "{} in {family} at {size} in {window:?}: label to {end}, arrow from {arrow} to {to}, control from {control}",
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

/// Every page in `font`, each drawn once in a window `size` large, which
/// measures its labels in that font, by what it is: each part of every
/// area, and what a search found, which comes from every area.
fn pages(font: &Font, size: (f32, f32)) -> Vec<(String, Settings)> {
    let mut pages = Vec::new();
    for (a, area) in AREAS.iter().enumerate() {
        for part in 0..area.parts.len() {
            let name = format!("{} › {}", area.name, area.parts[part].name);
            pages.push((name, drawn_at(font, (a, part), size)));
        }
    }
    let mut found = drawn_at(font, (0, 0), size);
    super::search::search(&mut found, "s");
    measure(&mut found, font, size);
    assert!(
        found.rows(size).len() > 50,
        "the search finds rows of every kind"
    );
    pages.push(("the search".into(), found));
    pages
}

/// In a window without the room for the card, on every page and the
/// search's, at any width and font size: the arrows of the rows with a
/// label end in one column, a gap before the page's leftmost control on a
/// label's line, so that they read down the page as one. A label that
/// reaches past the column keeps its arrow just after it. A command's
/// field has a line of its own, which leaves its label's line to the
/// arrow, in the column too. A block, whose words lead it, has its arrow
/// at the end of their first line, which they stop short of.
#[test]
fn the_arrows_of_a_page_stand_in_one_column_before_its_controls() {
    let (mut after, mut commands, mut blocks) = (0, 0, 0);
    for size in [6.5, 13.0, 26.0] {
        for (page, s) in pages(&font("sans-serif", size), FLOATING) {
            let m = s.m;
            for width in (420..=1920).step_by(100) {
                let window = (width as f32, 900.0);
                let rows = s.rows(window);
                let column = (rows.iter())
                    .filter(|p| !p.row.label.is_empty())
                    .filter(|p| !matches!(p.row.control, Control::Command(_)))
                    .map(|p| control_start(p) - ARROW_GAP)
                    .reduce(f32::min);
                for p in &rows {
                    let of = format!("{} on {page} at {size} in {window:?}", p.row.path);
                    let [a0, a1] = arrow_rect(p);
                    assert_eq!(a1.x - a0.x, ARROW, "{of}");
                    if p.row.label.is_empty() {
                        assert_eq!(a1.x, p.group[1].x - m.inset(), "{of}");
                        assert_eq!((a0.y + a1.y) / 2.0, p.top() + m.about_line() / 2.0);
                        let words = s.words(p.row, (p.group[0].x, p.group[1].x));
                        if !p.row.paths().is_empty() {
                            assert!(label_x(p) + words <= a0.x, "{of}");
                            blocks += 1;
                        }
                        continue;
                    }
                    assert_eq!((a0.y + a1.y) / 2.0, p.middle, "{of}");
                    let label = label_x(p) + s.widths[p.row.label];
                    assert!(label + ARROW_GAP <= a0.x + 0.01, "{of}: label to {label}");
                    let end = match p.row.control {
                        Control::Command(_) => {
                            commands += 1;
                            column.unwrap_or(p.group[1].x - m.inset())
                        }
                        _ => column.expect("a row with a label sets the column"),
                    };
                    if a1.x == end {
                        continue;
                    }
                    assert_eq!(a1.x, label + ARROW_GAP + ARROW, "{of}: {end}");
                    assert!(end < a1.x, "{of}");
                    // At the shipped size, from the width the window opens
                    // at, no label reaches so far.
                    assert!(size != 13.0 || window.0 < FLOATING.0, "{of}: {end}");
                    after += 1;
                }
            }
        }
    }
    assert!(blocks >= 1, "the editor of the bar's widgets");
    assert!(commands >= 1, "a command's row");
    assert!(after >= 1, "a label that reaches past the column");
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

/// Beside the card, on every page and the search's, at any font size:
/// the arrow of each changed row stands in its group's margin, between the
/// group's edge and its label or a badge's tile, the arrows of a page in
/// one column whatever their rows hold, and level with the row's first
/// line, its label's or a block's words'. It is drawn there, as large as
/// the margin's font makes it.
#[test]
fn beside_the_card_every_arrow_stands_in_its_group_s_margin() {
    let (mut blocks, mut badges, mut hanging) = (0, 0, 0);
    for (size, window) in [(6.5, SCREEN), (13.0, SCREEN), (26.0, (3840.0, 2160.0))] {
        let font = font("sans-serif", size);
        let config = Config {
            font: font.clone(),
            ..Config::default()
        };
        for (page, mut s) in pages(&font, window) {
            let m = s.m;
            assert!(s.beside(window), "{page} at {size}");
            let mut changes = Changes::default();
            for p in s.rows(window) {
                for path in p.row.paths() {
                    changes.set(path, (p.row.get)(&config));
                }
            }
            let (_, icons) = drawn_in(&mut s, window, &config, &changes, IconSet::Tonish);
            let rows = s.rows(window);
            let column = s.column(window).0 + m.inset() / 2.0;
            for p in rows.iter().filter(|p| p.row.set_here(&changes)) {
                let of = format!("{} on {page} at {size}", p.row.path);
                let [a, b] = margin_arrow_rect(p);
                assert_eq!((a.x + b.x) / 2.0, column, "{of}");
                assert_eq!(
                    (b.x - a.x, b.y - a.y),
                    (m.margin_arrow(), m.margin_arrow()),
                    "{of}"
                );
                assert!(
                    a.x >= p.group[0].x && b.x <= p.group[0].x + m.inset(),
                    "{of}"
                );
                assert!(b.x <= label_x(p), "{of}");
                if let Control::Badge(_) = p.row.control {
                    assert!(b.x <= tile_rect(p)[0].x, "{of}");
                    badges += 1;
                }
                if p.indent > 0.0 {
                    hanging += 1;
                }
                let line = if p.row.label.is_empty() {
                    blocks += 1;
                    p.top() + m.about_line() / 2.0
                } else {
                    p.middle
                };
                assert_eq!((a.y + b.y) / 2.0, line, "{of}");
            }
            // Each in sight, drawn in its row's margin, and none elsewhere.
            let undo: Vec<_> = (icons.iter())
                .filter(|i| i.symbol == Symbol::Undo)
                .collect();
            // But on About, whose boards set nothing.
            let set = rows.iter().any(|p| p.row.set_here(&changes));
            assert_eq!(undo.is_empty(), !set, "{page} at {size}");
            for icon in undo {
                let of = format!("{:?} on {page} at {size}", icon.center);
                assert_eq!(
                    (icon.center.x, icon.side),
                    (column, m.margin_arrow()),
                    "{of}"
                );
                let row = (rows.iter()).find(|p| inside([icon.center; 2], margin_arrow_rect(p)));
                assert!(row.is_some_and(|p| p.row.set_here(&changes)), "{of}");
            }
        }
    }
    assert!(
        blocks >= 3 && badges >= 3 && hanging >= 3,
        "{blocks} {badges} {hanging}"
    );
}
