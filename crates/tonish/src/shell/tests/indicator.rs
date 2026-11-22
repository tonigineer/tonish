use std::time::Duration;

use engine::{Anchor, Layer, Scroll, SurfaceSpec};
use renderer::snapshot::Picture;

use super::*;
use crate::hyprland::{self, Desktop};
use crate::shell::indicator::right_edge;
use crate::widgets::sound::indicator::{self, EDGE_REST, Form, LINGER, SHOWN};
use crate::widgets::sound::{self, Target, Want};

const DP1: OutputId = OutputId(1);
const DP3: OutputId = OutputId(2);

/// Settings `source` on DP-1 and DP-3, after the sound's first reading:
/// the output at 62 % and the input at 80 %, neither muted.
fn listening(source: &str) -> Shell {
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    sound::stand_in((0.62, false), (0.8, false));
    shell.to_redraw();
    shell.to_reshape();
    shell
}

/// The sound read again, its output's and its input's volume and mute as
/// given.
fn change(shell: &mut Shell, output: (f32, bool), input: (f32, bool)) {
    sound::stand_in(output, input);
    shell.to_redraw();
}

/// The output turned up to 70 %.
fn turned_up(shell: &mut Shell) {
    change(shell, (0.7, false), (0.8, false));
}

/// What monitor `id` lists.
fn specs(shell: &mut Shell, id: OutputId) -> Vec<SurfaceSpec> {
    let name = if id == DP1 { "DP-1" } else { "DP-3" };
    shell.surfaces(&output(id.0, name))
}

/// Surface `name` on monitor `id`, where it is listed.
fn spec(shell: &mut Shell, id: OutputId, name: &str) -> Option<SurfaceSpec> {
    specs(shell, id).into_iter().find(|s| s.name == name)
}

/// Surface `name` on monitor `id`, as the engine tells it.
fn on(shell: &mut Shell, id: OutputId, name: &str) -> On {
    let i = specs(shell, id).iter().position(|s| s.name == name);
    On::Surface(id, SurfaceId(i.unwrap()))
}

