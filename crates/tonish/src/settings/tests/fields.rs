//! The text fields, the codes beside them, and typing into them.

use renderer::Rgba;

use super::*;
use crate::clipboard::{self, To};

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
    let text = |s: &Settings| s.editing.as_ref().unwrap().typing.text();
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
    let shown = s.editing.as_ref().unwrap().typing.text();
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
        (Found::Looking, "Shows your wallpaper, once it is found"),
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
        // A path's line runs on under its Choose button.
        let ([a, b], [_, end]) = (field_rect(&p), button_rect(&p));
        let under = rect(a.x, b.y, end.x, b.y + 30.0);
        let at = written(&scene, said, m().small()).unwrap_or_default();
        assert!(at.iter().any(|&r| inside(r, under)), "{said}: {at:?}");
    }
}

/// Under a sound's field, what plays rather than what shows: as shipped,
/// nothing of tonish's own.
#[test]
fn the_sound_s_field_says_what_plays() {
    let config = Config::default();
    let mut s = Settings::default();
    let path = "notifications.sound";
    // The preview over it is as high as the test notification, which it
    // lays out as the window is drawn.
    show(&mut s, path);
    drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let p = show(&mut s, path);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let ([a, b], [_, end]) = (field_rect(&p), button_rect(&p));
    let under = rect(a.x, b.y, end.x, b.y + 30.0);
    let said = "Plays nothing: apps play their own sounds";
    let at = written(&scene, said, m().small()).unwrap_or_default();
    assert!(at.iter().any(|&r| inside(r, under)), "{at:?}");
}

/// The chooser opens for the row, its button saying so until it is
/// answered; what it chooses is set as the field would set it typed, the
/// first file of several.
#[test]
fn a_path_s_choose_button_opens_the_chooser_and_its_answer_is_typed() {
    let config = Config::default();
    let mut s = Settings::default();
    let path = "theme.wallpaper";
    let p = show(&mut s, path);
    let says = |s: &mut Settings, word: &str| {
        let (scene, _) = drawn_on(s, &config, &none(), IconSet::Tonish);
        let at = written(&scene, word, m().small()).unwrap_or_default();
        at.iter().any(|&r| inside(r, button_rect(&p)))
    };
    assert!(says(&mut s, "Choose…"));
    assert_eq!(
        press(&mut s, middle(button_rect(&p)), &config),
        Response::Redraw
    );
    assert!(crate::chooser::choosing(path));
    assert!(says(&mut s, "Choosing…"));
    let files = vec!["~/walls/a.jpg".to_owned(), "~/walls/b.jpg".to_owned()];
    let set = vec![(path, Value::Text("~/walls/a.jpg".into()))];
    assert_eq!(super::super::field::chosen(path, files, &config), Ok(set));
}

// ── Commands ─────────────────────────────────────────────────────────────────

/// The game mode's settings with `line` as the command it runs as it turns
/// on.
fn on_command(line: &str) -> Config {
    let mut config = Config::default();
    config.gamemode.on_command = line.into();
    config
}

/// On the line under the label's, which the label has to itself: from
/// where the label starts to the group's inset end.
#[test]
fn a_command_s_field_runs_under_its_label_as_wide_as_its_group() {
    let mut s = Settings::default();
    let p = show(&mut s, "gamemode.on_command");
    let [a, b] = field_rect(&p);
    assert_eq!(a.x, label_x(&p));
    assert_eq!(b.x, p.group[1].x - m().inset());
    assert!(
        a.y > p.middle + m().label() / 2.0,
        "{a:?} under {}",
        p.middle
    );
    assert!(b.y < p.top() + p.height, "inside its row");
    let field = Some(Hit::Field(p.row.path));
    assert_eq!(s.hit(amid([a, b]), size(), &none()), field);
    assert_ne!(s.hit((b.x - 20.0, p.middle), size(), &none()), field);
}

