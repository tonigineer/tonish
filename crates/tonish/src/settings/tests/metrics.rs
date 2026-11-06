//! The panel's sizes, which grow with the font, and its labels, which keep
//! clear of their controls whatever the font.

use super::*;
use crate::config::Font;

fn font(family: &str, size: f32) -> Font {
    Font {
        family: family.into(),
        size,
        weight: 400,
    }
}

/// Drawn once, which measures the names and labels in `font`, on a card as
/// large as the panel is at that font, every section unfolded.
fn drawn(font: &Font) -> (Settings, (f32, f32)) {
    let config = Config {
        font: font.clone(),
        ..Config::default()
    };
    let size = card_size(font);
    let mut s = Settings::default();
    for tab in 0..PAGES[0].tabs.len() {
        s.open.insert((0, tab));
    }
    let card = [Point::new(0.0, 0.0), Point::new(size.0, size.1)];
    let mut scene = Scene::new();
    with_pen(|pen| {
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
        )
    });
    (s, size)
}

#[test]
fn the_panel_grows_with_the_font_within_half_and_twice_its_size() {
    assert_eq!(card_size(&font("sans-serif", 13.0)), (560.0, 400.0));
    assert_eq!(card_size(&font("sans-serif", 26.0)), (1120.0, 800.0));
    assert_eq!(card_size(&font("sans-serif", 99.0)), (1120.0, 800.0));
    assert_eq!(card_size(&font("sans-serif", 1.0)), (280.0, 200.0));
    let big = Metrics::new(&font("sans-serif", 19.5));
    assert_eq!((big.row(), big.label()), (51.0, 18.0));
    let (s, _) = drawn(&font("sans-serif", 26.0));
    assert_eq!(s.m.row(), 2.0 * m().row(), "the panel lays out at its font");
}

#[test]
fn a_label_never_reaches_its_control_whatever_the_font_and_its_size() {
    for family in ["sans-serif", "serif", "monospace"] {
        for size in [8.0, 13.0, 18.0, 24.0] {
            let (s, card) = drawn(&font(family, size));
            for p in s.rows(card) {
                let label = s.labels[p.row.path];
                if label == 0.0 {
                    // No font to measure in.
                    return;
                }
                let end = p.group[0].x + s.m.lead() + label;
                let two_lines = p.label_y < p.middle;
                let control = match p.row.control {
                    Control::Slider(sl) if sl.corners.is_some() => corners_rect(&p)[0].x,
                    Control::Slider(_) => p.track.0,
                    Control::Text { .. } => continue,
                    _ => (targets(&p).iter()).fold(f32::MAX, |x, (_, [a, _])| x.min(a.x)),
                };
                assert!(
                    two_lines || end < control,
                    "{} in {family} at {size}: label to {end}, control from {control}",
                    p.row.path
                );
            }
        }
    }
}

#[test]
fn a_row_whose_label_and_control_do_not_fit_side_by_side_takes_two_lines() {
    let mut s = Settings::default();
    let (_, animations) = place("animation");
    unfold(&mut s, animations);
    let preset = |s: &Settings| s.placed(size(), "animation").unwrap();
    let one = preset(&s);
    assert_eq!((one.label_y, one.height), (one.middle, m().row()));
    s.labels.insert("animation", 200.0);
    let two = preset(&s);
    assert!(two.label_y < two.middle);
    assert_eq!(two.height, m().label_line() + 4.0 + m().row());
    // The arrow that drops a change goes with the label.
    let [a, b] = dot_rect(&two);
    assert_eq!((a.y + b.y) / 2.0, two.label_y);
}

#[test]
fn the_sliders_tracks_start_together_after_the_page_s_longest_label() {
    let mut s = Settings::default();
    for tab in 0..PAGES[0].tabs.len() {
        s.open.insert((0, tab));
    }
    s.labels.insert("animation.max_fps", 150.0);
    let rows = s.rows(size());
    let tracks: Vec<_> = (rows.iter())
        .filter(|p| matches!(p.row.control, Control::Slider(_)) && p.label_y == p.middle)
        .map(|p| p.track.0)
        .collect();
    let x0 = rows[0].group[0].x;
    assert!(tracks.iter().all(|&t| t == tracks[0]), "{tracks:?}");
    assert!(tracks[0] >= x0 + m().lead() + 150.0 + m().label_gap());
}

#[test]
fn what_was_measured_is_measured_again_in_a_new_font() {
    let (mut s, size) = drawn(&font("sans-serif", 13.0));
    let general = s.widths["General"];
    let config = Config {
        font: font("monospace", 13.0),
        ..Config::default()
    };
    let card = [Point::new(0.0, 0.0), Point::new(size.0, size.1)];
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
        pen.width("General", m().label())
    });
    assert_eq!(s.widths["General"], mono);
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
