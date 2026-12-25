//! The bar hiding over a tiled window that fills its monitor, in a
//! made-up Hyprland desktop of DP-1 and DP-3, and at `tonish msg bar`: the
//! room and the surface it keeps, its motion, the rest, press and linger on
//! the edge it leaves, the panels and notifications that hang from it, and
//! the message's answers.

use std::time::Duration;

use super::*;
use crate::hyprland::{Client, Gaps, Monitor, Workspace};
use crate::panel;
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

/// The shipped bar's room at the top, and the depth of the edge it leaves
/// once hidden, which keeps no room.
const BAR: i32 = 44;
const EDGE: i32 = panel::EDGE as i32;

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
/// bar hidden all the way.
fn hidden() -> Shell {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    shell
}

/// The bar's surface on monitor `id`: how deep it is, and the room it
/// keeps.
fn bar_of(shell: &mut Shell, id: OutputId) -> (i32, i32) {
    let s = spec(shell, id, "panel").unwrap();
    (s.size.1 as i32, s.exclusive)
}

/// How far monitor `id`'s bar is drawn toward hidden.
fn drawn(shell: &Shell, id: OutputId) -> f32 {
    shell.monitors[&id].screen.bar().unwrap().thinning.drawn
}

/// The bar's frames on monitor `id` at 60 Hz for `seconds`, each at the
/// size its surface is listed at then, the engine asking what to draw
/// after each; the last left in the returned scene.
fn play_bar(shell: &mut Shell, id: OutputId, seconds: f32) -> Scene {
    play_bar_watched(shell, id, seconds, |_, _| {})
}

/// As [`play_bar`], with `watch` given the shell after each frame, and
/// what the engine is then asked to draw.
fn play_bar_watched(
    shell: &mut Shell,
    id: OutputId,
    seconds: f32,
    mut watch: impl FnMut(&mut Shell, &Redraw),
) -> Scene {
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
        let redraw = shell.to_redraw();
        watch(shell, &redraw);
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

/// The pointer's rest on DP-1's hidden edge, moved back by its time.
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

/// DP-1's bar drawn `share` of the way toward hidden, as a frame of its
/// motion draws it.
fn drawn_at(shell: &mut Shell, share: f32) -> Scene {
    let b = (shell.monitors.get_mut(&DP1).unwrap().screen.bar_mut()).unwrap();
    b.thinning.drawn = share;
    let bar = on(shell, DP1, "panel");
    paint(shell, bar)
}

/// How far down the scene's opaque shapes reach: the bar's body and its
/// line, past faded widgets.
fn body_depth(scene: &Scene) -> f32 {
    (scene.shapes.iter())
        .filter(|s| s.color().a == 255)
        .fold(0.0f32, |d, s| d.max(s.bounds()[1].y))
}

// ── Hiding ───────────────────────────────────────────────────────────────────

/// DP-1 shows a window filling it, and DP-3 two half columns.
#[test]
fn over_a_maximised_window_the_bar_hides_and_keeps_no_room() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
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
    let mut shell = hidden();
    read(&mut shell, &[]);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert!(shell.hiding.is_empty());
}

/// The screen made again for the new settings keeps how far the bar has
/// hidden, rather than coming back and hiding again.
#[test]
fn a_settings_change_keeps_a_hidden_bar_hidden() {
    let saved = Saved::new("hide-kept", &bar_hiding("Maximised", ""));
    maximised(&["DP-1"]);
    let mut shell = saved.shell();
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    let changed = bar_hiding("Maximised", "corners = { radius = 16 }");
    assert!(saved.save(&mut shell, &changed));
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    assert_eq!(drawn(&shell, DP1), 1.0);
}