/// As the search's field shows what it is for, and only until it is typed
/// into: never "Shows no command" under it.
#[test]
fn an_empty_command_shows_what_its_check_says_faint_in_the_field() {
    let config = on_command("");
    let mut s = Settings::default();
    let p = show(&mut s, "gamemode.on_command");
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let at = written(&scene, "no command", m().field_text()).unwrap_or_default();
    let r = field_rect(&p);
    assert_eq!(at.iter().filter(|&&a| inside(a, r)).count(), 1, "{at:?}");
    assert_eq!(
        written(&scene, "Shows no command", m().small()),
        Some(Vec::new())
    );
    let pressed = field(&mut s, "gamemode.on_command");
    press(&mut s, pressed, &config);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let at = written(&scene, "no command", m().field_text()).unwrap_or_default();
    assert!(!at.iter().any(|&a| inside(a, r)), "typed into: {at:?}");
}

/// In the accent, where what the row does goes, which it hides. The game
/// mode's commands take any line, so the field is drawn with a check that
/// finds one wrong.
#[test]
fn a_wrong_command_shows_loud_in_place_of_what_the_row_does() {
    fn unread(_: &str) -> Result<String, String> {
        Err("sh can't read it".into())
    }
    let mut s = Settings::default();
    let p = show(&mut s, "gamemode.on_command");
    let mut scene = Scene::new();
    let accent = with_pen(|pen| {
        let card = &mut super::super::draw::Card {
            scene: &mut scene,
            pen,
            p0: Point::new(0.0, 0.0),
            fade: 1.0,
            m: m(),
        };
        let line = Value::Text("echo 'on".into());
        s.draw_command(card, &p, (&line, unread), false);
        card.accent(1.0)
    });
    let at = written(&scene, "sh can't read it", m().about_size()).unwrap_or_default();
    let [_, field] = field_rect(&p);
    let below = rect(
        label_x(&p),
        field.y,
        field.x,
        field.y + 2.0 * m().about_line(),
    );
    assert_eq!(
        at.iter().filter(|&&r| inside(r, below)).count(),
        1,
        "{at:?}"
    );
    let loud = (scene.shapes.iter()).filter(|s| s.coverage().is_some() && s.color() == accent);
    assert_eq!(loud.count(), 1);
    let about = written_in(
        &scene,
        crate::fonts::Family::Light,
        p.row.about,
        m().about_size(),
    );
    assert_eq!(about, Some(Vec::new()), "what the row does gives way");
}

/// From the field's own start, which on a command's row is the label's,
/// not the controls' column's.
#[test]
fn a_press_in_a_command_s_field_puts_the_caret_where_it_lands() {
    let config = on_command("hyprctl dispatch");
    let mut s = Settings::default();
    let at = field(&mut s, "gamemode.on_command");
    press(&mut s, at, &config);
    drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let p = s.placed(size(), "gamemode.on_command").unwrap();
    let [a, b] = field_rect(&p);
    let hyp = with_pen(|pen| pen.width("hyp", m().field_text()));
    let x = card()[0].x + a.x + m().field_pad() + hyp;
    press(&mut s, (x, card()[0].y + (a.y + b.y) / 2.0), &config);
    assert_eq!(s.editing.as_ref().unwrap().typing.caret, 3);
}

/// Of a path, its end is the file's name; of a command, what it runs.
#[test]
fn a_text_too_long_for_its_field_shows_its_end_after_an_ellipsis() {
    let line = "hyprctl eval 'require(\"conf.vanity\").game_changed(true)'".repeat(3);
    let config = on_command(&line);
    let mut s = Settings::default();
    let p = show(&mut s, "gamemode.on_command");
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let field = field_rect(&p);
    let chars: Vec<char> = line.chars().collect();
    let shown: Vec<usize> = (1..chars.len())
        .filter(|&from| {
            let end: String = chars[from..].iter().collect();
            let at = written(&scene, &format!("…{end}"), m().field_text());
            at.unwrap_or_default().iter().any(|&r| inside(r, field))
        })
        .collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    let whole = written(&scene, &line, m().field_text()).unwrap_or_default();
    assert!(!whole.iter().any(|&r| inside(r, field)));
}

// ── The clipboard ────────────────────────────────────────────────────────────

