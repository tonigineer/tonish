//! The bar thinning to its strip over a tiled window that fills its
//! monitor, in a made-up Hyprland desktop of DP-1 and DP-3, and at `tonish
//! msg bar`: the room and the surface it keeps, its motion, the strip's
//! rest, press and linger, the panels and notifications that hang from it,
//! and the message's answers.

use std::time::Duration;

use super::*;
use crate::hyprland::{Client, Gaps, Monitor, Workspace};
use crate::shell::hide::{LINGER, REST};
use crate::widgets::notifications::server::{self, Serving};

/// The workspaces at the bar's start and the clock at its end, with
/// `bar.hide` as `hide` says.
fn bar_hiding(hide: &str, fields: &str) -> String {
    format!(
        r#"return {{ bar = {{ hide = Hide.{hide} }},
            widgets = {{ left = {{ "workspaces" }}, center = {{}}, right = {{ "clock" }} }},
            {fields} }}"#
    )
}

/// The shipped bar's room at the top, and its strip's.
const BAR: i32 = 44;
const STRIP: i32 = 6;

/// Hyprland's desktop, read at the next nudge: DP-1, with the focus,
/// showing workspace `shown`, and DP-3 to its right showing 9, each
/// keeping the bar's room at its top, with the user's gaps; workspace 1
/// tiling as master and the others as scrolling. On each monitor named in
/// `filled`, a lone tiled window fills the room, and on the others two
/// half columns stand side by side; on those in `fullscreen`, the first
/// window covers the monitor.
fn desktop(shown: i64, filled: &[&str], fullscreen: &[&str]) {
    let monitor = |id: i64, name: &str, workspace: i64| Monitor {
        id,
        name: name.into(),
        focused: id == 0,
        workspace,
        special: None,
        fullscreen: fullscreen.contains(&name),
        app_fullscreen: fullscreen.contains(&name),
        reserved: [BAR as f32, 0.0, 0.0, 0.0],
        x: id as f32 * 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    let monitors = vec![monitor(0, "DP-1", shown), monitor(1, "DP-3", 9)];
    let workspaces = [(1, "DP-1"), (2, "DP-1"), (9, "DP-3")]
        .map(|(id, monitor)| Workspace {
            id,
            name: id.to_string(),
            monitor: monitor.into(),
            windows: 1,
            special: false,
            title: String::new(),
            layout: if id == 1 { "master" } else { "scrolling" }.into(),
        })
        .to_vec();
    let window = |m: &Monitor, (x, w): (f32, f32)| Client {
        address: format!("{}{x}", m.name),
        class: "kitty".into(),
        title: "kitty".into(),
        pid: 0,
        workspace: m.workspace,
        monitor: m.id,
        // Inside the room, the outer gap and the border.
        at: (m.x + x, BAR as f32 + 12.0),
        size: (w, 1080.0 - BAR as f32 - 24.0),
        floating: false,
        urgent: false,
        focus: 0,
    };
    let mut clients = Vec::new();
    for m in &monitors {
        let mut windows = if filled.contains(&m.name.as_str()) {
            vec![window(m, (12.0, 1896.0))]
        } else {
            vec![window(m, (16.0, 938.0)), window(m, (966.0, 938.0))]
        };
        if m.fullscreen {
            (windows[0].at, windows[0].size) = ((m.x, 0.0), (1920.0, 1080.0));
        }
        clients.extend(windows);
    }
    hyprland::stand_in(Desktop {
        monitors,
        workspaces,
        clients,
        gaps: Gaps {
            outer: [10.0; 4],
            inner: [4.0; 4],
            border: 2.0,
        },
        ..Desktop::default()
    });
}

/// DP-1 showing workspace 1, with windows filling those monitors named in
/// `filled`.
fn maximised(filled: &[&str]) {
    desktop(1, filled, &[]);
}

/// Hyprland read again, as after an event.
fn read(shell: &mut Shell, filled: &[&str]) {
    maximised(filled);
    shell.to_redraw();
}

/// Settings `source` on DP-1 and DP-3, after Hyprland's first reading,
/// with windows filling those monitors named in `filled`.
fn hiding(source: &str, filled: &[&str]) -> Shell {
    maximised(filled);
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell.to_redraw();
    shell.to_reshape();
    shell
}

/// As [`hiding`] with `Hide.Maximised`, DP-1's window filling it, and its
/// bar thinned all the way.
fn thinned() -> Shell {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    shell
}

/// The bar's surface on monitor `id`: how deep it is, and the room it
/// keeps.
fn bar_of(shell: &mut Shell, id: OutputId) -> (i32, i32) {
    let s = spec(shell, id, "panel").unwrap();
    (s.size.1 as i32, s.exclusive)
}

/// How far monitor `id`'s bar is drawn toward its strip.
fn drawn(shell: &Shell, id: OutputId) -> f32 {
    shell.monitors[&id].screen.bar().unwrap().thinning.drawn
}

/// The bar's frames on monitor `id` at 60 Hz for `seconds`, each at the
/// size its surface is listed at then, the engine asking what to draw
/// after each; the last left in the returned scene.
fn play_bar(shell: &mut Shell, id: OutputId, seconds: f32) -> Scene {
    let mut scene = Scene::new();
    let start = Instant::now();
    for i in 0..=(seconds * 60.0) as u32 {
        let specs = specs(shell, id);
        let si = specs.iter().position(|s| s.name == "panel").unwrap();
        let size = match specs[si].size {
            (0, h) => (1920.0, h as f32),
            (w, h) => (w as f32, h as f32),
        };
        scene.clear();
        let mut paint = Paint {
            scene: &mut scene,
            size,
            scale: 1.0,
            time: start + Duration::from_secs_f32(i as f32 / 60.0),
        };
        shell.draw(id, SurfaceId(si), &mut paint);
        shell.to_redraw();
    }
    scene
}

/// Whether `when` lies `after` past `from`, or later by no more than the
/// time a test takes.
fn soon_after(when: Instant, from: Instant, after: Duration) -> bool {
    let due = from + after;
    when >= due && when - due < Duration::from_millis(100)
}

/// The pointer onto DP-1's bar at `at`, as the engine tells it.
fn onto_bar(shell: &mut Shell, at: (f32, f32)) -> On {
    let bar = on(shell, DP1, "panel");
    shell.moved(bar, at);
    shell.to_redraw();
    bar
}

/// The pointer's rest on DP-1's strip, moved back by its time.
fn rested(shell: &mut Shell) {
    let h = shell.hiding.get_mut(&DP1).unwrap();
    h.pointer.as_mut().unwrap().0 -= REST;
    shell.to_redraw();
}

/// The scene's shapes that cover pixels as text and pictures do.
fn written(scene: &Scene) -> usize {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .count()
}

/// The scene's dots, as small as the strip's.
fn dots(scene: &Scene) -> usize {
    (scene.shapes.iter())
        .filter(|s| {
            let [p0, p1] = s.bounds();
            p1.x - p0.x <= 4.0 && p1.y - p0.y <= 4.0
        })
        .count()
}

// ── Hiding ───────────────────────────────────────────────────────────────────

/// DP-1 shows a window filling it, and DP-3 two half columns.
#[test]
fn over_a_maximised_window_the_bar_thins_to_its_strip_and_keeps_its_room_alone() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    assert_eq!(bar_of(&mut shell, DP3), (BAR, BAR));
}

