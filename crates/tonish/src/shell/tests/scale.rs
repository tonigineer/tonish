use super::*;

#[test]
fn at_a_scale_the_shell_lays_out_a_smaller_monitor_which_the_engine_zooms() {
    let mut shell = shell_on_dp1("return { scale = 1.5 }");
    assert_eq!(shell.zoom(OutputId(1)), 1.5);
    assert_eq!(shell.monitor(OutputId(1)).unwrap().size(), (1280.0, 720.0));
    let panel = &shell.surfaces(&output(1, "DP-1"))[0];
    assert_eq!((panel.size, panel.exclusive), ((0, 44), 44));
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    assert_eq!(shell.popup().unwrap().size, (1280, 720));
}

#[test]
fn at_a_scale_that_leaves_the_monitor_a_fraction_the_frame_reaches_its_edges() {
    let mut shell = shell_on_dp1("return { scale = 1.1, frame = { width = 8 } }");
    let specs = shell.surfaces(&output(1, "DP-1"));
    let tiles = specs.iter().filter(|s| s.name == "frame");
    let right = tiles.clone().map(|s| s.margin.3 + s.size.0 as i32).max();
    let bottom = tiles.map(|s| s.margin.0 + s.size.1 as i32).max();
    // 1920 / 1.1 and 1080 / 1.1 rounded, which the engine's zoom of 1.1
    // takes to 1920 and 1080 again: cut short, the bottom would be 981,
    // and the frame would stop at 1079.
    assert_eq!((right, bottom), (Some(1745), Some(982)));
    // Up, so that it covers the last row too.
    let (on, at) = (panel_on(&mut shell), clock(&mut shell));
    shell.pressed(on, at, Button::Left);
    assert_eq!(shell.popup().unwrap().size, (1746, 982));
}

#[test]
fn a_new_scale_asks_for_the_surfaces_again_at_their_new_zoom() {
    let saved = Saved::new("scale", "return {}");
    let mut shell = saved.shell();
    assert_eq!(shell.zoom(OutputId(1)), 1.0);
    assert!(saved.save(&mut shell, "return { scale = 2 }"));
    assert_eq!(shell.zoom(OutputId(1)), 2.0);
    assert_eq!(shell.monitor(OutputId(1)).unwrap().size(), (960.0, 540.0));
}

#[test]
fn a_card_hung_again_at_a_new_scale_gets_a_popup_of_the_new_size() {
    let saved = Saved::new("rehung", &clock_and(""));
    let mut shell = saved.shell();
    let (on, at) = (panel_on(&mut shell), clock(&mut shell));
    shell.pressed(on, at, Button::Left);
    play(&mut shell, 1.5);
    assert_eq!(shell.popup().unwrap().size, (1920, 1080));
    assert!(saved.save(&mut shell, &clock_and("scale = 2")));
    assert!(shell.popup.as_ref().is_some_and(|p| !p.closing()));
    assert_eq!(shell.popup().unwrap().size, (960, 540));
}

/// The clock's panel, open on a monitor that grows: the same card, open
/// where it hung, as after a change of the settings, with a popup over the
/// monitor's new size.
#[test]
fn a_monitor_that_grows_hangs_its_open_card_again() {
    let mut shell = panel_opened();
    let id = shell.popup.as_ref().unwrap().id();
    let before = card_rect(&shell);
    let grown = engine::Output {
        size: (2560.0, 1440.0),
        ..output(1, "DP-1")
    };
    shell.surfaces(&grown);
    assert_eq!(shell.popup().unwrap().size, (2560, 1440));
    play(&mut shell, 1.5);
    let p = shell.popup.as_ref().unwrap();
    assert!(p.id() == id && !p.closing());
    assert_eq!(card_rect(&shell), before);
}

/// The clock's panel opening on DP-1 while DP-2 grows goes on opening as it
/// would have, step for step.
#[test]
fn a_monitor_that_changes_keeps_the_cards_on_others_as_they_are() {
    let opening = |grows: bool| {
        let mut shell = panel_opening();
        shell.surfaces(&output(2, "DP-2"));
        let steps = |shell: &mut Shell, frames: usize| {
            let p = shell.popup.as_mut().unwrap();
            (0..frames)
                .map(|_| {
                    p.step(1.0 / 60.0);
                    p.rect()
                })
                .collect::<Vec<_>>()
        };
        steps(&mut shell, 6);
        if grows {
            shell.surfaces(&engine::Output {
                size: (2560.0, 1440.0),
                ..output(2, "DP-2")
            });
        }
        steps(&mut shell, 30)
    };
    assert_eq!(opening(true), opening(false));
}