/// The settings with the clock's format, `{:%H:%M}`, typed into.
fn typing_the_format(config: &Config) -> Settings {
    let mut s = Settings::default();
    let at = field(&mut s, "clock.format");
    press(&mut s, at, config);
    s
}

/// What the clipboard gave for the paste asked for, handed to the field it
/// names, as the shell hands it over.
fn pasted(s: &mut Settings) -> Response {
    let (to, text) = clipboard::one_paste();
    let To::Settings(path, which) = to else {
        panic!("{to:?} is no field of the settings");
    };
    s.paste(path, which, &text)
}

#[test]
fn ctrl_v_pastes_at_the_caret() {
    let config = Config::default();
    let mut s = typing_the_format(&config);
    s.key(Key::Left);
    clipboard::stand_in(":%S\n");
    assert_eq!(s.key(Key::Ctrl('v')), Some(Response::Nothing), "not yet");
    assert_eq!(pasted(&mut s), Response::Redraw);
    assert_eq!(
        s.key(Key::Enter),
        Some(Response::Change(vec![(
            "clock.format",
            Value::Text("{:%H:%M:%S}".into())
        )]))
    );
}

#[test]
fn a_paste_for_a_field_no_longer_typed_into_is_dropped() {
    let config = Config::default();
    let mut s = typing_the_format(&config);
    clipboard::stand_in("%S");
    s.key(Key::Ctrl('v'));
    // Another field typed into before the clipboard answered: the first
    // press leaves the format's, and the second types into the panel's.
    let at = field(&mut s, "clock.panel");
    press(&mut s, at, &config);
    press(&mut s, at, &config);
    assert_eq!(pasted(&mut s), Response::Nothing);
    let text = s.editing.as_ref().unwrap().typing.text();
    assert_eq!(text, "{:%H:%M}\\n{:%A, %-d %B %Y}");
    // Nor with no field typed into.
    s.key(Key::Ctrl('v'));
    s.key(Key::Escape);
    assert_eq!(pasted(&mut s), Response::Nothing);
    assert!(!s.editing());
}

#[test]
fn ctrl_c_copies_the_field_s_text() {
    let config = Config::default();
    let mut s = typing_the_format(&config);
    clipboard::stand_in("");
    assert_eq!(s.key(Key::Ctrl('c')), Some(Response::Nothing));
    assert_eq!(clipboard::held(), "{:%H:%M}");
}

/// In the accent, faint, from the text's start to its end, and without the
/// caret, which a selection stands in for.
#[test]
fn ctrl_a_draws_the_field_s_text_selected() {
    let config = Config::default();
    let mut s = typing_the_format(&config);
    let primary = with_pen(|pen| pen.theme.primary);
    // The shapes in the field in `color`, each by its box.
    let marks = |s: &mut Settings, color: Rgba| {
        let (scene, _) = drawn_on(s, &config, &none(), IconSet::Tonish);
        let field = field_rect(&s.placed(size(), "clock.format").unwrap());
        let text = written(&scene, "{:%H:%M}", m().field_text()).unwrap()[0];
        let marks: Vec<[Point; 2]> = (scene.shapes.iter())
            .filter(|shape| shape.color() == color && inside(shape.bounds(), field))
            .map(|shape| shape.bounds())
            .collect();
        (marks, text)
    };
    let carets = |s: &mut Settings| marks(s, primary.alpha(1.0)).0;
    assert_eq!(carets(&mut s).len(), 1, "the caret");
    assert!(marks(&mut s, primary.alpha(0.3)).0.is_empty());
    assert_eq!(s.key(Key::Ctrl('a')), Some(Response::Redraw));
    assert!(carets(&mut s).is_empty());
    let (selected, [t0, t1]) = marks(&mut s, primary.alpha(0.3));
    let [[a, b]] = selected[..] else {
        panic!("{selected:?}");
    };
    // A glyph's coverage is in whole pixels, and reaches past its advance.
    let spans = a.x <= t0.x && b.x >= t1.x - 2.0 && a.y <= t0.y + 1.0 && b.y >= t1.y - 1.0;
    assert!(spans, "{a:?} {b:?} over {t0:?} {t1:?}");
}
