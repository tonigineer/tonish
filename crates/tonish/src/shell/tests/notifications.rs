//! The notifications' column as the shell shows it, on DP-1 and DP-3: on
//! which monitor and where it hangs, its time, the pointer on it, what a
//! press on it does, and when it lets a notification out; and the test
//! notification's row on the command line, crossed out while tonish shows
//! none.

use std::time::Duration;

use engine::{Anchor, Layer, Side};
use jiff::Zoned;
use renderer::{Point, Rgba};

use super::*;
use crate::shell::hover::HOVER;
use crate::widgets::notifications::column::{self, Hit, LINGER};
use crate::widgets::notifications::server::{
    self, Notification, Reason, Serving, Signal, Timeout, Urgency,
};
use crate::widgets::notifications::{Dnd, NAME, Quiet, dnd, set_dnd};

/// The bell on the bar near its end, with room to its right that keeps
/// the column from the bar's end: eight spacers, since one is at most 40
/// wide.
const BELL: &str = r#"return { widgets = { left = {}, center = {}, right = { "notifications",
    "spacer", "spacer", "spacer", "spacer", "spacer", "spacer", "spacer", "spacer", "clock" } },
    spacer = { width = 40 } }"#;

/// [`BELL`] with `notifications` inside its `notifications` table.
fn bell_and(notifications: &str) -> String {
    let rest = BELL.strip_suffix(" }").unwrap();
    format!("{rest}, notifications = {{ {notifications} }} }}")
}

/// Settings `source` on DP-1 and DP-3, tonish serving the notifications.
fn serving(source: &str) -> Shell {
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    shell.to_reshape();
    shell
}

/// From Mail, saying `summary`.
fn note(summary: &str) -> Notification {
    server::sample("Mail", summary)
}

/// As [`note`], of low urgency.
fn low(summary: &str) -> Notification {
    let mut n = note(summary);
    n.urgency = Urgency::Low;
    n
}

/// `n` sent, as the shell hears of it at the next nudge.
fn sent(shell: &mut Shell, n: Notification) -> u32 {
    let id = server::stand_in(0, n);
    shell.to_redraw();
    id
}

fn column(shell: &mut Shell) -> &mut column::Column {
    shell.column.as_mut().expect("the column shows")
}

/// The column's frames on monitor `id` at 60 Hz for `seconds`, for as long
/// as it is listed there.
fn play_column(shell: &mut Shell, id: OutputId, seconds: f32) {
    let start = Instant::now();
    for i in 0..=(seconds * 60.0) as u32 {
        let specs = specs(shell, id);
        let Some(si) = specs.iter().position(|s| s.name == "notifications") else {
            break;
        };
        let size = (specs[si].size.0 as f32, specs[si].size.1 as f32);
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size,
            scale: 1.0,
            time: start + Duration::from_secs_f32(i as f32 / 60.0),
        };
        shell.draw(id, SurfaceId(si), &mut paint);
    }
}

/// The topmost point on the column's surface on monitor `id` that is on
/// `hit`.
fn point_on(shell: &mut Shell, id: OutputId, hit: Hit) -> (f32, f32) {
    let size = spec(shell, id, "notifications").unwrap().size;
    let c = shell.column.as_ref().unwrap();
    let hang = shell.column_hang(id).unwrap();
    let size = (size.0 as f32, size.1 as f32);
    for y in (0..size.1 as u32).step_by(2) {
        for x in (0..size.0 as u32).step_by(2) {
            let at = (x as f32 + 0.5, y as f32 + 0.5);
            if column::hit(c, &hang, size, at) == Some(hit) {
                return at;
            }
        }
    }
    panic!("no {hit:?} on the column");
}

/// A left press on `hit` of the column on monitor `id`.
fn press(shell: &mut Shell, id: OutputId, hit: Hit) {
    let at = point_on(shell, id, hit);
    let on = on(shell, id, "notifications");
    shell.moved(on, at);
    shell.pressed(on, at, Button::Left);
    shell.to_redraw();
}

/// Where along the monitor the middle of the column's surface on `id` is.
fn middle(shell: &mut Shell, id: OutputId) -> f32 {
    let s = spec(shell, id, "notifications").unwrap();
    s.margin.3 as f32 + s.size.0 as f32 / 2.0
}

fn due_in(shell: &Shell) -> Option<Duration> {
    shell
        .column_due()
        .map(|at| at.saturating_duration_since(Instant::now()))
}

// ── Where it hangs ───────────────────────────────────────────────────────────

/// Below the bar's edge, centred on the bell, over every window, taking
/// the pointer.
#[test]
fn a_notification_lists_the_column_under_the_bell_of_the_focused_monitor() {
    let mut shell = serving(BELL);
    hyprland("DP-3", &[]);
    shell.to_redraw();
    shell.to_reshape();
    sent(&mut shell, note("Hi"));
    assert!(shell.to_reshape());
    assert_eq!(spec(&mut shell, DP1, "notifications"), None);
    let s = spec(&mut shell, DP3, "notifications").unwrap();
    let anchor = Anchor::TOP | Anchor::LEFT;
    assert_eq!(
        (s.layer, s.anchor, s.margin.0),
        (Layer::Overlay, anchor, 44)
    );
    assert_eq!((s.exclusive, s.input, s.gpu), (-1, true, true));
    let bell = shell.widget_on(DP3, NAME).unwrap();
    let bar = spec(&mut shell, DP3, "panel").unwrap();
    let under = bar.margin.3 as f32 + bell.middle.0;
    assert!(
        (middle(&mut shell, DP3) - under).abs() <= 1.0,
        "{s:?} {under}"
    );
    assert_eq!(column(&mut shell).output, DP3);
}

/// Of the monitor in focus, the first without Hyprland.
#[test]
fn without_a_bell_it_hangs_from_the_bar_s_middle() {
    let mut shell = serving(&clock_and(""));
    sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).output, DP1);
    assert!((middle(&mut shell, DP1) - 960.0).abs() <= 1.0);
}

/// As near the bar's start or end as its concave corners let it come, at
/// DP-1's sides, which the shipped bar spans, and from the bar's middle
/// though the bar holds the bell.
#[test]
fn the_column_comes_out_where_from_says() {
    let saved = Saved::new("notifications-from", BELL);
    let mut shell = saved.shell();
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    sent(&mut shell, note("Hi"));
    let bar = spec(&mut shell, DP1, "panel").unwrap();
    let bell = bar.margin.3 as f32 + shell.widget_on(DP1, NAME).unwrap().middle.0;
    let mut came = |from: &str| {
        saved.save(&mut shell, &bell_and(&format!("from = From.{from}")));
        let s = spec(&mut shell, DP1, "notifications").unwrap();
        (s.margin.3, s.margin.3 + s.size.0 as i32)
    };
    let middle = |(a, b): (i32, i32)| (a + b) as f32 / 2.0;
    let under_bell = came("Bell");
    assert!((middle(under_bell) - bell).abs() <= 1.0, "{under_bell:?}");
    let in_middle = came("Middle");
    assert!((middle(in_middle) - 960.0).abs() <= 1.0, "{in_middle:?}");
    assert_eq!(came("Start").0, 0);
    assert_eq!(came("End").1, 1920);
}

#[test]
fn the_newest_is_at_the_top() {
    let mut shell = serving(BELL);
    let first = sent(&mut shell, note("First"));
    let second = sent(&mut shell, note("Second"));
    play_column(&mut shell, DP1, 1.0);
    assert_eq!(column(&mut shell).ids(), [second, first]);
    let top = point_on(&mut shell, DP1, Hit::Section(second));
    let below = point_on(&mut shell, DP1, Hit::Section(first));
    assert!(top.1 < below.1, "{top:?} {below:?}");
}

/// The rest wait out of sight, and come out as the panel opens, which
/// lists them all; the column goes back into the bar meanwhile.
#[test]
fn past_shown_a_more_pill_opens_the_panel() {
    let source = BELL.replace("spacer = {", "notifications = { shown = 2 }, spacer = {");
    let mut shell = serving(&source);
    let ids: Vec<u32> = (0..3)
        .map(|i| sent(&mut shell, note(&format!("{i}"))))
        .collect();
    play_column(&mut shell, DP1, 1.0);
    assert_eq!(column(&mut shell).ids().len(), 3);
    press(&mut shell, DP1, Hit::More);
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(column(&mut shell).ids().is_empty());
    let kept: Vec<u32> = server::history().iter().map(|n| n.id).collect();
    assert_eq!(kept, [ids[2], ids[1], ids[0]]);
}

/// The column hangs where the hover would, and says more, so resting on
/// the bell shows no hover until the column has gone back in.
#[test]
fn the_bell_s_hover_stays_in_while_the_column_hangs_from_it() {
    let mut shell = serving(BELL);
    sent(&mut shell, note("Hi"));
    let bar = on(&mut shell, DP1, "panel");
    let bell = widget_on_bar(&mut shell, NAME);
    let rest = |shell: &mut Shell| {
        shell.moved(bar, bell);
        shell.resting.as_mut().unwrap().since -= HOVER;
        shell.to_redraw();
    };
    rest(&mut shell);
    assert!(shell.popup.is_none());
    column(&mut shell).age(Duration::from_secs(5));
    shell.to_redraw();
    play_column(&mut shell, DP1, 1.5);
    assert!(shell.column.is_none());
    shell.left(bar);
    rest(&mut shell);
    assert_eq!(shell.content, Content::Hover(NAME));
}