#[test]
fn with_hide_never_a_maximised_window_leaves_the_bar_as_it_is() {
    let mut shell = hiding(&bar_hiding("Never", ""), &["DP-1", "DP-3"]);
    play_bar(&mut shell, DP1, 0.5);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert!(shell.hiding.is_empty());
    assert!(!hyprland::sizes_followed());
}

/// And once it has, it is as it was before it ever hid.
#[test]
fn the_bar_comes_back_as_no_window_is_maximised_any_more() {
    let mut shell = thinned();
    read(&mut shell, &[]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert!(shell.hiding.is_empty());
}

/// The screen made again for the new settings keeps how far the bar has
/// thinned, rather than coming back and thinning again.
#[test]
fn a_settings_change_keeps_a_thinned_bar_thinned() {
    let saved = Saved::new("hide-kept", &bar_hiding("Maximised", ""));
    maximised(&["DP-1"]);
    let mut shell = saved.shell();
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    let changed = bar_hiding("Maximised", "corners = { radius = 16 }");
    assert!(saved.save(&mut shell, &changed));
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    assert_eq!(drawn(&shell, DP1), 1.0);
}

#[test]
fn turning_hide_on_thins_the_bar_over_a_window_maximised_already() {
    let saved = Saved::new("hide-on", &bar_hiding("Never", ""));
    maximised(&["DP-1"]);
    let mut shell = saved.shell();
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert!(saved.save(&mut shell, &bar_hiding("Maximised", "")));
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP), "its room at once");
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

