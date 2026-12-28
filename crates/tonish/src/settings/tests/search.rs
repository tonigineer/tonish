//! The find bar, which Ctrl+F brings down over the page, and the rows it
//! finds.

use std::time::Duration;

use super::*;

/// Typed into the find bar, which Ctrl+F brings down.
pub(super) fn search(s: &mut Settings, words: &str) {
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    assert!(s.editing() && s.finding());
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
    let hovers = "Panels & Hovers › Hovers › Behaviour".to_owned();
    assert_eq!(found(&s), [(hovers, vec!["hover.delay"])]);
    // By its group: every row of it that applies.
    let s = searched("pulling off");
    let pulling = &AREAS[area("Motion")].parts[0].groups[1];
    assert_eq!(pulling.title, "Pulling off");
    let rows: Vec<_> = s.applying(pulling.rows).iter().map(|r| r.path).collect();
    assert!(rows.len() > 1);
    let title = "Motion › Springs › Pulling off".to_owned();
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
    // By its area: every part of it.
    let s = searched("media");
    let have: Vec<_> = found(&s).into_iter().map(|(title, _)| title).collect();
    for title in ["Media › Sound › Panel", "Media › Video › Playing"] {
        assert!(have.contains(&title.to_owned()), "{title} in {have:?}");
    }
    // And by its name in the settings file.
    let s = searched("close_after");
    let panels = "Panels & Hovers › Panels › Opening".to_owned();
    assert_eq!(found(&s), [(panels, vec!["panel.close_after"])]);
}

/// The paths of the rows the search found.
fn paths(s: &Settings) -> Vec<&'static str> {
    found(s).into_iter().flat_map(|(_, rows)| rows).collect()
}

/// Auto-hide by words of what it says it does, which neither its label,
/// its group, its place nor its path holds.
#[test]
fn a_word_of_a_row_s_description_finds_it() {
    let words = "tiled window that fills";
    let hide = row("bar.hide");
    assert!(hide.about.contains(words));
    let (area, part) = place(hide.path);
    let place = super::super::search::place(&AREAS[area], &AREAS[area].parts[part]);
    for text in [hide.label, hide.path, &place] {
        assert!(!text.to_lowercase().contains("tiled"), "{text}");
    }
    assert_eq!(paths(&searched(words)), ["bar.hide"]);
    assert_eq!(paths(&searched("TILED WINDOW")), ["bar.hide"]);
}

/// Words nobody would find a setting by otherwise: the sound's step and
/// its most by the volume, the frames by fps, Do not disturb by dnd, and
/// every row of the connection by wifi, none of the traffic's, whose
/// section is another.
#[test]
fn a_keyword_finds_the_rows_under_its_path() {
    let volume = paths(&searched("volume"));
    for path in ["sound.step", "sound.most"] {
        assert!(volume.contains(&path), "{path} in {volume:?}");
        let row = row(path);
        for text in [row.label, row.about, row.path] {
            assert!(!text.to_lowercase().contains("volume"), "{path}: {text}");
        }
    }
    assert_eq!(paths(&searched("fps")), ["animation.max_fps"]);
    let dnd = paths(&searched("dnd"));
    for path in ["session.dnd", "notifications.dnd.critical"] {
        assert!(dnd.contains(&path), "{path} in {dnd:?}");
    }
    let s = searched("wifi");
    let wifi = paths(&s);
    let network: Vec<_> = (rows().filter(|r| r.path.starts_with("network.")))
        .filter(|r| r.found() && !s.left_out.contains(r.path))
        .map(|r| r.path)
        .collect();
    assert!(network.len() > 5);
    for path in &network {
        assert!(wifi.contains(path), "{path} in {wifi:?}");
    }
    assert!(wifi.iter().all(|p| !p.starts_with("net.")), "{wifi:?}");
}