/// At a `scale`, its surface lands up to half a logical pixel from where
/// the shell asks for it, as the bar's edge does, and it hangs from the
/// bar's edge as that landed, its surface and its fill over the bar's line
/// wherever they land. At the user's `scale` of 1.25, with a bar 22 thick
/// and a line of 4, a row of the line one physical pixel high ran across
/// every notification; with a line of 2, its surface landed below the
/// line's start.
#[test]
fn at_a_scale_no_line_runs_between_the_column_and_the_bar() {
    for (scale, border) in [(1.25f32, 4.0f32), (1.25, 2.0), (1.4, 3.0), (1.75, 2.0)] {
        let source = BELL.replacen(
            "return {",
            &format!(
                r##"return {{ scale = {scale}, border = {border}, border_color = "#ffc40b",
                bar = {{ thickness = 22 }},"##
            ),
            1,
        );
        let mut shell = serving(&source);
        sent(&mut shell, note("Hi"));
        play_column(&mut shell, DP1, 1.5);
        let x = middle(&mut shell, DP1);
        let names = ["panel", "notifications"];
        let shown = shown_down(&mut shell, scale, &names, x);
        let hang = shell.column_hang(DP1).unwrap();
        let rows = (22.0, hang.edge.edge + 4.0);
        let fill = shell.theme.surface;
        let alone = fill_alone(&shown, rows, 2.0 * scale, fill);
        assert_eq!(alone, Ok(()), "at {scale} with a border of {border}");
    }
}

// ── Off the bar ──────────────────────────────────────────────────────────────

/// A bar down the left and a frame 8 wide, the notifications from the
/// top's end: the Caelestia profile's place. Without the line of its time,
/// so that the column is its fill alone along its edges.
const TOP_RIGHT: &str = r#"return { bar = { orientation = Orientation.Vertical },
    frame = { width = 8 },
    notifications = { edge = Edge.Top, from = From.End, time_left = { show = false } } }"#;

/// In the `notifications` table, no line of a notification's time.
const NO_TIME: &str = "time_left = { show = false }";

/// The column on DP-1 at rest as its surface shows it: its hang, its
/// width and its depth, and the colour at a point on the monitor, clear
/// off its surface.
fn hung(shell: &mut Shell) -> (column::Hang, f32, f32, impl Fn(f32, f32) -> [u8; 4] + use<>) {
    play_column(shell, DP1, 1.5);
    let hang = shell.column_hang(DP1).unwrap();
    let (w, rest) = {
        let c = column(shell);
        (c.look().width(), c.rest())
    };
    let (scene, spec) = column_drawn(shell, DP1, Instant::now()).unwrap();
    let size = (spec.size.0 as f32, spec.size.1 as f32);
    let p = renderer::snapshot::Picture::paint(size, 1.0, &scene.shapes);
    let at = move |x: f32, y: f32| {
        let (x, y) = (x - spec.margin.3 as f32, y - spec.margin.0 as f32);
        if (0.0..size.0).contains(&x) && (0.0..size.1).contains(&y) {
            crate::testing::at(&p.px, p.w as usize, (x as usize, y as usize))
        } else {
            [0; 4]
        }
    };
    (hang, w, rest, at)
}

/// With the bar down the left, where the bar's own end is the bottom
/// left: against the frame's inside at the top and at the right, and
/// nowhere near the monitor's middle.
#[test]
fn from_the_top_s_end_a_notification_hangs_at_the_top_right() {
    let mut shell = serving(TOP_RIGHT);
    sent(&mut shell, note("Hi"));
    let (hang, w, rest, at) = hung(&mut shell);
    assert_eq!((hang.edge.side, hang.edge.edge), (Side::Below, 8.0));
    assert_eq!(hang.start + w, 1912.0, "{hang:?}");
    let s = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(s.anchor, Anchor::TOP | Anchor::LEFT);
    assert!(
        s.margin.0 <= 8 && s.margin.3 + s.size.0 as i32 >= 1912,
        "{s:?}"
    );
    let fill = shell.theme.surface;
    assert!(is(at(1912.0 - w / 2.0, 9.5), fill));
    assert_eq!(at(960.0, 8.0 + rest / 2.0), [0; 4]);
}

/// The edge across its end may be the bar's: from the top's start, beside a
/// bar down the left, it lies in the corner against the bar's edge.
#[test]
fn at_the_top_s_start_the_column_lies_against_a_bar_down_the_left() {
    let mut shell = serving(&TOP_RIGHT.replace("From.End", "From.Start"));
    sent(&mut shell, note("Hi"));
    let (hang, _, rest, at) = hung(&mut shell);
    let bar = hang.corner.expect("in the corner");
    assert_eq!(bar.side, Side::Right);
    assert!((30.0..60.0).contains(&bar.edge), "the bar's edge: {bar:?}");
    assert_eq!(hang.start, bar.edge);
    let fill = shell.theme.surface;
    for y in [8.5, 8.0 + rest - 0.5] {
        let px = at(bar.edge + 0.5, y);
        assert!(is(px, fill), "{y}: {px:?}");
    }
}

/// From the frame's inside edge on the side the setting names, its line
/// included, in the middle of it, in the frame's colour; the bell on the
/// bar counts as the middle there.
#[test]
fn off_the_bar_the_column_hangs_from_the_frame_s_inside_edge() {
    let framed = |edge: &str| {
        let source = bell_and(&format!("edge = Edge.{edge}, {NO_TIME}")).replacen(
            "return {",
            r##"return { border = 2, frame = { width = 8, color = "#ff00ff" },"##,
            1,
        );
        let mut shell = serving(&source);
        sent(&mut shell, note("Hi"));
        shell
    };
    let magenta = Rgba::from_hex(0xff00ff, 1.0);
    let cases = [
        ("Right", Side::Left, 1910.0, 540.0),
        ("Bottom", Side::Above, 1070.0, 960.0),
        ("Left", Side::Right, 10.0, 540.0),
    ];
    for (edge, side, across, middle) in cases {
        let mut shell = framed(edge);
        let (hang, w, rest, at) = hung(&mut shell);
        assert!(hang.fixed && !hang.free, "{edge}: {hang:?}");
        assert_eq!((hang.edge.side, hang.edge.edge), (side, across), "{edge}");
        // Along the top or the bottom, its width is centred; down a side,
        // its first head is.
        let (lo, hi) = match side {
            Side::Above | Side::Below => (hang.start, hang.start + w),
            _ => (hang.start, hang.start + rest),
        };
        assert!(lo < middle && middle < hi, "{edge}: {lo} to {hi}");
        // In its padding, three from its side and three from the edge.
        let p = hang.edge.at(hang.start + 3.0, 3.0);
        assert!(is(at(p.x, p.y), magenta), "{edge}: {:?}", at(p.x, p.y));
    }
}

/// Beside it, where it leaves the edge, its fill curves out into the
/// frame, as a card docked there does, rather than meet it square.
#[test]
fn its_joints_to_the_frame_curve_with_the_inverse_radius() {
    let joint = |inverse: f32| {
        let source = format!(
            "return {{ frame = {{ width = 8 }}, hover = {{ inverse_radius = {inverse} }},
            notifications = {{ edge = Edge.Bottom, from = From.Middle, {NO_TIME} }} }}"
        );
        let mut shell = serving(&source);
        sent(&mut shell, note("Hi"));
        let (hang, w, _, at) = hung(&mut shell);
        let fill = shell.theme.surface;
        let px = |along: f32, across: f32| {
            let p = hang.edge.at(along, across);
            is(at(p.x, p.y), fill)
        };
        let (s, e) = (hang.start, hang.start + w);
        (
            [px(s - 3.5, 2.5), px(e + 3.5, 2.5)],
            [px(s - 12.5, 12.5), px(e + 12.5, 12.5)],
        )
    };
    assert_eq!(joint(16.0), ([true; 2], [false; 2]));
    assert_eq!(joint(0.0), ([false; 2], [false; 2]));
}

