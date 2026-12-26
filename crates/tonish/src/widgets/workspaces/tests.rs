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

/// Long enough after a switch for the mark's springs to have come to rest,
/// which they do well after the slots have their lengths.
const AT_REST: Duration = Duration::from_secs(2);

/// Stretching, the mark's edge ahead sets out first, whichever way it goes,
/// and the one behind follows, so that the mark is longer on its way than
/// the slots it moves between; gliding, both go together; either comes to
/// rest on the workspace, and turned on the way, goes on from where it was
/// rather than jumping.
#[test]
fn the_mark_of_the_workspace_in_use_moves_its_leading_edge_first_where_it_stretches() {
    let start = Instant::now();
    let early = start + STRETCH / 4;
    let (one, two) = ((1, (0.0, 10.0)), (2, (100.0, 110.0)));
    let stretch = widget("DP-1", |s| s.motion = "stretch".into());
    assert_eq!(stretch.glide_to(Some(one), None, start), Some(one.1));
    stretch.glide_to(Some(two), None, start);
    let (left, right) = stretch.glide_to(Some(two), None, early).unwrap();
    assert!(
        (0.0..50.0).contains(&left) && right - left > 20.0,
        "to the right: {left}, {right}"
    );
    let there = start + AT_REST;
    assert_eq!(stretch.glide_to(Some(two), None, there), Some(two.1));
    stretch.glide_to(Some(one), None, there);
    let (left, right) = (stretch.glide_to(Some(one), None, there + STRETCH / 4)).unwrap();
    assert!(
        right > 60.0 && right <= 110.0 && right - left > 20.0,
        "to the left: {left}, {right}"
    );

    let glide = widget("DP-1", |s| s.motion = "glide".into());
    glide.glide_to(Some(one), None, start);
    glide.glide_to(Some(two), None, start);
    let (left, right) = glide.glide_to(Some(two), None, early).unwrap();
    assert!(
        left > 0.0 && (right - left - 10.0).abs() < 1e-3,
        "{left}, {right}"
    );
    let three = (3, (-50.0, -40.0));
    let turned = glide.glide_to(Some(three), None, early).unwrap();
    assert_eq!(turned, (left, right));
    assert_eq!(
        glide.glide_to(Some(three), None, early + AT_REST),
        Some(three.1)
    );
}

/// The stretch's mark from rest on one slot to another, a frame at a time,
/// to the right and to the left: three frames on, the edge ahead is well on
/// its way and the one behind has hardly set out; neither ever turns back
/// or passes its end of the slot it goes to, and the mark is never shorter
/// than the slots; and it comes to rest on the slot exactly.
#[test]
fn from_rest_the_stretch_s_trailing_edge_sets_out_after_its_leading_one() {
    let (near, far) = ((0.0, 10.0), (100.0, 110.0));
    for (from, to) in [(near, far), (far, near)] {
        let start = Instant::now();
        let w = widget("DP-1", |s| s.motion = "stretch".into());
        w.glide_to(Some((1, from)), None, start);
        // How far each edge has got, from 0 to 1, the one ahead first.
        let way = |ms: u64| {
            let now = start + Duration::from_millis(ms);
            let (a0, a1) = w.glide_to(Some((2, to)), None, now).unwrap();
            assert!(a1 - a0 > 10.0 - 1e-3, "after {ms} ms: {a0} to {a1}");
            let (left, right) = (
                (a0 - from.0) / (to.0 - from.0),
                (a1 - from.1) / (to.1 - from.1),
            );
            if to.0 > from.0 {
                (right, left)
            } else {
                (left, right)
            }
        };
        let mut last = way(0);
        assert_eq!(last, (0.0, 0.0));
        for ms in (16..=AT_REST.as_millis() as u64).step_by(16) {
            let (ahead, behind) = way(ms);
            if ms == 48 {
                assert!(ahead > 0.25 && behind < ahead / 4.0, "{ahead}, {behind}");
            }
            assert!(
                ahead >= last.0 - 1e-4 && behind >= last.1 - 1e-4,
                "after {ms} ms: back from {last:?} to {ahead}, {behind}"
            );
            assert!(
                ahead <= 1.0 + 1e-4 && behind <= ahead + 1e-4,
                "after {ms} ms: {ahead}, {behind}"
            );
            last = (ahead, behind);
        }
        assert_eq!(w.glide.borrow().place(), to);
    }
}

