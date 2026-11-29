//! The settings' window: what opens and closes it, the monitor whose
//! settings it shows, and the events on it.

use std::time::Duration;

use engine::{Cursor, Key, Scroll};

use super::*;
use crate::about::{self, Figures};
use crate::widgets::graph::SLIDE_EVERY;
use crate::widgets::launcher;

/// DP-1 with the shipped font, and DP-3 with one twice as large, which the
/// settings grow with: in a window 1400 wide, two columns of groups on
/// DP-1 and one on DP-3.
const TWO_FONTS: &str = "return { font = { size = if monitor.name == \"DP-3\" then 26 else 13 } }";
const BETWEEN: (f32, f32) = (1400.0, 900.0);

fn on_two_monitors() -> Shell {
    let mut shell = Shell::new(TWO_FONTS.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell
}

/// How many columns the groups fill in the window drawn [`BETWEEN`] large.
fn columns(shell: &mut Shell) -> usize {
    draw_window(shell, BETWEEN);
    shell.settings.columns_on(BETWEEN)
}

/// The samples a graph of the About area opens on: a minute's, two a
/// second.
const MINUTE: usize = 120;

/// The settings on their About area, its graphs in sight and drawn, in a
/// window of the size it asks for; and the middle of each graph on it, of
/// the frames a second and of the frame time.
fn about_opened() -> (Shell, [(f32, f32); 2]) {
    let mut shell = settings_opened(800.0);
    let size = window_size(&shell);
    let graphs = [0, 1].map(|i| shell.settings.plot_on(i, window_box(size)));
    draw_window(&mut shell, size);
    (shell, graphs)
}

#[test]
fn a_right_click_on_the_bar_opens_the_settings_window() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.window(), None);
    shell.pressed(bar(), (800.0, 20.0), Button::Right);
    let spec = shell.window().expect("a window");
    // The class compositors' rules name, behind the engine's prefix.
    assert_eq!(
        (spec.name, spec.title.as_str()),
        ("settings", "tonish settings")
    );
    assert!(spec.least.0 <= spec.size.0 && spec.least.1 <= spec.size.1);
    assert!(shell.popup().is_none(), "no card holds them");
    // Open already, it stays as it is: only the compositor can bring a
    // window to the front.
    shell.pressed(bar(), (300.0, 20.0), Button::Right);
    assert_eq!(shell.window(), Some(spec));
    // The left button on the bar's empty part opens nothing.
    let mut shell = shell_on_dp1(SHIPPED);
    shell.pressed(bar(), (800.0, 20.0), Button::Left);
    assert_eq!(shell.window(), None);
}

/// As any click on the bar elsewhere folds it, and leaves a pinned one
/// where it is, through the settings' opening and closing.
#[test]
fn the_right_click_folds_a_loose_panel_and_leaves_a_pinned_one() {
    let mut shell = panel_opened();
    shell.pressed(bar(), (300.0, 20.0), Button::Right);
    assert!(folding(&shell));
    assert!(shell.window().is_some());
    let (mut shell, bar) = pinned("clock");
    let at = shell.popup.as_ref().unwrap().rect();
    shell.pressed(bar, (800.0, 20.0), Button::Right);
    assert!(shell.window().is_some());
    shell.window_closed();
    play(&mut shell, 1.0);
    let clock = shell.popup.as_ref().unwrap();
    assert!(clock.pinned() && !clock.closing() && clock.rect() == at);
}

#[test]
fn the_settings_message_opens_closes_and_tells() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("settings").text, "closed");
    assert_eq!(shell.message("settings show").text, "closed");
    assert_eq!(shell.message("settings open").text, "ok");
    assert!(shell.window().is_some());
    assert_eq!(shell.message("settings").text, "open");
    assert_eq!(shell.message("settings open").text, "ok");
    assert!(shell.window().is_some(), "open already, they stay");
    assert_eq!(shell.message("settings toggle").text, "closed");
    assert_eq!(shell.window(), None);
    assert_eq!(shell.message("settings toggle").text, "opened");
    assert!(shell.window().is_some());
    assert_eq!(shell.message("settings close").text, "ok");
    assert_eq!(shell.window(), None);
    assert_eq!(shell.message("settings close").text, "ok");
}