/// It takes the place of the frame's curve in the corner: its fill along
/// both edges all the way, curving out into the top edge at its left and
/// into the right edge under it, and only its corner toward the windows
/// round.
#[test]
fn at_an_edge_s_end_the_column_fills_the_corner_and_touches_both_edges() {
    let source = TOP_RIGHT.replace(
        "width = 8 }",
        "width = 8, inverse_radius = 16 }, hover = { inverse_radius = 16 }",
    );
    let mut shell = serving(&source);
    sent(&mut shell, note("Hi"));
    let (hang, w, rest, at) = hung(&mut shell);
    let across = hang.corner.expect("in the corner");
    assert_eq!((across.side, across.edge), (Side::Left, 1912.0));
    let (left, far) = (1912.0 - w, 8.0 + rest);
    assert_eq!(hang.start, left);
    let fill = shell.theme.surface;
    let filled = |x: f32, y: f32| is(at(x, y), fill);
    let mut x = left + 0.5;
    while x < 1912.0 {
        assert!(filled(x, 8.5), "along the top at {x}: {:?}", at(x, 8.5));
        x += 1.0;
    }
    let mut y = 8.5;
    while y < far {
        assert!(
            filled(1911.5, y),
            "down the right at {y}: {:?}",
            at(1911.5, y)
        );
        y += 1.0;
    }
    assert!(filled(left - 3.5, 10.5), "into the top edge");
    assert!(!filled(left - 12.5, 20.5));
    assert!(filled(1909.5, far + 3.5), "into the right edge");
    assert!(!filled(1899.5, far + 12.5));
    assert!(!filled(left + 0.5, far - 0.5), "round toward the windows");
    assert!(filled(left + 12.5, far - 12.5));
}

/// The top right corner is where a panel of the bar down the left opens,
/// as `panel.opens` ships: the column goes below the clock's panel there,
/// 295 deep from the frame's inside at 8, free of the edge.
#[test]
fn a_notification_moves_out_of_the_way_of_a_panel_at_its_place() {
    let widgets = r#"return { widgets = { left = {}, center = { "clock" }, right = {} },"#;
    let mut shell = serving(&TOP_RIGHT.replacen("return {", widgets, 1));
    sent(&mut shell, note("Hi"));
    let (hang, w, _, _) = hung(&mut shell);
    assert_eq!(
        (hang.free, hang.edge.edge, hang.start + w),
        (false, 8.0, 1912.0)
    );
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (1472.0, 8.0, 1912.0, 303.0));
    shell.to_redraw();
    let (hang, w, _, _) = hung(&mut shell);
    assert!(hang.free && hang.edge.edge >= 303.0, "{hang:?}");
    assert_eq!(hang.start + w, 1912.0);
}

/// DP-1 as a monitor of 1920 × 1200 physical pixels at 1.25, 1536 × 960
/// logical ones.
fn monitor_at_1_25() -> Output {
    Output {
        size: (1536.0, 960.0),
        mode: Some(((1920, 1200), 60_000)),
        scale: 2,
        ..output(1, "DP-1")
    }
}

/// The frame's, the bar's and the column's surfaces on [`monitor_at_1_25`],
/// each drawn as the engine draws it and placed as the compositor places
/// it, one over another over black: the monitor's physical pixels, as
/// premultiplied BGRA, 1920 across.
fn shown_at_1_25(shell: &mut Shell, time: Instant) -> Vec<u8> {
    let own = 1.25;
    let (w, h) = (1920usize, 1200usize);
    let listed = shell.surfaces(&monitor_at_1_25());
    let m = &shell.monitors[&DP1];
    let (screen, zoom) = (m.output.size, m.config.scale);
    let factor = own * zoom;
    let physical = |v: i32| (v as f32 * own).round() as usize;
    let mut shown = vec![0u8; w * h * 4];
    for (i, spec) in listed.iter().enumerate() {
        if !["frame", "panel", "notifications"].contains(&spec.name) {
            continue;
        }
        let l = engine::lands(spec, screen, zoom);
        let (top, right, bottom, left) = engine::logical(spec.clone(), zoom).shade;
        let (x0, y0) = (physical(l.at.0), physical(l.at.1));
        let x1 = physical(l.at.0 + l.band.0 + l.size.0 + right as i32);
        let y1 = physical(l.at.1 + l.band.1 + l.size.1 + bottom as i32);
        let (bw, bh) = (x1 - x0, y1 - y0);
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (l.size.0 as f32 / zoom, l.size.1 as f32 / zoom),
            scale: factor,
            time,
        };
        shell.draw(DP1, SurfaceId(i), &mut paint);
        let mut px = vec![0; bw * bh * 4];
        let origin = (physical(left as i32) as i32, physical(top as i32) as i32);
        renderer::cpu::draw_at(&mut px, bw, bh, factor, origin, &scene.shapes);
        for y in 0..bh.min(h - y0) {
            for x in 0..bw.min(w - x0) {
                let over = &px[(y * bw + x) * 4..][..4];
                let under = &mut shown[((y0 + y) * w + x0 + x) * 4..][..4];
                let through = 255 - u32::from(over[3]);
                for c in 0..4 {
                    under[c] = (u32::from(over[c]) + u32::from(under[c]) * through / 255) as u8;
                }
            }
        }
    }
    shown
}

/// The column at rest in the top right corner of [`monitor_at_1_25`], with
/// the settings `source`, as [`shown_at_1_25`] has it, and the rows its
/// side lies along the frame's right side in, clear of the top's joint and
/// of its far side's curve into the frame.
fn cornered_at_1_25(source: &str) -> (Vec<u8>, std::ops::Range<usize>) {
    let mut shell = Shell::new(source.into());
    shell.surfaces(&monitor_at_1_25());
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    shell.to_reshape();
    sent(&mut shell, note("Hi"));
    let start = Instant::now();
    let frame = |i: u32| start + Duration::from_secs_f32(i as f32 / 60.0);
    for i in 0..120 {
        let listed = shell.surfaces(&monitor_at_1_25());
        let si = (listed.iter()).position(|s| s.name == "notifications");
        let (si, spec) = si.map(|i| (i, &listed[i])).expect("the column shows");
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (spec.size.0 as f32, spec.size.1 as f32),
            scale: 1.0,
            time: frame(i),
        };
        shell.draw(DP1, SurfaceId(si), &mut paint);
    }
    let hang = shell.column_hang(DP1).unwrap();
    let rest = column(&mut shell).rest();
    assert!(hang.corner.is_some(), "{hang:?}");
    let shown = shown_at_1_25(&mut shell, frame(120));
    let factor = 1.25 * 1.25;
    let top = ((hang.edge.edge + 4.0) * factor) as usize;
    let bottom = ((hang.edge.edge + rest - 4.0) * factor) as usize;
    assert!(bottom > top + 20, "{top} to {bottom}");
    (shown, top..bottom)
}

/// On a monitor at 1.25 with tonish's own scale at 1.25, where the
/// column's surface lies off the physical pixels the frame's keep to: down
/// the side it lies against, the column is one colour with the frame, from
/// inside the column to inside the frame, with no column of pixels of
/// another colour between them. With the shipped shadow, the column is
/// drawn a quarter of a pixel short of the frame; with a softness of 10,
/// three quarters past it; and with a border, its line is cut where its
/// fill is.
#[test]
fn at_a_scale_of_1_25_the_column_in_the_corner_shows_no_line_along_the_frame() {
    let cream = [0xf3, 0xfa, 0xff, 0xff];
    for look in [
        "border = 0",
        "border = 0, shadow = { softness = 10 }",
        "border = 1",
    ] {
        let source = format!(
            r##"return {{ scale = 1.25, {look},
            bar = {{ orientation = Orientation.Vertical, thickness = 40 }},
            frame = {{ width = 10, inverse_radius = 25, color = "#fffaf3" }},
            hover = {{ radius = 4, inverse_radius = 5 }},
            notifications = {{ edge = Edge.Top, from = From.End, {NO_TIME} }} }}"##
        );
        let (shown, rows) = cornered_at_1_25(&source);
        for y in rows {
            for x in 1900..1917 {
                let px = crate::testing::at(&shown, 1920, (x, y));
                assert!(
                    crate::testing::near(px, cream, 2),
                    "{look}: ({x}, {y}) is {px:?}, as BGRA"
                );
            }
        }
    }
}

/// From the monitor's own edge, and in its corner at the edge's end, on
/// a surface that stays on the monitor.
#[test]
fn without_a_frame_it_hangs_from_the_monitor_s_edge() {
    let unframed = |from: &str| {
        let source = format!(
            "return {{ bar = {{ orientation = Orientation.Vertical }},
            notifications = {{ edge = Edge.Top, from = From.{from}, {NO_TIME} }} }}"
        );
        let mut shell = serving(&source);
        sent(&mut shell, note("Hi"));
        shell
    };
    let mut shell = unframed("Middle");
    let (hang, w, _, at) = hung(&mut shell);
    assert_eq!((hang.edge.side, hang.edge.edge), (Side::Below, 0.0));
    let s = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(s.margin.0, 0);
    let fill = shell.theme.surface;
    assert!(is(at(hang.start + w / 2.0, 1.5), fill));

    let mut shell = unframed("End");
    let (hang, w, rest, at) = hung(&mut shell);
    assert_eq!(hang.corner.map(|c| c.edge), Some(1920.0));
    assert_eq!(hang.start + w, 1920.0);
    let s = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!((s.margin.0, s.margin.3 + s.size.0 as i32), (0, 1920));
    for y in [0.5, rest - 0.5] {
        assert!(is(at(1919.5, y), fill), "{y}: {:?}", at(1919.5, y));
    }
}

