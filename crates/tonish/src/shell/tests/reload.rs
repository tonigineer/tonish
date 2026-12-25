use engine::Side;

use super::*;
use crate::icons::symbols::{IconStyle, drawn};
use crate::panel::{Anchor, Panel};

fn dp1_bar(shell: &Shell) -> &Panel {
    &shell.monitor(OutputId(1)).unwrap().screen.panels[0]
}

#[test]
fn a_save_that_moves_the_bar_moves_the_open_card_with_it() {
    let saved = Saved::new("moves", &clock_and(""));
    let mut shell = saved.shell();
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    play(&mut shell, 1.0);
    assert_eq!(card(&shell).1, 44);
    assert!(saved.save(&mut shell, &clock_and("bar = { thickness = 30 }")));
    play(&mut shell, 1.5);
    // Up with the bar's edge, where it was along it.
    assert_eq!(
        (card(&shell).0, card(&shell).1),
        (740, 30),
        "{:?}",
        card(&shell)
    );
}

#[test]
fn a_save_that_moves_the_bar_among_the_surfaces_keeps_the_card_on_it() {
    let saved = Saved::new("rehung", "return { frame = { width = 8 } }");
    let mut shell = saved.shell();
    let before = panel_surface(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(On::Surface(OutputId(1), before), at, Button::Left);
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
    let saved = Saved::new("turned", &clock_and(""));
    let mut shell = saved.shell();
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    play(&mut shell, 1.0);
    let vertical =
        clock_and("bar = { orientation = Orientation.Vertical }, panel = { opens = Opens.Widget }");
    assert!(saved.save(&mut shell, &vertical));
    play(&mut shell, 1.5);
    let p = shell.popup.as_ref().unwrap();
    assert_eq!(p.edge.side, Side::Right);
    assert!(!p.pinned() && !p.closing());
    // Beside the bar's edge at 44, where it was along it.
    assert_eq!((card(&shell).0, card(&shell).1), (44, 44));
}

/// To the top edge, which a panel of a bar down a side opens at as
/// `panel.opens` ships, rather than stay beside the bar, where the next
/// one would not open.
#[test]
fn turned_down_the_side_the_bar_s_card_goes_where_its_panels_open() {
    let saved = Saved::new("turned-auto", &clock_and(""));
    let mut shell = saved.shell();
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    play(&mut shell, 1.0);
    let vertical = clock_and("bar = { orientation = Orientation.Vertical }");
    assert!(saved.save(&mut shell, &vertical));
    play(&mut shell, 1.5);
    let p = shell.popup.as_ref().unwrap();
    assert_eq!(p.edge.side, Side::Below);
    assert!(!p.closing());
    assert_eq!(card(&shell).1, 0);
}

/// The side the open card hangs on its edge, and its box on the monitor.
fn hangs_at(shell: &Shell) -> (Side, (f32, f32, f32, f32)) {
    let p = shell.popup.as_ref().expect("the card stays open");
    assert!(!p.closing());
    (p.edge.side, card_rect(shell))
}

/// Out of the right edge, which it opened from, rather than from the bar,
/// whose edge is the first a card hangs from.
#[test]
fn a_save_leaves_the_open_power_menu_on_the_right_edge() {
    let power = |fields: &str| {
        format!(
            r#"return {{ widgets = {{ right = {{ "power", "clock" }} }},
                power = {{ lock = "true", logout = "true" }}, {fields} }}"#
        )
    };
    let saved = Saved::new("power-menu", &power(""));
    let mut shell = saved.shell();
    assert_eq!(shell.message("power open").text, "ok");
    play(&mut shell, 1.5);
    let before = hangs_at(&shell);
    assert_eq!((before.0, before.1.2), (Side::Left, 1920.0));
    saved.save(&mut shell, &power("font = { size = 14 }"));
    play(&mut shell, 1.5);
    assert_eq!(hangs_at(&shell), before);
}

/// From the monitor's top beside a bar down a side, rather than from that
/// bar's side.
#[test]
fn a_save_leaves_the_open_launcher_where_it_dropped_from() {
    let dropped = |fields: &str| {
        clock_and(&format!(
            "bar = {{ orientation = Orientation.Vertical }},
            launcher = {{ position = {{ vertical = Position.Top }} }}, {fields}"
        ))
    };
    let saved = Saved::new("launcher-dropped", &dropped(""));
    let mut shell = saved.shell();
    assert_eq!(shell.message("launcher open").text, "ok");
    play(&mut shell, 1.5);
    let before = hangs_at(&shell);
    assert_eq!((before.0, before.1.1), (Side::Below, 0.0));
    saved.save(&mut shell, &dropped("font = { size = 14 }"));
    play(&mut shell, 1.5);
    let after = hangs_at(&shell);
    assert_eq!((after.0, after.1.1), (Side::Below, 0.0));
}

