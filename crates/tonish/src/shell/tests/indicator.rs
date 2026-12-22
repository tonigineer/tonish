use std::time::Duration;

use engine::{Anchor, Layer, Scroll};
use renderer::Point;
use renderer::snapshot::Picture;

use super::*;
use crate::shell::indicator::right_edge;
use crate::widgets::brightness;
use crate::widgets::sound::indicator::{self, Form, Kind, LINGER};
use crate::widgets::sound::{self, Target, Want};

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

/// The indicator's frame on monitor `id` at `time` into `scene`, with its
/// surface's size, where it is listed there.
fn indicator_frame(
    shell: &mut Shell,
    id: OutputId,
    scene: &mut Scene,
    time: Instant,
) -> Option<(f32, f32)> {
    let specs = specs(shell, id);
    let si = specs.iter().position(|s| s.name == "indicator")?;
    let size = match specs[si].size {
        (0, h) => (1920.0, h as f32),
        (w, h) => (w as f32, h as f32),
    };
    scene.clear();
    let mut paint = Paint {
        scene,
        size,
        scale: 1.0,
        time,
    };
    shell.draw(id, SurfaceId(si), &mut paint);
    Some(size)
}

/// The indicator's frames on monitor `id` at 60 Hz for `seconds`, for as
/// long as it is listed there, the last one left in the returned scene,
/// with its surface's size.
fn play_indicator(shell: &mut Shell, id: OutputId, seconds: f32) -> (Scene, (f32, f32)) {
    let start = Instant::now();
    let (mut scene, mut size) = (Scene::new(), (0.0, 0.0));
    for i in 0..=(seconds * 60.0) as u32 {
        let time = start + Duration::from_secs_f32(i as f32 / 60.0);
        match indicator_frame(shell, id, &mut scene, time) {
            Some(s) => size = s,
            None => break,
        }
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

/// The middle of `kind`'s icon on the indicator on monitor `id`.
fn icon(shell: &Shell, id: OutputId, kind: Kind) -> (f32, f32) {
    let (s, look, edge) = shell.indicator_place(id).unwrap();
    indicator::icon(s, &look, &edge, kind)
}

fn showing(shell: &Shell) -> &crate::widgets::sound::indicator::Showing {
    shell.indicator.as_ref().unwrap()
}

/// How long the indicator stays out after a change on DP-1, as its
/// settings have it.
fn stays(shell: &Shell) -> Duration {
    Duration::from_secs_f32(shell.monitors[&DP1].config.sound.indicator_duration)
}

/// How long the pointer rests on monitor `id`'s right edge before the
/// indicator comes out, as its settings have it.
fn edge_delay(shell: &Shell, id: OutputId) -> Duration {
    Duration::from_secs_f32(shell.monitors[&id].config.sound.edge_delay)
}

/// Whether `at` is within `by` after `from`.
fn soon_after(at: Instant, from: Instant, by: Duration) -> bool {
    at >= from + by && at <= Instant::now() + by
}

// ── The shell's own surfaces ─────────────────────────────────────────────────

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

// ── A change ─────────────────────────────────────────────────────────────────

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
        (Form::Columns, Some(Kind::Output))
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
    let stays = stays(&shell);
    assert_eq!(stays, Duration::from_millis(1500), "as shipped");
    assert!(soon_after(shell.indicator_due().unwrap(), changed, stays));
    shell.to_redraw();
    assert!(!showing(&shell).going_back(), "still out");
    shell.indicator.as_mut().unwrap().until -= stays;
    shell.to_redraw();
    assert!(showing(&shell).going_back());
    shell.to_reshape();
    play_indicator(&mut shell, DP1, 1.0);
    assert!(shell.indicator.is_none());
    assert!(shell.to_reshape());
    assert_eq!(spec(&mut shell, DP1, "indicator"), None);
}

/// Out before the game mode turned on, it takes the game mode's motion
/// with the turn: with tonish's animations off, as shipped, it is back in
/// at once.
#[test]
fn the_indicator_goes_back_at_once_once_the_game_mode_turns_on() {
    let mut shell = out_on_dp1(SHIPPED);
    shell.message("gamemode on");
    let stays = stays(&shell);
    shell.indicator.as_mut().unwrap().until -= stays;
    shell.to_redraw();
    assert!(shell.indicator.as_ref().is_none_or(|s| s.gone()));
}

/// Even on its way back in, where it comes out again; and the level at
/// full strength is the one that changed last.
#[test]
fn another_change_keeps_it_out() {
    let mut shell = out_on_dp1(SHIPPED);
    let stays = stays(&shell);
    shell.indicator.as_mut().unwrap().until -= stays;
    shell.to_redraw();
    assert!(showing(&shell).going_back());
    shell.to_reshape();
    let changed = Instant::now();
    change(&mut shell, (0.7, false), (0.8, true));
    let s = showing(&shell);
    assert!(!s.going_back());
    assert!(soon_after(s.until, changed, stays));
    assert_eq!((s.output, s.changed), (DP1, Some(Kind::Input)));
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

// ── The right edge ───────────────────────────────────────────────────────────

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
    let delay = edge_delay(&shell, DP3);
    assert!(soon_after(shell.indicator_due().unwrap(), came, delay));
    shell.edge.as_mut().unwrap().since -= delay;
    shell.to_redraw();
    let s = showing(&shell);
    assert_eq!((s.output, s.form, s.changed), (DP3, Form::Columns, None));
    assert!(spec(&mut shell, DP3, "indicator").is_some());
    assert_eq!(spec(&mut shell, DP1, "indicator"), None);
}

/// At a delay of a second: still in half way through it, and out once it
/// has passed, where the shipped delay would have brought it out long
/// before.
#[test]
fn a_longer_edge_delay_keeps_the_indicator_in_until_it_has_passed() {
    let mut shell = listening("return { sound = { edge_delay = 1 } }");
    let edge = on(&mut shell, DP3, "indicator-edge");
    let came = Instant::now();
    shell.moved(edge, (1.0, 500.0));
    let second = Duration::from_secs(1);
    assert!(soon_after(shell.indicator_due().unwrap(), came, second));
    shell.edge.as_mut().unwrap().since -= second / 2;
    shell.to_redraw();
    assert!(shell.indicator.is_none(), "not half way through");
    shell.edge.as_mut().unwrap().since -= second / 2;
    shell.to_redraw();
    assert_eq!(showing(&shell).output, DP3);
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
    assert_eq!(showing(&shell).changed, Some(Kind::Output));
    let on = on(&mut shell, DP1, "indicator");
    shell.moved(on, (20.0, 40.0));
    assert_eq!(showing(&shell).changed, None);
    let twice = 2 * stays(&shell);
    shell.indicator.as_mut().unwrap().until -= twice;
    shell.to_redraw();
    assert!(!showing(&shell).going_back());
    assert_eq!(shell.indicator_due(), None);
}

#[test]
fn it_goes_0_6_s_after_the_pointer_leaves_it() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    shell.moved(on, (20.0, 40.0));
    let twice = 2 * stays(&shell);
    shell.indicator.as_mut().unwrap().until -= twice;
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
    let (x, y) = icon(&shell, DP1, Kind::Input);
    let meter = (x, y + 30.0);
    shell.moved(on, meter);
    shell.scrolled(on, meter, Scroll::Steps(-1.0), None);
    let (volume, muted) = sound::level(Target::Input).unwrap();
    assert!((volume - 0.85).abs() < 1e-4 && !muted, "{volume}");
    assert_eq!(sound::level(Target::Output), Some((0.7, false)));
    shell.to_redraw();
    assert!(shell.indicator.is_some(), "still out");
}