/// On the side the bar lies along, the column comes out of the bar as with
/// `Edge.Bar`, under the bell, and across from it, it doesn't.
#[test]
fn the_bar_s_own_edge_is_the_bar() {
    let side = "bar = { orientation = Orientation.Vertical },";
    for (bar, own, other) in [("", "Top", "Bottom"), (side, "Left", "Right")] {
        let hang = |edge: &str| {
            let source = bell_and(&format!("edge = Edge.{edge}"));
            let mut shell = serving(&source.replacen("return {", &format!("return {{ {bar}"), 1));
            sent(&mut shell, note("Hi"));
            play_column(&mut shell, DP1, 1.5);
            shell.column_hang(DP1).unwrap()
        };
        let from_bar = hang("Bar");
        assert!(!from_bar.fixed, "{from_bar:?}");
        assert_eq!(hang(own), from_bar, "{own}");
        let across = hang(other);
        assert!(
            across.fixed && across.edge.side != from_bar.edge.side,
            "{other}"
        );
    }
}

// ── As the bar's island ──────────────────────────────────────────────────────

/// The bell alone in the middle of a bar 300 long, shorter than the column
/// at its shipped width of 380, which the bar becomes.
const SHORT: &str = r#"return { widgets = { left = {}, center = { "notifications" }, right = {} },
    bar = { length = 300 } }"#;

/// The column's frame on DP-1 at `time`, where it is listed, shown and
/// told to the shell as shown: the colour it shows at `at` on the monitor.
fn column_frame(shell: &mut Shell, time: Instant, at: (f32, f32)) -> Option<[u8; 4]> {
    let (scene, spec) = column_drawn(shell, DP1, time)?;
    let size = (spec.size.0 as f32, spec.size.1 as f32);
    let p = renderer::snapshot::Picture::paint(size, 1.0, &scene.shapes);
    let (x, y) = (at.0 - spec.margin.3 as f32, at.1 - spec.margin.0 as f32);
    let inside = (0.0..size.0).contains(&x) && (0.0..size.1).contains(&y);
    Some(if inside {
        crate::testing::at(&p.px, p.w as usize, (x as usize, y as usize))
    } else {
        [0; 4]
    })
}

/// DP-1's bar on the monitor, as its surface lies.
fn bar_box(shell: &mut Shell) -> [Point; 2] {
    let surface = panel_surface(shell);
    let m = &shell.monitors[&DP1];
    m.panel(surface).unwrap().rect(m.size())
}

/// From the monitor's top, over the whole bar, and out past the bar's ends
/// to the column's sides in the bar's colour.
#[test]
fn on_a_short_bar_a_notification_takes_the_bar_s_place() {
    let mut shell = serving(SHORT);
    let [b0, b1] = bar_box(&mut shell);
    assert!(b1.x - b0.x < 380.0, "{b0:?} to {b1:?}");
    sent(&mut shell, note("Hi"));
    play_column(&mut shell, DP1, 1.5);
    let hang = shell.column_hang(DP1).unwrap();
    assert!(hang.island(column(&mut shell).look()).is_some());
    let s = spec(&mut shell, DP1, "notifications").unwrap();
    assert!(s.margin.0 <= 0, "{:?}", s.margin);
    let (x0, x1) = (s.margin.3 as f32, (s.margin.3 + s.size.0 as i32) as f32);
    assert!(x0 <= b0.x && b1.x <= x1, "{x0} to {x1}");
    let fill = shell.theme.surface;
    // Its first row, above what its section holds there.
    let top = b0.y + 1.0;
    for x in [b0.x - 20.0, (b0.x + b1.x) / 2.0, b1.x + 20.0] {
        let px = column_frame(&mut shell, Instant::now(), (x, top)).unwrap();
        assert!(is(px, fill), "{x}: {px:?}");
    }
}

/// The column's first frame draws the bar in its place, its widgets
/// included, and once it has shown, the bar's own surface draws nothing.
#[test]
fn once_the_column_shows_as_its_island_the_bar_s_own_surface_draws_nothing() {
    let mut shell = serving(SHORT);
    let bar = panel_on(&mut shell);
    let [b0, b1] = bar_box(&mut shell);
    let bell = ((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
    sent(&mut shell, note("Hi"));
    // Until the column has shown, the bar draws itself.
    assert!(!paint(&mut shell, bar).shapes.is_empty());
    let px = column_frame(&mut shell, Instant::now(), bell).unwrap();
    assert!(is(px, shell.theme.surface), "over the bell: {px:?}");
    assert!(redraws(&mut shell, bar));
    assert!(paint(&mut shell, bar).shapes.is_empty());
}

/// The first part of the frame of each notification as the island grows
/// out: how opaque the bar's widgets are on it, where they rest on the
/// bar, and how much of what the notification holds it draws.
fn growing_out(shell: &mut Shell) -> Vec<(u8, usize)> {
    let held = bar_holds(shell);
    assert!(!held.is_empty());
    sent(shell, note("Hi"));
    let mut seen = Vec::new();
    column_frames(shell, Instant::now(), 60, |_, scene, spec| {
        let (x, y) = (spec.margin.3 as f32, spec.margin.0 as f32);
        let on = |p: Point| Point::new(p.x - x, p.y - y);
        let held: Vec<_> = held.iter().map(|&[a, b]| [on(a), on(b)]).collect();
        let widgets = holds(scene, &held).unwrap_or(0);
        let own = (scene.shapes.iter())
            .filter(|s| s.coverage().is_some() && s.color().a > 0)
            .filter(|s| !held.iter().any(|h| *h == s.bounds()))
            .count();
        seen.push((widgets, own));
    });
    seen
}

/// Where they rest on the bar, faded out a little more at each frame as
/// the island grows, rather than gone on its first frame, which left an
/// empty bar: the column takes their row.
#[test]
fn the_bar_s_widgets_fade_out_as_the_notification_s_island_grows() {
    let mut shell = serving(SHORT);
    let seen: Vec<u8> = growing_out(&mut shell).iter().map(|s| s.0).collect();
    assert!(seen[0] > 200, "nearly whole on its first frame: {seen:?}");
    assert!(seen.is_sorted_by(|a, b| a >= b), "{seen:?}");
    assert!(
        seen.iter().filter(|a| (1..255).contains(*a)).count() >= 3,
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&0), "{seen:?}");
}

/// At every frame as the island grows, the bar's widgets show on it or
/// what the notification says does, and the notification once it has
/// grown: never the island at its size holding nothing.
#[test]
fn the_notification_s_island_is_never_an_empty_card() {
    let mut shell = serving(SHORT);
    let seen = growing_out(&mut shell);
    assert!(seen.iter().all(|&(w, own)| w > 0 || own > 0), "{seen:?}");
    assert!(seen.last().is_some_and(|&(_, own)| own > 0), "{seen:?}");
}

/// As the bar's island, its stack starts at the bar's top, in the bar's
/// place, rather than under an empty band of the bar's row: what it says
/// is written in that row.
#[test]
fn as_the_bar_s_island_the_notification_starts_at_the_island_s_top() {
    let mut shell = serving(SHORT);
    let [b0, b1] = bar_box(&mut shell);
    sent(&mut shell, note("Hi"));
    play_column(&mut shell, DP1, 1.5);
    let hang = shell.column_hang(DP1).unwrap();
    assert_eq!(hang.top, -(b1.y - b0.y));
    let (scene, spec) = column_drawn(&mut shell, DP1, Instant::now()).unwrap();
    let top = (scene.shapes.iter())
        .filter(|s| s.coverage().is_some() && s.color().a > 0)
        .map(|s| s.bounds()[0].y + spec.margin.0 as f32)
        .fold(f32::MAX, f32::min);
    assert!(
        b0.y < top && top < b1.y,
        "{top}, the bar from {b0:?} to {b1:?}"
    );
}

/// Shrunk back to its own length, the bar draws itself again, and the
/// column goes once that frame has shown.
#[test]
fn the_bar_comes_back_once_the_last_notification_has_closed() {
    let mut shell = serving(SHORT);
    let bar = panel_on(&mut shell);
    sent(&mut shell, note("Hi"));
    column_frame(&mut shell, Instant::now(), (0.0, 0.0));
    play_column(&mut shell, DP1, 1.0);
    assert!(paint(&mut shell, bar).shapes.is_empty());
    column(&mut shell).age(Duration::from_secs(5));
    shell.to_redraw();
    assert!(column(&mut shell).ids().is_empty());
    play_column(&mut shell, DP1, 1.5);
    assert!(shell.column.is_some(), "it waits for the bar");
    assert!(redraws(&mut shell, bar));
    assert!(!paint(&mut shell, bar).shapes.is_empty());
    shell.drew(bar, FRAME);
    play_column(&mut shell, DP1, 0.1);
    assert!(shell.column.is_none());
    assert_eq!(spec(&mut shell, DP1, "notifications"), None);
}

/// On [`SHORT`], a notification out on the bar's island and at rest a
/// second after the start, and then past its time: its section folds from
/// the next frame, whose time is the second instant.
fn expired() -> (Shell, Instant) {
    let mut shell = serving(SHORT);
    sent(&mut shell, note("Hi"));
    let start = Instant::now();
    for i in 0..60 {
        column_drawn(
            &mut shell,
            DP1,
            start + Duration::from_secs_f32(i as f32 / 60.0),
        );
    }
    column(&mut shell).age(Duration::from_secs(5));
    shell.to_redraw();
    (shell, start + Duration::from_secs(1))
}

/// The fold of the last section and how far the bar has grown into the
/// column, at each frame, from the expiry until the column goes.
fn drawing_back() -> Vec<(Option<f32>, (f32, f32))> {
    let (mut shell, from) = expired();
    let mut seen = Vec::new();
    let gone = column_frames(&mut shell, from, 120, |shell, _, _| {
        if let Some(c) = &shell.column {
            seen.push((c.going_out(), c.grown_into()));
        }
    });
    assert!(gone, "{seen:?}");
    seen
}

/// It takes over from the section's fold in the fold's last quarter, while
/// the section still moves, rather than once the section has gone.
#[test]
fn the_island_draws_back_as_soon_as_the_last_section_has_folded() {
    let seen = drawing_back();
    let first = seen
        .iter()
        .position(|s| s.1.1 == 0.0)
        .expect("it draws back");
    assert!(
        matches!(seen[first].0, Some(out) if out > 0.0 && out <= 0.25),
        "{first}: {seen:?}"
    );
    assert!(
        seen[..first]
            .iter()
            .all(|s| s.0.is_some_and(|out| out > 0.25)),
        "{seen:?}"
    );
}

/// On the fold's motion, a little at each frame, never growing back, and
/// in about a quarter of a second, as the fold's spring passes its end
/// rather than creeping up on it, as the liquid's reach does over twice
/// that.
#[test]
fn the_island_shrinks_over_several_frames() {
    let seen = drawing_back();
    let grown: Vec<f32> = (seen.iter())
        .map(|s| s.1.0)
        .skip_while(|&g| g >= 1.0)
        .take_while(|&g| g > 0.0)
        .collect();
    assert!((10..=20).contains(&grown.len()), "{seen:?}");
    assert!(grown.windows(2).all(|g| g[1] < g[0]), "{seen:?}");
}

/// Once the bar has drawn back to its own length: waiting for its spring
/// to settle about it, the column stayed for most of a second more.
#[test]
fn the_column_is_done_once_the_bar_has_drawn_back_to_its_length() {
    let (mut shell, from) = expired();
    let mut back = None;
    column_frames(&mut shell, from, 120, |shell, _, _| {
        if let Some(c) = shell.column.as_ref().filter(|_| back.is_none()) {
            back = (c.grown_into().0 <= 0.0).then(|| c.gone());
        }
    });
    assert_eq!(back, Some(true));
}

/// Where they rest on the bar, faded in a little more at each frame as the
/// bar draws back, so that the bar's own first frame shows what the
/// column's last did.
#[test]
fn the_bar_s_widgets_fade_back_in_on_the_column() {
    let (mut shell, from) = expired();
    let held = {
        let mut fresh = serving(SHORT);
        bar_holds(&mut fresh)
    };
    assert!(!held.is_empty());
    let mut seen = Vec::new();
    column_frames(&mut shell, from, 120, |shell, scene, spec| {
        // Its last frame draws nothing: it has gone, the bar's own surface
        // showing the bar by then.
        if shell.column.is_none() {
            return;
        }
        let (x, y) = (spec.margin.3 as f32, spec.margin.0 as f32);
        let on = |p: Point| Point::new(p.x - x, p.y - y);
        let held: Vec<_> = held.iter().map(|&[a, b]| [on(a), on(b)]).collect();
        seen.push(holds(scene, &held).unwrap_or(0));
    });
    assert_eq!(seen[0], 0, "{seen:?}");
    assert!(seen.is_sorted(), "{seen:?}");
    assert!(
        seen.iter().filter(|a| (1..255).contains(*a)).count() >= 3,
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&255), "{seen:?}");
}