/// As no other word does: the quiet hours' times, which hang on their
/// switch, off as shipped, are under Do not disturb's words and not
/// found by them.
#[test]
fn a_keyword_finds_no_row_that_does_not_apply() {
    let s = searched("dnd");
    let hours = ["notifications.dnd.hours.from", "notifications.dnd.hours.to"];
    for path in hours {
        assert!(s.left_out.contains(path), "{path} applies");
        assert!(!paths(&s).contains(&path), "{path}");
    }
    let mut config = Config::default();
    (row("notifications.dnd.hours.on").set)(&mut config, &Value::Bool(true));
    let mut s = showing(0, 0, &config);
    search(&mut s, "dnd");
    for path in hours {
        assert!(paths(&s).contains(&path), "{path}");
    }
}

/// What sets nothing by itself, or belongs to its part alone, is no
/// setting to find: the About area's figures, which are all it holds, the
/// bar's lists, a widget's part of the bar and the clock's codes.
#[test]
fn only_settings_are_found() {
    let s = searched("about");
    let have = found(&s);
    assert!(have.is_empty(), "{have:?}");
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
    assert!(s.lay(FLOATING).stages.is_empty());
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

/// An override shows only once it is set, and the search finds only what
/// shows.
#[test]
fn the_search_finds_an_override_set_and_not_one_that_follows_the_scheme() {
    let surface = "theme.overrides.dark.surface";
    let mut config = Config::default();
    config.theme.mode = crate::config::Mode::Auto;
    (row(surface).set)(&mut config, &Value::Text("#000000".into()));
    let mut s = Settings::default();
    s.take(&config);
    search(&mut s, "surface");
    let overrides: Vec<_> = (found(&s).into_iter())
        .filter(|(title, _)| title.contains("Overrides"))
        .collect();
    let dark = "Colours › Scheme › Dark Overrides".to_owned();
    assert_eq!(overrides, [(dark, vec![surface])]);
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
    glided(&mut s, FLOATING);
    drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Lucide);
    let field = amid(s.search_rect(FLOATING));
    assert_eq!(s.hit(field, FLOATING, &none()), Some(Hit::Search));
    s.press(field, window(FLOATING), &config, SCREEN, &none());
    typed(&mut s, "ble");
    assert_eq!(s.query, "wobble");
    // Emptied, the part shows again though the field is still typed into.
    for _ in 0..6 {
        s.key(Key::Backspace);
    }
    assert!(!s.searching() && s.editing());
}