/// On the output's icon; on its meter, a click sets its level instead.
#[test]
fn a_click_on_the_output_s_icon_mutes_the_output() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    let low = meter(&shell, DP1, Kind::Output, 0.25);
    shell.moved(on, low);
    shell.pressed(on, low, Button::Left);
    shell.released(on, low, Button::Left);
    let (volume, muted) = sound::level(Target::Output).unwrap();
    assert!((volume - 0.25).abs() < 1e-5 && !muted, "{volume}");
    let (x, y) = icon(&shell, DP1, Kind::Output);
    assert_eq!(shell.cursor(on, (x, y)), engine::Cursor::Pointer);
    shell.pressed(on, (x, y), Button::Left);
    let (volume, muted) = sound::level(Target::Output).unwrap();
    assert!((volume - 0.25).abs() < 1e-5 && muted, "{volume}");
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

// ── Going back in ────────────────────────────────────────────────────────────

/// Out and at rest on DP-1, then going back in, frame by frame, until the
/// output's icon, in the middle of the box across, is no longer on it.
fn folding_on_dp1() -> Shell {
    let mut shell = out_on_dp1(SHIPPED);
    let stays = stays(&shell);
    shell.indicator.as_mut().unwrap().until -= stays;
    shell.to_redraw();
    let shown = |shell: &Shell, at| {
        let (s, look, edge) = shell.indicator_place(DP1).unwrap();
        indicator::within(s, &look, &edge, at)
    };
    let (start, mut scene) = (Instant::now(), Scene::new());
    let icon = icon(&shell, DP1, Kind::Output);
    for i in 1..60 {
        if !shown(&shell, icon) {
            break;
        }
        let time = start + Duration::from_secs_f32(i as f32 / 60.0);
        indicator_frame(&mut shell, DP1, &mut scene, time).unwrap();
    }
    assert!(!shown(&shell, icon) && showing(&shell).going_back());
    shell
}

/// Where the box has already gone, though its surface is there for the
/// rest of the fold: the pointer brings it not back and gets no hand,
/// and neither a click nor the wheel there changes the level.
#[test]
fn the_pointer_where_the_folding_indicator_has_gone_brings_it_not_back() {
    let mut shell = folding_on_dp1();
    let on = on(&mut shell, DP1, "indicator");
    let gone = icon(&shell, DP1, Kind::Output);
    shell.moved(on, gone);
    shell.to_redraw();
    assert!(showing(&shell).going_back());
    assert_eq!(showing(&shell).pointer, None);
    assert_ne!(shell.cursor(on, gone), engine::Cursor::Pointer);
    shell.pressed(on, gone, Button::Left);
    shell.scrolled(on, gone, Scroll::Steps(-1.0), None);
    assert_eq!(sound::level(Target::Output), Some((0.7, false)));
}

