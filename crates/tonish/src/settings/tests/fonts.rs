//! The font's button and the list of families it opens.

use std::time::Duration;

use super::*;
use crate::settings::fontlist::{List, REST};

/// The settings with the list of fonts open, from General's font row.
fn opened(s: &mut Settings, config: &Config) {
    let button = middle(picker_rect(&show(s, "font.family")));
    assert_eq!(press(s, button, config), Response::Redraw);
    assert!(s.font_list.is_some());
}

/// What sets the family of the row at `path` to `family`.
fn sets(path: &'static str, family: &str) -> Response {
    Response::Change(vec![(path, Value::Text(family.into()))])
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
fn the_wheel_scrolls_the_list_while_it_is_open_and_not_the_page() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let page = s.scrolled();
    let list = s.list(size());
    let at = middle(list.rect);
    s.scroll(at, card(), Wheel::Steps(1.0), &none());
    assert_eq!(s.font_list, Some(list.item.min(list.most())));
    assert_eq!(s.scrolled(), page);
}

#[test]
fn a_long_list_scrolls_by_one_family_a_notch_and_by_its_scrollbar() {
    let list = List {
        rect: rect(0.0, 100.0, 300.0, 300.0),
        item: 20.0,
        count: 50,
    };
    assert_eq!(list.most(), 50.0 * 20.0 - 200.0);
    assert_eq!(list.scrolled(0.0, Wheel::Steps(2.0)), 40.0);
    assert_eq!(list.scrolled(10.0, Wheel::Steps(-1.0)), 0.0);
    // A touchpad's pixels as they are.
    assert_eq!(list.scrolled(0.0, Wheel::Pixels(7.0)), 7.0);
    assert_eq!(list.scrolled(0.0, Wheel::Pixels(5000.0)), list.most());
    assert_eq!(list.item_at((150.0, 105.0), 0.0), Some(0));
    assert_eq!(list.item_at((150.0, 105.0), 40.0), Some(2));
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
        // spans the column.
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

/// Before every family, for a widget's look's list alone, as a blank
/// family, which the shell's own font has no use for, nor the terminal's,
/// which takes no blank one.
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
    let path = "updates.terminal.font.family";
    let terminal = opened_at(&mut s, path, &config);
    assert_eq!(terminal.count, shell.count);
    let first = crate::fonts::families()[0].clone();
    let set = Response::Change(vec![(path, Value::Text(first))]);
    assert_eq!(press(&mut s, line(&terminal, 0), &config), set);
}

/// Short of its chevron, cut with an ellipsis where the button can't hold
/// it, as it can't hold a family such as "JetBrainsMono Nerd Font Propo".
#[test]
fn the_font_s_button_cuts_the_family_s_name_short_of_its_chevron() {
    let mut config = Config::default();
    config.font.family = "A Family Whose Name No Button Of The Window Holds".into();
    let mut s = Settings::default();
    let p = show_with(&mut s, size(), "font.family", &config);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let [b0, b1] = picker_rect(&p);
    let words: Vec<[Point; 2]> = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .map(|s| s.bounds())
        .filter(|[c, d]| (b0.x..b1.x).contains(&c.x) && c.y >= b0.y && d.y <= b1.y)
        .collect();
    assert_eq!(words.len(), 1, "{words:?}");
    let end = words[0][1].x;
    assert!(end <= b1.x - 24.0, "{end} past {}", b1.x - 24.0);
}

