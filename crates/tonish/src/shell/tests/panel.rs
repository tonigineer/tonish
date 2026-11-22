use engine::Layer;

use super::*;
use crate::hang::Edges;
use crate::panel::{Anchor, Component, Orientation, Panel};
use crate::testing::with_pen;

/// The bar the settings `bar = { ... }` give a monitor 1920 wide.
fn panel_from(bar: &str) -> Panel {
    let mut shell = shell_on_dp1(&format!("return {{ bar = {{ thickness = 44, {bar} }} }}"));
    let monitor = shell.monitors.remove(&OutputId(1)).unwrap();
    monitor.screen.panels.into_iter().next().unwrap()
}

/// Against the monitor's edges, a line would only show as a stripe
/// along them: a bar that spans its edge and touches it has one on its
/// inner side alone, along or down the monitor.
#[test]
fn a_bar_against_the_monitor_s_edges_has_no_line_along_them() {
    let bars = [
        (
            "Horizontal",
            (1920, 40),
            [(0, 20), (960, 0), (1919, 20)],
            (960, 39),
        ),
        (
            "Vertical",
            (40, 1080),
            [(20, 0), (0, 540), (20, 1079)],
            (39, 540),
        ),
    ];
    for (orientation, (w, h), edges, inner) in bars {
        let text = format!(
            "return {{ border = 1, frame = {{ width = 0, inverse_radius = 0 }}, \
             bar = {{ orientation = Orientation.{orientation}, thickness = 40, \
             length = 0, gap = 0, radius = 0 }} }}"
        );
        let mut shell = shell_on_dp1(&text);
        let scene = paint(&mut shell, bar());
        let picture = renderer::snapshot::Picture::paint((w as f32, h as f32), 1.0, &scene.shapes);
        let at = |(x, y): (usize, usize)| &picture.px[(y * w + x) * 4..][..4];
        let fill = at((w / 2, h / 2));
        for edge in edges {
            assert_eq!(at(edge), fill, "{orientation} at {edge:?}");
        }
        assert_ne!(at(inner), fill, "{orientation}: no line on its inner side");
    }
}

#[test]
fn a_bar_is_never_shorter_than_a_twentieth_of_its_edge() {
    assert_eq!(panel_from("length = 10").length, Some(96.0));
    let tall = "length = 10, orientation = Orientation.Vertical";
    assert_eq!(panel_from(tall).length, Some(54.0));
    assert_eq!(panel_from("length = 200").length, Some(200.0));
}

/// At a scale of 1.35, a monitor 1920 wide is 1422.2222… long along the
/// bar, which the settings panel's changes wrote as 1422.222.
#[test]
fn a_bar_within_half_a_pixel_of_its_edge_spans_it() {
    let length = |length: &str| {
        let mut shell = shell_on_dp1(&format!(
            "return {{ scale = 1.35, bar = {{ length = {length} }} }}"
        ));
        let monitor = shell.monitors.remove(&OutputId(1)).unwrap();
        monitor.screen.panels[0].length
    };
    assert_eq!(length("1422.222"), None);
    assert_eq!(length("1421.8"), None);
    assert_eq!(length("1421.2"), Some(1421.2));
}

#[test]
fn a_shorter_panel_sits_in_the_middle_of_its_edge_and_keeps_its_room() {
    let spec = panel_from("length = 600").surface((1920.0, 1080.0));
    assert_eq!(spec.anchor, engine::Anchor::TOP);
    assert_eq!((spec.size, spec.exclusive), ((600, 44), 44));
}

#[test]
fn a_gap_is_a_margin_on_the_panels_edge() {
    let spec = panel_from("gap = 8").surface((1920.0, 1080.0));
    assert_eq!((spec.margin, spec.exclusive), ((8, 0, 0, 0), 44));
}

#[test]
fn a_shorter_panel_on_its_edge_makes_room_for_its_concave_corners() {
    let hanging = panel_from("length = 600, radius = 12, inverse_radius = 12");
    assert!(hanging.hangs());
    assert_eq!(hanging.surface((1920.0, 1080.0)).size, (624, 44));
    let mut scene = Scene::new();
    with_pen(|pen| hanging.draw(&mut scene, (624.0, 44.0), pen));
    let fillets = scene
        .shapes
        .iter()
        .filter(|s| s.sdf().is_some_and(|f| f.cut_radius > 0.0));
    assert_eq!(fillets.count(), 2);
}

