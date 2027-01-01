use std::sync::{Arc, MutexGuard};

use engine::{Key, OutputId};

use super::apps::{App, parse};
use super::history::Past;
use super::state::{self, Choice, Found, State, Typed, perform};
use super::*;
use crate::clipboard::{self, To};
use crate::config::{Config, Decimals};
use crate::fonts::Family;
use crate::hyprland::{self, Client, Desktop};
use crate::icons::symbols::Symbol;

fn app(name: &str) -> App {
    let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec={name}");
    parse(&text, &[]).unwrap()
}

fn past(command: &str, terminal: bool) -> Past {
    Past {
        command: command.into(),
        at: 0,
        terminal,
    }
}

/// A launcher's state, open, with these apps and commands run before.
fn opened(apps: &[&str], history: &[Past]) -> State {
    let mut s = State::new();
    let apps: Arc<[App]> = apps.iter().map(|a| app(a)).collect();
    s.open(OutputId(1), apps, history.to_vec(), Vec::new());
    s
}

fn typing(s: &mut State, text: &str) {
    for c in text.chars() {
        assert_eq!(s.edit(Key::Char(c)), Some(Typed::Text));
    }
}

#[test]
fn what_is_typed_first_sets_the_mode_where_it_is_on() {
    let mut s = opened(&[], &[]);
    assert_eq!(s.mode(), Mode::Apps);
    typing(&mut s, "!");
    assert_eq!(s.mode(), Mode::Run);
    s.edit(Key::Backspace);
    typing(&mut s, ":");
    assert_eq!(s.mode(), Mode::Command);
    s.command_on = false;
    assert_eq!(s.mode(), Mode::Apps);
}

#[test]
fn keys_edit_at_the_caret() {
    let mut s = opened(&[], &[]);
    typing(&mut s, "fox");
    s.edit(Key::Home);
    typing(&mut s, "fire");
    assert_eq!(s.typed(), "firefox");
    s.edit(Key::Left);
    s.edit(Key::Delete);
    assert_eq!(s.typed(), "firfox");
    s.edit(Key::End);
    s.edit(Key::Backspace);
    assert_eq!(s.typed(), "firfo");
    // At either end, the keys that would go past it do nothing.
    assert_eq!(s.edit(Key::Right), Some(Typed::Nothing));
    assert_eq!(s.edit(Key::Delete), Some(Typed::Nothing));
    assert_eq!(s.edit(Key::Escape), None);
}

#[test]
fn up_and_down_choose_a_row_within_the_list() {
    let mut s = opened(&["Files", "Firefox", "Fire"], &[]);
    typing(&mut s, "fi");
    assert_eq!(s.rows(), 3);
    assert_eq!(s.edit(Key::Up), Some(Typed::Nothing));
    s.edit(Key::Down);
    s.edit(Key::Down);
    assert_eq!(s.edit(Key::Down), Some(Typed::Nothing));
    assert_eq!(s.selected, 2);
    // Typing again starts from the best match.
    typing(&mut s, "r");
    assert_eq!(s.selected, 0);
}

/// For Tab and the arrows to go on to past them.
#[test]
fn the_list_shows_no_more_rows_than_the_mode_shows_but_keeps_every_match() {
    let mut s = opened(&["Fa", "Fb", "Fc", "Fd"], &[]);
    s.limits = [2, 8, 8];
    typing(&mut s, "f");
    assert_eq!(s.rows(), 4);
    assert_eq!(s.shown(), 0..2);
}

/// Round from the last row to the first, and with Shift from the first to
/// the last; the suggestion follows the row chosen.
#[test]
fn tab_chooses_the_next_row_and_leaves_what_is_typed() {
    let mut s = opened(&["Firefox", "Files"], &[]);
    typing(&mut s, "fi");
    assert_eq!(s.completion(0).as_deref(), Some("Files"));
    assert_eq!(s.edit(Key::Tab), Some(Typed::Moved));
    assert_eq!(
        (s.selected, s.typed().as_str(), s.typing.caret),
        (1, "fi", 2)
    );
    assert_eq!(s.suggestion().as_deref(), Some("refox"));
    s.edit(Key::Tab);
    assert_eq!((s.selected, s.typed().as_str()), (0, "fi"));
    s.edit(Key::ShiftTab);
    assert_eq!((s.selected, s.typed().as_str()), (1, "fi"));
    s.edit(Key::ShiftTab);
    assert_eq!(s.selected, 0);
}

/// The list moves along by the least that keeps the row chosen in sight,
/// and the field counts it among every match.
#[test]
fn tab_goes_past_the_rows_shown_and_the_list_follows_the_chosen_one() {
    let mut s = opened(&["Fa", "Fb", "Fc", "Fd", "Fe", "Ff", "Fg"], &[]);
    s.limits = [2, 8, 8];
    typing(&mut s, "f");
    assert_eq!(s.count().as_deref(), Some("1/7"));
    for _ in 0..4 {
        s.edit(Key::Tab);
    }
    assert_eq!((s.selected, s.first), (4, 3));
    assert_eq!(s.shown(), 3..5);
    assert_eq!(s.count().as_deref(), Some("5/7"));
    s.edit(Key::ShiftTab);
    assert_eq!((s.selected, s.first), (3, 3), "still in sight");
    s.edit(Key::Up);
    assert_eq!((s.selected, s.first), (2, 2));
    s.edit(Key::Down);
    s.edit(Key::Down);
    assert_eq!((s.selected, s.first), (4, 3));
    typing(&mut s, "f");
    assert_eq!(
        (s.selected, s.first),
        (0, 0),
        "a new list starts at its top"
    );
    let mut s = opened(&["Fa", "Fb", "Fc", "Fd", "Fe", "Ff", "Fg"], &[]);
    s.limits = [2, 8, 8];
    typing(&mut s, "f");
    s.edit(Key::ShiftTab);
    assert_eq!((s.selected, s.shown()), (6, 5..7), "round to the last");
    s.edit(Key::Tab);
    assert_eq!((s.selected, s.shown()), (0, 0..2), "round to the first");
}

