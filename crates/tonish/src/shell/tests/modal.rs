//! The settings, over the whole monitor.

use engine::Key;

use super::*;

/// The settings' sheet where it rests, unrounded.
fn sheet(shell: &Shell) -> [renderer::Point; 2] {
    shell.popup.as_ref().unwrap().rect()
}

/// Whatever the bar and the frame leave, edge to edge, with no grip to pull
/// them by.
#[test]
fn the_settings_cover_the_whole_monitor() {
    for text in [
        SHIPPED,
        "return { bar = { orientation = Orientation.Vertical } }",
        "return { frame = { width = 8 } }",
    ] {
        let mut shell = shell_on_dp1(text);
        let on = panel_on(&mut shell);
        shell.pressed(on, (20.0, 20.0), Button::Right);
        play(&mut shell, 1.0);
        let p = shell.popup.as_ref().unwrap();
        assert!(p.is_modal() && !p.closing(), "{text}");
        let [a, b] = sheet(&shell);
        assert_eq!(
            [a, b],
            [
                renderer::Point::new(0.0, 0.0),
                renderer::Point::new(1920.0, 1080.0)
            ],
            "{text}"
        );
        let grip = ((a.x + b.x) / 2.0, a.y + 9.0);
        assert!(p.out() && p.bar().is_none() && !p.on_grip(grip), "{text}");
    }
}

/// On the bar's place too, even on the clock's, alone in its middle, whose
/// panel the press would open without them: only the ×, Escape and a click
/// on another monitor close them.
#[test]
fn a_press_anywhere_on_the_monitor_keeps_the_settings_open() {
    let mut shell = shell_on_dp1(&clock_and(""));
    shell.pressed(bar(), (800.0, 20.0), Button::Right);
    play(&mut shell, 1.5);
    let at = clock(&mut shell);
    for at in [(100.0, 600.0), at, (1900.0, 1060.0)] {
        shell.pressed(POPUP, at, Button::Left);
        shell.released(POPUP, at, Button::Left);
        play(&mut shell, 0.2);
        assert!(!folding(&shell), "a press at {at:?}");
        assert_eq!(shell.content, Content::Settings);
    }
}

/// They take the keyboard at once, and a click on another monitor, which
/// ends the grab, closes them.
#[test]
fn the_settings_hold_the_grab_when_a_press_opened_them() {
    let mut shell = settings_opening(800.0);
    let spec = shell.popup().unwrap();
    assert!(spec.grab && !spec.on_demand && shell.popup_grab());
    assert_eq!(spec.input, vec![(0, 0, 1920, 1080)]);
    shell.popup_dismissed();
    assert!(folding(&shell));
}

/// Taking the pointer over the whole monitor, they have it wherever it
/// goes there, and wait to be closed rather than close after a while.
#[test]
fn the_settings_stay_after_the_pointer_leaves_them() {
    let mut shell = shell_on_dp1("return { panel = { close_after = 100 } }");
    shell.pressed(bar(), (800.0, 20.0), Button::Right);
    play(&mut shell, 0.5);
    shell.moved(POPUP, (100.0, 600.0));
    shell.left(POPUP);
    std::thread::sleep(std::time::Duration::from_millis(150));
    shell.to_redraw();
    assert!(!shell.popup.as_ref().unwrap().closing());
}

/// Neither as they open nor as they close, which would read as a bounce.
#[test]
fn the_settings_never_grow_past_their_size_as_they_open() {
    let mut shell = settings_opening(800.0);
    let start = Instant::now();
    let mut grown = Vec::new();
    for i in 0..=120 {
        if i == 60 {
            shell.key(Key::Escape);
        }
        let Some(spec) = shell.popup() else {
            break;
        };
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (spec.size.0 as f32, spec.size.1 as f32),
            scale: 1.0,
            time: start + std::time::Duration::from_secs_f32(i as f32 / 60.0),
        };
        shell.draw_popup(OutputId(1), &mut paint);
        if let Some(p) = &shell.popup {
            grown.push(p.pose().grow);
        }
    }
    assert!(
        grown.iter().all(|g| (-1e-4..=1.0 + 1e-4).contains(g)),
        "{grown:?}"
    );
    assert!(grown[59] > 0.99, "open within a second: {grown:?}");
}

#[test]
fn on_a_narrow_monitor_the_settings_keep_one_column() {
    let mut shell = Shell::new(SHIPPED.into());
    let upright = engine::Output {
        size: (1080.0, 1920.0),
        ..output(1, "DP-1")
    };
    shell.surfaces(&upright);
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    let [a, b] = sheet(&shell);
    assert_eq!(shell.settings.columns_on((b.x - a.x, b.y - a.y)), 1);
    let mut wide = settings_opened(800.0);
    let [a, b] = sheet(&wide);
    assert_eq!(wide.settings.columns_on((b.x - a.x, b.y - a.y)), 2);
    wide.key(Key::Escape);
}

