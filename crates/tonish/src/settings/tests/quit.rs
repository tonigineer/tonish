//! Closing the window from inside it: the ✕ at the end of the title's
//! line, and `:`, which opens the shell's command line, whose `:q` closes
//! the window.

use super::*;
use crate::icons::symbols::Symbol;

/// Wherever the page is, and with the sidebar folded out over it; but not
/// through a sheet open over the page, which keeps the press, as it keeps
/// a press on anything else.
#[test]
fn a_press_on_the_quit_button_closes_the_window() {
    let config = Config::default();
    let mut s = Settings::default();
    let quit = middle(s.quit_rect(size()));
    assert_eq!(press(&mut s, quit, &config), Response::Close);
    show(&mut s, "clock.format");
    assert_eq!(press(&mut s, quit, &config), Response::Close);
    let win = window(NARROW);
    s.press(amid(s.menu_rect()), win, &config, SCREEN, &none());
    assert!(s.sidebar(NARROW));
    let folded_out = amid(s.quit_rect(NARROW));
    assert_eq!(
        s.press(folded_out, win, &config, SCREEN, &none()),
        Response::Close
    );
    let mut s = Settings::default();
    let button = control(&mut s, "theme.scheme");
    assert_eq!(press(&mut s, button, &config), Response::Redraw);
    assert!(s.schemes);
    assert_eq!(press(&mut s, quit, &config), Response::Redraw);
    assert!(!s.schemes, "the press beside the sheet put it away");
}

/// Across from the menu button, on the same line as the area's name, with
/// the sidebar beside the page or folded behind its button.
#[test]
fn the_quit_button_sits_at_the_title_line_s_end_folded_or_not() {
    let config = Config::default();
    for size in [SCREEN, FLOATING, NARROW] {
        let mut s = Settings::default();
        let (_, icons) = drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
        let quit @ [q0, q1] = s.quit_rect(size);
        let crosses: Vec<_> = (icons.iter())
            .filter(|d| d.symbol == Symbol::Close)
            .map(|d| (d.center.x, d.center.y))
            .collect();
        assert_eq!(crosses, [amid(quit)], "{size:?}");
        assert_eq!(q1.x, size.0 - m().margin(), "{size:?}");
        assert_eq!((q0.y + q1.y) / 2.0, m().header(), "{size:?}");
        let menu = s.menu_rect();
        assert_eq!(
            (q1.x - q0.x, q1.y - q0.y),
            (menu[1].x - menu[0].x, menu[1].y - menu[0].y)
        );
        assert_eq!(
            s.hit(amid(quit), size, &none()),
            Some(Hit::Quit),
            "{size:?}"
        );
        assert_eq!(
            s.cursor(amid(quit), window(size), &none()),
            engine::Cursor::Pointer
        );
    }
}

/// Cut short before the ✕ in a window too narrow for it, rather than
/// written on under it.
#[test]
fn the_area_s_name_ends_short_of_the_quit_button() {
    let config = Config::default();
    let narrowest = (220.0, NARROW.1);
    let name = "Panels & Motion";
    let mut s = showing(area(name), 0, &config);
    let (scene, _) = drawn_in(&mut s, narrowest, &config, &none(), IconSet::Tonish);
    let whole = written(&scene, name, m().label() + 4.0);
    assert!(whole.is_none_or(|at| at.is_empty()), "cut short");
    let x0 = s.title_at(narrowest);
    let title: Vec<_> = (scene.shapes.iter())
        .filter(|sh| sh.coverage().is_some())
        .map(|sh| sh.bounds())
        .filter(|[a, b]| (a.x - x0).abs() < 3.0 && a.y < m().header() && b.y > m().header())
        .collect();
    let [[_, end]] = title[..] else {
        panic!("no title at {x0}: {title:?}");
    };
    let room = s.title_end(narrowest);
    assert!(room < s.quit_rect(narrowest)[0].x);
    assert!(end.x <= room + 2.0, "{end:?} past {room}");
    assert!(end.x > room - 30.0, "cut short to its room: {end:?}");
}

/// At twice the shipped font in a window under 442 wide, the sidebar
/// folded out reaches over the ✕, and a press there is the sidebar's.
#[test]
fn the_sidebar_folded_out_over_the_quit_button_takes_the_press() {
    let mut big = Config::default().font;
    big.size = 2.0 * crate::fonts::SHIPPED;
    let narrow = (400.0, NARROW.1);
    let mut s = Settings {
        m: Metrics::new(&big),
        ..Settings::default()
    };
    let quit = amid(s.quit_rect(narrow));
    assert_eq!(s.hit(quit, narrow, &none()), Some(Hit::Quit));
    s.drawer = true;
    assert!(s.sidebar(narrow) && contains(s.side_rect(narrow), quit));
    assert_ne!(s.hit(quit, narrow, &none()), Some(Hit::Quit));
}

/// As in vim, from which `:q` closes the window: anywhere in it, and with
/// a sheet open, but only while no text field is typed into.
#[test]
fn a_colon_opens_the_command_line_while_no_field_is_typed_into() {
    let config = Config::default();
    let mut s = Settings::default();
    assert_eq!(s.key(Key::Char(':')), Some(Response::CommandLine));
    assert_eq!(s.key(Key::Char('q')), None, "only the colon");
    let button = control(&mut s, "theme.scheme");
    press(&mut s, button, &config);
    assert!(s.schemes);
    assert_eq!(s.key(Key::Char(':')), Some(Response::CommandLine));
}

/// In a row's field, as the clock's formats take it, and in the find bar.
#[test]
fn a_colon_in_a_text_field_is_typed() {
    let config = Config::default();
    let mut s = Settings::default();
    let at = field(&mut s, "clock.format");
    press(&mut s, at, &config);
    let text = |s: &Settings| s.editing.as_ref().unwrap().text.iter().collect::<String>();
    let before = text(&s);
    assert_eq!(s.key(Key::Char(':')), Some(Response::Redraw));
    assert_eq!(text(&s), format!("{before}:"));
    let mut s = Settings::default();
    assert_eq!(s.key(Key::Ctrl('f')), Some(Response::Redraw));
    assert_eq!(s.key(Key::Char(':')), Some(Response::Redraw));
    assert_eq!(text(&s), ":");
}
