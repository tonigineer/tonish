//! The profile's button at the sidebar's top and the sheet of the profiles
//! it opens: a click on one, New, Delete, and the field Rename opens.

use std::fs;

use renderer::Scene;

use super::super::profiles::Sheet;
use super::*;
use crate::profiles::{Act, Profiles};
use crate::testing::Folder;
use crate::theme::Theme;
use crate::widgets::Align;

/// Default active, and Home and Work waiting, in a folder of the test's
/// own, which goes with the folder returned.
fn three(name: &str) -> (Folder, Profiles) {
    let folder = Folder::new(name);
    let dir = folder.path();
    fs::create_dir_all(dir.join("profiles")).unwrap();
    for other in ["Home", "Work"] {
        fs::write(dir.join(format!("profiles/{other}.luau")), "return {}").unwrap();
    }
    let profiles = Profiles::at(dir.into(), Some(dir.join("state")));
    (folder, profiles)
}

/// The settings with `profiles`, and their sheet opened from the sidebar's
/// button.
fn opened(s: &mut Settings, profiles: Profiles) -> Sheet {
    s.take_profiles(Some(profiles));
    let button = middle(s.profile_rect().unwrap());
    assert_eq!(press(s, button, &Config::default()), Response::Redraw);
    laid(s)
}

/// The open sheet as laid out in the window now.
fn laid(s: &Settings) -> Sheet {
    s.laid_profiles(s.sheet(size()))
}

/// Rename pressed on line `i`, its field open.
fn renaming(s: &mut Settings, sheet: &Sheet, i: usize) {
    let rename = middle(sheet.lines[i].rename);
    assert_eq!(press(s, rename, &Config::default()), Response::Redraw);
    assert_eq!(s.renaming(), Some(i));
}

fn names(s: &Settings) -> Vec<&str> {
    let list = s.profile_list.as_deref().unwrap_or_default();
    list.iter().map(String::as_str).collect()
}

/// Beside a settings file, the button over the areas names the active
/// profile, and opens the profiles, the active one first, whichever area
/// shows; with the built-in settings, which have none, there is no button,
/// and the areas take its place.
#[test]
fn the_profile_s_sheet_opens_from_the_sidebar() {
    let (_folder, mut profiles) = three("settings-profile-button");
    profiles.switch("Work").unwrap();
    let mut s = Settings::default();
    assert_eq!(s.profile_rect(), None);
    let top = |s: &Settings| {
        s.section_rect(crate::settings::areas::Section::Look, size())
            .unwrap()[0]
            .y
    };
    assert_eq!(top(&s), m().margin());
    s.take_profiles(Some(profiles.clone()));
    let button @ [b0, b1] = s.profile_rect().unwrap();
    assert_eq!(b0.y, m().margin());
    assert!(
        s.area_rect(0, size())[0].y >= b1.y,
        "the areas come under it"
    );
    assert_eq!(
        s.hit(amid(button), size(), &none()),
        Some(Hit::ProfilesButton)
    );
    // Its name as the button writes it, at the start of the button.
    let mut want = Scene::new();
    with_pen(|pen| {
        let ink = Theme::builtin().on_surface.alpha(0.9);
        let at = Point::new(b0.x + 10.0, (b0.y + b1.y) / 2.0);
        pen.write(&mut want, "Work", at, Align::Start, m().label(), ink);
    });
    let (scene, _) = drawn_on(&mut s, &Config::default(), &none(), IconSet::Tonish);
    for name in &want.shapes {
        let written = (scene.shapes.iter()).any(|s| s.bounds() == name.bounds());
        assert!(written, "the button names Work");
    }
    turn_to(&mut s, area("Bar"), 0, &Config::default());
    let sheet = opened(&mut s, profiles);
    assert_eq!(names(&s), ["Work", "Default", "Home"]);
    assert_eq!(sheet.lines.len(), 3);
    // It hangs from the button, and holds every line inside the window.
    let [s0, s1] = s.sheet(size());
    assert!(s0.y >= b1.y && s0.x == b0.x);
    assert!(s1.x <= size().0 && s1.y <= size().1);
    // Folded behind its button, the sidebar brings the profiles with it.
    let mut s = Settings::default();
    s.take_profiles(Some(Profiles::at(_folder.path().into(), None)));
    assert_eq!(s.hit(amid(button), NARROW, &none()), None);
    s.drawer = true;
    assert_eq!(
        s.hit(amid(button), NARROW, &none()),
        Some(Hit::ProfilesButton)
    );
}

/// A click on another profile asks the shell to switch, and closes the
/// sheet; one on the active profile, which shows already, does nothing.
#[test]
fn a_click_on_a_profile_switches() {
    let (_folder, profiles) = three("settings-profile-click");
    let mut s = Settings::default();
    let config = Config::default();
    let sheet = opened(&mut s, profiles);
    let active = middle(sheet.lines[0].r);
    assert_eq!(press(&mut s, active, &config), Response::Nothing);
    assert!(s.profile_list.is_some());
    let work = Response::Profile(Act::Switch("Work".into()));
    assert_eq!(press(&mut s, middle(sheet.lines[2].r), &config), work);
    assert!(s.profile_list.is_none(), "closed");
}

