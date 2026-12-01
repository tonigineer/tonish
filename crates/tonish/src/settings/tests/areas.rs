//! The areas in the sidebar and their parts as tabs, the sidebar folded in
//! a narrow window, the groups' columns in a wide one, and scrolling.

use std::collections::HashMap;

use super::*;
use crate::icons::symbols::Symbol;
use crate::widgets::{KINDS, SPACER};

const APPS: &str = "Apps";

#[test]
fn the_sidebar_holds_the_twelve_areas_and_each_its_parts() {
    let have: Vec<(&str, Vec<&str>)> = (AREAS.iter())
        .map(|a| (a.name, a.parts.iter().map(|p| p.name).collect()))
        .collect();
    let want = [
        ("Appearance", vec!["Colours & Text", "Icons", "Controls"]),
        ("Bar", vec!["Bar"]),
        ("Screens", vec!["Scale & Brightness", "Frame & Corners"]),
        ("Panels & Motion", vec!["Panels", "Hovers", "Motion"]),
        ("Sound", vec!["Sound"]),
        ("Network", vec!["Connection", "Bluetooth", "Traffic"]),
        (
            "System",
            vec!["CPU & Memory", "GPU", "Disks", "Updates", "OS Logo"],
        ),
        ("Workspaces", vec!["Workspaces", "Layout"]),
        (APPS, vec!["Launcher", "Tray", "Notifications"]),
        ("Clock", vec!["Clock"]),
        ("Power", vec!["Power Menu"]),
        ("About", vec!["About"]),
    ];
    assert_eq!(have, want);
    assert_eq!(AREAS[ABOUT].name, "About");
}

#[test]
fn every_setting_is_in_one_part_of_one_area() {
    let mut seen = HashMap::new();
    for (a, area) in AREAS.iter().enumerate() {
        for (p, part) in area.parts.iter().enumerate() {
            for row in part.groups.iter().flat_map(|g| g.rows) {
                if let Some(before) = seen.insert(row.path, (a, p)) {
                    panic!("{} is in {before:?} and in {:?}", row.path, (a, p));
                }
            }
        }
    }
    assert_eq!(seen.len(), rows().count());
    // Every widget the bar holds has its part, which a click on its name
    // among the bar's opens, but the spacer, whose one setting is under
    // the lists.
    for kind in KINDS {
        let part = part_of(kind.name);
        assert_eq!(part.is_none(), kind.name == SPACER, "{}", kind.name);
    }
    let widgets = (AREAS.iter().flat_map(|a| a.parts)).filter_map(|p| p.widget);
    assert_eq!(widgets.count(), KINDS.len() - 1);
}

#[test]
fn every_widget_s_groups_come_in_one_order() {
    let rank = |title: &str| GROUPS.iter().position(|g| *g == title);
    let mut widgets = 0;
    for part in AREAS.iter().flat_map(|a| a.parts).filter(|p| marked(p)) {
        let widget = part.widget.unwrap();
        widgets += 1;
        // What is its own comes between the panel's and the readings'.
        let own = rank(group::READINGS).unwrap();
        let order: Vec<usize> = (part.groups.iter())
            .map(|g| match rank(g.title) {
                Some(i) if i < own => i,
                Some(i) => i + 1,
                None => own,
            })
            .collect();
        assert!(order.is_sorted(), "{widget}: {order:?}");
        let shared: Vec<_> = (part.groups.iter()).filter_map(|g| rank(g.title)).collect();
        assert!(
            shared.windows(2).all(|w| w[0] < w[1]),
            "{widget} has a group twice: {shared:?}"
        );
    }
    // All but the spacer, which has no part, and the brightness, which
    // shares the scale's.
    assert_eq!(widgets, KINDS.len() - 2);
}