/// Free of every edge, where a launcher in the monitor's middle opens.
#[test]
fn a_save_leaves_the_open_launcher_in_the_middle() {
    let middle = |fields: &str| {
        clock_and(&format!(
            "launcher = {{ position = {{ horizontal = Position.Center }} }}, {fields}"
        ))
    };
    let saved = Saved::new("launcher-middle", &middle(""));
    let mut shell = saved.shell();
    assert_eq!(shell.message("launcher open").text, "ok");
    play(&mut shell, 1.5);
    let before = hangs_at(&shell);
    saved.save(&mut shell, &middle("font = { size = 14 }"));
    play(&mut shell, 1.5);
    assert_eq!(hangs_at(&shell), before);
}

/// A tray icon's menu belongs to its icon, wherever `panel.opens` has the
/// widgets' panels open.
#[test]
fn a_save_leaves_an_open_tray_menu_under_its_icon() {
    let tray =
        |fields: &str| format!(r#"return {{ widgets = {{ right = {{ "tray" }} }}, {fields} }}"#);
    crate::widgets::tray::stand_in(&["Chat"]);
    let saved = Saved::new("tray-menu", &tray(""));
    let mut shell = saved.shell();
    let on = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, crate::widgets::tray::NAME);
    shell.pressed(on, at, Button::Right);
    shell.released(on, at, Button::Right);
    assert!(shell.shows(Content::Widget(crate::widgets::tray::NAME)));
    play(&mut shell, 1.5);
    let before = hangs_at(&shell);
    assert_eq!(before.0, Side::Below);
    saved.save(&mut shell, &tray("panel = { opens = Opens.Right }"));
    play(&mut shell, 1.5);
    assert_eq!(hangs_at(&shell), before);
}

/// In the top corner away from a bar down the left, where `panel.opens`
/// had the apps under the chevron open, rather than beside the tray.
#[test]
fn a_save_leaves_the_open_overflow_where_panel_opens_put_it() {
    let tray = |fields: &str| {
        format!(
            r#"return {{ widgets = {{ right = {{ "tray" }} }},
                bar = {{ orientation = Orientation.Vertical }},
                tray = {{ overflow = {{ apps = {{ "Chat" }} }} }}, {fields} }}"#
        )
    };
    crate::widgets::tray::stand_in(&["Chat"]);
    let saved = Saved::new("tray-overflow", &tray(""));
    let mut shell = saved.shell();
    // "Chat" under it, the chevron is all of the tray.
    click_on_bar(&mut shell, crate::widgets::tray::NAME);
    assert!(shell.shows(Content::Widget(crate::widgets::tray::NAME)));
    play(&mut shell, 1.5);
    let before = hangs_at(&shell);
    assert_eq!(
        (before.0, before.1.1, before.1.2),
        (Side::Below, 0.0, 1920.0)
    );
    saved.save(&mut shell, &tray("font = { size = 14 }"));
    play(&mut shell, 1.5);
    let after = hangs_at(&shell);
    assert_eq!((after.0, after.1.1, after.1.2), (Side::Below, 0.0, 1920.0));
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

/// The settings, open in their window, with the capsules' toggle shown.
#[test]
fn a_toggle_on_the_settings_applies_at_once_and_is_kept() {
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
    let size = window_size(&shell);
    let window = window_box(size);
    // Drawn on its part first, which measures what each row says in the
    // font, and moves the rows below to make room for the lines.
    shell.settings.toggle_on("widgets.capsule.show", window);
    draw_window(&mut shell, size);
    let toggle = shell.settings.toggle_on("widgets.capsule.show", window);
    assert!(!capsules(&shell));
    shell.pressed(WINDOW, toggle, Button::Left);
    let changes = saved.path().with_file_name(changes::FILE);
    let kept = fs::read_to_string(&changes);
    // The write comes back as a change of the file, which changes nothing.
    let again = shell.changed(&changes);
    assert!(capsules(&shell));
    assert!(kept.unwrap().contains("show = true"));
    assert!(!again);
    // The arrow before it, in its group's inset, drops it again.
    let arrow = shell.settings.unset_on("widgets.capsule.show", window);
    shell.pressed(WINDOW, arrow, Button::Left);
    assert!(!capsules(&shell));
}

#[test]
fn the_changes_the_settings_made_are_read_with_the_settings() {
    let saved = Saved::new("changes", config::DEFAULT);
    let changes = "return { bar = { thickness = 50 } }";
    fs::write(saved.path().with_file_name(changes::FILE), changes).unwrap();
    let shell = saved.shell();
    assert_eq!(dp1_bar(&shell).thickness, 50.0);
}

