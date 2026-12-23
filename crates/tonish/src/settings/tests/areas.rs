//! The areas in the sidebar, and their parts on one page, each under its
//! heading and with a tab in the strip over it; the sidebar folded in a
//! narrow window, the one column the groups run in, and scrolling.

use std::collections::HashMap;

use super::search::search;
use super::*;
use crate::icons::symbols::Symbol;
use crate::widgets::{KINDS, SPACERS, is_spacer};

const APPS: &str = "Apps";

#[test]
fn the_sidebar_holds_the_fourteen_areas_and_each_its_parts() {
    let have: Vec<(&str, Vec<&str>)> = (AREAS.iter())
        .map(|a| (a.name, a.parts.iter().map(|p| p.name).collect()))
        .collect();
    let want = [
        ("Appearance", vec!["Colours & Text", "Icons", "Controls"]),
        ("App Colours", vec!["App Colours"]),
        ("Bar", vec!["Bar"]),
        (
            "Screens",
            vec!["Scale & Brightness", "Frame & Corners", "Windows"],
        ),
        (
            "Panels & Motion",
            vec!["Panels", "Hovers", "Motion", "Liquid"],
        ),
        (
            "Sound",
            vec!["Sound", "Indicator", "Fullscreen Line", "Video"],
        ),
        ("Network", vec!["Connection", "Bluetooth", "Traffic"]),
        (
            "System",
            vec!["CPU & Memory", "GPU", "Disks", "NZXT", "Updates", "OS Logo"],
        ),
        ("Workspaces", vec!["Workspaces", "Layout"]),
        (APPS, vec!["Launcher", "Tray"]),
        ("Notifications", vec!["Notifications", "Do Not Disturb"]),
        ("Clock", vec!["Clock"]),
        (
            "Power",
            vec!["Power Menu", "Battery", "Power Mode", "Game Mode"],
        ),
        ("About", vec!["About"]),
    ];
    assert_eq!(have, want);
    assert_eq!(AREAS[ABOUT].name, "About");
}

/// Second, after Appearance, whose colours it takes to the other apps:
/// in three groups, a switch for each app tonish colours, each on its own
/// one of `theme.apps` alone.
#[test]
fn the_app_colours_area_has_a_switch_per_app() {
    let colours = &AREAS[1];
    assert_eq!(
        (colours.name, colours.symbol),
        ("App Colours", Symbol::Droplet)
    );
    let [part] = colours.parts else {
        panic!("{} parts", colours.parts.len());
    };
    assert!(part.widget.is_none());
    let groups: Vec<(&str, Vec<&str>)> = (part.groups.iter())
        .map(|g| (g.title, g.rows.iter().map(|r| r.label).collect()))
        .collect();
    let want = [
        ("Desktop", vec!["GTK", "Qt", "Hyprland"]),
        (
            "Terminal",
            vec!["kitty", "btop", "cava", "yazi", "Neovim", "lazygit"],
        ),
        (
            "Programs",
            vec![
                "Vesktop",
                "Zed",
                "Code",
                "Zen",
                "Spicetify",
                "LibreOffice",
                "Luciole",
            ],
        ),
    ];
    assert_eq!(groups, want);
    let shipped = Config::default();
    for r in part.groups.iter().flat_map(|g| g.rows) {
        assert!(matches!(r.control, Control::Toggle), "{}", r.path);
        assert!(r.path.starts_with("theme.apps."), "{}", r.path);
        assert_eq!((r.get)(&shipped), Value::Bool(false), "{}", r.path);
        let mut on = shipped.clone();
        (r.set)(&mut on, &Value::Bool(true));
        assert_eq!((r.get)(&on), Value::Bool(true), "{}", r.path);
        let others = (part.groups.iter().flat_map(|g| g.rows)).filter(|o| o.path != r.path);
        for other in others {
            assert_eq!(
                (other.get)(&on),
                Value::Bool(false),
                "{} turns {} on",
                r.path,
                other.path
            );
        }
    }
}

/// After Apps, with the bell: the bell's part, which a click on its name
/// among the bar's widgets opens, and Do not disturb's. A search for what
/// the history keeps finds it there.
#[test]
fn the_notifications_have_an_area_of_their_own_with_the_bell() {
    let notifications = area("Notifications");
    assert_eq!(notifications, area(APPS) + 1);
    assert_eq!(AREAS[notifications].symbol, Symbol::Bell);
    assert_eq!(part_of("notifications"), Some((notifications, 0)));
    assert_eq!(place("notifications.history"), (notifications, 0));
    assert_eq!(place("notifications.dnd.morning"), (notifications, 1));
    let mut s = showing(0, 0, &Config::default());
    search(&mut s, "kept");
    let titles: Vec<String> = (s.shown().into_iter())
        .flat_map(|s| s.groups)
        .map(|g| g.title)
        .collect();
    let kept = "Notifications › Notifications › Notifications".to_owned();
    assert!(titles.contains(&kept), "{titles:?}");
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
    // among the bar's opens, but the spacers, whose widths the ruler over
    // the lists sets.
    for kind in KINDS {
        let part = part_of(kind.name);
        assert_eq!(part.is_none(), is_spacer(kind.name), "{}", kind.name);
    }
    let widgets = (AREAS.iter().flat_map(|a| a.parts)).filter_map(|p| p.widget);
    assert_eq!(widgets.count(), KINDS.len() - SPACERS.len());
}

