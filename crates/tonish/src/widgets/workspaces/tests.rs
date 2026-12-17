//! The workspaces on the bar and on their panel, in a made-up desktop of two
//! monitors that the tests' Hyprland answers for: what a bar shows, where a
//! click and the wheel go, what the settings' values give, and how the mark
//! of the workspace in use and the special workspace in front move.

use std::time::{Duration, Instant};

use engine::Button;
use renderer::Point;

use super::panel::Target;
use super::*;
use crate::config::{Config, WorkspacesSettings};
use crate::hyprland::{Answering, Client, Monitor, Workspace};
use crate::testing::{until, with_pen};

/// DP-1, which has the focus, showing workspace `shown` of its 4, 7 and 9,
/// and DP-3 showing 2 of its 1 and 2, all listed by id rather than by
/// monitor; special workspace "scratchpad" with a window, shown over
/// monitor `over` where one is given; and "notes", which only Hyprland's
/// rules name.
fn desktop(shown: i64, over: Option<&str>) -> Desktop {
    let monitor = |id: i64, name: &str, focused: bool, workspace: i64| Monitor {
        id,
        name: name.into(),
        focused,
        workspace,
        special: (over == Some(name)).then(|| "special:scratchpad".into()),
        fullscreen: false,
        app_fullscreen: false,
        reserved: [0.0; 4],
        x: id as f32 * 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    let workspace = |id: i64, name: &str, monitor: &str, windows: u32| Workspace {
        id,
        name: name.into(),
        monitor: monitor.into(),
        windows,
        special: id < 0,
        title: String::new(),
        layout: "master".into(),
    };
    Desktop {
        monitors: vec![
            monitor(0, "DP-1", true, shown),
            monitor(1, "DP-3", false, 2),
        ],
        workspaces: vec![
            workspace(1, "1", "DP-3", 0),
            workspace(2, "2", "DP-3", 0),
            workspace(4, "4", "DP-1", 0),
            workspace(7, "7", "DP-1", 0),
            workspace(9, "9", "DP-1", 0),
            workspace(-98, "special:scratchpad", "DP-1", 1),
        ],
        clients: vec![Client {
            address: "5c7a7c4".into(),
            class: "kitty".into(),
            title: "kitty".into(),
            pid: 0,
            workspace: -98,
            monitor: 0,
            at: (0.0, 0.0),
            size: (1920.0, 1080.0),
            floating: false,
            urgent: false,
            focus: 0,
        }],
        specials: vec!["special:notes".into()],
        ..Desktop::default()
    }
}

/// The widget on monitor `monitor`'s bar along the top, at the shipped
/// size, with the shipped settings as `set` changes them.
fn widget(monitor: &str, set: impl FnOnce(&mut WorkspacesSettings)) -> Workspaces {
    let config = Config::default();
    let mut settings = config.workspaces.clone();
    set(&mut settings);
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let mut w = Workspaces::new(&settings, config.font.size, fit);
    w.set_monitor(monitor);
    w
}

/// How far along the bar from the widget's middle the middle of the first
/// mark that `is` picks lies, as the widget lays the desktop out.
fn along(w: &Workspaces, is: impl Fn(&View, What) -> bool) -> f32 {
    let v = w.view(&hyprland::desktop().unwrap());
    let s = (v.slots.iter()).find(|s| is(&v, s.what));
    let s = s.expect("a mark on the bar");
    (s.at + s.len / 2.0 - v.total / 2.0) * w.k
}

fn on_workspace(w: &Workspaces, id: i64) -> f32 {
    along(w, |v, what| matches!(what, What::Ws(i) if v.ws[i].id == id))
}

fn on_chip(w: &Workspaces, name: &str) -> f32 {
    along(
        w,
        |v, what| matches!(what, What::Chip(i) if v.sp[i].name == name),
    )
}

fn on_the_one_chip(w: &Workspaces) -> f32 {
    along(w, |_, what| matches!(what, What::One))
}

/// What Hyprland is asked for a switch to workspace `id`, in the form a
/// Lua config takes.
fn went(id: i64) -> String {
    format!("dispatch hl.dsp.focus({{ workspace = {id} }})")
}

/// What Hyprland is asked to show or hide special workspace `name`.
fn toggled(name: &str) -> String {
    format!("dispatch hl.dsp.workspace.toggle_special({name:?})")
}

/// What Hyprland was asked, once `n` requests came, and long enough after
/// for one more to have come: each is made on a thread of its own.
fn asked(hyprland: &Answering, n: usize) -> Vec<String> {
    until(|| hyprland.asked().len() >= n);
    std::thread::sleep(Duration::from_millis(50));
    hyprland.asked()
}

fn shown(w: &Workspaces) -> String {
    w.show(&Zoned::now())
}

/// Its own monitor's, as they ship; every monitor's, in the order Hyprland
/// lists the monitors rather than by the workspaces' ids; and the focused
/// monitor's on a bar whose monitor Hyprland doesn't list. The one in use
/// on the focused monitor is the one in brackets.
#[test]
fn a_bar_shows_its_monitor_s_workspaces_or_every_monitor_s_in_their_order() {
    hyprland::stand_in(desktop(7, None));
    let own = |s: &mut WorkspacesSettings| s.monitors = "own".into();
    assert_eq!(shown(&widget("DP-1", own)), "4 [7] 9 scratchpad");
    assert_eq!(shown(&widget("DP-3", own)), "1 2 scratchpad");
    assert_eq!(shown(&widget("HDMI-A-1", own)), "4 [7] 9 scratchpad");
    let all = |s: &mut WorkspacesSettings| s.monitors = "all".into();
    assert_eq!(shown(&widget("DP-3", all)), "4 [7] 9 1 2 scratchpad");
}

/// On DP-1 showing 7 of its 4, 7 and 9, with a window on 9 asking for
/// attention, and on DP-3's bar, where none of DP-1's is in view and each
/// is fainter: a dot where each workspace's mark lies, the one in view in
/// the accent and larger, and none for the special workspace.
#[test]
fn the_strip_has_a_dot_for_each_workspace_in_the_accent_for_the_one_in_view() {
    let mut d = desktop(7, None);
    let urgent = Client {
        address: "9".into(),
        workspace: 9,
        urgent: true,
        ..d.clients[0].clone()
    };
    d.clients.push(urgent);
    hyprland::stand_in(d);
    let dots = |monitor: &str| {
        let w = widget(monitor, |s| s.monitors = "all".into());
        let mut scene = Scene::new();
        let theme = with_pen(|pen| {
            w.draw_strip(&mut scene, Point::new(500.0, 4.0), 1.0, pen);
            pen.theme.clone()
        });
        let dots: Vec<(f32, f32, Rgba)> = (scene.shapes.iter())
            .map(|s| {
                let [p0, p1] = s.bounds();
                assert_eq!((p0.y + p1.y) / 2.0, 4.0);
                ((p0.x + p1.x) / 2.0 - 500.0, (p1.x - p0.x) / 2.0, s.color())
            })
            .collect();
        let at: Vec<f32> = [4, 7, 9, 1, 2].map(|id| on_workspace(&w, id)).to_vec();
        (dots, at, theme)
    };
    let (on_dp1, at, theme) = dots("DP-1");
    let faint = theme.on_surface.alpha(0.42);
    let orange = Rgba::from_hex(ORANGE, 1.0);
    let want = [
        (at[0], 1.5, faint),
        (at[1], 2.0, theme.primary),
        (at[2], 1.5, orange),
        (at[3], 1.5, theme.on_surface.alpha(0.42 * 0.4)),
        (at[4], 1.5, theme.on_surface.alpha(0.42 * 0.4)),
    ];
    assert_eq!(on_dp1, want);
    let (on_dp3, at, theme) = dots("DP-3");
    assert_eq!(on_dp3.len(), 5);
    assert_eq!(on_dp3[1], (at[1], 1.5, theme.on_surface.alpha(0.42 * 0.4)));
    assert_eq!(on_dp3[4], (at[4], 2.0, theme.primary));
}

/// One with a window or that shows is on the bar, in brackets while it
/// shows; one empty and hidden, which Hyprland lists only while it shows,
/// only where `empty` asks for those its rules name; each by its name
/// without "special:".
#[test]
fn special_workspaces_show_with_a_window_and_empty_ones_where_the_settings_ask() {
    hyprland::stand_in(desktop(7, Some("DP-1")));
    let empty = |empty| {
        move |s: &mut WorkspacesSettings| {
            s.monitors = "own".into();
            s.empty = empty;
        }
    };
    assert_eq!(shown(&widget("DP-1", empty(false))), "4 [7] 9 (scratchpad)");
    assert_eq!(
        shown(&widget("DP-1", empty(true))),
        "4 [7] 9 notes (scratchpad)"
    );
}

#[test]
fn a_click_on_a_workspace_goes_to_it_and_one_on_a_chip_shows_or_hides_its_special_one() {
    hyprland::stand_in(desktop(7, None));
    let hyprland = Answering::new(true, &[]);
    let w = widget("DP-1", |s| {
        s.monitors = "all".into();
        s.special = "chips".into();
    });
    assert_eq!(
        w.press_bar(on_workspace(&w, 9), Button::Left),
        BarPress::Done
    );
    assert_eq!(asked(&hyprland, 1), [went(9)]);
    assert_eq!(
        w.press_bar(on_workspace(&w, 1), Button::Left),
        BarPress::Done
    );
    assert_eq!(asked(&hyprland, 2), [went(9), went(1)]);
    let chip = on_chip(&w, "special:scratchpad");
    assert_eq!(w.press_bar(chip, Button::Left), BarPress::Done);
    let expected = [went(9), went(1), toggled("scratchpad")];
    assert_eq!(asked(&hyprland, 3), expected);
}

/// The middle button opens the panel wherever it is pressed; the right
/// button, and a click past the marks, do as they do on any widget, which
/// opens its panel or the settings. A click between two marks goes to the
/// nearer, as each reaches halfway to the next.
#[test]
fn a_middle_click_opens_the_panel_and_other_clicks_off_the_marks_do_the_usual() {
    hyprland::stand_in(desktop(7, None));
    let hyprland = Answering::new(true, &[]);
    let w = widget("DP-1", |s| s.monitors = "own".into());
    let on_9 = on_workspace(&w, 9);
    assert_eq!(w.press_bar(on_9, Button::Middle), BarPress::Panel);
    assert_eq!(w.press_bar(on_9, Button::Right), BarPress::Usual);
    assert_eq!(w.press_bar(1000.0, Button::Left), BarPress::Usual);
    assert_eq!(asked(&hyprland, 0), Vec::<String>::new());
}

/// The one chip stands for every special workspace: a click hides the one
/// shown over the bar's monitor, and while none is, opens the panel to
/// pick one from. One shown over another monitor isn't this bar's.
#[test]
fn the_one_chip_hides_the_special_workspace_over_its_monitor_or_opens_the_panel() {
    let one = |s: &mut WorkspacesSettings| {
        s.monitors = "own".into();
        s.special = "one".into();
    };
    hyprland::stand_in(desktop(7, None));
    let hyprland = Answering::new(true, &[]);
    let w = widget("DP-1", one);
    assert_eq!(
        w.press_bar(on_the_one_chip(&w), Button::Left),
        BarPress::Panel
    );
    hyprland::stand_in(desktop(7, Some("DP-3")));
    assert_eq!(
        w.press_bar(on_the_one_chip(&w), Button::Left),
        BarPress::Panel
    );
    assert_eq!(asked(&hyprland, 0), Vec::<String>::new());
    hyprland::stand_in(desktop(7, Some("DP-1")));
    assert_eq!(
        w.press_bar(on_the_one_chip(&w), Button::Left),
        BarPress::Done
    );
    assert_eq!(asked(&hyprland, 1), [toggled("scratchpad")]);
}

/// A touchpad's fractions add up to a step; the steps stop at the first and
/// the last of the bar's monitor's workspaces, even where the bar shows
/// every monitor's; and on a monitor without the focus, they start from
/// the one it shows.
#[test]
fn the_wheel_steps_through_the_bar_s_monitor_s_workspaces_and_stops_at_either_end() {
    let all = |s: &mut WorkspacesSettings| s.monitors = "all".into();
    hyprland::stand_in(desktop(7, None));
    let hyprland = Answering::new(true, &[]);
    let w = widget("DP-1", all);
    w.scroll(0.5);
    assert_eq!(asked(&hyprland, 0), Vec::<String>::new(), "half a step");
    w.scroll(0.5);
    assert_eq!(asked(&hyprland, 1), [went(9)]);
    w.scroll(-3.0);
    assert_eq!(asked(&hyprland, 2), [went(9), went(4)]);
    hyprland::stand_in(desktop(9, None));
    w.scroll(1.0);
    assert_eq!(asked(&hyprland, 2), [went(9), went(4)], "past the last");
    let w = widget("DP-3", all);
    w.scroll(-1.0);
    assert_eq!(asked(&hyprland, 3), [went(9), went(4), went(1)]);
}

/// Each value that `one_of!` in `config/widgets.rs` lets a setting take: a
/// name misspelt in [`Workspaces::new`] would fall through to its `_` arm,
/// and give the look another value gives.
#[test]
fn each_value_of_the_settings_gives_a_look_of_its_own() {
    fn distinct<T: PartialEq + std::fmt::Debug>(values: &[&str], each: impl Fn(&str) -> T) {
        let got: Vec<T> = values.iter().map(|v| each(v)).collect();
        for (i, g) in got.iter().enumerate() {
            assert!(!got[..i].contains(g), "{} gives {g:?} again", values[i]);
        }
    }
    let marks = |kind: &'static str| {
        move |look: &str| {
            let w = widget("DP-1", |s| {
                s.marks = kind.into();
                match kind {
                    "dots" => s.dots = look.into(),
                    "names" => s.names = look.into(),
                    _ => s.apps = look.into(),
                }
            });
            w.mark
        }
    };
    let every_mark: Vec<Mark> = [
        ("dots", ["dots", "pill", "named", "dashes"]),
        ("names", ["plain", "tiles", "segments", "pips"]),
        ("apps", ["icons", "faces", "map", "active"]),
    ]
    .into_iter()
    .flat_map(|(kind, looks)| looks.map(marks(kind)))
    .collect();
    for (i, m) in every_mark.iter().enumerate() {
        assert!(!every_mark[..i].contains(m), "{m:?} twice");
    }
    distinct(&["own", "all", "grouped"], |v| {
        widget("DP-1", |s| s.monitors = v.into()).monitors
    });
    distinct(&["chips", "badge", "one", "stage"], |v| {
        widget("DP-1", |s| s.special = v.into()).special
    });
    distinct(&["icon", "apps", "initial", "name"], |v| {
        widget("DP-1", |s| s.tag = v.into()).tag
    });
    distinct(&["tiles", "list"], |v| {
        widget("DP-1", |s| s.panel = v.into()).look
    });
    distinct(&["glide", "stretch", "none"], |v| {
        widget("DP-1", |s| s.motion = v.into()).motion
    });
}