/// Frame by frame, as the engine shows each surface's frames, from the
/// notification coming out to the column going: at every frame either the
/// bar's surface shows the bar or the column's shows it in its place.
#[test]
fn no_frame_shows_neither_the_bar_nor_its_island() {
    let mut shell = serving(SHORT);
    let bar = panel_on(&mut shell);
    let [b0, b1] = bar_box(&mut shell);
    let at = ((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0);
    let fill = shell.theme.surface;
    let mut bar_shows = !paint(&mut shell, bar).shapes.is_empty();
    let mut column_shows = false;
    sent(&mut shell, note("Hi"));
    let start = Instant::now();
    for i in 0..600 {
        if i == 90 {
            column(&mut shell).age(Duration::from_secs(5));
        }
        let due = match shell.to_redraw() {
            Redraw::Everything => true,
            Redraw::Surfaces(ons) => ons.contains(&bar),
            Redraw::Nothing => false,
        };
        let time = start + Duration::from_secs_f32(i as f32 / 60.0);
        column_shows = match column_frame(&mut shell, time, at) {
            Some(px) => is(px, fill),
            None => false,
        };
        assert!(bar_shows || column_shows, "after the column's frame {i}");
        if due {
            bar_shows = !paint(&mut shell, bar).shapes.is_empty();
            assert!(bar_shows || column_shows, "after the bar's frame {i}");
            shell.drew(bar, FRAME);
        }
        if i > 90 && shell.column.is_none() {
            break;
        }
    }
    assert!(shell.column.is_none());
    assert!(bar_shows && !column_shows);
}

/// In the bar's place, the column holds its notification where the bar's
/// widgets were, and takes the presses there: a press in the bar's row
/// dismisses the notification and opens no panel of the bell's.
#[test]
fn a_press_in_the_bar_s_row_reaches_the_island_s_notification() {
    let mut shell = serving(SHORT);
    let id = sent(&mut shell, note("Hi"));
    column_frame(&mut shell, Instant::now(), (0.0, 0.0));
    play_column(&mut shell, DP1, 1.5);
    let s = spec(&mut shell, DP1, "notifications").unwrap();
    assert_eq!(s.through, None);
    let [_, b1] = bar_box(&mut shell);
    let at = point_on(&mut shell, DP1, Hit::Section(id));
    assert!(s.margin.0 as f32 + at.1 < b1.y, "{at:?} on {s:?}");
    press(&mut shell, DP1, Hit::Section(id));
    assert_eq!(server::told(), [Signal::Closed(id, Reason::Dismissed)]);
    assert!(!shell.shows(Content::Widget(NAME)));
}

// ── Its time ─────────────────────────────────────────────────────────────────

/// After `notifications.timeout`, into the bell's panel, which keeps it:
/// the app hears nothing until it is dismissed there, as tonish keeps
/// notifications.
#[test]
fn it_goes_after_its_timeout_into_the_history() {
    let mut shell = serving(BELL);
    let id = sent(&mut shell, note("Hi"));
    let due = due_in(&shell).unwrap();
    assert!(due > Duration::from_millis(4900) && due <= Duration::from_secs(5));
    column(&mut shell).age(Duration::from_secs(5));
    shell.to_redraw();
    assert!(column(&mut shell).ids().is_empty());
    assert!(server::get(id).is_some());
    assert!(server::told().is_empty());
    play_column(&mut shell, DP1, 1.5);
    assert!(shell.column.is_none());
    assert!(shell.to_reshape());
    assert_eq!(spec(&mut shell, DP1, "notifications"), None);
}

#[test]
fn a_zero_timeout_and_critical_ones_stay() {
    let mut shell = serving(BELL);
    let mut n = note("Hi");
    n.timeout = Timeout::Never;
    sent(&mut shell, n);
    let mut n = note("Disk full");
    (n.urgency, n.timeout) = (Urgency::Critical, Timeout::Never);
    sent(&mut shell, n);
    assert_eq!(shell.column_due(), None);
    column(&mut shell).age(Duration::from_secs(60));
    shell.to_redraw();
    assert_eq!(column(&mut shell).ids().len(), 2);
}

/// Each past its time, as long as the pointer is on the column.
#[test]
fn the_pointer_on_the_column_holds_every_section() {
    let mut shell = serving(BELL);
    let first = sent(&mut shell, note("First"));
    sent(&mut shell, note("Second"));
    play_column(&mut shell, DP1, 1.0);
    let at = point_on(&mut shell, DP1, Hit::Section(first));
    let on = on(&mut shell, DP1, "notifications");
    shell.moved(on, at);
    column(&mut shell).age(Duration::from_secs(10));
    shell.to_redraw();
    assert_eq!(column(&mut shell).ids().len(), 2);
    assert_eq!(shell.column_due(), None);
}

#[test]
fn leaving_gives_each_a_second_at_least() {
    let mut shell = serving(BELL);
    let first = sent(&mut shell, note("First"));
    sent(&mut shell, note("Second"));
    play_column(&mut shell, DP1, 1.0);
    let at = point_on(&mut shell, DP1, Hit::Section(first));
    let on = on(&mut shell, DP1, "notifications");
    shell.moved(on, at);
    column(&mut shell).age(Duration::from_secs(10));
    shell.left(on);
    let due = due_in(&shell).unwrap();
    assert!(
        due > LINGER - Duration::from_millis(100) && due <= LINGER,
        "{due:?}"
    );
    shell.to_redraw();
    assert_eq!(column(&mut shell).ids().len(), 2);
    column(&mut shell).age(LINGER);
    shell.to_redraw();
    assert!(column(&mut shell).ids().is_empty());
}

/// Thin as its line is, it drains smoothly enough at that pace, and it
/// costs no frames once nothing drains, as for a notification that stays.
#[test]
fn while_only_its_time_drains_it_takes_30_frames_a_second() {
    let mut shell = serving(BELL);
    sent(&mut shell, note("Hi"));
    let column_on = on(&mut shell, DP1, "notifications");
    assert!(shell.animating(column_on));
    assert_eq!(shell.max_fps(column_on), None, "while it swells in");
    play_column(&mut shell, DP1, 1.0);
    assert!(shell.animating(column_on));
    assert_eq!(shell.max_fps(column_on), Some(30.0));
    let mut shell = serving(BELL);
    let mut n = note("Hi");
    n.timeout = Timeout::Never;
    sent(&mut shell, n);
    play_column(&mut shell, DP1, 1.0);
    let column_on = on(&mut shell, DP1, "notifications");
    assert!(!shell.animating(column_on));
}

/// Kept by the first monitor's settings, whichever bars hold the bell.
#[test]
fn the_history_keeps_as_many_as_the_settings_say() {
    let source = BELL.replace("spacer = {", "notifications = { history = 1 }, spacer = {");
    let mut shell = serving(&source);
    let first = sent(&mut shell, note("First"));
    let second = sent(&mut shell, note("Second"));
    column(&mut shell).age(Duration::from_secs(5));
    shell.to_redraw();
    let kept: Vec<u32> = server::history().iter().map(|n| n.id).collect();
    assert_eq!(kept, [second]);
    assert_eq!(server::told(), [Signal::Closed(first, Reason::Expired)]);
}

/// Into the history, rather than waiting for a monitor that is gone; the
/// next comes out on another.
#[test]
fn a_monitor_that_goes_takes_its_column_with_it() {
    let mut shell = serving(BELL);
    let id = sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).output, DP1);
    shell.output_removed(DP1);
    assert!(shell.column.is_none());
    assert!(server::get(id).is_some());
    sent(&mut shell, note("Again"));
    assert_eq!(column(&mut shell).output, DP3);
}