#[test]
fn every_widget_s_groups_come_in_one_order() {
    let rank = |title: &str| GROUPS.iter().position(|g| *g == title);
    let mut widgets = 0;
    for part in AREAS
        .iter()
        .flat_map(|a| a.parts)
        .filter(|p| whole_widget(p).is_some())
    {
        let widget = part.widget.unwrap();
        widgets += 1;
        // What is its own comes between the panel's and the readings', and
        // a group of previews before them all.
        let own = rank(group::READINGS).unwrap();
        let order: Vec<usize> = (part.groups.iter())
            .skip_while(|g| g.previews())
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
    // All but the spacers, which have no part, and the brightness, which
    // shares the scale's.
    assert_eq!(widgets, KINDS.len() - SPACERS.len() - 1);
}

/// Its colour, its scale, its font, its icons and its hover's form, alike
/// in every widget's part, right after what it shows on the bar, past the
/// previews across the part's top where it has them; but no form for the
/// widgets that have no hover, whose form would set nothing.
#[test]
fn every_widget_s_part_has_the_look_group_second() {
    const WITHOUT_HOVER: [&str; 3] = ["tray", "power", "workspaces"];
    for kind in KINDS.iter().filter(|k| !is_spacer(k.name)) {
        let w = kind.name;
        let (a, p) = part_of(w).unwrap();
        let groups = AREAS[a].parts[p].groups;
        let groups = &groups[groups.iter().take_while(|g| g.previews()).count()..];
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
        let hover = !WITHOUT_HOVER.contains(&w);
        let paths: Vec<_> = look.rows.iter().map(|r| r.path).collect();
        let mut want = vec![
            "color",
            "scale",
            "font.family",
            "font.weight",
            "icons.set",
            "icons.style",
        ];
        want.extend(hover.then_some("hover"));
        let want: Vec<_> = want.iter().map(|p| format!("{w}.look.{p}")).collect();
        assert_eq!(paths, want, "{w}");
        let labels: Vec<_> = look.rows.iter().map(|r| r.label).collect();
        let mut want = vec!["Colour", "Scale", "Font", "Weight", "Icons", "Style"];
        want.extend(hover.then_some("Hover"));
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
        .filter(|n| !is_spacer(n))
        .collect();
    placed.sort_unstable();
    let mut want = kinds.clone();
    want.sort_unstable();
    assert_eq!(placed, want);
}

/// On every area, in every window: a heading for each part, in the parts'
/// order, across the whole column; each part's groups between its heading
/// and the next; and more room between two parts than between two groups.
#[test]
fn every_part_of_an_area_follows_the_one_before_under_its_heading() {
    // Under Hyprland, outside which the part of its windows has no row.
    crate::hyprland::stand_in(crate::hyprland::Desktop::sample());
    let config = Config::default();
    for size in [size(), FLOATING, NARROW] {
        for (a, area) in AREAS.iter().enumerate() {
            let s = showing(a, 0, &config);
            let laid = s.lay(size);
            let of = format!("{} in {size:?}", area.name);
            let parts: Vec<_> = laid.headings.iter().map(|&(part, _)| part).collect();
            assert_eq!(parts, (0..area.parts.len()).collect::<Vec<_>>(), "{of}");
            let across = s.column(size);
            let [v0, _] = s.view(size);
            assert_eq!(laid.headings[0].1[0].y, v0.y, "{of}");
            for (i, &(part, [h0, h1])) in laid.headings.iter().enumerate() {
                let of = format!("{} of {of}", area.parts[part].name);
                assert_eq!((h0.x, h1.x), across, "{of}");
                assert_eq!(h1.y - h0.y, m().heading(), "{of}");
                let next = laid.headings.get(i + 1).map(|(_, [n0, _])| n0.y);
                // The part's groups, and the animation of its motions where
                // it holds any.
                let mut boxes: Vec<_> = (laid.rows.iter())
                    .filter(|p| place(p.row.path).1 == part)
                    .map(|p| p.group)
                    .collect();
                boxes.extend(
                    (laid.stages.iter())
                        .filter(|(of, _)| *of == part)
                        .map(|(_, stage)| *stage),
                );
                let top = boxes.iter().map(|[a, _]| a.y).fold(f32::MAX, f32::min);
                let bottom = boxes.iter().map(|[_, b]| b.y).fold(f32::MIN, f32::max);
                assert_eq!(top, h1.y, "{of} starts under its heading");
                if let Some(n) = next {
                    let gap = n - bottom;
                    assert!((gap - m().section_gap()).abs() < 0.01, "{of}: {gap}");
                    assert!(m().section_gap() > m().gap());
                }
            }
        }
    }
}

/// The strip over every area, an area of one part's too, so that every
/// area starts alike, with a tab for each part, its name written in it;
/// and none over what the search found.
#[test]
fn every_area_shows_its_tabs_but_over_what_the_search_found() {
    let config = Config::default();
    let below = m().top() + m().tabs() + m().below_tabs();
    let mut one = Vec::new();
    for (a, area) in AREAS.iter().enumerate() {
        let mut s = showing(a, 0, &config);
        let (scene, _) = drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
        let names: Vec<_> = s.tabs().iter().map(|t| t.name).collect();
        let parts: Vec<_> = area.parts.iter().map(|p| p.name).collect();
        assert_eq!(names, parts);
        assert_eq!(s.top(), below, "{}", area.name);
        let tabs = s.tab_rects(FLOATING);
        assert_eq!(tabs.len(), parts.len(), "{}", area.name);
        for (i, r) in tabs {
            let Some(at) = written(&scene, parts[i], m().label()) else {
                continue;
            };
            assert!(
                at.iter().any(|&w| inside(w, r)),
                "{} is not written in its tab",
                parts[i]
            );
        }
        if area.parts.len() == 1 {
            one.push(area.name);
        }
    }
    assert_eq!(one, ["App Colours", "Bar", "Clock", "About"]);
    let mut s = showing(area("Clock"), 0, &config);
    search(&mut s, "format");
    assert!(s.tabs().is_empty() && s.tab_rects(FLOATING).is_empty());
    assert_eq!(s.top(), m().top());
}

/// Bar, Clock, Power and About, though their title names their one
/// part already: the page from its top, under its part's heading, right
/// under the strip, with the part's name written in it.
#[test]
fn every_part_has_its_heading_a_one_part_area_s_too() {
    let config = Config::default();
    for (a, area) in AREAS.iter().enumerate() {
        if area.parts.len() > 1 {
            continue;
        }
        let mut s = showing(a, 0, &config);
        let (scene, _) = drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
        let laid = s.lay(FLOATING);
        let [(0, heading)] = laid.headings[..] else {
            panic!("{}: {:?}", area.name, laid.headings);
        };
        assert_eq!(heading[0].y, s.view(FLOATING)[0].y, "{}", area.name);
        assert_eq!(laid.start(0), 0.0);
        let top = (laid.groups.iter()).fold(f32::MAX, |y, (_, [g, _])| y.min(g.y));
        assert_eq!(top, heading[1].y, "{} starts under its heading", area.name);
        let name = area.parts[0].name;
        if let Some(at) = written(&scene, name, m().heading_text()) {
            assert!(at.iter().any(|&w| inside(w, heading)), "{name}: {at:?}");
        }
    }
}

/// From the GPU's heading on System, with the GPU on the left of the bar
/// and the disks off it: each heading in sight has its name, a step larger
/// than a label; after it, where the bar holds its widget, smaller and
/// fainter; and a faint line from past them to the column's end. Nothing
/// comes before the name, and on Appearance's first part, no widget's
/// whole, nothing between the name and the line.
#[test]
fn a_part_s_heading_is_its_name_where_the_bar_holds_its_widget_and_a_faint_line() {
    let mut config = Config::default();
    config.widgets.left = vec!["gpu".into()];
    config.widgets.center.clear();
    config.widgets.right.clear();
    let theme = crate::theme::Theme::builtin();
    let faint = theme.on_surface.alpha(0.08);
    let mut s = showing(area("System"), 1, &config);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let laid = s.lay(SCREEN);
    let [v0, v1] = s.view(SCREEN);
    let in_sight: Vec<_> = (laid.headings.iter())
        .filter(|(_, [a, b])| a.y >= v0.y && b.y <= v1.y)
        .copied()
        .collect();
    let names: Vec<_> = in_sight
        .iter()
        .map(|(p, _)| s.area().parts[*p].name)
        .collect();
    assert_eq!(names, ["GPU", "Disks"]);
    let mut colours = Settings::default();
    let (plain, _) = drawn_on(&mut colours, &config, &none(), IconSet::Tonish);
    let first = colours.lay(SCREEN).headings[0];
    let headings =
        (in_sight.into_iter().map(|h| (&scene, h, &s))).chain([(&plain, first, &colours)]);
    for (scene, (part, heading), s) in headings {
        let name = s.area().parts[part].name;
        let words = match name {
            "GPU" => Some("On the bar, left"),
            "Disks" => Some("Not on the bar"),
            _ => None,
        };
        let shapes: Vec<_> = (scene.shapes.iter())
            .filter(|sh| inside(sh.bounds(), heading))
            .collect();
        let line = (shapes.iter())
            .find(|sh| sh.color() == faint)
            .unwrap_or_else(|| panic!("{name} has no line"))
            .bounds();
        assert!((line[1].x - heading[1].x).abs() <= 1.0, "{name}'s line");
        let Some(at) = written(scene, name, m().heading_text()) else {
            continue;
        };
        let texts = 1 + usize::from(words.is_some());
        assert_eq!(shapes.len(), texts + 1, "{name}: only its words and line");
        let [n0, n1] = *(at.iter().find(|&&r| inside(r, heading)))
            .unwrap_or_else(|| panic!("{name} is not written in its heading: {at:?}"));
        assert!(n0.x < heading[0].x + 2.0, "nothing before {name}");
        let end = match words {
            Some(words) => {
                let at = written(scene, words, m().small()).unwrap_or_default();
                let [w0, w1] = *(at.iter().find(|&&r| inside(r, heading)))
                    .unwrap_or_else(|| panic!("{name} says not {words:?}: {at:?}"));
                assert!(w0.x > n1.x, "{words:?} after {name}");
                let fainter = theme.on_surface.alpha(0.45);
                let shape = (shapes.iter())
                    .find(|sh| sh.bounds() == [w0, w1])
                    .expect("the words' shape");
                assert_eq!(shape.color(), fainter, "{words:?}");
                w1.x
            }
            None => n1.x,
        };
        assert!(end < line[0].x, "{name}'s line after its words");
    }
    assert!(m().small() < m().label() && m().label() < m().heading_text());
}

/// In the words the bar's parts and Part of the Bar name them by, and only
/// on a part that is a widget's whole: not on Scale & Brightness, the
/// brightness's, which starts with the scale of every surface.
#[test]
fn a_widget_s_heading_says_where_the_bar_holds_it() {
    let mut config = Config::default();
    config.widgets.left = vec!["gpu".into()];
    config.widgets.center = vec!["clock".into()];
    config.widgets.right = vec!["sound".into()];
    let mut s = Settings::default();
    s.take(&config);
    let said = ["gpu", "clock", "sound", "disks"].map(|w| s.whereabouts(w));
    assert_eq!(
        said,
        [
            "On the bar, left",
            "On the bar, center",
            "On the bar, right",
            "Not on the bar",
        ]
    );
    let mut wholes = 0;
    for part in AREAS.iter().flat_map(|a| a.parts) {
        match whole_widget(part) {
            Some(widget) => {
                assert_eq!(part.widget, Some(widget));
                wholes += 1;
            }
            None => assert!(
                part.widget.is_none() || part.name == "Scale & Brightness",
                "{} is a widget's whole",
                part.name
            ),
        }
    }
    // All but the spacers, which have no part, and the brightness.
    assert_eq!(wholes, KINDS.len() - SPACERS.len() - 1);
    let screens = &AREAS[area("Screens")].parts[0];
    assert_eq!(
        (screens.widget, whole_widget(screens)),
        (Some("brightness"), None)
    );
}

/// Each tab as wide as its name and the room either side of it, a widget's
/// part's too, with its name from that room on.
#[test]
fn the_tabs_hold_no_room_but_for_their_names() {
    let config = Config::default();
    let mut s = showing(area("System"), 0, &config);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    assert_eq!(s.strip(SCREEN), 0.0, "the strip fits");
    let tabs = s.tab_rects(SCREEN);
    for ((part, (a, b)), (_, r)) in s.tabs().iter().zip(s.spans()).zip(tabs) {
        let name = part.name;
        assert!(part.widget.is_some(), "{name} is a widget's");
        let want = s.widths[name] + 2.0 * m().tab_pad();
        assert!((b - a - want).abs() < 0.01, "{name}: {} for {want}", b - a);
        let Some(at) = written(&scene, name, m().label()) else {
            continue;
        };
        let [n0, _] = *(at.iter().find(|&&w| inside(w, r)))
            .unwrap_or_else(|| panic!("{name} is not written in its tab"));
        let from = r[0].x + m().tab_pad();
        assert!((n0.x - from).abs() < 2.0, "{name} at {} from {from}", n0.x);
    }
}

/// Every tab of System in turn, back to the first and on again: the page
/// glides to its part's heading, right under the strip, or as near as the
/// page's end lets it, and the tab stays marked. Another area and back,
/// the area is where it was.
#[test]
fn a_click_on_a_tab_brings_its_part_s_heading_under_the_strip_and_marks_it() {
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
    assert_eq!(tabs.len(), 6);
    let [v0, _] = s.view(size());
    let mut short = 0;
    for i in [1, 2, 3, 4, 5, 0, 3] {
        assert_eq!(press(&mut s, middle(tabs[i].1), &config), Response::Redraw);
        let laid = s.lay(size());
        assert_eq!((s.part_index(), s.scrolled().to), (i, laid.start(i)));
        glided(&mut s, size());
        let laid = s.lay(size());
        let [h0, _] = laid.headings[i].1;
        let at = s.scrolled().at;
        let name = s.part().name;
        if at < laid.run.most() {
            assert_eq!(h0.y, v0.y, "{name}'s heading under the strip");
        } else {
            assert!(h0.y >= v0.y, "{name}'s heading in sight");
            short += 1;
        }
        assert_eq!(s.part_index(), i, "{name} marked");
    }
    assert!(short > 0, "a part near the end, whose heading stays below");
    let (part, scrolled) = (s.part_index(), s.scrolled());
    let clock = middle(s.area_rect(area("Clock"), size()));
    press(&mut s, clock, &config);
    assert_eq!(s.part().name, "Clock");
    assert_eq!(s.tab_rects(size()).len(), 1, "an area of one part, its tab");
    press(&mut s, system, &config);
    assert_eq!(s.area().name, "System");
    assert_eq!((s.part_index(), s.scrolled()), (part, scrolled));
}

/// On System, from the page's top on to Disks' heading, past the GPU's, a
/// frame of a 60 Hz monitor at a time.
#[test]
fn a_tab_s_glide_eases_to_its_part_and_keeps_its_tab_marked_on_the_way() {
    let config = Config::default();
    let mut s = showing(area("System"), 0, &config);
    let win = window(SCREEN);
    let disks = amid(s.tab_rects(SCREEN)[2].1);
    assert_eq!(
        s.press(disks, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    let start = s.lay(SCREEN).start(2);
    assert!(start > s.lay(SCREEN).start(1), "past the GPU's heading");
    assert_eq!((s.scrolled().at, s.scrolled().to), (0.0, start));
    assert!(s.moving(), "it glides");
    let mut last = 0.0;
    let frames = glide_on(&mut s, SCREEN, |s| {
        let at = s.scrolled().at;
        assert!(at > last && at <= start, "{last} to {at}");
        assert_eq!(s.part().name, "Disks", "at {at}");
        last = at;
    });
    assert!(frames > 2, "it glides rather than leaps: {frames}");
    assert!(frames < 40, "it arrives as a notch does: {frames}");
    assert_eq!(s.scrolled().at, start);
}

#[test]
fn a_click_on_the_tab_marked_brings_its_heading_back_and_else_does_nothing() {
    let config = Config::default();
    let mut s = showing(area(APPS), 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    let tabs = s.tab_rects(FLOATING);
    let [launcher, tray] = [0, 1].map(|i| amid(tabs[i].1));
    let click = |s: &mut Settings, at| s.press(at, win, &config, SCREEN, &none());
    assert_eq!(click(&mut s, launcher), Response::Nothing);
    assert_eq!(click(&mut s, tray), Response::Redraw);
    glided(&mut s, FLOATING);
    let start = s.lay(FLOATING).start(1);
    assert_eq!(s.scrolled().at, start);
    assert_eq!(click(&mut s, tray), Response::Nothing);
    // A little on, the tray's part still at the top, its tab glides back.
    assert!(s.scroll(over, win, Wheel::Pixels(30.0), &none()));
    assert_eq!(s.part().name, "Tray");
    assert_eq!(click(&mut s, tray), Response::Redraw);
    assert_eq!(s.scrolled().to, start);
    glided(&mut s, FLOATING);
    assert_eq!(s.scrolled().at, start);
}

/// Where none of a part's rows applies, the part has no heading, and its
/// tab, which stays, goes to where the next part starts.
#[test]
fn a_tab_whose_part_has_no_row_that_applies_goes_to_where_the_next_part_starts() {
    let config = Config::default();
    let panels = showing(area("Panels & Motion"), 0, &config);
    let hovers = &panels.area().parts[1];
    let mut s = Settings {
        left_out: (hovers.groups.iter().flat_map(|g| g.rows))
            .map(|r| r.path)
            .collect(),
        area: panels.area,
        ..Settings::default()
    };
    let laid = s.lay(FLOATING);
    let parts: Vec<_> = laid.headings.iter().map(|&(part, _)| part).collect();
    assert_eq!(parts, [0, 2, 3]);
    let tabs = s.tab_rects(FLOATING);
    assert_eq!(tabs.len(), 4);
    let win = window(FLOATING);
    let at = amid(tabs[1].1);
    assert_eq!(s.press(at, win, &config, SCREEN, &none()), Response::Redraw);
    let next = laid.starts[1].1.min(laid.run.most());
    assert_eq!((s.part().name, s.scrolled().to), ("Hovers", next));
}

/// The tab marked as the page shows in a window `size` large, checked to
/// be that of the last part whose heading has come up to the strip, or
/// once the page is at its end, the last part's.
fn marked_at_the_top(s: &Settings, size: (f32, f32)) -> usize {
    let laid = s.lay(size);
    let [v0, _] = s.view(size);
    let part = s.part_index();
    let up = |p: usize| laid.headings[p].1[0].y <= v0.y + 1.0;
    let at = s.scrolled().at;
    if at >= laid.run.most() {
        assert_eq!(part, laid.headings.len() - 1, "at the end");
    } else {
        assert!(up(part), "{part}'s heading below the strip at {at}");
        let next = laid.headings.get(part + 1);
        assert!(next.is_none() || !up(part + 1), "{part} at {at}");
    }
    part
}

/// `part` after the tabs marked so far, unless it is the last of them.
fn note(seen: &mut Vec<usize>, part: usize) {
    if seen.last() != Some(&part) {
        seen.push(part);
    }
}

/// By a touchpad and the scrollbar down the page, and by the wheel back
/// up.
#[test]
fn the_tab_marked_follows_the_part_at_the_top_as_the_page_scrolls() {
    let config = Config::default();
    let mut s = showing(area("System"), 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    let mut seen = vec![0];
    while s.scroll(over, win, Wheel::Pixels(37.0), &none()) {
        note(&mut seen, marked_at_the_top(&s, FLOATING));
    }
    assert_eq!(seen, [0, 1, 2, 3, 4, 5], "by a touchpad");
    let mut seen = vec![5];
    while s.scrolled().at > 0.0 {
        s.scroll(over, win, Wheel::Steps(-1.0), &none());
        // A frame or two on between two notches, as a hand turns it.
        let mut now = Instant::now();
        for _ in 0..2 {
            now += std::time::Duration::from_micros(16_667);
            s.advance(now, FLOATING);
            note(&mut seen, marked_at_the_top(&s, FLOATING));
        }
    }
    glide_on(&mut s, FLOATING, |s| {
        note(&mut seen, marked_at_the_top(s, FLOATING));
    });
    assert_eq!(seen, [5, 4, 3, 2, 1, 0], "by the wheel");
    let mut seen = vec![0];
    let (a, b) = s.rows_thumb(FLOATING).unwrap();
    let [r0, r1] = s.rows_bar(FLOATING);
    let x = (r0.x + r1.x) / 2.0;
    assert_eq!(
        s.press((x, (a + b) / 2.0), win, &config, SCREEN, &none()),
        Response::Redraw
    );
    for y in (r0.y as usize..r1.y as usize + 20).step_by(3) {
        s.drag((x, y as f32), win);
        note(&mut seen, marked_at_the_top(&s, FLOATING));
    }
    s.release(&config);
    assert_eq!(seen, [0, 1, 2, 3, 4, 5], "by the scrollbar");
}

/// Though the last part's heading never comes up to the strip, where the
/// page's end shows more than the last part.
#[test]
fn scrolled_to_the_end_the_last_tab_is_marked() {
    let config = Config::default();
    let mut s = showing(area("System"), 0, &config);
    let win = window(SCREEN);
    let over = amid(s.view(SCREEN));
    let laid = s.lay(SCREEN);
    let most = laid.run.most();
    let last = laid.headings.len() - 1;
    assert!(laid.start(last) == most && laid.starts[last].1 > most);
    s.scroll(over, win, Wheel::Pixels(most - 1.0), &none());
    assert_ne!(s.part_index(), last);
    s.scroll(over, win, Wheel::Pixels(1.0), &none());
    assert_eq!(s.part().name, "OS Logo");
    let [v0, _] = s.view(SCREEN);
    assert!(s.lay(SCREEN).headings[last].1[0].y > v0.y);
}

/// On Network, in a window as high as Bluetooth's heading can't come up to
/// the strip in, Bluetooth keeps its tab marked at the page's end, where a
/// hand would mark Traffic, until a hand scrolls the page.
#[test]
fn a_part_near_the_end_stays_marked_after_its_tab_s_click_until_the_page_is_scrolled() {
    let config = Config::default();
    const TALL: (f32, f32) = (1920.0, 1600.0);
    let mut s = showing(area("Network"), 0, &config);
    let win = window(TALL);
    let over = amid(s.view(TALL));
    let tabs = s.tab_rects(TALL);
    let bluetooth = amid(tabs[1].1);
    assert_eq!(
        s.press(bluetooth, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    glided(&mut s, TALL);
    let laid = s.lay(TALL);
    assert!(laid.starts[1].1 > laid.run.most());
    assert_eq!(s.scrolled().at, laid.run.most());
    assert_eq!(s.part().name, "Bluetooth");
    // A notch on at the end moves nothing, and leaves it.
    assert!(!s.scroll(over, win, Wheel::Steps(1.0), &none()));
    assert_eq!(s.part().name, "Bluetooth");
    // A notch back, and the part at the top is marked.
    assert!(s.scroll(over, win, Wheel::Steps(-1.0), &none()));
    glided(&mut s, TALL);
    assert_eq!(s.part().name, "Connection");
    // And Traffic, at the same end, is marked by its own tab.
    let traffic = amid(tabs[2].1);
    assert_eq!(
        s.press(traffic, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    glided(&mut s, TALL);
    assert_eq!(s.part().name, "Traffic");
    assert_eq!(
        s.press(bluetooth, win, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert_eq!(s.part().name, "Bluetooth");
}

#[test]
fn each_area_keeps_its_own_scroll() {
    let config = Config::default();
    let apps = area(APPS);
    let mut s = showing(apps, 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    assert!(s.scroll(over, win, Wheel::Pixels(120.0), &none()));
    assert_eq!(s.scrolled(), still(120.0));
    let click = |s: &mut Settings, at| s.press(at, win, &config, SCREEN, &none());
    let clock = amid(s.area_rect(area("Clock"), FLOATING));
    click(&mut s, clock);
    assert_eq!(s.scrolled(), Scroll::default());
    let back = amid(s.area_rect(apps, FLOATING));
    click(&mut s, back);
    assert_eq!((s.part().name, s.scrolled()), ("Launcher", still(120.0)));
    // A tab's part, through another area with tabs.
    let tray = amid(s.tab_rects(FLOATING)[1].1);
    click(&mut s, tray);
    glided(&mut s, FLOATING);
    let (part, scrolled) = (s.part_index(), s.scrolled());
    assert_eq!(
        (s.part().name, scrolled.at),
        ("Tray", s.lay(FLOATING).start(1))
    );
    let system = amid(s.area_rect(area("System"), FLOATING));
    click(&mut s, system);
    assert_eq!((s.part_index(), s.scrolled()), (0, Scroll::default()));
    click(&mut s, back);
    assert_eq!((s.part_index(), s.scrolled()), (part, scrolled));
}

/// However far the page scrolls, the strip is where it was, and only its
/// tabs take a press there, never a row scrolled up under it.
#[test]
fn the_tabs_stay_where_they_are_however_far_the_page_scrolls() {
    let config = Config::default();
    let mut s = showing(area("System"), 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    assert_eq!(s.strip(FLOATING), 0.0, "the strip fits");
    let tabs = s.tab_rects(FLOATING);
    let (x0, x1) = s.column(FLOATING);
    let [v0, _] = s.view(FLOATING);
    let mut steps = 0;
    while s.scroll(over, win, Wheel::Pixels(41.0), &none()) {
        steps += 1;
        assert_eq!(s.tab_rects(FLOATING), tabs);
        for (i, r) in &tabs {
            assert_eq!(s.hit(amid(*r), FLOATING, &none()), Some(Hit::Tab(*i)));
        }
        for x in (x0 as usize..x1 as usize).step_by(5) {
            for y in [m().top() + 1.0, v0.y - 1.0] {
                let hit = s.hit((x as f32, y), FLOATING, &none());
                assert!(
                    matches!(hit, None | Some(Hit::Tab(_))),
                    "{hit:?} at {x}, {y} scrolled {}",
                    s.scrolled().at
                );
            }
        }
    }
    assert!(steps > 50, "{steps}");
}

#[test]
fn narrow_the_sidebar_folds_behind_its_button() {
    let config = Config::default();
    let mut s = Settings::default();
    let win = window(NARROW);
    assert!(s.folded(NARROW) && !s.folded(FLOATING));
    assert!(!s.sidebar(NARROW) && s.sidebar(FLOATING));
    // The part takes the room the sidebar left, in its middle.
    let room = FLOATING.0 - m().margin() - m().content();
    let side = (room - m().content_max()) / 2.0;
    assert_eq!(
        s.column(FLOATING),
        (m().content() + side, FLOATING.0 - m().margin() - side)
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

/// On every area, in every window: each group across the column, under
/// the one before it, in the order the area lists them, as the bar's are,
/// what every widget shares under its widgets and over the bar's own.
#[test]
fn the_groups_stack_in_one_column_at_any_width() {
    let config = Config::default();
    for size in [(3840.0, 2160.0), SCREEN, FLOATING, NARROW] {
        for (a, area) in AREAS.iter().enumerate() {
            let s = showing(a, 0, &config);
            let laid = s.lay(size).groups;
            let shown: Vec<_> = s.shown().into_iter().flat_map(|s| s.groups).collect();
            let titles: Vec<_> = shown.iter().map(|g| g.title.as_str()).collect();
            let laid_titles: Vec<_> = laid.iter().map(|(title, _)| title.as_str()).collect();
            assert_eq!(laid_titles, titles, "{} in {size:?}", area.name);
            let across = s.column(size);
            for (title, [g0, g1]) in &laid {
                assert_eq!((g0.x, g1.x), across, "{title} in {size:?}");
            }
            for pair in laid.windows(2) {
                let ((_, [_, above]), (title, [under, _])) = (&pair[0], &pair[1]);
                assert!(under.y >= above.y + m().gap(), "{title} in {size:?}");
            }
        }
    }
    let s = showing(area("Bar"), 0, &config);
    let top = |path| s.placed(SCREEN, path).unwrap().group[0].y;
    let order = [
        "widgets",
        "widgets.capsule.show",
        "widgets.meter_style",
        "bar.orientation",
        "bar.radius",
    ]
    .map(top);
    assert!(order.is_sorted(), "{order:?}");
}

/// In the room past the sidebar, or past the window's margin where the
/// sidebar is folded, as far from either side, and as wide as the room up
/// to [`Metrics::content_max`]: at the monitor's size and the shipped
/// font, the card beside it has its room without moving it.
#[test]
fn the_column_is_centred_in_the_room_past_the_sidebar() {
    let s = Settings::default();
    for size in [(3840.0, 2160.0), SCREEN, FLOATING, NARROW] {
        let start = if s.folded(size) {
            m().margin()
        } else {
            m().content()
        };
        let end = size.0 - m().margin();
        let (x0, x1) = s.column(size);
        assert!(
            (x0 - start - (end - x1)).abs() < 0.01,
            "{size:?}: {x0} {x1}"
        );
        assert_eq!(x1 - x0, (end - start).min(m().content_max()), "{size:?}");
    }
    assert!(s.folded(NARROW) && !s.folded(FLOATING));
    assert!(s.beside(SCREEN));
}

#[test]
fn the_page_stops_at_its_width_in_a_wide_window() {
    let wide = (3840.0, 2160.0);
    let config = Config::default();
    let mut seen = 0;
    for (a, area) in AREAS.iter().enumerate() {
        for part in 0..area.parts.len() {
            let s = showing(a, part, &config);
            let (x0, x1) = s.column(wide);
            assert_eq!(x1 - x0, m().content_max());
            for p in s.rows(wide) {
                assert!(p.group[1].x <= x1, "{}", p.row.path);
                seen += 1;
            }
        }
    }
    assert!(seen > 0);
}

/// A spacer's width, which its part leaves to the ruler over the bar's
/// parts, through its kind's flag there, where the editor shows.
#[test]
fn every_row_that_applies_scrolls_into_sight() {
    let config = Config::default();
    for window in [size(), FLOATING, NARROW] {
        let mut s = Settings::default();
        s.take(&config);
        let applying: Vec<_> = rows().filter(|r| !s.left_out.contains(r.path)).collect();
        assert!(applying.len() > 150);
        for row in applying {
            let ruled = crate::settings::arrange::ROWS
                .iter()
                .position(|&p| p == row.path);
            let Some(kind) = ruled else {
                show_with(&mut s, window, row.path, &config);
                continue;
            };
            let editor = show_with(&mut s, window, "widgets", &config);
            let [f0, f1] = s.editor(&editor).ruler.flags[kind];
            let [v0, v1] = s.view(window);
            assert!(f0.y >= v0.y && f1.y <= v1.y, "{window:?}: {}", row.path);
        }
    }
}

#[test]
fn the_wheel_scrolls_the_page_and_the_rows_out_of_sight_take_no_press() {
    let config = Config::default();
    let mut s = showing(area(APPS), 0, &config);
    let win = window(FLOATING);
    let over = amid(s.view(FLOATING));
    let most = s.lay(FLOATING).run.most();
    assert!(most > 2.0 * NOTCH, "the page is longer than the window");
    // A notch eases on, a touchpad follows the hand at once, and neither
    // goes past either end.
    assert!(s.scroll(over, win, Wheel::Steps(2.0), &none()));
    let eased = Scroll {
        at: 0.0,
        to: 2.0 * NOTCH,
        picked: false,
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
    let page = s.scrolled();
    assert!(s.scroll(over, win, Wheel::Steps(1000.0), &none()));
    assert_eq!(s.scrolled(), page, "the page stays");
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
    let page = s.scrolled();
    assert!(!s.scroll(over, window(FLOATING), Wheel::Steps(2.0), &none()));
    assert_eq!(s.scrolled(), page);
}

/// Each part marked as its tab's click leaves it. At the shipped font the
/// tabs fit every window; at twice its size, a narrow window's strip has
/// to slide for the later ones.
#[test]
fn the_tab_marked_is_whole_in_the_strip_whatever_the_window() {
    let mut slid = false;
    for font in [13.0, 26.0] {
        let mut config = Config::default();
        config.font.size = font;
        for window in [size(), FLOATING, NARROW, (420.0, 360.0)] {
            for (a, area) in AREAS.iter().enumerate() {
                for part in 0..area.parts.len() {
                    let mut s = showing(a, part, &config);
                    drawn_in(&mut s, window, &config, &none(), IconSet::Solar);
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
fn the_page_s_scrollbar_shows_while_it_scrolls_and_a_drag_on_it_scrolls_the_page() {
    let config = Config::default();
    let clock = showing(area("Clock"), 0, &config);
    assert_eq!(clock.rows_thumb(size()), None, "the clock's page fits");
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

/// The mark before a setting the window changed, which drops the change,
/// in a window without the room for the card beside the column.
#[test]
fn the_revert_mark_is_the_set_s_undo() {
    let mut s = Settings::default();
    let config = Config::default();
    show_on(&mut s, FLOATING, "widgets.capsule.show");
    let mut undo = |changes: &Changes| {
        let (_, icons) = drawn_in(&mut s, FLOATING, &config, changes, IconSet::GameIcons);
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