/// Nothing to count while every row is in sight.
#[test]
fn the_count_shows_only_while_there_are_more_rows_than_shown() {
    let mut s = opened(&["Fa", "Fb", "Fc"], &[]);
    s.limits = [3, 8, 8];
    typing(&mut s, "f");
    assert_eq!(s.count(), None);
    s.limits = [2, 8, 8];
    assert_eq!(s.count().as_deref(), Some("1/3"));
    typing(&mut s, "a");
    assert_eq!(s.count(), None, "one row left");
}

/// Ctrl+F finishes the row Tab chose, its mark first: the first row of
/// run's is what is typed, so Tab goes on to the one after it.
#[test]
fn tab_then_control_f_takes_the_row_with_its_mark() {
    let mut s = opened(&[], &[past("git status", false)]);
    typing(&mut s, "!gi");
    s.edit(Key::Tab);
    assert_eq!(s.typed(), "!gi");
    s.edit(Key::Ctrl('f'));
    assert_eq!(s.typed(), "!git status");
    let mut s = opened(&[], &[]);
    typing(&mut s, ":hu");
    s.edit(Key::Tab);
    s.edit(Key::Ctrl('f'));
    assert_eq!(s.typed(), ":hud");
}

/// Enter runs the row Tab chose, with nothing taken into the field first.
#[test]
fn enter_runs_the_row_tab_chose_before_control_f() {
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    typing(&mut s, ":theme");
    assert_eq!(s.completion(0).as_deref(), Some(":theme light"));
    s.edit(Key::Tab);
    assert_eq!(s.typed(), ":theme");
    drop(s);
    let dark = Act::Set(vec![(
        "theme.mode",
        crate::changes::Value::Text("dark".into()),
    )]);
    assert_eq!(state::key(Key::Enter), Some(Typed::Shell(dark)));
}

/// The row under the pointer is the one shown there, wherever the list
/// has moved along to.
#[test]
fn a_press_on_a_row_of_a_moved_list_is_on_that_row() {
    let c = Config::default();
    let fit = crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, 28.0);
    let l = Launcher::new(&c.launcher, &Symbols::from_config(&c), 13.0, fit);
    let rect = [Point::new(0.0, 0.0), Point::new(400.0, 400.0)];
    let at_row = |k: f32| Point::new(200.0, l.list_top() + (k + 0.5) * l.row());
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    s.limits = [8, 8, 2];
    typing(&mut s, ":theme");
    s.edit(Key::Tab);
    s.edit(Key::Tab);
    assert_eq!(s.shown(), 1..3);
    assert_eq!(l.row_at(&s, at_row(0.0), rect), Some(1));
    assert_eq!(l.row_at(&s, at_row(1.0), rect), Some(2));
    let past = l.row_at(&s, at_row(2.0), rect);
    assert_eq!(past, None, "past the rows shown");
    drop(s);
    let pressed = l.press_panel(at_row(1.0), rect, engine::Button::Left);
    let auto = Act::Set(vec![(
        "theme.mode",
        crate::changes::Value::Text("auto".into()),
    )]);
    assert_eq!(pressed, Pressed::Shell(auto));
}

/// A profile's name, which the shell hands over as the field opens, as
/// the end of its command.
#[test]
fn tab_then_control_f_takes_a_profile_s_name() {
    let mut s = opened(&[], &[]);
    s.with = With {
        active: Some("Default".into()),
        profiles: vec!["Home".into(), "Work".into()],
        ..With::default()
    };
    typing(&mut s, ":profile w");
    s.edit(Key::Tab);
    s.edit(Key::Ctrl('f'));
    assert_eq!(s.typed(), ":profile Work");
    match s.choose(0, Some(false)) {
        Some(Choice::Shell(h)) => {
            let work = crate::profiles::Act::Switch("Work".into());
            assert_eq!(h.act, Act::Profile(work));
        }
        other => panic!("{other:?}"),
    }
}

// ── The suggestion ───────────────────────────────────────────────────────────

/// The rest of the row chosen, which the shell's settings offer the
/// command line, as it opens.
fn with_settings(s: &mut State) {
    let config = Config::default();
    s.with = With {
        settings: crate::settings::offer(&config, &crate::changes::Changes::default()),
        ..With::default()
    };
}

/// And on the command line, a command that takes another word with a
/// space, for the list to move on to that word.
#[test]
fn control_f_takes_the_suggestion() {
    let mut s = opened(&["Firefox", "Files"], &[]);
    typing(&mut s, "fir");
    assert_eq!(s.suggestion().as_deref(), Some("efox"));
    assert_eq!(s.edit(Key::Ctrl('f')), Some(Typed::Text));
    assert_eq!((s.typed().as_str(), s.typing.caret), ("Firefox", 7));
    assert_eq!(s.suggestion(), None);
    assert_eq!(s.edit(Key::Ctrl('g')), Some(Typed::Nothing));
    let mut s = opened(&[], &[]);
    with_settings(&mut s);
    typing(&mut s, ":tog");
    s.edit(Key::Ctrl('f'));
    assert_eq!(s.typed(), ":toggle ");
    assert!(!s.hints.is_empty());
    assert!(s.hints.iter().all(|h| h.text.starts_with("toggle ")));
}

#[test]
fn the_right_arrow_takes_it_only_at_the_line_s_end() {
    let mut s = opened(&["Firefox"], &[]);
    typing(&mut s, "fir");
    s.edit(Key::Left);
    assert_eq!(s.suggestion(), None, "shown only at the end");
    assert_eq!(s.edit(Key::Right), Some(Typed::Moved));
    assert_eq!(s.typed(), "fir");
    assert_eq!(s.edit(Key::Right), Some(Typed::Text));
    assert_eq!(s.typed(), "Firefox");
    assert_eq!(s.edit(Key::Right), Some(Typed::Nothing));
    let mut s = opened(&["Firefox"], &[]);
    s.accept.right = false;
    typing(&mut s, "fir");
    assert_eq!(s.edit(Key::Right), Some(Typed::Nothing));
    assert_eq!(s.typed(), "fir");
}