// ── A press ──────────────────────────────────────────────────────────────────

/// Its own answer, which mostly shows the app's window; without one, a
/// click dismisses it.
#[test]
fn a_click_invokes_default_and_closes_it() {
    let mut shell = serving(BELL);
    let mut n = note("Call");
    n.default = true;
    let call = sent(&mut shell, n);
    play_column(&mut shell, DP1, 1.0);
    press(&mut shell, DP1, Hit::Section(call));
    assert_eq!(
        server::told(),
        [
            Signal::Invoked(call, "default".into()),
            Signal::Closed(call, Reason::Dismissed)
        ]
    );
    assert!(column(&mut shell).ids().is_empty());
    let plain = sent(&mut shell, note("Hi"));
    play_column(&mut shell, DP1, 1.0);
    press(&mut shell, DP1, Hit::Section(plain));
    assert_eq!(server::told(), [Signal::Closed(plain, Reason::Dismissed)]);
}

#[test]
fn an_action_invokes_its_key_and_a_resident_one_stays() {
    let mut shell = serving(BELL);
    let mut n = note("Call");
    n.actions = vec![("answer".into(), "Answer".into())];
    let call = sent(&mut shell, n.clone());
    play_column(&mut shell, DP1, 1.0);
    press(&mut shell, DP1, Hit::Action(call, 0));
    assert_eq!(
        server::told(),
        [
            Signal::Invoked(call, "answer".into()),
            Signal::Closed(call, Reason::Dismissed)
        ]
    );
    assert!(column(&mut shell).ids().is_empty());
    n.resident = true;
    let resident = sent(&mut shell, n);
    play_column(&mut shell, DP1, 1.0);
    press(&mut shell, DP1, Hit::Action(resident, 0));
    assert_eq!(server::told(), [Signal::Invoked(resident, "answer".into())]);
    assert_eq!(column(&mut shell).ids(), [resident]);
}

/// And it is gone from the bell's panel too.
#[test]
fn the_x_closes_it_as_dismissed() {
    let mut shell = serving(BELL);
    let id = sent(&mut shell, note("Hi"));
    play_column(&mut shell, DP1, 1.0);
    let on = on(&mut shell, DP1, "notifications");
    let at = point_on(&mut shell, DP1, Hit::Close(id));
    assert_eq!(shell.cursor(on, at), engine::Cursor::Pointer);
    press(&mut shell, DP1, Hit::Close(id));
    assert_eq!(server::told(), [Signal::Closed(id, Reason::Dismissed)]);
    assert!(column(&mut shell).ids().is_empty());
    assert!(server::history().is_empty());
}

/// Out before the game mode turned on, the column takes the game mode's
/// motion with the turn: with tonish's animations off, as shipped, a
/// section closed is gone at once.
#[test]
fn a_section_closes_at_once_once_the_game_mode_turns_on() {
    let mut shell = serving(BELL);
    let id = sent(&mut shell, note("Hi"));
    play_column(&mut shell, DP1, 1.0);
    shell.message("gamemode on");
    press(&mut shell, DP1, Hit::Close(id));
    assert!(!column(&mut shell).moving());
}

// ── What comes out ───────────────────────────────────────────────────────────

/// In its place, without a surface of another size where it takes as
/// much room.
#[test]
fn a_replacement_changes_its_section_in_place() {
    let mut shell = serving(BELL);
    let first = sent(&mut shell, note("Track 1"));
    let second = sent(&mut shell, note("Hi"));
    play_column(&mut shell, DP1, 1.0);
    shell.to_reshape();
    server::stand_in(first, note("Track 2"));
    shell.to_redraw();
    assert_eq!(column(&mut shell).ids(), [second, first]);
    assert_eq!(column(&mut shell).summaries(), ["Hi", "Track 2"]);
    assert!(!shell.to_reshape());
}

/// Into the bell's panel and its count, out of sight, held back.
#[test]
fn do_not_disturb_keeps_a_normal_one_in_and_lets_a_critical_one_out() {
    let mut shell = serving(BELL);
    set_dnd(Some(Quiet::Stopped.from(&Zoned::now())));
    let normal = sent(&mut shell, note("Hi"));
    assert!(shell.column.is_none());
    assert!(server::get(normal).is_some_and(|n| n.held));
    assert_eq!(server::unseen(), (1, 0));
    let mut n = note("Disk full");
    n.urgency = Urgency::Critical;
    let critical = sent(&mut shell, n);
    assert_eq!(column(&mut shell).ids(), [critical]);
    assert!(server::get(critical).is_some_and(|n| !n.held));
}

/// On the monitor in focus, which shows a game or a video; those kept in
/// are held back, as under Do not disturb.
#[test]
fn over_a_fullscreen_window_only_critical_ones_come_out() {
    let mut shell = serving(BELL);
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    let normal = sent(&mut shell, note("Hi"));
    assert!(shell.column.is_none());
    assert!(server::get(normal).is_some_and(|n| n.held));
    let mut n = note("Disk full");
    n.urgency = Urgency::Critical;
    let critical = sent(&mut shell, n);
    assert_eq!(column(&mut shell).ids(), [critical]);
    assert_eq!(column(&mut shell).output, DP1);
}

/// One that isn't low comes out all the same.
#[test]
fn a_low_notification_kept_quiet_goes_to_the_history_alone() {
    let mut shell = serving(&bell_and("low = Rule.Quietly"));
    let quiet = sent(&mut shell, low("Backup done"));
    assert!(shell.column.is_none());
    assert!(server::get(quiet).is_some_and(|n| n.held));
    assert_eq!(server::unseen(), (1, 0));
    let normal = sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).ids(), [normal]);
}

/// A low one, closed as expired as the shell first hears of it, before
/// anything draws it, and kept neither in the store nor in the history; a
/// low one in the place of one shown takes that one with it. A normal one
/// comes out all the same.
#[test]
fn a_low_notification_refused_never_shows_and_is_not_kept() {
    let mut shell = serving(&bell_and("low = Rule.Never"));
    server::told();
    let refused = sent(&mut shell, low("Backup done"));
    assert!(shell.column.is_none());
    assert!(!names(&mut shell).contains(&"notifications"));
    assert!(server::get(refused).is_none());
    assert!(server::history().is_empty());
    assert_eq!(server::unseen(), (0, 0));
    assert_eq!(server::told(), [Signal::Closed(refused, Reason::Expired)]);
    let normal = sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).ids(), [normal]);
    assert_eq!(server::stand_in(normal, low("Backup done")), normal);
    shell.to_redraw();
    shell.to_redraw();
    assert!(server::get(normal).is_none());
    assert!(!column(&mut shell).has(normal));
    assert_eq!(server::told(), [Signal::Closed(normal, Reason::Expired)]);
}

