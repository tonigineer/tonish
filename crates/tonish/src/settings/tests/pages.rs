//! The pages, their sections and the strip of their tabs, and scrolling
//! through them.

use super::*;

#[test]
fn every_section_and_every_row_scrolls_into_sight() {
    for screen in [size(), SCREEN] {
        for (page, p) in PAGES.iter().enumerate() {
            let mut s = Settings {
                page,
                full: screen == SCREEN,
                ..Settings::default()
            };
            for (tab, t) in p.tabs.iter().enumerate() {
                scroll_to(&mut s, screen, tab);
                let laid = s.lay(screen);
                assert_eq!(s.tab(screen), tab, "{}", t.name);
                let [v0, v1] = s.view(screen);
                if let Some(&(_, y)) = laid.headings.get(tab) {
                    assert!(
                        y >= v0.y - 0.5 && y + m().heading() <= v1.y,
                        "{} at {y}",
                        t.name
                    );
                }
            }
            for row in s.page_rows() {
                show_on(&mut s, screen, row.path);
            }
        }
    }
    assert!(page_rect(m(), PAGES.len() - 1, size().1)[1].y <= size().1 - m().margin());
}

#[test]
fn the_wheel_scrolls_the_page_and_the_rows_out_of_sight_take_no_press() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "scale");
    for tab in 0..PAGES[0].tabs.len() {
        unfold(&mut s, tab);
    }
    s.scroll[0] = Scroll::default();
    let most = s.lay(size()).run.most();
    assert!(most > 0.0, "Appearance is longer than the panel");
    // A notch eases on, a touchpad follows the hand at once, and neither
    // goes past either end.
    assert!(s.scroll(at, card(), Wheel::Steps(2.0), &none()));
    assert_eq!(
        s.scroll[0],
        Scroll {
            at: 0.0,
            to: 2.0 * NOTCH,
            slack: 0.0,
        }
    );
    assert!(s.moving());
    assert!(s.scroll(at, card(), Wheel::Pixels(30.0), &none()));
    assert_eq!(s.scroll[0], still(30.0));
    assert!(!s.scroll(at, card(), Wheel::Pixels(-100.0), &none()) || s.scroll[0].at == 0.0);
    s.scroll(at, card(), Wheel::Steps(1000.0), &none());
    assert_eq!(s.scroll[0].to, most);
    // The scale's slider scrolled up past the room's top, under the strip,
    // takes no press there.
    s.scroll[0] = Scroll::default();
    let [v0, _] = s.view(size());
    let up = s.placed(size(), "scale").unwrap().middle - v0.y + 4.0;
    s.scroll[0] = still(up);
    let p = s.placed(size(), "scale").unwrap();
    assert!(p.middle < v0.y);
    let gone = middle(rect(p.track.0, p.middle, p.track.1, p.middle));
    assert_eq!(press(&mut s, gone, &config), Response::Nothing);
}

#[test]
fn many_tabs_slide_in_their_strip_to_keep_the_one_read_in_sight() {
    let s = Settings::default();
    let (x0, x1) = s.column(size());
    let spans = s.spans();
    // As the panel has them, they fit and stay.
    assert!(spans.last().unwrap().1 <= x1 - x0);
    assert_eq!(s.tab_rects(size()).len(), spans.len());
    // Twice as many in half the room slide, the one read always whole.
    let many: Vec<_> = (0..12)
        .map(|i| (i as f32 * 70.0, i as f32 * 70.0 + 66.0))
        .collect();
    let room = 300.0;
    for i in 0..12 {
        let slid = scroll::slide(&many, i as f32, room);
        let (a, b) = many[i];
        assert!(a - slid >= 0.0 && b - slid <= room, "tab {i}");
    }
}

#[test]
fn appearance_holds_the_looks_and_the_bar_its_parts_and_their_widgets() {
    let names: Vec<_> = PAGES.iter().map(|p| p.name).collect();
    assert_eq!(names, ["Appearance", "Bar", "System", "About"]);
    let tabs = |page: usize| PAGES[page].tabs.iter().map(|t| t.name).collect::<Vec<_>>();
    let looks = ["General", "Panels", "Frame", "Animations", "Controls"];
    assert_eq!(tabs(0), looks);
    let bar = ["Appearance", "Left", "Center", "Right", "Unused"];
    assert_eq!(tabs(1), bar);
}