/// New asks the shell for a copy, and the sheet stays open, listing the
/// profiles again as the shell hands them over: the copy, active, first.
#[test]
fn new_asks_for_a_copy_and_the_open_sheet_lists_it_active() {
    let (_folder, mut profiles) = three("settings-profile-new");
    let mut s = Settings::default();
    let sheet = opened(&mut s, profiles.clone());
    let new = press(&mut s, middle(sheet.new), &Config::default());
    assert_eq!(new, Response::Profile(Act::New));
    // As the shell answers it.
    profiles.create("Profile 2").unwrap();
    profiles.switch("Profile 2").unwrap();
    s.take_profiles(Some(profiles));
    assert_eq!(names(&s), ["Profile 2", "Default", "Home", "Work"]);
    assert_eq!(laid(&s).lines.len(), 4);
}

/// The active profile has no Delete: where another's is, its own Rename
/// is. Another's Delete asks the shell, with the sheet still open.
#[test]
fn delete_is_offered_only_for_one_not_active() {
    let (_folder, profiles) = three("settings-profile-delete");
    let mut s = Settings::default();
    let config = Config::default();
    let sheet = opened(&mut s, profiles);
    assert!(sheet.lines[0].delete.is_none());
    assert!(sheet.lines[1..].iter().all(|l| l.delete.is_some()));
    let home = sheet.lines[1].delete.unwrap();
    let delete = Response::Profile(Act::Delete("Home".into()));
    assert_eq!(press(&mut s, middle(home), &config), delete);
    assert!(s.profile_list.is_some(), "still open");
    // Where Home's Delete is, a line up.
    let (x, y) = middle(home);
    let up = y - (sheet.lines[1].r[0].y - sheet.lines[0].r[0].y);
    assert_eq!(press(&mut s, (x, up), &config), Response::Redraw);
    assert_eq!(s.renaming(), Some(0));
}

/// Rename opens a field with the name in it; a press in it moves the caret,
/// and Enter asks the shell to rename.
#[test]
fn a_name_typed_renames_at_enter() {
    let (_folder, profiles) = three("settings-profile-rename");
    let mut s = Settings::default();
    let sheet = opened(&mut s, profiles);
    renaming(&mut s, &sheet, 2);
    let text = |s: &Settings| s.editing.as_ref().unwrap().typing.text();
    assert_eq!(text(&s), "Work");
    for _ in 0..4 {
        s.key(Key::Backspace);
    }
    typed(&mut s, "Office");
    let field = laid(&s).field.unwrap();
    assert_eq!(
        press(&mut s, middle(field), &Config::default()),
        Response::Redraw
    );
    assert!(s.editing(), "still typed into");
    let rename = Act::Rename {
        from: "Work".into(),
        to: "Office".into(),
    };
    assert_eq!(s.key(Key::Enter), Some(Response::Profile(rename)));
    assert!(!s.editing());
}

/// A name another profile has, or that breaks the rules, stays at Enter,
/// and what is wrong with it shows under the field in the accent.
#[test]
fn a_name_breaking_the_rules_says_why_under_the_field() {
    let (_folder, profiles) = three("settings-profile-wrong");
    let mut s = Settings::default();
    let config = Config::default();
    let sheet = opened(&mut s, profiles);
    renaming(&mut s, &sheet, 1);
    for _ in 0..4 {
        s.key(Key::Backspace);
    }
    typed(&mut s, "work");
    // On the card, which `drawn_on` draws from the monitor's corner.
    let said = |s: &mut Settings| {
        let [a, b] = laid(s).field.unwrap();
        let (scene, _) = drawn_on(s, &config, &none(), IconSet::Tonish);
        let accent = Theme::builtin().primary;
        (scene.shapes.iter())
            .filter(|t| t.coverage().is_some() && t.color() == accent)
            .any(|t| {
                let [c, _] = t.bounds();
                c.y > b.y && c.y < b.y + 30.0 && c.x >= a.x - 1.0
            })
    };
    assert!(!said(&mut s), "not before Enter");
    assert_eq!(s.key(Key::Enter), Some(Response::Redraw));
    let wrong = |s: &Settings| s.editing.as_ref().unwrap().wrong.clone();
    assert_eq!(
        wrong(&s).as_deref(),
        Some("there is a profile Work already")
    );
    assert!(said(&mut s));
    typed(&mut s, "/");
    assert_eq!(s.key(Key::Enter), Some(Response::Redraw));
    let not = "a name takes letters, digits, spaces, - and _, not /";
    assert_eq!(wrong(&s).as_deref(), Some(not));
}

#[test]
fn escape_leaves_the_name_as_it_was() {
    let (_folder, profiles) = three("settings-profile-escape");
    let mut s = Settings::default();
    let sheet = opened(&mut s, profiles);
    renaming(&mut s, &sheet, 2);
    typed(&mut s, "x");
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert!(!s.editing());
    assert_eq!(names(&s), ["Default", "Home", "Work"], "still open");
}