/// By the settings of the monitor the notifications come out on, here the
/// one whose bar holds the bell, rather than the first monitor's.
#[test]
fn what_a_low_one_gets_follows_the_monitor_it_comes_out_on() {
    let source = |never_on: &str| {
        format!(
            r#"local bell = monitor.name == "DP-3"
            return {{
                widgets = {{ left = {{}}, center = {{}}, right = if bell then {{ "notifications" }} else {{ "clock" }} }},
                notifications = {{ low = if monitor.name == "{never_on}" then Rule.Never else Rule.Show }},
            }}"#
        )
    };
    let mut shell = serving(&source("DP-3"));
    let refused = sent(&mut shell, low("Backup done"));
    assert!(shell.column.is_none());
    assert!(server::get(refused).is_none(), "refused by DP-3's settings");
    let mut shell = serving(&source("DP-1"));
    let shown = sent(&mut shell, low("Backup done"));
    assert_eq!(column(&mut shell).output, DP3);
    assert_eq!(
        column(&mut shell).ids(),
        [shown],
        "shown by DP-3's settings"
    );
}

/// With no monitor left, by the settings of the last one there was, here
/// DP-3, which refuses them, rather than DP-1, the first, which doesn't.
/// A normal one goes to the history.
#[test]
fn with_no_monitor_left_a_low_one_is_refused_by_the_last_one_s_settings() {
    let source = r#"return {
        widgets = { left = {}, center = {}, right = { "notifications" } },
        notifications = { low = if monitor.name == "DP-3" then Rule.Never else Rule.Show },
    }"#;
    let mut shell = serving(source);
    shell.output_removed(DP1);
    shell.output_removed(DP3);
    server::told();
    let refused = sent(&mut shell, low("Backup done"));
    assert!(server::get(refused).is_none());
    assert_eq!(server::told(), [Signal::Closed(refused, Reason::Expired)]);
    let normal = sent(&mut shell, note("Hi"));
    assert!(shell.column.is_none());
    let kept: Vec<u32> = server::history().iter().map(|n| n.id).collect();
    assert_eq!(kept, [normal]);
}

/// tonish's own settings filling the monitor, where a Send a Test from
/// them is to show, though they still cover the bar, as its hovers count.
#[test]
fn the_settings_fullscreen_holds_no_notification_back() {
    let mut shell = serving(BELL);
    hyprland("DP-1", &["DP-1"]);
    let mut desktop = hyprland::desktop().unwrap();
    desktop.monitors[0].app_fullscreen = false;
    hyprland::stand_in(desktop);
    shell.to_redraw();
    let id = sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).ids(), [id]);
    assert!(server::get(id).is_some_and(|n| !n.held));
    assert_eq!(shell.fullscreen, [DP1]);
}

#[test]
fn over_a_fullscreen_window_they_come_when_fullscreen_is_off() {
    let mut shell = serving(&bell_and("dnd = { fullscreen = false }"));
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    let id = sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).ids(), [id]);
    assert!(server::get(id).is_some_and(|n| !n.held));
}

/// Under Do not disturb, and over a fullscreen window.
#[test]
fn a_critical_one_is_held_back_when_critical_is_off() {
    let critical = || {
        let mut n = note("Disk full");
        n.urgency = Urgency::Critical;
        n
    };
    let mut shell = serving(&bell_and("dnd = { critical = false }"));
    set_dnd(Some(Quiet::Stopped.from(&Zoned::now())));
    let id = sent(&mut shell, critical());
    assert!(shell.column.is_none());
    assert!(server::get(id).is_some_and(|n| n.held));
    set_dnd(None);
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    let id = sent(&mut shell, critical());
    assert!(shell.column.is_none());
    assert!(server::get(id).is_some_and(|n| n.held));
}

/// Settings on DP-1 and DP-3 with the bell, `sound` set to a file of
/// `folder`'s, which is there, and that file.
fn with_a_sound(folder: &Folder) -> (Shell, PathBuf) {
    let ding = folder.path().join("ding.oga");
    fs::write(&ding, b"").unwrap();
    let shell = serving(&bell_and(&format!("sound = \"{}\"", ding.display())));
    (shell, ding)
}

/// The setting's sound as one comes out, and not again as it changes in
/// place; none for one that Do not disturb holds back.
#[test]
fn a_held_back_notification_plays_nothing() {
    use crate::widgets::notifications::sound::played;
    let folder = Folder::new("held-back-sound");
    let (mut shell, ding) = with_a_sound(&folder);
    set_dnd(Some(Quiet::Stopped.from(&Zoned::now())));
    let held = sent(&mut shell, note("Quiet"));
    assert!(server::get(held).is_some_and(|n| n.held));
    assert_eq!(played(), Vec::<PathBuf>::new());
    set_dnd(None);
    shell.to_redraw();
    let id = sent(&mut shell, note("Hi"));
    assert_eq!(column(&mut shell).ids(), [id]);
    assert_eq!(played(), [ding]);
    // Past the gap between two sounds, which would keep it quiet anyway.
    shell.last_sound = None;
    server::stand_in(id, note("Again"));
    shell.to_redraw();
    assert_eq!(played(), Vec::<PathBuf>::new(), "changed in place");
}

/// A burst plays one sound rather than a player each over one another,
/// and one a moment after it none either; past the gap, the next plays
/// its own.
#[test]
fn a_burst_of_notifications_plays_one_sound() {
    use crate::widgets::notifications::sound::played;
    let folder = Folder::new("burst-sound");
    let (mut shell, ding) = with_a_sound(&folder);
    server::stand_in(0, note("One"));
    server::stand_in(0, note("Two"));
    shell.to_redraw();
    assert_eq!(column(&mut shell).ids().len(), 2);
    assert_eq!(played(), std::slice::from_ref(&ding));
    sent(&mut shell, note("Three"));
    assert_eq!(played(), Vec::<PathBuf>::new(), "a moment later");
    shell.last_sound = Instant::now().checked_sub(Duration::from_secs(1));
    sent(&mut shell, note("Four"));
    assert_eq!(played(), [ding]);
}

/// Only while the setting finds a sound to play: a file that is there,
/// and not one that isn't, nor none at all.
#[test]
fn the_apps_are_told_of_sounds_only_while_the_setting_finds_one() {
    let folder = Folder::new("told-sound");
    let (_shell, _) = with_a_sound(&folder);
    assert!(server::names_sound());
    let gone = folder.path().join("gone.oga");
    serving(&bell_and(&format!("sound = \"{}\"", gone.display())));
    assert!(!server::names_sound());
    serving(BELL);
    assert!(!server::names_sound());
}

/// Quiet hours from the next minute but one, for three hours, on or off,
/// with the bell alone on the bar, whose clock would wake the shell.
fn quiet_from_soon(on: bool) -> Shell {
    let from = Zoned::now()
        .checked_add(jiff::SignedDuration::from_mins(2))
        .unwrap()
        .time();
    let to = from.wrapping_add(jiff::SignedDuration::from_hours(3));
    let hours = format!(
        "on = {on}, from = \"{}\", to = \"{}\"",
        from.strftime("%H:%M"),
        to.strftime("%H:%M")
    );
    serving(&format!(
        r#"return {{ widgets = {{ left = {{}}, center = {{}}, right = {{ "notifications" }} }},
            notifications = {{ dnd = {{ hours = {{ {hours} }} }} }} }}"#
    ))
}

/// At their next start or end, and again for the one after once it has
/// passed, rather than at once over and over; not for them while they are
/// off.
#[test]
fn the_shell_wakes_as_quiet_hours_start_or_end() {
    let shell = quiet_from_soon(false);
    assert_eq!(shell.wake(), None);
    let mut shell = quiet_from_soon(true);
    let now = Instant::now();
    let soon = now + Duration::from_secs(59)..now + Duration::from_secs(121);
    assert!(shell.wake().is_some_and(|w| soon.contains(&w)), "{soon:?}");
    assert_eq!(dnd(&Zoned::now()), None);
    shell.quiet_due = Some(Instant::now());
    shell.to_redraw();
    assert!(
        shell.wake().is_some_and(|w| soon.contains(&w)),
        "planned again"
    );
}

/// The window wakes at a timed Do not disturb's end, here without the bell
/// on a bar to wake for it, and the end, read then, nudges the shell to
/// draw it again.
#[test]
fn the_settings_switch_turns_off_as_a_timed_do_not_disturb_ends() {
    let mut shell = serving("return { widgets = { left = {}, center = {}, right = {} } }");
    let size = (1600.0, 900.0);
    shell.message("settings open");
    shell.settings.show("session.dnd", size);
    draw_window(&mut shell, size);
    let end = Zoned::now()
        .checked_add(jiff::SignedDuration::from_millis(200))
        .unwrap();
    set_dnd(Some(Dnd {
        until: Some(end),
        quiet: Quiet::Hour,
    }));
    shell.to_redraw();
    assert!(!redraws(&mut shell, WINDOW), "before its end");
    std::thread::sleep(Duration::from_millis(250));
    assert!(shell.wake().is_some_and(|w| w <= Instant::now()), "woken");
    shell.to_redraw();
    assert_eq!(dnd(&Zoned::now()), None);
    assert!(redraws(&mut shell, WINDOW), "the switch, which turned off");
}

