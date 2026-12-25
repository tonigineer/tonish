//! The widgets' index, which the Widgets heading in the sidebar opens in
//! the page's room: a tile for each widget, those on the bar first, and a
//! press on one opens its part.

use super::super::areas::Section;
use super::search::search;
use super::*;
use crate::widgets::{KINDS, is_spacer};

/// The middle of the Widgets heading in the sidebar of a window `size`
/// large.
fn heading(s: &Settings, size: (f32, f32)) -> (f32, f32) {
    amid(s.section_rect(Section::Widgets, size).unwrap())
}

/// The settings with the index open, by a press on its heading, in a
/// window as it opens.
fn indexed(config: &Config) -> Settings {
    let mut s = showing(area("Motion"), 1, config);
    let at = heading(&s, FLOATING);
    assert_eq!(s.hit(at, FLOATING, &none()), Some(Hit::Index));
    assert_eq!(
        s.press(at, window(FLOATING), config, SCREEN, &none()),
        Response::Redraw
    );
    s
}

/// The middle of widget `name`'s tile.
fn tile(s: &Settings, name: &str) -> (f32, f32) {
    let tiles = s.index_tiles(FLOATING);
    let tile = tiles.iter().find(|t| t.name == name);
    amid(tile.unwrap_or_else(|| panic!("no tile for {name}")).rect)
}

/// In place of the area's parts, under the section's name and without
/// tabs: every widget but the spacers once, each on a tile of its own in
/// the column, with its name where the window writes it.
#[test]
fn the_widgets_heading_opens_an_index_of_every_widget() {
    let config = Config::default();
    let mut s = indexed(&config);
    assert!(s.indexing());
    assert!(s.tabs().is_empty() && s.tab_rects(FLOATING).is_empty());
    // Open, the heading does no more.
    let at = heading(&s, FLOATING);
    assert_eq!(
        s.press(at, window(FLOATING), &config, SCREEN, &none()),
        Response::Nothing
    );
    let tiles = s.index_tiles(FLOATING);
    let mut names: Vec<_> = tiles.iter().map(|t| t.name).collect();
    let mut every: Vec<_> = (KINDS.iter().map(|k| k.name))
        .filter(|n| !is_spacer(n))
        .collect();
    names.sort_unstable();
    every.sort_unstable();
    assert_eq!(names, every);
    let (x0, x1) = s.column(FLOATING);
    let [v0, _] = s.view(FLOATING);
    for (i, t) in tiles.iter().enumerate() {
        let [a, b] = t.rect;
        assert!(a.x >= x0 && b.x <= x1 + 0.01 && a.y >= v0.y, "{}", t.name);
        assert_eq!(b.y - a.y, m().index_tile(), "{}", t.name);
        assert!(b.x - a.x >= m().index_across(), "{}", t.name);
        for other in &tiles[i + 1..] {
            let [c, d] = other.rect;
            let apart = b.x <= c.x || d.x <= a.x || b.y <= c.y || d.y <= a.y;
            assert!(apart, "{} over {}", t.name, other.name);
        }
        assert_eq!(
            s.hit(amid(t.rect), FLOATING, &none()),
            Some(Hit::Tile(t.name))
        );
    }
    assert_eq!(tiles[0].rect[0], Point::new(x0, v0.y));
    let (scene, _) = drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
    if let Some(at) = written(&scene, Section::Widgets.name(), m().label() + 4.0) {
        assert!(!at.is_empty(), "the title names the section");
    }
    let tiles = s.index_tiles(FLOATING);
    let [_, v1] = s.view(FLOATING);
    for t in tiles.iter().filter(|t| t.rect[1].y <= v1.y) {
        let title = crate::widgets::title(t.name);
        let Some(at) = written(&scene, title, m().label()) else {
            continue;
        };
        assert!(at.iter().any(|&w| inside(w, t.rect)), "{title}: {at:?}");
    }
}