#[test]
fn turning_hide_on_hides_the_bar_over_a_window_maximised_already() {
    let saved = Saved::new("hide-on", &bar_hiding("Never", ""));
    maximised(&["DP-1"]);
    let mut shell = saved.shell();
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert!(saved.save(&mut shell, &bar_hiding("Maximised", "")));
    assert_eq!(bar_of(&mut shell, DP1), (BAR, 0), "its room at once");
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

/// Inside a frame without a gap, the frame's edge is the bar's body, and
/// anything thinner would leave a step in it: the bar's surface and the
/// room the frame keeps at the top are the edge's, and the frame's tiles
/// below the bar start there.
#[test]
fn with_a_frame_the_bar_thins_into_the_frame_s_edge() {
    let framed = bar_hiding("Maximised", "frame = { width = 8 }");
    let mut shell = hiding(&framed, &["DP-1"]);
    let m = &shell.monitors[&DP1];
    let edge = m.screen.frame.as_ref().unwrap().inner_edge();
    assert!(edge > EDGE as f32 && edge < BAR as f32, "{edge}");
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
/// corners, 14 deep, would otherwise hang past the bar as it folds, and
/// its last pixels, its line alone, would leave them a thickness below
/// none.
#[test]
fn the_bar_s_corners_fold_with_it() {
    let short = r#"return { border = 2,
        bar = { length = 1000, radius = 12, inverse_radius = 14 },
        shadow = { strength = 0 },
        widgets = { left = { "workspaces" }, center = {}, right = { "clock" } } }"#;
    let mut shell = hiding(short, &[]);
    let own = shell.monitors[&DP1].screen.bar().unwrap().own_depth();
    for share in [0.5, 0.9, 0.99] {
        let scene = drawn_at(&mut shell, share);
        let depth = own * (1.0 - share);
        let deepest = (scene.shapes.iter()).fold(0.0f32, |d, s| d.max(s.bounds()[1].y));
        assert!(deepest <= depth + 0.01, "{share}: {deepest} past {depth}");
    }
}

/// No body, no line, no shadow and no widget: nothing shows of it.
#[test]
fn a_hidden_bar_draws_nothing() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    let bar = on(&mut shell, DP1, "panel");
    let whole = paint(&mut shell, bar);
    assert!(written(&whole) > 0);
    let hidden = play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 1.0);
    assert!(hidden.shapes.is_empty(), "{}", hidden.shapes.len());
}

/// A spanning bar, as shipped, and a shorter one with corners that curve
/// into its edge alike: neither leaves a strip.
#[test]
fn a_bar_of_any_length_hides_completely() {
    let short = r#"return { bar = { hide = Hide.Maximised, length = 1000, inverse_radius = 14 },
        widgets = { left = { "workspaces" }, center = {}, right = { "clock" } } }"#;
    for source in [bar_hiding("Maximised", ""), short.to_string()] {
        let mut shell = hiding(&source, &["DP-1"]);
        let scene = play_bar(&mut shell, DP1, 1.0);
        assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0), "{source}");
        assert!(scene.shapes.is_empty(), "{source}");
    }
}

/// Where a pointer pushed against the monitor's edge finds it, rather than
/// a line some pixels in, and back past its gap once it comes out.
#[test]
fn a_hidden_bar_s_edge_lies_at_the_monitor_s_edge_whatever_its_gap() {
    let gapped = r#"return { bar = { hide = Hide.Maximised, gap = 8 },
        widgets = { left = { "workspaces" }, center = {}, right = { "clock" } } }"#;
    let mut shell = hiding(gapped, &["DP-1"]);
    let margin = |shell: &mut Shell| spec(shell, DP1, "panel").unwrap().margin.0;
    assert_eq!(margin(&mut shell), 8);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    assert_eq!(margin(&mut shell), 0);
    let bar = onto_bar(&mut shell, (960.0, 1.0));
    shell.pressed(bar, (960.0, 1.0), Button::Left);
    assert_eq!(margin(&mut shell), 8);
}

/// A widget under the pointer on the hidden edge starts no hover, and a
/// press there opens no panel: neither shows.
#[test]
fn the_hidden_edge_takes_no_hover_and_no_press() {
    let mut shell = hidden();
    let clock = widget_on_bar(&mut shell, "clock");
    let bar = onto_bar(&mut shell, (clock.0, 1.0));
    assert!(shell.resting.is_none());
    shell.pressed(bar, (clock.0, 1.0), Button::Left);
    shell.released(bar, (clock.0, 1.0), Button::Left);
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_none(), "nor once the bar is out");
}

