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

#[test]
fn filling_the_monitor_a_chip_dragged_to_another_part_moves_its_widget_there() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    // The parts' sections, unfolded, below the bar's own, folded.
    show_on(&mut s, SCREEN, "widgets.right");
    s.scroll[s.page] = Scroll::default();
    s.take_parts(&config);
    let placed = |s: &Settings, path| s.placed(SCREEN, path).unwrap();
    let [a, b] = chip_of(&s, &placed(&s, "widgets.right"), 2, "clock");
    let from = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    assert_eq!(
        s.press(from, full, &config, SCREEN, &none()),
        Response::Redraw
    );
    let left = placed(&s, "widgets.left");
    let [_, last] = *s.chips(&left, 0).last().unwrap();
    let to = (last.x + 40.0, left.middle);
    assert!(s.drag(to, full));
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
fn a_chip_let_go_where_it_was_shows_its_widget_s_settings() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let mut s = Settings {
        full: true,
        ..Settings::default()
    };
    let p = show_on(&mut s, SCREEN, "widgets.right");
    s.take_parts(&config);
    let [a, b] = chip_of(&s, &p, 2, "clock");
    let at = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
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
