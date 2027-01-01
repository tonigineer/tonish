use std::sync::{Mutex, MutexGuard};

use engine::Key;

use super::*;
use crate::icons::symbols::{self, Symbol};
use crate::panel::{GAP, Part};
use crate::widgets::{brightness, launcher, video};

/// The launcher's state is the process's, so these tests, which open it,
/// would type into each other's field if they ran side by side.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The shipped settings with the launcher at the bar's start.
const LAUNCHER: &str = "return { widgets = { left = { \"launcher\", \"os\" } } }";

fn typing(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(POPUP, Key::Char(c));
    }
}

#[test]
fn the_launcher_answers_to_a_widget_s_actions_and_opens_ready_to_type() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    assert_eq!(shell.message("launcher").text, "closed");
    assert_eq!(shell.message("launcher toggle").text, "opened");
    assert_eq!(shell.message("launcher").text, "open");
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    assert!(!shell.popup_grab(), "opened from a key");
    typing(&mut shell, "fi");
    assert_eq!(shell.message("launcher").text, "fi");
    assert_eq!(shell.message("launcher toggle").text, "closed");
    // Escape closes it too, as any card.
    shell.message("launcher open");
    shell.key(POPUP, Key::Escape);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
}

/// What the clipboard gave reaches the field once the shell is woken, as
/// though it were typed, and the list follows it.
#[test]
fn ctrl_v_pastes_into_the_launcher_s_field() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    shell.message("launcher open");
    typing(&mut shell, "fire");
    crate::clipboard::stand_in("fox\n");
    shell.key(POPUP, Key::Ctrl('v'));
    assert_eq!(shell.message("launcher").text, "fire", "not yet");
    shell.to_redraw();
    assert_eq!(shell.message("launcher").text, "firefox");
    // Both, where the second came before the shell woke for the first.
    shell.key(POPUP, Key::Ctrl('v'));
    shell.key(POPUP, Key::Ctrl('v'));
    shell.to_redraw();
    assert_eq!(shell.message("launcher").text, "firefoxfoxfox");
    shell.message("launcher close");
}

#[test]
fn vim_opens_the_command_line_whose_command_the_shell_carries_out() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    let shown = figures(&mut shell);
    assert_eq!(shell.message("vim").text, "ok");
    assert_eq!(shell.message("launcher").text, ":");
    assert!(!shell.popup_grab(), "opened from a key");
    typing(&mut shell, "hud");
    shell.key(POPUP, Key::Enter);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert!(shell.to_reshape());
    assert_eq!(figures(&mut shell), !shown);
}

#[test]
fn a_command_sets_a_setting_as_the_settings_do() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    shell.message("vim");
    typing(&mut shell, "bar left");
    shell.key(POPUP, Key::Enter);
    let bar = shell.monitors[&OutputId(1)].config.bar.orientation;
    assert_eq!(bar, crate::panel::Orientation::Vertical);
}

/// The command line offers a switch to each profile but the one active as
/// it opens, first among the rows, which Ctrl+F takes, and Enter
/// switches.
#[test]
fn there_is_a_command_for_each_profile_but_the_active_one() {
    let _alone = alone();
    let saved = Saved::new("profile-command", LAUNCHER);
    saved.put("profiles/Work.luau", "return { bar = { thickness = 30 } }");
    let mut shell = saved.shell_with_profiles();
    let complete = |shell: &mut Shell| {
        shell.message("vim");
        typing(shell, "profile ");
        shell.key(POPUP, Key::Ctrl('f'));
        shell.message("launcher").text
    };
    assert_eq!(complete(&mut shell), ":profile Work");
    shell.key(POPUP, Key::Enter);
    assert_eq!(shell.message("profile").text, "Work (active)\nDefault");
    let bar = shell.monitors[&OutputId(1)].config.bar.thickness;
    assert_eq!(bar, 30.0);
    assert_eq!(complete(&mut shell), ":profile Default");
}

/// `line` typed on the command line, `vim` opens, and Enter.
fn run(shell: &mut Shell, line: &str) {
    assert_eq!(shell.message("vim").text, "ok");
    typing(shell, line);
    shell.key(POPUP, Key::Enter);
}

/// Its words as `tonish msg` sends them; and a panel it opens takes the
/// keyboard without the grab, as one opened from a key, though a click
/// opened the launcher.
#[test]
fn a_message_typed_runs_as_tonish_msg_runs_it() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    assert_eq!(shell.message("awake").text, "off");
    run(&mut shell, "awake on");
    assert_eq!(shell.message("awake").text, "on");
    click_on_bar(&mut shell, launcher::NAME);
    assert!(shell.popup_grab(), "opened by a click");
    typing(&mut shell, ":clock open");
    shell.key(POPUP, Key::Enter);
    assert!(shell.shows(Content::Widget("clock")));
    assert!(!shell.popup_grab(), "opened from a key");
}