/// Fullscreen covers the bar, and its window covers the room either way:
/// half columns into fullscreen and out leave the bar out, and a window
/// filling the monitor into fullscreen and out leaves it hidden.
#[test]
fn under_a_fullscreen_window_the_bar_stays_as_it_was() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    desktop(1, &[], &["DP-1"]);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    read(&mut shell, &[]);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    let mut shell = hidden();
    desktop(1, &["DP-1"], &["DP-1"]);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    read(&mut shell, &["DP-1"]);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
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

/// So that Hyprland lays the window out once, while the bar folds on its
/// own surface.
#[test]
fn as_a_window_is_maximised_the_room_goes_at_once_and_the_surface_once_the_bar_has_hidden() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    read(&mut shell, &["DP-1"]);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, 0));
    play_bar(&mut shell, DP1, 0.1);
    let part = drawn(&shell, DP1);
    assert!(part > 0.0 && part < 1.0, "{part}");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, 0));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

#[test]
fn as_the_window_is_no_longer_maximised_the_room_comes_back_at_once_and_the_bar_grows_into_it() {
    let mut shell = hidden();
    read(&mut shell, &[]);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(drawn(&shell, DP1), 1.0);
    play_bar(&mut shell, DP1, 0.1);
    let part = drawn(&shell, DP1);
    assert!(part > 0.0 && part < 1.0, "{part}");
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 0.0);
}

/// Hyprland's workspace slide in these tests: longer than any of them
/// takes, so that only a wait moved back by it ends.
const SLIDE: Duration = Duration::from_secs(10);

/// As [`hidden`], then switched to workspace 2, whose two half columns
/// leave the bar shown, while Hyprland slides for [`SLIDE`].
fn switched_away() -> Shell {
    let mut shell = hidden();
    hyprland::stand_in_slide(SLIDE);
    desktop(2, &[], &[]);
    shell.to_redraw();
    shell
}

/// The room and the surface come back at once, so that Hyprland lays the
/// new workspace's windows out once; the bar waits, still and asking for
/// no frames, until the window it hid over has slid out of view.
#[test]
fn after_a_workspace_switch_the_bar_comes_out_once_hyprland_s_slide_has_ended() {
    let mut shell = switched_away();
    let changed = hyprland::changed_at().unwrap();
    assert_eq!(shell.hide_due(), Some(changed + SLIDE));
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(shell.message("bar").text, "hidden");
    let bar = on(&mut shell, DP1, "panel");
    assert!(!shell.animating(bar));
    play_bar(&mut shell, DP1, 0.1);
    assert_eq!(drawn(&shell, DP1), 1.0, "not while Hyprland slides");
    *shell
        .hiding
        .get_mut(&DP1)
        .unwrap()
        .waiting
        .as_mut()
        .unwrap() -= SLIDE;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert!(shell.hiding.is_empty());
}

/// The window closed on the workspace shown slides nowhere.
#[test]
fn without_a_switch_of_workspace_the_bar_comes_out_at_once() {
    let mut shell = hidden();
    hyprland::stand_in_slide(SLIDE);
    read(&mut shell, &[]);
    assert_eq!(shell.hide_due(), None);
    assert_eq!(shell.message("bar").text, "shown");
}

#[test]
fn going_back_to_the_maximised_window_before_the_slide_ends_keeps_the_bar_hidden() {
    let mut shell = switched_away();
    read(&mut shell, &["DP-1"]);
    assert_eq!(shell.hide_due(), None);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 1.0);
}

/// As a key for the clock's panel pressed while Hyprland slides, or
/// `tonish msg bar reveal`.
#[test]
fn a_panel_or_a_reveal_during_the_slide_brings_the_bar_out_without_waiting() {
    let mut shell = switched_away();
    shell.message("clock open");
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_some());
    assert_eq!(drawn(&shell, DP1), 0.0);
    let mut shell = switched_away();
    shell.message("bar reveal");
    assert_eq!(shell.hide_due(), None);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 0.0);
}

/// The surface grows back at once for the bar to come out on, and the bar
/// keeps its room while it is out, so that the window makes room for it.
#[test]
fn resting_on_the_hidden_edge_for_300_ms_brings_the_bar_out_over_the_window() {
    let mut shell = hidden();
    let came = Instant::now();
    onto_bar(&mut shell, (960.0, 1.0));
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0), "not at once");
    assert!(soon_after(shell.hide_due().unwrap(), came, REST));
    rested(&mut shell);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
}

