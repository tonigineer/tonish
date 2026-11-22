//! A page's sections: folded until unfolded, brought to the top by their
//! tabs, and scrolled by the wheel and by the page's scrollbar.

use super::*;
use crate::icons::symbols::Symbol;

/// The heading of section `tab` as the panel lays it out now.
fn heading(s: &Settings, tab: usize) -> [Point; 2] {
    let (x0, x1) = s.column(size());
    heading_rect(m(), x0, x1, s.lay(size()).headings[tab].1)
}

fn shows(s: &Settings, path: &str) -> bool {
    s.rows(size()).iter().any(|p| p.row.path == path)
}

#[test]
fn the_sections_start_folded_and_a_press_on_a_heading_unfolds_and_folds_it() {
    let mut s = Settings::default();
    let config = Config::default();
    let laid = s.lay(size());
    assert!(laid.rows.is_empty(), "every section folded, only headings");
    assert_eq!(laid.headings.len(), PAGES[0].tabs.len());
    let panels = middle(heading(&s, 1));
    assert_eq!(press(&mut s, panels, &config), Response::Redraw);
    assert!(shows(&s, "panel.radius") && !shows(&s, "scale"));
    press(&mut s, panels, &config);
    assert!(!shows(&s, "panel.radius"));
}

#[test]
fn folding_a_section_above_the_one_read_keeps_that_one_where_it_is() {
    let mut s = Settings::default();
    for tab in 0..4 {
        s.open.insert((0, tab));
    }
    scroll_to(&mut s, size(), 2);
    let [v0, _] = s.view(size());
    assert_eq!(s.lay(size()).headings[2].1, v0.y);
    // General, above it and out of sight, folds, and Frame stays put.
    s.fold(0, size());
    assert_eq!(s.lay(size()).headings[2].1, v0.y);
    assert_eq!(s.tab(size()), 2);
    // Read halfway in, it keeps that too.
    s.scroll[0] = still(s.scroll[0].at + 40.0);
    s.fold(1, size());
    assert_eq!(s.lay(size()).headings[2].1, v0.y - 40.0);
    // Folded as it is read, its heading stays at the top.
    s.fold(2, size());
    assert_eq!(s.lay(size()).headings[2].1, v0.y);
}

#[test]
fn a_press_on_a_tab_unfolds_its_section_and_brings_it_to_the_top_past_the_page_s_end() {
    let mut s = Settings::default();
    let config = Config::default();
    let (_, controls) = s.tab_rects(size())[4];
    assert_eq!(press(&mut s, middle(controls), &config), Response::Redraw);
    assert!(s.open.contains(&(0, 4)) && s.moving());
    let to = s.scroll[0].to;
    s.scroll[0].jump(to);
    let laid = s.lay(size());
    let [v0, _] = s.view(size());
    assert_eq!(laid.headings[4].1, v0.y, "at the top");
    assert_eq!(s.tab(size()), 4);
    // The page, all folded but Controls, ends too soon for that, and room
    // is added below it.
    assert!(s.scroll[0].slack > 0.0);
    assert_eq!(
        press(&mut s, middle(controls), &config),
        Response::Nothing,
        "there already"
    );
    // Scrolled up, the room goes.
    let at = middle(heading(&s, 4));
    s.scroll(at, card(), Wheel::Pixels(-1000.0), &none());
    assert_eq!(s.scroll[0], Scroll::default());
}

#[test]
fn the_page_s_scrollbar_shows_while_it_scrolls_and_a_drag_on_it_scrolls_the_page() {
    let mut s = Settings::default();
    let config = Config::default();
    assert_eq!(s.rows_thumb(size()), None, "the folded page fits");
    for tab in 0..PAGES[0].tabs.len() {
        s.open.insert((0, tab));
    }
    let (a, b) = s.rows_thumb(size()).unwrap();
    let [r0, r1] = s.rows_bar(size());
    let thumb = middle(rect(r0.x, a, r1.x, b));
    assert_eq!(press(&mut s, thumb, &config), Response::Redraw);
    assert!(s.holding());
    let bottom = middle(rect(r0.x, r1.y + 50.0, r1.x, r1.y + 50.0));
    assert!(s.drag(bottom, card()));
    let run = s.lay(size()).run;
    assert_eq!(s.scroll[0].at, run.most());
    assert_eq!(s.release(&config), Response::Redraw);
    assert!(!s.holding());
}

#[test]
fn the_rows_show_only_in_their_room_and_fade_where_more_lie_beyond() {
    let config = Config::default();
    let mut s = Settings::default();
    for tab in 0..3 {
        s.open.insert((0, tab));
    }
    s.scroll[0] = still(100.0);
    let mut scene = Scene::new();
    with_pen(|pen| {
        s.draw(
            &mut scene,
            card(),
            1.0,
            &config,
            SCREEN,
            &none(),
            pen,
            Instant::now(),
        )
    });
    let [p0, _] = card();
    let [v0, v1] = s.view(size());
    let rows = (scene.shapes.iter())
        .filter_map(|shape| shape.window())
        .find(|w| w.rect[0].y == p0.y + v0.y)
        .expect("the rows are clipped to their room");
    assert_eq!(rows.rect[1].y, p0.y + v1.y);
    // Rows lie above and below, and the fades say so.
    assert!(rows.fade[1] > 0.0 && rows.fade[3] > 0.0, "{:?}", rows.fade);
}

#[test]
fn a_folded_section_s_chevron_points_right_and_an_open_one_s_down() {
    let mut s = Settings::default();
    // Frame, short enough to leave every section's line under it in sight.
    s.open.insert((0, 2));
    let (_, icons) = drawn_on(&mut s, &Config::default(), &none(), IconSet::Solar);
    let chevrons: Vec<_> = (icons.iter())
        .filter(|d| d.side == super::super::draw::CHEVRON)
        .collect();
    assert!(chevrons.iter().all(|d| d.set == IconSet::Solar));
    let symbols: Vec<_> = chevrons.iter().map(|d| d.symbol).collect();
    let mut folded = vec![Symbol::ChevronRight; PAGES[0].tabs.len()];
    folded[2] = Symbol::ChevronDown;
    assert_eq!(symbols, folded);
}

/// The mark before a setting the panel changed, which drops the change.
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