/// The engine rounds a surface's edges to whole logical pixels at the zoom,
/// so a card hangs from the bar's edge as it shows: at 1.25 a bar 45 thick
/// ends at 56 rather than 56.25, 44.8 in tonish's pixels, which an edge
/// unrounded would leave a seam of half a physical pixel before.
#[test]
fn a_card_meets_the_bar_where_its_edge_shows_at_a_fractional_scale() {
    for (side, text) in [
        (
            "left",
            "bar = { orientation = Orientation.Vertical, thickness = 45 },
            panel = { opens = Opens.Widget }",
        ),
        ("top", "bar = { thickness = 45 }"),
    ] {
        for scale in [1.25f32, 1.35] {
            let source = format!("return {{ scale = {scale}, {text} }}");
            let mut shell = panel_opening_on(&source);
            play(&mut shell, 1.5);
            let [p0, _] = shell.popup.as_ref().unwrap().rect();
            let edge = if side == "left" { p0.x } else { p0.y };
            let shows = (45.0 * scale).round() / scale;
            assert!(
                (edge - shows).abs() < 1e-3,
                "{side} at {scale}: {edge}, not {shows}"
            );
        }
    }
}

/// At a `scale`, the bar's line ends where its surface lands, up to half a
/// logical pixel from where tonish drew it, and a card's fill reaches back
/// over the line by that much more, to the whole logical pixel the line
/// starts in. At 1.25, a bar 22 thick with a line of 4 lands its edge on 33
/// logical pixels and draws its line from 27.5, and with an overlap of the
/// line alone, a row of it ran across every card; at 1.4, with a line of 3,
/// the line starts inside a logical pixel, which showed a blend of the two.
#[test]
fn the_bar_s_line_runs_into_a_card_at_any_scale() {
    for (scale, border) in [(1.25f32, 4.0f32), (1.25, 2.0), (1.4, 3.0), (1.75, 2.0)] {
        let source = clock_and(&format!(
            r##"scale = {scale}, border = {border}, border_color = "#ffc40b",
            bar = {{ thickness = 22 }}"##
        ));
        let mut shell = panel_opening_on(&source);
        play(&mut shell, 1.5);
        let [p0, p1] = shell.popup.as_ref().unwrap().rect();
        let names = ["panel", "popup"];
        let shown = shown_down(&mut shell, scale, &names, (p0.x + p1.x) / 2.0);
        let rows = (22.0, p0.y + 4.0);
        let fill = shell.theme.surface;
        let alone = fill_alone(&shown, rows, 2.0 * scale, fill);
        assert_eq!(alone, Ok(()), "at {scale} with a border of {border}");
    }
}

/// On a monitor at 1.25, where the compositor places a surface, and the
/// engine its box inside it, each on a whole physical pixel, the bar's box
/// shows from a whole physical pixel too, less than one of tonish's from
/// where tonish lays it out, wherever its gap and its length put it.
#[test]
fn a_bar_s_box_shows_on_a_whole_physical_pixel_at_a_fractional_scale() {
    let monitor = Output {
        mode: Some(((2400, 1350), 60_000)),
        scale: 2,
        ..output(1, "DP-1")
    };
    for (gap, length) in [(9, 601), (4, 600), (0, 333)] {
        let source = clock_and(&format!("bar = {{ gap = {gap}, length = {length} }}"));
        let mut shell = Shell::new(source);
        let names = shell.surfaces(&monitor);
        let surface = SurfaceId(names.iter().position(|s| s.name == "panel").unwrap());
        let m = &shell.monitors[&DP1];
        assert_eq!(m.own_scale(), 1.25);
        let panel = m.panel(surface).unwrap();
        let [laid, _] = panel.rect(m.size());
        let [at, end] = m.shows(panel);
        for (shows, laid) in [(at.x, laid.x), (at.y, laid.y)] {
            let physical = shows * 1.25;
            assert!(
                (physical - physical.round()).abs() < 1e-3,
                "{gap} {length}: {shows} from {laid}"
            );
            assert!(
                (shows - laid).abs() < 1.0,
                "{gap} {length}: {shows} from {laid}"
            );
        }
        assert!((end.x - at.x - length as f32).abs() < 1e-3);
    }
}