/// As it sets out to hide, before it has folded at all: the window takes
/// the room back while the bar folds over it, and Hyprland lays it out
/// once.
#[test]
fn the_room_goes_once_the_bar_hides_again() {
    let mut shell = hidden();
    let bar = onto_bar(&mut shell, (960.0, 1.0));
    rested(&mut shell);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    shell.left(bar);
    shell.to_redraw();
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    assert_eq!(drawn(&shell, DP1), 0.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, 0));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

/// Every change of the room has Hyprland lay out every window on the
/// monitor again, which a room following the bar's motion would have it do
/// at every frame.
#[test]
fn the_room_turns_once_per_reveal_not_every_frame() {
    let mut shell = hidden();
    let bar = onto_bar(&mut shell, (960.0, 1.0));
    let mut rooms = vec![bar_of(&mut shell, DP1).1];
    let mut watch = |shell: &mut Shell, _: &Redraw| rooms.push(bar_of(shell, DP1).1);
    rested(&mut shell);
    play_bar_watched(&mut shell, DP1, 1.0, &mut watch);
    shell.left(bar);
    shell.to_redraw();
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar_watched(&mut shell, DP1, 1.0, &mut watch);
    rooms.dedup();
    assert_eq!(rooms, [0, BAR, 0]);
}

/// As a pointer on its way to the window's tabs crosses it.
#[test]
fn passing_over_the_hidden_edge_brings_nothing() {
    let mut shell = hidden();
    let bar = onto_bar(&mut shell, (960.0, 1.0));
    shell.left(bar);
    assert_eq!(shell.hide_due(), None);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

#[test]
fn a_press_on_the_hidden_edge_brings_the_bar_out_at_once_and_presses_no_widget() {
    let mut shell = hidden();
    let clock = widget_on_bar(&mut shell, "clock");
    let bar = on(&mut shell, DP1, "panel");
    shell.moved(bar, (clock.0, 1.0));
    shell.pressed(bar, (clock.0, 1.0), Button::Left);
    shell.released(bar, (clock.0, 1.0), Button::Left);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_none(), "nor once the bar is out");
}

#[test]
fn the_bar_hides_again_600_ms_after_the_pointer_has_left_it() {
    let mut shell = hidden();
    let bar = onto_bar(&mut shell, (960.0, 1.0));
    rested(&mut shell);
    play_bar(&mut shell, DP1, 1.0);
    shell.left(bar);
    let left = Instant::now();
    shell.to_redraw();
    assert!(soon_after(shell.hide_due().unwrap(), left, LINGER));
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR), "not at once");
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

#[test]
fn coming_back_within_600_ms_keeps_the_bar_out() {
    let mut shell = hidden();
    let bar = onto_bar(&mut shell, (960.0, 1.0));
    rested(&mut shell);
    play_bar(&mut shell, DP1, 1.0);
    shell.left(bar);
    shell.to_redraw();
    onto_bar(&mut shell, (960.0, 20.0));
    assert_eq!(shell.hide_due(), None);
    assert_eq!(shell.hiding[&DP1].away, None);
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
}

/// Without the setting, the bar drawn halfway, as the frames of a motion
/// draw it: its body and its line folded halfway into its edge.
#[test]
fn halfway_the_bar_is_half_as_deep_and_its_widgets_faded() {
    let mut shell = hiding(&bar_hiding("Never", "shadow = { strength = 0 }"), &[]);
    let whole = drawn_at(&mut shell, 0.0);
    assert_eq!(body_depth(&whole), BAR as f32);
    let half = drawn_at(&mut shell, 0.5);
    assert_eq!(body_depth(&half), BAR as f32 / 2.0);
    assert_eq!(written(&half), written(&whole));
    let strongest = |scene: &Scene| {
        (scene.shapes.iter())
            .filter(|s| s.coverage().is_some())
            .map(|s| s.color().a)
            .max()
            .unwrap()
    };
    assert!(strongest(&half) * 20 < strongest(&whole), "faded");
}