/// Hyprland's desktop with DP-1 and DP-3 side by side, the focus on
/// `focused`, and those in `fullscreen` showing a fullscreen window, read
/// at the next nudge.
fn hyprland(focused: &str, fullscreen: &[&str]) {
    let monitor = |id: i64, name: &str| hyprland::Monitor {
        id,
        name: name.into(),
        focused: name == focused,
        workspace: id + 1,
        special: None,
        fullscreen: fullscreen.contains(&name),
        x: id as f32 * 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    hyprland::stand_in(Desktop {
        monitors: vec![monitor(0, "DP-1"), monitor(1, "DP-3")],
        ..Desktop::default()
    });
}

/// The indicator's frames on monitor `id` at 60 Hz for `seconds`, for as
/// long as it is listed there, the last one left in the returned scene,
/// with its surface's size.
fn play_indicator(shell: &mut Shell, id: OutputId, seconds: f32) -> (Scene, (f32, f32)) {
    let start = Instant::now();
    let (mut scene, mut size) = (Scene::new(), (0.0, 0.0));
    for i in 0..=(seconds * 60.0) as u32 {
        let specs = specs(shell, id);
        let Some(si) = specs.iter().position(|s| s.name == "indicator") else {
            break;
        };
        size = match specs[si].size {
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
    }
    (scene, size)
}

/// Out and at rest on DP-1, after the output was turned up.
fn out_on_dp1(source: &str) -> Shell {
    let mut shell = listening(source);
    turned_up(&mut shell);
    play_indicator(&mut shell, DP1, 1.0);
    shell
}

/// The middle of `target`'s icon on the indicator on monitor `id`.
fn icon(shell: &Shell, id: OutputId, target: Target) -> (f32, f32) {
    let (s, look, size, right) = shell.indicator_place(id).unwrap();
    indicator::icon(s, &look, size, &right, target)
}

fn showing(shell: &Shell) -> &crate::widgets::sound::indicator::Showing {
    shell.indicator.as_ref().unwrap()
}

/// Whether `at` is within `by` after `from`.
fn soon_after(at: Instant, from: Instant, by: Duration) -> bool {
    at >= from + by && at <= Instant::now() + by
}

// ── The shell's own surfaces ────────────────────────────────────────────────

/// After the pieces the settings lay out, in an order of their own, which
/// tells them apart as they come and go.
#[test]
fn the_hud_is_the_first_extra_surface_after_the_pieces() {
    let mut shell = out_on_dp1(SHIPPED);
    let names: Vec<_> = specs(&mut shell, DP1).iter().map(|s| s.name).collect();
    let m = &shell.monitors[&DP1];
    let pieces = m.screen.pieces(m.size()).len();
    assert_eq!(names[pieces..], ["hud", "indicator-edge", "indicator"]);
    let extra = |si| shell.extra(On::Surface(DP1, SurfaceId(si)));
    assert_eq!(extra(pieces - 1), None);
    assert_eq!(extra(pieces), Some(Extra::Hud));
    assert_eq!(extra(pieces + 1), Some(Extra::Edge));
    assert_eq!(extra(pieces + 2), Some(Extra::Indicator));
    assert_eq!(extra(pieces + 3), None);
    assert_eq!(shell.extra(On::Popup(DP1)), None);
}

// ── A change ────────────────────────────────────────────────────────────────

/// On the monitor Hyprland has the focus on, centred along the right edge
/// below the bar, over every window.
#[test]
fn a_change_lists_the_indicator_on_the_focused_monitor_anchored_right() {
    let mut shell = listening(SHIPPED);
    hyprland("DP-3", &[]);
    shell.to_redraw();
    turned_up(&mut shell);
    assert!(shell.to_reshape());
    assert_eq!(spec(&mut shell, DP1, "indicator"), None);
    let s = spec(&mut shell, DP3, "indicator").unwrap();
    assert_eq!(
        (s.layer, s.anchor),
        (Layer::Overlay, Anchor::TOP | Anchor::RIGHT)
    );
    assert_eq!((s.exclusive, s.input, s.gpu), (-1, true, true));
    let middle = (44.0 + 1080.0) / 2.0;
    let top = s.margin.0 as f32;
    assert!((top + s.size.1 as f32 / 2.0 - middle).abs() <= 1.0, "{s:?}");
    let shown = showing(&shell);
    assert_eq!(
        (shown.form, shown.changed),
        (Form::Columns, Some(Target::Output))
    );
}

#[test]
fn without_hyprland_a_change_shows_on_the_monitor_the_pointer_was_last_on() {
    let mut shell = listening(SHIPPED);
    turned_up(&mut shell);
    assert_eq!(
        showing(&shell).output,
        DP1,
        "the first, before the pointer came"
    );
    let mut shell = listening(SHIPPED);
    let bar = on(&mut shell, DP3, "panel");
    shell.moved(bar, (400.0, 20.0));
    turned_up(&mut shell);
    assert_eq!(showing(&shell).output, DP3);
}

/// The surface is asked for at once, rather than at whatever event comes
/// next, since the change comes after the engine has asked whether to.
#[test]
fn a_change_wakes_the_engine_at_once_for_the_indicator_s_surface() {
    let mut shell = listening(SHIPPED);
    turned_up(&mut shell);
    assert!(shell.wake().is_some_and(|at| at <= Instant::now()));
    assert!(shell.to_reshape());
    assert!(shell.wake().is_none_or(|at| at > Instant::now()));
}

#[test]
fn the_indicator_goes_after_1_5_s_without_a_change() {
    let changed = Instant::now();
    let mut shell = out_on_dp1(SHIPPED);
    assert!(soon_after(shell.indicator_due().unwrap(), changed, SHOWN));
    shell.to_redraw();
    assert!(!showing(&shell).going_back(), "still out");
    shell.indicator.as_mut().unwrap().until -= SHOWN;
    shell.to_redraw();
    assert!(showing(&shell).going_back());
    shell.to_reshape();
    play_indicator(&mut shell, DP1, 1.0);
    assert!(shell.indicator.is_none());
    assert!(shell.to_reshape());
    assert_eq!(spec(&mut shell, DP1, "indicator"), None);
}

/// Even on its way back in, where it comes out again; and the level at
/// full strength is the one that changed last.
#[test]
fn another_change_keeps_it_out() {
    let mut shell = out_on_dp1(SHIPPED);
    shell.indicator.as_mut().unwrap().until -= SHOWN;
    shell.to_redraw();
    assert!(showing(&shell).going_back());
    shell.to_reshape();
    let changed = Instant::now();
    change(&mut shell, (0.7, false), (0.8, true));
    let s = showing(&shell);
    assert!(!s.going_back());
    assert!(soon_after(s.until, changed, SHOWN));
    assert_eq!((s.output, s.changed), (DP1, Some(Target::Input)));
    assert!(!shell.to_reshape(), "the same surface");
}

#[test]
fn with_the_indicator_off_a_change_lists_nothing() {
    let mut shell = listening("return { sound = { indicator = false } }");
    turned_up(&mut shell);
    assert!(shell.indicator.is_none());
    for id in [DP1, DP3] {
        assert_eq!(spec(&mut shell, id, "indicator"), None);
    }
}

/// Without `parec` for each stream, which only the faces on the bar show,
/// and with neither the widget nor the indicator, not at all.
#[test]
fn with_no_sound_widget_the_reader_follows_the_volumes_alone() {
    let mut shell = listening(&clock_and(""));
    assert_eq!(sound::wanted(), Want::Volumes);
    turned_up(&mut shell);
    assert!(shell.indicator.is_some());
    listening(r#"return { widgets = { right = { "sound" } } }"#);
    assert_eq!(sound::wanted(), Want::Levels);
    listening(&clock_and("sound = { indicator = false }"));
    assert_eq!(sound::wanted(), Want::Nothing);
}

/// Drawn nowhere, it would never go back in, and every change after it
/// would wait for it.
#[test]
fn a_monitor_that_goes_takes_its_indicator_with_it() {
    let mut shell = out_on_dp1(SHIPPED);
    shell.output_removed(DP1);
    assert!(shell.indicator.is_none());
    change(&mut shell, (0.75, false), (0.8, false));
    assert_eq!(showing(&shell).output, DP3);
}

// ── The right edge ──────────────────────────────────────────────────────────

/// Below the bar along the top, whose clock at its end keeps its clicks,
/// and above the monitor's rounded corner, under every fullscreen window.
#[test]
fn the_edge_is_listed_on_every_monitor_off_its_corners_and_the_bar() {
    let mut shell = listening("return { corners = { radius = 16 } }");
    for id in [DP1, DP3] {
        let s = spec(&mut shell, id, "indicator-edge").unwrap();
        let anchor = Anchor::TOP | Anchor::RIGHT | Anchor::BOTTOM;
        assert_eq!((s.layer, s.anchor, s.size), (Layer::Top, anchor, (2, 0)));
        assert_eq!((s.exclusive, s.input, s.gpu), (-1, true, false));
        assert_eq!(s.margin, (44, 0, 16, 0));
    }
}

/// With both levels at full strength, neither having changed.
#[test]
fn resting_on_the_edge_brings_the_indicator_out_on_its_monitor() {
    let mut shell = listening(SHIPPED);
    let edge = on(&mut shell, DP3, "indicator-edge");
    let came = Instant::now();
    shell.moved(edge, (1.0, 500.0));
    shell.to_redraw();
    assert!(shell.indicator.is_none(), "not at once");
    assert!(soon_after(shell.indicator_due().unwrap(), came, EDGE_REST));
    shell.edge.as_mut().unwrap().since -= EDGE_REST;
    shell.to_redraw();
    let s = showing(&shell);
    assert_eq!((s.output, s.form, s.changed), (DP3, Form::Columns, None));
    assert!(spec(&mut shell, DP3, "indicator").is_some());
    assert_eq!(spec(&mut shell, DP1, "indicator"), None);
}

/// As a pointer flung past it on its way to the other monitor passes.
#[test]
fn passing_over_the_edge_brings_nothing() {
    let mut shell = listening(SHIPPED);
    let edge = on(&mut shell, DP1, "indicator-edge");
    shell.moved(edge, (1.0, 500.0));
    shell.left(edge);
    assert_eq!(shell.edge, None);
    assert_eq!(shell.indicator_due(), None);
    shell.to_redraw();
    assert!(shell.indicator.is_none());
}

/// Past its time, and with both levels at full strength now that the
/// pointer has come for them.
#[test]
fn the_pointer_on_the_indicator_keeps_it_out() {
    let mut shell = out_on_dp1(SHIPPED);
    assert_eq!(showing(&shell).changed, Some(Target::Output));
    let on = on(&mut shell, DP1, "indicator");
    shell.moved(on, (20.0, 40.0));
    assert_eq!(showing(&shell).changed, None);
    shell.indicator.as_mut().unwrap().until -= SHOWN + SHOWN;
    shell.to_redraw();
    assert!(!showing(&shell).going_back());
    assert_eq!(shell.indicator_due(), None);
}

#[test]
fn it_goes_0_6_s_after_the_pointer_leaves_it() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    shell.moved(on, (20.0, 40.0));
    shell.indicator.as_mut().unwrap().until -= SHOWN + SHOWN;
    let left = Instant::now();
    shell.left(on);
    assert!(soon_after(showing(&shell).until, left, LINGER));
    shell.to_redraw();
    assert!(!showing(&shell).going_back());
    shell.indicator.as_mut().unwrap().until -= LINGER;
    shell.to_redraw();
    assert!(showing(&shell).going_back());
}

/// Up a notch over the input's meter, by `sound.step`, and the output as
/// it was.
#[test]
fn the_wheel_over_the_input_s_column_turns_the_input() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    let (x, y) = icon(&shell, DP1, Target::Input);
    let meter = (x, y + 30.0);
    shell.moved(on, meter);
    shell.scrolled(on, meter, Scroll::Steps(-1.0));
    let (volume, muted) = sound::level(Target::Input).unwrap();
    assert!((volume - 0.85).abs() < 1e-4 && !muted, "{volume}");
    assert_eq!(sound::level(Target::Output), Some((0.7, false)));
    shell.to_redraw();
    assert!(shell.indicator.is_some(), "still out");
}

/// On the output's icon, and not elsewhere on its column.
#[test]
fn a_click_on_the_output_s_icon_mutes_the_output() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    let (x, y) = icon(&shell, DP1, Target::Output);
    shell.moved(on, (x, y + 30.0));
    shell.pressed(on, (x, y + 30.0), Button::Left);
    assert_eq!(sound::level(Target::Output), Some((0.7, false)));
    assert_eq!(shell.cursor(on, (x, y)), engine::Cursor::Pointer);
    shell.pressed(on, (x, y), Button::Left);
    assert_eq!(sound::level(Target::Output), Some((0.7, true)));
    assert_eq!(sound::level(Target::Input), Some((0.8, false)));
}