/// As at a click on its title bar's button, or the compositor's key that
/// closes a window, with a field typed into in it.
#[test]
fn the_window_s_close_closes_the_settings() {
    let mut shell = settings_opened(800.0);
    let window = window_box(window_size(&shell));
    let at = shell.settings.field_on("clock.format", window);
    shell.pressed(WINDOW, at, Button::Left);
    assert!(shell.settings.editing());
    shell.window_closed();
    assert_eq!(shell.window(), None);
    assert!(!shell.settings.editing(), "what was open in them goes too");
    assert!(!shell.animating(WINDOW));
    // Told of a window that is closed already, as of one that could not
    // open, the shell stays as it is.
    shell.window_closed();
    assert_eq!(shell.window(), None);
}

/// The clock's format's field, which a press types into. Escape leaves the
/// field, and then does nothing: a window is no dialog.
#[test]
fn escape_leaves_a_field_and_then_does_nothing() {
    let mut shell = settings_opened(800.0);
    let window = window_box(window_size(&shell));
    let at = shell.settings.field_on("clock.format", window);
    shell.pressed(WINDOW, at, Button::Left);
    assert!(shell.settings.editing());
    shell.key(WINDOW, Key::Escape);
    assert!(!shell.settings.editing());
    assert!(shell.window().is_some());
    shell.to_redraw();
    shell.key(WINDOW, Key::Escape);
    assert!(shell.window().is_some());
    assert_eq!(shell.to_redraw(), Redraw::Nothing);
}

/// With the launcher open beside the settings and a field typed into in
/// them, a key is whichever's the compositor gave the keyboard.
#[test]
fn a_key_goes_to_the_window_or_to_the_launcher_whichever_has_the_keyboard() {
    let mut shell = shell_on_dp1("return { widgets = { left = { \"launcher\", \"os\" } } }");
    shell.message("settings open");
    let size = window_size(&shell);
    draw_window(&mut shell, size);
    let at = (shell.settings).field_on("launcher.placeholder", window_box(size));
    shell.pressed(WINDOW, at, Button::Left);
    assert!(shell.settings.editing());
    assert_eq!(shell.message("launcher open").text, "ok");
    shell.key(WINDOW, Key::Char('w'));
    assert_eq!(
        shell.message("launcher").text,
        "open",
        "nothing typed into it"
    );
    shell.key(POPUP, Key::Char('p'));
    assert_eq!(shell.message("launcher").text, "p");
    // Escape on the launcher closes it and leaves the field.
    shell.key(POPUP, Key::Escape);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert!(shell.settings.editing() && shell.window().is_some());
    // And on the window leaves the field, and no card.
    shell.message("launcher open");
    shell.key(WINDOW, Key::Escape);
    assert!(!shell.settings.editing());
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    shell.message("launcher close");
}

