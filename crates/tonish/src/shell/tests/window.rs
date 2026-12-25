//! The settings' window: what opens and closes it, the monitor whose
//! settings it shows, and the events on it.

use std::time::Duration;

use engine::{Cursor, Key, Scroll, WindowMode};

use super::*;
use crate::about::{self, Figures};
use crate::changes::Value;
use crate::hyprland::{Answering, Client, Workspace};
use crate::testing::until;
use crate::widgets::graph::SLIDE_EVERY;
use crate::widgets::launcher;

/// DP-1 with the shipped font, and DP-3 with one twice as large, which the
/// settings grow with: in a window 1600 wide, the card has its room beside
/// the column on DP-1 and not on DP-3.
const TWO_FONTS: &str = "return { font = { size = if monitor.name == \"DP-3\" then 26 else 13 } }";
const BETWEEN: (f32, f32) = (1600.0, 900.0);

fn on_two_monitors() -> Shell {
    let mut shell = Shell::new(TWO_FONTS.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell
}

/// Whether the card has its room beside the column in the window drawn
/// [`BETWEEN`] large.
fn beside(shell: &mut Shell) -> bool {
    draw_window(shell, BETWEEN);
    shell.settings.beside_on(BETWEEN)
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

/// The ✕ at the end of the title's line, which leaves tonish running, as
/// `tonish msg settings close` does.
#[test]
fn a_press_on_the_quit_button_closes_the_settings_and_tonish_runs_on() {
    let mut shell = settings_opened(800.0);
    let quit = (shell.settings).quit_on(window_box(window_size(&shell)));
    assert_eq!(shell.cursor(WINDOW, quit), Cursor::Pointer);
    shell.pressed(WINDOW, quit, Button::Left);
    assert_eq!(shell.window(), None);
    assert!(!shell.to_quit());
    assert_eq!(shell.message("settings").text, "closed");
}

/// `:` with no field typed into opens the command line, which then has
/// the keys, and its `:q` closes the window, leaving tonish running.
#[test]
fn a_colon_in_the_window_opens_the_command_line_whose_q_closes_it() {
    let mut shell = settings_opened(800.0);
    shell.key(WINDOW, Key::Char(':'));
    assert_eq!(shell.message("launcher").text, ":");
    assert!(shell.window().is_some());
    shell.key(POPUP, Key::Char('q'));
    shell.key(POPUP, Key::Enter);
    assert_eq!(shell.window(), None);
    assert!(!shell.to_quit());
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
}

/// Settings that open as a window the compositor tiles or floats, rather
/// than maximized as they ship.
const WINDOWED: &str = "return { settings = { window = SettingsWindow.Normal } }";
/// Settings that open filling the monitor, on Hyprland on their special
/// workspace.
const FULLSCREEN: &str = "return { settings = { window = SettingsWindow.Fullscreen } }";

/// The settings opened from the bar with `source`, the clock's format's
/// field, which a press types into, typed into.
fn typing_in_the_settings(source: &str) -> Shell {
    let mut shell = shell_on_dp1(source);
    shell.pressed(bar(), (800.0, 20.0), Button::Right);
    let size = window_size(&shell);
    draw_window(&mut shell, size);
    let at = shell.settings.field_on("clock.format", window_box(size));
    shell.pressed(WINDOW, at, Button::Left);
    assert!(shell.settings.editing());
    shell
}

/// Escape leaves the field, and then does nothing: a window is no dialog.
#[test]
fn escape_leaves_the_windowed_settings_open() {
    let mut shell = typing_in_the_settings(WINDOWED);
    shell.key(WINDOW, Key::Escape);
    assert!(!shell.settings.editing());
    assert!(shell.window().is_some());
    shell.to_redraw();
    shell.key(WINDOW, Key::Escape);
    assert!(shell.window().is_some());
    assert_eq!(shell.to_redraw(), Redraw::Nothing);
}

/// Maximized, as they ship, the window is no dialog either, though it
/// fills the room between the bar and the gaps.
#[test]
fn escape_leaves_the_maximized_settings_open() {
    let mut shell = typing_in_the_settings(SHIPPED);
    assert_eq!(shell.window().unwrap().mode, WindowMode::Maximized);
    shell.key(WINDOW, Key::Escape);
    assert!(!shell.settings.editing());
    shell.key(WINDOW, Key::Escape);
    assert!(shell.window().is_some());
    assert_eq!(shell.message("settings").text, "open");
}

/// As an overlay closes, once Escape has left the field.
#[test]
fn escape_with_nothing_open_closes_the_fullscreen_settings() {
    let mut shell = typing_in_the_settings(FULLSCREEN);
    shell.key(WINDOW, Key::Escape);
    assert!(!shell.settings.editing());
    assert!(shell.window().is_some(), "the field alone is left");
    shell.key(WINDOW, Key::Escape);
    assert_eq!(shell.window(), None);
    assert_eq!(shell.message("settings").text, "closed");
}

/// As the settings of the window's monitor say, at its opening and as
/// Opens As changes them while it is open, which the window takes at once
/// rather than at its next opening.
#[test]
fn the_window_asks_for_the_mode_the_setting_says() {
    let mode = |shell: &Shell| shell.window().map(|w| w.mode);
    for (source, want) in [
        (SHIPPED, WindowMode::Maximized),
        (FULLSCREEN, WindowMode::Fullscreen),
        (WINDOWED, WindowMode::Normal),
    ] {
        let mut shell = shell_on_dp1(source);
        shell.message("settings open");
        assert_eq!(mode(&shell), Some(want), "{source}");
    }
    let saved = Saved::new("window-mode", SHIPPED);
    let mut shell = saved.shell();
    shell.message("settings open");
    // In the words the row writes, which changes.luau keeps as they are.
    for (word, want) in [
        ("fullscreen", WindowMode::Fullscreen),
        ("maximized", WindowMode::Maximized),
        ("normal", WindowMode::Normal),
    ] {
        let opens_as = vec![("settings.window", Value::Text(word.into()))];
        shell.respond(settings::Response::Change(opens_as));
        assert_eq!(mode(&shell), Some(want), "{word}");
    }
    shell.message("settings close");
    shell.message("settings open");
    assert_eq!(mode(&shell), Some(WindowMode::Normal), "as it was left");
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

/// What the clipboard gave reaches the field it was asked for once the
/// shell is woken, as though it were typed.
#[test]
fn ctrl_v_in_the_window_pastes_into_its_field_at_the_next_wake() {
    let mut shell = typing_in_the_settings(WINDOWED);
    shell.key(WINDOW, Key::Left);
    crate::clipboard::stand_in(":%S\n");
    shell.key(WINDOW, Key::Ctrl('v'));
    shell.to_redraw();
    shell.key(WINDOW, Key::Enter);
    assert_eq!(shell.monitors[&DP1].config.clock.format, "{:%H:%M:%S}");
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
    // Drawn on its page first, which measures what each row says in the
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
fn the_wheel_over_the_window_scrolls_the_page_it_shows() {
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
    // The gauge's tag still fades, so the window draws on; the page
    // itself is where it goes.
    assert!(!shell.settings.easing(), "at its top, at once");
}

/// As on a widget's panel. The wheel alone scrolls the page, over a graph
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
    assert!(shell.animating(WINDOW), "the page eases up instead");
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
    assert!(!beside(&mut shell));
    shell.to_redraw();
    shell.window_entered(DP1);
    assert!(redraws(&mut shell, WINDOW));
    assert!(beside(&mut shell));
    shell.window_entered(DP1);
    assert!(!redraws(&mut shell, WINDOW), "on the same monitor still");
    shell.window_entered(DP3);
    assert!(!beside(&mut shell));
    // That monitor unplugged, the first one's.
    shell.output_removed(DP3);
    assert!(beside(&mut shell));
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

/// As the pointer's move in [`a_preview_arriving_draws_the_window_again`]:
/// Down from the family before it, which the key sets too, as the shell's
/// family, so that its face loads for the whole window rather than for the
/// line alone.
#[test]
fn a_key_on_the_list_of_fonts_previews_the_family_it_moves_to() {
    let Some([_, family]) = crate::fonts::families_apart() else {
        return;
    };
    let families = crate::fonts::families();
    let Some(i) = families.iter().position(|f| *f == family) else {
        return;
    };
    let before = families[i - 1].clone();
    let mut shell = settings_opened(800.0);
    let size = window_size(&shell);
    let window = window_box(size);
    let at = shell.settings.font_button_on("font.family", window);
    shell.pressed(WINDOW, at, Button::Left);
    draw_window(&mut shell, size);
    let at = shell.settings.font_item_on(i - 1, window);
    shell.moved(WINDOW, at);
    shell.to_redraw();
    paint(&mut shell, WINDOW);
    let shown = |shell: &mut Shell, f: &str| shell.fonts.preview(f, 400) == Some(f);
    let arrived = crate::testing::until(|| {
        shell.to_redraw();
        shown(&mut shell, &before)
    });
    assert!(arrived, "{before} never shown");
    shell.key(WINDOW, Key::Down);
    assert_eq!(shell.monitors[&DP1].config.font.family, family);
    assert!(
        !matches!(shell.to_redraw(), Redraw::Nothing),
        "not drawn again"
    );
    let previewed = until(|| {
        paint(&mut shell, WINDOW);
        shell.to_redraw();
        shown(&mut shell, &family)
    });
    assert!(previewed, "{family} never shown");
}

/// Two keys at once on the list of fonts: the first sets its family, and
/// the second's waits for the shell to wake once they rest, with the
/// window open, and with it closed before then. The second key of each
/// pair comes within the rest of the first, with one run of the settings
/// between them: the whole test, its two rests included, takes 0.6 s on an
/// i9-13900K.
#[test]
fn a_family_the_keys_put_off_is_set_once_they_rest() {
    let families = crate::fonts::families();
    let mut shell = settings_opened(800.0);
    let size = window_size(&shell);
    let at = shell
        .settings
        .font_button_on("font.family", window_box(size));
    shell.pressed(WINDOW, at, Button::Left);
    draw_window(&mut shell, size);
    let family = |shell: &Shell| shell.monitors[&DP1].config.font.family.clone();
    assert_eq!(family(&shell), families[0]);
    let rests_on = |shell: &mut Shell, f: &str| {
        until(|| {
            shell.to_redraw();
            family(shell) == f
        })
    };
    shell.key(WINDOW, Key::Down);
    assert_eq!(family(&shell), families[1]);
    shell.key(WINDOW, Key::Down);
    assert_eq!(family(&shell), families[1], "put off");
    let due = shell.settings.font_due().expect("a family put off");
    assert_eq!(shell.window_due(), Some(due));
    assert!(shell.wake().is_some_and(|wake| wake <= due));
    assert!(rests_on(&mut shell, &families[2]), "never set");
    assert!(Instant::now() >= due, "set before the keys rested");
    assert_eq!(shell.settings.font_due(), None);
    // Back up, the window closed before the keys rest.
    shell.key(WINDOW, Key::Up);
    assert_eq!(family(&shell), families[1]);
    shell.key(WINDOW, Key::Up);
    shell.close_window();
    assert!(shell.window().is_none());
    let due = shell.settings.font_due();
    assert!(due.is_some(), "a family put off");
    assert_eq!(shell.window_due(), due);
    assert!(rests_on(&mut shell, &families[0]), "never set once closed");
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

// ── On Hyprland ──────────────────────────────────────────────────────────────

/// What Hyprland is asked to show or hide the settings' special workspace,
/// in the form a Lua config's takes.
const TOGGLE: &str = r#"dispatch hl.dsp.workspace.toggle_special("tonish")"#;

/// How long the settings wait for Hyprland's answer at the most.
const HALF_A_SECOND: Duration = Duration::from_millis(500);

/// The tests' Hyprland with DP-1 and DP-3, the focus on DP-1, holding its
/// answer to each dispatch until it is let go.
fn holding_hyprland() -> Answering {
    hyprland("DP-1", &[]);
    let answering = Answering::new(true, &[]);
    answering.hold(true);
    answering
}

/// Whether Hyprland was asked to show the settings' special workspace.
fn toggled(hyprland: &Answering) -> bool {
    hyprland.asked().iter().any(|a| a == TOGGLE)
}

/// The window is made only once the special workspace shows over the
/// focused monitor, which it then maps onto, as Hyprland answers; where it
/// shows already, at once, and nothing is asked.
#[test]
fn on_hyprland_the_fullscreen_settings_wait_for_their_special_workspace() {
    let mut shell = shell_on_dp1(FULLSCREEN);
    let hyprland = holding_hyprland();
    let asked = Instant::now();
    shell.message("settings open");
    let opened = Instant::now();
    assert_eq!(shell.window(), None, "the window waits");
    assert!(shell.wake().is_some_and(|w| w <= opened + HALF_A_SECOND));
    assert!(until(|| toggled(&hyprland)));
    hyprland.hold(false);
    assert!(until(|| shell.window().is_some()));
    assert!(asked.elapsed() < HALF_A_SECOND, "opened at the answer");
    assert_eq!(shell.window().unwrap().mode, WindowMode::Fullscreen);
    shell.message("settings close");
    let mut desktop = hyprland::desktop().unwrap();
    desktop.monitors[0].special = Some("special:tonish".into());
    hyprland::stand_in(desktop);
    let before = hyprland.asked().len();
    shell.message("settings open");
    assert_eq!(shell.window().map(|w| w.mode), Some(WindowMode::Fullscreen));
    assert_eq!(hyprland.asked().len(), before);
}

/// Maximized, as they ship, they belong on the workspace shown, beside
/// the bar they change: the window is made at once, even while Hyprland
/// holds its answers, and Hyprland is asked nothing.
#[test]
fn on_hyprland_the_maximized_settings_open_at_once_where_you_are() {
    let mut shell = shell_on_dp1(SHIPPED);
    let hyprland = holding_hyprland();
    shell.message("settings open");
    assert_eq!(shell.window().map(|w| w.mode), Some(WindowMode::Maximized));
    assert_eq!(shell.window_due(), None, "nothing to wait for");
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(hyprland.asked(), Vec::<String>::new());
}

/// Still filling the monitor, where Hyprland puts them, as without
/// Hyprland, without waiting out the half second.
#[test]
fn a_refusal_opens_the_settings_where_hyprland_puts_them() {
    let mut shell = shell_on_dp1(FULLSCREEN);
    hyprland("DP-1", &[]);
    let hyprland = Answering::new(true, &[]);
    hyprland.refuse("tonish");
    let asked = Instant::now();
    shell.message("settings open");
    assert!(until(|| shell.window().is_some()));
    assert!(asked.elapsed() < HALF_A_SECOND, "opened at the refusal");
    assert!(toggled(&hyprland));
    assert_eq!(shell.window().unwrap().mode, WindowMode::Fullscreen);
}

/// A Hyprland that never answers keeps them waiting half a second at the
/// most, which the shell wakes for.
#[test]
fn without_an_answer_the_settings_open_after_half_a_second() {
    let mut shell = shell_on_dp1(FULLSCREEN);
    let hyprland = holding_hyprland();
    let asked = Instant::now();
    shell.message("settings open");
    let due = shell.wake().expect("a wake for the wait");
    assert!(due > asked && due <= Instant::now() + HALF_A_SECOND);
    assert!(until(|| toggled(&hyprland)));
    std::thread::sleep(Duration::from_millis(100));
    let waiting = shell.window().is_none();
    assert!(waiting || asked.elapsed() >= HALF_A_SECOND, "opened early");
    std::thread::sleep(due.saturating_duration_since(Instant::now()));
    assert_eq!(shell.window().map(|w| w.mode), Some(WindowMode::Fullscreen));
}

/// Open already on their special workspace, which the user hid, the
/// settings show it again when asked to open; shown, Hyprland focuses
/// them.
#[test]
fn settings_open_on_a_hidden_special_workspace_show_it_again() {
    let mut shell = shell_on_dp1(FULLSCREEN);
    hyprland("DP-1", &[]);
    let hyprland = Answering::new(true, &[]);
    shell.message("settings open");
    assert!(until(|| shell.window().is_some()));
    let mut desktop = hyprland::desktop().unwrap();
    desktop.workspaces.push(Workspace {
        id: -99,
        name: "special:tonish".into(),
        monitor: "DP-1".into(),
        windows: 1,
        special: true,
        title: "tonish settings".into(),
        layout: "master".into(),
    });
    desktop.clients.push(Client {
        address: "5e771265".into(),
        class: "tonish-settings".into(),
        title: "tonish settings".into(),
        pid: i64::from(std::process::id()),
        workspace: -99,
        monitor: 0,
        at: (0.0, 0.0),
        size: (1920.0, 1080.0),
        floating: false,
        urgent: false,
        focus: 1,
    });
    hyprland::stand_in(desktop.clone());
    let before = hyprland.asked().len();
    shell.message("settings open");
    assert!(until(|| hyprland.asked().len() > before));
    assert_eq!(hyprland.asked()[before], TOGGLE);
    desktop.monitors[0].special = Some("special:tonish".into());
    hyprland::stand_in(desktop);
    shell.message("settings open");
    let focus = r#"dispatch hl.dsp.focus({ window = "address:0x5e771265" })"#;
    assert!(until(|| hyprland.asked().iter().any(|a| a == focus)));
    assert!(shell.window().is_some());
}

/// They open at once, where the compositor puts them.
#[test]
fn windowed_settings_ask_hyprland_for_nothing() {
    let mut shell = shell_on_dp1(WINDOWED);
    hyprland("DP-1", &[]);
    let hyprland = Answering::new(true, &[]);
    shell.message("settings open");
    assert_eq!(shell.window().map(|w| w.mode), Some(WindowMode::Normal));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(hyprland.asked(), Vec::<String>::new());
}