/// Brought into sight by a draw after the tick was worked out without it,
/// here at the clock's next minute, the switch has the shell woken at a
/// timed Do not disturb's end all the same.
#[test]
fn the_switch_brought_into_sight_wakes_the_shell_at_do_not_disturb_s_end() {
    let clock = r#"return { widgets = { left = {}, center = { "clock" }, right = {} } }"#;
    let mut shell = serving(clock);
    let size = (1600.0, 900.0);
    shell.message("settings open");
    draw_window(&mut shell, size);
    // The clock's next minute at least a second off, past the end.
    let second = Instant::now() + Duration::from_secs(1);
    if shell.wake().is_some_and(|w| w < second) {
        std::thread::sleep(Duration::from_secs(1));
        shell.to_redraw();
    }
    let ends = Instant::now() + Duration::from_millis(500);
    let end = Zoned::now()
        .checked_add(jiff::SignedDuration::from_millis(500))
        .unwrap();
    set_dnd(Some(Dnd {
        until: Some(end),
        quiet: Quiet::Hour,
    }));
    shell.to_redraw();
    let soon = ends + Duration::from_millis(100);
    assert!(shell.wake().is_some_and(|w| w > soon), "on another area");
    shell.settings.show("session.dnd", size);
    draw_window(&mut shell, size);
    assert!(shell.wake().is_some_and(|w| w <= soon), "at the end");
}

/// Drawn after a reload, before the tick is worked out again, the switch
/// leaves it to be worked out, rather than put the clock's next minute off
/// until Do not disturb's end, an hour away.
#[test]
fn the_switch_drawn_after_a_reload_keeps_the_clock_s_next_minute() {
    let clock = r#"return { widgets = { left = {}, center = { "clock" }, right = {} } }"#;
    let saved = Saved::new("dnd-reload", clock);
    let mut shell = saved.shell();
    let size = (1600.0, 900.0);
    shell.message("settings open");
    shell.settings.show("session.dnd", size);
    draw_window(&mut shell, size);
    set_dnd(Some(Quiet::Hour.from(&Zoned::now())));
    shell.to_redraw();
    let scaled = clock.replace("return {", "return { scale = 1.25,");
    assert!(saved.save(&mut shell, &scaled));
    draw_window(&mut shell, size);
    shell.to_redraw();
    let minute = Instant::now() + Duration::from_secs(61);
    assert!(
        shell.tick.is_some_and(|t| t <= minute),
        "at the clock's next minute"
    );
}

/// The settings' preview of a notification shows its picture, an icon
/// looked up on a thread of its own, which is drawn as it arrives; on
/// another area, the window stays as it is.
#[test]
fn an_icon_arriving_draws_the_notification_s_preview_again() {
    let mut shell = serving(BELL);
    let size = (1600.0, 900.0);
    shell.message("settings open");
    shell.settings.show("notifications.~preview", size);
    draw_window(&mut shell, size);
    shell.to_redraw();
    assert!(!redraws(&mut shell, WINDOW), "at rest");
    crate::icons::arrive();
    assert!(redraws(&mut shell, WINDOW), "the preview's picture");
    shell.settings.show("clock.format", size);
    draw_window(&mut shell, size);
    shell.to_redraw();
    crate::icons::arrive();
    assert!(!redraws(&mut shell, WINDOW), "on the clock's area");
}

/// The switch on the Do Not Disturb part holds while tonish runs, as the
/// bell's panel and the messages turn it, goes to no file, and follows
/// them.
#[test]
fn the_settings_switch_turns_do_not_disturb_on_and_off() {
    let saved = Saved::new("dnd-switch", BELL);
    let mut shell = saved.shell();
    let size = (1600.0, 900.0);
    shell.message("settings open");
    shell.settings.show("session.dnd", size);
    draw_window(&mut shell, size);
    let switch = (shell.settings).toggle_on("session.dnd", window_box(size));
    shell.pressed(WINDOW, switch, Button::Left);
    assert_eq!(dnd(&Zoned::now()).map(|d| d.quiet), Some(Quiet::Stopped));
    assert!(shell.changes.is_empty());
    shell.pressed(WINDOW, switch, Button::Left);
    assert_eq!(dnd(&Zoned::now()), None);
    shell.to_redraw();
    shell.message("notifications dnd-on");
    assert!(redraws(&mut shell, WINDOW), "the switch, which turned on");
}

/// It lists them already, a critical one too.
#[test]
fn with_the_panel_open_nothing_comes_out() {
    let mut shell = serving(BELL);
    assert_eq!(shell.message("notifications open").text, "ok");
    let mut n = note("Disk full");
    n.urgency = Urgency::Critical;
    let id = sent(&mut shell, n);
    assert!(shell.column.is_none());
    assert!(server::get(id).is_some());
}

/// Seen there as it comes, it plays its sound as one that comes out does,
/// a test notification too, but not again as it changes in place on the
/// panel; one that Do not disturb would hold back plays none.
#[test]
fn with_the_panel_open_a_notification_plays_its_sound() {
    use crate::widgets::notifications::sound::played;
    let folder = Folder::new("panel-sound");
    let (mut shell, ding) = with_a_sound(&folder);
    assert_eq!(shell.message("notifications open").text, "ok");
    let id = sent(&mut shell, note("Hi"));
    assert!(shell.column.is_none());
    assert_eq!(played(), std::slice::from_ref(&ding));
    shell.last_sound = None;
    server::stand_in(id, note("Again"));
    shell.to_redraw();
    assert_eq!(played(), Vec::<PathBuf>::new(), "changed in place");
    let test = shell.message("notifications test").text;
    assert_eq!(test, "sent to the open panel");
    assert_eq!(played(), [ding]);
    shell.last_sound = None;
    set_dnd(Some(Quiet::Stopped.from(&Zoned::now())));
    let id = sent(&mut shell, note("Quiet"));
    assert!(server::get(id).is_some_and(|n| !n.held));
    assert_eq!(played(), Vec::<PathBuf>::new());
}

/// Under Do not disturb too: the panel shows it as it comes, so that it
/// waits for no one.
#[test]
fn one_kept_in_while_the_panel_shows_is_not_held_back() {
    let mut shell = serving(BELL);
    set_dnd(Some(Quiet::Stopped.from(&Zoned::now())));
    assert_eq!(shell.message("notifications open").text, "ok");
    let id = sent(&mut shell, note("Hi"));
    assert!(shell.column.is_none());
    assert!(server::get(id).is_some_and(|n| !n.held));
}

/// So that no frame shows it cut short: as deep as both at once, before
/// the new one has swelled in at all, and as deep as one only once the
/// other has closed up.
#[test]
fn the_surface_grows_before_a_section_comes_and_shrinks_after_it_goes() {
    let mut shell = serving(BELL);
    let first = sent(&mut shell, note("First"));
    play_column(&mut shell, DP1, 1.0);
    let one = spec(&mut shell, DP1, "notifications").unwrap().size.1;
    let mut n = note("Second");
    n.body = "A body of two lines, or of one at least, that the first lacks".into();
    let second = sent(&mut shell, n);
    assert!(shell.to_reshape());
    let both = spec(&mut shell, DP1, "notifications").unwrap().size.1;
    assert!(both > one + one / 2, "{one} {both}");
    play_column(&mut shell, DP1, 1.0);
    press(&mut shell, DP1, Hit::Close(first));
    play_column(&mut shell, DP1, 0.05);
    let closing = spec(&mut shell, DP1, "notifications").unwrap().size.1;
    assert_eq!(closing, both, "while the first closes up");
    play_column(&mut shell, DP1, 1.5);
    let left = spec(&mut shell, DP1, "notifications").unwrap().size.1;
    assert!((left as i64 - (both - one) as i64).abs() <= 1, "{left}");
    assert_eq!(column(&mut shell).ids(), [second]);
}

/// Wider and with more of its body, as the settings change while it shows,
/// rather than with the next notification.
#[test]
fn a_new_look_shows_on_the_column_at_once() {
    let saved = Saved::new("notifications-look", BELL);
    let mut shell = saved.shell();
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    let mut n = note("Meeting moved");
    n.body = "words that run on ".repeat(20);
    sent(&mut shell, n);
    play_column(&mut shell, DP1, 1.0);
    let before = spec(&mut shell, DP1, "notifications").unwrap().size;
    saved.save(&mut shell, &bell_and("width = 520, lines = 4"));
    let after = spec(&mut shell, DP1, "notifications").unwrap().size;
    assert_eq!(after.0, before.0 + 140, "{before:?} {after:?}");
    assert_eq!(after.1, before.1 + 2 * 16, "{before:?} {after:?}");
}

/// On the command line, saying why as `tonish msg notifications test`
/// refuses, in a sentence's case; not while tonish serves them.
#[test]
fn the_test_notification_is_crossed_while_tonish_shows_none() {
    let crossed = crate::shell::notifications::barred;
    let row = |why: &str| Some(("notifications test".to_owned(), why.to_owned()));
    assert_eq!(crossed(), row("Notifications are off"));
    server::serve_as(Serving::Waiting);
    assert_eq!(crossed(), row("Another program shows notifications"));
    server::serve_as(Serving::Yes);
    assert_eq!(crossed(), None);
}