/// In either look, a click on a workspace, on any monitor, goes to it and
/// closes the panel; one on a special workspace, even an empty one that
/// only the rules name, shows or hides it and leaves the panel open, to
/// see it; the right button does nothing.
#[test]
fn a_click_in_the_panel_goes_to_a_workspace_or_shows_a_special_one_and_stays_open() {
    hyprland::stand_in(desktop(7, None));
    for look in ["list", "tiles"] {
        let hyprland = Answering::new(true, &[]);
        let w = widget("DP-1", |s| s.panel = look.into());
        let (width, height) = w.panel_size();
        let rect = [Point::new(0.0, 0.0), Point::new(width, height)];
        let on = |target: Target| {
            let mut points = (0..height as i32).step_by(2).flat_map(|y| {
                (0..width as i32)
                    .step_by(2)
                    .map(move |x| Point::new(x as f32, y as f32))
            });
            points.find(|&p| w.target_at(p, rect).as_ref() == Some(&target))
        };
        let on_1 = on(Target::Go(1)).expect(look);
        let on_notes = on(Target::Toggle("special:notes".into())).expect(look);
        assert_eq!(
            w.press_panel(on_notes, rect, Button::Right),
            Pressed::Nothing
        );
        assert_eq!(asked(&hyprland, 0), Vec::<String>::new(), "{look}");
        assert_eq!(w.press_panel(on_1, rect, Button::Left), Pressed::Close);
        assert_eq!(asked(&hyprland, 1), [went(1)], "{look}");
        assert_eq!(w.press_panel(on_notes, rect, Button::Left), Pressed::Redraw);
        assert_eq!(asked(&hyprland, 2), [went(1), toggled("notes")], "{look}");
    }
}