/// Accepting, what is typed changes as a key would change it, and the list
/// follows it, so a second Tab, with nothing left to take, chooses within
/// the one row left.
#[test]
fn tab_steps_through_the_rows_unless_it_is_set_to_accept() {
    let tabbed = |accept: bool| {
        let mut s = opened(&["Firefox", "Files"], &[]);
        s.accept.tab = accept;
        typing(&mut s, "fi");
        s.edit(Key::Tab);
        let first = (s.typed(), s.selected);
        s.edit(Key::Tab);
        (first, (s.typed(), s.selected), s.rows())
    };
    let fi = || "fi".to_owned();
    assert_eq!(tabbed(false), ((fi(), 1), (fi(), 0), 2));
    let files = || "Files".to_owned();
    assert_eq!(tabbed(true), ((files(), 0), (files(), 0), 1));
}

/// Nor does anything show faint, and Tab chooses the next row, though it
/// is set to accept.
#[test]
fn with_the_suggestion_off_the_arrow_takes_nothing_and_tab_steps() {
    let mut s = opened(&["Firefox", "Files"], &[]);
    s.suggest = false;
    s.accept.tab = true;
    typing(&mut s, "fi");
    assert_eq!(s.suggestion(), None);
    assert_eq!(s.edit(Key::Right), Some(Typed::Nothing));
    assert_eq!(s.typed(), "fi");
    assert_eq!(s.edit(Key::Tab), Some(Typed::Moved));
    assert_eq!((s.selected, s.typed().as_str()), (1, "fi"));
}

/// Ctrl+F doing nothing where no suggestion shows read as broken: a row
/// found by its words shows none, nor does any with the suggestion off.
#[test]
fn without_a_suggestion_control_f_takes_the_row_chosen() {
    let mut s = opened(&["Firefox", "Files"], &[]);
    s.suggest = false;
    typing(&mut s, "fir");
    assert_eq!(s.edit(Key::Ctrl('f')), Some(Typed::Text));
    assert_eq!(s.typed(), "Firefox");
    // Taken already, it has nothing more to take.
    assert_eq!(s.edit(Key::Ctrl('f')), Some(Typed::Nothing));
}

// ── Rows crossed out ─────────────────────────────────────────────────────────

/// The launcher open on the command line, with `layout` crossed out as
/// the shell hands it over where Hyprland doesn't run, and `typed` typed.
fn crossed(typed: &str) -> MutexGuard<'static, State> {
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    s.with = With {
        barred: vec![("layout".into(), "Hyprland isn't running".into())],
        ..With::default()
    };
    typing(&mut s, typed);
    s
}

/// So that its reason can be read: the line stays open, what is typed
/// stays, and the commands used stay as they were.
#[test]
fn enter_on_a_crossed_out_row_runs_nothing_and_keeps_the_line() {
    let s = crossed(":layout");
    assert_eq!(s.hints[s.selected].text, "layout");
    drop(s);
    assert_eq!(state::key(Key::Enter), Some(Typed::Nothing));
    assert_eq!(state::key(Key::ShiftEnter), Some(Typed::Nothing));
    let s = state::state();
    assert_eq!(s.typed(), ":layout");
    assert!(s.used.is_empty());
    assert_eq!(s.choose(s.selected, Some(false)), None);
}

#[test]
fn a_click_on_a_crossed_out_row_runs_nothing() {
    drop(crossed(":layout"));
    assert_eq!(state::press(0), Pressed::Nothing);
    let s = state::state();
    assert_eq!(s.typed(), ":layout");
    assert!(s.used.is_empty());
}

/// As any row: chosen, taken into the field, and counted.
#[test]
fn tab_and_control_f_reach_a_crossed_out_row_and_it_counts() {
    let mut s = crossed(":la");
    s.limits = [8, 8, 1];
    let at = (s.hints.iter()).position(|h| h.text == "layout").unwrap();
    assert!(at > 0, "a row before it to Tab past");
    for _ in 0..at {
        s.edit(Key::Tab);
    }
    assert_eq!(s.selected, at);
    assert_eq!(s.count(), Some(format!("{}/{}", at + 1, s.rows())));
    assert_eq!(s.shown(), at..at + 1);
    s.edit(Key::Ctrl('f'));
    assert_eq!(s.typed(), ":layout");
}

// ── The clipboard ────────────────────────────────────────────────────────────

/// As though it were typed, for the list to follow: the clipboard is the
/// usual way a link reaches the launcher.
#[test]
fn a_link_pasted_after_youtube_offers_to_play_it() {
    let link = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    typing(&mut s, ":youtube ");
    clipboard::stand_in(&format!("{link}\n"));
    assert_eq!(s.edit(Key::Ctrl('v')), Some(Typed::Nothing), "not yet");
    drop(s);
    let (to, text) = clipboard::one_paste();
    assert_eq!(to, To::Launcher);
    assert!(state::paste(&text));
    let s = state::state();
    assert_eq!(s.typed(), format!(":youtube {link}"));
    let play = Act::Message(format!("video play {link}"));
    assert_eq!(s.hints[s.selected].act, play);
    drop(s);
    state::close();
    assert!(!state::paste(&text), "nowhere to paste once it closed");
}

