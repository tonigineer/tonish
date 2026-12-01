//! The sidebar's field that finds a setting, and the rows it finds.

use super::*;

/// Typed into the search's field, pressed first, in a window as it opens.
pub(super) fn search(s: &mut Settings, words: &str) {
    let config = Config::default();
    let field = amid(s.search_rect());
    assert_eq!(s.hit(field, FLOATING, &none()), Some(Hit::Search));
    let win = window(FLOATING);
    assert_eq!(
        s.press(field, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.editing());
    typed(s, words);
}

/// The settings as drawn with the shipped ones, searched for `words`.
fn searched(words: &str) -> Settings {
    let mut s = showing(0, 0, &Config::default());
    search(&mut s, words);
    s
}

/// What the search found: each group's title, with its rows' paths.
fn found(s: &Settings) -> Vec<(String, Vec<&'static str>)> {
    (s.shown().into_iter())
        .flat_map(|s| s.groups)
        .map(|g| (g.title, g.rows.iter().map(|r| r.path).collect()))
        .collect()
}

#[test]
fn a_word_finds_rows_by_label_group_part_and_area() {
    // By its label, whatever the case, under where it is.
    let s = searched("shows AFTER");
    assert!(s.searching());
    let hovers = "Panels & Motion › Hovers › Hovers".to_owned();
    assert_eq!(found(&s), [(hovers, vec!["hover.delay"])]);
    // By its group: every row of the badges that applies.
    let s = searched("badges");
    let badges = &AREAS[area("Appearance")].parts[1].groups[1];
    assert_eq!(badges.title, "Badges");
    let rows: Vec<_> = s.applying(badges.rows).iter().map(|r| r.path).collect();
    assert!(rows.len() > 3);
    let title = "Appearance › Icons › Badges".to_owned();
    assert_eq!(found(&s), [(title, rows)]);
    // By its part: every group of it.
    let s = searched("traffic");
    let net = &AREAS[area("Network")].parts[2];
    let titles: Vec<_> = (net.groups.iter())
        .filter(|g| !s.applying(g.rows).is_empty())
        .map(|g| format!("Network › Traffic › {}", g.title))
        .collect();
    let have: Vec<_> = found(&s).into_iter().map(|(title, _)| title).collect();
    assert!(titles.len() > 3);
    for title in &titles {
        assert!(have.contains(title), "{title} in {have:?}");
    }
    // By its area, which, of one part, names no part.
    let s = searched("clock");
    let have: Vec<_> = found(&s).into_iter().map(|(title, _)| title).collect();
    assert!(have.contains(&"Clock › On the bar".to_owned()), "{have:?}");
    assert!(have.contains(&"Clock › Panel".to_owned()), "{have:?}");
    // And by its name in the settings file.
    let s = searched("close_after");
    let panels = "Panels & Motion › Panels › Panels".to_owned();
    assert_eq!(found(&s), [(panels, vec!["panel.close_after"])]);
}

/// What sets nothing by itself, or belongs to its part alone, is no
/// setting to find: the About area's figures, the bar's lists, a widget's
/// part of the bar and the clock's codes.
#[test]
fn only_settings_are_found() {
    let s = searched("about");
    let have = found(&s);
    assert_eq!(have.len(), 1, "{have:?}");
    assert_eq!(have[0].0, "About › Drawing");
    for words in ["part of the bar", "codes", "Bar › Widgets"] {
        let s = searched(words);
        for (title, rows) in found(&s) {
            for path in rows {
                assert!(row(path).found(), "{path} under {title}");
            }
        }
    }
    let s = searched("no setting is called this");
    assert!(s.searching() && s.shown().is_empty() && s.rows(FLOATING).is_empty());
}

#[test]
fn what_the_search_found_shows_in_place_of_the_page_without_tabs_or_headings() {
    let config = Config::default();
    let mut s = showing(area("System"), 1, &config);
    assert_eq!(s.tab_rects(FLOATING).len(), 5);
    *s.scrolled_mut() = still(40.0);
    search(&mut s, "wobble");
    assert!(s.tab_rects(FLOATING).is_empty());
    // Its groups name their area and part, and need no headings.
    assert!(s.lay(FLOATING).headings.is_empty());
    assert_eq!(s.top(), m().top(), "the rows start where the tabs were");
    let p = s.placed(FLOATING, "animation.wobble.amount").unwrap();
    assert_eq!(p.group[0].y, s.view(FLOATING)[0].y, "from its top");
    // A motion found shows no animation, which belongs to its part.
    assert!(s.lay(FLOATING).stage.is_none());
    // An area picked shows itself again, where it was.
    let win = window(FLOATING);
    let system = amid(s.area_rect(area("System"), FLOATING));
    assert_eq!(
        s.press(system, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(!s.searching() && !s.editing());
    assert_eq!((s.part().name, s.scrolled()), ("GPU", still(40.0)));
}

#[test]
fn a_row_found_sets_its_setting() {
    let config = Config::default();
    let mut s = searched("capsules");
    let win = window(FLOATING);
    let toggle = s.placed(FLOATING, "widgets.capsule.show").unwrap();
    let at = amid(toggle_rect(&toggle));
    // The press leaves the field, and does what it lands on besides.
    let on = !config.widgets.capsule.show;
    assert_eq!(
        s.press(at, win, &config, SCREEN, &none()),
        Response::Change(vec![("widgets.capsule.show", Value::Bool(on))])
    );
    assert!(!s.editing() && s.searching(), "what it found stays");
    // A slider found is held and let go as in its place.
    let mut s = searched("shows after");
    let p = s.placed(FLOATING, "hover.delay").unwrap();
    let end = (p.track.1, p.middle);
    assert_eq!(
        s.press(end, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.holding());
    assert_eq!(
        s.release(&config),
        Response::Change(vec![("hover.delay", Value::Number(3.0))])
    );
}

/// How long a notification shows, which hangs on tonish showing them.
#[test]
fn a_row_that_does_not_apply_is_not_found() {
    let timeout = "notifications.timeout";
    let mut config = Config::default();
    assert!(config.notifications.serve);
    let s = searched("shows for");
    assert!(found(&s).iter().any(|(_, rows)| rows.contains(&timeout)));
    config.notifications.serve = false;
    let mut s = Settings::default();
    s.take(&config);
    search(&mut s, "shows for");
    assert!(s.shown().is_empty(), "{:?}", found(&s));
}

#[test]
fn escape_clears_the_search_and_shows_the_page_again() {
    let part: Vec<_> = (showing(0, 0, &Config::default()).shown_rows().iter())
        .map(|r| r.path)
        .collect();
    let paths = |s: &Settings| s.shown_rows().iter().map(|r| r.path).collect::<Vec<_>>();
    // In the field, it empties the field and leaves it.
    let mut s = searched("scale");
    assert_ne!(paths(&s), part);
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.searching() && !s.editing());
    assert_eq!(paths(&s), part);
    // Enter leaves the field with what it found, which Escape then clears.
    let mut s = searched("scale");
    assert_eq!(s.key(Key::Enter), Some(Response::Redraw));
    assert!(s.searching() && !s.editing());
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.searching());
    assert_eq!(paths(&s), part);
    // With nothing left open, it does nothing: the window stays.
    assert_eq!(s.key(Key::Escape), None);
}

/// A press in the field typed into moves the caret, and what is typed
/// there is found as it is typed.
#[test]
fn the_search_finds_as_it_is_typed_and_keeps_what_it_holds() {
    let config = Config::default();
    let mut s = searched("wob");
    assert!(
        found(&s)
            .iter()
            .any(|(_, rows)| rows.contains(&"animation.wobble.amount"))
    );
    typed(&mut s, "zz");
    assert!(s.shown().is_empty());
    for _ in 0..2 {
        assert_eq!(s.key(Key::Backspace), Some(Response::Redraw));
    }
    assert!(!s.shown().is_empty());
    // Left with Enter and pressed again, it is typed into from its end.
    s.key(Key::Enter);
    drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Solar);
    let field = amid(s.search_rect());
    s.press(field, window(FLOATING), &config, SCREEN, &none());
    typed(&mut s, "ble");
    assert_eq!(s.query, "wobble");
    // Emptied, the part shows again though the field is still typed into.
    for _ in 0..6 {
        s.key(Key::Backspace);
    }
    assert!(!s.searching() && s.editing());
}

/// Every row in sight, where its path fits short of the arrow's place,
/// with the pointer nowhere: the rows come from every area, and the path
/// says which setting each is. The same rows in their part show none.
#[test]
fn what_the_search_found_shows_every_row_s_path() {
    let config = Config::default();
    let mut s = searched("capsule");
    s.hover(None, window(FLOATING), &none());
    let paths = |s: &mut Settings| {
        let (scene, _) = drawn_in(s, FLOATING, &config, &none(), IconSet::Tonish);
        let size = super::super::draw::path_size(m());
        let [v0, v1] = s.view(FLOATING);
        (s.rows(FLOATING).into_iter())
            .filter(|p| p.top() >= v0.y && p.middle <= v1.y)
            .filter(|p| shows_path(p.row))
            .filter(|p| label_x(p) + s.names[p.row.path] <= dot_rect(p)[0].x)
            .map(|p| {
                let name = s.label_rect(&p).unwrap();
                let at = written(&scene, p.row.path, size);
                (p.row.path, at.map(|at| at.iter().any(|&r| inside(r, name))))
            })
            .collect::<Vec<_>>()
    };
    let found = paths(&mut s);
    assert!(found.len() >= 5, "{found:?}");
    for (path, shows) in &found {
        assert_ne!(*shows, Some(false), "{path}");
    }
    let mut s = showing(area("Bar"), 0, &config);
    let shown = paths(&mut s);
    assert!(
        shown
            .iter()
            .any(|(path, _)| *path == "widgets.capsule.show")
    );
    for (path, shows) in shown {
        assert_ne!(shows, Some(true), "{path}");
    }
}

/// Whether `r` lies inside `within`, give or take a pixel at its end.
fn inside([c, d]: [Point; 2], [a, b]: [Point; 2]) -> bool {
    c.x >= a.x && d.x <= b.x + 1.0 && c.y >= a.y && d.y <= b.y
}

/// Spacer Width shows in a spacer's sheet rather than in its part, but it
/// is a setting all the same: the search finds it in its group, and the
/// command line offers it, by the same place.
#[test]
fn spacer_width_is_found_and_offered_but_not_in_the_part() {
    let s = searched("spacer width");
    let place = "Bar › Widgets".to_owned();
    assert_eq!(found(&s), [(place.clone(), vec!["spacer.width"])]);
    assert!(s.placed(FLOATING, "spacer.width").is_some());
    let offers = offer(&Config::default(), &none());
    let width = offers.iter().find(|o| o.path == "spacer.width");
    assert_eq!(width.map(|o| o.place.clone()), Some(place));
    let mut config = Config::default();
    config.widgets.left.push(crate::widgets::SPACER.into());
    let s = showing(area("Bar"), 0, &config);
    let widgets = &s.part().groups[0];
    assert!(widgets.rows.iter().any(|r| r.path == "spacer.width"));
    assert!(s.shown_rows().into_iter().all(|r| r.path != "spacer.width"));
    for size in [SCREEN, FLOATING] {
        assert!(s.placed(size, "spacer.width").is_none());
    }
}
