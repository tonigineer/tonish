//! The pages, their sections and the strip of their tabs, and scrolling
//! through them.

use super::*;

#[test]
fn every_section_and_every_row_scrolls_into_sight() {
    for screen in [size(), (1280.0, 720.0)] {
        for page in 0..PAGES.len() {
            let mut s = Settings {
                page,
                ..Settings::default()
            };
            for (tab, t) in s.tabs().iter().enumerate() {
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
    assert!(most > 0.0, "Appearance is longer than the card");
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
    assert_eq!(names, ["Appearance", "Bar", "About"]);
    let tabs = |page: usize| PAGES[page].tabs.iter().map(|t| t.name).collect::<Vec<_>>();
    let looks = ["General", "Panels", "Frame", "Animations", "Controls"];
    assert_eq!(tabs(0), looks);
    let bar = ["Appearance", "Icons", "Left", "Center", "Right", "Unused"];
    assert_eq!(tabs(1), bar);
}

/// After the bar's appearance, in both of the Bar page's layouts, and on
/// no other page, the badges' rows after the icons' colour.
#[test]
fn the_icons_rows_are_on_the_bar_page() {
    let rows = |page: &'static Page| {
        (page.tabs.iter().flat_map(|t| t.groups))
            .flat_map(|g| g.rows)
            .map(|r| r.path)
    };
    let holds = |page: &'static Page, path: &str| rows(page).any(|p| p == path);
    let tabs = |page: &Page| page.tabs.iter().map(|t| t.name).collect::<Vec<_>>();
    let bar = PAGES.iter().position(|p| p.name == "Bar").unwrap();
    assert_eq!(tabs(BAR)[..2], ["Appearance", "Icons"]);
    assert_eq!(tabs(&PAGES[bar])[..2], ["Appearance", "Icons"]);
    let badges = [
        "icons.color",
        "icons.badge_size",
        "icons.badge_border",
        "icons.badge_colors.vpn",
        "icons.badge_colors.tailnet",
        "icons.badge_colors.device",
        "icons.badge_colors.news",
        "icons.badge_colors.unseen",
        "icons.badge_colors.power_under",
        "icons.badge_colors.power_over",
    ];
    let order: Vec<&str> = rows(BAR).collect();
    let at = badges.map(|path| order.iter().position(|p| *p == path).unwrap());
    assert!(at.windows(2).all(|w| w[1] == w[0] + 1), "{at:?}");
    let icons = ["icons.set", "icons.style", "icons.size"];
    for path in icons.into_iter().chain(badges) {
        assert!(holds(BAR, path), "{path}");
        let on: Vec<_> = (0..PAGES.len())
            .filter(|&p| holds(&PAGES[p], path))
            .collect();
        assert_eq!(on, [bar], "{path}");
        let widgets = super::super::widgets::all_rows();
        assert!(!widgets.into_iter().any(|r| r.path == path), "{path}");
    }
}

/// The drawing beside the size and colour on the monitor, and one under
/// the other on a narrow one, as every tab's groups are.
#[test]
fn the_icons_tab_fills_two_columns_on_a_wide_card() {
    let mut s = Settings::default();
    let set = show_on(&mut s, SCREEN, "icons.set");
    let size = s.placed(SCREEN, "icons.size").unwrap();
    let columns = s.columns(SCREEN);
    assert_eq!(columns.len(), 2);
    assert_eq!(set.top(), size.top());
    assert_eq!(
        (set.group[0].x, size.group[0].x),
        (columns[0].0, columns[1].0)
    );
    let narrow = (1080.0, 1920.0);
    let mut s = Settings::default();
    let set = show_on(&mut s, narrow, "icons.set");
    let style = s.placed(narrow, "icons.style").unwrap();
    let size = s.placed(narrow, "icons.size").unwrap();
    assert_eq!(set.group[0].x, size.group[0].x);
    assert!(size.top() > style.top() && style.top() > set.top());
}

#[test]
fn a_press_on_a_page_or_a_tab_shows_it() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = middle(page_rect(m(), 2, size().1));
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert_eq!(PAGES[s.page].name, "About");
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
fn the_button_is_in_the_header_and_no_reset_for_everything() {
    let mut s = Settings::default();
    let config = Config::default();
    // The card's own button, which closes them as it closes any panel.
    let [c0, c1] = close_rect(m(), size().0);
    let (w, h) = (size().0, m().header());
    assert_eq!(s.button(w), (w - (c0.x + c1.x) / 2.0, h));
    // Left of it, where Reset was, nothing.
    let left = (c0.x - 60.0, m().header());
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

/// Each of the About page's blocks draws inside its group, on a large
/// monitor and a small one: what starts in it ends in it.
#[test]
fn the_about_page_s_blocks_draw_inside_their_groups() {
    let config = Config::default();
    for size in [size(), (1280.0, 720.0)] {
        let mut s = Settings {
            page: ABOUT,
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
                    "{path} on {size:?}: {a:?} {b:?} past {g1:?}"
                );
            }
            assert!(
                shapes.len() > 5,
                "{path} on {size:?}: {} shapes",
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
                            "on {size:?}: {a:?} {b:?} over {c:?} {d:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_content_stops_at_its_width_on_a_wide_card() {
    let wide = (3840.0, 2160.0);
    let mut seen = 0;
    for page in 0..PAGES.len() {
        let s = Settings {
            page,
            ..Settings::default()
        };
        let (x0, x1) = s.column(wide);
        assert_eq!((x0, x1), (m().content(), m().content() + m().content_max()));
        let columns = s.columns(wide);
        assert_eq!(columns.len(), 2, "two columns fit");
        assert_eq!((columns[0].0, columns[1].1), (x0, x1));
        for p in s.rows(wide) {
            assert!(p.group[1].x <= x1, "{}", p.row.path);
            seen += 1;
        }
    }
    assert!(seen > 0);
}

#[test]
fn a_narrow_card_s_content_spans_it() {
    let narrow = (1280.0, 720.0);
    let s = Settings::default();
    assert_eq!(s.column(narrow), (m().content(), narrow.0 - m().margin()));
}