/// In the mode's colour, faint, across what is typed, in place of the
/// caret, which a selection stands in for.
#[test]
fn ctrl_a_draws_what_is_typed_selected() {
    let c = Config::default();
    let fit = crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, 28.0);
    let l = Launcher::new(&c.launcher, &Symbols::from_config(&c), 13.0, fit);
    let mut s = opened(&[], &[]);
    typing(&mut s, "fox");
    // Each shape of the field in `color`, by its box.
    let drawn = |s: &State, color: fn(Rgba) -> Rgba| {
        crate::testing::with_pen(|pen| {
            let mut scene = Scene::new();
            l.draw_field(&mut scene, pen, s, (0.0, 400.0), 20.0, 26.0, 1.0);
            let color = color(l.color(pen.theme, Mode::Apps));
            (scene.shapes.iter())
                .filter(|shape| shape.color() == color)
                .map(|shape| shape.bounds())
                .collect::<Vec<_>>()
        })
    };
    let caret = |s: &State| {
        (drawn(s, |c| c.alpha(1.0)).into_iter())
            .filter(|[a, b]| b.x - a.x < 2.0)
            .collect::<Vec<_>>()
    };
    let selection = |s: &State| drawn(s, |c| c.alpha(0.3));
    // Where the caret stands at either end of what is typed, from 0.4
    // before the gap it marks. The field's window cuts its box and the
    // selection's at the text's start, hence a pixel's leeway.
    let at = |s: &State| match caret(s)[..] {
        [[a, _]] => a.x + 0.4,
        ref carets => panic!("{carets:?}"),
    };
    let end = at(&s);
    s.edit(Key::Home);
    let start = at(&s);
    assert!(selection(&s).is_empty());
    assert_eq!(s.edit(Key::Ctrl('a')), Some(Typed::Moved));
    assert!(caret(&s).is_empty());
    let [[a, b]] = selection(&s)[..] else {
        panic!("{:?}", selection(&s));
    };
    assert!((a.x - (start - 1.0)).abs() <= 1.0, "{a:?} from {start}");
    assert!((b.x - (end + 1.0)).abs() <= 1.0, "{b:?} to {end}");
}

// ── The apps' use ────────────────────────────────────────────────────────────

/// Kept as the launcher stays, for the next time it opens, which puts the
/// app first among those that match alike.
#[test]
fn starting_an_app_notes_its_use() {
    let started = |name: &str| {
        let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec=true");
        let mut app = parse(&text, &[]).unwrap();
        app.id = name.to_lowercase();
        app
    };
    let apps: Arc<[App]> = ["Firefox", "Fire"].iter().map(|a| started(a)).collect();
    let mut s = State::new();
    s.open(OutputId(1), apps.clone(), Vec::new(), Vec::new());
    typing(&mut s, "fi");
    assert_eq!(s.found, [Found::App(1), Found::App(0)]);
    assert_eq!(perform(&mut s, Choice::App(0)), Typed::Launched);
    s.open(OutputId(1), apps.clone(), Vec::new(), Vec::new());
    typing(&mut s, "fi");
    assert_eq!(s.found, [Found::App(0), Found::App(1)]);
    // Unless the settings leave it out.
    s.frequent = false;
    s.open(OutputId(1), apps, Vec::new(), Vec::new());
    typing(&mut s, "fi");
    assert_eq!(s.found, [Found::App(1), Found::App(0)]);
}

#[test]
fn a_row_chosen_is_an_app_a_command_or_one_for_the_shell() {
    let mut s = opened(&["Files"], &[past("htop", true)]);
    typing(&mut s, "fil");
    assert_eq!(s.choose(0, Some(false)), Some(Choice::App(0)));
    assert_eq!(s.choose(1, Some(false)), None);
    let mut s = opened(&[], &[past("htop", true)]);
    typing(&mut s, "!");
    let run = |terminal| Choice::Run {
        command: "htop".into(),
        terminal,
    };
    // Enter as Shift says; a click as it ran last.
    assert_eq!(s.choose(0, Some(false)), Some(run(false)));
    assert_eq!(s.choose(0, None), Some(run(true)));
    let mut s = opened(&[], &[]);
    typing(&mut s, ":hud");
    match s.choose(0, Some(false)) {
        Some(Choice::Shell(h)) => assert_eq!(h.act, Act::Hud),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_settings_place_the_card() {
    let mut l = Config::default().launcher;
    let at = |l: &config::LauncherSettings, vertical, held| Placement::of(l, vertical, held);
    assert_eq!(at(&l, false, true), Placement::Bar);
    // The field has no room along a bar down a side, nor along one that
    // doesn't hold the launcher.
    assert_eq!(at(&l, true, true), Placement::Top);
    assert_eq!(at(&l, false, false), Placement::Top);
    assert_eq!(at(&l, true, false), Placement::Top);
    l.position.vertical = LauncherPosition::Center;
    l.position.horizontal = LauncherPosition::Top;
    for held in [true, false] {
        assert_eq!(at(&l, true, held), Placement::Center);
        assert_eq!(at(&l, false, held), Placement::Top);
    }
}

/// The three ways in: under its name, with how to open it aside, what its
/// field finds and what each sign starts, each by its mark; on its line,
/// what it finds and the signs; and no pictures, as its field, a press
/// away, says the rest.
#[test]
fn the_launcher_s_card_names_its_signs_and_it_has_no_pictures() {
    let c = Config::default();
    let fit = crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, 28.0);
    let l = Launcher::new(&c.launcher, &Symbols::from_config(&c), 13.0, fit);
    let now = jiff::Zoned::now();
    let card = l.hover_card(&now).unwrap();
    assert_eq!(card.heading(), ("Launcher", "click to open"));
    assert_eq!(
        card.rows(),
        [
            ("Type", "find an app or a window"),
            ("Start with !", "run a command"),
            ("Start with :", "tonish's commands")
        ]
    );
    let line = l.hover_line(&now).unwrap();
    assert_eq!(
        line.figures(),
        [("", "Find an app or a window"), ("Start with", "! or :")]
    );
    assert!(l.hover_pictures(&now).is_none());
}

/// Only where the settings ask for them: a fourth row at the most, as a
/// card has room for no more.
#[test]
fn the_launcher_s_card_names_the_signs_of_windows_and_sums_where_they_have_them() {
    let now = jiff::Zoned::now();
    let said = |list: WindowList, sign: bool| {
        let l = launcher(|l| {
            l.windows.list = list;
            l.sums.sign = sign;
        });
        let card = l.hover_card(&now).unwrap();
        let rows = card.rows();
        assert_eq!(rows.len(), 4, "{list:?} {sign}");
        let words = [rows[0].1, rows[3].0, rows[3].1].map(str::to_owned);
        let line = l.hover_line(&now).unwrap();
        (words, line.figures()[1].1.to_owned())
    };
    let words = |w: [&str; 3]| w.map(str::to_owned);
    assert_eq!(
        said(WindowList::Sign, false),
        (
            words(["find an app", "Start with @", "find a window"]),
            "!, : or @".to_owned()
        )
    );
    assert_eq!(
        said(WindowList::Under, true),
        (
            words(["find an app or a window", "Start with =", "work out a sum"]),
            "!, : or =".to_owned()
        )
    );
    assert_eq!(
        said(WindowList::Sign, true),
        (
            words(["find an app", "With @ or =", "a window or a sum"]),
            "!, :, @ or =".to_owned()
        )
    );
}

/// The field grows over the bar rather than take room on it, so the
/// launcher's length is its icon's alone, and without the icon nothing,
/// while the field still opens its full width.
#[test]
fn without_its_icon_it_takes_no_room_on_the_bar() {
    let c = Config::default();
    let mut settings = c.launcher.clone();
    let symbols = Symbols::from_config(&c);
    let fit = crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, 28.0);
    assert!(Launcher::new(&settings, &symbols, 13.0, fit).length() > 0.0);
    settings.icon = false;
    let l = Launcher::new(&settings, &symbols, 13.0, fit);
    assert_eq!(l.length(), 0.0);
    assert_eq!(l.reach(), settings.width);
}