/// In the monitor's top left corner, whatever `panel.opens` says: on the top
/// edge beside a bar down the left, 44 thick, and on the left edge under a
/// bar along the top. A click on the widget, and `tonish msg`, open it where
/// the settings say.
#[test]
fn a_panel_opened_from_the_command_line_opens_top_left() {
    let _alone = alone();
    let widgets = "widgets = { left = { \"launcher\" }, center = { \"clock\" }, right = {} }";
    let opened = |fields: &str, by_line: bool| {
        let mut shell = shell_on_dp1(&format!("return {{ {widgets}, {fields} }}"));
        if by_line {
            run(&mut shell, "clock open");
        } else {
            assert_eq!(shell.message("clock open").text, "ok");
        }
        assert!(shell.shows(Content::Widget("clock")));
        play(&mut shell, 1.5);
        card_rect(&shell)
    };
    let down_the_left = "bar = { orientation = Orientation.Vertical }";
    for opens in ["Auto", "Widget", "Right"] {
        let fields = format!("{down_the_left}, panel = {{ opens = Opens.{opens} }}");
        assert_eq!(opened(&fields, true), (44.0, 0.0, 484.0, 295.0), "{opens}");
    }
    assert_eq!(opened(down_the_left, false), (1480.0, 0.0, 1920.0, 295.0));
    assert_eq!(opened("", true), (0.0, 44.0, 440.0, 339.0));
    assert_eq!(opened("", false), (740.0, 44.0, 1180.0, 339.0));
}

/// As `tonish msg quit` ends it, though the engine reads no reply.
#[test]
fn quit_from_the_command_line_ends_the_shell() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    assert!(!shell.to_quit());
    run(&mut shell, "quit");
    assert!(shell.to_quit());
}

/// As the window sets it, kept among its changes, which `reset` drops.
#[test]
fn set_sets_and_reset_drops_it() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    let thickness = |shell: &Shell| shell.monitors[&DP1].config.bar.thickness;
    let shipped = thickness(&shell);
    run(&mut shell, "set bar.thickness 30");
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert_eq!(thickness(&shell), 30.0);
    assert!(shell.changes.sets("bar.thickness"));
    run(&mut shell, "reset bar.thick");
    assert_eq!(thickness(&shell), shipped);
    assert!(!shell.changes.sets("bar.thickness"));
}

/// Spaces, braces and all, as the clock's format has them.
#[test]
fn a_text_set_takes_the_rest_of_the_line() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    run(&mut shell, "set clock.format {:%H %M}");
    assert_eq!(shell.monitors[&DP1].config.clock.format, "{:%H %M}");
}

/// With a space after it, for the list to move on to the word it lacks,
/// and the launcher open still to type it.
#[test]
fn enter_on_a_line_that_lacks_a_word_completes_it() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    run(&mut shell, "set bar.thick");
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    assert_eq!(shell.message("launcher").text, ":set bar.thickness ");
    typing(&mut shell, "30");
    shell.key(POPUP, Key::Enter);
    assert_eq!(shell.monitors[&DP1].config.bar.thickness, 30.0);
}

/// The clock, on the bar's right as shipped, at the end of the part it is
/// put on, as Part of the Bar puts it.
#[test]
fn widget_puts_one_on_the_bar_and_takes_it_off() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    let on_bar = |shell: &Shell| {
        let parts = shell.monitors[&DP1].config.widgets.parts();
        parts.iter().any(|p| p.iter().any(|n| n == "clock"))
    };
    assert!(on_bar(&shell));
    run(&mut shell, "widget clock off");
    assert!(!on_bar(&shell));
    run(&mut shell, "widget clock left");
    let left = &shell.monitors[&DP1].config.widgets.left;
    assert_eq!(left.last().map(String::as_str), Some("clock"));
}

/// A copy of the active one, as the settings' sheet makes it.
#[test]
fn profile_new_makes_one_and_switches_to_it() {
    let _alone = alone();
    let saved = Saved::new("profile-new-command", LAUNCHER);
    let mut shell = saved.shell_with_profiles();
    run(&mut shell, "profile new");
    assert_eq!(shell.message("profile").text, "Profile 2 (active)\nDefault");
}

