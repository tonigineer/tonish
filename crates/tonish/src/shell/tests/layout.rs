//! The layout widget on the bar, in a made-up Hyprland desktop: a widget
//! without a panel, the hover that tells a change of the layout in view,
//! the tab with a scrolling workspace's columns, and its row on the command
//! line, crossed out without Hyprland.

use std::time::Duration;

use engine::{Layer, SurfaceSpec};

use super::*;
use crate::hyprland::{self, Client, Desktop, Monitor, Workspace};
use crate::icons::symbols::{Symbol, drawn};
use crate::ipc::Action;
use crate::shell::hover::{ANNOUNCE, HOVER};

/// Settings `fields`, with the layout alone in the middle of the bar and
/// the clock at its end, and the hovers simple, which draw what the lead
/// was by its picture.
fn layout_and(fields: &str) -> String {
    format!(
        r#"return {{ widgets = {{ left = {{}}, center = {{ "layout" }}, right = {{ "clock" }} }},
            hover = {{ detail = "simple" }}, {fields} }}"#
    )
}

/// How workspaces 1 to 4, on DP-1, and 9, on DP-3, tile, in turn: master
/// on 1, scrolling on 2, and master on the others.
const TILES: [&str; 5] = ["master", "scrolling", "master", "master", "master"];

/// Two columns, both in view.
const SIDE_BY_SIDE: [f32; 2] = [0.0, 960.0];
/// Four columns, the second and the third in view.
const FOUR: [f32; 4] = [-960.0, 0.0, 960.0, 1920.0];

/// Hyprland's desktop, read at the next nudge: DP-1, with the focus,
/// showing workspace `shown`, and DP-3 to its right showing 9; the
/// workspaces tiling as `layouts` says, as [`TILES`] does; and on `shown`,
/// a window as high as the monitor and 960 wide from each of `columns`.
fn hyprland(shown: i64, layouts: [&str; 5], columns: &[f32]) {
    let monitor = |id: i64, name: &str, workspace: i64| Monitor {
        id,
        name: name.into(),
        focused: id == 0,
        workspace,
        special: None,
        fullscreen: false,
        app_fullscreen: false,
        reserved: [0.0; 4],
        x: id as f32 * 1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1080.0,
    };
    let workspaces = ([1, 2, 3, 4, 9].into_iter().zip(layouts))
        .map(|(id, layout)| Workspace {
            id,
            name: id.to_string(),
            monitor: if id == 9 { "DP-3" } else { "DP-1" }.into(),
            windows: columns.len() as u32,
            special: false,
            title: String::new(),
            layout: layout.into(),
        })
        .collect();
    let clients = (columns.iter())
        .map(|&x| Client {
            address: format!("kitty{x}"),
            class: "kitty".into(),
            title: "kitty".into(),
            pid: 0,
            workspace: shown,
            monitor: 0,
            at: (x, 0.0),
            size: (960.0, 1080.0),
            floating: false,
            urgent: false,
            focus: 0,
        })
        .collect();
    hyprland::stand_in(Desktop {
        monitors: vec![monitor(0, "DP-1", shown), monitor(1, "DP-3", 9)],
        workspaces,
        clients,
        ..Desktop::default()
    });
}

/// Settings `source` on DP-1 and DP-3, after Hyprland's first reading, with
/// DP-1 showing workspace `shown` and its windows at `columns`.
fn tiling(source: &str, shown: i64, columns: &[f32]) -> Shell {
    hyprland(shown, TILES, columns);
    let mut shell = Shell::new(source.into());
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell.to_redraw();
    shell.to_reshape();
    shell
}

/// Hyprland read again, as after an event or `tonish msg layout`.
fn read(shell: &mut Shell, shown: i64, layouts: [&str; 5], columns: &[f32]) {
    hyprland(shown, layouts, columns);
    shell.to_redraw();
}

/// The pictures on DP-1's popup, at rest a second after the hover came
/// out.
fn pictures(shell: &mut Shell) -> Vec<Symbol> {
    play(shell, 1.0);
    let (_, icons) = drawn(|| paint(shell, POPUP));
    icons.iter().map(|i| i.symbol).collect()
}

/// The announced hover's time run out.
fn time_up(shell: &mut Shell) {
    let a = shell.announced.as_mut().unwrap();
    a.until = a.until.map(|until| until - ANNOUNCE);
}

// ── A widget without a panel ─────────────────────────────────────────────────