#[test]
fn the_launcher_s_glass_follows_the_icons_box() {
    let mut c = Config::default();
    let fit = crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, 40.0);
    let length =
        |c: &Config| Launcher::new(&c.launcher, &Symbols::from_config(c), 13.0, fit).length();
    let shipped = length(&c);
    c.icons.size = 23.0;
    let larger = Launcher::new(&c.launcher, &Symbols::from_config(&c), 13.0, fit);
    assert_eq!(larger.length() - shipped, 23.0 - 13.0);
    let ((), icons) = crate::testing::with_pen(|pen| {
        crate::icons::symbols::drawn(|| {
            larger.icon(
                &mut Scene::new(),
                pen,
                Point::new(20.0, 20.0),
                pen.theme.primary,
            )
        })
    });
    assert_eq!((icons[0].symbol, icons[0].side), (Symbol::Search, 23.0));
}

// ── Sums ─────────────────────────────────────────────────────────────────────

/// The launcher of the shipped settings as `change` has them, on no bar.
fn launcher(change: impl FnOnce(&mut config::LauncherSettings)) -> Launcher {
    let mut c = Config::default();
    change(&mut c.launcher);
    let fit = crate::widgets::Fit::new(crate::panel::Orientation::Horizontal, 28.0);
    Launcher::new(&c.launcher, &Symbols::from_config(&c), 13.0, fit)
}

/// The result the list holds for `text`, in a launcher that `change` set.
fn result_of(text: &str, change: impl FnOnce(&mut State)) -> Option<String> {
    let mut s = opened(&["Firefox"], &[]);
    change(&mut s);
    typing(&mut s, text);
    match &s.found[..] {
        [Found::Sum(result)] => Some(result.clone()),
        _ => None,
    }
}

/// With the decimals' mark that was typed, a comma where none was, or the
/// one the settings ask for.
#[test]
fn enter_on_a_sum_copies_it_as_it_was_typed() {
    let result = |text: &str, decimals| result_of(text, |s| s.sums.decimals = decimals);
    for (text, decimals, want) in [
        ("1,5+1", Decimals::Typed, "2,5"),
        ("1.5+1", Decimals::Typed, "2.5"),
        ("10/4", Decimals::Typed, "2,5"),
        ("1.5+1", Decimals::Comma, "2,5"),
        ("1,5+1", Decimals::Point, "2.5"),
    ] {
        assert_eq!(result(text, decimals).as_deref(), Some(want), "{text}");
    }
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    typing(&mut s, "1,5+1");
    assert_eq!(s.mode(), Mode::Sum);
    drop(s);
    assert_eq!(state::key(Key::Enter), Some(Typed::Launched));
    assert_eq!(clipboard::held(), "2,5");
}

/// Until the next key, which has something to draw again for it, though it
/// does nothing else.
#[test]
fn where_the_launcher_stays_open_a_sum_says_it_was_copied() {
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    s.sums.close = false;
    typing(&mut s, "6*7");
    drop(s);
    assert_eq!(state::key(Key::Enter), Some(Typed::Moved));
    assert_eq!(clipboard::held(), "42");
    assert!(state::state().copied);
    assert_eq!(state::key(Key::Down), Some(Typed::Moved));
    assert!(!state::state().copied);
    assert_eq!(state::key(Key::Down), Some(Typed::Nothing));
}

#[test]
fn a_sum_only_after_an_equals_sign_where_the_settings_ask() {
    let two = Some("2".to_owned());
    assert_eq!(result_of("1+1", |_| {}), two);
    assert_eq!(result_of("=1+1", |_| {}), two);
    assert_eq!(result_of("1+1", |s| s.sums.sign = true), None);
    assert_eq!(result_of("=1+1", |s| s.sums.sign = true), two);
    assert_eq!(result_of("1+1", |s| s.sums.enabled = false), None);
    assert_eq!(result_of("=1+1", |s| s.sums.enabled = false), None);
    // The sign starts the mode before there is a sum.
    let mut s = opened(&[], &[]);
    typing(&mut s, "=");
    assert_eq!((s.mode(), s.rows()), (Mode::Sum, 0));
    s.sums.enabled = false;
    assert_eq!(s.mode(), Mode::Apps);
}