/// Turned back while it closes, it opens from where it had got to rather
/// than from shut, which would blink; another one opens from shut; and
/// without motion, it is open at once.
#[test]
fn a_special_workspace_that_closes_part_way_opens_again_from_where_it_got_to() {
    let mut o = Opening::default();
    let start = Instant::now();
    o.toward(None, start, false);
    o.toward(Some("special:scratchpad"), start, false);
    assert_eq!(o.amount(start), 0.0);
    let halfway = start + OPENING / 2;
    let opened = o.amount(halfway);
    assert!(opened > 0.0 && opened < 1.0, "{opened}");
    o.toward(None, halfway, false);
    let back = halfway + OPENING / 4;
    let closed_to = o.amount(back);
    assert!(closed_to > 0.0 && closed_to < opened, "{closed_to}");
    o.toward(Some("special:scratchpad"), back, false);
    assert_eq!(o.amount(back), closed_to);
    assert_eq!(o.amount(back + OPENING), 1.0);
    o.toward(Some("special:notes"), back + OPENING, false);
    assert_eq!(o.amount(back + OPENING), 0.0);
    o.toward(Some("special:scratchpad"), back + OPENING, true);
    assert_eq!(o.amount(back + OPENING), 1.0);
}

/// Stretching, the mark's edge ahead sets out first, whichever way it goes,
/// and the one behind waits; gliding, both go together; either reaches the
/// workspace by the end of its time, and turned on the way, sets out again
/// from where it was rather than jumping.
#[test]
fn the_mark_of_the_workspace_in_use_moves_its_leading_edge_first_where_it_stretches() {
    let start = Instant::now();
    let early = start + STRETCH / 4;
    let stretch = widget("DP-1", |s| s.motion = "stretch".into());
    assert_eq!(
        stretch.glide_to(Some((0.0, 10.0)), start),
        Some((0.0, 10.0))
    );
    stretch.glide_to(Some((100.0, 110.0)), start);
    let (left, right) = stretch.glide_to(Some((100.0, 110.0)), early).unwrap();
    assert!(left == 0.0 && right > 10.0, "to the right: {left}, {right}");
    assert_eq!(
        stretch.glide_to(Some((100.0, 110.0)), start + STRETCH),
        Some((100.0, 110.0))
    );
    stretch.glide_to(Some((0.0, 10.0)), start + STRETCH);
    let (left, right) = (stretch.glide_to(Some((0.0, 10.0)), early + STRETCH)).unwrap();
    assert!(
        left < 100.0 && right == 110.0,
        "to the left: {left}, {right}"
    );

    let glide = widget("DP-1", |s| s.motion = "glide".into());
    glide.glide_to(Some((0.0, 10.0)), start);
    glide.glide_to(Some((100.0, 110.0)), start);
    let (left, right) = glide.glide_to(Some((100.0, 110.0)), early).unwrap();
    assert!(
        left > 0.0 && (right - left - 10.0).abs() < 1e-3,
        "{left}, {right}"
    );
    let turned = glide.glide_to(Some((-50.0, -40.0)), early).unwrap();
    assert_eq!(turned, (left, right));
    let end = early + GLIDE;
    assert_eq!(
        glide.glide_to(Some((-50.0, -40.0)), end),
        Some((-50.0, -40.0))
    );
}