/// The clock, the sound and the logo, as the bar's parts hold them from
/// its start to its end, each known by its part; then the others as the
/// widgets are listed everywhere. A spacer on the bar has no tile.
#[test]
fn the_index_lists_the_bar_s_widgets_first_in_the_bar_s_order() {
    let mut config = Config::default();
    config.widgets.left = vec!["clock".into(), "spacer".into()];
    config.widgets.center = vec!["sound".into()];
    config.widgets.right = vec!["os".into()];
    let s = indexed(&config);
    let names = s.indexed();
    assert_eq!(names[..3], ["clock", "sound", "os"]);
    let others: Vec<_> = (KINDS.iter().map(|k| k.name))
        .filter(|n| !is_spacer(n) && !names[..3].contains(n))
        .collect();
    assert_eq!(names[3..], others);
    let parts = ["clock", "sound", "os", others[0]].map(|n| s.bar_part(n));
    assert_eq!(parts, [Some(0), Some(1), Some(2), None]);
    let tiles: Vec<_> = (s.index_tiles(FLOATING).iter().map(|t| t.name)).collect();
    assert_eq!(tiles, names);
}

/// As a click on its name among the bar's widgets does: its area, its
/// part's tab marked, and the page from its part's heading.
#[test]
fn a_press_on_a_tile_opens_the_widget_s_part() {
    let config = Config::default();
    for name in ["tray", "brightness", "notifications"] {
        let mut s = indexed(&config);
        let at = tile(&s, name);
        assert_eq!(
            s.press(at, window(FLOATING), &config, SCREEN, &none()),
            Response::Redraw
        );
        assert!(!s.indexing(), "{name}");
        let (area, part) = part_of(name).unwrap();
        assert_eq!((s.area, s.part_index()), (area, part), "{name}");
        assert_eq!(s.tabs().len(), AREAS[area].parts.len(), "{name}");
        let laid = s.lay(FLOATING);
        assert_eq!(s.scrolled().at, laid.start(part), "{name}");
        let (_, [heading, _]) = (laid.headings.iter().find(|(p, _)| *p == part)).unwrap();
        assert_eq!(heading.y, s.view(FLOATING)[0].y, "{name}");
    }
}

/// It shows no row, runs no animation of the area under it, and what the
/// search finds is the same with it open, and shows in its place.
#[test]
fn the_index_holds_no_setting_and_the_search_does_not_find_it() {
    let config = Config::default();
    let mut s = indexed(&config);
    assert!(s.shown().is_empty() && s.rows(FLOATING).is_empty());
    assert!(s.lay(FLOATING).headings.is_empty());
    drawn_in(&mut s, FLOATING, &config, &none(), IconSet::Tonish);
    assert!(!s.animating() && !s.live());
    let at = tile(&s, "clock");
    let found = |s: &Settings| -> Vec<&'static str> {
        s.rows(FLOATING).iter().map(|p| p.row.path).collect()
    };
    let mut plain = showing(area("Motion"), 1, &config);
    for words in ["widgets", "index", "clock"] {
        search(&mut s, words);
        search(&mut plain, words);
        assert!(s.searching() && !s.indexing(), "{words}");
        assert_eq!(found(&s), found(&plain), "{words}");
        assert!(
            !matches!(s.hit(at, FLOATING, &none()), Some(Hit::Tile(_))),
            "{words}: a tile under what was found"
        );
        s.clear_search();
        plain.clear_search();
        assert!(s.indexing(), "the index again");
    }
    assert!(found(&plain).len() > 3 && found(&s).is_empty());
}

#[test]
fn escape_or_a_press_on_an_area_leaves_the_index() {
    let config = Config::default();
    let mut s = indexed(&config);
    let (area, part) = (s.area, s.part_index());
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.indexing());
    assert_eq!((s.area, s.part_index()), (area, part), "where it was");
    assert_eq!(s.tabs().len(), AREAS[area].parts.len());
    assert!(!s.rows(FLOATING).is_empty());
    // An area picked, the one that showed under it too.
    for to in [area, ABOUT] {
        let mut s = indexed(&config);
        let at = amid(s.area_rect(to, FLOATING));
        assert_eq!(
            s.press(at, window(FLOATING), &config, SCREEN, &none()),
            Response::Redraw
        );
        assert!(!s.indexing());
        assert_eq!(s.area, to);
    }
    // And About, as `:about` on the command line shows it.
    let mut s = indexed(&config);
    s.show_about();
    assert!(!s.indexing() && s.live());
}