/// Nearer the edge, in the middle of what is still out.
#[test]
fn the_pointer_on_what_still_shows_of_a_folding_indicator_brings_it_back() {
    let mut shell = folding_on_dp1();
    let on = on(&mut shell, DP1, "indicator");
    let shown = {
        let (s, look, edge) = shell.indicator_place(DP1).unwrap();
        let [p0, p1] = indicator::bounds(s, &look, &edge);
        ((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
    };
    shell.moved(on, shown);
    shell.to_redraw();
    assert!(!showing(&shell).going_back());
    assert_eq!(showing(&shell).pointer, Some(shown));
}

/// Out and not going back, the pointer anywhere on its surface holds it,
/// beside the box too, where its concave corners curve into the edge.
#[test]
fn while_out_the_whole_indicator_holds_it() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    let (w, _) = spec(&mut shell, DP1, "indicator").unwrap().size;
    let beside = (w as f32 - 1.0, 1.0);
    let (s, look, edge) = shell.indicator_place(DP1).unwrap();
    assert!(!indicator::within(s, &look, &edge, beside), "off the box");
    shell.moved(on, beside);
    let twice = 2 * stays(&shell);
    shell.indicator.as_mut().unwrap().until -= twice;
    shell.to_redraw();
    assert!(!showing(&shell).going_back());
    assert_eq!(showing(&shell).pointer, Some(beside));
}

// ── A level's bar ────────────────────────────────────────────────────────────

/// The point `share` of the way up `kind`'s meter on the indicator on
/// monitor `id`.
fn meter(shell: &Shell, id: OutputId, kind: Kind, share: f32) -> (f32, f32) {
    let (s, look, edge) = shell.indicator_place(id).unwrap();
    indicator::on_meter(s, &look, &edge, kind, share)
}

fn output_volume() -> f32 {
    sound::level(Target::Output).unwrap().0
}

/// Up to 100 %: pressed halfway up the output's bar, then dragged three
/// quarters of the way up beside it, then past the indicator's top, where
/// a held button keeps the pointer on its surface; once let go, the
/// pointer sets nothing. The meter is under the pointer at once, with no
/// frame to ease it there.
#[test]
fn a_drag_along_a_bar_follows_the_pointer_until_the_release() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    let half = meter(&shell, DP1, Kind::Output, 0.5);
    shell.moved(on, half);
    shell.pressed(on, half, Button::Left);
    assert!((output_volume() - 0.5).abs() < 1e-5, "{}", output_volume());
    let (x, y) = meter(&shell, DP1, Kind::Output, 0.75);
    shell.moved(on, (x - 15.0, y));
    assert!((output_volume() - 0.75).abs() < 1e-5, "{}", output_volume());
    shell.to_redraw();
    let shown = showing(&shell).meter(Kind::Output);
    assert!(near(shown, (0.75, 0.0)), "{shown:?}");
    assert!(!shell.indicator_moving());
    shell.moved(on, (x, -40.0));
    assert_eq!(output_volume(), 1.0);
    shell.released(on, (x, -40.0), Button::Left);
    shell.moved(on, half);
    assert_eq!(output_volume(), 1.0);
    assert_eq!(sound::level(Target::Input), Some((0.8, false)));
}

/// Off it and past its time, while the button holds its bar; once let go,
/// it goes as it would have.
#[test]
fn a_held_bar_keeps_the_indicator_out() {
    let mut shell = out_on_dp1(SHIPPED);
    let on = on(&mut shell, DP1, "indicator");
    let half = meter(&shell, DP1, Kind::Output, 0.5);
    shell.moved(on, half);
    shell.pressed(on, half, Button::Left);
    shell.to_redraw();
    shell.left(on);
    let twice = 2 * stays(&shell);
    shell.indicator.as_mut().unwrap().until -= twice;
    shell.to_redraw();
    assert!(!showing(&shell).going_back());
    assert_eq!(shell.indicator_due(), None);
    shell.released(on, half, Button::Left);
    shell.to_redraw();
    assert!(showing(&shell).going_back());
}

// ── Over a fullscreen window ─────────────────────────────────────────────────

/// DP-1 focused and showing a fullscreen window, as Hyprland tells it.
fn fullscreen_on_dp1(source: &str) -> Shell {
    let mut shell = listening(source);
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    shell
}

/// The level that changed alone, along the whole bottom edge, over the
/// window, on a surface as deep as its look needs: for Glow's halo, the
/// mark over the segments, and Sink's rise.
#[test]
fn over_a_fullscreen_window_a_change_lists_the_line_anchored_bottom() {
    for (line, depth) in [("Glow", 14), ("Segments", 10), ("Sink", 13)] {
        let source = format!("return {{ sound = {{ line = SoundLine.{line} }} }}");
        let mut shell = fullscreen_on_dp1(&source);
        turned_up(&mut shell);
        let s = spec(&mut shell, DP1, "indicator").unwrap();
        let anchor = Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT;
        assert_eq!(
            (s.layer, s.anchor, s.size),
            (Layer::Overlay, anchor, (0, depth)),
            "{line}"
        );
        assert_eq!(showing(&shell).form, Form::Line);
    }
}

