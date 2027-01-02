use engine::Layer;

use super::*;
use crate::config::Paint;
use crate::hang::Edges;
use crate::panel::{Anchor, Component, Orientation, Panel, Thinning};
use crate::testing::with_pen;

/// The bar the settings `bar = { ... }` give a monitor 1920 wide.
fn panel_from(bar: &str) -> Panel {
    let mut shell = shell_on_dp1(&format!("return {{ bar = {{ thickness = 44, {bar} }} }}"));
    let monitor = shell.monitors.remove(&OutputId(1)).unwrap();
    monitor.screen.panels.into_iter().next().unwrap()
}

/// Against the monitor's edges, a line would only show as a stripe
/// along them: a bar that spans its edge and touches it has one on its
/// inner side alone, along or down the monitor, outside its thickness.
#[test]
fn a_bar_against_the_monitor_s_edges_has_no_line_along_them() {
    let bars = [
        (
            "Horizontal",
            (1920, 41),
            [(0, 20), (960, 0), (1919, 20), (960, 39)],
            (960, 40),
        ),
        (
            "Vertical",
            (41, 1080),
            [(20, 0), (0, 540), (20, 1079), (39, 540)],
            (40, 540),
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

/// A bar 44 thick with nothing on it, a line `border` wide round it, and
/// the bar's settings `more`: its surface on DP-1, and what it draws there.
fn lined(border: f32, more: &str) -> (SurfaceSpec, renderer::snapshot::Picture) {
    let mut shell = shell_on_dp1(&format!(
        "return {{ border = {border}, widgets = {{ left = {{}}, center = {{}}, right = {{}} }}, \
         bar = {{ thickness = 44, radius = 0, inverse_radius = 0, {more} }} }}"
    ));
    let spec = shell.surfaces(&output(1, "DP-1"))[0].clone();
    let size = match spec.size {
        (0, h) => (1920.0, h as f32),
        (w, h) => (w as f32, h as f32),
    };
    let scene = paint(&mut shell, bar());
    (
        spec,
        renderer::snapshot::Picture::paint(size, 1.0, &scene.shapes),
    )
}

/// Whether row `y` of `p`, at `x`, is the line's colour or the fill's.
fn line_at(p: &renderer::snapshot::Picture, (x, y): (usize, usize)) -> bool {
    let t = crate::theme::Theme::builtin();
    let px = crate::testing::at(&p.px, p.w as usize, (x, y));
    let opaque = |c: renderer::Rgba| [c.r, c.g, c.b, 255];
    assert!(
        px == opaque(t.outline) || px == opaque(t.surface),
        "{x}, {y}: {px:?}"
    );
    px == opaque(t.outline)
}

#[test]
fn the_bar_s_line_lies_outside_its_thickness() {
    let (spec, p) = lined(4.0, "");
    assert_eq!(spec.size, (0, 48));
    let lines: Vec<bool> = (0..48).map(|y| line_at(&p, (960, y))).collect();
    assert!(lines[..44].iter().all(|&l| !l), "{lines:?}");
    assert!(lines[44..].iter().all(|&l| l), "{lines:?}");
}

/// At a zoom that lands its surface's inner edge past its depth, as 22 at
/// 1.25 lands on 22.4, the engine hands the bar that deeper box, and the
/// fill reaches its end, or its line does where it has one, rather than
/// leave the rest bare. Half a pixel deeper, which is a whole row at a
/// scale of 2: `Picture::paint` truncates the rows, and 22.4 at 1.25 comes
/// out a row short in `f32`.
#[test]
fn a_bar_drawn_deeper_than_its_thickness_fills_to_its_line() {
    for border in [0.0f32, 1.0] {
        let mut shell = shell_on_dp1(&format!(
            "return {{ border = {border}, widgets = {{ left = {{}}, center = {{}}, right = {{}} }}, \
             bar = {{ thickness = 22, radius = 0, inverse_radius = 0 }} }}"
        ));
        let depth = 22.0 + border;
        assert_eq!(
            shell.surfaces(&output(1, "DP-1"))[0].size,
            (0, depth as u32)
        );
        let size = (1920.0, depth + 0.5);
        let mut scene = Scene::new();
        let mut paint = engine::Paint {
            scene: &mut scene,
            size,
            scale: 2.0,
            time: Instant::now(),
        };
        shell.draw(OutputId(1), SurfaceId(0), &mut paint);
        let p = renderer::snapshot::Picture::paint(size, 2.0, &scene.shapes);
        let rows = p.h as usize;
        assert_eq!(rows, 2 * depth as usize + 1);
        let lines: Vec<bool> = (0..rows).map(|y| line_at(&p, (960, y))).collect();
        let fill = rows - 2 * border as usize;
        let want: Vec<bool> = (0..rows).map(|y| y >= fill).collect();
        assert_eq!(lines, want, "with a line of {border}");
    }
}

#[test]
fn windows_keep_clear_of_the_bar_s_line() {
    let (spec, _) = lined(4.0, "");
    assert_eq!(spec.exclusive, 48);
    let (spec, _) = lined(4.0, "gap = 8");
    assert_eq!((spec.margin.0, spec.exclusive), (8, 52));
}

/// Off its edge, its back shows a line too, and `gap` runs from the
/// monitor's edge to that line's outside.
#[test]
fn with_a_gap_the_line_runs_all_round_the_bar_and_the_gap_to_its_outside() {
    let (spec, p) = lined(4.0, "gap = 8");
    assert_eq!((spec.size, spec.margin.0), ((0, 52), 8));
    let lines: Vec<bool> = (0..52).map(|y| line_at(&p, (960, y))).collect();
    let want: Vec<bool> = (0..52).map(|y| !(4..48).contains(&y)).collect();
    assert_eq!(lines, want);
}

#[test]
fn a_short_bar_s_line_runs_round_its_ends() {
    let (spec, p) = lined(4.0, "length = 600");
    assert_eq!(spec.size, (608, 48));
    let lines: Vec<bool> = (0..608).map(|x| line_at(&p, (x, 20))).collect();
    let want: Vec<bool> = (0..608).map(|x| !(4..604).contains(&x)).collect();
    assert_eq!(lines, want);
}

#[test]
fn the_bar_s_line_takes_the_border_colour() {
    let mut shell = shell_on_dp1(
        r##"return { border = 4, border_color = "#ffc40b", bar = { thickness = 44 } }"##,
    );
    let scene = paint(&mut shell, bar());
    let p = renderer::snapshot::Picture::paint((1920.0, 48.0), 1.0, &scene.shapes);
    let px = |y| crate::testing::at(&p.px, p.w as usize, (960, y));
    assert_eq!(px(46), [0xff, 0xc4, 0x0b, 255]);
    let t = &shell.theme;
    assert_eq!(px(42), [t.surface.r, t.surface.g, t.surface.b, 255]);
}

/// The user's own line of half a pixel: on whole pixels, the surface ends
/// where the line does, which shows on its last row. With the surface cut
/// off at the fill's edge, the line didn't show at all, and a card hung
/// from half a pixel past it.
#[test]
fn a_line_of_half_a_pixel_ends_the_bar_on_its_last_row() {
    let (spec, p) = lined(0.5, "");
    assert_eq!((spec.size, spec.exclusive), ((0, 44), 44));
    assert!(!line_at(&p, (960, 42)));
    let t = crate::theme::Theme::builtin();
    let last = crate::testing::at(&p.px, p.w as usize, (960, 43));
    let fill = [t.surface.r, t.surface.g, t.surface.b, 255];
    assert!(!crate::testing::near(last, fill, 4), "{last:?}");
    let mut shell = panel_opening_on(&clock_and("border = 0.5"));
    play(&mut shell, 1.0);
    assert_eq!(shell.popup.as_ref().unwrap().rect()[0].y, 44.0);
}

/// Their middle across is the fill's, whichever side of it the line is
/// on, and they are as large as without a line.
#[test]
fn the_widgets_have_the_bar_s_whole_thickness_whatever_its_border() {
    let bar = |border: f32, anchor: Anchor| {
        let source = format!("return {{ border = {border}, bar = {{ thickness = 44 }} }}");
        let mut shell = shell_on_dp1(&source);
        let monitor = shell.monitors.remove(&OutputId(1)).unwrap();
        let panel = monitor.screen.panels.into_iter().next().unwrap();
        Panel { anchor, ..panel }
    };
    for (anchor, from) in [(Anchor::Top, 0.0), (Anchor::Bottom, 4.0)] {
        let (plain, lined) = (bar(0.0, anchor), bar(4.0, anchor));
        let size = (1920.0, 48.0);
        for k in 0..plain.components.len() {
            assert_eq!(lined.middle(k, size).1, from + 22.0, "{anchor:?}, {k}");
            let across = |p: &Panel| p.components[k].across();
            assert_eq!(across(&lined), across(&plain), "{anchor:?}, {k}");
        }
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
            border_color: Paint::Scheme,
            glow: Config::default().border_glow,
            gradient: Config::default().border_gradient,
            pulse: crate::hang::Pulse::none(),
            reach: 0,
        },
        shadow: Config::default().shadow,
        components: vec![Component::Spacer(32.0), Component::Spacer(32.0)],
        parts: Vec::new(),
        capsule: None,
        capsuled: vec![false, false],
        looks: Vec::new(),
        frame: None,
        thinning: Thinning::default(),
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
fn a_monitor_that_changes_its_size_or_its_scale_gets_the_settings_of_a_new_run() {
    let mut shell = Shell::new(
        r#"return {
            bar = {
                length = monitor.width - 600,
                thickness = if monitor.scale == 2 then 30 else 50,
            },
        }"#
        .into(),
    );
    assert_eq!(shell.surfaces(&output(1, "DP-1"))[0].size, (1320, 50));
    let changed = Output {
        size: (2560.0, 1440.0),
        scale: 2,
        ..output(1, "DP-1")
    };
    assert_eq!(shell.surfaces(&changed)[0].size, (1960, 30));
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
             widgets = {{ left = {{ \"os\" }}, right = {{ \"net\", \"clock\" }} }}, \
             net = {{ ping = false }} }}"
        );
        let mut shell = shell_on_dp1(&text);
        let m = shell.monitors.remove(&OutputId(1)).unwrap();
        let p = m.screen.panels.into_iter().next().unwrap();
        let size = p.size(m.output.size);
        assert_eq!(p.components.len(), 3);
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

/// Each kind as wide as its own section says, grown by the zoom, and every
/// spacer of a kind as wide as the others.
#[test]
fn each_spacer_takes_its_own_width_on_the_bar() {
    let mut shell = shell_on_dp1(
        r#"return { widgets = { left = { "clock", "spacer", "spacer2", "spacer3", "spacer2" },
            right = {} }, spacer = { width = 5 }, spacer2 = { width = 20 },
            spacer3 = { width = 40 } }"#,
    );
    let m = shell.monitors.remove(&OutputId(1)).unwrap();
    let p = m.screen.panels.into_iter().next().unwrap();
    let lengths: Vec<_> = (p.components.iter())
        .filter_map(|c| match c {
            Component::Spacer(length) => Some(*length),
            _ => None,
        })
        .collect();
    assert_eq!(lengths, [5.0, 20.0, 40.0, 20.0]);
    let config = crate::config::Config {
        spacer2: crate::config::Spacer { width: 20.0 },
        ..Default::default()
    };
    let fit = crate::widgets::Fit {
        zoom: 1.5,
        ..crate::widgets::Fit::new(Orientation::Horizontal, 44.0)
    };
    let made = with_pen(|pen| crate::panel::component("spacer2", &config, fit, pen.fonts));
    assert!(
        matches!(made, Some(Component::Spacer(l)) if l == 30.0),
        "{made:?}"
    );
}

// ── The bar's shadow ─────────────────────────────────────────────────────────

/// The bar's surface on DP-1 under the settings `text`.
fn surface_of(text: &str) -> SurfaceSpec {
    shell_on_dp1(text).surfaces(&output(1, "DP-1"))[0].clone()
}

/// The bar the settings give a monitor 1920 wide, its shadow thrown
/// `direction` by `distance`, on its edge `anchor`.
fn thrown(bar: &str, anchor: Anchor, direction: f32, distance: f32) -> SurfaceSpec {
    let mut panel = panel_from(bar);
    panel.anchor = anchor;
    panel.shadow.direction = direction;
    panel.shadow.distance = distance;
    panel.surface((1920.0, 1080.0))
}

/// At the shipped settings, half its softness of 14 and its distance of 4
/// below a bar along the top, and nothing toward the edge it lies against
/// or at the ends of the edge it spans. Down the left, half its softness
/// to the right, and along the bottom, as much above, or as far again as
/// it is thrown up.
#[test]
fn a_bar_s_shadow_band_lies_toward_the_windows() {
    assert_eq!(surface_of(SHIPPED).shade, (0, 0, 11, 0));
    let left = surface_of("return { bar = { orientation = Orientation.Vertical } }");
    assert_eq!(left.shade, (0, 7, 0, 0));
    assert_eq!(thrown("", Anchor::Bottom, 0.0, 4.0).shade, (7, 0, 0, 0));
    assert_eq!(thrown("", Anchor::Bottom, 180.0, 4.0).shade, (11, 0, 0, 0));
}

/// Thrown to the right, the band at its left end is as wide as at its
/// right, so that the compositor still centres its box.
#[test]
fn a_short_bar_s_ends_get_the_same_band() {
    let spec = thrown("length = 600", Anchor::Top, 90.0, 4.0);
    assert_eq!((spec.size, spec.shade), ((600, 44), (0, 11, 7, 11)));
}

/// Thrown up by 8, it reaches 15 above the bar, as far as a gap of 20
/// leaves room for, and as far as a gap of 3 itself.
#[test]
fn a_bar_s_band_toward_its_edge_stays_within_its_gap() {
    for (gap, band) in [(3, 3), (20, 15), (0, 0)] {
        let spec = thrown(&format!("gap = {gap}"), Anchor::Top, 180.0, 8.0);
        assert_eq!((spec.margin.0, spec.shade.0), (gap, band), "{gap}");
    }
}

/// Whose tiles draw the bar's body, under the bar's surface, which its
/// shadow would fall over: against the frame's edge or inside it.
#[test]
fn a_bar_inside_a_frame_casts_no_shadow() {
    for bar in ["gap = 0", "gap = 8"] {
        let text = format!("return {{ frame = {{ width = 8 }}, bar = {{ {bar} }} }}");
        assert_eq!(surface_of(&text).shade, (0, 0, 0, 0), "{bar}");
    }
}

#[test]
fn no_band_at_strength_0() {
    for bar in ["", "length = 600, gap = 8"] {
        let text = format!("return {{ shadow = {{ strength = 0 }}, bar = {{ {bar} }} }}");
        assert_eq!(surface_of(&text).shade, (0, 0, 0, 0), "{bar}");
    }
}

/// Under the bar's body and on past its box, into the band below it,
/// fading out toward its end, 11 below.
#[test]
fn the_bar_draws_its_shadow_past_its_box() {
    let below = |text: &str| {
        let scene = paint(&mut shell_on_dp1(text), bar());
        let picture = renderer::snapshot::Picture::paint((1920.0, 60.0), 1.0, &scene.shapes);
        (44..56)
            .map(|y| crate::testing::at(&picture.px, 1920, (960, y))[3])
            .collect::<Vec<_>>()
    };
    let shaded = below(SHIPPED);
    assert!(shaded[0] > shaded[6] && shaded[6] > 0, "{shaded:?}");
    assert_eq!(shaded[11], 0, "{shaded:?}");
    let none = below("return { shadow = { strength = 0 } }");
    assert!(none.iter().all(|&a| a == 0), "{none:?}");
}