/// Switched on to a third workspace while the mark is on its way to the
/// second: both edges go on at the speed they have, and keep moving frame
/// after frame, rather than the one behind standing still until the one
/// ahead has set out anew.
#[test]
fn a_second_switch_keeps_the_mark_moving() {
    let start = Instant::now();
    let w = widget("DP-1", |s| s.motion = "stretch".into());
    let at = |id: i64, ms: u64| {
        let a0 = (id - 1) as f32 * 100.0;
        let now = start + Duration::from_millis(ms);
        w.glide_to(Some((id, (a0, a0 + 10.0))), None, now).unwrap()
    };
    at(1, 0);
    at(2, 0);
    let (before, turned) = (at(2, 184), at(2, 200));
    assert_eq!(at(3, 200), turned);
    let mut last = at(3, 216);
    assert!(
        last.0 - turned.0 >= (turned.0 - before.0) / 2.0
            && last.1 - turned.1 >= (turned.1 - before.1) / 2.0,
        "a frame before the switch {before:?} to {turned:?}, a frame after to {last:?}"
    );
    for ms in (232..=360).step_by(16) {
        let now = at(3, ms);
        assert!(
            now.0 > last.0 + 1.0 && now.1 > last.1 + 1.0,
            "after {ms} ms: {last:?} to {now:?}"
        );
        last = now;
    }
}

/// Without motion, a switch has the mark on the workspace, the slots at
/// their lengths and nothing moving at the first frame after it.
#[test]
fn without_motion_the_mark_is_there_at_once() {
    let start = Instant::now();
    let w = switched(
        |s| {
            s.motion = "none".into();
            s.names = "tiles".into();
        },
        start,
    );
    let seven = slot_of(&w, 7, start);
    assert_eq!(mark_at(&w, start), seven);
    assert_eq!(slot_of(&w, 7, start + AT_REST), seven);
    assert!(!w.moving());
    assert_eq!(w.next_change(&Zoned::now()), None);
}

/// A bar hidden while Hyprland slides to the workspace draws its widgets
/// only once it comes out: drawn first well after the switch, the mark is
/// on the new workspace already, and drawn part way through the glide's
/// time, it is that far along, rather than setting out from the old one.
#[test]
fn the_mark_glides_from_when_the_desktop_changed_not_from_its_next_draw() {
    let glide = |s: &mut WorkspacesSettings| s.motion = "glide".into();
    hyprland::stand_in(desktop(4, None));
    let (late, part) = (widget("DP-1", glide), widget("DP-1", glide));
    let before = Instant::now();
    frame(&late, before, None);
    frame(&part, before, None);
    let on_4 = mark_at(&part, before);
    hyprland::stand_in(desktop(7, None));
    let changed = hyprland::changed_at().unwrap();
    let fresh = widget("DP-1", glide);
    frame(&fresh, changed, None);
    let on_7 = mark_at(&fresh, changed);
    assert!(on_7[0] > on_4[0], "{on_4:?} to {on_7:?}");
    let long_after = changed + GLIDE * 2;
    frame(&late, long_after, None);
    assert_eq!(mark_at(&late, long_after), on_7);
    let halfway = changed + GLIDE / 2;
    frame(&part, halfway, None);
    let [left, _] = mark_at(&part, halfway);
    assert!(
        left > on_4[0] && left < on_7[0],
        "{left} between {on_4:?} and {on_7:?}"
    );
}

// ── The colours on the way ───────────────────────────────────────────────

/// Where the widget is drawn in the tests of the switch.
fn middle() -> Point {
    Point::new(500.0, 16.0)
}

/// The widget on DP-1, as `set` changes the shipped settings, at rest on
/// workspace 4 and then switched to 7 at `start`, as Hyprland's event
/// would have it before the frame at `start`.
fn switched(set: impl FnOnce(&mut WorkspacesSettings), start: Instant) -> Workspaces {
    hyprland::stand_in(desktop(4, None));
    let w = widget("DP-1", set);
    frame(&w, start, None);
    hyprland::stand_in(desktop(7, None));
    frame(&w, start, None);
    w
}