/// A family a row sets that the list of fonts leaves out, such as an icon
/// font, so that the button never names a family its list lacks.
#[test]
fn a_family_set_that_is_not_for_text_heads_its_list_while_it_is_set() {
    let Some(other) = crate::fonts::others().first().cloned() else {
        return;
    };
    let families = crate::fonts::families();
    let mut config = Config::default();
    config.font.family = other.clone();
    let mut s = Settings::default();
    let list = opened_at(&mut s, "font.family", &config);
    assert_eq!(list.count, families.len() + 1);
    assert_eq!(s.font_open.line, Some(0), "on the family set");
    assert_eq!(
        press(&mut s, line(&list, 0), &config),
        sets("font.family", &other)
    );
    opened_at(&mut s, "font.family", &config);
    assert_eq!(
        press(&mut s, line(&list, 1), &config),
        sets("font.family", &families[0])
    );
    // A widget's look's, after the shell's.
    let path = "clock.look.font.family";
    config.clock.look.font.family = other.clone();
    let own = opened_at(&mut s, path, &config);
    assert_eq!(own.count, families.len() + 2);
    assert_eq!(s.font_open.line, Some(1));
    assert_eq!(press(&mut s, line(&own, 1), &config), sets(path, &other));
    // Once a family for text is set, its list no longer holds it.
    config.font.family = families[3].clone();
    let list = opened_at(&mut s, "font.family", &config);
    assert_eq!(list.count, families.len());
    assert_eq!(s.font_open.line, Some(3));
}

/// Whether line `i` of the open list shows whole, clear of the fade at an
/// edge the list scrolls on past, as `draw_fonts` fades it.
fn in_sight(s: &Settings, i: usize) -> bool {
    let list = s.list(size());
    let top = s.font_list.expect("the list is open");
    let [l0, l1] = list.rect;
    let [r0, r1] = list.item_rect(i, top);
    let (above, below) = (top.min(ROWS_FADE), (list.most() - top).min(ROWS_FADE));
    r0.y >= l0.y + above - 0.01 && r1.y <= l1.y - below + 0.01
}

#[test]
fn a_page_is_the_whole_lines_in_sight_and_a_line_is_shown_clear_of_the_fade() {
    let list = List {
        rect: rect(0.0, 100.0, 300.0, 300.0),
        item: 20.0,
        count: 50,
    };
    assert_eq!(list.page(), 10);
    assert_eq!(List { item: 24.0, ..list }.page(), 8);
    assert_eq!(
        List {
            item: 500.0,
            ..list
        }
        .page(),
        1,
        "at least one"
    );
    // In sight already: the list stays.
    assert_eq!(list.shown(0.0, 5), 0.0);
    // Below: its bottom, 18 high, 16 above the list's bottom.
    assert_eq!(list.shown(0.0, 9), 180.0 + 18.0 + 16.0 - 200.0);
    // Above: its top 16 below the list's top.
    assert_eq!(list.shown(100.0, 3), 60.0 - 16.0);
    // The first and the last come to the edges, which no fade covers.
    assert_eq!(list.shown(100.0, 0), 0.0);
    assert_eq!(list.shown(0.0, 49), list.most());
}

/// Each key a rest after the one before, so that each sets its family at
/// once.
#[test]
fn the_keys_move_the_highlight_a_family_a_page_or_to_an_end_and_keep_it_in_sight() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let families = crate::fonts::families();
    let list = s.list(size());
    let (last, page) = (list.count - 1, list.page());
    if last < 2 * page {
        eprintln!("skipped: fontconfig has too few families for two pages");
        return;
    }
    let mut at = Instant::now();
    let mut keyed = |s: &mut Settings, key: Key| {
        at += REST;
        s.key_fonts(key, at)
    };
    for (key, to) in [
        (Key::Down, 1),
        (Key::Up, 0),
        (Key::PageDown, page),
        (Key::PageDown, 2 * page),
        (Key::PageUp, page),
        (Key::End, last),
        (Key::Home, 0),
    ] {
        let set = sets("font.family", &families[to]);
        assert_eq!(keyed(&mut s, key), Some(set), "{key:?}");
        assert_eq!(s.font_open.line, Some(to), "{key:?}");
        assert!(in_sight(&s, to), "{key:?} to {to}: {:?}", s.font_list);
        // The ends scrolled to as far as the list goes.
        match key {
            Key::End => assert_eq!(s.font_list, Some(list.most())),
            Key::Home => assert_eq!(s.font_list, Some(0.0)),
            _ => {}
        }
    }
    // Every family in turn, down and back up, set and in sight.
    for i in (1..=last).chain((0..last).rev()) {
        let key = if s.font_open.line < Some(i) {
            Key::Down
        } else {
            Key::Up
        };
        let set = sets("font.family", &families[i]);
        assert_eq!(keyed(&mut s, key), Some(set), "{key:?} to {i}");
        assert!(in_sight(&s, i), "{key:?} to {i}: {:?}", s.font_list);
    }
    assert!(s.font_list.is_some(), "still open");
}