/// With a gap its body folds into its own back rather than behind the
/// monitor's edge: its widgets stay where they rest, cut off where the
/// body ends, rather than slide across the body with its bounce. Against
/// its edge they ride with its inner edge, as out of the monitor's edge.
#[test]
fn off_its_edge_the_bar_s_widgets_stay_where_they_rest_as_its_body_folds_round_them() {
    let gapped = r#"return { bar = { gap = 8 }, shadow = { strength = 0 },
        widgets = { left = { "workspaces" }, center = {}, right = { "clock" } } }"#;
    for (source, stays) in [(gapped, true), (&bar_hiding("Never", "") as &str, false)] {
        let mut shell = hiding(source, &[]);
        let rest = widget_on_bar(&mut shell, "clock");
        let half = drawn_at(&mut shell, 0.5);
        assert_eq!(
            widget_on_bar(&mut shell, "clock") == rest,
            stays,
            "{source}"
        );
        if stays {
            let depth = body_depth(&half);
            let texts = (half.shapes.iter()).filter(|s| s.coverage().is_some());
            for s in texts {
                let window = s.window().expect("clipped to the body");
                assert!(
                    window.rect[1].y <= depth,
                    "{} past {depth}",
                    window.rect[1].y
                );
            }
        }
    }
}

/// Its last pixels fade their shadow with them, which at full strength
/// would show as a thin bar along the edge.
#[test]
fn the_bar_s_shadow_fades_with_its_last_pixels() {
    let mut shell = hiding(&bar_hiding("Never", ""), &[]);
    let shadow = |scene: &Scene| scene.shapes[0].color().a;
    let whole = shadow(&drawn_at(&mut shell, 0.0));
    assert!(whole > 0);
    assert_eq!(shadow(&drawn_at(&mut shell, 0.5)), whole, "full while deep");
    let last = shadow(&drawn_at(&mut shell, 1.0 - 1.0 / BAR as f32));
    assert!(last < whole / 2, "{last} of {whole}");
}

/// Hidden is where the fold ends: a spring that swung past it and back
/// would draw the bar a fraction of a pixel deep, and its shadow, for a
/// moment after it had gone.
#[test]
fn the_bar_folds_into_its_edge_without_swinging_back() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &["DP-1"]);
    let mut reached = false;
    play_bar_watched(&mut shell, DP1, 1.0, |shell, _| {
        let d = drawn(shell, DP1);
        assert!(!reached || d == 1.0, "back to {d}");
        reached |= d == 1.0;
    });
    assert!(reached);
}