/// The widget drawn at `now` round `middle`, inside `outer` where one is
/// given, with the theme's accent, surface and ink.
fn frame(w: &Workspaces, now: Instant, outer: Option<Window>) -> (Scene, [Rgba; 3]) {
    let d = hyprland::desktop().unwrap();
    let v = w.view_at(&d, now);
    let mut scene = Scene::new();
    scene.set_window(outer);
    let colours = with_pen(|pen| {
        w.draw_view(&mut scene, middle(), pen, &d, &v, now);
        [pen.theme.primary, pen.theme.surface, pen.theme.on_surface]
    });
    (scene, colours)
}

fn geo(w: &Workspaces, v: &View) -> Geo {
    Geo {
        c: middle(),
        k: w.k,
        start: -v.total / 2.0,
        vertical: w.vertical(),
    }
}

/// From where to where across the scene the mark of the workspace in use
/// lies at `now`, Plain's reaching 2 past its slot as it is drawn.
fn mark_at(w: &Workspaces, now: Instant) -> [f32; 2] {
    let v = w.view_at(&hyprland::desktop().unwrap(), now);
    let g = geo(w, &v);
    let (a0, a1) = w.glide.borrow().place();
    let wide = if w.mark == Mark::Plain { 2.0 } else { 0.0 };
    [g.p(a0 - wide, 0.0).x, g.p(a1 + wide, 0.0).x]
}

/// From where to where across the scene workspace `id`'s slot lies at `now`.
fn slot_of(w: &Workspaces, id: i64, now: Instant) -> [f32; 2] {
    let v = w.view_at(&hyprland::desktop().unwrap(), now);
    let g = geo(w, &v);
    let s = (v.slots.iter())
        .find(|s| matches!(s.what, What::Ws(i) if v.ws[i].id == id))
        .expect("a mark on the bar");
    [g.p(s.at, 0.0).x, g.p(s.at + s.len, 0.0).x]
}

/// The first moment of the switch that set out at `start` at which the
/// mark's `edge` (0 behind, 1 ahead) lies within a pixel of the middle of
/// workspace `id`'s slot, and so across its name, with the widget drawn
/// at every millisecond until then, as the mark is where its last frame
/// took it.
fn when_the_edge_crosses(w: &Workspaces, start: Instant, edge: usize, id: i64) -> Instant {
    (0..STRETCH.as_millis() as u64)
        .map(|ms| start + Duration::from_millis(ms))
        .find(|&now| {
            frame(w, now, None);
            let [s0, s1] = slot_of(w, id, now);
            (mark_at(w, now)[edge] - (s0 + s1) / 2.0).abs() < 1.0
        })
        .expect("a moment the edge crosses the slot")
}

/// The text in the scene that shows across the scene between `x0` and `x1`.
fn texts_within(scene: &Scene, [x0, x1]: [f32; 2]) -> Vec<(Rgba, [Point; 2], Option<Window>)> {
    (scene.shapes.iter())
        .filter(|s| s.coverage().is_some())
        .map(|s| (s.color(), s.bounds(), s.window()))
        .filter(|(_, [p0, p1], _)| p1.x > p0.x && p0.x < x1 && p1.x > x0)
        .collect()
}

fn same_hue(a: Rgba, b: Rgba) -> bool {
    (a.r, a.g, a.b) == (b.r, b.g, b.b)
}

/// Stretching from 4 to 7, the mark's edge ahead in the middle of 7: the
/// part of 7's name the mark has reached is in the accent, the rest in its
/// own faint ink, and no text in the accent shows beyond the mark.
#[test]
fn part_way_the_workspace_switched_to_keeps_its_own_colour_until_the_mark_reaches_it() {
    let start = Instant::now();
    let w = switched(|s| s.names = "tiles".into(), start);
    let now = when_the_edge_crosses(&w, start, 1, 7);
    let seven = slot_of(&w, 7, now);
    let (scene, [gold, _, ink]) = frame(&w, now, None);
    let [m0, m1] = mark_at(&w, now);
    let on_seven = texts_within(&scene, seven);
    assert!(
        (on_seven.iter()).any(|(c, [_, p1], _)| *c == gold && p1.x <= m1),
        "{on_seven:?}"
    );
    assert!(
        (on_seven.iter()).any(|(c, [p0, _], _)| *c == ink.alpha(0.35) && p0.x >= m1),
        "{on_seven:?}"
    );
    let everywhere = texts_within(&scene, [-1.0e4, 1.0e4]);
    for (c, [p0, p1], _) in everywhere.iter().filter(|(c, ..)| same_hue(*c, gold)) {
        assert!(
            p0.x >= m0 && p1.x <= m1,
            "{c:?} from {p0:?} to {p1:?}, the mark {m0} to {m1}"
        );
    }
}