/// Used from the keyboard, it stays wherever the pointer goes, until it is
/// closed.
#[test]
fn a_panel_opened_from_a_key_never_closes_by_itself() {
    let _alone = alone();
    let text = "return { widgets = { left = { \"launcher\" } }, panel = { close_after = 0.1 } }";
    let mut shell = shell_on_dp1(text);
    assert_eq!(shell.message("launcher open").text, "ok");
    play(&mut shell, 1.0);
    shell.moved(POPUP, (960.0, 900.0));
    shell.left(POPUP);
    std::thread::sleep(std::time::Duration::from_millis(150));
    shell.to_redraw();
    assert!(!shell.popup.as_ref().unwrap().closing());
    shell.key(POPUP, Key::Escape);
}

/// Crossed out while the window is closed, as the `settings close` row
/// is, so that Enter keeps the line for its reason to be read; with the
/// window open, it closes it as that message does, and tonish runs on.
#[test]
fn q_is_barred_while_the_settings_are_closed() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    let why = "The settings window isn't open".to_owned();
    assert_eq!(shell.window_barred(), Some(("settings close".into(), why)));
    run(&mut shell, "q");
    assert_eq!(shell.message("launcher").text, ":q", "the line stays open");
    shell.key(POPUP, Key::Escape);
    shell.message("settings open");
    assert_eq!(shell.window_barred(), None);
    run(&mut shell, "q");
    assert_eq!(shell.window(), None);
    assert!(!shell.to_quit());
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
}

/// In their window, as a right-click on the bar opens them, `about` on
/// the About area; and the command line folds as it carries either out.
#[test]
fn the_command_line_s_settings_and_about_open_the_window() {
    let _alone = alone();
    for (command, about) in [("settings", false), ("about", true)] {
        let mut shell = shell_on_dp1(LAUNCHER);
        shell.message("vim");
        typing(&mut shell, command);
        assert_eq!(shell.window(), None, "{command}");
        shell.key(POPUP, Key::Enter);
        assert!(shell.window().is_some(), "{command}");
        assert!(!shell.shows(Content::Widget(launcher::NAME)), "{command}");
        assert_eq!(shell.settings.live(), about, "{command}");
        assert!(redraws(&mut shell, WINDOW) || !about, "{command}");
    }
}

/// On the monitor the command line was on, though the focus has moved
/// since, from the middle of its bar, which holds no brightness widget.
#[test]
fn the_command_line_s_brightness_opens_its_panel_on_the_launcher_s_monitor() {
    let _alone = alone();
    let mut shell = Shell::new(LAUNCHER.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    hyprland("DP-3", &[]);
    assert_eq!(shell.message("vim").text, "ok");
    typing(&mut shell, "brightness");
    hyprland("DP-1", &[]);
    shell.key(POPUP, Key::Enter);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    assert!(shell.shows(Content::Widget(brightness::NAME)));
    assert!(shell.popups().iter().all(|p| p.parent.0 == DP3));
    assert!(!shell.popup_grab(), "opened from a key");
}

/// Its field opens on the bar, and its list folds into the bar, in ways
/// of their own, so that neither the clock's panel goes to it nor it to
/// the clock's: one card folds while the other grows. The clock is at the
/// bar's end, where the field doesn't cover it.
#[test]
fn the_launcher_never_moves() {
    let _alone = alone();
    let mut shell = shell_on_dp1("return { widgets = { left = { \"launcher\" } } }");
    let folding = |shell: &Shell, id| {
        let o = shell.others.iter().find(|o| o.card.id() == id);
        o.is_some_and(|o| o.card.closing())
    };
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    let clock = shell.popup.as_ref().unwrap().id();
    click_on_bar(&mut shell, launcher::NAME);
    assert_eq!(shell.content, Content::Widget(launcher::NAME));
    assert!(folding(&shell, clock));
    play(&mut shell, 1.5);
    let field = shell.popup.as_ref().unwrap().id();
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert!(folding(&shell, field));
}

#[test]
fn vim_says_what_keeps_it_from_opening() {
    let _alone = alone();
    let off = "return { widgets = { left = { \"launcher\" } }, launcher = { command = { enabled = false } } }";
    let mut shell = shell_on_dp1(off);
    let reply = shell.message("vim").text;
    assert_eq!(
        reply,
        "error: the command line is off in the launcher's settings"
    );
}

/// With a login and nothing playing, the card loads the recommendations
/// as it opens and shows them, under their refresh button, rather than a
/// video.
#[test]
fn youtube_alone_opens_the_card_on_the_recommendations() {
    let _alone = alone();
    let source = r#"return { widgets = { left = { "launcher", "os" }, right = { "video" } },
        video = { login = "firefox" } }"#;
    let mut shell = shell_on_dp1(source);
    run(&mut shell, "youtube");
    assert!(shell.shows(Content::Widget(video::NAME)));
    let (scene, icons) = symbols::drawn(|| play(&mut shell, 1.5));
    assert_eq!(video::stand_in::loads(), 1);
    assert!(scene.inlays.is_empty());
    assert!(icons.iter().any(|i| i.symbol == Symbol::Refresh));
    assert_eq!(shell.message("video").text, "nothing playing");
}