/// As the launcher's list, which doesn't go round either.
#[test]
fn the_highlight_stops_at_either_end() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let families = crate::fonts::families();
    let last = s.list(size()).count - 1;
    let at = Instant::now();
    assert_eq!(s.font_open.line, Some(0));
    for key in [Key::Up, Key::PageUp, Key::Home] {
        assert_eq!(s.key_fonts(key, at), Some(Response::Nothing), "{key:?}");
        assert_eq!(s.font_open.line, Some(0), "{key:?}");
    }
    let set = sets("font.family", &families[last]);
    assert_eq!(s.key_fonts(Key::End, at), Some(set));
    for key in [Key::Down, Key::PageDown, Key::End] {
        assert_eq!(s.key_fonts(key, at), Some(Response::Nothing), "{key:?}");
        assert_eq!(s.font_open.line, Some(last), "{key:?}");
    }
    assert!(s.font_list.is_some(), "still open");
    assert_eq!(s.font_due(), None, "nothing put off");
}

#[test]
fn the_highlight_starts_on_the_family_set() {
    let families = crate::fonts::families();
    let mut config = Config::default();
    config.font.family = families[4].clone();
    let mut s = Settings::default();
    opened(&mut s, &config);
    assert_eq!(s.font_open.line, Some(4));
    s.font_list = None;
    // A widget's blank family is the shell's, its list's first line.
    let path = "clock.look.font.family";
    opened_at(&mut s, path, &config);
    assert_eq!(s.font_open.line, Some(0));
    s.font_list = None;
    // A family the list has no line for lights none, and the first key
    // lands on the first line, End on the last, and sets its family.
    config.font.family = "No Such Family Anywhere".into();
    let mut at = Instant::now();
    for (key, to) in [
        (Key::Down, 0),
        (Key::PageDown, 0),
        (Key::End, families.len() - 1),
    ] {
        opened(&mut s, &config);
        assert_eq!(s.font_open.line, None);
        at += REST;
        let set = sets("font.family", &families[to]);
        assert_eq!(s.key_fonts(key, at), Some(set), "{key:?}");
        assert_eq!(s.font_open.line, Some(to), "{key:?}");
        s.font_list = None;
    }
}

/// Through [`Settings::key`], as the window hands a key on.
#[test]
fn a_key_sets_the_family_it_moves_to_and_leaves_the_list_open() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    assert_eq!(s.key(Key::Down), Some(sets("font.family", "serif")));
    assert!(s.font_list.is_some(), "still open");
    assert_eq!(s.font_open.set, Some(1));
    assert_eq!(s.font_due(), None, "nothing put off");
    // A widget's look's, for its own row, from the shell's family, blank,
    // to the first family.
    s.font_list = None;
    let path = "clock.look.font.family";
    opened_at(&mut s, path, &config);
    let at = Instant::now() + REST;
    let first = &crate::fonts::families()[0];
    assert_eq!(s.key_fonts(Key::Down, at), Some(sets(path, first)));
    assert!(s.font_list.is_some(), "still open");
}

