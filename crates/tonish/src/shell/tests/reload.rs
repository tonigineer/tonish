use engine::{Scroll, Side};

use super::*;
use crate::panel::{Anchor, Panel};

fn dp1_bar(shell: &Shell) -> &Panel {
    &shell.monitor(OutputId(1)).unwrap().screen.panels[0]
}

#[test]
fn a_save_that_moves_the_bar_moves_the_open_card_with_it() {
    let saved = Saved::new("moves", config::DEFAULT);
    let mut shell = saved.shell();
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    assert_eq!(card(&shell).1, 44);
    assert!(saved.save(&mut shell, "return { bar = { thickness = 30 } }"));
    play(&mut shell, 1.5);
    // Up with the bar's edge, where it was along it.
    assert_eq!(
        (card(&shell).0, card(&shell).1),
        (120, 30),
        "{:?}",
        card(&shell)
    );
}

#[test]
fn a_save_that_moves_the_bar_among_the_surfaces_keeps_the_card_on_it() {
    let saved = Saved::new("rehung", "return { frame = { width = 8 } }");
    let mut shell = saved.shell();
    let before = panel_surface(&mut shell);
    shell.pressed(
        On::Surface(OutputId(1), before),
        (960.0, 20.0),
        Button::Right,
    );
    play(&mut shell, 1.0);
    // A gap puts one more of the frame's tiles before the bar.
    let gap = "return { frame = { width = 8 }, bar = { gap = 6 } }";
    assert!(saved.save(&mut shell, gap));
    let now = panel_surface(&mut shell);
    assert_ne!(now, before);
    let spec = shell.popup().expect("the card stays open");
    assert_eq!(spec.parent, (OutputId(1), now));
}