#[test]
fn a_press_on_a_page_or_a_tab_shows_it() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = middle(page_rect(m(), 2, size().1));
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert_eq!(PAGES[s.page].name, "System");
    assert!(
        s.tab_rects(size()).is_empty(),
        "a page of one tab shows none"
    );
    press(&mut s, middle(page_rect(m(), 0, size().1)), &config);
    let (_, animations) = s.tab_rects(size())[3];
    assert_eq!(press(&mut s, middle(animations), &config), Response::Redraw);
    // It eases there, and is read there once it has.
    let to = s.lay(size()).run.target(3);
    assert_eq!(s.scroll[0].to, to);
    assert!(s.moving());
    s.scroll[0].at = to;
    assert_eq!(s.tab(size()), 3);
    assert_eq!(
        press(&mut s, middle(animations), &config),
        Response::Nothing
    );
    // Away and back, the page keeps its scroll.
    press(&mut s, middle(page_rect(m(), 1, size().1)), &config);
    press(&mut s, middle(page_rect(m(), 0, size().1)), &config);
    assert_eq!(s.scroll[0].at, to);
}

#[test]
fn close_and_full_are_in_the_header_and_no_reset_for_everything() {
    let mut s = Settings::default();
    let config = Config::default();
    assert_eq!(
        s.press(
            middle(close_rect(m(), size().0)),
            card(),
            &config,
            SCREEN,
            &some()
        ),
        Response::Close
    );
    let [f0, f1] = full_rect(m(), size().0);
    let [c0, _] = close_rect(m(), size().0);
    assert!(f1.x <= c0.x);
    // Left of them, where Reset was, nothing.
    let left = (f0.x - 30.0, m().header());
    let [p0, _] = card();
    let at = (p0.x + left.0, p0.y + left.1);
    assert_eq!(
        s.press(at, card(), &config, SCREEN, &some()),
        Response::Nothing
    );
}

#[test]
fn about_sits_at_the_foot_of_the_sidebar_and_is_drawn_live() {
    let mut s = Settings::default();
    let config = Config::default();
    let about = page_rect(m(), ABOUT, size().1);
    assert!(about[0].y > page_rect(m(), ABOUT - 1, size().1)[1].y + m().item());
    assert!(!s.live());
    assert_eq!(press(&mut s, middle(about), &config), Response::Redraw);
    assert!(s.live());
    s.show_about();
    assert_eq!(s.page, ABOUT);
}

#[test]
fn a_press_on_a_span_over_the_now_block_chooses_what_its_bars_span() {
    let mut s = Settings::default();
    let config = Config::default();
    let p = show(&mut s, "about.now");
    let spans = targets(&p);
    assert_eq!(spans.len(), crate::about::SPANS.len());
    let (hit, five_minutes) = spans[3];
    assert_eq!(hit, Hit::Span(3));
    assert_eq!(
        press(&mut s, middle(five_minutes), &config),
        Response::Redraw
    );
    assert_eq!(crate::about::span(), 3);
    press(&mut s, middle(spans[0].1), &config);
    assert_eq!(crate::about::span(), 0);
}

/// Each of the About page's blocks draws inside its group, in the panel
/// and filling the monitor: what starts in it ends in it.
#[test]
fn the_about_page_s_blocks_draw_inside_their_groups() {
    let config = Config::default();
    for (full, size) in [(false, size()), (true, SCREEN)] {
        let mut s = Settings {
            page: ABOUT,
            full,
            ..Settings::default()
        };
        for path in ["about.build", "about.now", "about.memory"] {
            let p = show_on(&mut s, size, path);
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
            let [g0, g1] = p.group;
            let (top, bottom) = (p.top(), p.top() + p.height);
            let inside = (scene.shapes.iter())
                .map(|s| s.bounds())
                .filter(|[a, b]| (g0.x..g1.x).contains(&a.x) && a.y >= top && b.y <= bottom);
            let shapes: Vec<_> = inside.collect();
            for [a, b] in &shapes {
                assert!(
                    b.x <= g1.x + 1.0,
                    "{path}, full {full}: {a:?} {b:?} past {g1:?}"
                );
            }
            assert!(
                shapes.len() > 5,
                "{path}, full {full}: {} shapes",
                shapes.len()
            );
            // The build's pills, its texts and its marks: on a line, one is
            // inside another or beside it, never over a part of it.
            if path == "about.build" {
                for [a, b] in &shapes {
                    for [c, d] in &shapes {
                        let line = a.y < d.y - 1.0 && c.y < b.y - 1.0;
                        let apart = b.x <= c.x + 1.0 || d.x <= a.x + 1.0;
                        let nested = (a.x >= c.x - 1.0 && b.x <= d.x + 1.0)
                            || (c.x >= a.x - 1.0 && d.x <= b.x + 1.0);
                        assert!(
                            !line || apart || nested,
                            "full {full}: {a:?} {b:?} over {c:?} {d:?}"
                        );
                    }
                }
            }
        }
    }
}