/// What was pasted, as though it were typed: the find bar's field is one
/// of the settings', and its line breaks come as `\n`.
#[test]
fn ctrl_v_in_the_find_bar_finds_what_was_pasted() {
    let mut s = searched("");
    crate::clipboard::stand_in(" wobble\n");
    assert_eq!(s.key(Key::Ctrl('v')), Some(Response::Nothing));
    let (to, text) = crate::clipboard::one_paste();
    assert_eq!(to, crate::clipboard::To::Settings("search", Field::Search));
    assert_eq!(s.paste("search", Field::Search, &text), Response::Redraw);
    assert_eq!(s.query, "wobble");
    let rows: Vec<_> = found(&s).into_iter().flat_map(|(_, rows)| rows).collect();
    assert!(rows.contains(&"animation.wobble.amount"), "{rows:?}");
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
            .filter(|p| label_x(p) + s.names[p.row.path] <= arrow_rect(p)[0].x)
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
    let mut s = Settings::default();
    show_with(&mut s, FLOATING, "widgets.capsule.show", &config);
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

/// Auto-hide, as people write it open, closed and hyphenated, in any case,
/// and by a word of it.
#[test]
fn a_hyphenated_name_is_found_written_open_closed_or_hyphenated() {
    let place = "Bar › Size & Position › Placement".to_owned();
    for words in ["auto hide", "autohide", "auto-hide", "Auto-Hide"] {
        let s = searched(words);
        assert_eq!(found(&s), [(place.clone(), vec!["bar.hide"])], "{words}");
    }
    let s = searched("hide");
    let paths: Vec<_> = found(&s).into_iter().flat_map(|(_, rows)| rows).collect();
    assert!(paths.contains(&"bar.hide") && paths.len() > 1, "{paths:?}");
}

/// The spacers' widths show on the ruler over the bar's parts rather than
/// in their part, but they are settings all the same: the search finds
/// each in its group, as a slider, and the command line offers it, by the
/// same place.
#[test]
fn the_spacers_widths_are_found_and_offered_but_not_in_the_part() {
    let paths = ["spacer.width", "spacer2.width", "spacer3.width"];
    let place = "Bar › Widgets › Arrange".to_owned();
    assert_eq!(
        found(&searched("spacer")),
        [(place.clone(), paths.to_vec())]
    );
    let s = searched("spacer 2 width");
    assert_eq!(found(&s), [(place.clone(), vec!["spacer2.width"])]);
    let slider = s.placed(FLOATING, "spacer2.width").expect("found");
    assert!(matches!(slider.row.control, Control::Slider(_)));
    let offers = offer(&Config::default(), &none());
    for path in paths {
        let width = offers.iter().find(|o| o.path == path);
        assert_eq!(
            width.map(|o| o.place.clone()),
            Some(place.clone()),
            "{path}"
        );
    }
    let s = showing(area("Bar"), 2, &Config::default());
    let widgets = &s.part().groups[0];
    for path in paths {
        assert!(widgets.rows.iter().any(|r| r.path == path), "{path}");
        assert!(s.shown_rows().into_iter().all(|r| r.path != path), "{path}");
        for size in [SCREEN, FLOATING] {
            assert!(s.placed(size, path).is_none(), "{path}");
        }
    }
}

/// The pixels of the settings drawn in a window `size` large with `config`,
/// by the CPU, and how many there are across.
fn painted(s: &mut Settings, size: (f32, f32), config: &Config) -> (Vec<u8>, usize) {
    let (scene, _) = drawn_in(s, size, config, &none(), IconSet::Tonish);
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut px = vec![0; w * h * 4];
    renderer::cpu::draw(&mut px, w, h, 1.0, &scene.shapes);
    (px, w)
}

/// As the window's last frame was drawn long ago, as after it sat still,
/// which a motion's first step must not take for the time it moved in.
fn sat_still(s: &mut Settings) {
    s.stepped = Instant::now().checked_sub(Duration::from_secs(2));
}

/// The sidebar holds no field, and nothing on the title's line finds
/// until Ctrl+F brings the bar down, a frame's step at a time however long
/// the window sat still, to rest on the title's line in the middle of the
/// room it leaves, which the quit button ends short of the column's end,
/// typed into, with how to put it away at its end.
#[test]
fn ctrl_f_brings_the_find_bar_down_over_the_page_typed_into() {
    let config = Config::default();
    let mut s = showing(0, 0, &config);
    let (scene, _) = drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
    let prompt = written(&scene, "Find a setting", m().field_text());
    assert!(prompt.is_none_or(|at| at.is_empty()), "no field at rest");
    let below = (m().header() + m().field_h()) as usize;
    for y in (0..=below).step_by(2) {
        for x in (0..FLOATING.0 as usize).step_by(4) {
            let at = (x as f32, y as f32);
            assert_ne!(s.hit(at, FLOATING, &none()), Some(Hit::Search), "{at:?}");
        }
    }
    assert!(!s.moving());
    sat_still(&mut s);
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    assert!(s.editing() && s.finding() && s.moving());
    let mut drops = Vec::new();
    let frames = glide_on(&mut s, FLOATING, |s| drops.push(s.find_drop));
    assert!(frames > 1, "{drops:?}");
    assert!(drops[0] < s.find_out() / 2.0, "no leap: {drops:?}");
    assert!(drops.windows(2).all(|d| d[0] < d[1]), "{drops:?}");
    let bar @ [b0, b1] = s.search_rect(FLOATING);
    assert_eq!((b0.y + b1.y) / 2.0, m().header());
    let (x0, x1) = (s.title_at(FLOATING), s.title_end(FLOATING));
    assert!(x1 < s.column(FLOATING).1);
    assert!((b1.x - b0.x - m().find()).abs() < 0.01, "{bar:?}");
    assert!(
        ((b0.x - x0) - (x1 - b1.x)).abs() < 0.01,
        "{bar:?} in {x0}..{x1}"
    );
    assert_eq!(s.hit(amid(bar), FLOATING, &none()), Some(Hit::Search));
    let (scene, _) = drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
    if let Some(at) = written(&scene, "Esc", m().small()) {
        assert!(at.iter().any(|&r| inside(r, bar)), "{at:?} in {bar:?}");
    }
    // Typed into already, it stays as it is.
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Nothing));
}