/// To go on from, with the sign it was typed after.
#[test]
fn control_f_puts_the_result_in_the_field() {
    for (typed, taken, more, next) in [
        ("12*7,5", "90", "/4", "22,5"),
        ("=12*7,5", "=90", "/4", "22,5"),
    ] {
        let mut s = opened(&[], &[]);
        typing(&mut s, typed);
        assert_eq!(s.edit(Key::Ctrl('f')), Some(Typed::Text));
        assert_eq!(s.typed(), taken);
        typing(&mut s, more);
        assert_eq!(s.found, [Found::Sum(next.into())]);
    }
}

/// The field says the result, so the card has no row to show for it.
#[test]
fn a_sum_in_the_field_leaves_the_card_in_the_bar() {
    let mut s = state::state();
    s.open(OutputId(1), Arc::from([]), Vec::new(), Vec::new());
    typing(&mut s, "12*7,5");
    drop(s);
    let held = |show: SumShow| {
        let mut settings = Config::default().launcher;
        settings.sums.show = show;
        let mut l = launcher(|l| l.sums.show = show);
        l.hold(&settings);
        let result = l.result(&state::state());
        (l.tucks(), result)
    };
    assert_eq!(held(SumShow::Field), (true, Some(" = 90".to_owned())));
    assert_eq!(held(SumShow::Row), (false, None));
    assert_eq!(held(SumShow::Large), (false, None));
}

// ── Windows ──────────────────────────────────────────────────────────────────

/// A window on `workspace`, used after `focus` others.
fn window(class: &str, title: &str, workspace: i64, focus: i64) -> Client {
    Client {
        class: class.into(),
        title: title.into(),
        workspace,
        focus,
        ..Desktop::sample().clients[0].clone()
    }
}

/// A launcher's state, open over these windows, on a monitor that shows
/// workspace 2.
fn opened_over(apps: &[&str], clients: Vec<Client>) -> State {
    let apps: Arc<[App]> = apps.iter().map(|a| app(a)).collect();
    let desktop = Desktop {
        clients,
        ..Desktop::sample()
    };
    let mut s = State::new();
    s.windows = windows::read(&desktop, &apps);
    s.open(OutputId(1), apps, Vec::new(), Vec::new());
    s
}

/// Two windows of Firefox, none of Files.
fn two_of_firefox() -> State {
    let clients = vec![
        window("firefox", "Rust docs", 3, 2),
        window("firefox", "Mail", 4, 1),
    ];
    opened_over(&["Firefox", "Files"], clients)
}

fn under(at: usize) -> Found {
    Found::Window { at, under: true }
}

fn alone(at: usize) -> Found {
    Found::Window { at, under: false }
}

/// A title by a word's start, which a path's parts are too; and one without
/// a desktop file by its class.
#[test]
fn a_window_is_found_by_its_app_and_its_title() {
    let clients = vec![
        window("firefox", "Rust docs", 3, 1),
        window("kitty", "~/src/tonish: vim", 4, 2),
        window("mystery", "Notes", 4, 3),
    ];
    let found = |text: &str| {
        let mut s = opened_over(&["Firefox", "Kitty"], clients.clone());
        typing(&mut s, text);
        s.found
    };
    assert_eq!(found("fire"), [Found::App(0), under(0)]);
    assert_eq!(found("docs"), [Found::App(0), under(0)]);
    assert_eq!(found("tonish"), [Found::App(1), under(1)]);
    assert_eq!(found("myst"), [alone(2)]);
    assert_eq!(found("notes"), [alone(2)]);
    assert_eq!(found("ocs"), []);
}

#[test]
fn windows_lie_under_their_app_and_the_first_is_chosen() {
    let mut s = two_of_firefox();
    typing(&mut s, "fi");
    let rows = [Found::App(0), under(0), under(1), Found::App(1)];
    assert_eq!(s.found, rows);
    assert_eq!(s.selected, 1);
    let mail = match s.choose(s.selected, Some(false)) {
        Some(Choice::Window(c)) => c.title,
        other => panic!("{other:?}"),
    };
    assert_eq!(mail, "Mail", "the one used last");
    // Only the window whose title matches, under an app that doesn't.
    let mut s = two_of_firefox();
    typing(&mut s, "rust");
    assert_eq!(s.found, [Found::App(0), under(1)]);
    let mut s = two_of_firefox();
    s.find_windows.first = false;
    typing(&mut s, "fire");
    assert_eq!((s.selected, &s.found[0]), (0, &Found::App(0)));
}

/// And never before an app that matches better.
#[test]
fn among_equal_matches_the_setting_says_which_comes_first() {
    let mixed = |first: bool, text: &str| {
        let mut s = two_of_firefox();
        s.find_windows.list = WindowList::Mixed;
        s.find_windows.first = first;
        typing(&mut s, text);
        s.found
    };
    let (firefox, files) = (Found::App(0), Found::App(1));
    let windows_first = [alone(0), alone(1), files.clone(), firefox.clone()];
    assert_eq!(mixed(true, "fi"), windows_first);
    assert_eq!(mixed(false, "fi"), [files, firefox, alone(0), alone(1)]);
    let mut s = opened_over(&["Mail"], vec![window("firefox", "Mail", 3, 1)]);
    s.find_windows.list = WindowList::Mixed;
    typing(&mut s, "mail");
    assert_eq!(s.found, [Found::App(0), alone(0)]);
}

/// So that Enter goes back to the one before.
#[test]
fn an_empty_field_lists_the_windows_used_last() {
    let mut s = two_of_firefox();
    assert_eq!(s.found, [Found::App(0), under(0), under(1)]);
    assert_eq!(s.selected, 1);
    assert_eq!(s.windows[0].client.title, "Mail");
    for list in [WindowList::Mixed, WindowList::Sign] {
        s.find_windows.list = list;
        s.refresh();
        assert_eq!(s.found, [alone(0), alone(1)], "{list:?}");
    }
    s.find_windows.recent = false;
    s.refresh();
    assert_eq!(s.found, []);
}