/// Stretching from 4 to 7, the mark's edge behind in the middle of 4, drawn
/// inside a window of the caller's: the part of 4's name the mark still
/// covers is in the accent, in a window that is the mark's along the bar
/// and the caller's across it, and the part it has left is in 4's own ink.
#[test]
fn part_way_the_workspace_left_keeps_the_lit_colour_where_the_mark_still_covers_it() {
    let start = Instant::now();
    let w = switched(|s| s.names = "tiles".into(), start);
    let now = when_the_edge_crosses(&w, start, 0, 4);
    let four = slot_of(&w, 4, now);
    let outer = Window::new([Point::new(0.0, 8.0), Point::new(2000.0, 40.0)]);
    let (scene, [gold, _, ink]) = frame(&w, now, Some(outer));
    let [m0, m1] = mark_at(&w, now);
    let on_four = texts_within(&scene, four);
    let lit = (on_four.iter()).find(|(c, ..)| *c == gold);
    let window = lit
        .and_then(|(_, _, window)| *window)
        .expect("4's name in the accent");
    assert_eq!(
        (window.rect[0], window.rect[1]),
        (Point::new(m0, 8.0), Point::new(m1, 40.0))
    );
    let own = (on_four.iter()).find(|(c, ..)| *c == ink.alpha(0.35));
    let window = own
        .and_then(|(_, _, window)| *window)
        .expect("4's name in its own ink");
    assert_eq!((window.rect[1].x, window.rect[0].y), (m0, 8.0));
}

/// Segments, whose mark is solid, stretching from 4 to 7 with the edge
/// ahead in the middle of 7: the part of 7's name on the mark is in the
/// surface's colour and the part beside it in 7's own ink.
#[test]
fn on_the_solid_looks_the_text_under_the_mark_is_dark_and_beside_it_its_own() {
    let start = Instant::now();
    let w = switched(|s| s.names = "segments".into(), start);
    let now = when_the_edge_crosses(&w, start, 1, 7);
    let seven = slot_of(&w, 7, now);
    let (scene, [_, dark, ink]) = frame(&w, now, None);
    let [m0, m1] = mark_at(&w, now);
    let on_seven = texts_within(&scene, seven);
    let under = texts_within(&scene, [m0, m1]);
    let beside: Vec<_> = (on_seven.iter())
        .filter(|(_, [p0, _], _)| p0.x >= m1)
        .collect();
    assert!(
        (under.iter()).any(|(c, ..)| *c == dark) && under.iter().all(|(c, ..)| *c == dark),
        "{under:?}"
    );
    assert!(
        !beside.is_empty() && beside.iter().all(|(c, ..)| *c == ink.alpha(0.35)),
        "{beside:?}"
    );
}

/// What tells apart the shapes a look draws whatever window cuts them:
/// each one's colour and its distance at points across the widget.
type Drawn = (Rgba, Vec<u32>);

fn probes() -> Vec<Point> {
    (0..400)
        .step_by(3)
        .flat_map(|x| [6.0, 12.0, 16.0, 20.0, 26.0].map(|y| Point::new(300.0 + x as f32, y)))
        .collect()
}

fn drawn(shape: &dyn Shape, probes: &[Point]) -> Drawn {
    let distances = probes
        .iter()
        .map(|&p| shape.distance(p).to_bits())
        .collect();
    (shape.color(), distances)
}

/// What `draw_ws` draws in `shade` for each workspace `pick` lets through.
fn drawn_in(w: &Workspaces, shade: Shade, now: Instant, pick: impl Fn(&Ws) -> bool) -> Vec<Drawn> {
    let d = hyprland::desktop().unwrap();
    let v = w.view_at(&d, now);
    let g = geo(w, &v);
    let mut scene = Scene::new();
    with_pen(|pen| {
        for s in &v.slots {
            if let What::Ws(i) = s.what
                && pick(&v.ws[i])
            {
                w.draw_ws(
                    &mut scene,
                    pen,
                    &g,
                    &d,
                    &v.ws[i],
                    (s.at, s.at + s.len),
                    1.0,
                    shade,
                );
            }
        }
    });
    let probes = probes();
    (scene.shapes.iter())
        .map(|s| drawn(s.as_ref(), &probes))
        .collect()
}