#[test]
fn with_the_edge_off_no_edge_is_listed() {
    for source in [
        "return { sound = { edge = false } }",
        "return { sound = { indicator = false } }",
    ] {
        let mut shell = listening(source);
        for id in [DP1, DP3] {
            assert_eq!(spec(&mut shell, id, "indicator-edge"), None, "{source}");
        }
    }
}

// ── Over a fullscreen window ────────────────────────────────────────────────

/// DP-1 focused and showing a fullscreen window, as Hyprland tells it.
fn fullscreen_on_dp1(source: &str) -> Shell {
    let mut shell = listening(source);
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    shell
}

/// The level that changed alone, along the whole bottom edge, over the
/// window.
#[test]
fn over_a_fullscreen_window_a_change_lists_the_line_anchored_bottom() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    turned_up(&mut shell);
    let s = spec(&mut shell, DP1, "indicator").unwrap();
    let anchor = Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT;
    assert_eq!((s.layer, s.anchor, s.size.0), (Layer::Overlay, anchor, 0));
    assert!(s.size.1 <= 10, "{s:?}");
    assert_eq!(showing(&shell).form, Form::Line);
}

/// So that a game's or a video's clicks still reach it.
#[test]
fn the_line_takes_no_input() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    turned_up(&mut shell);
    assert!(!spec(&mut shell, DP1, "indicator").unwrap().input);
}