/// It is then the last. On an empty workspace, Hyprland still counts the
/// window used last as the focused one, and it is one to go back to.
#[test]
fn the_window_you_are_on_is_left_out_unless_asked_for() {
    let clients = vec![
        window("firefox", "Here", 2, 0),
        window("firefox", "Before", 3, 1),
    ];
    let mut s = opened_over(&[], clients);
    let titles = |s: &State| -> Vec<String> {
        (s.found.iter())
            .map(|f| match f {
                Found::Window { at, .. } => s.windows[*at].client.title.clone(),
                other => panic!("{other:?}"),
            })
            .collect()
    };
    assert_eq!(titles(&s), ["Before"]);
    s.find_windows.current = true;
    s.refresh();
    assert_eq!(titles(&s), ["Before", "Here"]);
    assert_eq!(s.windows[1].place(), "here · 2");
    let s = opened_over(&[], vec![window("firefox", "Last", 3, 0)]);
    assert_eq!(titles(&s), ["Last"]);
    assert_eq!(s.windows[0].place(), "3");
}

/// A click and Enter alone go to it, as does Shift+Enter where the settings
/// leave another out, or where the window has no app to start.
#[test]
fn shift_enter_on_a_window_starts_its_app() {
    let mut s = two_of_firefox();
    let goes =
        |s: &State, row: usize, shift| matches!(s.choose(row, shift), Some(Choice::Window(_)));
    assert_eq!(s.choose(1, Some(true)), Some(Choice::App(0)));
    assert!(goes(&s, 1, Some(false)) && goes(&s, 1, None));
    s.find_windows.another = false;
    assert!(goes(&s, 1, Some(true)));
    let s = opened_over(&[], vec![window("mystery", "Notes", 3, 1)]);
    assert!(goes(&s, 0, Some(true)));
}

#[test]
fn without_hyprland_the_list_is_apps_alone() {
    state::open(OutputId(1), With::default());
    let s = state::state();
    assert!(s.windows.is_empty() && s.found.is_empty());
    drop(s);
    hyprland::stand_in(Desktop::sample());
    state::open(OutputId(1), With::default());
    assert!(!state::state().found.is_empty());
}

/// A low number would otherwise show one app, and not all of its windows.
#[test]
fn windows_under_their_app_do_not_count_among_the_results() {
    let of_firefox = |n: i64| {
        let clients = (1..=n).map(|i| window("firefox", "Page", 3, i)).collect();
        let mut s = opened_over(&["Firefox", "Files", "Fish"], clients);
        s.limits = [2, 8, 8];
        typing(&mut s, "fi");
        s
    };
    let mut s = of_firefox(3);
    assert_eq!(s.rows(), 6);
    assert_eq!(s.shown(), 0..5, "two apps, with the first's windows");
    assert_eq!(s.count().as_deref(), Some("2/6"));
    s.find_windows.list = WindowList::Mixed;
    s.refresh();
    assert_eq!(s.shown(), 0..2, "in one list they count");
    // Yet no more rows than any setting shows.
    let s = of_firefox(30);
    assert_eq!(s.shown(), 0..20);
    assert_eq!(s.count().as_deref(), Some("2/33"));
}

#[test]
fn a_heading_is_never_chosen_or_counted() {
    let mut s = two_of_firefox();
    s.find_windows.list = WindowList::Grouped;
    typing(&mut s, "fi");
    let (windows, apps) = (Found::Heading("Open windows"), Found::Heading("Apps"));
    let (files, firefox) = (Found::App(1), Found::App(0));
    let rows = [windows, alone(0), alone(1), apps, files, firefox];
    assert_eq!(s.found, rows);
    assert_eq!((s.selected, s.rows(), s.count()), (1, 4, None));
    let mut chosen = Vec::new();
    for _ in 0..4 {
        s.edit(Key::Tab);
        chosen.push(s.selected);
    }
    assert_eq!(chosen, [2, 4, 5, 1]);
    assert_eq!((s.choose(0, Some(false)), s.completion(0)), (None, None));
    // Nor among the rows shown at once; and going back to a group's first
    // row brings its heading into sight.
    s.limits = [3, 8, 8];
    assert_eq!(s.shown(), 0..5);
    s.edit(Key::ShiftTab);
    assert_eq!((s.selected, s.shown()), (5, 2..6));
    s.edit(Key::Tab);
    assert_eq!((s.selected, s.shown()), (1, 0..5));
}

#[test]
fn an_empty_group_has_no_heading() {
    let grouped = |first: bool, text: &str| {
        let mut s = two_of_firefox();
        s.find_windows.list = WindowList::Grouped;
        s.find_windows.first = first;
        typing(&mut s, text);
        s.found
    };
    let apps = Found::Heading("Apps");
    let windows = Found::Heading("Open windows");
    assert_eq!(grouped(true, "files"), [apps.clone(), Found::App(1)]);
    assert_eq!(grouped(true, "rust"), [windows.clone(), alone(1)]);
    let both = [apps, Found::App(0), windows, alone(0), alone(1)];
    assert_eq!(grouped(false, "firefox"), both);
}

#[test]
fn with_a_sign_windows_are_found_only_after_it() {
    let found = |list: WindowList, text: &str| {
        let mut s = two_of_firefox();
        s.find_windows.list = list;
        typing(&mut s, text);
        (s.mode(), s.found)
    };
    let firefox = vec![Found::App(0)];
    assert_eq!(found(WindowList::Sign, "fire"), (Mode::Apps, firefox));
    let both = vec![alone(0), alone(1)];
    assert_eq!(found(WindowList::Sign, "@"), (Mode::Windows, both.clone()));
    assert_eq!(found(WindowList::Sign, "@fire"), (Mode::Windows, both));
    let rust = (Mode::Windows, vec![alone(1)]);
    assert_eq!(found(WindowList::Sign, "@rust"), rust);
    assert_eq!(found(WindowList::Under, "@rust"), (Mode::Apps, vec![]));
}