#[test]
fn turned_down_the_side_the_bar_keeps_its_card() {
    let saved = Saved::new("turned", config::DEFAULT);
    let mut shell = saved.shell();
    shell.pressed(bar(), (960.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    let vertical = "return { bar = { orientation = Orientation.Vertical } }";
    assert!(saved.save(&mut shell, vertical));
    play(&mut shell, 1.5);
    let p = shell.popup.as_ref().unwrap();
    assert_eq!(p.edge.side, Side::Right);
    assert!(!p.pinned() && !p.closing());
    // Beside the bar's edge at 44, where it was along it.
    assert_eq!((card(&shell).0, card(&shell).1), (44, 44));
}

#[test]
fn only_a_shell_read_from_a_file_watches_it() {
    // Every shell follows the desktop: its light or dark, and its palettes.
    let desktop: Vec<PathBuf> = (schemes::dconf().into_iter())
        .chain(schemes::files())
        .collect();
    assert_eq!(Shell::default().watched(), desktop);
    let saved = Saved::new("watched", config::DEFAULT);
    let watched = Shell::read(saved.path().to_path_buf()).unwrap().watched();
    let changes = saved.path().with_file_name(changes::FILE);
    assert_eq!(watched[..2], [saved.path().to_path_buf(), changes]);
    assert_eq!(watched[2..], desktop);
}

/// Told the program it runs from, as `main` tells it, the shell watches it
/// too, and a change to it waits for the program to stay as it is rather
/// than reloading anything.
#[test]
fn a_shell_told_its_program_watches_it_for_a_new_build() {
    let saved = Saved::new("rebuild", config::DEFAULT);
    let mut shell = saved.shell();
    let program = saved.path().with_file_name("tonish");
    fs::write(&program, "new").unwrap();
    shell.restart_on_rebuild(program.clone());
    assert!(shell.watched().contains(&program));
    let changed = Instant::now();
    assert!(!shell.changed(&program), "nothing to lay out again");
    let soon = changed + std::time::Duration::from_secs(1);
    assert!(
        shell.wake().is_some_and(|w| w <= soon),
        "it looks again soon"
    );
    assert!(!shell.to_quit(), "not before it has stayed as it is");
}

/// The settings panel, opened in the middle of the bar, its card from
/// 680, 44: its sidebar's second page, Bar, its first section unfolded and
/// scrolled down 200 pixels, and in it the capsules' toggle.
#[test]
fn a_toggle_on_the_settings_panel_applies_at_once_and_is_kept() {
    let saved = Saved::new("panel", config::DEFAULT);
    let mut shell = saved.shell();
    let capsules = |shell: &Shell| {
        shell
            .monitor(OutputId(1))
            .unwrap()
            .config
            .widgets
            .capsule
            .show
    };
    shell.pressed(bar(), (960.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    shell.pressed(On::Popup, (680.0 + 80.0, 44.0 + 108.0), Button::Left);
    shell.pressed(On::Popup, (680.0 + 353.0, 44.0 + 116.0), Button::Left);
    shell.scrolled(
        On::Popup,
        (680.0 + 353.0, 44.0 + 200.0),
        Scroll::Pixels(200.0),
    );
    play(&mut shell, 1.0);
    assert!(!capsules(&shell));
    shell.pressed(On::Popup, (680.0 + 514.0, 44.0 + 263.0), Button::Left);
    let changes = saved.path().with_file_name(changes::FILE);
    let kept = fs::read_to_string(&changes);
    // The write comes back as a change of the file, which changes nothing.
    let again = shell.changed(&changes);
    assert!(capsules(&shell));
    assert!(kept.unwrap().contains("show = true"));
    assert!(!again);
    // The dot before it, in its group's inset, drops it again.
    shell.pressed(On::Popup, (680.0 + 175.0, 44.0 + 263.0), Button::Left);
    assert!(!capsules(&shell));
}

#[test]
fn the_settings_panel_s_changes_are_read_with_the_settings() {
    let saved = Saved::new("changes", config::DEFAULT);
    let changes = "return { bar = { thickness = 50 } }";
    fs::write(saved.path().with_file_name(changes::FILE), changes).unwrap();
    let shell = saved.shell();
    assert_eq!(dp1_bar(&shell).thickness, 50.0);
}

#[test]
fn an_edit_reshapes_the_panels() {
    let saved = Saved::new("edit", config::DEFAULT);
    let mut shell = saved.shell();
    let vertical = r#"return { bar = { orientation = "vertical", thickness = 30 } }"#;
    assert!(saved.save(&mut shell, vertical));
    let panel = dp1_bar(&shell);
    assert_eq!((panel.anchor, panel.thickness), (Anchor::Left, 30.0));
}

#[test]
fn an_edit_that_keeps_the_panels_size_still_draws_them_again() {
    let saved = Saved::new("radius", config::DEFAULT);
    let mut shell = saved.shell();
    assert!(saved.save(&mut shell, "return { bar = { radius = 10 } }"));
    assert_eq!(shell.to_redraw(), Redraw::Everything);
}

#[test]
fn a_save_that_changes_nothing_does_not_reshape() {
    let saved = Saved::new("same", config::DEFAULT);
    let mut shell = saved.shell();
    assert!(!shell.changed(saved.path()));
}

#[test]
fn a_broken_edit_keeps_the_settings_from_before() {
    let saved = Saved::new("broken", config::DEFAULT);
    let mut shell = saved.shell();
    let broken = r#"return { bar = { orientation = "vertical", thickness = 0 } }"#;
    assert!(!saved.save(&mut shell, broken));
    assert_eq!(dp1_bar(&shell).anchor, Anchor::Top);
}

#[test]
fn an_edit_that_fails_for_one_monitor_applies_to_none() {
    let saved = Saved::new("one-fails", config::DEFAULT);
    let mut shell = saved.shell();
    shell.surfaces(&output(2, "HDMI-A-1"));
    let text = r#"if monitor.name == "HDMI-A-1" then error("not here") end
        return { bar = { thickness = 30 } }"#;
    assert!(!saved.save(&mut shell, text));
    assert_eq!(dp1_bar(&shell).thickness, 44.0);
}

#[test]
fn hud_show_false_leaves_out_the_figures() {
    assert!(figures(&mut shell_on_dp1(SHIPPED)));
    assert!(!figures(&mut shell_on_dp1(
        "return { hud = { show = false } }"
    )));
}