/// As `sound.fullscreen` says: the line along the bottom; the box out of
/// the right edge, over the window, as anywhere else; or nothing, until
/// the fullscreen ends.
#[test]
fn over_a_fullscreen_window_a_change_shows_the_line_the_box_or_nothing_as_set() {
    for (shows, form) in [
        ("Line", Some(Form::Line)),
        ("Indicator", Some(Form::Columns)),
        ("Nothing", None),
    ] {
        let source = format!("return {{ sound = {{ fullscreen = SoundFullscreen.{shows} }} }}");
        let mut shell = fullscreen_on_dp1(&source);
        turned_up(&mut shell);
        assert_eq!(shell.indicator.as_ref().map(|s| s.form), form, "{shows}");
        let listed = spec(&mut shell, DP1, "indicator").map(|s| (s.layer, s.anchor));
        let anchor = match form {
            Some(Form::Line) => Some(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT),
            Some(Form::Columns) => Some(Anchor::TOP | Anchor::RIGHT),
            None => None,
        };
        assert_eq!(listed, anchor.map(|a| (Layer::Overlay, a)), "{shows}");
        let edge = spec(&mut shell, DP1, "indicator-edge");
        assert_eq!(edge, None, "{shows}: no edge over the window");
    }
    let mut shell =
        fullscreen_on_dp1("return { sound = { fullscreen = SoundFullscreen.Nothing } }");
    turned_up(&mut shell);
    hyprland("DP-1", &[]);
    shell.to_redraw();
    change(&mut shell, (0.75, false), (0.8, false));
    assert_eq!(showing(&shell).form, Form::Columns, "the fullscreen ended");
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

/// The monitor's corners, 16 round, over the line's ends in every look,
/// which runs on under them: the corner's colour to where its curve leaves
/// a row, and the line's from there, further in at the bottom than at the
/// line's top. Only where they are to stay over a fullscreen window, as the
/// line is shown only beside one.
#[test]
fn the_monitor_s_corners_lie_over_the_line_s_ends() {
    for (look, thick) in [("Glow", 3), ("Segments", 5), ("Sink", 6)] {
        let source = format!(
            "return {{ corners = {{ radius = 16, over_fullscreen = true }}, \
             sound = {{ line = SoundLine.{look} }} }}"
        );
        let mut shell = fullscreen_on_dp1(&source);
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
        let (bottom, top) = (p.h as usize - 1, p.h as usize - thick);
        assert_eq!(pixel(2, bottom), corner, "{look}");
        assert_eq!(pixel(17, bottom), line, "{look}");
        assert_eq!(pixel(2, top), corner, "{look}");
        assert_eq!(pixel(8, top), line, "{look}");
        assert_eq!(pixel(1917, bottom), corner, "{look}");
        let track = pixel(1900, bottom);
        assert!(
            track[3] < 255,
            "{look}: the line's track, under no corner: {track:?}"
        );
    }
    let mut shell = fullscreen_on_dp1("return { corners = { radius = 16 } }");
    turned_up(&mut shell);
    let (scene, size) = play_indicator(&mut shell, DP1, 1.0);
    let p = Picture::paint(size, 1.0, &scene.shapes);
    let i = ((p.h as usize - 1) * p.w as usize + 2) * 4;
    let t = &shell.theme;
    let line = [t.primary.r, t.primary.g, t.primary.b, 255];
    assert_eq!(
        p.px[i..i + 4],
        line,
        "the line runs on to the monitor's edge"
    );
}

/// Along the top, anchored there, the monitor's top corners lie over the
/// line's ends as the bottom ones do along the bottom, the line's colour
/// past their curve.
#[test]
fn the_corners_lie_over_the_line_s_ends_at_the_top_too() {
    for (look, thick) in [("Glow", 3), ("Segments", 5), ("Sink", 6)] {
        let source = format!(
            "return {{ corners = {{ radius = 16, over_fullscreen = true }}, \
             sound = {{ line = SoundLine.{look}, line_edge = LineEdge.Top }} }}"
        );
        let mut shell = fullscreen_on_dp1(&source);
        turned_up(&mut shell);
        let s = spec(&mut shell, DP1, "indicator").unwrap();
        assert_eq!(s.anchor, Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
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
        let (top, bottom) = (0, thick - 1);
        assert_eq!(pixel(2, top), corner, "{look}");
        assert_eq!(pixel(17, top), line, "{look}");
        assert_eq!(pixel(2, bottom), corner, "{look}");
        assert_eq!(pixel(8, bottom), line, "{look}");
        assert_eq!(pixel(1917, top), corner, "{look}");
    }
}

/// How many frames at `hz` the indicator on monitor `id` draws while it
/// moves, from now, up to ten seconds' worth.
fn frames_while_moving(shell: &mut Shell, id: OutputId, hz: f32) -> u32 {
    let start = Instant::now();
    let mut scene = Scene::new();
    let mut n = 0;
    while shell.indicator_moving() && n < 10 * hz as u32 {
        n += 1;
        let time = start + Duration::from_secs_f32(n as f32 / hz);
        indicator_frame(shell, id, &mut scene, time).unwrap();
    }
    n
}

/// Whether `a` and `b` are the same share, give or take what an `f32`
/// loses on its way through the pixels a meter counts in.
fn near((a, m): (f32, f32), (b, n): (f32, f32)) -> bool {
    (a - b).abs() < 1e-5 && (m - n).abs() < 1e-5
}

/// A change of a line out and at rest draws frames while its level moves
/// to the new one, for under a second, and none once it is there, though
/// the line stays out.
#[test]
fn a_change_draws_frames_until_the_level_settles_and_then_none() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    turned_up(&mut shell);
    play_indicator(&mut shell, DP1, 1.0);
    let line = on(&mut shell, DP1, "indicator");
    assert!(!shell.animating(line), "out and still");
    change(&mut shell, (0.75, false), (0.8, false));
    assert!(shell.animating(line));
    let frames = frames_while_moving(&mut shell, DP1, 160.0);
    assert!((40..160).contains(&frames), "{frames} frames at 160 Hz");
    assert!(!shell.animating(line));
    assert!(!showing(&shell).going_back(), "still out");
    let shown = showing(&shell).meter(Kind::Output);
    assert!(near(shown, (0.75, 0.0)), "{shown:?}");
}

/// A key held down, a change every 50 ms, each before the last has
/// settled: the line's end moves on at every frame, never stopping or
/// turning back, to where the last change left it, and no change slows
/// it, as one that started the motion over would.
#[test]
fn a_held_key_moves_the_line_s_end_one_way() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    turned_up(&mut shell);
    play_indicator(&mut shell, DP1, 1.0);
    let (start, mut scene) = (Instant::now(), Scene::new());
    let pressed = |i: usize| i.is_multiple_of(3) && i < 18;
    let mut ends = Vec::new();
    for i in 0..90 {
        if pressed(i) {
            let volume = 0.7 + 0.05 * (i / 3 + 1) as f32;
            change(&mut shell, (volume, false), (0.8, false));
        }
        let time = start + Duration::from_secs_f32(i as f32 / 60.0);
        indicator_frame(&mut shell, DP1, &mut scene, time).unwrap();
        ends.push(showing(&shell).meter(Kind::Output).0);
    }
    let last = *ends.last().unwrap();
    assert!(near((last, 0.0), (1.0, 0.0)), "{last}");
    let on = ends.windows(2).all(|w| w[0] < w[1] || w[0] == last);
    assert!(on, "{ends:?}");
    let moved = |i: usize| ends[i] - ends[i - 1];
    for i in (2..ends.len()).filter(|&i| pressed(i)) {
        assert!(moved(i) >= moved(i - 1), "slowed at frame {i}: {ends:?}");
    }
}