/// Its keyboard grab would otherwise take the focus back from the window.
#[test]
fn going_to_a_window_closes_the_launcher_first() {
    let _alone = alone();
    let answering = hyprland::Answering::new(true, &[]);
    let mut desktop = Desktop::sample();
    desktop.clients.truncate(1);
    let client = &mut desktop.clients[0];
    client.address = "5ca1ab1e".into();
    client.title = "Qzxv minutes".into();
    client.workspace = 3;
    hyprland::stand_in(desktop);
    let mut shell = shell_on_dp1(LAUNCHER);
    shell.message("launcher open");
    typing(&mut shell, "qzxv");
    shell.key(POPUP, Key::Enter);
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
    let focus = r#"dispatch hl.dsp.focus({ window = "address:0x5ca1ab1e" })"#;
    let asked = || answering.asked().iter().any(|a| a == focus);
    assert!(crate::testing::until(asked), "{:?}", answering.asked());
}

// ── Off the bar ──────────────────────────────────────────────────────────────

/// Whether the launcher's card, at rest, holds the field, which starts with
/// the launcher's icon, rather than the bar.
fn card_holds_field(shell: &mut Shell) -> bool {
    play(shell, 1.5);
    let (_, icons) = symbols::drawn(|| play(shell, 0.0));
    let [a, b] = shell.popup.as_ref().unwrap().rect();
    icons.iter().any(|i| {
        i.symbol == Symbol::Search && i.center.x > a.x && i.center.x < b.x && i.center.y > a.y
    })
}

/// Below the middle of the bar, or of the monitor's top edge where the bar
/// is down a side.
#[test]
fn without_a_launcher_on_the_bar_a_message_drops_it_from_the_bar_s_middle() {
    let _alone = alone();
    let side = "bar = { orientation = Orientation.Vertical }";
    for (bar, top) in [("", 44.0), (side, 0.0)] {
        let mut shell = shell_on_dp1(&clock_and(bar));
        assert_eq!(shell.message("launcher").text, "closed", "{bar}");
        assert_eq!(shell.message("launcher toggle").text, "opened", "{bar}");
        assert!(shell.shows(Content::Widget(launcher::NAME)), "{bar}");
        assert!(!shell.popup_grab(), "opened from a key");
        play(&mut shell, 1.5);
        let (x0, y0, x1, _) = card_rect(&shell);
        assert_eq!((y0, (x0 + x1) / 2.0), (top, 960.0), "{bar}");
        assert_eq!(shell.message("launcher toggle").text, "closed", "{bar}");
    }
}

#[test]
fn off_the_bar_the_launcher_s_card_holds_its_field() {
    let _alone = alone();
    for (source, held) in [(LAUNCHER, true), (SHIPPED, false)] {
        let mut shell = shell_on_dp1(source);
        shell.message("launcher open");
        assert_eq!(card_holds_field(&mut shell), !held, "{source}");
    }
}

/// Though the two share what is typed, and DP-3's was made last: on DP-1, the
/// card has nothing to show yet and is folded into the bar.
#[test]
fn a_monitor_without_a_launcher_on_its_bar_leaves_another_s_field_on_its_own() {
    let _alone = alone();
    let mut shell = Shell::new(
        r#"return { widgets = { left = monitor.name == "DP-1" and { "launcher" } or {} } }"#.into(),
    );
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell.message("launcher open");
    assert!(shell.popup().unwrap().input.is_empty());
    assert!(!card_holds_field(&mut shell));
}

#[test]
fn vim_opens_the_launcher_off_the_bar_too() {
    let _alone = alone();
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("vim").text, "ok");
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    assert_eq!(shell.message("launcher").text, ":");
}

// ── A short bar ──────────────────────────────────────────────────────────────

