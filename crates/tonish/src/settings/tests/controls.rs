//! The controls on the rows, and what a press on each sets.

use super::*;

#[test]
fn a_toggle_and_a_choice_change_their_setting_at_a_press() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "widgets.capsule.show");
    let on = Response::Change(vec![("widgets.capsule.show", Value::Bool(true))]);
    assert_eq!(press(&mut s, at, &config), on);
    let at = control(&mut s, "bar.orientation");
    let vertical = Response::Change(vec![("bar.orientation", Value::Text("vertical".into()))]);
    assert_eq!(press(&mut s, at, &config), vertical);
}

#[test]
fn a_slider_shows_its_value_while_held_and_sets_it_let_go() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "bar.thickness");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    // Half way along, from 10 to 40, and then to the end.
    assert_eq!(s.held.map(|(_, _, v)| v), Some(25.0));
    assert!(s.drag((at.0 + 500.0, at.1 + 40.0), card()));
    let thickest = Response::Change(vec![("bar.thickness", Value::Number(40.0))]);
    assert_eq!(s.release(&config), thickest);
    assert!(!s.holding());
}

#[test]
fn a_picker_opens_over_the_page_and_a_look_in_it_is_picked() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "controls");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert_eq!(s.picking, Some(Kind::Family));
    // The second look, Bold, for all three.
    let [p0, _] = card();
    let bold = middle(look_rect(s.sheet(size()), 1));
    let Response::Change(changes) = press(&mut s, bold, &config) else {
        panic!("no change");
    };
    let paths: Vec<_> = changes.iter().map(|(p, _)| *p).collect();
    assert_eq!(
        paths,
        ["controls.slider", "controls.toggle", "controls.choice"]
    );
    assert!(
        changes
            .iter()
            .all(|(_, v)| *v == Value::Text("bold".into()))
    );
    assert_eq!(s.picking, None);
    // Open again, a press beside the picker closes it.
    press(&mut s, at, &config);
    let beside = (p0.x + 30.0, p0.y + 300.0);
    assert_eq!(press(&mut s, beside, &config), Response::Redraw);
    assert_eq!(s.picking, None);
}

#[test]
fn the_pointer_lights_what_it_is_on_and_only_a_change_needs_a_frame() {
    let mut s = Settings::default();
    let at = control(&mut s, "widgets.capsule.show");
    assert!(s.hover(Some(at), card(), &none()));
    assert!(!s.hover(Some((at.0 + 1.0, at.1)), card(), &none()));
    assert!(s.pressable(at, card(), &none()));
    assert!(s.hover(None, card(), &none()));
}

#[test]
fn every_look_fits_in_the_picker() {
    for full in [false, true] {
        let mut s = Settings {
            full,
            picking: Some(Kind::Family),
            ..Settings::default()
        };
        let card = if full { SCREEN } else { size() };
        scroll_to(&mut s, card, 4);
        let sheet @ [s0, s1] = s.sheet(card);
        for i in 0..Look::ALL.len() {
            let [a, b] = look_rect(sheet, i);
            assert!(
                a.x >= s0.x && b.x <= s1.x && a.y >= s0.y && b.y <= s1.y,
                "{i}"
            );
            assert!(b.y - a.y >= 42.0 && b.x - a.x >= 110.0, "{a:?} {b:?}");
        }
    }
}

#[test]
fn values_show_on_their_step_with_their_unit() {
    let s = Slider {
        min: 0.0,
        max: 3000.0,
        step: 10.0,
        unit: "px",
        zero: Some("Full"),
        fills: true,
        corners: None,
    };
    assert_eq!(
        (s.show(0.0), s.show(1540.0)),
        ("Full".into(), "1540 px".into())
    );
    assert_eq!(s.at(52.0, (0.0, 100.0)), 1560.0);
    let pull = Slider {
        min: 0.0,
        max: 0.9,
        step: 0.05,
        unit: "",
        zero: None,
        fills: false,
        corners: None,
    };
    assert_eq!(pull.show(0.35), "0.35");
}

#[test]
fn the_length_ends_at_the_monitor_s_length_along_the_bar() {
    let Control::Slider(length) = row("bar.length").control else {
        panic!("not the length");
    };
    let wide = length.on((1920.0, 1080.0), Orientation::Horizontal);
    let tall = length.on((1920.0, 1080.0), Orientation::Vertical);
    assert_eq!((wide.max, tall.max), (1920.0, 1080.0));
    assert_eq!(
        (wide.show(1920.0), wide.show(1000.0)),
        ("Full".into(), "1000 px".into())
    );
    // From the shortest a bar gets, a twentieth, then on steps of 10.
    assert_eq!((wide.min, tall.min), (96.0, 54.0));
    assert_eq!(
        (wide.at(0.0, (0.0, 100.0)), wide.at(0.2, (0.0, 100.0))),
        (96.0, 100.0)
    );
    assert_eq!(wide.show(10.0), "96 px");
    // 0, which fills the monitor, at the end where the monitor is full.
    assert_eq!((wide.share(0.0), wide.show(0.0)), (1.0, "Full".into()));
    // At scale 2, a monitor of 2560 physical pixels has 1280 logical.
    assert_eq!(
        length.on((1280.0, 720.0), Orientation::Horizontal).max,
        1280.0
    );
}

