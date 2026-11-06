use super::*;

#[test]
fn at_a_scale_the_shell_lays_out_a_smaller_monitor_which_the_engine_zooms() {
    let mut shell = shell_on_dp1("return { scale = 1.5 }");
    assert_eq!(shell.zoom(OutputId(1)), 1.5);
    assert_eq!(shell.monitor(OutputId(1)).unwrap().size(), (1280.0, 720.0));
    let panel = &shell.surfaces(&output(1, "DP-1"))[0];
    assert_eq!((panel.size, panel.exclusive), ((0, 44), 44));
    shell.pressed(bar(), (400.0, 20.0), Button::Right);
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
    let on = panel_on(&mut shell);
    shell.pressed(on, (400.0, 20.0), Button::Right);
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

/// The settings filling the monitor fill it again at a new scale, at the
/// monitor's size in tonish's pixels now.
#[test]
fn settings_covering_the_monitor_cover_it_again_at_a_new_scale() {
    let saved = Saved::new("rescaled", "return {}");
    let mut shell = saved.shell();
    shell.pressed(bar(), (800.0, 20.0), Button::Right);
    play(&mut shell, 1.0);
    let (_, y0, x1, _) = card_rect(&shell);
    shell.pressed(On::Popup, (x1 - 56.0, y0 + 38.0), Button::Left);
    play(&mut shell, 1.0);
    assert_eq!(card_rect(&shell), (0.0, 0.0, 1920.0, 1080.0));
    assert!(saved.save(&mut shell, "return { scale = 1.5 }"));
    play(&mut shell, 1.5);
    assert_eq!(card_rect(&shell), (0.0, 0.0, 1280.0, 720.0));
}

/// The engine rounds a surface's edges to whole logical pixels at the zoom,
/// so a card hangs from the bar's edge as it shows: at 1.25 a bar 45 thick
/// ends at 56 rather than 56.25, 44.8 in tonish's pixels, which an edge
/// unrounded would leave a seam of half a physical pixel before.
#[test]
fn a_card_meets_the_bar_where_its_edge_shows_at_a_fractional_scale() {
    for (side, text, at) in [
        (
            "left",
            "bar = { orientation = Orientation.Vertical, thickness = 45 }",
            (20.0, 400.0),
        ),
        ("top", "bar = { thickness = 45 }", (600.0, 20.0)),
    ] {
        for scale in [1.25f32, 1.35] {
            let mut shell = shell_on_dp1(&format!("return {{ scale = {scale}, {text} }}"));
            shell.pressed(bar(), at, Button::Right);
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

/// The settings grow with the font, as a panel, and as the font changes.
#[test]
fn the_settings_card_grows_with_the_font() {
    let saved = Saved::new("font", "return { font = { size = 26 } }");
    let mut shell = saved.shell();
    shell.pressed(bar(), (960.0, 20.0), Button::Right);
    play(&mut shell, 1.5);
    let (x0, y0, x1, y1) = card_rect(&shell);
    assert_eq!((x1 - x0, y1 - y0), (1120.0, 800.0));
    assert!(saved.save(&mut shell, "return { font = { size = 13 } }"));
    play(&mut shell, 1.5);
    let (x0, y0, x1, y1) = card_rect(&shell);
    assert_eq!((x1 - x0, y1 - y0), (560.0, 400.0));
}
