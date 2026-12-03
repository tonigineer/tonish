//! The profiles as the shell changes them: by message, and as the settings
//! panel asks, each change applied at once.

use super::*;
use crate::changes::Value;
use crate::profiles::Act;

/// `config.luau`, the bar 50 thick in Default's changes and 30 in Work's,
/// and a border only in Work, which `config.luau` gives it by name.
fn default_and_work(name: &str) -> Saved {
    let saved = Saved::new(
        name,
        r#"return { border = if profile == "Work" then 2 else 0 }"#,
    );
    saved.put(changes::FILE, "return { bar = { thickness = 50 } }");
    saved.put("profiles/Work.luau", "return { bar = { thickness = 30 } }");
    saved
}

/// DP-1's bar's thickness and the border, as its settings have them.
fn looks(shell: &Shell) -> (f32, f32) {
    let config = &shell.monitor(DP1).unwrap().config;
    (config.bar.thickness, config.border)
}

/// The changes of profile `name`, waiting beside the settings.
fn waiting(saved: &Saved, name: &str) -> String {
    fs::read_to_string(saved.path().with_file_name(format!("profiles/{name}.luau"))).unwrap()
}

/// The new profile's changes and its name both apply, and the panel then
/// changes it rather than the one switched from. The rename that brought
/// it in comes back from the watch as a change of `changes.luau`, which
/// applies nothing again.
#[test]
fn a_switch_applies_the_profile_s_changes_at_once() {
    let saved = default_and_work("profile-switch");
    let mut shell = saved.shell_with_profiles();
    assert_eq!(looks(&shell), (50.0, 0.0));
    assert_eq!(shell.message("profile Work").text, "switched to Work");
    assert_eq!(looks(&shell), (30.0, 2.0));
    assert!(shell.to_reshape());
    let changes = saved.path().with_file_name(changes::FILE);
    assert!(!shell.changed(&changes));
    assert!(!shell.to_reshape());
    shell.set(vec![("bar.thickness", Value::Number(36.0))]);
    assert!(
        fs::read_to_string(&changes)
            .unwrap()
            .contains("thickness = 36")
    );
    assert!(waiting(&saved, "Default").contains("thickness = 50"));
}

#[test]
fn the_message_lists_and_switches_and_names_what_is_wrong() {
    let saved = default_and_work("profile-message");
    saved.put("profiles/Profile 2.luau", "return {}");
    let mut shell = saved.shell_with_profiles();
    let list = |shell: &mut Shell| shell.message("profile").text;
    assert_eq!(list(&mut shell), "Default (active)\nProfile 2\nWork");
    // As typed, and with spaces, as `tonish msg profile Profile 2` sends it.
    assert_eq!(shell.message("profile work").text, "switched to Work");
    assert_eq!(
        shell.message("profile Profile 2").text,
        "switched to Profile 2"
    );
    assert_eq!(list(&mut shell), "Profile 2 (active)\nDefault\nWork");
    let missing = "error: there is no profile Home; the profiles are Profile 2, Default, Work";
    assert_eq!(shell.message("profile Home").text, missing);
}

#[test]
fn without_a_settings_file_there_are_no_profiles() {
    let mut shell = Shell::default();
    let none = "error: profiles need a settings file";
    assert_eq!(shell.message("profile").text, none);
    assert_eq!(shell.message("profile Work").text, none);
}

/// A profile whose changes are broken still becomes the active one,
/// without them, and they wait in `changes.luau` to be mended.
#[test]
fn a_broken_profile_is_switched_to_without_its_changes() {
    let saved = default_and_work("profile-broken");
    saved.put("profiles/Work.luau", "return { bar = ");
    let mut shell = saved.shell_with_profiles();
    assert_eq!(shell.message("profile Work").text, "switched to Work");
    assert_eq!(looks(&shell), (44.0, 2.0));
    let changes = fs::read_to_string(saved.path().with_file_name(changes::FILE));
    assert_eq!(changes.unwrap(), "return { bar = ");
}

/// New on the settings panel switches to the copy it makes, so that what
/// is changed next is the copy, not the profile copied.
#[test]
fn new_copies_the_active_profile_and_switches_to_it() {
    let saved = default_and_work("profile-new");
    let mut shell = saved.shell_with_profiles();
    shell.respond(settings::Response::Profile(Act::New));
    let list = shell.message("profile").text;
    assert_eq!(list, "Profile 2 (active)\nDefault\nWork");
    assert_eq!(looks(&shell), (50.0, 0.0));
    assert!(waiting(&saved, "Default").contains("thickness = 50"));
}

/// Renamed, the active profile runs `config.luau` again under its new name;
/// deleted, another goes with its file, and the active one stays.
#[test]
fn a_rename_runs_the_settings_again_and_only_another_profile_is_deleted() {
    let saved = default_and_work("profile-rename");
    let mut shell = saved.shell_with_profiles();
    let rename = Act::Rename {
        from: "Default".into(),
        to: "Work".into(),
    };
    shell.respond(settings::Response::Profile(rename));
    assert_eq!(looks(&shell), (50.0, 0.0), "Work is taken");
    shell.respond(settings::Response::Profile(Act::Delete("Work".into())));
    let rename = Act::Rename {
        from: "Default".into(),
        to: "Work".into(),
    };
    shell.respond(settings::Response::Profile(rename));
    assert_eq!(looks(&shell), (50.0, 2.0));
    assert!(shell.to_reshape());
    shell.respond(settings::Response::Profile(Act::Delete("Work".into())));
    assert_eq!(shell.message("profile").text, "Work (active)");
    assert_eq!(looks(&shell), (50.0, 2.0));
}