/// The frame's edge is deeper than the strip, which would leave a step in
/// it: the bar's surface and the room the frame keeps at the top are the
/// edge's, and the frame's tiles below the bar start there.
#[test]
fn with_a_frame_the_bar_thins_into_the_frame_s_edge() {
    let framed = bar_hiding("Maximised", "frame = { width = 8 }");
    let mut shell = hiding(&framed, &["DP-1"]);
    let m = &shell.monitors[&DP1];
    let edge = m.screen.frame.as_ref().unwrap().inner_edge();
    assert!(edge > STRIP as f32 && edge < BAR as f32, "{edge}");
    let specs = specs(&mut shell, DP1);
    let bar = specs.iter().find(|s| s.name == "panel").unwrap();
    assert_eq!(bar.size.1 as f32, edge);
    let top = (specs.iter())
        .find(|s| s.name == "room" && s.anchor == engine::Anchor::TOP)
        .unwrap();
    assert_eq!(top.exclusive as f32, edge.ceil());
    let m = &shell.monitors[&DP1];
    let tiles = &m.screen.layout(m.size()).unwrap().tiles;
    let below = (tiles.iter()).map(|t| t.rect[0].y).filter(|&y| y > 0.0);
    assert_eq!(below.fold(f32::INFINITY, f32::min), edge);
}

/// As `layout` fits them to the bar's thickness: a shorter bar's concave
/// corners, 14 deep, would otherwise hang past a strip 6 deep.
#[test]
fn a_thinned_bar_s_corners_fit_its_strip() {
    let short = r#"return {
        bar = { hide = Hide.Maximised, length = 1000, radius = 12, inverse_radius = 14 },
        shadow = { strength = 0 },
        widgets = { left = { "workspaces" }, center = {}, right = { "clock" } } }"#;
    let mut shell = hiding(short, &["DP-1"]);
    let strip = play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    let deepest = (strip.shapes.iter()).fold(0.0f32, |d, s| d.max(s.bounds()[1].y));
    assert!(deepest <= STRIP as f32, "{deepest}");
}

#[test]
fn a_thinned_bar_draws_its_body_and_its_dots_and_no_widget() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    let bar = on(&mut shell, DP1, "panel");
    let whole = paint(&mut shell, bar);
    assert!(written(&whole) > 0);
    assert_eq!(dots(&whole), 0);
    let strip = play_bar(&mut shell, DP1, 1.0);
    assert_eq!(written(&strip), 0);
    // DP-1's workspaces, 1 and 2.
    assert_eq!(dots(&strip), 2);
    assert!(strip.shapes.len() > 2, "and the body");
}

/// A widget under the pointer on the strip starts no hover, and a press
/// there opens no panel: neither shows.
#[test]
fn the_strip_takes_no_hover_and_no_press() {
    let mut shell = thinned();
    let clock = widget_on_bar(&mut shell, "clock");
    let bar = onto_bar(&mut shell, (clock.0, 3.0));
    assert!(shell.resting.is_none());
    shell.pressed(bar, (clock.0, 3.0), Button::Left);
    shell.released(bar, (clock.0, 3.0), Button::Left);
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_none(), "nor once the bar is out");
}

/// Fullscreen covers the bar, and its window covers the room either way:
/// half columns into fullscreen and out leave the bar out, and a window
/// filling the monitor into fullscreen and out leaves it thinned.
#[test]
fn under_a_fullscreen_window_the_bar_stays_as_it_was() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    desktop(1, &[], &["DP-1"]);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    read(&mut shell, &[]);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    let mut shell = thinned();
    desktop(1, &["DP-1"], &["DP-1"]);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    read(&mut shell, &["DP-1"]);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