#[test]
fn a_hidden_bar_at_rest_asks_for_no_frames() {
    let mut shell = hidden();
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
fn a_panel_asked_for_on_a_hidden_bar_opens_once_the_bar_is_out() {
    let mut shell = hidden();
    shell.message("clock open");
    assert!(shell.popup.is_none());
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    play_bar(&mut shell, DP1, 0.05);
    assert!(shell.popup.is_none(), "not while the bar comes out");
    play_bar(&mut shell, DP1, 1.0);
    let card = shell.popup.as_ref().expect("the clock's panel");
    assert!(!card.closing());
}

/// As a key pressed twice for its toggle, before the bar is out: the bar
/// hides again after the linger, as after a card has folded.
#[test]
fn closing_a_panel_that_waits_for_the_bar_keeps_it_from_opening() {
    let mut shell = hidden();
    assert_eq!(shell.message("clock toggle").text, "opened");
    assert_eq!(shell.message("clock toggle").text, "closed");
    shell.message("clock open");
    shell.message("clock close");
    play_bar(&mut shell, DP1, 1.0);
    assert!(shell.popup.is_none());
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

#[test]
fn the_bar_stays_out_while_a_card_hangs_from_it_and_hides_600_ms_after_it_folds() {
    let mut shell = hidden();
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
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    shell.message("clock close");
    play(&mut shell, 1.5);
    let folded = Instant::now();
    shell.to_redraw();
    assert!(soon_after(shell.hide_due().unwrap(), folded, LINGER));
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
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
fn a_notification_hangs_from_the_hidden_edge() {
    let mut shell = noted(&bar_hiding("Maximised", ""));
    assert_eq!(shell.column.as_ref().unwrap().output, DP1);
    let column = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(column.margin.0, EDGE);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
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

/// From the bottom edge, with the bar along the top: where it hangs with
/// the bar out, with no strip that lets clicks through to a bar under it.
#[test]
fn off_the_bar_hiding_the_bar_leaves_the_column_where_it_is() {
    let bottom = "notifications = { edge = Edge.Bottom }";
    let mut out = noted(&bar_hiding("Never", bottom));
    assert_eq!(bar_of(&mut out, DP1), (BAR, BAR));
    let mut shell = noted(&bar_hiding("Maximised", bottom));
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    let start = Instant::now();
    column_shows(&mut shell, start, 1.0);
    column_shows(&mut out, start, 1.0);
    let hang = shell.column_hang(DP1).unwrap();
    assert!(hang.fixed, "{hang:?}");
    assert_eq!(hang, out.column_hang(DP1).unwrap());
    let column = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(column, spec(&mut out, DP1, "notifications").unwrap());
    assert_eq!(column.margin.0 + column.size.1 as i32, 1080);
    assert_eq!(column.through, None);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0), "the bar stays hidden");
}

/// What the column draws at each frame for `seconds` from `from`, or until
/// it goes: how many shapes, and how many of them text.
fn column_shows(shell: &mut Shell, from: Instant, seconds: f32) -> Vec<(usize, usize)> {
    let mut seen = Vec::new();
    column_frames(shell, from, (seconds * 60.0) as u32, |_, scene, _| {
        seen.push((scene.shapes.len(), written(scene)));
    });
    seen
}

/// Out of the monitor's edge, with nothing of the bar to drop out of, what
/// it says slides out with it from its first frame, and the bar stays
/// hidden.
#[test]
fn with_the_bar_hidden_a_notification_slides_out_with_its_text() {
    let mut shell = noted(&bar_hiding("Maximised", ""));
    let seen = column_shows(&mut shell, Instant::now(), 1.0);
    let first = seen.iter().position(|s| s.0 > 0).expect("it shows");
    assert!(first < 3, "{seen:?}");
    assert!(
        seen.iter().all(|&(shapes, text)| shapes == 0 || text > 0),
        "{seen:?}"
    );
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

/// Folding back up at its time, it fades what it says only with its depth,
/// and leaves nothing along the monitor's edge once it has folded.
#[test]
fn with_the_bar_hidden_a_notification_slides_back_without_an_empty_card() {
    let mut shell = noted(&bar_hiding("Maximised", ""));
    let start = Instant::now();
    column_shows(&mut shell, start, 1.0);
    shell.column.as_mut().unwrap().age(Duration::from_secs(5));
    shell.to_redraw();
    let seen = column_shows(&mut shell, start + Duration::from_secs(1), 2.0);
    assert!(shell.column.is_none(), "{seen:?}");
    assert!(seen.iter().filter(|s| s.0 > 0).count() >= 3, "{seen:?}");
    assert!(
        seen.iter().all(|&(shapes, text)| shapes == 0 || text > 0),
        "{seen:?}"
    );
}

/// Where the column's stack starts across, from the monitor's edge, and
/// its surface's top and depth, at each of its frames for `seconds` from
/// `from`, each of which writes what it says inside its card.
fn column_lifts(shell: &mut Shell, from: Instant, seconds: f32) -> Vec<(f32, (i32, i32))> {
    let mut seen = Vec::new();
    column_frames(
        shell,
        from,
        (seconds * 60.0) as u32,
        |shell, scene, spec| {
            let hang = shell.column_hang(DP1).unwrap();
            let side = hang.start - spec.margin.3 as f32 + 4.0;
            let reach = hang.reach();
            assert!(written_inside(scene, spec, side), "at {reach}");
            seen.push((reach, (spec.margin.0, spec.size.1 as i32)));
        },
    );
    seen
}

/// Whether what `scene` writes lies inside the card it draws, as deep as
/// the card is opaque down column `x` of its surface.
fn written_inside(scene: &Scene, spec: &SurfaceSpec, x: f32) -> bool {
    let size = (spec.size.0 as f32, spec.size.1 as f32);
    let p = renderer::snapshot::Picture::paint(size, 1.0, &scene.shapes);
    let at = |y: u32| crate::testing::at(&p.px, p.w as usize, (x as usize, y as usize));
    let card: Vec<f32> = (0..p.h)
        .filter(|&y| at(y)[3] == 255)
        .map(|y| y as f32)
        .collect();
    let (Some(&top), Some(&bottom)) = (card.first(), card.last()) else {
        return written(scene) == 0;
    };
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_some() && s.color().a > 0)
        .all(|s| {
            let [a, b] = s.bounds();
            top - 1.0 <= a.y && b.y <= bottom + 2.0
        })
}

/// That the lifts `seen` set out near `from` and end at `to` over several
/// frames, on a surface that stays as it is while they move.
fn eases(seen: &[(f32, (i32, i32))], from: f32, to: f32) {
    let (lo, hi) = (from.min(to), from.max(to));
    assert!((seen[0].0 - from).abs() < (hi - lo) / 4.0, "{seen:?}");
    let between: Vec<_> = (seen.iter()).filter(|(r, _)| lo < *r && *r < hi).collect();
    assert!(between.len() >= 3, "{seen:?}");
    assert!(between.windows(2).all(|w| w[0].1 == w[1].1), "{seen:?}");
    assert!((seen.last().unwrap().0 - to).abs() < 0.5, "{seen:?}");
}

/// Hanging from the bar as it sets out to hide, it rises to the monitor's
/// edge on the fold motion rather than in one frame.
#[test]
fn the_notification_eases_to_the_edge_as_the_bar_hides() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    server::stand_in(0, server::sample("Mail", "Hi"));
    shell.to_redraw();
    let start = Instant::now();
    column_shows(&mut shell, start, 1.0);
    assert_eq!(shell.column_hang(DP1).unwrap().reach(), BAR as f32);
    read(&mut shell, &["DP-1"]);
    play_bar(&mut shell, DP1, 1.0);
    let seen = column_lifts(&mut shell, start + Duration::from_secs(1), 1.0);
    eases(&seen, BAR as f32, EDGE as f32);
}

/// Hanging from the hidden edge as the bar comes out, it drops to the
/// bar's edge on the fold motion rather than in one frame.
#[test]
fn the_notification_eases_back_under_the_bar_as_it_comes_out() {
    let mut shell = noted(&bar_hiding("Maximised", ""));
    let start = Instant::now();
    column_shows(&mut shell, start, 1.0);
    assert_eq!(shell.column_hang(DP1).unwrap().reach(), EDGE as f32);
    let bar = on(&mut shell, DP1, "panel");
    shell.pressed(bar, (960.0, 3.0), Button::Left);
    play_bar(&mut shell, DP1, 1.0);
    let seen = column_lifts(&mut shell, start + Duration::from_secs(1), 1.0);
    eases(&seen, EDGE as f32, BAR as f32);
}

/// Out of the monitor's edge from a bar shorter than it, whose island it
/// would be with the bar out, its card meets the edge square and fills its
/// top with its own colour: no line of the hidden bar's runs across it.
#[test]
fn with_the_bar_hidden_nothing_of_the_bar_is_drawn_across_the_notification() {
    let short = r#"return { bar = { hide = Hide.Maximised, length = 300 },
        widgets = { left = {}, center = { "notifications" }, right = {} } }"#;
    let mut shell = noted(short);
    let start = Instant::now();
    column_shows(&mut shell, start, 1.0);
    let hang = shell.column_hang(DP1).unwrap();
    let width = shell.column.as_ref().unwrap().look().width();
    let (scene, spec) = column_drawn(&mut shell, DP1, start + Duration::from_secs(1)).unwrap();
    let size = (spec.size.0 as f32, spec.size.1 as f32);
    let p = renderer::snapshot::Picture::paint(size, 1.0, &scene.shapes);
    let fill = shell.theme.surface;
    let px = |x: f32, y: f32| {
        let at = (x - spec.margin.3 as f32, y - spec.margin.0 as f32);
        crate::testing::at(&p.px, p.w as usize, (at.0 as usize, at.1 as usize))
    };
    // Where the monitor's row `y` is opaque, as far as the column reaches.
    let opaque = |y: f32| {
        let xs = (0..p.w).map(|x| x as f32 + spec.margin.3 as f32);
        let solid: Vec<f32> = xs.filter(|&x| px(x, y)[3] == 255).collect();
        (solid.first().copied(), solid.last().copied())
    };
    let body = opaque(20.0);
    for y in [0.0, 1.0] {
        assert_eq!(opaque(y), body, "row {y}");
        for x in [
            hang.start + 4.0,
            hang.start + width / 2.0,
            hang.start + width - 4.0,
        ] {
            assert_eq!(px(x, y), [fill.r, fill.g, fill.b, 255], "at {x}, {y}");
        }
    }
}