/// Nor does it fold its own hover; but a panel open elsewhere folds, as at a
/// click on the bar beside the widgets.
#[test]
fn a_click_on_a_widget_without_a_panel_opens_nothing() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    let on = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "layout");
    shell.pressed(on, at, Button::Left);
    assert!(shell.popup.is_none());
    let mut shell = tiling(&layout_and(""), 1, &[]);
    shell.moved(on, at);
    shell.resting.as_mut().unwrap().since -= HOVER;
    shell.to_redraw();
    assert_eq!(shell.content, Content::Hover("layout"));
    shell.pressed(on, at, Button::Left);
    assert!(!shell.popup.as_ref().unwrap().closing(), "its hover stays");
    let mut shell = tiling(&layout_and(""), 1, &[]);
    let clock = clock(&mut shell);
    shell.pressed(on, clock, Button::Left);
    assert_eq!(shell.content, Content::Widget("clock"));
    play(&mut shell, 1.5);
    let over = on_popup(&mut shell, at);
    shell.pressed(POPUP, over, Button::Left);
    assert!(shell.popup.as_ref().unwrap().closing());
}

/// However it is asked for, as a middle click asks some widgets for theirs:
/// the card open now stays.
#[test]
fn a_widget_without_a_panel_opens_none_however_asked() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    let on = panel_on(&mut shell);
    let clock = clock(&mut shell);
    shell.pressed(on, clock, Button::Left);
    play(&mut shell, 1.5);
    let at = shell.widget_on(DP1, "layout").unwrap();
    shell.open("layout", (280.0, 300.0), at);
    assert_eq!(shell.content, Content::Widget("clock"));
    assert!(!shell.popup.as_ref().unwrap().closing());
}

/// As a message to open its panel would, if it had one.
#[test]
fn a_message_to_open_a_widget_without_a_panel_says_it_has_none() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    let none = "error: the layout on the bar has no panel";
    for action in [Action::Open, Action::Close, Action::Toggle] {
        assert_eq!(shell.widget_message("layout", action), none);
    }
    assert!(shell.popup.is_none());
    assert_eq!(shell.widget_message("layout", Action::Show), "master");
}

// ── Telling a change ─────────────────────────────────────────────────────────

#[test]
fn the_first_reading_announces_nothing() {
    let shell = tiling(&layout_and(""), 2, &[]);
    assert_eq!(shell.announced, None);
    assert!(shell.popup.is_none());
}

/// At a toggle such as the user's `SUPER+S`, which `tonish msg layout`
/// reads: from scrolling, faint, to master, under the widget, taking no
/// pointer.
#[test]
fn a_layout_change_brings_the_widget_s_hover_out_from_and_to() {
    let mut shell = tiling(&layout_and(""), 2, &[]);
    read(&mut shell, 2, ["master"; 5], &[]);
    assert_eq!(shell.content, Content::Hover("layout"));
    let a = shell.announced.unwrap();
    assert_eq!((a.name, a.at.output), ("layout", DP1));
    let p = shell.popup.as_ref().unwrap();
    assert!(p.is_passive() && !p.spec.grab && p.spec.input.is_empty());
    let pictures = pictures(&mut shell);
    assert_eq!(pictures, [Symbol::LayoutScrolling, Symbol::LayoutMaster]);
    let at = widget_on_bar(&mut shell, "layout");
    let at = on_popup(&mut shell, at);
    let [a, b] = shell.popup.as_ref().unwrap().rect();
    assert!(((a.x + b.x) / 2.0 - at.0).abs() < 0.5, "{a:?} under {at:?}");
    assert!((a.y - 44.0).abs() < 0.01, "on the bar's edge: {a:?}");
}

#[test]
fn switching_to_a_workspace_that_tiles_differently_announces_it() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    read(&mut shell, 2, TILES, &[]);
    assert_eq!(shell.announced.map(|a| a.name), Some("layout"));
    let pictures = pictures(&mut shell);
    assert_eq!(pictures, [Symbol::LayoutMaster, Symbol::LayoutScrolling]);
}

/// Its bar is under the window, and the hover would come over a game or a
/// video.
#[test]
fn switching_to_a_workspace_with_a_window_in_fullscreen_says_nothing() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    hyprland(2, TILES, &[]);
    let mut desktop = hyprland::desktop().unwrap();
    desktop.monitors[0].fullscreen = true;
    hyprland::stand_in(desktop);
    shell.to_redraw();
    assert_eq!(shell.announced, None);
    assert!(shell.popup.is_none());
}