/// The capsules' toggle, in a window drawn larger than it opened: a press
/// lands on the settings as they were last drawn.
#[test]
fn a_press_in_the_window_reaches_the_settings() {
    let saved = Saved::new("window-press", config::DEFAULT);
    let mut shell = saved.shell();
    let capsules = |shell: &Shell| {
        let config = &shell.monitor(OutputId(1)).unwrap().config;
        config.widgets.capsule.show
    };
    shell.pressed(bar(), (960.0, 20.0), Button::Right);
    let large = (1600.0, 900.0);
    // Drawn on its part first, which measures what each row says in the
    // font, and moves the rows below to make room for the lines.
    shell.settings.show("widgets.capsule.show", large);
    draw_window(&mut shell, large);
    let window = window_box(large);
    let toggle = (shell.settings).toggle_on("widgets.capsule.show", window);
    assert_eq!(shell.cursor(WINDOW, toggle), Cursor::Pointer);
    assert_eq!(shell.cursor(WINDOW, (toggle.0, 5.0)), Cursor::Default);
    for other in [Button::Right, Button::Middle] {
        shell.pressed(WINDOW, toggle, other);
        assert!(!capsules(&shell), "{other:?}");
    }
    shell.to_redraw();
    shell.pressed(WINDOW, toggle, Button::Left);
    assert!(capsules(&shell));
    assert!(redraws(&mut shell, WINDOW), "the toggle shows on");
    // The pointer on it lights it, and leaving puts it out again.
    assert!(!redraws(&mut shell, WINDOW));
    shell.left(WINDOW);
    shell.to_redraw();
    shell.moved(WINDOW, toggle);
    assert!(redraws(&mut shell, WINDOW));
    shell.moved(WINDOW, (toggle.0 + 1.0, toggle.1));
    assert!(!redraws(&mut shell, WINDOW), "nothing new lights");
    shell.left(WINDOW);
    assert!(redraws(&mut shell, WINDOW));
}

#[test]
fn the_wheel_over_the_window_scrolls_the_part_it_shows() {
    let mut shell = settings_opened(800.0);
    let size = window_size(&shell);
    shell.settings.show("launcher.width", size);
    draw_window(&mut shell, size);
    shell.to_redraw();
    let over = (size.0 / 2.0 + 100.0, size.1 / 2.0);
    shell.scrolled(WINDOW, over, Scroll::Steps(1.0), None);
    assert!(redraws(&mut shell, WINDOW));
    // It eases there, a frame at a time.
    assert!(shell.animating(WINDOW));
    shell.scrolled(WINDOW, over, Scroll::Pixels(-10_000.0), None);
    assert!(!shell.animating(WINDOW), "at its top, at once");
}

/// As on a widget's panel. The wheel alone scrolls the part, over a graph
/// as anywhere on the window.
#[test]
fn shift_and_the_wheel_over_a_plot_zoom_it_and_the_wheel_alone_scrolls() {
    let (mut shell, [fps, _]) = about_opened();
    assert!(!shell.animating(WINDOW), "at rest");
    shell.scrolled(WINDOW, fps, Scroll::Steps(-1.0), Some(true));
    assert!(shell.animating(WINDOW), "its springs on their way");
    assert_eq!(shell.settings.plot_span(0).0, 89, "a notch in");
    assert_eq!(shell.settings.plot_span(1).0, MINUTE, "the other as it was");
    // A touchpad's fingers zoom as notches do.
    shell.scrolled(WINDOW, fps, Scroll::Pixels(40.0), Some(true));
    assert_eq!(shell.settings.plot_span(0).0, MINUTE, "a notch out again");
    assert!(!shell.animating(WINDOW));
    shell.scrolled(WINDOW, fps, Scroll::Steps(-1.0), Some(false));
    assert_eq!(shell.settings.plot_span(0).0, MINUTE, "not zoomed");
    assert!(shell.animating(WINDOW), "the part eases up instead");
}

/// As in a window that doesn't have the keyboard. Beside the graphs, that
/// wheel scrolls.
#[test]
fn where_shift_cannot_be_known_the_wheel_over_a_plot_zooms() {
    let (mut shell, [_, time]) = about_opened();
    shell.scrolled(WINDOW, time, Scroll::Steps(-1.0), None);
    assert!(shell.animating(WINDOW));
    assert_eq!(shell.settings.plot_span(1).0, 89);
    let (mut shell, [_, time]) = about_opened();
    shell.scrolled(WINDOW, (time.0, 30.0), Scroll::Steps(-1.0), None);
    assert_eq!(shell.settings.plot_span(1).0, MINUTE, "over the title");
}