/// Every value of `dots`, `names` and `apps`.
fn every_look() -> Vec<impl FnOnce(&mut WorkspacesSettings)> {
    [
        ("dots", ["dots", "pill", "named", "dashes"]),
        ("names", ["plain", "tiles", "segments", "pips"]),
        ("apps", ["icons", "faces", "map", "active"]),
    ]
    .into_iter()
    .flat_map(|(kind, looks)| {
        looks.map(move |look| {
            move |s: &mut WorkspacesSettings| {
                s.marks = kind.into();
                match kind {
                    "dots" => s.dots = look.into(),
                    "names" => s.names = look.into(),
                    _ => s.apps = look.into(),
                }
            }
        })
    })
    .collect()
}

/// For every look, at five moments of the stretch from 4 to 7: what only
/// the lit look draws shows only under the moving mark, and what only a
/// workspace's own look draws shows only beside it, whichever workspace
/// it belongs to.
#[test]
fn every_look_is_lit_under_the_moving_mark_and_nowhere_else() {
    for set in every_look() {
        let start = Instant::now();
        let w = switched(set, start);
        let look = w.mark;
        let probes = probes();
        let (mut lit_seen, mut own_seen) = (0, 0);
        let mut lit_draws = false;
        for sixth in 1..=5 {
            let now = start + STRETCH * sixth / 6;
            let lit = drawn_in(&w, Shade::Lit, now, |_| true);
            let own = drawn_in(&w, Shade::Own, now, |_| true);
            lit_draws |= lit.iter().any(|d| !own.contains(d));
            let (scene, _) = frame(&w, now, None);
            let [m0, m1] = mark_at(&w, now);
            for shape in &scene.shapes {
                let [p0, p1] = shape.bounds();
                if p1.x <= p0.x {
                    continue;
                }
                let d = drawn(shape.as_ref(), &probes);
                let (is_lit, is_own) = (lit.contains(&d), own.contains(&d));
                if is_lit && !is_own {
                    lit_seen += 1;
                    assert!(
                        p0.x >= m0 - 1.0 && p1.x <= m1 + 1.0,
                        "{look:?} at {sixth}/6: lit from {} to {}, the mark {m0} to {m1}",
                        p0.x,
                        p1.x
                    );
                } else if is_own && !is_lit {
                    own_seen += 1;
                    assert!(
                        p1.x <= m0 + 1.0 || p0.x >= m1 - 1.0,
                        "{look:?} at {sixth}/6: own from {} to {}, the mark {m0} to {m1}",
                        p0.x,
                        p1.x
                    );
                }
            }
        }
        assert!(own_seen > 0, "{look:?}");
        assert!(!lit_draws || lit_seen > 0, "{look:?}");
    }
}

/// For every look, once the stretch from 4 to 7 has come to rest: nothing
/// of the workspaces is cut by a window, 7 is drawn whole in its lit look,
/// and 4 and 9 whole in their own.
#[test]
fn at_rest_the_workspace_in_use_is_drawn_lit_without_a_window_of_its_own() {
    for set in every_look() {
        let start = Instant::now();
        let w = switched(set, start);
        let look = w.mark;
        let rest = start + AT_REST;
        let (scene, _) = frame(&w, rest, None);
        assert!(
            scene.shapes.iter().all(|s| s.window().is_none()),
            "{look:?}"
        );
        let probes = probes();
        let shown: Vec<Drawn> = (scene.shapes.iter())
            .map(|s| drawn(s.as_ref(), &probes))
            .collect();
        let seven = drawn_in(&w, Shade::Lit, rest, |ws| ws.id == 7);
        let others = drawn_in(&w, Shade::Own, rest, |ws| ws.id != 7);
        let seven_own = drawn_in(&w, Shade::Own, rest, |ws| ws.id == 7);
        for d in seven.iter().chain(&others) {
            assert!(shown.contains(d), "{look:?}: {:?} missing", d.0);
        }
        for d in seven_own.iter().filter(|d| !seven.contains(d)) {
            assert!(!shown.contains(d), "{look:?}: 7's own {:?} shows", d.0);
        }
    }
}

// ── The slots on the way ─────────────────────────────────────────────────────