#[test]
fn following_the_sizes_starts_and_stops_with_hide_maximised() {
    let saved = Saved::new("hide-sizes", &bar_hiding("Never", ""));
    let mut shell = saved.shell();
    assert!(!hyprland::sizes_followed());
    assert!(saved.save(&mut shell, &bar_hiding("Maximised", "")));
    assert!(hyprland::sizes_followed());
    assert!(saved.save(&mut shell, &bar_hiding("Never", "")));
    assert!(!hyprland::sizes_followed());
}

// ── Motion ───────────────────────────────────────────────────────────────────

/// So that Hyprland lays the window out once, while the bar thins on its
/// own surface.
#[test]
fn as_a_window_is_maximised_the_room_goes_at_once_and_the_surface_once_the_bar_has_thinned() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    read(&mut shell, &["DP-1"]);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 0.1);
    let part = drawn(&shell, DP1);
    assert!(part > 0.0 && part < 1.0, "{part}");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

#[test]
fn as_the_window_is_no_longer_maximised_the_room_comes_back_at_once_and_the_bar_grows_into_it() {
    let mut shell = thinned();
    read(&mut shell, &[]);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(drawn(&shell, DP1), 1.0);
    play_bar(&mut shell, DP1, 0.1);
    let part = drawn(&shell, DP1);
    assert!(part > 0.0 && part < 1.0, "{part}");
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 0.0);
}

/// The room stays the strip's, so the window doesn't move, and the
/// surface grows back at once for the bar to come out on.
#[test]
fn resting_on_the_strip_for_300_ms_brings_the_bar_out_over_the_window() {
    let mut shell = thinned();
    let came = Instant::now();
    onto_bar(&mut shell, (960.0, 3.0));
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP), "not at once");
    assert!(soon_after(shell.hide_due().unwrap(), came, REST));
    rested(&mut shell);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
}

/// As a pointer on its way to the window's tabs crosses it.
#[test]
fn passing_over_the_strip_brings_nothing() {
    let mut shell = thinned();
    let bar = onto_bar(&mut shell, (960.0, 3.0));
    shell.left(bar);
    assert_eq!(shell.hide_due(), None);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

#[test]
fn a_press_on_the_strip_brings_the_bar_out_at_once_and_presses_no_widget() {
    let mut shell = thinned();
    let clock = widget_on_bar(&mut shell, "clock");
    let bar = on(&mut shell, DP1, "panel");
    shell.moved(bar, (clock.0, 3.0));
    shell.pressed(bar, (clock.0, 3.0), Button::Left);
    shell.released(bar, (clock.0, 3.0), Button::Left);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_none(), "nor once the bar is out");
}

#[test]
fn the_bar_thins_again_600_ms_after_the_pointer_has_left_it() {
    let mut shell = thinned();
    let bar = onto_bar(&mut shell, (960.0, 3.0));
    rested(&mut shell);
    play_bar(&mut shell, DP1, 1.0);
    shell.left(bar);
    let left = Instant::now();
    shell.to_redraw();
    assert!(soon_after(shell.hide_due().unwrap(), left, LINGER));
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP), "not at once");
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

#[test]
fn coming_back_within_600_ms_keeps_the_bar_out() {
    let mut shell = thinned();
    let bar = onto_bar(&mut shell, (960.0, 3.0));
    rested(&mut shell);
    play_bar(&mut shell, DP1, 1.0);
    shell.left(bar);
    shell.to_redraw();
    onto_bar(&mut shell, (960.0, 20.0));
    assert_eq!(shell.hide_due(), None);
    assert_eq!(shell.hiding[&DP1].away, None);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
}

/// Without the setting, the bar drawn halfway, as the frames of a motion
/// draw it.
#[test]
fn halfway_the_widgets_are_faded_and_the_dots_gone() {
    let mut shell = hiding(&bar_hiding("Never", ""), &[]);
    let bar = on(&mut shell, DP1, "panel");
    let whole = paint(&mut shell, bar);
    let at = |shell: &mut Shell, share: f32| {
        let b = shell
            .monitors
            .get_mut(&DP1)
            .unwrap()
            .screen
            .bar_mut()
            .unwrap();
        b.thinning.drawn = share;
    };
    at(&mut shell, 0.5);
    let half = paint(&mut shell, bar);
    assert_eq!(written(&half), written(&whole));
    let strongest = |scene: &Scene| {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.color().a)
            .max()
            .unwrap()
    };
    assert!(strongest(&half) * 20 < strongest(&whole), "faded");
    assert_eq!(dots(&half), 0);
}