#[test]
fn a_fullscreen_monitor_lists_no_edge() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    assert!(shell.to_reshape());
    assert_eq!(spec(&mut shell, DP1, "indicator-edge"), None);
    assert!(spec(&mut shell, DP3, "indicator-edge").is_some());
}

#[test]
fn the_edge_comes_back_as_the_fullscreen_ends() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    shell.to_reshape();
    hyprland("DP-1", &[]);
    shell.to_redraw();
    assert!(shell.to_reshape());
    assert!(spec(&mut shell, DP1, "indicator-edge").is_some());
    turned_up(&mut shell);
    assert_eq!(showing(&shell).form, Form::Columns);
}

/// The monitor's corners, 16 round, over the line's ends, which runs on
/// under them: the corner's colour to where its curve leaves a row, and
/// the line's from there, further in at the bottom than at the line's top.
#[test]
fn the_monitor_s_corners_lie_over_the_line_s_ends() {
    let mut shell = fullscreen_on_dp1("return { corners = { radius = 16 } }");
    turned_up(&mut shell);
    let (scene, size) = play_indicator(&mut shell, DP1, 1.0);
    let p = Picture::paint(size, 1.0, &scene.shapes);
    let pixel = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * p.w as usize + x) * 4;
        p.px[i..i + 4].try_into().unwrap()
    };
    let t = &shell.theme;
    let opaque = |c: renderer::Rgba| [c.r, c.g, c.b, 255];
    let color = t.or_surface(shell.monitors[&DP1].config.corners.color);
    let (corner, line) = (opaque(color), opaque(t.primary));
    let (bottom, top) = (p.h as usize - 1, p.h as usize - 4);
    assert_eq!(pixel(2, bottom), corner);
    assert_eq!(pixel(17, bottom), line);
    assert_eq!(pixel(2, top), corner);
    assert_eq!(pixel(8, top), line);
    assert_eq!(pixel(1917, bottom), corner);
    let track = pixel(1900, bottom);
    assert!(
        track[3] < 255,
        "the line's track, under no corner: {track:?}"
    );
}

/// One with the frame down the monitor's right side, as a panel is with
/// the edge it docks to, rather than with the monitor's edge behind it.
#[test]
fn with_a_frame_the_indicator_comes_out_of_its_inside_edge() {
    let mut shell = listening(SHIPPED);
    let right = right_edge(&shell.monitors[&DP1]);
    assert_eq!((right.edge, right.straight), (1920.0, (44.0, 1080.0)));
    turned_up(&mut shell);
    let plain = spec(&mut shell, DP1, "indicator").unwrap().size.0;
    let mut shell = listening("return { frame = { width = 8 } }");
    let right = right_edge(&shell.monitors[&DP1]);
    assert_eq!(right.edge, 1912.0);
    turned_up(&mut shell);
    let framed = spec(&mut shell, DP1, "indicator").unwrap().size.0;
    assert_eq!(framed, plain + 8, "across the frame to the monitor's edge");
}