/// The widget down a bar 40 thick on eDP-1, in the look that shows the
/// apps of the workspace in use, whose slot is longer than the others'.
fn active_down() -> Workspaces {
    let mut settings = Config::default().workspaces.clone();
    settings.marks = "apps".into();
    settings.apps = "active".into();
    settings.motion = "stretch".into();
    let mut w = Workspaces::new(&settings, 12.0, Fit::new(Orientation::Vertical, 40.0));
    w.set_monitor("eDP-1");
    w
}

/// Five workspaces on eDP-1, `shown` in use: a window on 1 and on 4, those
/// of `on_two` on 2, and none on 3 and 5.
fn five(shown: i64, on_two: &[&str]) -> Desktop {
    let on = |id: i64| -> Vec<&str> {
        match id {
            1 => vec!["zen"],
            2 => on_two.to_vec(),
            4 => vec!["steam"],
            _ => Vec::new(),
        }
    };
    let mut d = desktop(shown, None);
    d.monitors.truncate(1);
    d.monitors[0].name = "eDP-1".into();
    d.specials.clear();
    d.workspaces = (1..=5)
        .map(|id| Workspace {
            id,
            name: id.to_string(),
            monitor: "eDP-1".into(),
            windows: on(id).len() as u32,
            special: false,
            title: String::new(),
            layout: "master".into(),
        })
        .collect();
    let window = d.clients[0].clone();
    d.clients = (1..=5)
        .flat_map(|id| {
            let window = window.clone();
            (on(id).into_iter().enumerate()).map(move |(j, class)| Client {
                address: format!("{id}{j}"),
                class: class.into(),
                workspace: id,
                ..window.clone()
            })
        })
        .collect();
    d
}

/// `d` without workspace `id` and its windows, as Hyprland drops a
/// workspace left empty once another is in use.
fn without(mut d: Desktop, id: i64) -> Desktop {
    d.workspaces.retain(|w| w.id != id);
    d.clients.retain(|c| c.workspace != id);
    d
}

/// Where workspace `id`'s slot starts along the bar at `now` and how long
/// it is, at the shipped size; none once it is off the bar. The start is
/// from the widget's middle, which is where the bar puts it.
fn laid_at(w: &Workspaces, id: i64, now: Instant) -> Option<(f32, f32)> {
    let v = w.view_at(&hyprland::desktop().unwrap(), now);
    (v.slots.iter())
        .find(|s| matches!(s.what, What::Ws(i) if v.ws[i].id == id))
        .map(|s| (s.at - v.total / 2.0, s.len))
}

/// The marks' whole length at `now`, at the shipped size.
fn total_at(w: &Workspaces, now: Instant) -> f32 {
    w.view_at(&hyprland::desktop().unwrap(), now).total
}

/// Switched from 1 to the next workspace and to the last, at every frame of
/// the stretch: each text that shows, a name, a count or the letter of an
/// app without an icon, lies inside the slot of a workspace, as the name
/// and the apps of the workspace in use do at rest, although the slot of
/// the workspace left is still shrinking and that of the one switched to
/// still growing.
#[test]
fn on_the_way_no_workspace_shows_its_name_or_its_apps_past_its_own_slot() {
    for to in [2, 5] {
        hyprland::stand_in(five(1, &["kitty"]));
        let w = active_down();
        frame(&w, Instant::now(), None);
        hyprland::stand_in(five(to, &["kitty"]));
        let d = hyprland::desktop().unwrap();
        let start = hyprland::changed_at().unwrap();
        for ms in (0..=STRETCH.as_millis() as u64).step_by(16) {
            let now = start + Duration::from_millis(ms);
            let (scene, _) = frame(&w, now, None);
            let v = w.view_at(&d, now);
            let g = geo(&w, &v);
            let slots: Vec<[f32; 2]> = (v.slots.iter())
                .filter(|s| matches!(s.what, What::Ws(_)))
                .map(|s| [g.p(s.at, 0.0).y, g.p(s.at + s.len, 0.0).y])
                .collect();
            for text in scene.shapes.iter().filter(|s| s.coverage().is_some()) {
                let [p0, p1] = text.bounds();
                if p1.y <= p0.y || p1.x <= p0.x {
                    continue;
                }
                assert!(
                    (slots.iter()).any(|[a0, a1]| p0.y >= a0 - 1.5 && p1.y <= a1 + 1.5),
                    "to {to} after {ms} ms: a text from {} to {} down the bar, the slots {slots:?}",
                    p0.y,
                    p1.y
                );
            }
        }
    }
}