/// A bar 200 long in the middle of the monitor's top edge, too short for
/// the launcher's card, with the widgets `left` names, and more `settings`.
fn short_bar(left: &str, settings: &str) -> String {
    format!(
        r#"return {{ widgets = {{ left = {{ {left} }}, center = {{}}, right = {{}} }},
            bar = {{ length = 200 }}, {settings} }}"#
    )
}

/// Its list, which the commands fill, folds into the bar a way of its own.
#[test]
fn on_a_short_bar_the_launcher_s_field_on_the_bar_never_makes_an_island() {
    let _alone = alone();
    let mut shell = shell_on_dp1(&short_bar(r#""launcher""#, ""));
    shell.message("vim");
    for _ in 0..30 {
        play(&mut shell, 0.05);
        assert_eq!(shell.popup.as_ref().unwrap().pose().island, 0.0);
    }
}

/// From its first frame, and in the bar's place rather than below it,
/// whether no bar holds it or the settings drop it from one that does.
#[test]
fn dropped_from_a_short_bar_a_launcher_longer_than_it_is_the_bar_s_island() {
    let _alone = alone();
    let top = "launcher = { position = { horizontal = Position.Top } }";
    for source in [short_bar("", ""), short_bar(r#""launcher""#, top)] {
        let mut shell = shell_on_dp1(&source);
        shell.message("launcher open");
        for _ in 0..30 {
            play(&mut shell, 0.05);
            assert_eq!(shell.popup.as_ref().unwrap().pose().island, 1.0, "{source}");
        }
        let half = width() / 2.0;
        let (x0, y0, x1, _) = card_rect(&shell);
        assert_eq!((x0, y0, x1), (960.0 - half, 0.0, 960.0 + half), "{source}");
    }
}

/// To the commands' rows after a `:`, and back to fewer as more is typed, a
/// little at each frame and never past them, in the bar's place all the way.
#[test]
fn the_launcher_s_island_grows_with_its_list() {
    let _alone = alone();
    let mut shell = shell_on_dp1(&short_bar("", ""));
    shell.message("launcher open");
    play(&mut shell, 1.5);
    let mut bottoms = |typed: &str| -> Vec<f32> {
        typing(&mut shell, typed);
        let frames = (0..60).map(|_| {
            play(&mut shell, 1.0 / 60.0);
            assert_eq!(shell.popup.as_ref().unwrap().pose().island, 1.0, "{typed}");
            assert_eq!(card_rect(&shell).1, 0.0, "{typed}");
            drawn_box(&shell)[1].y.round()
        });
        let drawn: Vec<f32> = frames.collect();
        assert_eq!(drawn[59], card_rect(&shell).3, "{typed}");
        drawn
    };
    let (longer, shorter) = (bottoms(":"), bottoms("hud"));
    assert!(
        longer.is_sorted() && longer[59] > 2.0 * longer[0],
        "{longer:?}"
    );
    assert!(shorter.is_sorted_by(|a, b| a >= b), "{shorter:?}");
    assert!(shorter[0] > 2.0 * shorter[59], "{shorter:?}");
}

#[test]
fn a_dropped_launcher_shorter_than_the_bar_hangs_below_it() {
    let _alone = alone();
    let mut shell = shell_on_dp1(&clock_and("bar = { length = 600 }"));
    shell.message("launcher open");
    play(&mut shell, 1.5);
    assert_eq!(shell.popup.as_ref().unwrap().pose().island, 0.0);
    assert_eq!(card_rect(&shell).1, 44.0);
}

// ── The field's room ─────────────────────────────────────────────────────────

/// The bar the user reported the field pushing its widgets into the middle
/// part on, its launcher in the first part with `room`, and more `settings`
/// for the launcher.
fn users_bar(room: &str, settings: &str) -> String {
    format!(
        r#"return {{ widgets = {{
            left = {{ "os", "spacer", "system", "gpu", "disks", "spacer", "launcher", "layout" }},
            center = {{ "spacer", "updates", "workspaces", "spacer" }},
            right = {{ "tray", "spacer", "bluetooth", "sound", "network", "net", "notifications",
                "clock", "power" }},
        }}, launcher = {{ room = Room.{room}, {settings} }} }}"#
    )
}

/// DP-1's bar in `shell`, its surface's size, and the place of its
/// launcher on it.
fn bar_in(shell: &Shell) -> (&Panel, (f32, f32), usize) {
    let m = &shell.monitors[&DP1];
    let p = &m.screen.panels[0];
    let k = (p.components.iter())
        .position(|c| matches!(c, Component::Launcher(_)))
        .unwrap();
    (p, p.size(m.size()), k)
}