/// One that stays until it is closed draws no frames of its own at rest:
/// the bar, as it hides and as it comes out, has it draw the frame that
/// sets it out for where the bar has it hang, rather than hang where the
/// bar was until something else draws it.
#[test]
fn a_notification_at_rest_follows_the_bar_as_it_hides_and_comes_out() {
    let mut shell = hiding(&bar_hiding("Maximised", ""), &[]);
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    let mut n = server::sample("Mail", "Hi");
    n.timeout = server::Timeout::Never;
    server::stand_in(0, n);
    shell.to_redraw();
    let names = |redraw: &Redraw, on: On| match redraw {
        Redraw::Everything => true,
        Redraw::Surfaces(ons) => ons.contains(&on),
        Redraw::Nothing => false,
    };
    column_shows(&mut shell, Instant::now(), 1.5);
    let column = on(&mut shell, DP1, "notifications");
    assert!(!redraws(&mut shell, column), "at rest");
    maximised(&["DP-1"]);
    shell.to_redraw();
    let mut asked = false;
    play_bar_watched(&mut shell, DP1, 1.0, |_, redraw| {
        asked |= names(redraw, column)
    });
    assert!(asked, "as the bar hides");
    column_shows(&mut shell, Instant::now(), 1.5);
    let column = on(&mut shell, DP1, "notifications");
    assert!(!redraws(&mut shell, column), "at rest at the edge");
    let bar = on(&mut shell, DP1, "panel");
    shell.pressed(bar, (960.0, 3.0), Button::Left);
    let mut asked = false;
    play_bar_watched(&mut shell, DP1, 1.0, |_, redraw| {
        asked |= names(redraw, column)
    });
    assert!(asked, "as the bar comes out");
}