#[test]
fn a_thinned_bar_at_rest_asks_for_no_frames() {
    let mut shell = thinned();
    let bar = on(&mut shell, DP1, "panel");
    assert!(!shell.animating(bar));
    assert_eq!(shell.hide_due(), None);
    assert!(!redraws(&mut shell, bar));
}

/// The frame's tiles draw the bar's body, which would have to move with
/// them as one.
#[test]
fn with_a_frame_the_bar_thins_and_comes_out_at_once() {
    let framed = bar_hiding("Maximised", "frame = { width = 8 }");
    let mut shell = hiding(&framed, &[]);
    read(&mut shell, &["DP-1"]);
    let bar = on(&mut shell, DP1, "panel");
    assert!(!shell.animating(bar));
    assert_eq!(drawn(&shell, DP1), 1.0);
    let thin = bar_of(&mut shell, DP1).0;
    assert!(thin < BAR, "{thin}");
    shell.pressed(bar, (960.0, 3.0), Button::Left);
    assert!(!shell.animating(bar));
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert_eq!(bar_of(&mut shell, DP1).0, BAR);
}

// ── Panels and notifications ─────────────────────────────────────────────────

/// Opened from a message, as from a key, it waits for the bar to come out,
/// rather than hang from an edge the bar hasn't reached yet.
#[test]
fn a_panel_asked_for_on_a_thinned_bar_opens_once_the_bar_is_out() {
    let mut shell = thinned();
    shell.message("clock open");
    assert!(shell.popup.is_none());
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 0.05);
    assert!(shell.popup.is_none(), "not while the bar comes out");
    play_bar(&mut shell, DP1, 1.0);
    let card = shell.popup.as_ref().expect("the clock's panel");
    assert!(!card.closing());
}

/// As a key pressed twice for its toggle, before the bar is out: the bar
/// thins again after the linger, as after a card has folded.
#[test]
fn closing_a_panel_that_waits_for_the_bar_keeps_it_from_opening() {
    let mut shell = thinned();
    assert_eq!(shell.message("clock toggle").text, "opened");
    assert_eq!(shell.message("clock toggle").text, "closed");
    shell.message("clock open");
    shell.message("clock close");
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_none());
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

