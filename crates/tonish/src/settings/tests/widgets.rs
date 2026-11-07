//! The Bar page's widgets: chips that show a widget's settings at a click,
//! and filling the monitor, move between the bar's parts by dragging; and
//! the widgets' own settings.

use super::*;

/// The chip of widget `name` in part `part`, as row `p` lays them out.
fn chip_of(s: &Settings, p: &Placed, part: usize, name: &str) -> [Point; 2] {
    let i = s.parts[part].iter().position(|n| n == name).unwrap();
    s.chips(p, part)[i]
}

#[test]
fn a_click_on_a_chip_shows_its_widget_s_settings_and_another_hides_them() {
    let config = Config::default();
    let mut s = Settings::default();
    let p = show(&mut s, "widgets.right");
    s.take_parts(&config);
    let clock = middle(chip_of(&s, &p, 2, "clock"));
    assert_eq!(press(&mut s, clock, &config), Response::Redraw);
    assert_eq!(s.selected.as_deref(), Some("clock"));
    assert!(s.rows(size()).iter().any(|p| p.row.path == "clock.format"));
    assert_eq!(press(&mut s, clock, &config), Response::Redraw);
    assert_eq!(s.selected, None);
    assert!(!s.rows(size()).iter().any(|p| p.row.path == "clock.format"));
}

/// The middle of `[a, b]` on a card that fills the monitor.
fn amid([a, b]: [Point; 2]) -> (f32, f32) {
    ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// The settings filling the monitor on the Bar page, scrolled to the strip,
/// with the shipped settings' parts, and the strip's row.
fn strip(config: &Config) -> (Settings, Placed) {
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    let p = show_on(&mut s, SCREEN, "widgets");
    s.take_parts(config);
    (s, p)
}

#[test]
fn filling_the_monitor_a_chip_dragged_to_another_part_moves_its_widget_there() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let (mut s, p) = strip(&config);
    let clock = amid(chip_of(&s, &p, 2, "clock"));
    assert_eq!(
        s.press(clock, full, &config, SCREEN, &none()),
        Response::Redraw
    );
    // Past the left part's last widget, at its end.
    let ([left, _, _], _) = s.strip_boxes(&p);
    assert!(s.drag((left[1].x - 2.0, amid(left).1), full));
    let mut right = config.widgets.right.clone();
    right.retain(|n| n != "clock");
    let mut moved = config.widgets.left.clone();
    moved.push("clock".into());
    assert_eq!(
        s.release(&config),
        Response::Change(vec![
            ("widgets.left", Value::List(moved)),
            ("widgets.center", Value::List(config.widgets.center.clone())),
            ("widgets.right", Value::List(right)),
        ])
    );
}

#[test]
fn filling_the_monitor_a_chip_dropped_in_the_tray_takes_its_widget_off_the_bar() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let (mut s, p) = strip(&config);
    let clock = amid(chip_of(&s, &p, 2, "clock"));
    s.press(clock, full, &config, SCREEN, &none());
    let (_, tray) = s.strip_boxes(&p);
    assert!(s.drag(amid(tray), full));
    let mut right = config.widgets.right.clone();
    right.retain(|n| n != "clock");
    assert_eq!(
        s.release(&config),
        Response::Change(vec![
            ("widgets.left", Value::List(config.widgets.left.clone())),
            ("widgets.center", Value::List(config.widgets.center.clone())),
            ("widgets.right", Value::List(right)),
        ])
    );
    assert!(s.parts[3].iter().any(|n| n == "clock"));
}

#[test]
fn a_chip_let_go_where_it_was_shows_its_widget_s_settings() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let (mut s, p) = strip(&config);
    let at = amid(chip_of(&s, &p, 2, "clock"));
    s.press(at, full, &config, SCREEN, &none());
    assert_eq!(s.release(&config), Response::Redraw);
    assert_eq!(s.selected.as_deref(), Some("clock"));
}

#[test]
fn the_ping_s_style_reads_and_sets_its_constant_s_value() {
    let r = row("net.ping_style");
    let mut c = Config::default();
    for (word, style) in [
        ("below", PingStyle::Below),
        ("behind", PingStyle::Behind),
        ("bars", PingStyle::Bars),
    ] {
        (r.set)(&mut c, &Value::Text(word.into()));
        assert_eq!(c.net.ping_style, style);
        assert_eq!((r.get)(&c), Value::Text(word.into()));
    }
}

#[test]
fn a_colour_swatch_sets_its_colour_and_a_wrong_one_leaves_the_colour_as_it_was() {
    let r = row("net.colors.up");
    let mut c = Config::default();
    (r.set)(&mut c, &Value::Text("#b39ddb".into()));
    assert_eq!((r.get)(&c), Value::Text("#b39ddb".into()));
    (r.set)(&mut c, &Value::Text("lilac".into()));
    assert_eq!((r.get)(&c), Value::Text("#b39ddb".into()));
}

/// Filling the monitor, a widget with a panel shows it beside its settings,
/// at the top of the second column, which leaves the first to them.
#[test]
fn filling_the_monitor_a_widget_s_panel_shows_beside_its_settings() {
    let config = Config::default();
    let (mut s, _) = strip(&config);
    s.selected = Some("clock".into());
    with_pen(|pen| s.measure_widgets(&config, pen.fonts));
    let laid = s.lay(SCREEN);
    let [p0, p1] = laid.preview.unwrap();
    let columns = s.columns(SCREEN);
    assert_eq!((p0.x, p1.x <= columns[1].1), (columns[1].0, true));
    let clock = (s.rows(SCREEN).into_iter())
        .filter(|p| p.row.path.starts_with("clock."))
        .collect::<Vec<_>>();
    assert!(!clock.is_empty());
    assert!(clock.iter().all(|p| p.group[0].x == columns[0].0));
    // The launcher's card is no panel it could show.
    s.selected = Some("launcher".into());
    with_pen(|pen| s.measure_widgets(&config, pen.fonts));
    assert!(s.lay(SCREEN).preview.is_none());
}