/// Its keys go by the number; one without, as a special one, goes by its
/// name.
#[test]
fn a_window_s_pill_has_its_workspace_s_number_whatever_its_name() {
    let mut desktop = Desktop::sample();
    desktop.workspaces[2].name = "三".into();
    desktop.workspaces[3].id = -1337;
    desktop.workspaces[3].name = "mail".into();
    desktop.clients = vec![
        window("a", "", 3, 1),
        window("b", "", -1337, 2),
        window("c", "", -98, 3),
    ];
    let places: Vec<String> = (windows::read(&desktop, &[]).iter())
        .map(|w| w.place())
        .collect();
    assert_eq!(places, ["3", "mail", "communication"]);
}

/// Which signs the settings' font lacks hangs on the machine. A title keeps
/// its font for an emoji, whose own has no letters.
#[test]
fn a_workspace_s_sign_the_font_lacks_is_drawn_in_one_that_has_it() {
    crate::testing::with_pen(|pen| {
        let has = pen.fonts.get(Family::Sans).unwrap().has('三');
        let pattern = (!has).then(|| ":charset=4e09".to_owned());
        assert_eq!(pen.fallback("三"), pattern);
        assert_eq!(draw::line_fallback(pen, "a 三"), pattern);
        assert_eq!(pen.fallback("3 mail"), None);
        assert_eq!(draw::line_fallback(pen, "\u{1f98a} Firefox"), None);
    });
}

/// The card the list is drawn on, its top between two pixels.
const CARD: [Point; 2] = [Point { x: 0.0, y: 0.3 }, Point { x: 400.0, y: 700.3 }];

/// The boxes `l` draws in `color` of the theme's, for the rows of `s`.
fn boxes(l: &Launcher, s: &State, color: impl Fn(&Theme) -> Rgba) -> Vec<[Point; 2]> {
    crate::testing::with_pen(|pen| {
        let mut scene = Scene::new();
        l.draw_rows(&mut scene, pen, s, CARD, None, 1.0);
        let color = color(pen.theme);
        (scene.shapes.iter())
            .filter(|shape| shape.color() == color)
            .map(|shape| shape.bounds())
            .collect()
    })
}

/// The row of a window under its app, and its workspace's pill, which has a
/// special one's name.
#[test]
fn a_row_s_title_and_pill_are_drawn_in_a_font_that_has_their_signs() {
    use crate::fonts::Face;
    use crate::testing::{elsewhere, with_pen, written_in};
    let Some(other) = with_pen(|pen| elsewhere(pen.fonts, '五')) else {
        return;
    };
    let mut desktop = Desktop::sample();
    desktop.workspaces[3].id = -1337;
    desktop.workspaces[3].name = "五".into();
    desktop.clients = vec![window("firefox", "五 docs", -1337, 1)];
    let apps: Arc<[App]> = Arc::new([app("Firefox")]);
    let mut s = State::new();
    s.windows = windows::read(&desktop, &apps);
    s.open(OutputId(1), apps, Vec::new(), Vec::new());
    typing(&mut s, "fi");
    assert_eq!(s.found, [Found::App(0), under(0)]);
    let l = launcher(|_| {});
    let mut scene = Scene::new();
    with_pen(|pen| l.draw_rows(&mut scene, pen, &s, CARD, None, 1.0));
    for (text, size) in [("五 docs", 11.5), ("五", 10.0)] {
        let written = written_in(&scene, Face::Named(&other), text, l.grown(size));
        assert_eq!(written.unwrap().len(), 1, "{text}");
    }
}

/// Whatever the rows' heights: windows under their app, headings, rows with
/// and without descriptions, and a large sum.
#[test]
fn a_press_lands_on_the_row_drawn_there() {
    for (list, text, descriptions) in [
        (WindowList::Under, "fi", true),
        (WindowList::Under, "fi", false),
        (WindowList::Grouped, "fi", true),
        (WindowList::Under, "6*7", true),
    ] {
        let l = launcher(|l| {
            l.descriptions = descriptions;
            l.sums.show = SumShow::Large;
        });
        let mut s = two_of_firefox();
        s.find_windows.list = list;
        typing(&mut s, text);
        let mut pressed = 0;
        for (i, top, bottom) in l.laid_out(&s).collect::<Vec<_>>() {
            let y = CARD[0].y + l.list_top() + (top + bottom) / 2.0;
            let here = l.row_at(&s, Point::new(200.0, y), CARD);
            assert_eq!(here, s.can_choose(i).then_some(i), "{text} {i}");
            if here.is_none() {
                continue;
            }
            s.selected = i;
            let mode = s.mode();
            let [[a, b]] = boxes(&l, &s, |t| l.color(t, mode).alpha(0.17))[..] else {
                panic!("one row chosen");
            };
            let middle = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            assert_eq!(l.row_at(&s, middle, CARD), Some(i), "{text} {i}");
            pressed += 1;
        }
        assert_eq!(pressed, s.rows());
    }
}

/// On whole pixels, where the card's top is not, or it would all but vanish
/// between two; and a press on it does nothing.
#[test]
fn a_line_sets_an_app_apart_from_the_windows_before_it() {
    let l = launcher(|_| {});
    let lines = |s: &State| boxes(&l, s, |t| t.on_surface.alpha(0.22));
    let mut s = two_of_firefox();
    typing(&mut s, "fi");
    let [[a, b]] = lines(&s)[..] else {
        panic!("{:?}", lines(&s));
    };
    assert_eq!((a.y.fract(), b.y - a.y), (0.0, 1.0));
    let middle = Point::new(200.0, (a.y + b.y) / 2.0);
    assert_eq!(l.row_at(&s, middle, CARD), None);
    let over = Point::new(200.0, a.y - l.grown(SEPARATOR));
    let below = Point::new(200.0, b.y + l.grown(SEPARATOR));
    assert_eq!(l.row_at(&s, over, CARD), Some(2));
    assert_eq!(l.row_at(&s, below, CARD), Some(3));
    // None over the first row in sight, nor between two apps.
    s.first = 3;
    assert!(lines(&s).is_empty());
    let mut s = opened(&["Firefox", "Files"], &[]);
    typing(&mut s, "fi");
    assert!(lines(&s).is_empty());
}