#[test]
fn the_bar_stays_out_while_a_card_hangs_from_it_and_thins_600_ms_after_it_folds() {
    let mut shell = thinned();
    shell.message("clock open");
    play_bar(&mut shell, DP1, 1.0);
    play(&mut shell, 1.5);
    assert!(shell.popup.is_some());
    // Long past the linger, the card still hanging.
    *shell
        .hiding
        .get_mut(&DP1)
        .unwrap()
        .away
        .get_or_insert(Instant::now()) -= LINGER * 2;
    shell.to_redraw();
    assert_eq!(shell.hiding[&DP1].away, None);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    shell.message("clock close");
    play(&mut shell, 1.5);
    let folded = Instant::now();
    shell.to_redraw();
    assert!(soon_after(shell.hide_due().unwrap(), folded, LINGER));
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

/// Settings `source` on DP-1 and DP-3, DP-1's window filling it, tonish
/// serving the notifications, and one sent.
fn noted(source: &str) -> Shell {
    let mut shell = hiding(source, &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    server::stand_in(0, server::sample("Mail", "Hi"));
    shell.to_redraw();
    shell
}

/// And doesn't bring the bar out.
#[test]
fn a_notification_hangs_from_the_strip() {
    let mut shell = noted(&bar_hiding("Maximised", ""));
    assert_eq!(shell.column.as_ref().unwrap().output, DP1);
    let column = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(column.margin.0, STRIP);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

#[test]
fn the_column_hangs_from_the_bar_s_edge_while_the_bar_is_out() {
    let mut shell = noted(&bar_hiding("Maximised", ""));
    let bar = on(&mut shell, DP1, "panel");
    shell.pressed(bar, (960.0, 3.0), Button::Left);
    assert!(shell.to_reshape());
    let column = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(column.margin.0, BAR);
}

/// Switching to workspace 2, which scrolls where 1 is master, with a
/// window filling the monitor: the layout widget's hover would hang from a
/// bar that has gone.
#[test]
fn no_widget_announces_a_change_on_a_thinned_bar() {
    let layout = r#"return { bar = { hide = Hide.Maximised },
        widgets = { left = {}, center = { "layout" }, right = { "clock" } } }"#;
    let mut shell = hiding(layout, &[]);
    desktop(2, &["DP-1"], &[]);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    assert_eq!(shell.announced, None);
    assert!(shell.popup.is_none());
}

/// Where the pointer rests as the window comes, as after a click on the
/// workspace that holds it, the bar stays out until the pointer leaves.
#[test]
fn the_pointer_on_the_bar_as_a_window_is_maximised_holds_it_out() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    let bar = onto_bar(&mut shell, (100.0, 20.0));
    read(&mut shell, &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    shell.left(bar);
    shell.to_redraw();
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

// ── Message ──────────────────────────────────────────────────────────────────

#[test]
fn bar_reveal_brings_the_bar_out_over_a_maximised_window_until_bar_hide() {
    let mut shell = thinned();
    assert_eq!(shell.message("bar reveal").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(shell.hide_due(), None, "no linger");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    assert_eq!(shell.message("bar hide").text, "hidden");
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
}

/// On sway too, where nothing is maximised, until revealed.
#[test]
fn bar_hide_with_no_window_maximised_thins_the_bar_and_gives_windows_its_room() {
    let mut shell = shell_on_dp1(&bar_hiding("Never", ""));
    assert_eq!(shell.message("bar hide").text, "hidden");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (STRIP, STRIP));
    assert_eq!(shell.message("bar reveal").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(shell.message("bar").text, "shown");
}

#[test]
fn bar_toggle_does_what_the_bar_is_not_and_says_which() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("bar toggle").text, "hidden");
    assert_eq!(bar_of(&mut shell, DP1).1, STRIP);
    assert_eq!(shell.message("bar toggle").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1).1, BAR);
    let mut shell = thinned();
    assert_eq!(shell.message("bar toggle").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, STRIP));
    assert_eq!(shell.message("bar toggle").text, "hidden");
}

/// Revealed is out over a window that keeps the room, and a peek counts.
#[test]
fn bar_alone_says_shown_hidden_or_revealed() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    assert_eq!(shell.message("bar").text, "shown");
    read(&mut shell, &["DP-1"]);
    assert_eq!(shell.message("bar show").text, "hidden");
    let bar = on(&mut shell, DP1, "panel");
    shell.pressed(bar, (960.0, 3.0), Button::Left);
    assert_eq!(shell.message("bar").text, "revealed");
    assert_eq!(shell.message("bar reveal").text, "revealed");
}

/// `hide` lasts until a window fills the monitor or no longer does, and
/// `reveal` over one until it no longer does.
#[test]
fn a_message_s_choice_lasts_until_the_setting_s_answer_changes() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    shell.message("bar hide");
    read(&mut shell, &[]);
    assert_eq!(shell.message("bar").text, "hidden", "the same answer");
    read(&mut shell, &["DP-1"]);
    read(&mut shell, &[]);
    assert_eq!(shell.message("bar").text, "shown");
    read(&mut shell, &["DP-1"]);
    shell.message("bar reveal");
    read(&mut shell, &["DP-1"]);
    assert_eq!(shell.message("bar").text, "revealed");
    read(&mut shell, &[]);
    read(&mut shell, &["DP-1"]);
    assert_eq!(shell.message("bar").text, "hidden");
}

/// Hyprland's focused monitor, rather than the first.
#[test]
fn the_message_answers_on_the_focused_monitor() {
    let mut shell = hiding(&bar_hiding("Never", ""), &[]);
    let mut d = hyprland::desktop().unwrap();
    d.monitors[0].focused = false;
    d.monitors[1].focused = true;
    hyprland::stand_in(d);
    shell.to_redraw();
    assert_eq!(shell.message("bar hide").text, "hidden");
    assert_eq!(bar_of(&mut shell, DP3).1, STRIP);
    assert_eq!(bar_of(&mut shell, DP1).1, BAR);
}