/// A hover still out from a switch just before, which would say the
/// switch to the window's workspace over the window, goes back in.
#[test]
fn a_window_in_fullscreen_sends_a_hover_still_out_back_in() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    read(&mut shell, 2, TILES, &[]);
    assert!(shell.announcing());
    hyprland(1, TILES, &[]);
    let mut desktop = hyprland::desktop().unwrap();
    desktop.monitors[0].fullscreen = true;
    hyprland::stand_in(desktop);
    shell.to_redraw();
    assert!(!shell.announcing());
    let card = shell.popup.as_ref();
    assert!(
        card.is_none_or(|p| p.closing() && p.pose().grow == 0.0),
        "at once"
    );
}

#[test]
fn switching_to_one_that_tiles_the_same_says_nothing() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    read(&mut shell, 4, TILES, &[]);
    assert_eq!(shell.announced, None);
    assert!(shell.popup.is_none());
}

/// A wake at its time, and back into the bar then; as long as the sound's
/// indicator stays out after a change, as shipped.
#[test]
fn the_banner_goes_after_1_5_s() {
    let shipped = Config::default().sound.indicator_duration;
    assert_eq!(ANNOUNCE, Duration::from_secs_f32(shipped));
    let changed = Instant::now();
    let mut shell = tiling(&layout_and(""), 1, &[]);
    read(&mut shell, 2, TILES, &[]);
    let due = shell.announce_due().unwrap();
    assert!(due >= changed + ANNOUNCE && due <= Instant::now() + ANNOUNCE);
    assert!(shell.wake().is_some_and(|wake| wake <= due));
    play(&mut shell, 1.0);
    shell.to_redraw();
    assert!(!shell.popup.as_ref().unwrap().closing(), "still out");
    time_up(&mut shell);
    shell.to_redraw();
    assert!(shell.popup.as_ref().unwrap().closing());
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert_eq!(shell.announced, None);
}

/// As it holds any hover, past the hover's time, until the pointer leaves
/// the widget.
#[test]
fn the_pointer_on_the_widget_holds_it() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    read(&mut shell, 2, TILES, &[]);
    play(&mut shell, 1.0);
    let on = panel_on(&mut shell);
    let at = widget_on_bar(&mut shell, "layout");
    shell.moved(on, at);
    time_up(&mut shell);
    shell.to_redraw();
    assert!(!shell.popup.as_ref().unwrap().closing());
    assert_eq!(
        (shell.announced.unwrap().until, shell.announce_due()),
        (None, None)
    );
    shell.moved(on, (40.0, 20.0));
    assert!(shell.popup.as_ref().unwrap().closing());
}

/// A panel the user opened matters more, and stays as it is.
#[test]
fn an_open_panel_keeps_it_in() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    let on = panel_on(&mut shell);
    let clock = clock(&mut shell);
    shell.pressed(on, clock, Button::Left);
    play(&mut shell, 1.5);
    read(&mut shell, 2, TILES, &[]);
    assert_eq!(shell.announced, None);
    assert_eq!(shell.content, Content::Widget("clock"));
    assert!(!shell.popup.as_ref().unwrap().closing());
}

/// The picture alone changes.
#[test]
fn with_announce_off_a_change_shows_no_banner() {
    let mut shell = tiling(&layout_and("layout = { announce = false }"), 1, &[]);
    read(&mut shell, 2, TILES, &[]);
    assert_eq!(shell.announced, None);
    assert!(shell.popup.is_none());
    assert_eq!(shell.widget_message("layout", Action::Show), "scrolling");
}

/// Each bar shows its own monitor's workspace.
#[test]
fn each_monitor_announces_its_own_change() {
    let mut shell = tiling(&layout_and(""), 1, &[]);
    let mut dp3 = TILES;
    dp3[4] = "scrolling";
    read(&mut shell, 1, dp3, &[]);
    assert_eq!(shell.announced.map(|a| a.at.output), Some(DP3));
    let parents: Vec<_> = shell.popups().iter().map(|p| p.parent.0).collect();
    assert_eq!(parents, [DP3]);
}

// ── The tab ──────────────────────────────────────────────────────────────────

/// The tab's surface on monitor `id`, where it is listed.
fn tab(shell: &mut Shell, id: OutputId) -> Option<SurfaceSpec> {
    specs(shell, id)
        .into_iter()
        .find(|s| s.name == "layout-tab")
}

/// The tab's frames on DP-1 at 60 Hz for `seconds`, for as long as it is
/// listed there.
fn play_tab(shell: &mut Shell, seconds: f32) {
    let start = Instant::now();
    for i in 0..=(seconds * 60.0) as u32 {
        let specs = specs(shell, DP1);
        let Some(si) = specs.iter().position(|s| s.name == "layout-tab") else {
            break;
        };
        let mut scene = Scene::new();
        let mut paint = Paint {
            scene: &mut scene,
            size: (specs[si].size.0 as f32, specs[si].size.1 as f32),
            scale: 1.0,
            time: start + Duration::from_secs_f32(i as f32 / 60.0),
        };
        shell.draw(DP1, SurfaceId(si), &mut paint);
    }
}