/// The clock's panel pinned to the frame's side, from 8 to 288 across and
/// from 500 down, with the settings open over it.
fn over_a_pinned_panel() -> Shell {
    let mut shell = shell_on_dp1("return { frame = { width = 8 } }");
    let on = panel_on(&mut shell);
    let at = clock(&mut shell);
    shell.pressed(on, at, Button::Left);
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    pin(&mut shell, grip);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    shell.pressed(on, (800.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    shell
}

/// A press on the pinned panel's place lands on the settings over it, and
/// the panel stays as it was.
#[test]
fn while_the_settings_are_open_no_other_card_takes_a_press() {
    let mut shell = over_a_pinned_panel();
    let pinned = shell.others[0].card.rect();
    shell.pressed(POPUP, (100.0, 700.0), Button::Left);
    shell.released(POPUP, (100.0, 700.0), Button::Left);
    play(&mut shell, 0.2);
    assert_eq!(shell.content, Content::Settings);
    assert!(!shell.popup.as_ref().unwrap().closing());
    let others = &shell.others;
    assert!(others.len() == 1 && !others[0].card.closing() && others[0].card.rect() == pinned);
}

#[test]
fn a_card_pinned_before_the_settings_opened_stays_after_they_close() {
    let mut shell = over_a_pinned_panel();
    let pinned = shell.others[0].card.rect();
    shell.key(Key::Escape);
    play(&mut shell, 2.0);
    assert!(!shell.shows(Content::Settings));
    let clock = (shell.others.iter().map(|o| &o.card))
        .chain(&shell.popup)
        .find(|p| !p.closing())
        .unwrap();
    assert!(
        clock.pinned() && clock.rect() == pinned,
        "{:?}",
        clock.rect()
    );
}

/// The settings opened in the middle of the bar, the clock's format's
/// field shown, which a press types into. Escape leaves the field, and then
/// the settings.
#[test]
fn while_a_field_is_typed_into_it_takes_the_keys_escape_too() {
    let mut shell = settings_opened(800.0);
    let at = shell.settings.field_on("clock.format", sheet(&shell));
    shell.pressed(POPUP, at, Button::Left);
    assert!(shell.settings.editing());
    shell.key(Key::Escape);
    assert!(!shell.settings.editing());
    assert!(!shell.popup.as_ref().unwrap().closing());
    shell.key(Key::Escape);
    assert!(shell.popup.as_ref().unwrap().closing());
}

/// The list of fonts open, and the pointer on a family the settings don't
/// use: its line's face loads on a thread, with the loop at rest, and they
/// draw again once it has arrived.
#[test]
fn a_preview_arriving_draws_the_settings_again() {
    let Some([_, family]) = crate::fonts::families_apart() else {
        return;
    };
    let Some(i) = crate::fonts::families().iter().position(|f| *f == family) else {
        return;
    };
    let mut shell = settings_opened(800.0);
    let at = shell.settings.font_button_on("font.family", sheet(&shell));
    shell.pressed(POPUP, at, Button::Left);
    play(&mut shell, 0.1);
    let at = shell.settings.font_item_on(i, sheet(&shell));
    shell.moved(POPUP, at);
    // The redraw the move asks for, before the frame that asks for the
    // face, which may arrive at once.
    shell.to_redraw();
    paint(&mut shell, POPUP);
    let drawn = || matches!(shell.to_redraw(), Redraw::Surfaces(ons) if ons.contains(&POPUP));
    assert!(crate::testing::until(drawn), "never drawn again");
    assert_eq!(shell.fonts.preview(&family, 400), Some(family.as_str()));
}

/// They show what a setting does in an animation, which keeps them
/// drawing, at most at 60 frames a second, until they close.
#[test]
fn the_settings_run_the_motions_animation_while_in_sight() {
    let mut shell = settings_opening(800.0);
    play(&mut shell, 2.0);
    // Its sections folded, nothing runs.
    assert!(!shell.animating(POPUP));
    let [a, b] = sheet(&shell);
    shell
        .settings
        .show("animation.wobble.amount", (b.x - a.x, b.y - a.y));
    play(&mut shell, 1.0);
    assert!(shell.animating(POPUP));
    assert_eq!(shell.max_fps(POPUP), Some(DEMO_FPS));
    shell.key(Key::Escape);
    play(&mut shell, 3.0);
    assert!(!shell.animating(POPUP));
    assert_eq!(shell.max_fps(POPUP), None);
}