/// Until its springs rest, and no longer, as the frames step them: at 60
/// frames a second at the most, as for a setting's animation, since the
/// window may be as large as the monitor.
#[test]
fn the_window_draws_at_every_frame_while_a_plot_zooms() {
    let (mut shell, [fps, _]) = about_opened();
    shell.scrolled(WINDOW, fps, Scroll::Steps(-1.0), Some(true));
    assert_eq!(shell.max_fps(WINDOW), Some(DEMO_FPS));
    let start = Instant::now();
    let mut drawn = 0;
    while shell.animating(WINDOW) {
        assert!(start.elapsed() < Duration::from_secs(3), "never at rest");
        std::thread::sleep(Duration::from_millis(16));
        paint(&mut shell, WINDOW);
        drawn += 1;
    }
    assert!(drawn > 10, "{drawn}");
}

/// Ten times a second, as a panel with a graph is, between the figures
/// taken twice a second, so that the columns glide; and no more often than
/// the figures once every graph stands in the past, or the window closed.
#[test]
fn the_window_is_drawn_again_as_the_about_area_s_plots_slide() {
    for fps in 0..300 {
        about::set_figures(Figures {
            fps,
            ..Figures::default()
        });
    }
    let (mut shell, graphs) = about_opened();
    shell.to_redraw();
    let due = shell.slide_due.expect("a slide is due");
    assert!(due <= Instant::now() + SLIDE_EVERY);
    assert!(shell.wake().is_some_and(|wake| wake <= due));
    std::thread::sleep(SLIDE_EVERY + Duration::from_millis(50));
    assert!(redraws(&mut shell, WINDOW), "slid on");
    // Into the past, round the middle of the minute: one stands, the other
    // still slides.
    shell.scrolled(WINDOW, graphs[0], Scroll::Steps(-1.0), Some(true));
    assert!(!shell.settings.plot_span(0).1);
    shell.to_redraw();
    assert!(shell.slide_due.is_some());
    shell.scrolled(WINDOW, graphs[1], Scroll::Steps(-1.0), Some(true));
    shell.to_redraw();
    assert_eq!(shell.slide_due, None, "both stand");
    // Following now again, and the window closed.
    shell.scrolled(WINDOW, graphs[1], Scroll::Steps(20.0), Some(true));
    shell.to_redraw();
    assert!(shell.slide_due.is_some());
    shell.message("settings close");
    shell.to_redraw();
    assert_eq!(shell.slide_due, None);
}

#[test]
fn the_window_draws_the_settings_of_the_monitor_it_is_on() {
    let mut shell = on_two_monitors();
    // Where it was asked for, until the compositor says where it put it.
    let dp3 = on(&mut shell, DP3, "panel");
    shell.pressed(dp3, (800.0, 20.0), Button::Right);
    assert_eq!(columns(&mut shell), 1);
    shell.to_redraw();
    shell.window_entered(DP1);
    assert!(redraws(&mut shell, WINDOW));
    assert_eq!(columns(&mut shell), 2);
    shell.window_entered(DP1);
    assert!(!redraws(&mut shell, WINDOW), "on the same monitor still");
    shell.window_entered(DP3);
    assert_eq!(columns(&mut shell), 1);
    // That monitor unplugged, the first one's.
    shell.output_removed(DP3);
    assert_eq!(columns(&mut shell), 2);
}

/// The pointer in the window is on the window's monitor, for a message
/// that opens a panel on the monitor the pointer was last on.
#[test]
fn a_message_follows_the_pointer_onto_the_window_s_monitor() {
    let mut shell = on_two_monitors();
    shell.message("settings open");
    let on = |shell: &Shell| -> Vec<OutputId> {
        let live = shell
            .popups()
            .into_iter()
            .filter(|p| p.grab || !p.input.is_empty());
        live.map(|p| p.parent.0).collect()
    };
    shell.window_entered(DP3);
    shell.moved(WINDOW, (200.0, 200.0));
    assert_eq!(shell.message("clock open").text, "ok");
    assert_eq!(on(&shell), [DP3]);
    shell.message("clock close");
    shell.window_entered(DP1);
    shell.moved(WINDOW, (200.0, 200.0));
    assert_eq!(shell.message("clock open").text, "ok");
    assert_eq!(on(&shell), [DP1]);
}