/// From the bar's edge, under the picture, on the top layer under the
/// cards, taking no pointer, and drawn on the CPU; on DP-1 alone, whose
/// workspace has columns out of view.
#[test]
fn columns_out_of_view_bring_the_tab_out_under_the_widget() {
    let mut shell = tiling(&layout_and(""), 2, &FOUR);
    let s = tab(&mut shell, DP1).unwrap();
    assert_eq!((s.layer, s.input, s.gpu), (Layer::Top, false, false));
    assert_eq!((s.exclusive, s.margin.0), (-1, 44));
    let at = widget_on_bar(&mut shell, "layout");
    let middle = s.margin.3 as f32 + s.size.0 as f32 / 2.0;
    assert!((middle - at.0).abs() <= 1.0, "{middle} under {at:?}");
    assert_eq!(tab(&mut shell, DP3), None);
}

#[test]
fn with_every_column_in_view_the_tab_goes_back_and_its_surface_goes() {
    let mut shell = tiling(&layout_and(""), 2, &FOUR);
    play_tab(&mut shell, 1.0);
    read(&mut shell, 2, TILES, &SIDE_BY_SIDE);
    assert!(tab(&mut shell, DP1).is_some(), "on its way back in");
    play_tab(&mut shell, 1.5);
    assert!(shell.tabs.is_empty());
    assert!(shell.to_reshape());
    assert_eq!(tab(&mut shell, DP1), None);
}

#[test]
fn switching_to_another_layout_takes_the_tab_in() {
    let mut shell = tiling(&layout_and(""), 2, &FOUR);
    play_tab(&mut shell, 1.0);
    read(&mut shell, 1, TILES, &FOUR);
    play_tab(&mut shell, 1.5);
    assert!(shell.tabs.is_empty());
}

/// Out before the game mode turned on, it takes the game mode's motion
/// with the turn: with tonish's animations off, as shipped, it is back in
/// at once.
#[test]
fn the_tab_goes_back_at_once_once_the_game_mode_turns_on() {
    let mut shell = tiling(&layout_and(""), 2, &FOUR);
    play_tab(&mut shell, 1.0);
    shell.message("gamemode on");
    read(&mut shell, 2, TILES, &SIDE_BY_SIDE);
    assert!(shell.tabs[&DP1].gone());
}

#[test]
fn with_columns_off_there_is_no_tab() {
    let mut shell = tiling(&layout_and("layout = { columns = false }"), 2, &FOUR);
    assert!(shell.tabs.is_empty());
    assert_eq!(tab(&mut shell, DP1), None);
}

/// Neither on a bar that never held the widget, nor on one that lets it go,
/// where the tab has no bar to go back into, and goes at once.
#[test]
fn a_bar_without_the_widget_has_no_tab() {
    let mut shell = tiling(&clock_and(""), 2, &FOUR);
    assert!(shell.tabs.is_empty());
    assert_eq!(tab(&mut shell, DP1), None);
    hyprland(2, TILES, &FOUR);
    let saved = Saved::new("layout-tab", &layout_and(""));
    let mut shell = saved.shell();
    shell.to_redraw();
    assert!(tab(&mut shell, DP1).is_some());
    assert!(saved.save(&mut shell, &clock_and("")));
    assert!(shell.tabs.is_empty());
    assert_eq!(tab(&mut shell, DP1), None);
}

/// At once, without an animation.
#[test]
fn a_column_more_lengthens_the_tab_s_surface() {
    let mut shell = tiling(&layout_and(""), 2, &FOUR);
    let four = tab(&mut shell, DP1).unwrap().size.0;
    read(&mut shell, 2, TILES, &[-1920.0, -960.0, 0.0, 960.0, 1920.0]);
    assert!(shell.to_reshape());
    let five = tab(&mut shell, DP1).unwrap().size.0;
    assert!(five > four, "{four} to {five}");
}

/// On the command line, as its message refuses without Hyprland.
#[test]
fn layout_is_crossed_without_hyprland_and_not_with_it() {
    let crossed = crate::shell::layout::barred;
    let why = "Hyprland isn't running".to_owned();
    assert_eq!(crossed(), Some(("layout".to_owned(), why)));
    hyprland::stand_in(Desktop::sample());
    assert_eq!(crossed(), None);
}