/// Switched from 1 to 5, the marks of 2, 3 and 4 end 40 nearer the start,
/// where 1's slot was long: a frame after the switch they have moved a
/// little of that way, not all of it.
#[test]
fn the_marks_after_the_workspace_left_move_over_the_frames_not_at_once() {
    hyprland::stand_in(five(1, &["kitty"]));
    let w = active_down();
    let before = Instant::now();
    frame(&w, before, None);
    let start_of = |now| {
        let (at, _) = laid_at(&w, 2, now).unwrap();
        at + total_at(&w, now) / 2.0
    };
    let rest = start_of(before);
    hyprland::stand_in(five(5, &["kitty"]));
    let start = hyprland::changed_at().unwrap();
    frame(&w, start, None);
    let first = start_of(start + FRAME);
    assert!(
        first != rest && (first - rest).abs() < 10.0,
        "from {rest} to {first} in a frame"
    );
    let end = start_of(start + STRETCH);
    assert!((end - rest).abs() > 30.0, "from {rest} to {end} in the end");
}

/// Switched from 1, with one window, to 2, with three, the widget ends 32
/// longer at the shipped size: its length, which the bar lays the capsule
/// and the widgets after it out by, is not there at once.
#[test]
fn the_widget_s_length_follows_the_switch_over_the_frames_not_at_once() {
    hyprland::stand_in(five(1, &["kitty", "firefox", "code"]));
    let w = active_down();
    frame(&w, Instant::now(), None);
    let rest = w.length();
    hyprland::stand_in(five(2, &["kitty", "firefox", "code"]));
    let first = w.length();
    assert!(
        (first - rest).abs() < 4.0 * w.k,
        "from {rest} to {first} at once"
    );
    std::thread::sleep(STRETCH + FRAME);
    let end = w.length();
    assert!(
        (end - rest).abs() > 30.0 * w.k,
        "from {rest} to {end} in the end"
    );
}

// ── A workspace that vanishes ────────────────────────────────────────────────

/// The switches after which Hyprland drops the workspace left: from the
/// first workspace, from one in the middle and from the last, each to the
/// workspace given second, with the one that vanishes third.
const VANISHING: [(i64, i64, i64); 3] = [(1, 2, 1), (3, 1, 3), (5, 4, 5)];

/// The widget at rest on `from`, then switched to `to` with `gone` dropped,
/// and when that was.
fn vanished(from: i64, to: i64, gone: i64) -> (Workspaces, Instant) {
    hyprland::stand_in(five(from, &["kitty"]));
    let w = active_down();
    frame(&w, Instant::now(), None);
    hyprland::stand_in(without(five(to, &["kitty"]), gone));
    (w, hyprland::changed_at().unwrap())
}

/// A workspace Hyprland drops as it is left stays on the bar while its slot
/// shrinks, frame after frame and never at once, and the marks' whole
/// length follows without a jump, with the mark of the workspace in use
/// inside it all the way.
#[test]
fn a_workspace_that_vanishes_shrinks_over_the_frames() {
    for (from, to, gone) in VANISHING {
        let (w, start) = vanished(from, to, gone);
        let (_, long) = laid_at(&w, gone, start).expect("still on the bar");
        let mut last = (long, total_at(&w, start));
        for ms in (16..=STRETCH.as_millis() as u64 + 32).step_by(16) {
            let now = start + Duration::from_millis(ms);
            frame(&w, now, None);
            let len = laid_at(&w, gone, now).map_or(0.0, |(_, len)| len);
            let total = total_at(&w, now);
            if ms == 16 {
                assert!(len > long / 2.0, "{gone}: from {long} to {len} in a frame");
            }
            assert!(
                len <= last.0 && (total - last.1).abs() < 10.0,
                "{gone} after {ms} ms: from {last:?} to {len} of {total}"
            );
            let (m0, m1) = w.glide.borrow().place();
            assert!(
                m0 > -1.0 && m1 < total + 1.0,
                "{gone} after {ms} ms: the mark from {m0} to {m1} of {total}"
            );
            last = (len, total);
        }
        assert_eq!(last.0, 0.0, "{gone}");
    }
}