/// A click on the clock with the settings open opens its panel, and a
/// press in the window leaves the panel as it is, as one on any other
/// window would not: the two are surfaces of one client.
#[test]
fn a_panel_stays_open_beside_the_settings() {
    let mut shell = settings_opened(800.0);
    click_on_bar(&mut shell, "clock");
    assert!(shell.shows(Content::Widget("clock")));
    assert!(shell.window().is_some());
    play(&mut shell, 1.0);
    shell.moved(WINDOW, (500.0, 300.0));
    shell.pressed(WINDOW, (500.0, 300.0), Button::Left);
    shell.released(WINDOW, (500.0, 300.0), Button::Left);
    assert!(shell.shows(Content::Widget("clock")) && !folding(&shell));
    // And the settings stay as the panel folds.
    shell.key(POPUP, Key::Escape);
    assert!(folding(&shell));
    assert!(shell.window().is_some());
}

/// The list of fonts open, and the pointer on a family the settings don't
/// use: its line's face loads on a thread, with the loop at rest, and the
/// window is drawn again once it has arrived.
#[test]
fn a_preview_arriving_draws_the_window_again() {
    let Some([_, family]) = crate::fonts::families_apart() else {
        return;
    };
    let Some(i) = crate::fonts::families().iter().position(|f| *f == family) else {
        return;
    };
    let mut shell = settings_opened(800.0);
    let size = window_size(&shell);
    let window = window_box(size);
    let at = shell.settings.font_button_on("font.family", window);
    shell.pressed(WINDOW, at, Button::Left);
    draw_window(&mut shell, size);
    let at = shell.settings.font_item_on(i, window);
    shell.moved(WINDOW, at);
    // The redraw the move asks for, before the frame that asks for the
    // face, which may arrive at once.
    shell.to_redraw();
    paint(&mut shell, WINDOW);
    let drawn = || matches!(shell.to_redraw(), Redraw::Surfaces(ons) if ons.contains(&WINDOW));
    assert!(crate::testing::until(drawn), "never drawn again");
    assert_eq!(shell.fonts.preview(&family, 400), Some(family.as_str()));
}

/// They show what a motion does in an animation, which keeps the window
/// drawing while it is in sight, at 60 frames a second at the most, and
/// at fewer where the settings allow fewer.
#[test]
fn the_window_runs_the_motions_animation_at_60_frames_at_the_most() {
    for (source, limit) in [
        (SHIPPED, DEMO_FPS),
        ("return { animation = { max_fps = 30 } }", 30.0),
        ("return { animation = { max_fps = 144 } }", DEMO_FPS),
    ] {
        let mut shell = shell_on_dp1(source);
        shell.message("settings open");
        let size = window_size(&shell);
        draw_window(&mut shell, size);
        assert!(!shell.animating(WINDOW), "no motion in sight");
        shell.settings.show("animation.wobble.amount", size);
        draw_window(&mut shell, size);
        assert!(shell.animating(WINDOW));
        assert_eq!(shell.max_fps(WINDOW), Some(limit), "{source}");
        shell.message("settings close");
        assert!(!shell.animating(WINDOW));
    }
}

/// The window's own frames are left out of the figures the About area
/// shows, which it draws only to show them.
#[test]
fn the_about_area_keeps_the_window_drawing_its_figures() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert!(!shell.live());
    shell.message("settings open");
    assert!(!shell.live());
    shell.settings.show_about();
    assert!(shell.live());
    shell.message("settings close");
    assert!(!shell.live(), "closed, nothing shows them");
}