/// Where component `k` starts and ends along the bar, which has no
/// capsules.
fn ends(p: &Panel, k: usize, size: (f32, f32)) -> (f32, f32) {
    let (middle, half) = (p.middle(k, size).0, p.components[k].length() / 2.0);
    (middle - half, middle + half)
}

/// Where launcher `k`'s field, fully open, starts and ends along the bar.
fn field(p: &Panel, k: usize, size: (f32, f32)) -> (f32, f32) {
    let middle = p.middle(k, size).0;
    let (r0, r1) = p.field_room(k, size).unwrap();
    (middle + r0, middle + r1)
}

/// The first component of part `part`, a spacer too.
fn first_of(p: &Panel, part: Part) -> usize {
    p.parts.iter().position(|&q| q == part).unwrap()
}

fn width() -> f32 {
    Config::default().launcher.width
}

/// From the launcher's start, over the layout after it, and no further than
/// a gap short of the middle part's first spacer, though `width` would reach
/// past it; and `width` long where that is shorter.
#[test]
fn with_room_rest_the_field_stops_short_of_the_next_part() {
    let shell = shell_on_dp1(&users_bar("Rest", ""));
    let (p, size, k) = bar_in(&shell);
    let (start, _) = ends(p, k, size);
    let (next, _) = ends(p, first_of(p, Part::Middle), size);
    assert!(start + width() > next - GAP, "{start} {next}");
    assert_eq!(field(p, k, size), (start, next - GAP));
    let shell = shell_on_dp1(&users_bar("Rest", "width = 160"));
    let (p, size, k) = bar_in(&shell);
    assert_eq!(field(p, k, size), (start, start + 160.0));
}

#[test]
fn with_room_over_the_field_is_its_full_width_over_the_next_part() {
    let shell = shell_on_dp1(&users_bar("Over", ""));
    let (p, size, k) = bar_in(&shell);
    let (start, _) = ends(p, k, size);
    let (_, updates) = ends(p, first_of(p, Part::Middle) + 1, size);
    let (f0, f1) = field(p, k, size);
    assert_eq!((f0, f1), (start, start + width()));
    assert!(f1 > updates, "{f1} {updates}");
}

/// From where the bar's first widget starts, over the whole first part,
/// whatever `width` is.
#[test]
fn with_room_part_the_field_runs_from_its_part_s_start_to_the_next() {
    for width in ["", "width = 160"] {
        let shell = shell_on_dp1(&users_bar("Part", width));
        let (p, size, k) = bar_in(&shell);
        let (first, _) = ends(p, 0, size);
        let (next, _) = ends(p, first_of(p, Part::Middle), size);
        assert_eq!(field(p, k, size), (first, next - GAP), "{width}");
    }
}

/// From the launcher's end, toward the bar's middle, the end part's own
/// widgets in its way.
#[test]
fn from_the_end_part_the_field_grows_left() {
    let bar = |room: &str| {
        format!(
            r#"return {{ widgets = {{ left = {{}}, center = {{ "os" }},
                right = {{ "sound", "launcher", "clock" }} }},
                launcher = {{ room = Room.{room} }} }}"#
        )
    };
    let shell = shell_on_dp1(&bar("Rest"));
    let (p, size, k) = bar_in(&shell);
    let (_, end) = ends(p, k, size);
    assert_eq!(field(p, k, size), (end - width(), end));
    let shell = shell_on_dp1(&bar("Part"));
    let (p, size, k) = bar_in(&shell);
    let (_, os) = ends(p, first_of(p, Part::Middle), size);
    let (_, last) = ends(p, p.components.len() - 1, size);
    assert_eq!(field(p, k, size), (os + GAP, last));
}