/// Escape, or a press elsewhere with the bar empty, sends it back up, its
/// first frame a step of no time however long the window sat still; with
/// text in it, a press elsewhere leaves it out, and Ctrl+F types into it
/// again from its end.
#[test]
fn the_find_bar_goes_back_up_once_it_holds_nothing() {
    let config = Config::default();
    let win = window(FLOATING);
    let goes_up = |s: &mut Settings| {
        assert!(!s.editing() && !s.finding() && s.moving());
        sat_still(s);
        s.advance(Instant::now(), FLOATING);
        assert_eq!(s.find_drop, s.find_out(), "no leap");
        let mut drops = Vec::new();
        let frames = glide_on(s, FLOATING, |s| drops.push(s.find_drop));
        assert!(frames > 1, "{drops:?}");
        assert!(drops.windows(2).all(|d| d[0] > d[1]), "{drops:?}");
        assert_eq!(s.find_drop, 0.0);
    };
    let mut s = Settings::default();
    let delay = show_on(&mut s, FLOATING, "hover.delay");
    let label = amid(s.label_rect(&delay).unwrap());
    search(&mut s, "");
    glided(&mut s, FLOATING);
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    goes_up(&mut s);
    // A press on a label does nothing of its own, but leaves the bar.
    search(&mut s, "");
    glided(&mut s, FLOATING);
    assert_eq!(
        s.hit(label, FLOATING, &none()),
        Some(Hit::Label("hover.delay"))
    );
    assert_eq!(
        s.press(label, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    goes_up(&mut s);
    search(&mut s, "clock");
    glided(&mut s, FLOATING);
    let found = (s.rows(FLOATING).into_iter())
        .find(|p| !p.row.label.is_empty())
        .unwrap();
    let label = amid(s.label_rect(&found).unwrap());
    assert_eq!(
        s.hit(label, FLOATING, &none()),
        Some(Hit::Label(found.row.path))
    );
    assert_eq!(
        s.press(label, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(!s.editing() && s.finding() && !s.moving());
    assert_eq!(s.find_drop, s.find_out());
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    typed(&mut s, "s");
    assert_eq!(s.query, "clocks");
}

/// A text field typed into sets what it says first, as a press elsewhere
/// would, and what lies over the page closes: the list of fonts, the
/// schemes, and the sidebar folded out.
#[test]
fn ctrl_f_commits_a_field_typed_into_and_closes_what_is_open() {
    let config = Config::default();
    let typing_search = |s: &Settings| s.editing.as_ref().is_some_and(|e| e.path == "search");
    let mut s = Settings::default();
    let at = field(&mut s, "clock.format");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    s.key(Key::Left);
    typed(&mut s, " %a");
    let format = vec![("clock.format", Value::Text("{:%H:%M %a}".into()))];
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Change(format)));
    assert!(typing_search(&s));
    let mut s = Settings::default();
    let button = middle(picker_rect(&show(&mut s, "font.family")));
    assert_eq!(press(&mut s, button, &config), Response::Redraw);
    assert!(s.font_list.is_some());
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    assert!(s.font_list.is_none() && typing_search(&s));
    let mut s = Settings::default();
    let button = control(&mut s, "theme.scheme");
    assert_eq!(press(&mut s, button, &config), Response::Redraw);
    assert!(s.schemes);
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    assert!(!s.schemes && typing_search(&s));
    let mut s = Settings::default();
    let menu = amid(s.menu_rect());
    let win = window(NARROW);
    assert_eq!(
        s.press(menu, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.sidebar(NARROW));
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    assert!(!s.sidebar(NARROW) && typing_search(&s));
}

/// Folded, the bar starts past the button the sidebar comes out at, so
/// that a press there still brings it out: in a window too narrow for the
/// bar's whole width too, where the column's middle would put it over the
/// button.
#[test]
fn in_a_narrow_window_the_find_bar_leaves_the_menu_button_free() {
    let narrower = (480.0, NARROW.1);
    for size in [NARROW, narrower] {
        let mut s = Settings::default();
        assert!(s.folded(size));
        search(&mut s, "");
        glided(&mut s, size);
        let bar @ [b0, b1] = s.search_rect(size);
        let menu @ [_, m1] = s.menu_rect();
        assert!(b0.x > m1.x, "{size:?}: {bar:?} past {menu:?}");
        assert!(b1.x <= size.0 - m().margin(), "{size:?}: {bar:?}");
        assert_eq!(s.hit(amid(bar), size, &none()), Some(Hit::Search));
        assert_eq!(s.hit(amid(menu), size, &none()), Some(Hit::Menu));
    }
}

/// Its room ends short of the ✕ at the title line's end, so that a press
/// there still closes the window, and the bar never covers it: in a window
/// too narrow for the bar's whole width too, where the column's end would
/// put it over the button.
#[test]
fn the_find_bar_leaves_the_quit_button_free() {
    let narrower = (480.0, NARROW.1);
    for size in [FLOATING, NARROW, narrower] {
        let mut s = Settings::default();
        search(&mut s, "");
        glided(&mut s, size);
        let bar @ [_, b1] = s.search_rect(size);
        let quit @ [q0, _] = s.quit_rect(size);
        assert!(b1.x < q0.x, "{size:?}: {bar:?} before {quit:?}");
        assert_eq!(s.hit(amid(bar), size, &none()), Some(Hit::Search));
        assert_eq!(s.hit(amid(quit), size, &none()), Some(Hit::Quit));
    }
}

/// Under the bar, the shadow the panels cast, over the page, which the bar
/// hides; with a strength of 0, the page alone.
#[test]
fn the_find_bar_casts_the_panels_shadow_and_none_without_one() {
    let mut config = Config::default();
    assert!(config.shadow.casts());
    let mut s = showing(0, 0, &config);
    search(&mut s, "");
    glided(&mut s, FLOATING);
    let [b0, b1] = s.search_rect(FLOATING);
    let x = ((b0.x + b1.x) / 2.0) as usize;
    let (under, across) = (b1.y as usize + 2, ((b0.y + b1.y) / 2.0) as usize);
    let (px, w) = painted(&mut s, FLOATING, &config);
    let shade = crate::testing::at(&px, w, (x, under));
    assert!(crate::testing::shaded(shade), "{shade:?}");
    let bar = crate::testing::at(&px, w, (x, across));
    assert_eq!(bar[3], 255, "the page doesn't show through: {bar:?}");
    config.shadow.strength = 0.0;
    let (px, w) = painted(&mut s, FLOATING, &config);
    assert_eq!(crate::testing::at(&px, w, (x, under)), [0; 4]);
}

/// Out, or on its way, the bar is up at once as the window closes, so that
/// it opens again with nothing moving.
#[test]
fn the_window_closing_puts_the_find_bar_up_at_once() {
    let mut s = showing(0, 0, &Config::default());
    search(&mut s, "clock");
    glided(&mut s, FLOATING);
    assert_eq!(s.find_drop, s.find_out());
    s.cancel();
    assert!(!s.finding() && !s.moving());
    assert_eq!(s.find_drop, 0.0);
    search(&mut s, "clock");
    s.advance(Instant::now() + Duration::from_millis(20), FLOATING);
    assert!(s.find_drop > 0.0 && s.moving());
    s.cancel();
    assert!(!s.moving());
    assert_eq!(s.find_drop, 0.0);
}