#[test]
fn a_panel_off_its_edge_or_spanning_it_has_no_concave_corners() {
    for text in [
        "length = 600, inverse_radius = 12, gap = 8",
        "inverse_radius = 12",
        "length = 600, radius = 12",
    ] {
        let panel = panel_from(text);
        assert!(!panel.hangs(), "{text}");
        let mut scene = Scene::new();
        with_pen(|pen| panel.draw(&mut scene, (600.0, 44.0), pen));
        let cut = scene
            .shapes
            .iter()
            .any(|s| s.sdf().is_some_and(|f| f.cut_radius > 0.0));
        assert!(!cut, "{text}");
    }
}

#[test]
fn the_radius_is_at_most_half_the_thickness() {
    assert_eq!(panel_from("radius = 100").edges.radii, [22.0; 4]);
}

#[test]
fn by_default_a_panel_lies_along_the_top_keeping_its_room() {
    let mut shell = Shell::default();
    let specs = shell.surfaces(&output(1, "DP-1"));
    let top = &specs[0];
    assert_eq!(
        top.anchor,
        engine::Anchor::TOP | engine::Anchor::LEFT | engine::Anchor::RIGHT
    );
    assert_eq!((top.size, top.exclusive), ((0, 44), 44));
    assert_eq!(top.layer, Layer::Top);
}

#[test]
fn a_panel_in_the_middle_fits_its_components() {
    let panel = Panel {
        anchor: Anchor::Center,
        orientation: Orientation::Horizontal,
        thickness: 32.0,
        length: None,
        gap: 0.0,
        edges: Edges {
            radii: [0.0; 4],
            inverse_radius: 0.0,
            border: 0.0,
        },
        components: vec![Component::Spacer(32.0), Component::Spacer(32.0)],
        parts: Vec::new(),
        capsule: None,
        capsuled: vec![false, false],
        frame: None,
    };
    let spec = panel.surface((1920.0, 1080.0));
    // 84 is 8 + 32 + 4 + 32 + 8: both ends, two spacers and the gap between them.
    assert_eq!(spec.anchor, engine::Anchor::empty());
    assert_eq!((spec.size, spec.exclusive), ((84, 32), 0));
}

#[test]
fn each_monitor_gets_the_settings_its_run_returns() {
    let mut shell = Shell::new(
        r#"return {
            bar = {
                length = monitor.width - 600,
                orientation = if monitor.name == "HDMI-A-1" then "vertical" else "horizontal",
            },
        }"#
        .into(),
    );
    let dp1 = shell.surfaces(&output(1, "DP-1"));
    assert_eq!(
        (dp1[0].anchor, dp1[0].size),
        (engine::Anchor::TOP, (1320, 44))
    );
    let wide = Output {
        size: (2560.0, 1440.0),
        ..output(2, "HDMI-A-1")
    };
    let hdmi = shell.surfaces(&wide);
    // Down the side, 1960 is longer than the monitor is high: it spans
    // it, from top to bottom.
    let (t, b, l) = (
        engine::Anchor::TOP,
        engine::Anchor::BOTTOM,
        engine::Anchor::LEFT,
    );
    assert_eq!((hdmi[0].anchor, hdmi[0].size), (t | b | l, (44, 0)));
}

#[test]
fn a_monitor_the_settings_fail_for_gets_the_defaults() {
    let mut shell = Shell::new(
        r#"if monitor.name == "HDMI-A-1" then error("not here") end
        return { bar = { thickness = 30 } }"#
            .into(),
    );
    assert_eq!(shell.surfaces(&output(1, "DP-1"))[0].size, (0, 30));
    assert_eq!(shell.surfaces(&output(2, "HDMI-A-1"))[0].size, (0, 44));
}