/// Round its middle while it fits between the parts on either side, and
/// moved off the start part's widgets where it doesn't, still `width` long.
#[test]
fn from_the_middle_part_the_field_grows_both_ways_and_keeps_off_the_other_parts() {
    let bar = |left: &str, settings: &str| {
        format!(
            r#"return {{ widgets = {{ left = {{ {left} }}, center = {{ "launcher" }},
                right = {{ "clock" }} }}, launcher = {{ {settings} }} }}"#
        )
    };
    let shell = shell_on_dp1(&bar(r#""os""#, ""));
    let (p, size, k) = bar_in(&shell);
    let middle = p.middle(k, size).0;
    let half = width() / 2.0;
    assert_eq!(field(p, k, size), (middle - half, middle + half));
    let wide = r#""os", "system", "gpu", "disks""#;
    let shell = shell_on_dp1(&bar(wide, "width = 800"));
    let (p, size, k) = bar_in(&shell);
    let (_, disks) = ends(p, first_of(p, Part::Middle) - 1, size);
    let (f0, f1) = field(p, k, size);
    assert!(
        p.middle(k, size).0 - 400.0 < disks,
        "the field fits round its middle"
    );
    assert_eq!((f0, f1), (disks + GAP, disks + GAP + 800.0));
    let shell = shell_on_dp1(&bar(wide, "room = Room.Part"));
    let (p, size, k) = bar_in(&shell);
    let (clock, _) = ends(p, k + 1, size);
    assert_eq!(field(p, k, size), (disks + GAP, clock - GAP));
}

/// Where each component's middle is on the bars of DP-1 and DP-3.
fn middles(shell: &Shell) -> Vec<(f32, f32)> {
    [DP1, DP3]
        .into_iter()
        .flat_map(|id| {
            let m = &shell.monitors[&id];
            let p = &m.screen.panels[0];
            let size = p.size(m.size());
            (0..p.components.len()).map(move |k| p.middle(k, size))
        })
        .collect()
}

/// Neither on the monitor it opens on nor on the other, opening, open or
/// closed again.
#[test]
fn an_open_field_moves_no_widget() {
    let _alone = alone();
    let mut shell = Shell::new(users_bar("Rest", ""));
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    let shut = middles(&shell);
    assert_eq!(shell.message("launcher open").text, "ok");
    for _ in 0..30 {
        // As drawing DP-1's bar does, so that a field that took room on the
        // bar would take it here.
        launcher::on_monitor(DP1);
        assert_eq!(middles(&shell), shut);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    shell.key(POPUP, Key::Escape);
    std::thread::sleep(std::time::Duration::from_millis(250));
    assert_eq!(middles(&shell), shut);
}

/// The launcher, then the OS and the power button, which its field covers,
/// and the updates and the notifications, which it doesn't, all of which
/// draw the same at every frame, so that a shape is found again at every
/// frame by where it is.
const COVERING: &str = r#"return { widgets = { left = { "launcher", "os", "power" },
    center = { "updates" }, right = { "notifications" } } }"#;

/// The opacity of the shapes `shut` holds that `open` holds again, where
/// they are, in their colour: none for a shape it doesn't.
fn again(shut: &Scene, open: &Scene) -> Vec<Option<u8>> {
    (shut.shapes.iter())
        .map(|s| {
            let (bounds, c) = (s.bounds(), s.color());
            (open.shapes.iter())
                .find(|o| {
                    let d = o.color();
                    o.bounds() == bounds && (d.r, d.g, d.b) == (c.r, c.g, c.b)
                })
                .map(|o| o.color().a)
        })
        .collect()
}

/// Out as it opens and in again as it closes, a frame at a time, while
/// every other widget stays as it was. The launcher's own glass gives way
/// to the field.
#[test]
fn the_widgets_the_field_covers_fade_as_it_opens_and_no_other() {
    let _alone = alone();
    let mut shell = shell_on_dp1(COVERING);
    let on = panel_on(&mut shell);
    let ((f0, f1), glass) = {
        let (p, size, k) = bar_in(&shell);
        (field(p, k, size), ends(p, k, size))
    };
    let shut = paint(&mut shell, on);
    let mid: Vec<f32> = (shut.shapes.iter())
        .map(|s| {
            let [a, b] = s.bounds();
            (a.x + b.x) / 2.0
        })
        .collect();
    assert_eq!(f0, glass.0, "the field starts at the glass");
    let covered: Vec<bool> = mid.iter().map(|&x| x > glass.1 && x < f1).collect();
    assert!(
        covered.iter().any(|&c| c),
        "the OS and the power button draw"
    );
    let others: Vec<usize> = (0..mid.len())
        .filter(|&i| !covered[i] && !(glass.0..=glass.1).contains(&mid[i]))
        .collect();
    assert!(!others.is_empty(), "the updates and the notifications draw");
    let alpha: Vec<u8> = shut.shapes.iter().map(|s| s.color().a).collect();
    // The covered shapes' opacity at each frame, as a share of their own.
    let frames = |shell: &mut Shell, until: std::time::Duration| {
        let start = Instant::now();
        let mut shares = Vec::new();
        while start.elapsed() < until {
            let found = again(&shut, &paint(shell, on));
            for &i in &others {
                assert_eq!(found[i], Some(alpha[i]), "shape {i}, not covered");
            }
            let share = (0..mid.len())
                .filter(|&i| covered[i])
                .map(|i| found[i].map_or(0.0, |a| a as f32 / alpha[i] as f32))
                .fold(0.0, f32::max);
            shares.push(share);
        }
        shares
    };
    assert_eq!(shell.message("launcher open").text, "ok");
    let opening = frames(&mut shell, std::time::Duration::from_millis(300));
    shell.key(POPUP, Key::Escape);
    let closing = frames(&mut shell, std::time::Duration::from_millis(250));
    let steady = |shares: &[f32], rising: bool| {
        (shares.windows(2)).all(|w| if rising { w[1] >= w[0] } else { w[1] <= w[0] })
    };
    assert!(steady(&opening, false), "{opening:?}");
    assert_eq!(opening.last(), Some(&0.0), "{opening:?}");
    assert!(steady(&closing, true), "{closing:?}");
    assert_eq!(closing.last(), Some(&1.0), "{closing:?}");
    let partly = |shares: &[f32]| shares.iter().any(|&s| s > 0.0 && s < 1.0);
    assert!(
        partly(&opening) || partly(&closing),
        "{opening:?} {closing:?}"
    );
}

