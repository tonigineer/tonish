//! The motions' part, beside the animation of what the motion under the
//! pointer does, and what the window draws at every size.

use super::*;

const MOTION: &str = "Motion";

/// The settings on the motions' part, as drawn with the shipped settings.
fn motions() -> Settings {
    let (area, part) = place("animation.detaching.distance");
    assert_eq!(AREAS[area].parts[part].name, MOTION);
    showing(area, part, &Config::default())
}

#[test]
fn it_shows_the_motions_and_what_the_one_under_the_pointer_does() {
    let mut s = motions();
    let config = Config::default();
    let rows = s.rows(SCREEN);
    assert_eq!(rows.len(), s.shown_rows().len());
    for p in &rows {
        let start = p.group[0].x + m().inset() + 80.0;
        let control = match p.row.control {
            // What takes the pointer reaches a little past its track.
            Control::Slider(_) => p.track.0,
            _ => (targets(p).iter()).fold(f32::MAX, |x, (_, [a, _])| x.min(a.x)),
        };
        assert!(control >= start, "{} starts at {control}", p.row.path);
    }
    // The animation is at the top of the column, right under the motions'
    // heading, past the parts before theirs, and every group of theirs is
    // under it.
    let column = s.column(SCREEN);
    let laid = s.lay(SCREEN);
    let stage = laid.stages[0].1;
    assert!(stage[0].x == column.0 && stage[1].x <= column.1);
    let (_, heading) = (laid.headings.iter())
        .find(|&&(part, _)| part == s.part_index())
        .unwrap();
    assert_eq!(stage[0].y, heading[1].y);
    for (title, [g0, g1]) in &laid.groups {
        assert_eq!((g0.x, g1.x), column, "{title}");
        let apart = g0.y >= stage[1].y || g1.y <= heading[0].y;
        assert!(apart, "{title} over the animation");
    }
    // It follows the pointer from motion to motion, and stays as the
    // pointer goes to read about it or to a setting with no animation.
    let full = window(SCREEN);
    let focused = |s: &Settings| s.focused(s.part_index()).unwrap().0.path;
    assert_eq!(focused(&s), "animation");
    let second = s.placed(SCREEN, "animation.detaching.distance").unwrap();
    let on = (second.group[0].x + m().inset() + 10.0, second.middle);
    assert!(s.hover(Some(on), full, &none()));
    assert_eq!(focused(&s), second.row.path);
    s.hover(Some((stage[0].x + 10.0, stage[0].y + 10.0)), full, &none());
    assert_eq!(focused(&s), second.row.path);
    let frames = s.placed(SCREEN, "animation.max_fps").unwrap();
    s.hover(
        Some((frames.group[0].x + 20.0, frames.middle)),
        full,
        &none(),
    );
    assert_eq!(focused(&s), second.row.path);
    // A press on the part's tab from another shows what its first motion
    // does, from then.
    let mut s = showing(place("animation").0, 0, &config);
    assert!(
        s.focused(place("animation").1).unwrap().1.is_none(),
        "{}",
        s.part().name
    );
    let (_, tab) = (s.tab_rects(SCREEN).into_iter())
        .find(|(i, _)| s.area().parts[*i].name == MOTION)
        .unwrap();
    assert_eq!(
        s.press(amid(tab), full, &config, SCREEN, &none()),
        Response::Redraw
    );
    let (row, since) = s.focused(s.part_index()).unwrap();
    assert!(row.path == "animation" && since.is_some());
}

#[test]
fn the_motions_animation_runs_only_while_in_sight() {
    let config = Config::default();
    let short = (980.0, 360.0);
    let draw = |s: &mut Settings| {
        drawn_in(s, short, &config, &none(), IconSet::Solar);
    };
    // No other part has one.
    let mut s = Settings::default();
    draw(&mut s);
    assert!(!s.animating());
    let mut s = motions();
    draw(&mut s);
    assert!(s.animating());
    // Scrolled up out of the window, or down to the parts before the
    // motions', it stops.
    let laid = s.lay(short);
    let (start, [v0, _]) = (s.scrolled().at, s.view(short));
    let below = start + laid.stages[0].1[1].y - v0.y;
    assert!(laid.run.most() > below, "it scrolls out of sight");
    for at in [laid.run.most(), 0.0] {
        *s.scrolled_mut() = still(at);
        draw(&mut s);
        assert!(!s.animating(), "scrolled {at}");
    }
    *s.scrolled_mut() = still(start);
    draw(&mut s);
    assert!(s.animating());
    // And under what the search found.
    s.query = "scale".into();
    draw(&mut s);
    assert!(!s.animating());
}

/// In a window the liquid's settings don't fit in, its animation is held at
/// the top of the room as they scroll away under it, where it takes the
/// pointer from them, until the part ends.
#[test]
fn the_liquid_s_animation_stays_in_sight_of_every_one_of_its_sliders() {
    let config = Config::default();
    let size = (980.0, 700.0);
    let (area, part) = place("animation.detaching.kick");
    let mut s = showing(area, part, &config);
    let [v0, v1] = s.view(size);
    let natural = s.lay(size);
    let of = |laid: &crate::settings::layout::Laid| {
        let (_, stage) = laid.stages.iter().find(|(of, _)| *of == part).unwrap();
        *stage
    };
    let start = natural.start(part);
    *s.scrolled_mut() = still(start);
    assert!(s.lay(size).held.is_none(), "where its part starts");
    let mut under = 0;
    for down in (0..).map(|k| 20.0 * k as f32) {
        *s.scrolled_mut() = still(start + down);
        let laid = s.lay(size);
        let stage = of(&laid);
        assert!(stage[0].y >= v0.y - 0.01 && stage[1].y < v1.y, "{down}");
        for p in laid.rows.iter().filter(|p| place(p.row.path).1 == part) {
            let on = (p.group[0].x + 20.0, p.middle);
            if p.middle <= v0.y || p.middle >= v1.y {
                continue;
            }
            let hidden = laid.held.is_some_and(|[_, b]| p.middle < b.y);
            under += hidden as usize;
            let found = s.row_at(on, size).map(|r| r.path);
            assert_eq!(found, (!hidden).then_some(p.row.path), "{down}");
        }
        if start + down >= laid.run.most() {
            break;
        }
    }
    assert!(under > 0, "rows scroll under it");
    // The presets' takes too much of the room to hold.
    let (_, motion) = place("animation");
    *s.scrolled_mut() = still(natural.start(motion) + 200.0);
    assert!(s.lay(size).held.is_none());
}