/// As a held key's repeats come, each after a twentieth of a second.
#[test]
fn keys_quicker_than_the_rest_set_the_family_they_stop_on_once_they_rest() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let families = crate::fonts::families();
    let t = Instant::now();
    let ms = |n: u64| t + Duration::from_millis(n);
    let set = |i: usize| Some(sets("font.family", &families[i]));
    assert_eq!(s.key_fonts(Key::Down, t), set(1));
    assert_eq!(s.key_fonts(Key::Down, ms(50)), Some(Response::Redraw));
    assert_eq!(s.key_fonts(Key::Down, ms(100)), Some(Response::Redraw));
    assert_eq!(s.font_open.line, Some(3));
    let rested = ms(100) + REST;
    assert_eq!(s.font_due(), Some(rested));
    assert_eq!(s.font_rested(rested - Duration::from_millis(1)), None);
    assert_eq!(s.font_rested(rested), set(3));
    assert_eq!(s.font_due(), None);
    assert_eq!(s.font_rested(rested + REST), None, "set once");
    assert!(s.font_list.is_some(), "still open");
    // A key a rest after the last sets its family at once.
    assert_eq!(s.key_fonts(Key::Down, rested), set(4));
    assert_eq!(s.font_due(), None);
}

/// Enter sets a family the keys put off at once, rather than once they
/// rest.
#[test]
fn enter_closes_the_list_and_sets_the_highlighted_family_where_it_is_not_set() {
    let mut s = Settings::default();
    let config = Config::default();
    let families = crate::fonts::families();
    let mut at = Instant::now();
    for enter in [Key::Enter, Key::ShiftEnter] {
        opened(&mut s, &config);
        at += REST;
        assert_eq!(
            s.key_fonts(Key::Down, at),
            Some(sets("font.family", "serif"))
        );
        assert!(s.font_list.is_some());
        assert_eq!(s.key(enter), Some(Response::Redraw), "{enter:?}");
        assert_eq!(s.font_list, None, "{enter:?} closes it");
    }
    // With the pointer's highlight on another line, as a click on it.
    opened(&mut s, &config);
    let list = s.list(size());
    s.hover(Some(line(&list, 2)), card(), &none());
    let set = sets("font.family", &families[2]);
    assert_eq!(s.key(Key::Enter), Some(set.clone()));
    assert_eq!(s.font_list, None);
    // With a family put off.
    opened(&mut s, &config);
    at += REST;
    assert_eq!(
        s.key_fonts(Key::Down, at),
        Some(sets("font.family", "serif"))
    );
    assert_eq!(s.key_fonts(Key::Down, at), Some(Response::Redraw));
    assert_eq!(s.key(Key::Enter), Some(set));
    assert_eq!(s.font_list, None);
    assert_eq!(s.font_due(), None);
    // With no line lit, it sets nothing, and the list stays.
    let mut config = Config::default();
    config.font.family = "No Such Family Anywhere".into();
    opened(&mut s, &config);
    assert_eq!(s.key(Key::Enter), Some(Response::Nothing));
    assert!(s.font_list.is_some());
}

/// And sets a family they put off at once, rather than once they rest.
#[test]
fn escape_closes_the_list_and_keeps_what_the_keys_set() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let at = Instant::now();
    let serif = Some(sets("font.family", "serif"));
    assert_eq!(s.key_fonts(Key::Down, at), serif);
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert_eq!(s.font_list, None);
    opened(&mut s, &config);
    let at = at + REST;
    assert_eq!(s.key_fonts(Key::Down, at), serif);
    assert_eq!(s.key_fonts(Key::Down, at), Some(Response::Redraw));
    let monospace = sets("font.family", &crate::fonts::families()[2]);
    assert_eq!(s.key(Key::Escape), Some(monospace));
    assert_eq!(s.font_list, None);
    assert_eq!(s.font_due(), None);
}

