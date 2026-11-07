//! The settings filling the monitor, beside the animation of what the
//! setting under the pointer does.

use super::*;

#[test]
fn filling_the_monitor_keeps_the_section_read_at_the_top_but_not_on_another_page() {
    let config = Config::default();
    let mut s = Settings::default();
    scroll_to(&mut s, size(), 3);
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    s.press(
        middle(full_rect(m(), size().0)),
        card(),
        &config,
        SCREEN,
        &none(),
    );
    // The card grows over a few frames, the rows taller with what each
    // does, and the section stays.
    for size in [size(), (1200.0, 700.0), SCREEN] {
        let card = [Point::new(0.0, 0.0), Point::new(size.0, size.1)];
        let mut scene = Scene::new();
        with_pen(|pen| {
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
        assert_eq!(s.tab(size), 3, "on {size:?}");
    }
    // Another page has a scroll of its own, which the section kept here
    // is not of.
    let [p0, _] = card();
    let (x, y) = middle(page_rect(m(), 1, size().1));
    s.press((x - p0.x, y - p0.y), full, &config, SCREEN, &none());
    assert_eq!((s.page, s.keep), (1, None));
}

#[test]
fn filling_the_monitor_it_shows_the_page_and_what_the_setting_under_the_pointer_does() {
    let mut s = Settings::default();
    let config = Config::default();
    assert_eq!(
        press(&mut s, middle(full_rect(m(), size().0)), &config),
        Response::Full(true)
    );
    // Its sections folded, it shows their headings only, and no animation
    // runs; unfolded, the page's rows, with room for their labels and
    // controls.
    assert!(s.full() && !s.animating());
    assert!(s.rows(SCREEN).is_empty());
    for tab in 0..PAGES[0].tabs.len() {
        s.open.insert((0, tab));
    }
    let rows = s.rows(SCREEN);
    assert_eq!(rows.len(), s.page_rows().count());
    for p in &rows {
        let start = p.group[0].x + m().inset() + 80.0;
        let control = match p.row.control {
            // What takes the pointer reaches a little past its track.
            Control::Slider(_) => p.track.0,
            _ => (targets(p).iter()).fold(f32::MAX, |x, (_, [a, _])| x.min(a.x)),
        };
        assert!(control >= start, "{} starts at {control}", p.row.path);
        assert!(p.lines > 0 && p.height > m().row(), "{}", p.row.path);
    }
    // The groups fill two columns, side by side, the gap between them as
    // between two groups down a column.
    let columns = s.columns(SCREEN);
    let (left, right) = (columns[0], columns[1]);
    assert_eq!(left.1 + m().gap(), right.0);
    for (_, [g0, g1]) in s.lay(SCREEN).groups {
        assert!((g0.x, g1.x) == left || (g0.x, g1.x) == right);
    }
    assert!((rows.iter()).any(|p| p.group[0].x == right.0));
    // The motions' rows are in the first column, and their animation in the
    // second, at the top of their section.
    let stage = s.lay(SCREEN).stage.unwrap();
    assert!(stage[0].x == right.0 && stage[1].x <= right.1);
    let motions: Vec<&Placed> = (rows.iter())
        .filter(|p| p.row.path.starts_with("animation"))
        .collect();
    assert!(motions.iter().all(|p| p.group[0].x == left.0));
    let tops = (s.lay(SCREEN).groups.into_iter()).map(|(_, g)| g[0].y);
    assert!(tops.into_iter().any(|y| y == stage[0].y));
    // It follows the pointer from motion to motion, and stays as the
    // pointer goes to read about it or to a setting with no animation.
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let focused = |s: &Settings| s.focused().unwrap().0.path;
    assert_eq!(focused(&s), "animation");
    let animated = (motions.iter()).filter(|p| crate::settings::demo::shows(p.row.path));
    let second = show_on(&mut s, SCREEN, animated.map(|p| p.row.path).nth(1).unwrap());
    let stage = s.lay(SCREEN).stage.unwrap();
    let on = (second.group[0].x + m().inset() + 10.0, second.middle);
    assert!(s.hover(Some(on), full, &none()));
    assert_eq!(focused(&s), second.row.path);
    s.hover(Some((stage[0].x + 10.0, stage[0].y + 10.0)), full, &none());
    assert_eq!(focused(&s), second.row.path);
    let still = (s.rows(SCREEN).into_iter())
        .find(|p| !p.row.path.starts_with("animation") && p.group[0].x == right.0)
        .unwrap();
    s.hover(Some((still.group[0].x + 20.0, still.middle)), full, &none());
    assert_eq!(focused(&s), second.row.path);
    // A press on its tab shows the motions' section, and what its first
    // motion does.
    let (i, [t0, t1]) = (s.tab_rects(SCREEN).into_iter())
        .find(|(i, _)| PAGES[0].tabs[*i].name == "Animations")
        .unwrap();
    let tab = ((t0.x + t1.x) / 2.0, (t0.y + t1.y) / 2.0);
    assert_eq!(
        s.press(tab, full, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert_eq!(s.scroll[0].to, s.lay(SCREEN).run.target(i));
    assert_eq!(focused(&s), PAGES[0].tabs[i].groups[0].rows[0].path);
    // The button makes it a panel again, one column, without the
    // animation.
    let [b0, b1] = full_rect(m(), SCREEN.0);
    let button = ((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
    assert_eq!(
        s.press(button, full, &config, SCREEN, &none()),
        Response::Full(false)
    );
    assert!(!s.full() && !s.animating());
    assert_eq!(s.columns(size()).len(), 1);
    assert!(s.lay(size()).stage.is_none());
}

#[test]
fn filling_the_monitor_the_animation_runs_only_while_in_sight() {
    let config = Config::default();
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let draw = |s: &mut Settings| {
        let mut scene = Scene::new();
        let now = Instant::now();
        with_pen(|pen| s.draw(&mut scene, full, 1.0, &config, SCREEN, &none(), pen, now));
    };
    // Its section folded, there is none.
    draw(&mut s);
    assert!(!s.animating());
    show_on(&mut s, SCREEN, "animation.wobble.amount");
    draw(&mut s);
    assert!(s.animating());
    // Folded again, it stops.
    s.open.clear();
    draw(&mut s);
    assert!(!s.animating());
}

#[test]
fn filling_a_narrow_monitor_the_groups_take_one_column_under_the_animation() {
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    let screen = (1080.0, 1920.0);
    let wobble = show_on(&mut s, screen, "animation.wobble.amount");
    assert_eq!(s.columns(screen).len(), 1);
    let stage = s.lay(screen).stage.unwrap();
    assert!(stage[1].x - stage[0].x <= STAGE);
    assert!(stage[1].y <= wobble.group[0].y);
}

#[test]
fn filling_the_monitor_a_slider_held_keeps_its_animation_as_the_drag_goes() {
    let config = Config::default();
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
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
    assert_eq!(s.focused().unwrap().0.path, "animation.detaching.distance");
    s.release(&config);
    s.hover(Some(dragged), full, &none());
    assert_eq!(s.focused().unwrap().0.path, "animation.detaching.pull");
}

#[test]
fn filling_the_monitor_what_a_setting_does_stays_on_it() {
    let config = Config::default();
    for screen in [SCREEN, (1280.0, 720.0), (1080.0, 1920.0)] {
        for (page, p) in PAGES.iter().enumerate() {
            for (tab, t) in p.tabs.iter().enumerate() {
                let mut s = Settings {
                    page,
                    full: true,
                    ..Settings::default()
                };
                scroll_to(&mut s, screen, tab);
                s.open.insert((page, tab));
                for row in t.groups.iter().flat_map(|g| g.rows) {
                    let start = Instant::now();
                    s.focus = Some((row.path, start));
                    let mut scene = Scene::new();
                    let card = [Point::new(0.0, 0.0), Point::new(screen.0, screen.1)];
                    let later = start + std::time::Duration::from_millis(1500);
                    with_pen(|pen| {
                        s.draw(&mut scene, card, 1.0, &config, screen, &none(), pen, later)
                    });
                    for shape in &scene.shapes {
                        let [a, b] = shape.bounds();
                        // The page's scrollbar is in the margin at the
                        // side, as on a panel.
                        let on = a.x >= -2.0
                            && a.y >= -2.0
                            && b.x <= screen.0
                            && b.y <= screen.1 - m().margin() + 2.0;
                        assert!(on, "{} on {screen:?}: {a:?} {b:?}", row.path);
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
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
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
    // Reset, there is nothing to compare.
    let changes = {
        let mut c = Changes::default();
        c.set(wobble, Value::Number(2.0));
        c
    };
    let dot = dot_rect(&p);
    let dot = ((dot[0].x + dot[1].x) / 2.0, (dot[0].y + dot[1].y) / 2.0);
    assert!(matches!(
        s.press(dot, full, &config, SCREEN, &changes),
        Response::Unset(_)
    ));
    assert_eq!(s.changed, None);
    // Another motion looked at drops it too.
    slide(&mut s);
    let other = show_on(&mut s, SCREEN, "animation.ripples.height");
    s.hover(Some((other.group[0].x + 20.0, other.middle)), full, &none());
    assert_eq!(s.changed, None);
}