/// Its colour, its scale, its font and its icons, alike in every widget's
/// part, right after what it shows on the bar.
#[test]
fn every_widget_s_part_has_the_look_group_second() {
    for kind in KINDS.iter().filter(|k| k.name != SPACER) {
        let w = kind.name;
        let (a, p) = part_of(w).unwrap();
        let groups = AREAS[a].parts[p].groups;
        // The brightness shares the scale's part, which names its groups
        // after it.
        let look = if w == "brightness" {
            let title = format!("Brightness: {}", group::LOOK);
            let at = groups.iter().position(|g| g.title == title).unwrap();
            assert_eq!(groups[at - 1].title, "Brightness on the bar");
            &groups[at]
        } else {
            let titles: Vec<_> = groups.iter().take(2).map(|g| g.title).collect();
            assert_eq!(titles, [group::ON_THE_BAR, group::LOOK], "{w}");
            &groups[1]
        };
        let paths: Vec<_> = look.rows.iter().map(|r| r.path).collect();
        let want = [
            "color",
            "scale",
            "font.family",
            "font.weight",
            "icons.set",
            "icons.style",
        ]
        .map(|p| format!("{w}.look.{p}"));
        assert_eq!(paths, want, "{w}");
        let labels: Vec<_> = look.rows.iter().map(|r| r.label).collect();
        let want = ["Colour", "Scale", "Font", "Weight", "Icons", "Style"];
        assert_eq!(labels, want, "{w}");
    }
}

#[test]
fn on_the_bar_starts_with_the_widget_s_part_of_the_bar_and_its_capsule() {
    let mut placed = Vec::new();
    for part in AREAS.iter().flat_map(|a| a.parts) {
        for group in part.groups {
            for (i, row) in group.rows.iter().enumerate() {
                let Control::Place(widget) = row.control else {
                    continue;
                };
                assert_eq!(part.widget, Some(widget), "{}", part.name);
                assert_eq!((i, row.label), (0, "Part of the Bar"), "{widget}");
                let capsule = &group.rows[1];
                assert_eq!(capsule.label, "Capsule", "{widget}");
                assert_eq!(capsule.path, format!("{widget}.capsule"));
                placed.push(widget);
            }
        }
    }
    let kinds: Vec<_> = (KINDS.iter().map(|k| k.name))
        .filter(|n| *n != SPACER)
        .collect();
    placed.sort_unstable();
    let mut want = kinds.clone();
    want.sort_unstable();
    assert_eq!(placed, want);
}

#[test]
fn a_click_on_an_area_shows_the_part_it_last_showed_and_on_a_tab_that_part() {
    let mut s = Settings::default();
    let config = Config::default();
    assert_eq!(
        (s.area().name, s.part().name),
        ("Appearance", "Colours & Text")
    );
    let system = middle(s.area_rect(area("System"), size()));
    assert_eq!(press(&mut s, system, &config), Response::Redraw);
    assert_eq!((s.area().name, s.part().name), ("System", "CPU & Memory"));
    let tabs = s.tab_rects(size());
    assert_eq!(tabs.len(), 5);
    let updates = middle(tabs[3].1);
    assert_eq!(press(&mut s, updates, &config), Response::Redraw);
    assert_eq!(s.part().name, "Updates");
    // The tab of the part that shows has nothing left to do.
    assert_eq!(press(&mut s, updates, &config), Response::Nothing);
    let clock = middle(s.area_rect(area("Clock"), size()));
    press(&mut s, clock, &config);
    assert_eq!(s.part().name, "Clock");
    assert!(
        s.tab_rects(size()).is_empty(),
        "an area of one part shows no tabs"
    );
    // Away and back, the area shows the part it showed.
    press(&mut s, system, &config);
    assert_eq!((s.area().name, s.part().name), ("System", "Updates"));
}