#[test]
fn a_click_on_a_family_drops_the_one_the_keys_put_off() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let families = crate::fonts::families();
    let at = Instant::now();
    assert_eq!(
        s.key_fonts(Key::Down, at),
        Some(sets("font.family", "serif"))
    );
    assert_eq!(s.key_fonts(Key::Down, at), Some(Response::Redraw));
    // Two lines down, the list still at its start.
    let list = s.list(size());
    let set = sets("font.family", &families[3]);
    assert_eq!(press(&mut s, line(&list, 3), &config), set);
    assert_eq!(s.font_list, None);
    assert_eq!(s.font_due(), None);
    assert_eq!(s.font_rested(at + REST), None);
}

#[test]
fn a_family_put_off_is_set_after_the_list_closed() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let at = Instant::now();
    assert_eq!(
        s.key_fonts(Key::Down, at),
        Some(sets("font.family", "serif"))
    );
    assert_eq!(s.key_fonts(Key::Down, at), Some(Response::Redraw));
    let [p0, _] = card();
    let beside = (p0.x + 30.0, p0.y + 300.0);
    assert_eq!(press(&mut s, beside, &config), Response::Redraw);
    assert_eq!(s.font_list, None);
    assert_eq!(s.font_due(), Some(at + REST));
    let monospace = sets("font.family", &crate::fonts::families()[2]);
    assert_eq!(s.font_rested(at + REST), Some(monospace));
}

/// The pointer's move sets nothing: only a key or a click does.
#[test]
fn the_pointer_on_a_family_moves_the_highlight_and_a_key_goes_on_from_there() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let list = s.list(size());
    assert!(s.hover(Some(line(&list, 2)), card(), &none()));
    assert_eq!(s.font_open.line, Some(2));
    assert_eq!(s.font_open.set, Some(0));
    assert_eq!(s.font_due(), None);
    let fourth = sets("font.family", &crate::fonts::families()[3]);
    assert_eq!(s.key_fonts(Key::Down, Instant::now()), Some(fourth));
    assert_eq!(s.font_open.line, Some(3));
    // Off the lines, onto the sheet's title, the highlight stays.
    let [s0, _] = s.sheet(size());
    let title = middle(rect(s0.x + 14.0, s0.y + 4.0, s0.x + 60.0, s0.y + 12.0));
    s.hover(Some(title), card(), &none());
    assert_eq!(s.hovered, Some(Hit::Sheet));
    assert_eq!(s.font_open.line, Some(3));
    // The wheel under the pointer moves it to the family that comes under
    // the pointer, where the list is long enough to scroll.
    if list.most() >= list.item {
        assert!(s.scroll(line(&list, 1), card(), Wheel::Steps(1.0), &none()));
        assert_eq!(s.font_open.line, Some(2));
    }
}

/// Lit across the list, the line the keys moved to, rather than the one
/// still under the pointer.
#[test]
fn the_line_lit_is_the_one_the_keys_moved_to() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    let list = s.list(size());
    s.hover(Some(line(&list, 1)), card(), &none());
    s.key(Key::Down);
    s.key(Key::Down);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let top = s.font_list.expect("still open");
    let across = |i: usize| {
        let [r0, r1] = list.item_rect(i, top);
        let near = |a: Point, b: Point| (a.x - b.x).abs() < 1.0 && (a.y - b.y).abs() < 1.0;
        (scene.shapes.iter()).any(|shape| {
            let [a, b] = shape.bounds();
            near(a, r0) && near(b, r1)
        })
    };
    let lit: Vec<usize> = (0..list.count).filter(|&i| across(i)).collect();
    assert_eq!(lit, [3]);
}

/// Opened once, so that what it kept from then is there to be misread.
#[test]
fn the_list_s_keys_do_nothing_while_it_is_closed() {
    let mut s = Settings::default();
    let config = Config::default();
    opened(&mut s, &config);
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    for key in [Key::Up, Key::Down, Key::PageDown, Key::Home, Key::Enter] {
        assert_eq!(s.key(key), None, "{key:?}");
    }
}
