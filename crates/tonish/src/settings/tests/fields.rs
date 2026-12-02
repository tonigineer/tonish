//! The text fields, the codes beside them, and typing into them.

use super::*;

#[test]
fn a_text_field_takes_what_is_typed_and_sets_it_at_enter() {
    let config = Config::default();
    let mut s = Settings::default();
    assert_eq!(s.key(Key::Char('x')), None, "no field, no keys");
    let at = field(&mut s, "clock.format");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert!(s.editing());
    // From the end of what it says, {:%H:%M}, back before its brace.
    s.key(Key::Left);
    typed(&mut s, " %a");
    s.key(Key::Backspace);
    typed(&mut s, "b");
    s.key(Key::End);
    assert_eq!(
        s.key(Key::Enter),
        Some(Response::Change(vec![(
            "clock.format",
            Value::Text("{:%H:%M %b}".into())
        )]))
    );
    assert!(!s.editing());
}

#[test]
fn a_click_on_a_code_types_it_into_the_field_in_braces_of_its_own_or_not() {
    let config = Config::default();
    let mut s = Settings::default();
    // The clock's part shown, with the codes its texts take in a group of
    // their own.
    show(&mut s, "clock.format");
    let code = |s: &Settings, code: &str| {
        let i = s.codes().iter().position(|(c, _)| *c == code).unwrap();
        let codes = s.placed(size(), "clock.~codes").unwrap();
        middle(s.code_rects(&codes)[i])
    };
    // No field typed into: the part's first, the bar's, at its end.
    let at = code(&s, "%a");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    let text = |s: &Settings| s.editing.as_ref().unwrap().text.iter().collect::<String>();
    assert_eq!(text(&s), "{:%H:%M} {:%a}");
    // Inside braces, as it is.
    s.key(Key::Left);
    let at = code(&s, "%d");
    press(&mut s, at, &config);
    assert_eq!(text(&s), "{:%H:%M} {:%a%d}");
    // The field typed into last, after another.
    s.key(Key::Escape);
    let at = field(&mut s, "clock.hover");
    press(&mut s, at, &config);
    s.key(Key::Escape);
    let at = code(&s, "%V");
    press(&mut s, at, &config);
    assert_eq!(s.editing.as_ref().unwrap().path, "clock.hover");
    // Only the clock's part lists them.
    turn_to(&mut s, area("Network"), 2, &config);
    assert!(s.codes().is_empty());
}

#[test]
fn a_wrong_text_says_what_is_wrong_and_escape_leaves_it_as_it_was() {
    let config = Config::default();
    let mut s = Settings::default();
    let at = field(&mut s, "clock.format");
    press(&mut s, at, &config);
    for _ in 0.."{:%H:%M}".len() {
        s.key(Key::Backspace);
    }
    typed(&mut s, "%H:%M");
    assert_eq!(s.key(Key::Enter), Some(Response::Redraw));
    let edit = s.editing.as_ref().unwrap();
    assert!(edit.wrong.as_ref().unwrap().contains("braces"));
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.editing() && s.key(Key::Escape).is_none());
}

#[test]
fn a_press_elsewhere_sets_what_a_field_says_and_the_panel_s_lines_keep_their_breaks() {
    let config = Config::default();
    let mut s = Settings::default();
    let at = field(&mut s, "clock.panel");
    press(&mut s, at, &config);
    let shown: String = s.editing.as_ref().unwrap().text.iter().collect();
    assert_eq!(shown, "{:%H:%M}\\n{:%A, %-d %B %Y}");
    typed(&mut s, "\\nWeek {:%V}");
    let elsewhere = (card()[0].x + 300.0, card()[0].y + size().1 - 20.0);
    assert_eq!(
        press(&mut s, elsewhere, &config),
        Response::Change(vec![(
            "clock.panel",
            Value::Text("{:%H:%M}\n{:%A, %-d %B %Y}\nWeek {:%V}".into())
        )])
    );
}

/// Under the Wallpaper field, what the pictures show as the thread found
/// it, whatever the field says: the picture set, one a program shows, one
/// tonish can't read, none, or that it is still looking.
#[test]
fn the_wallpaper_s_field_says_what_was_found_or_that_none_was() {
    use crate::wallpaper::{self, Found, Program, Source};
    let config = Config::default();
    let skwd = Source::Program(Program::Skwd);
    for (found, said) in [
        (
            Found::Looking,
            "Shows your wallpaper, once tonish has found it",
        ),
        (
            Found::Picture(Source::Set, "/data/walls/a.jpg".into()),
            "Shows /data/…/a.jpg",
        ),
        (
            Found::Picture(skwd, "/data/walls/neon.jpg".into()),
            "Shows /data/…/neon.jpg, from skwd",
        ),
        (
            Found::Unreadable(Source::Set, "/data/walls/a.webp".into()),
            "Shows plain colours: tonish can't read a.webp",
        ),
        (Found::None, "Shows plain colours: no wallpaper found"),
    ] {
        wallpaper::pretend_found(found);
        let mut s = Settings::default();
        let p = show(&mut s, "theme.wallpaper");
        let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        let [a, b] = field_rect(&p);
        let under = rect(a.x, b.y, b.x, b.y + 30.0);
        let at = written(&scene, said, m().small()).unwrap_or_default();
        assert!(at.iter().any(|&r| inside(r, under)), "{said}: {at:?}");
    }
}