/// A `changes.luau` written before `hover.form` keeps its choice, its
/// `detail` over the older `layout` where it names both, and the next
/// write of the settings' changes leaves the old names out.
#[test]
fn setting_the_form_removes_its_old_names() {
    let saved = Saved::new("form", config::DEFAULT);
    let changes = saved.path().with_file_name(changes::FILE);
    let old = "return { hover = { detail = \"simple\", layout = \"column\" } }";
    fs::write(&changes, old).unwrap();
    let mut shell = saved.shell();
    let form = |shell: &Shell| shell.monitor(OutputId(1)).unwrap().config.hover.form;
    assert_eq!(form(&shell), config::HoverForm::Line);
    let pictures = changes::Value::Text("pictures".into());
    shell.set(vec![("hover.form", pictures)]);
    assert_eq!(form(&shell), config::HoverForm::Pictures);
    let kept = fs::read_to_string(&changes).unwrap();
    assert!(kept.contains("form = \"pictures\""), "{kept}");
    assert!(
        !kept.contains("detail") && !kept.contains("layout"),
        "{kept}"
    );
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

/// The system's figures on the bar, whose icons a new style draws again.
#[test]
fn a_new_icon_style_draws_the_bar_again_in_it() {
    let text = |style: &str| {
        format!(
            r#"return {{ widgets = {{ left = {{ "system" }} }}, icons = {{ style = IconStyle.{style} }} }}"#
        )
    };
    let saved = Saved::new("icon-style", &text("Line"));
    let mut shell = saved.shell();
    let styles = |shell: &mut Shell| {
        let on = panel_on(shell);
        let (_, icons) = drawn(|| paint(shell, on));
        assert!(!icons.is_empty());
        icons.into_iter().map(|d| d.style).collect::<Vec<_>>()
    };
    assert!(styles(&mut shell).iter().all(|&s| s == IconStyle::Line));
    assert!(saved.save(&mut shell, &text("Glow")));
    assert_eq!(shell.to_redraw(), Redraw::Everything);
    assert!(styles(&mut shell).iter().all(|&s| s == IconStyle::Glow));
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

/// Every surface of every monitor drawn once, as the engine draws them
/// after a change, which asks for the faces they show.
fn draw_all(shell: &mut Shell) {
    let outputs: Vec<_> = (shell.monitors.values().map(|m| m.output.clone())).collect();
    for out in outputs {
        for (si, spec) in shell.surfaces(&out).iter().enumerate() {
            let size = match spec.size {
                (0, h) => (out.size.0, h as f32),
                (w, 0) => (w as f32, out.size.1),
                (w, h) => (w as f32, h as f32),
            };
            let mut scene = Scene::new();
            let mut paint = Paint {
                scene: &mut scene,
                size,
                scale: 1.0,
                time: Instant::now(),
            };
            shell.draw(out.id, SurfaceId(si), &mut paint);
        }
    }
}

fn holds(shell: &Shell, family: &str) -> bool {
    shell.fonts.holds(&crate::fonts::pattern(family, 400))
}

/// Set, then replaced: the first family's faces stay through the change
/// that replaced them, and go at the one after.
#[test]
fn a_family_replaced_on_the_settings_lets_its_faces_go_at_the_next_change() {
    let Some([_, first, second]) = crate::fonts::families_apart() else {
        return;
    };
    let font = |family: &str, size| {
        format!(r#"return {{ font = {{ family = "{family}", size = {size} }} }}"#)
    };
    let saved = Saved::new("replaced", &font(&first, 13));
    let mut shell = saved.shell();
    draw_all(&mut shell);
    assert!(saved.save(&mut shell, &font(&second, 13)));
    draw_all(&mut shell);
    assert!(holds(&shell, &first) && holds(&shell, &second));
    assert!(saved.save(&mut shell, &font(&second, 14)));
    draw_all(&mut shell);
    assert!(!holds(&shell, &first) && holds(&shell, &second));
}

/// DP-2's settings name a family of their own, which DP-1's bar never
/// asks for: changes keep it, since DP-2's screen asks for it.
#[test]
fn a_face_of_the_second_monitor_s_bar_outlasts_a_change() {
    let Some([_, family]) = crate::fonts::families_apart() else {
        return;
    };
    let text = |size| {
        format!(
            r#"return {{ font = {{ size = {size}, family = if monitor.name == "DP-2" then "{family}" else "sans-serif" }} }}"#
        )
    };
    let saved = Saved::new("second", &text(13));
    let mut shell = saved.shell();
    shell.surfaces(&output(2, "DP-2"));
    draw_all(&mut shell);
    for size in [14, 15, 16] {
        assert!(saved.save(&mut shell, &text(size)));
        assert!(holds(&shell, &family), "at the change to {size}");
        draw_all(&mut shell);
    }
}

#[test]
fn holding_skips_a_monitor_that_is_gone() {
    let mut shell = shell_on_dp1(&clock_and(""));
    shell.surfaces(&output(2, "DP-2"));
    let holding = |shell: &Shell| shell.holding("clock").map(|m| m.output.id);
    assert_eq!(holding(&shell), Some(OutputId(1)));
    shell.output_removed(OutputId(1));
    assert_eq!(holding(&shell), Some(OutputId(2)));
    shell.output_removed(OutputId(2));
    assert_eq!(holding(&shell), None);
    assert!(shell.monitors.is_empty());
}
