//! The font's button and the list of families it opens.

use super::*;
use crate::settings::fontlist::List;

/// The settings with the list of fonts open, from General's font row.
fn opened(s: &mut Settings, config: &Config) {
    let button = middle(picker_rect(&show(s, "font.family")));
    assert_eq!(press(s, button, config), Response::Redraw);
    assert!(s.font_list.is_some());
}

#[test]
fn the_font_s_button_opens_the_list_and_a_family_in_it_sets_it() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    // At the family set, sans-serif, the first.
    assert_eq!(s.font_list, Some(0.0));
    let list = s.list(size());
    let serif = middle(rect(
        list.rect[0].x,
        list.rect[0].y + list.item,
        list.rect[1].x,
        list.rect[0].y + 2.0 * list.item,
    ));
    assert_eq!(
        press(&mut s, serif, &config),
        Response::Change(vec![("font.family", Value::Text("serif".into()))])
    );
    assert_eq!(s.font_list, None);
    // A press beside it closes it again.
    opened(&mut s, &config);
    let [p0, _] = card();
    let beside = (p0.x + 30.0, p0.y + 300.0);
    assert_eq!(press(&mut s, beside, &config), Response::Redraw);
    assert_eq!(s.font_list, None);
}

#[test]
fn the_wheel_scrolls_the_list_while_it_is_open_and_not_the_part() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let part = s.scrolled();
    let list = s.list(size());
    let at = middle(list.rect);
    s.scroll(at, card(), Wheel::Steps(1.0), &none());
    assert_eq!(s.font_list, Some((3.0 * list.item).min(list.most())));
    assert_eq!(s.scrolled(), part);
}

#[test]
fn a_long_list_scrolls_by_three_families_a_notch_and_by_its_scrollbar() {
    let list = List {
        rect: rect(0.0, 100.0, 300.0, 300.0),
        item: 20.0,
        count: 50,
    };
    assert_eq!(list.most(), 50.0 * 20.0 - 200.0);
    assert_eq!(list.scrolled(0.0, Wheel::Steps(2.0)), 120.0);
    assert_eq!(list.scrolled(10.0, Wheel::Steps(-1.0)), 0.0);
    assert_eq!(list.scrolled(0.0, Wheel::Pixels(5000.0)), list.most());
    assert_eq!(list.item_at((150.0, 105.0), 0.0), Some(0));
    assert_eq!(list.item_at((150.0, 105.0), 120.0), Some(6));
    assert_eq!(list.item_at((150.0, 95.0), 0.0), None, "above it");
    // The thumb dragged to the track's bottom is the list's end.
    assert_eq!(list.dragged(0.0, 1000.0), list.most());
    // A short list doesn't scroll.
    let short = List { count: 3, ..list };
    assert_eq!(short.most(), 0.0);
    assert_eq!(short.item_at((150.0, 175.0), 0.0), None, "past its end");
}

#[test]
fn a_picker_hangs_from_the_button_that_opened_it() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let mut s = Settings::default();
    for (path, opens) in [("font.family", true), ("controls", false)] {
        let p = show_on(&mut s, SCREEN, path);
        let [b0, b1] = picker_rect(&p);
        let button = ((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
        assert_eq!(
            s.press(button, full, &config, SCREEN, &none()),
            Response::Redraw
        );
        assert_eq!(s.font_list.is_some(), opens, "{path}");
        let [s0, s1] = s.sheet(SCREEN);
        // The fonts' list ends where its button does; the looks' picker
        // spans both columns.
        let (x0, x1) = s.column(SCREEN);
        let ends = if opens { b1.x } else { x1 };
        assert_eq!(s1.x, ends, "{path}: aligned to its button");
        assert!(opens || s0.x == x0, "{path}: across both columns");
        let below = s0.y == b1.y + SHEET_GAP;
        let above = s1.y == b0.y - SHEET_GAP;
        assert!(below || above, "{path}: {s0:?} {s1:?} from {b0:?} {b1:?}");
        assert!(s1.x - s0.x >= 300.0 && s1.y - s0.y >= 200.0, "{path}");
        s.font_list = None;
        s.picking = None;
    }
}

/// The list opened from the row of `path`, a family's.
fn opened_at(s: &mut Settings, path: &str, config: &Config) -> List {
    let button = middle(picker_rect(&show(s, path)));
    assert_eq!(press(s, button, config), Response::Redraw);
    assert_eq!(s.font_row(), path);
    s.list(size())
}

/// The middle of line `i` of `list`, scrolled to its start.
fn line(list: &List, i: usize) -> (f32, f32) {
    let [a, b] = list.rect;
    let top = a.y + i as f32 * list.item;
    middle(rect(a.x, top, b.x, top + list.item))
}

#[test]
fn a_widget_s_own_font_opens_the_list_at_its_family_and_a_pick_sets_that_one() {
    let mut s = Settings::default();
    let mut config = Config::default();
    config.net.look.font.family = "serif".into();
    let list = opened_at(&mut s, "net.look.font.family", &config);
    // Scrolled for serif, the third, which shows where the list starts.
    assert_eq!(s.font_list, Some(0.0));
    let family = crate::fonts::families()[0].clone();
    assert_eq!(
        press(&mut s, line(&list, 1), &config),
        Response::Change(vec![("net.look.font.family", Value::Text(family))])
    );
}

/// Before every family, for a widget's list alone, as a blank family, which
/// the shell's own font has no use for.
#[test]
fn the_shell_s_is_the_list_s_first_entry() {
    let mut s = Settings::default();
    let config = Config::default();
    let shell = opened_at(&mut s, "font.family", &config);
    assert_eq!(shell.count, crate::fonts::families().len());
    let first = crate::fonts::families()[0].clone();
    let set = Response::Change(vec![("font.family", Value::Text(first))]);
    assert_eq!(press(&mut s, line(&shell, 0), &config), set);
    let own = opened_at(&mut s, "clock.look.font.family", &config);
    assert_eq!(own.count, shell.count + 1);
    let blank = Response::Change(vec![("clock.look.font.family", Value::Text(String::new()))]);
    assert_eq!(press(&mut s, line(&own, 0), &config), blank);
}
