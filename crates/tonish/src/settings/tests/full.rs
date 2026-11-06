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
    assert!(s.full() && s.animating());
    // Its sections folded, it shows their headings only, and unfolded, the
    // page's rows, with room for their labels and controls.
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
    }
    // They take most of the monitor, and beside them, the animation of
    // what a setting does is small; under its label, each says it.
    let [d0, d1] = s.detail(SCREEN).unwrap();
    let [g0, g1] = rows[0].group;
    assert!(d0.x >= g1.x + DETAIL_GAP - 1e-3);
    assert_eq!(d1.x - d0.x, DETAIL);
    assert!(g1.x - g0.x > 3.0 * DETAIL);
    assert!(rows.iter().all(|p| p.lines > 0 && p.height > m().row()));
    // It follows the pointer from row to row, and stays as the pointer
    // goes to read about it.
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let focused = |s: &Settings| s.focused(SCREEN).unwrap().0.path;
    assert_eq!(focused(&s), rows[0].row.path);
    let second = &rows[1];
    let on = (second.group[0].x + m().inset() + 10.0, second.middle);
    assert!(s.hover(Some(on), full, &none()));
    assert_eq!(focused(&s), second.row.path);
    s.hover(Some((d0.x + 10.0, d0.y + 10.0)), full, &none());
    assert_eq!(focused(&s), second.row.path);
    // A press on a tab shows it, and what its first setting does.
    let (i, [t0, t1]) = s.tab_rects(SCREEN)[2];
    let tab = ((t0.x + t1.x) / 2.0, (t0.y + t1.y) / 2.0);
    assert_eq!(
        s.press(tab, full, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert_eq!(s.scroll[0].to, s.lay(SCREEN).run.target(i));
    assert_eq!(focused(&s), PAGES[0].tabs[i].groups[0].rows[0].path);
    // The button makes it a panel again, which runs no animation.
    let [b0, b1] = full_rect(m(), SCREEN.0);
    let button = ((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
    assert_eq!(
        s.press(button, full, &config, SCREEN, &none()),
        Response::Full(false)
    );
    assert!(!s.full() && !s.animating());
    assert!(s.detail(size()).is_none());
}

#[test]
fn filling_the_monitor_a_slider_held_keeps_its_animation_as_the_drag_goes() {
    let config = Config::default();
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let thickness = show_on(&mut s, SCREEN, "bar.thickness");
    let below = s.placed(SCREEN, "bar.gap").unwrap();
    let (x0, _) = thickness.track;
    let on = (x0 + 20.0, thickness.middle);
    s.hover(Some(on), full, &none());
    s.press(on, full, &config, SCREEN, &none());
    assert!(s.holding());
    let dragged = (x0 + 60.0, below.middle);
    s.drag(dragged, full);
    s.hover(Some(dragged), full, &none());
    assert_eq!(s.focused(SCREEN).unwrap().0.path, "bar.thickness");
    s.release(&config);
    s.hover(Some(dragged), full, &none());
    assert_eq!(s.focused(SCREEN).unwrap().0.path, "bar.gap");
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
                        let on = a.x >= -2.0
                            && a.y >= -2.0
                            && b.x <= screen.0 - m().margin() + 2.0
                            && b.y <= screen.1 - m().margin() + 2.0;
                        assert!(on, "{} on {screen:?}: {a:?} {b:?}", row.path);
                    }
                }
            }
        }
    }
}