/// Saved up to 150 % while the output shows at 70 % up to 100 %: its meter
/// eases to its new share while it stays out, rather than waiting until it
/// comes out again.
#[test]
fn a_settings_change_retunes_the_indicator_that_is_out() {
    let saved = Saved::new("retune", SHIPPED);
    let mut shell = saved.shell();
    sound::stand_in((0.62, false), (0.8, false));
    shell.to_redraw();
    turned_up(&mut shell);
    play_indicator(&mut shell, DP1, 1.0);
    assert!(near(showing(&shell).meter(Kind::Output), (0.7, 0.0)));
    assert!(saved.save(&mut shell, "return { sound = { most = 150 } }"));
    assert!(near(showing(&shell).meter(Kind::Output), (0.7, 0.0)));
    assert!(shell.indicator_moving());
    play_indicator(&mut shell, DP1, 1.0);
    let shown = showing(&shell).meter(Kind::Output);
    assert!(near(shown, (0.7 / 1.5, 0.0)), "{shown:?}");
    assert!(!showing(&shell).going_back());
}

/// The edge brings both levels out as they are, still from the start
/// rather than moving to them.
#[test]
fn the_edge_brings_the_columns_out_still() {
    let mut shell = listening(SHIPPED);
    let edge = on(&mut shell, DP3, "indicator-edge");
    shell.moved(edge, (1.0, 500.0));
    let delay = edge_delay(&shell, DP3);
    shell.edge.as_mut().unwrap().since -= delay;
    shell.to_redraw();
    let still = |shell: &Shell| {
        let s = showing(shell);
        near(s.meter(Kind::Output), (0.62, 0.0)) && near(s.meter(Kind::Input), (0.8, 0.0))
    };
    assert!(still(&shell));
    play_indicator(&mut shell, DP3, 0.5);
    assert!(still(&shell));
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

// ── Brightness ───────────────────────────────────────────────────────────────

/// [`listening`] with DP-1 and DP-3 each at half its brightness, read once
/// already, and Hyprland's focus on `focus`.
fn lit(source: &str, focus: &str) -> Shell {
    let mut shell = listening(source);
    brightness::stand_in(&[("DP-1", Some(50)), ("DP-3", Some(50))]);
    hyprland(focus, &[]);
    shell.to_redraw();
    shell
}

/// What `tonish msg brightness` prints of the monitors' levels.
fn brightnesses(shell: &mut Shell) -> String {
    shell.message("brightness").text
}

/// On the focused monitor, whose brightness the key turns, with the
/// sound's two levels above it, and its meter easing to the new level.
#[test]
fn a_brightness_step_brings_the_indicator_out_on_its_monitor_with_three_columns() {
    let mut shell = lit(SHIPPED, "DP-3");
    assert!(
        shell.indicator.is_none(),
        "the readings alone bring nothing"
    );
    assert_eq!(shell.message("brightness up").text, "ok");
    shell.to_redraw();
    let s = showing(&shell);
    assert_eq!(
        (s.output, s.form, s.changed),
        (DP3, Form::Columns, Some(Kind::Brightness))
    );
    assert!(s.holds(Kind::Output) && s.holds(Kind::Input) && s.holds(Kind::Brightness));
    assert!(
        near(s.meter(Kind::Brightness), (0.5, 0.0)),
        "from where it was"
    );
    play_indicator(&mut shell, DP3, 1.0);
    let shown = showing(&shell).meter(Kind::Brightness);
    assert!(near(shown, (0.55, 0.0)), "{shown:?}");
}

/// Found, or read again where it was, as the panel opening reads it, a
/// monitor's brightness brings nothing; read again moved, it does.
#[test]
fn a_first_brightness_reading_shows_nothing() {
    let mut shell = listening(SHIPPED);
    brightness::stand_in(&[("DP-1", Some(50))]);
    shell.to_redraw();
    assert!(shell.indicator.is_none(), "found");
    brightness::stand_in(&[("DP-1", Some(50))]);
    shell.to_redraw();
    assert!(shell.indicator.is_none(), "read again where it was");
    brightness::stand_in(&[("DP-1", Some(70))]);
    shell.to_redraw();
    let s = showing(&shell);
    assert_eq!((s.output, s.changed), (DP1, Some(Kind::Brightness)));
}

/// A key's message starts the reader, whose first reading comes with the
/// step it makes: the step still shows, from where it was set from.
#[test]
fn a_step_tonish_makes_shows_even_with_the_first_reading() {
    let mut shell = listening(SHIPPED);
    hyprland("DP-3", &[]);
    shell.to_redraw();
    brightness::stand_in(&[("DP-3", Some(50))]);
    assert_eq!(shell.message("brightness up").text, "ok");
    shell.to_redraw();
    let s = showing(&shell);
    assert_eq!((s.output, s.changed), (DP3, Some(Kind::Brightness)));
    assert!(
        near(s.meter(Kind::Brightness), (0.5, 0.0)),
        "from where it was"
    );
    play_indicator(&mut shell, DP3, 1.0);
    assert!(near(showing(&shell).meter(Kind::Brightness), (0.55, 0.0)));
}

/// On DP-3, which has no brightness tonish can set, a change of the sound
/// brings out the sound's levels alone; on DP-1, its brightness with them.
#[test]
fn a_monitor_without_brightness_gets_no_brightness_column() {
    for (focus, id, lit) in [("DP-3", DP3, false), ("DP-1", DP1, true)] {
        let mut shell = listening(SHIPPED);
        brightness::stand_in(&[("DP-1", Some(50)), ("DP-3", None)]);
        hyprland(focus, &[]);
        shell.to_redraw();
        turned_up(&mut shell);
        let s = showing(&shell);
        assert_eq!(s.output, id);
        assert!(s.holds(Kind::Output) && s.holds(Kind::Input), "{focus}");
        assert_eq!(s.holds(Kind::Brightness), lit, "{focus}");
    }
}

/// Up a notch over the brightness's meter, by `brightness.step`, on the
/// indicator's own monitor alone, and the sound as it was.
#[test]
fn the_wheel_over_the_brightness_column_steps_its_monitor() {
    let mut shell = lit(SHIPPED, "DP-1");
    turned_up(&mut shell);
    play_indicator(&mut shell, DP1, 1.0);
    let on = on(&mut shell, DP1, "indicator");
    let (x, y) = icon(&shell, DP1, Kind::Brightness);
    let column = (x, y + 30.0);
    shell.moved(on, column);
    shell.scrolled(on, column, Scroll::Steps(-1.0), None);
    assert_eq!(brightnesses(&mut shell), "DP-1 55% DP-3 50%");
    assert_eq!(sound::level(Target::Output), Some((0.7, false)));
    assert_eq!(sound::level(Target::Input), Some((0.8, false)));
}

/// A quarter of the way up its meter is 25 %; the sun, with no mute,
/// does nothing and gets no hand.
#[test]
fn a_press_on_the_brightness_meter_sets_it_there() {
    let mut shell = lit(SHIPPED, "DP-1");
    turned_up(&mut shell);
    play_indicator(&mut shell, DP1, 1.0);
    let on = on(&mut shell, DP1, "indicator");
    let low = meter(&shell, DP1, Kind::Brightness, 0.25);
    shell.moved(on, low);
    shell.pressed(on, low, Button::Left);
    shell.released(on, low, Button::Left);
    assert_eq!(brightnesses(&mut shell), "DP-1 25% DP-3 50%");
    let sun = icon(&shell, DP1, Kind::Brightness);
    assert_ne!(shell.cursor(on, sun), engine::Cursor::Pointer);
    shell.pressed(on, sun, Button::Left);
    shell.released(on, sun, Button::Left);
    assert_eq!(brightnesses(&mut shell), "DP-1 25% DP-3 50%");
    assert_eq!(sound::level(Target::Output), Some((0.7, false)));
}

#[test]
fn over_a_fullscreen_window_a_brightness_change_shows_the_line() {
    let mut shell = fullscreen_on_dp1(SHIPPED);
    brightness::stand_in(&[("DP-1", Some(50))]);
    shell.to_redraw();
    assert_eq!(shell.message("brightness up").text, "ok");
    shell.to_redraw();
    let s = showing(&shell);
    assert_eq!(
        (s.output, s.form, s.changed),
        (DP1, Form::Line, Some(Kind::Brightness))
    );
    assert!(spec(&mut shell, DP1, "indicator").is_some());
    play_indicator(&mut shell, DP1, 1.0);
    assert!(near(showing(&shell).meter(Kind::Brightness), (0.55, 0.0)));
}

// ── The levels the settings switch on ────────────────────────────────────────

/// With the input and the brightness off, their changes bring nothing, and
/// the output's brings out the output alone.
#[test]
fn a_switched_off_level_neither_shows_nor_brings_the_indicator_out() {
    let off = "return { sound = { indicator_input = false, indicator_brightness = false } }";
    let mut shell = lit(off, "DP-1");
    change(&mut shell, (0.62, false), (0.8, true));
    assert!(shell.indicator.is_none(), "the input's mute");
    assert_eq!(shell.message("brightness up").text, "ok");
    shell.to_redraw();
    assert!(shell.indicator.is_none(), "the brightness");
    turned_up(&mut shell);
    let s = showing(&shell);
    assert_eq!(s.changed, Some(Kind::Output));
    assert!(s.holds(Kind::Output) && !s.holds(Kind::Input) && !s.holds(Kind::Brightness));
}

/// With nothing to hold, the edge would bring out nothing, so it takes no
/// pointer; and no change brings the indicator out.
#[test]
fn with_every_level_switched_off_the_edge_is_not_listed() {
    let off = "return { sound = { indicator_output = false, indicator_input = false, \
               indicator_brightness = false } }";
    let mut shell = lit(off, "DP-1");
    for id in [DP1, DP3] {
        assert_eq!(spec(&mut shell, id, "indicator-edge"), None);
    }
    turned_up(&mut shell);
    assert_eq!(shell.message("brightness up").text, "ok");
    shell.to_redraw();
    assert!(shell.indicator.is_none());
}

/// With the output off, a change of the input brings out the input and the
/// brightness, in a box shorter than the one that holds all three.
#[test]
fn the_indicator_holds_only_the_switched_on_levels() {
    let length = |source: &str| {
        let mut shell = lit(source, "DP-1");
        change(&mut shell, (0.62, false), (0.8, true));
        let s = showing(&shell);
        assert_eq!(s.changed, Some(Kind::Input), "{source}");
        let held = [Kind::Output, Kind::Input, Kind::Brightness].map(|k| s.holds(k));
        (held, spec(&mut shell, DP1, "indicator").unwrap().size.1)
    };
    let (two, short) = length("return { sound = { indicator_output = false } }");
    let (three, long) = length(SHIPPED);
    assert_eq!(two, [false, true, true]);
    assert_eq!(three, [true, true, true]);
    assert!(short < long, "{short} {long}");
}

// ── Beside the power menu ────────────────────────────────────────────────────

/// Out and at rest on DP-1, with the power menu then opened there by a
/// message, before any of its frames: Lock and Log out through commands that
/// do nothing, so that no test locks the screen it runs on.
fn menu_opening() -> Shell {
    let mut shell = out_on_dp1(r#"return { power = { lock = "true", logout = "true" } }"#);
    assert_eq!(shell.message("power open").text, "ok");
    shell.to_redraw();
    shell
}

/// The popup's frame on DP-1 at `time`, and what the engine asks after it.
/// The scene it drew, empty without a popup.
fn popup_frame(shell: &mut Shell, time: Instant) -> Scene {
    let mut scene = Scene::new();
    let Some(spec) = shell.popup() else {
        return scene;
    };
    let mut paint = Paint {
        scene: &mut scene,
        size: (spec.size.0 as f32, spec.size.1 as f32),
        scale: 1.0,
        time,
    };
    shell.draw_popup(DP1, &mut paint);
    shell.to_redraw();
    scene
}

/// Where the indicator hangs from on DP-1, across, and whether its own
/// surface is listed there.
fn hung(shell: &mut Shell) -> (f32, bool) {
    let (_, _, edge) = shell.indicator_place(DP1).unwrap();
    let listed = specs(shell, DP1).iter().any(|s| s.name == "indicator");
    (edge.edge, listed)
}

/// It waits where it is until the menu's side reaches it, rather than
/// jumping to where the menu will rest, and its own surface draws it there
/// too, so that the popup's first frame need not come before it goes.
#[test]
fn as_the_power_menu_opens_the_indicator_waits_at_the_edge_on_both_surfaces() {
    let mut shell = menu_opening();
    let right = right_edge(&shell.monitors[&DP1]).edge;
    assert!(shell.indicator_beside(DP1));
    assert_eq!(hung(&mut shell), (right, true));
}

#[test]
fn the_indicator_moves_out_with_the_menu_s_side_and_its_surface_goes() {
    let mut shell = menu_opening();
    let right = right_edge(&shell.monitors[&DP1]).edge;
    let start = Instant::now();
    let mut out = Vec::new();
    for i in 0..60 {
        popup_frame(&mut shell, start + Duration::from_secs_f32(i as f32 / 60.0));
        out.push(hung(&mut shell).0);
    }
    let [side, _] = shell.popup.as_ref().unwrap().rect();
    let (edge, listed) = hung(&mut shell);
    assert!(
        (edge - side.x).abs() < 1.0,
        "on the menu's side: {edge} {}",
        side.x
    );
    assert!(!listed, "its own surface gone");
    // From the edge to the menu's side through the frames between, rather
    // than in one jump.
    let between = out.iter().filter(|&&x| x < right - 1.0 && x > side.x + 1.0);
    assert!(between.count() >= 3, "{out:?}");
}

/// Set to come out at the top of the edge, it hangs from the middle of the
/// menu's side once the menu is out, as it always does there.
#[test]
fn beside_the_power_menu_the_box_keeps_to_the_middle_of_its_side() {
    let mut shell = out_on_dp1(
        r#"return { power = { lock = "true", logout = "true" },
            sound = { indicator_place = IndicatorPlace.Top } }"#,
    );
    let (s, look, edge) = shell.indicator_place(DP1).unwrap();
    let [p0, _] = indicator::bounds(s, &look, &edge);
    assert!(p0.y < 100.0, "at the top on its own: {p0:?}");
    assert_eq!(shell.message("power open").text, "ok");
    shell.to_redraw();
    let start = Instant::now();
    for i in 0..60 {
        popup_frame(&mut shell, start + Duration::from_secs_f32(i as f32 / 60.0));
    }
    let (s, look, side) = shell.indicator_place(DP1).unwrap();
    assert!(
        side.edge < right_edge(&shell.monitors[&DP1]).edge,
        "out with the menu"
    );
    let [p0, p1] = indicator::bounds(s, &look, &side);
    let middle = (side.straight.0 + side.straight.1) / 2.0;
    assert!(
        ((p0.y + p1.y) / 2.0 - middle).abs() < 0.5,
        "{p0:?} {p1:?} by {middle}"
    );
}

/// Beside the menu while it folds, back into the edge with its side, and on
/// its own surface again where that side has come back in, before the menu
/// has gone, so that no frame shows it nowhere.
#[test]
fn the_indicator_folds_back_with_the_menu_and_its_surface_comes_back_first() {
    let mut shell = menu_opening();
    let right = right_edge(&shell.monitors[&DP1]).edge;
    let start = Instant::now();
    let at = |i: u32| start + Duration::from_secs_f32(i as f32 / 60.0);
    for i in 0..60 {
        popup_frame(&mut shell, at(i));
    }
    shell.message("power close");
    shell.to_redraw();
    assert!(shell.indicator_beside(DP1), "beside the menu as it folds");
    let mut back_first = false;
    for i in 60..240 {
        popup_frame(&mut shell, at(i));
        if shell.popup.is_none() {
            break;
        }
        let (edge, listed) = hung(&mut shell);
        back_first |= listed && edge == right;
    }
    assert!(shell.popup.is_none(), "the menu has gone");
    assert!(
        back_first,
        "its own surface back while the menu still showed"
    );
    assert!(!shell.indicator_beside(DP1));
    assert!(specs(&mut shell, DP1).iter().any(|s| s.name == "indicator"));
}

/// Out beside the open power menu, the box casts its shadow to its far
/// side, into the popup, and none past the menu's side it hangs from, onto
/// the menu, which casts its own.
#[test]
fn the_indicator_beside_the_power_menu_casts_its_shadow_past_the_menu() {
    let mut shell = menu_opening();
    let start = Instant::now();
    let mut scene = Scene::new();
    for i in 0..60 {
        scene = popup_frame(&mut shell, start + Duration::from_secs_f32(i as f32 / 60.0));
    }
    let (s, look, side) = shell.indicator_place(DP1).unwrap();
    assert!(side.edge < right_edge(&shell.monitors[&DP1]).edge);
    let [p0, p1] = indicator::bounds(s, &look, &side);
    let picture = Picture::paint((1920.0, 1080.0), 1.0, &scene.shapes);
    let middle = ((p0.y + p1.y) / 2.0) as usize;
    let beside = crate::testing::at(&picture.px, 1920, (p0.x as usize - 3, middle));
    assert!(crate::testing::shaded(beside), "{beside:?}");
    // Its shadow is the one soft shape round the box that reaches past its
    // far side: the menu's is taller, and the bar's lies along the top.
    let round = |[a, b]: [Point; 2]| a.x < p0.x && a.y > p0.y - 20.0 && b.y < p1.y + 20.0;
    let theirs: Vec<_> = (scene.shapes.iter())
        .filter(|s| s.soft() > 0.0 && round(s.bounds()))
        .map(|s| s.bounds())
        .collect();
    assert_eq!(theirs.len(), 1, "{theirs:?}");
    assert!(theirs[0][1].x <= side.edge, "{theirs:?} past {}", side.edge);
}