/// Once its slot has shrunk to nothing, the workspace is off the bar, and
/// the bar is as one that never showed it. Its going moves nothing: the
/// others lie in the frame after it as they did in the frame before.
#[test]
fn once_shrunk_a_vanished_workspace_is_gone() {
    for (from, to, gone) in VANISHING {
        let (w, start) = vanished(from, to, gone);
        let others = |now| -> Vec<(f32, f32)> {
            (1..=5)
                .filter_map(|id| laid_at(&w, id, now).filter(|_| id != gone))
                .collect()
        };
        let (mut last, mut before) = (start, others(start));
        let dropped = (0..=STRETCH.as_millis() as u64 + 32)
            .map(|ms| start + Duration::from_millis(ms))
            .find(|&now| {
                frame(&w, now, None);
                let off = laid_at(&w, gone, now).is_none();
                if !off {
                    (last, before) = (now, others(now));
                }
                off
            })
            .expect("a frame without it");
        assert!(last > start + STRETCH / 2, "{gone}: off the bar too soon");
        let after = others(dropped);
        for (b, a) in before.iter().zip(&after) {
            assert!(
                (b.0 - a.0).abs() < 1.0 && (b.1 - a.1).abs() < 1.0,
                "{gone}: {before:?} with it, {after:?} without"
            );
        }
        let rest = dropped + AT_REST;
        frame(&w, rest, None);
        let fresh = active_down();
        frame(&fresh, rest, None);
        assert_eq!(others(rest).len(), 4, "{gone}");
        assert_eq!(total_at(&w, rest), total_at(&fresh, rest), "{gone}");
        assert!(w.kept.borrow().iter().all(|k| k.id != gone), "{gone}");
        assert!(!shown(&w).contains(&gone.to_string()), "{gone}");
    }
}

/// While it shrinks, a click where it lies goes nowhere, and the wheel
/// doesn't step to it: Hyprland would make the workspace anew.
#[test]
fn a_vanishing_workspace_takes_no_press() {
    let active = |s: &mut WorkspacesSettings| {
        s.marks = "apps".into();
        s.apps = "active".into();
    };
    hyprland::stand_in(desktop(9, None));
    let hyprland = Answering::new(true, &[]);
    let w = widget("DP-1", active);
    let on_9 = on_workspace(&w, 9);
    hyprland::stand_in(without(desktop(7, None), 9));
    assert_eq!(
        w.press_bar(on_workspace(&w, 9), Button::Left),
        BarPress::Usual
    );
    assert_eq!(w.press_bar(on_9, Button::Left), BarPress::Usual);
    w.scroll(1.0);
    assert!(!shown(&w).contains('9'), "{}", shown(&w));
    assert_eq!(asked(&hyprland, 0), Vec::<String>::new());
}

// ── Frames ───────────────────────────────────────────────────────────────────

/// At rest the widget asks for nothing. A change of the desktop has it
/// drawn a frame later, and from then it is in motion, which has the bar
/// drawn at the compositor's frames rather than at a timer's, until the
/// mark and the slots have come to rest; without motion, it never is.
#[test]
fn the_widget_is_moving_while_a_switch_is_under_way_and_still_after() {
    let draw = |w: &Workspaces| with_pen(|pen| w.draw(&mut Scene::new(), middle(), pen));
    let timer = |w: &Workspaces| w.next_change(&Zoned::now());
    for (motion, moves) in [("stretch", true), ("glide", true), ("none", false)] {
        hyprland::stand_in(desktop(4, None));
        let w = widget("DP-1", |s| s.motion = motion.into());
        draw(&w);
        assert!(!w.moving(), "{motion}");
        assert_eq!(timer(&w), None, "{motion}");
        hyprland::stand_in(desktop(7, None));
        assert_eq!(timer(&w), moves.then_some(FRAME), "{motion}");
        draw(&w);
        assert_eq!(w.moving(), moves, "{motion}");
        assert_eq!(timer(&w), None, "{motion}");
        let began = Instant::now();
        let stopped = until(|| {
            draw(&w);
            !w.moving()
        });
        assert!(stopped, "{motion}");
        if moves {
            let took = began.elapsed();
            assert!(took > GLIDE / 2, "{motion}: still after {took:?}");
        }
        assert_eq!(timer(&w), None, "{motion}");
    }
}