#[test]
fn each_part_keeps_its_own_scroll() {
    let config = Config::default();
    let apps = area(APPS);
    let mut s = showing(apps, 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    assert!(s.scroll(over, win, Wheel::Pixels(120.0), &none()));
    assert_eq!(s.scrolled(), still(120.0));
    // The tray's part starts at its top, and scrolls by itself.
    let tray = amid(s.tab_rects(FLOATING)[1].1);
    s.press(tray, win, &config, SCREEN, &none());
    assert_eq!((s.part().name, s.scrolled()), ("Tray", Scroll::default()));
    assert!(s.scroll(over, win, Wheel::Pixels(40.0), &none()));
    let launcher = amid(s.tab_rects(FLOATING)[0].1);
    s.press(launcher, win, &config, SCREEN, &none());
    assert_eq!(s.scrolled(), still(120.0));
    // Through another area too.
    let clock = amid(s.area_rect(area("Clock"), FLOATING));
    s.press(clock, win, &config, SCREEN, &none());
    assert_eq!(s.scrolled(), Scroll::default());
    let back = amid(s.area_rect(apps, FLOATING));
    s.press(back, win, &config, SCREEN, &none());
    assert_eq!((s.part().name, s.scrolled()), ("Launcher", still(120.0)));
    s.press(tray, win, &config, SCREEN, &none());
    assert_eq!(s.scrolled(), still(40.0));
}

#[test]
fn narrow_the_sidebar_folds_behind_its_button() {
    let config = Config::default();
    let mut s = Settings::default();
    let win = window(NARROW);
    assert!(s.folded(NARROW) && !s.folded(FLOATING));
    assert!(!s.sidebar(NARROW) && s.sidebar(FLOATING));
    // The part takes the room the sidebar left.
    assert_eq!(
        s.column(FLOATING),
        (m().content(), FLOATING.0 - m().margin())
    );
    assert_eq!(s.column(NARROW), (m().margin(), NARROW.0 - m().margin()));
    let system = area("System");
    let at = amid(s.area_rect(system, NARROW));
    assert!(!matches!(s.hit(at, NARROW, &none()), Some(Hit::Area(_))));
    let menu = amid(s.menu_rect());
    assert_eq!(s.hit(menu, NARROW, &none()), Some(Hit::Menu));
    assert_ne!(
        s.hit(menu, FLOATING, &none()),
        Some(Hit::Menu),
        "no button beside the sidebar"
    );
    assert_eq!(
        s.press(menu, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.sidebar(NARROW));
    assert_eq!(s.hit(at, NARROW, &none()), Some(Hit::Area(system)));
    // Out over the part, it alone takes a press: one beside it, on a
    // toggle of the part's, puts it back and does no more.
    let beside = {
        s.drawer = false;
        let mode = show_on(&mut s, NARROW, "theme.mode");
        s.drawer = true;
        amid(targets(&mode)[0].1)
    };
    assert!(beside.0 > s.side_rect(NARROW)[1].x);
    assert_eq!(s.hit(beside, NARROW, &none()), None);
    assert_eq!(
        s.press(beside, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(!s.sidebar(NARROW));
    let mode = Some(Hit::Segment("theme.mode", 0));
    assert_eq!(s.hit(beside, NARROW, &none()), mode);
    // An area picked shows itself, without the sidebar over it.
    s.press(menu, win, &config, SCREEN, &none());
    assert_eq!(s.press(at, win, &config, SCREEN, &none()), Response::Redraw);
    assert_eq!(s.area().name, "System");
    assert!(!s.sidebar(NARROW));
    // And Escape puts it back.
    s.press(menu, win, &config, SCREEN, &none());
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.sidebar(NARROW));
}

#[test]
fn wide_the_groups_run_in_two_columns() {
    let mut s = Settings::default();
    let set = show_on(&mut s, SCREEN, "icons.set");
    let badges = s.placed(SCREEN, "icons.badge_size").unwrap();
    let columns = s.columns(SCREEN);
    assert_eq!(columns.len(), 2);
    assert_eq!(set.group[0].y, badges.group[0].y);
    assert_eq!(
        (set.group[0].x, badges.group[0].x),
        (columns[0].0, columns[1].0)
    );
    // Too narrow for two, each at least `TWO_COLUMNS` wide, one group
    // comes under the other.
    let mut s = Settings::default();
    let set = show_on(&mut s, FLOATING, "icons.set");
    let badges = s.placed(FLOATING, "icons.badge_size").unwrap();
    assert_eq!(s.columns(FLOATING).len(), 1);
    assert_eq!(set.group[0].x, badges.group[0].x);
    assert!(badges.group[0].y >= set.group[1].y);
}

/// What every widget shares on the left, Capsules over Meters, and what is
/// the bar's own on the right, Size and position over Corners, all under
/// the widgets; in one column, in the table's order.
#[test]
fn under_the_bar_s_widgets_the_groups_keep_their_order_down_the_columns() {
    let config = Config::default();
    let s = showing(area("Bar"), 0, &config);
    let group = |size, path| s.placed(size, path).unwrap().group;
    let firsts = [
        "widgets.capsule.show",
        "widgets.meter_style",
        "bar.orientation",
        "bar.radius",
    ];
    let columns = s.columns(SCREEN);
    assert_eq!(columns.len(), 2);
    let editor = group(SCREEN, "widgets");
    let [capsules, meters, size, corners] = firsts.map(|path| group(SCREEN, path));
    for (left, under, x) in [
        (capsules, meters, columns[0].0),
        (size, corners, columns[1].0),
    ] {
        assert_eq!((left[0].x, under[0].x), (x, x));
        assert!(left[0].y >= editor[1].y && under[0].y >= left[1].y);
    }
    assert_eq!(s.columns(FLOATING).len(), 1);
    let groups = firsts.map(|path| group(FLOATING, path));
    assert!(groups[0][0].y >= group(FLOATING, "widgets")[1].y);
    for pair in groups.windows(2) {
        assert!(pair[1][0].y >= pair[0][1].y, "{pair:?}");
    }
    // The split is reckoned from the heights the groups are laid at.
    for size in [SCREEN, FLOATING] {
        let laid = s.lay(size).groups;
        let shown = s.shown();
        assert_eq!(laid.len(), shown.len());
        for (g, (title, [a, b])) in shown.iter().zip(laid).skip(1) {
            let reckoned = s.group_height(g, s.columns(size)[0]);
            assert_eq!(reckoned, b.y - a.y + m().gap(), "{title} in {size:?}");
        }
    }
}

#[test]
fn the_part_stops_at_its_width_in_a_wide_window() {
    let wide = (3840.0, 2160.0);
    let config = Config::default();
    let mut seen = 0;
    for (a, area) in AREAS.iter().enumerate() {
        for part in 0..area.parts.len() {
            let s = showing(a, part, &config);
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
    }
    assert!(seen > 0);
}

/// A row its part leaves to a sheet of its own, through that sheet, which a
/// click opens where it shows: Spacer Width, through a spacer's.
#[test]
fn every_row_that_applies_scrolls_into_sight() {
    let mut config = Config::default();
    config.widgets.left.push(SPACER.into());
    for window in [size(), FLOATING, NARROW] {
        let mut s = Settings::default();
        s.take(&config);
        let applying: Vec<_> = rows().filter(|r| !s.left_out.contains(r.path)).collect();
        assert!(applying.len() > 150);
        for row in applying {
            if !crate::settings::arrange::IN_SHEETS.contains(&row.path) {
                show_with(&mut s, window, row.path, &config);
                continue;
            }
            let editor = show_with(&mut s, window, "widgets", &config);
            let [a, b] = *s.editor(&editor).parts[0].entries.last().unwrap();
            let spacer = (a.x + 40.0, (a.y + b.y) / 2.0);
            let card = super::window(window);
            s.press(spacer, card, &config, SCREEN, &none());
            assert_eq!(s.release(&config), Response::Redraw);
            let p = (s.placed(window, row.path)).unwrap_or_else(|| panic!("{}", row.path));
            let [v0, v1] = s.view(window);
            assert!(p.top() >= v0.y && p.top() + p.height <= v1.y, "{window:?}");
            assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
        }
    }
}

#[test]
fn the_wheel_scrolls_the_part_and_the_rows_out_of_sight_take_no_press() {
    let config = Config::default();
    let mut s = showing(area(APPS), 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    let most = s.lay(FLOATING).run.most();
    assert!(
        most > 2.0 * NOTCH,
        "the launcher's part is longer than the window"
    );
    // A notch eases on, a touchpad follows the hand at once, and neither
    // goes past either end.
    assert!(s.scroll(over, win, Wheel::Steps(2.0), &none()));
    let eased = Scroll {
        at: 0.0,
        to: 2.0 * NOTCH,
    };
    assert_eq!(s.scrolled(), eased);
    assert!(s.moving());
    assert!(s.scroll(over, win, Wheel::Pixels(30.0), &none()));
    assert_eq!(s.scrolled(), still(30.0));
    s.scroll(over, win, Wheel::Pixels(-100.0), &none());
    assert_eq!(s.scrolled(), Scroll::default());
    s.scroll(over, win, Wheel::Steps(1000.0), &none());
    assert_eq!(s.scrolled().to, most);
    // The width's slider scrolled up past the room's top takes no press
    // there, where the tabs are.
    *s.scrolled_mut() = Scroll::default();
    let [v0, _] = s.view(FLOATING);
    let up = s.placed(FLOATING, "launcher.width").unwrap().middle - v0.y + 4.0;
    *s.scrolled_mut() = still(up);
    let p = s.placed(FLOATING, "launcher.width").unwrap();
    assert!(p.middle < v0.y);
    let gone = ((p.track.0 + p.track.1) / 2.0, p.middle);
    assert_eq!(
        s.press(gone, win, &config, SCREEN, &none()),
        Response::Nothing
    );
    assert!(!s.holding());
}

#[test]
fn in_a_window_too_short_for_them_the_areas_scroll_under_the_pointer() {
    let short = (980.0, 360.0);
    let win = window(short);
    let mut s = showing(area(APPS), 0, &Config::default());
    let most = s.areas_most(short);
    assert!(most > 0.0 && s.areas_most(FLOATING) == 0.0);
    let last = AREAS.len() - 1;
    let [v0, v1] = s.areas_view(short);
    assert!(
        s.area_rect(last, short)[1].y > v1.y,
        "About is out of sight"
    );
    let over = (amid(s.areas_view(short)).0, v0.y + 20.0);
    assert!(s.scroll(over, win, Wheel::Steps(1000.0), &none()));
    assert_eq!(s.scrolled(), Scroll::default(), "the part stays");
    let about = s.area_rect(last, short);
    assert!(about[1].y <= v1.y + 0.5);
    assert_eq!(s.hit(amid(about), short, &none()), Some(Hit::Area(last)));
    // An area scrolled out under the search takes no press there.
    let first = s.area_rect(0, short);
    assert!(first[0].y < v0.y);
    assert!(!matches!(
        s.hit((over.0, first[0].y + 2.0), short, &none()),
        Some(Hit::Area(_))
    ));
    // Where every area fits, the wheel over them scrolls nothing.
    let mut s = showing(area(APPS), 0, &Config::default());
    assert!(!s.scroll(over, window(FLOATING), Wheel::Steps(2.0), &none()));
    assert_eq!(s.scrolled(), Scroll::default());
}

/// At the shipped font the tabs fit every window; at twice its size, a
/// narrow window's strip has to slide for the later ones.
#[test]
fn the_tab_of_the_part_that_shows_is_whole_in_the_strip_whatever_the_window() {
    let mut slid = false;
    for font in [13.0, 26.0] {
        let mut config = Config::default();
        config.font.size = font;
        for window in [size(), FLOATING, NARROW, (420.0, 360.0)] {
            for (a, area) in AREAS.iter().enumerate() {
                for part in 0..area.parts.len() {
                    let mut s = showing(a, part, &config);
                    drawn_in(&mut s, window, &config, &none(), IconSet::Solar);
                    if area.parts.len() == 1 {
                        assert!(s.tab_rects(window).is_empty(), "{}", area.name);
                        continue;
                    }
                    let (x0, x1) = s.column(window);
                    let (start, end) = s.spans()[part];
                    let (_, [t0, t1]) = (s.tab_rects(window).into_iter())
                        .find(|&(i, _)| i == part)
                        .unwrap_or_else(|| panic!("{}'s tab {part} is gone", area.name));
                    assert!(t0.x >= x0 && t1.x <= x1);
                    // In a window narrower than the tab itself, as much as
                    // fits.
                    let whole = (end - start).min(x1 - x0);
                    assert!(
                        (t1.x - t0.x - whole).abs() < 0.5,
                        "{} tab {part} in {window:?} at {font}",
                        area.name
                    );
                    slid |= s.strip(window) > 0.0;
                }
            }
        }
    }
    assert!(slid, "no strip had to slide");
}

#[test]
fn the_part_s_scrollbar_shows_while_it_scrolls_and_a_drag_on_it_scrolls_the_part() {
    let config = Config::default();
    let clock = showing(area("Clock"), 0, &config);
    assert_eq!(clock.rows_thumb(size()), None, "the clock's part fits");
    let mut s = showing(area(APPS), 0, &config);
    let win = window(FLOATING);
    let (a, b) = s.rows_thumb(FLOATING).unwrap();
    let [r0, r1] = s.rows_bar(FLOATING);
    let thumb = amid(rect(r0.x, a, r1.x, b));
    assert_eq!(
        s.press(thumb, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.holding());
    assert!(s.drag((thumb.0, r1.y + 50.0), win));
    let run = s.lay(FLOATING).run;
    assert_eq!(s.scrolled().at, run.most());
    assert_eq!(s.release(&config), Response::Redraw);
    assert!(!s.holding());
}

#[test]
fn the_rows_show_only_in_their_room_and_fade_where_more_lie_beyond() {
    let config = Config::default();
    let mut s = showing(area(APPS), 0, &config);
    *s.scrolled_mut() = still(100.0);
    let p0 = Point::new(100.0, 50.0);
    let card = [p0, Point::new(p0.x + FLOATING.0, p0.y + FLOATING.1)];
    let mut scene = Scene::new();
    with_pen(|pen| {
        let now = Instant::now();
        s.draw(&mut scene, card, 1.0, &config, SCREEN, &none(), pen, now)
    });
    let [v0, v1] = s.view(FLOATING);
    let rows = (scene.shapes.iter())
        .filter_map(|shape| shape.window())
        .find(|w| w.rect[0].y == p0.y + v0.y)
        .expect("the rows are clipped to their room");
    assert_eq!(rows.rect[1].y, p0.y + v1.y);
    // Rows lie above and below, and the fades say so.
    assert!(rows.fade[1] > 0.0 && rows.fade[3] > 0.0, "{:?}", rows.fade);
}

/// The mark before a setting the window changed, which drops the change.
#[test]
fn the_revert_mark_is_the_set_s_undo() {
    let mut s = Settings::default();
    let config = Config::default();
    control(&mut s, "widgets.capsule.show");
    let mut undo = |changes: &Changes| {
        let (_, icons) = drawn_on(&mut s, &config, changes, IconSet::GameIcons);
        (icons.into_iter())
            .filter(|d| d.symbol == Symbol::Undo)
            .collect::<Vec<_>>()
    };
    assert!(undo(&none()).is_empty());
    let marks = undo(&some());
    assert!(!marks.is_empty());
    for mark in marks {
        assert_eq!((mark.set, mark.side), (IconSet::GameIcons, 15.0));
    }
}

#[test]
fn about_is_drawn_live_while_it_shows_and_the_search_does_not() {
    let mut s = Settings::default();
    let config = Config::default();
    assert!(!s.live());
    let about = middle(s.area_rect(ABOUT, size()));
    assert_eq!(press(&mut s, about, &config), Response::Redraw);
    assert!(s.live());
    // What the search found lies over it, and shows none of its figures.
    s.query = "scale".into();
    assert!(!s.live());
    s.show_about();
    assert!(s.live() && s.area == ABOUT);
}

/// Each of the About area's blocks draws inside its group, in a large
/// window and a small one: what starts in it ends in it.
#[test]
fn the_about_area_s_blocks_draw_inside_their_groups() {
    let config = Config::default();
    for size in [size(), FLOATING] {
        let mut s = showing(ABOUT, 0, &config);
        for path in ["about.build", "about.now", "about.memory"] {
            let p = show_on(&mut s, size, path);
            let (scene, _) = drawn_in(&mut s, size, &config, &none(), IconSet::Solar);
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