#[test]
fn a_corner_before_the_radius_rounds_or_squares_it_and_the_slider_sets_the_round_ones() {
    let mut s = Settings::default();
    let mut config = Config::default();
    config.bar.radius = [0.0, 0.0, 10.0, 10.0];
    control(&mut s, "bar.radius");
    let p = s.placed(size(), "bar.radius").unwrap();
    let [p0, _] = card();
    let corner = |i: usize| {
        let [a, b] = corner_rect(&p, i);
        (p0.x + (a.x + b.x) / 2.0, p0.y + (a.y + b.y) / 2.0)
    };
    let corners = |radii: [f32; 4]| {
        let paths = [
            "bar.radius.top_left",
            "bar.radius.top_right",
            "bar.radius.bottom_right",
            "bar.radius.bottom_left",
        ];
        let change = paths.into_iter().zip(radii);
        Response::Change(change.map(|(p, r)| (p, Value::Number(r))).collect())
    };
    // A square one takes the radius the round ones have, and a round one
    // goes square.
    let rounded = press(&mut s, corner(0), &config);
    assert_eq!(rounded, corners([10.0, 0.0, 10.0, 10.0]));
    let squared = press(&mut s, corner(3), &config);
    assert_eq!(squared, corners([0.0, 0.0, 10.0, 0.0]));
    // With every corner square, a picked one gets a radius of its own.
    config.bar.radius = [0.0; 4];
    let first = press(&mut s, corner(1), &config);
    assert_eq!(first, corners([0.0, CORNER, 0.0, 0.0]));
    // The slider sets the round ones alone, and with none round, all.
    config.bar.radius = [0.0, 0.0, 10.0, 10.0];
    let (x0, x1) = p.track;
    let end = (p0.x + x1 + 4.0, p0.y + p.middle);
    s.press(
        (p0.x + (x0 + x1) / 2.0, end.1),
        card(),
        &config,
        SCREEN,
        &none(),
    );
    s.drag(end, card());
    assert_eq!(s.release(&config), corners([0.0, 0.0, 40.0, 40.0]));
    config.bar.radius = [0.0; 4];
    press(&mut s, end, &config);
    assert_eq!(s.release(&config), corners([40.0; 4]));
}

#[test]
fn a_preset_sets_every_spring_at_once_and_its_dot_drops_them_all() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "animation");
    // The second preset, which the default settings are not.
    let Response::Change(change) = press(&mut s, at, &config) else {
        panic!("no change");
    };
    assert_eq!(change, presets::changes(&presets::PRESETS[1].animation));
    assert!(!change.iter().any(|(path, _)| *path == "animation.max_fps"));
    // The default preset is lit for the shipped settings, and a press on
    // it changes nothing.
    let row = row("animation");
    assert_eq!((row.get)(&config), Value::Text("Default".into()));
    let mut odd = config.clone();
    odd.animation.wobble.amount = 0.7;
    assert_eq!((row.get)(&odd), Value::Text(CUSTOM.into()));
    // Its dot shows for any spring the panel set, and drops all of them,
    // but not the frames a second, which no preset sets.
    let mut changes = Changes::default();
    changes.set("animation.wobble.amount", Value::Number(2.0));
    let p = s.placed(size(), "animation").unwrap();
    let dot = middle(dot_rect(&p));
    let Response::Unset(paths) = s.press(dot, card(), &config, SCREEN, &changes) else {
        panic!("no unset");
    };
    assert_eq!(paths, presets::paths());
    assert!(paths.contains(&"animation.wobble.amount"));
    assert!(!paths.contains(&"animation.max_fps"));
}

#[test]
fn a_dot_before_a_changed_setting_drops_its_change() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "widgets.capsule.show");
    let p = s.placed(size(), "widgets.capsule.show").unwrap();
    let dot = middle(dot_rect(&p));
    // Only once the panel has changed it.
    assert_eq!(press(&mut s, dot, &config), Response::Nothing);
    assert!(s.pressable(dot, card(), &some()));
    assert_eq!(
        s.press(dot, card(), &config, SCREEN, &some()),
        Response::Unset(vec!["widgets.capsule.show"])
    );
    // The control itself still sets it.
    assert!(matches!(
        s.press(at, card(), &config, SCREEN, &some()),
        Response::Change(_)
    ));
}

#[test]
fn a_slider_shows_as_many_places_as_its_step_has() {
    let shown = |step: f32, unit: &'static str, v: f32| {
        Slider {
            min: 0.0,
            max: 100.0,
            step,
            unit,
            zero: None,
            fills: false,
            corners: None,
        }
        .show(v)
    };
    assert_eq!(shown(0.25, "s", 0.75), "0.75 s");
    assert_eq!(shown(0.25, "s", 2.0), "2.00 s");
    assert_eq!(shown(0.5, "px", 1.5), "1.5 px");
    assert_eq!(shown(1.0, "px", 12.0), "12 px");
    assert_eq!(shown(0.05, "", 1.25), "1.25");
}