/// Switching to workspace 2, which scrolls where 1 is master, with a
/// window filling the monitor: the layout widget's hover would hang from a
/// bar that has gone.
#[test]
fn no_widget_announces_a_change_on_a_hidden_bar() {
    let layout = r#"return { bar = { hide = Hide.Maximised },
        widgets = { left = {}, center = { "layout" }, right = { "clock" } } }"#;
    let mut shell = hiding(layout, &[]);
    desktop(2, &["DP-1"], &[]);
    shell.to_redraw();
    assert_eq!(bar_of(&mut shell, DP1), (BAR, 0));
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
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    shell.left(bar);
    shell.to_redraw();
    *shell.hiding.get_mut(&DP1).unwrap().away.as_mut().unwrap() -= LINGER;
    shell.to_redraw();
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

// ── Message ──────────────────────────────────────────────────────────────────

#[test]
fn bar_reveal_brings_the_bar_out_over_a_maximised_window_until_bar_hide() {
    let mut shell = hidden();
    assert_eq!(shell.message("bar reveal").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(shell.hide_due(), None, "no linger");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(shell.message("bar hide").text, "hidden");
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
}

/// On sway too, where nothing is maximised, until revealed.
#[test]
fn bar_hide_with_no_window_maximised_hides_the_bar_and_gives_windows_its_room() {
    let mut shell = shell_on_dp1(&bar_hiding("Never", ""));
    assert_eq!(shell.message("bar hide").text, "hidden");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, 0));
    play_bar(&mut shell, DP1, 1.0);
    assert_eq!(bar_of(&mut shell, DP1), (EDGE, 0));
    assert_eq!(shell.message("bar reveal").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
    assert_eq!(shell.message("bar").text, "shown");
}

#[test]
fn bar_toggle_does_what_the_bar_is_not_and_says_which() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("bar toggle").text, "hidden");
    assert_eq!(bar_of(&mut shell, DP1).1, 0);
    assert_eq!(shell.message("bar toggle").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1).1, BAR);
    let mut shell = hidden();
    assert_eq!(shell.message("bar toggle").text, "revealed");
    assert_eq!(bar_of(&mut shell, DP1), (BAR, BAR));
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
    assert_eq!(bar_of(&mut shell, DP3).1, 0);
    assert_eq!(bar_of(&mut shell, DP1).1, BAR);
}