/// On a bar too thin for them, or down a side, where text lies across it,
/// every widget shrinks to fit across it, and keeps to its own length
/// along it.
#[test]
fn every_widget_fits_across_a_thin_bar_and_one_down_a_side() {
    for (orientation, thickness) in [
        (Orientation::Horizontal, 16.0),
        (Orientation::Vertical, 28.0),
    ] {
        let text = format!(
            "return {{ bar = {{ orientation = Orientation.{orientation:?}, thickness = {thickness} }}, \
             widgets = {{ left = {{ \"os\" }}, right = {{ \"net\", \"switch\", \"clock\" }} }}, \
             switch = {{ command = \"true\" }}, net = {{ ping = false }} }}"
        );
        let mut shell = shell_on_dp1(&text);
        let m = shell.monitors.remove(&OutputId(1)).unwrap();
        let p = m.screen.panels.into_iter().next().unwrap();
        let size = p.size(m.output.size);
        assert_eq!(p.components.len(), 4);
        for (k, c) in p.components.iter().enumerate() {
            let (x, y) = p.middle(k, size);
            let mut scene = Scene::new();
            with_pen(|pen| c.draw(&mut scene, renderer::Point::new(x, y), pen));
            // The columns sliding in and out reach a column's step past it.
            let (along, across) = (c.length() / 2.0 + 3.0, thickness / 2.0 + 0.5);
            for s in &scene.shapes {
                let [a, b] = s.bounds();
                let (a_along, b_along, a_across, b_across, mid_along, mid_across) =
                    match orientation {
                        Orientation::Horizontal => (a.x, b.x, a.y, b.y, x, y),
                        Orientation::Vertical => (a.y, b.y, a.x, b.x, y, x),
                    };
                assert!(
                    a_across >= mid_across - across && b_across <= mid_across + across,
                    "{orientation:?}: component {k} across: {a:?} {b:?}"
                );
                assert!(
                    a_along >= mid_along - along && b_along <= mid_along + along,
                    "{orientation:?}: component {k} along: {a:?} {b:?}"
                );
            }
        }
    }
}

/// The bar with the OS at its start and the clock at its end, with
/// `more` in its settings, and the size of the monitor it is on.
fn os_and_clock(more: &str) -> (Panel, (f32, f32)) {
    let mut shell = shell_on_dp1(&format!(
        "return {{ bar = {{ thickness = 44 }}, widgets = {{ left = {{ \"os\" }}, \
         right = {{ \"clock\" }}, capsule = {{ padding = 6, border = 0 }} }}{more} }}"
    ));
    let m = shell.monitors.remove(&OutputId(1)).unwrap();
    (m.screen.panels.into_iter().next().unwrap(), m.output.size)
}

#[test]
fn a_widget_s_own_capsule_rounds_it_alone_and_the_general_one_every_widget() {
    assert_eq!(os_and_clock("").0.capsuled, [false, false]);
    let own = os_and_clock(", clock = { capsule = true }").0;
    assert_eq!(own.capsuled, [false, true]);
    let every = os_and_clock(", widgets = { capsule = { show = true } }").0;
    assert_eq!(every.capsuled, [true, true]);
}

/// A capsule's padding is on every side of its widget, which keeps its
/// size inside it.
#[test]
fn a_capsule_pads_its_widget_all_round_and_leaves_it_its_size() {
    let plain = os_and_clock("").0;
    let (own, monitor) = os_and_clock(", clock = { capsule = true }");
    let clock = &own.components[1];
    assert_eq!(clock.length(), plain.components[1].length());
    let mut scene = Scene::new();
    let ink = with_pen(|pen| {
        let size = own.size(monitor);
        own.draw_contents(&mut scene, size, renderer::Point::new(0.0, 0.0), pen);
        pen.theme.on_surface.alpha(0.06)
    });
    let capsule = (scene.shapes.iter()).find(|s| s.color() == ink).unwrap();
    let [a, b] = capsule.bounds();
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(near(b.x - a.x, clock.length() + 2.0 * 6.0));
    assert!(near(b.y - a.y, clock.across() + 2.0 * 6.0));
}

/// Two spacers take twice the room of one, before the widget after them,
/// and no capsule even where every widget has one.
#[test]
fn spacers_each_take_the_same_room_and_no_capsule() {
    let at = |spacers: &str| {
        let mut shell = shell_on_dp1(&format!(
            "return {{ widgets = {{ left = {{ \"os\", {spacers} \"clock\" }}, right = {{}}, \
             capsule = {{ show = true }} }}, spacer = {{ width = 30 }} }}"
        ));
        let m = shell.monitors.remove(&OutputId(1)).unwrap();
        let p = m.screen.panels.into_iter().next().unwrap();
        let size = p.size(m.output.size);
        let clock = p.components.len() - 1;
        (p.middle(clock, size).0, p.capsuled)
    };
    let (none, _) = at("");
    let (one, _) = at("\"spacer\",");
    let (two, capsuled) = at("\"spacer\", \"spacer\",");
    assert!(one - none > 30.0, "{none} {one}");
    assert!(
        ((two - one) - (one - none)).abs() < 0.01,
        "{none} {one} {two}"
    );
    assert_eq!(capsuled, [true, false, false, true]);
}