#[test]
fn the_groups_come_under_the_animation() {
    let mut s = Settings::default();
    let wobble = show_on(&mut s, FLOATING, "animation.wobble.amount");
    *s.scrolled_mut() = Scroll::default();
    let wobble_top = s.placed(FLOATING, wobble.row.path).unwrap().group[0].y;
    let stage = s.lay(FLOATING).stages[0].1;
    assert!(stage[1].x - stage[0].x <= STAGE);
    assert!(stage[1].y <= wobble_top);
}

#[test]
fn a_slider_held_keeps_its_animation_as_the_drag_goes() {
    let config = Config::default();
    let mut s = Settings::default();
    let full = window(SCREEN);
    let distance = show_on(&mut s, SCREEN, "animation.detaching.distance");
    let below = s.placed(SCREEN, "animation.detaching.pull").unwrap();
    let (x0, _) = distance.track;
    let on = (x0 + 20.0, distance.middle);
    s.hover(Some(on), full, &none());
    s.press(on, full, &config, SCREEN, &none());
    assert!(s.holding());
    let dragged = (x0 + 60.0, below.middle);
    s.drag(dragged, full);
    s.hover(Some(dragged), full, &none());
    assert_eq!(
        s.focused(s.part_index()).unwrap().0.path,
        "animation.detaching.distance"
    );
    s.release(&config);
    s.hover(Some(dragged), full, &none());
    assert_eq!(
        s.focused(s.part_index()).unwrap().0.path,
        "animation.detaching.pull"
    );
}

/// Every part of every area, with each of its motions shown in turn,
/// from a window as large as the monitor down to the least the settings
/// lay out for: nothing is drawn past the window's sides.
#[test]
fn what_the_settings_draw_stays_in_the_window() {
    let config = Config::default();
    for size in [SCREEN, FLOATING, NARROW, (420.0, 360.0)] {
        for (a, area) in AREAS.iter().enumerate() {
            for part in 0..area.parts.len() {
                let mut s = showing(a, part, &config);
                let motions: Vec<_> = (s.shown_rows().into_iter())
                    .filter(|r| crate::settings::demo::shows(r.path))
                    .map(|r| Some(r.path))
                    .collect();
                for motion in motions.into_iter().chain([None]) {
                    let start = Instant::now();
                    s.focus = motion.map(|path| (path, start)).into_iter().collect();
                    let mut scene = Scene::new();
                    let later = start + std::time::Duration::from_millis(1500);
                    with_pen(|pen| {
                        let card = window(size);
                        s.draw(&mut scene, card, 1.0, &config, SCREEN, &none(), pen, later)
                    });
                    for shape in &scene.shapes {
                        let [p0, p1] = shape.bounds();
                        let on = p0.x >= -2.0
                            && p0.y >= -2.0
                            && p1.x <= size.0 + 2.0
                            && p1.y <= size.1 + 2.0;
                        let of = (area.name, area.parts[part].name, motion);
                        assert!(on, "{of:?} in {size:?}: {p0:?} {p1:?}");
                    }
                }
            }
        }
    }
}

/// A motion's slider let go shows the motion as it was beside it as it is,
/// until the setting is reset or the pointer goes to another motion.
#[test]
fn a_motion_let_go_is_compared_with_what_it_was_until_reset_or_another_is_looked_at() {
    let config = Config::default();
    let full = window(SCREEN);
    let mut s = Settings::default();
    let wobble = "animation.wobble.amount";
    let was = Value::Number(config.animation.wobble.amount);
    let slide = |s: &mut Settings| {
        let p = show_on(s, SCREEN, wobble);
        let at = (p.track.1, p.middle);
        s.press(at, full, &config, SCREEN, &none());
        assert!(s.held(wobble).is_some(), "compared while held");
        s.release(&config);
        p
    };
    let p = slide(&mut s);
    assert_eq!(s.changed, Some((wobble, was.clone())));
    // Read about, or left for a setting with no animation, it stays.
    s.hover(Some((p.group[0].x + 20.0, p.middle)), full, &none());
    assert_eq!(s.changed, Some((wobble, was.clone())));
    // Reset from the card, which describes the row just read about, there
    // is nothing left to compare.
    let changes = {
        let mut c = Changes::default();
        c.set(wobble, Value::Number(2.0));
        c
    };
    let reset = (s.card(SCREEN, &changes)).and_then(|d| d.reset);
    let reset = amid(reset.expect("Reset on the card"));
    assert!(matches!(
        s.press(reset, full, &config, SCREEN, &changes),
        Response::Unset(_)
    ));
    assert_eq!(s.changed, None);
    // Another motion looked at drops it too.
    slide(&mut s);
    let other = show_on(&mut s, SCREEN, "animation.ripples.height");
    s.hover(Some((other.group[0].x + 20.0, other.middle)), full, &none());
    assert_eq!(s.changed, None);
}