/// The launcher, whose field, as short as it can be, ends over the
/// system's figures after it, and the clock at the bar's end.
const OVER_THE_SYSTEM: &str = r#"return { widgets = { left = { "launcher", "system" },
    center = {}, right = { "clock" } }, launcher = { room = Room.Over, width = 160 } }"#;

/// Anywhere on the open field a press is the launcher's, and on what the
/// field covers past its end, nobody's; once the field has closed, each
/// widget's again.
#[test]
fn a_click_on_a_hidden_widget_finds_nothing_and_on_the_field_the_launcher() {
    let _alone = alone();
    let mut shell = shell_on_dp1(OVER_THE_SYSTEM);
    let surface = panel_surface(&mut shell);
    let (f1, system, clock) = {
        let (p, size, k) = bar_in(&shell);
        let (_, f1) = field(p, k, size);
        (f1, ends(p, k + 1, size), p.middle(k + 2, size))
    };
    assert!(system.0 < f1 && f1 < system.1, "{system:?} {f1}");
    let y = clock.1;
    let on = |shell: &Shell, x: f32| (shell.widget_at(DP1, surface, (x, y))).map(|(name, ..)| name);
    let (under, past) = ((system.0 + f1) / 2.0, (f1 + system.1) / 2.0);
    assert_eq!(on(&shell, under), Some("system"));
    assert_eq!(on(&shell, past), Some("system"));
    assert_eq!(shell.message("launcher open").text, "ok");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(on(&shell, under), Some(launcher::NAME));
    assert_eq!(on(&shell, f1 - 0.5), Some(launcher::NAME));
    assert_eq!(on(&shell, past), None);
    assert_eq!(on(&shell, clock.0), Some("clock"));
    shell.key(POPUP, Key::Escape);
    std::thread::sleep(std::time::Duration::from_millis(250));
    assert_eq!(on(&shell, under), Some("system"));
    assert_eq!(on(&shell, past), Some("system"));
}

/// Hung from the launcher, its card's middle is the field's, a gap short of
/// the middle part on the user's bar rather than under the glass.
#[test]
fn the_list_hangs_under_the_middle_of_the_field_s_room() {
    let _alone = alone();
    let mut shell = shell_on_dp1(&users_bar("Rest", ""));
    let (f0, f1) = {
        let (p, size, k) = bar_in(&shell);
        field(p, k, size)
    };
    assert_eq!(shell.message("launcher open").text, "ok");
    play(&mut shell, 1.0);
    let (x0, _, x1, _) = card_rect(&shell);
    assert!(
        ((x0 + x1) / 2.0 - (f0 + f1) / 2.0).abs() <= 1.0,
        "{x0} {x1}, {f0} {f1}"
    );
}

/// As the shell finds them as the line opens: `layout` without Hyprland,
/// whose Enter leaves the line open with what is typed; with Hyprland, it
/// runs and the line closes.
#[test]
fn the_command_line_opens_with_the_rows_that_can_t_run_crossed() {
    let _alone = alone();
    let mut shell = shell_on_dp1(LAUNCHER);
    run(&mut shell, "layout");
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    assert_eq!(shell.message("launcher").text, ":layout");
    shell.key(POPUP, Key::Escape);
    hyprland::stand_in(Desktop::sample());
    run(&mut shell, "layout");
    assert!(!shell.shows(Content::Widget(launcher::NAME)));
}
