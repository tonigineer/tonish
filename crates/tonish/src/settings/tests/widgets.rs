//! The Bar page's widgets: chips that show a widget's settings at a click,
//! and move between the bar's parts by dragging; and the widgets' own
//! settings.

use super::*;
use crate::config::{self, CountStyle, Paint, Role, SoundLine};

/// The chip of widget `name` in part `part`, as row `p` lays them out.
fn chip_of(s: &Settings, p: &Placed, part: usize, name: &str) -> [Point; 2] {
    let i = s.parts[part].iter().position(|n| n == name).unwrap();
    s.chips(p, part)[i]
}

/// A click on a widget's chip in the strip shows its settings, and another
/// hides them.
#[test]
fn a_click_on_a_chip_shows_its_widget_s_settings_and_another_hides_them() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let (mut s, _) = strip(&config);
    let click = |s: &mut Settings| {
        let p = s.placed(SCREEN, "widgets").unwrap();
        let clock = amid(chip_of(s, &p, 2, "clock"));
        assert_eq!(
            s.press(clock, full, &config, SCREEN, &none()),
            Response::Redraw
        );
        assert_eq!(s.release(&config), Response::Redraw);
    };
    click(&mut s);
    assert_eq!(s.selected.as_deref(), Some("clock"));
    assert!(s.rows(SCREEN).iter().any(|p| p.row.path == "clock.format"));
    click(&mut s);
    assert_eq!(s.selected, None);
    assert!(!s.rows(SCREEN).iter().any(|p| p.row.path == "clock.format"));
}

/// The middle of `[a, b]` on a card at the monitor's top left corner.
fn amid([a, b]: [Point; 2]) -> (f32, f32) {
    ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// The settings on the Bar page, scrolled to the strip, with the shipped
/// settings' parts, and the strip's row.
fn strip(config: &Config) -> (Settings, Placed) {
    let mut s = Settings::default();
    let p = show_on(&mut s, SCREEN, "widgets");
    s.take_parts(config);
    (s, p)
}

#[test]
fn a_chip_dragged_to_another_part_moves_its_widget_there() {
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
fn a_chip_dropped_in_the_tray_takes_its_widget_off_the_bar() {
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

/// The tray's button makes a spacer there, from which a drag puts it on
/// the bar, and one back there takes it off, the settings counting the
/// tray's.
#[test]
fn a_spacer_is_made_in_the_tray_and_placed_from_there() {
    let config = Config::default();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let (mut s, p) = strip(&config);
    let spacers = |s: &Settings| s.parts[3].iter().filter(|n| *n == "spacer").count();
    assert_eq!(spacers(&s), 0, "none made as shipped");

    let add = amid(s.add_button(&p));
    let Response::Change(change) = s.press(add, full, &config, SCREEN, &none()) else {
        panic!("no change");
    };
    assert!(
        change.contains(&("spacer.unused", Value::Number(1.0))),
        "{change:?}"
    );
    assert_eq!(spacers(&s), 1);
    // Where the parts are once it is made, which may take the tray a line
    // more and the bar under it lower.
    let ([left, _, _], tray) = s.strip_boxes(&p);

    let spacer = amid(chip_of(&s, &p, 3, "spacer"));
    s.press(spacer, full, &config, SCREEN, &none());
    assert!(s.drag((left[1].x - 2.0, amid(left).1), full));
    let Response::Change(change) = s.release(&config) else {
        panic!("no change");
    };
    let mut want = config.widgets.left.clone();
    want.push("spacer".into());
    assert_eq!(change[0], ("widgets.left", Value::List(want.clone())));
    assert!(change.contains(&("spacer.unused", Value::Number(0.0))));
    assert_eq!(spacers(&s), 0, "moved, not copied");

    let placed = amid(s.chips(&p, 0)[want.len() - 1]);
    s.press(placed, full, &config, SCREEN, &none());
    assert!(s.drag(amid(tray), full));
    let Response::Change(change) = s.release(&config) else {
        panic!("no change");
    };
    want.pop();
    assert_eq!(change[0], ("widgets.left", Value::List(want)));
    assert_eq!(spacers(&s), 1, "back in the tray");
}

/// Every widget on no part of the bar has its chip in the tray, on as many
/// lines as they take, clear of the button that makes a spacer, however
/// wide the page.
#[test]
fn the_tray_holds_every_chip_on_as_many_lines_as_they_take() {
    let config = Config::default();
    for screen in [SCREEN, (1280.0, 720.0), (3840.0, 2160.0)] {
        let mut s = Settings::default();
        show_on(&mut s, screen, "widgets");
        s.take_parts(&config);
        let p = s.placed(screen, "widgets").unwrap();
        let ([left, ..], [t0, t1]) = s.strip_boxes(&p);
        let [add, _] = s.add_button(&p);
        let chips = s.chips(&p, 3);
        assert_eq!(chips.len(), s.parts[3].len());
        for [a, b] in chips {
            let inside = a.x >= t0.x && b.x <= add.x && a.y >= t0.y && b.y <= t1.y;
            assert!(inside, "{screen:?}: {a:?} {b:?} in {t0:?} {t1:?}");
        }
        assert!(left[0].y > t1.y, "{screen:?}: the bar's parts under it");
        assert!(left[1].y <= p.top() + p.height, "{screen:?}: in the row");
    }
}

/// The spacers share their width, so a click on one selects them all, and
/// the badge over the one clicked deletes it alone.
#[test]
fn a_click_on_a_spacer_selects_every_one_and_its_badge_deletes_it() {
    let mut config = Config::default();
    config.widgets.left = ["spacer", "os", "spacer"].map(String::from).to_vec();
    let full = [Point::new(0.0, 0.0), Point::new(SCREEN.0, SCREEN.1)];
    let (mut s, p) = strip(&config);
    assert_eq!(s.delete_badge(&p), None, "nothing clicked");
    let second = amid(s.chips(&p, 0)[2]);
    s.press(second, full, &config, SCREEN, &none());
    assert_eq!(s.release(&config), Response::Redraw);
    assert_eq!(s.selected.as_deref(), Some("spacer"));
    assert!(s.rows(SCREEN).iter().any(|p| p.row.path == "spacer.width"));
    let badge = s.delete_badge(&p).unwrap();
    let [_, corner] = s.chips(&p, 0)[2];
    assert!((badge.x - corner.x).abs() < 4.0, "on the one clicked");
    let Response::Change(change) = s.press((badge.x, badge.y), full, &config, SCREEN, &none())
    else {
        panic!("no change");
    };
    let left = ["spacer", "os"].map(String::from).to_vec();
    assert_eq!(change[0], ("widgets.left", Value::List(left)));
    assert_eq!(s.delete_badge(&p), None);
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

/// On the sound's settings: Indicator and Right Edge turn off at a press,
/// on as shipped, and Padding sets the room from 0 to 24.
#[test]
fn the_indicator_s_rows_turn_it_and_the_edge_off_and_set_its_padding() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for path in ["sound.indicator", "sound.edge"] {
        let at = control(&mut s, path);
        let off = Response::Change(vec![(path, Value::Bool(false))]);
        assert_eq!(press(&mut s, at, &config), off, "{path}");
        (row(path).set)(&mut config, &Value::Bool(false));
        assert_eq!((row(path).get)(&config), Value::Bool(false), "{path}");
    }
    assert!(!config.sound.indicator && !config.sound.edge);
    let at = control(&mut s, "sound.indicator_padding");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert_eq!(s.held.map(|(_, _, v)| v), Some(12.0), "half way along");
    assert!(s.drag((at.0 + 500.0, at.1), card()));
    let most = Response::Change(vec![("sound.indicator_padding", Value::Number(24.0))]);
    assert_eq!(s.release(&config), most);
    (row("sound.indicator_padding").set)(&mut config, &Value::Number(24.0));
    assert_eq!(config.sound.indicator_padding, 24.0);
}

/// On the sound's settings: Line takes each of its looks at a press, Level
/// Speed sets the stiffness from 100 to 800, and Past 100 % the colour
/// over 100 %, the scheme's alert or another.
#[test]
fn the_indicator_rows_read_and_set_their_settings() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let looks = targets(&show(&mut s, "sound.line"));
    // From the shipped Glow, which a press on it leaves as it is.
    assert_eq!(
        press(&mut s, middle(looks[0].1), &config),
        Response::Nothing
    );
    for (i, word, line) in [
        (1, "segments", SoundLine::Segments),
        (2, "sink", SoundLine::Sink),
        (0, "glow", SoundLine::Glow),
    ] {
        let chosen = Response::Change(vec![("sound.line", Value::Text(word.into()))]);
        assert_eq!(press(&mut s, middle(looks[i].1), &config), chosen);
        (row("sound.line").set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.sound.line, line);
        assert_eq!((row("sound.line").get)(&config), Value::Text(word.into()));
    }
    let Control::Slider(speed) = row("sound.level_stiffness").control else {
        panic!("not the level's speed");
    };
    assert_eq!((speed.min, speed.max, speed.step), (100.0, 800.0, 10.0));
    (row("sound.level_stiffness").set)(&mut config, &Value::Number(800.0));
    assert_eq!(config.sound.level_stiffness, 800.0);
    let past = row("sound.amplified_color");
    assert!(matches!(past.control, Control::Paint("alert")));
    for (text, paint) in [
        ("bad", Paint::Role(Role::Bad)),
        (
            "#fd4663",
            Paint::Own(renderer::Rgba::from_hex(0xfd4663, 1.0)),
        ),
        ("loud", Paint::Own(renderer::Rgba::from_hex(0xfd4663, 1.0))),
        ("scheme", Paint::Scheme),
    ] {
        (past.set)(&mut config, &Value::Text(text.into()));
        assert_eq!(config.sound.amplified_color, paint, "{text}");
        assert_eq!((past.get)(&config), Value::Text(config::paint_text(paint)));
    }
}

#[test]
fn a_colour_swatch_sets_its_colour_and_a_wrong_one_leaves_the_colour_as_it_was() {
    let r = row("net.colors.up");
    let mut c = Config::default();
    assert!(!c.net.colors.custom, "the scheme's colours, as shipped");
    assert_eq!((r.get)(&c), Value::Text("scheme".into()));
    (r.set)(&mut c, &Value::Text("#b39ddb".into()));
    assert_eq!((r.get)(&c), Value::Text("#b39ddb".into()));
    assert!(c.net.colors.custom, "a colour picked is the traffic's own");
    (r.set)(&mut c, &Value::Text("lilac".into()));
    assert_eq!((r.get)(&c), Value::Text("#b39ddb".into()));
    (r.set)(&mut c, &Value::Text("scheme".into()));
    assert_eq!(c.net.colors.up, Paint::Scheme, "the scheme's again");
    (r.set)(&mut c, &Value::Text("bad".into()));
    assert_eq!(c.net.colors.up, Paint::Role(Role::Bad), "the scheme's bad");
}

/// The traffic's colours show only while it has colours of its own: the
/// scheme's apply otherwise, whatever they say.
#[test]
fn the_traffic_s_colours_show_only_while_it_has_colours_of_its_own() {
    let mut config = Config::default();
    let (mut s, _) = strip(&config);
    s.selected = Some("net".into());
    let shown = |s: &Settings| {
        let rows = s.rows(SCREEN);
        let colours = ["up", "down", "good", "warn", "bad"].map(|c| format!("net.colors.{c}"));
        colours.map(|c| rows.iter().any(|p| p.row.path == c))
    };
    assert_eq!(shown(&s), [false; 5]);
    assert!(
        s.rows(SCREEN)
            .iter()
            .any(|p| p.row.path == "net.colors.custom")
    );
    config.net.colors.custom = true;
    s.take_parts(&config);
    assert_eq!(shown(&s), [true; 5]);
}

/// On the updates' settings: the count's style takes each of its choices
/// at a press, its colour the scheme's or another, and the checks' toggles
/// and slider their settings.
#[test]
fn the_updates_rows_read_and_set_their_settings() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, "updates.count"));
    // From the shipped Corner, which a press on it leaves as it is.
    assert_eq!(
        press(&mut s, middle(segments[0].1), &config),
        Response::Nothing
    );
    for (i, word, style) in [
        (1, "beside", CountStyle::Beside),
        (2, "hidden", CountStyle::Hidden),
        (0, "corner", CountStyle::Corner),
    ] {
        let chosen = Response::Change(vec![("updates.count", Value::Text(word.into()))]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), chosen);
        (row("updates.count").set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.updates.count, style);
        let shown = (row("updates.count").get)(&config);
        assert_eq!(shown, Value::Text(word.into()));
    }
    let color = row("updates.color");
    for (text, paint) in [
        ("second", Paint::Role(Role::Second)),
        (
            "#336699",
            Paint::Own(renderer::Rgba::from_hex(0x336699, 1.0)),
        ),
        ("lilac", Paint::Own(renderer::Rgba::from_hex(0x336699, 1.0))),
        ("scheme", Paint::Scheme),
    ] {
        (color.set)(&mut config, &Value::Text(text.into()));
        assert_eq!(config.updates.color, paint, "{text}");
    }
    for path in ["updates.news", "updates.aur"] {
        let at = control(&mut s, path);
        let off = Response::Change(vec![(path, Value::Bool(false))]);
        assert_eq!(press(&mut s, at, &config), off, "{path}");
        (row(path).set)(&mut config, &Value::Bool(false));
        assert_eq!((row(path).get)(&config), Value::Bool(false), "{path}");
    }
    assert!(!config.updates.news && !config.updates.aur);
    let Control::Slider(every) = row("updates.every").control else {
        panic!("not the interval");
    };
    assert_eq!((every.min, every.max, every.step), (5.0, 720.0, 5.0));
    (row("updates.every").set)(&mut config, &Value::Number(90.0));
    assert_eq!(config.updates.every, 90.0);
}

/// The updates' level colours show only while the panel has colours of
/// its own, as the traffic's do, and picking one turns them on.
#[test]
fn the_updates_level_colours_show_only_while_it_has_colours_of_its_own() {
    let mut config = Config::default();
    let (mut s, _) = strip(&config);
    s.selected = Some(crate::widgets::updates::NAME.into());
    let levels = ["major", "minor", "patch", "rebuild"].map(|l| format!("updates.colors.{l}"));
    let shown = |s: &Settings| {
        let rows = s.rows(SCREEN);
        levels.clone().map(|l| rows.iter().any(|p| p.row.path == l))
    };
    assert_eq!(shown(&s), [false; 4]);
    let rows = s.rows(SCREEN);
    assert!(rows.iter().any(|p| p.row.path == "updates.colors.custom"));
    (row("updates.colors.patch").set)(&mut config, &Value::Text("accent".into()));
    assert!(
        config.updates.colors.custom,
        "a colour picked is the panel's own"
    );
    assert_eq!(config.updates.colors.patch, Paint::Role(Role::Accent));
    s.take_parts(&config);
    assert_eq!(shown(&s), [true; 4]);
}

/// A widget with a panel shows it beside its settings, at the top of the
/// second column, which leaves the first to them.
#[test]
fn a_widget_s_panel_shows_beside_its_settings() {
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
    // The launcher's card is no panel it could show, and the layout has
    // none.
    for name in ["launcher", "layout"] {
        s.selected = Some(name.into());
        with_pen(|pen| s.measure_widgets(&config, pen.fonts));
        assert!(s.lay(SCREEN).preview.is_none(), "{name}");
    }
}

/// A widget whose reader rests, as for one no bar holds, shows a made-up
/// sample in the strip rather than starting its reader; once a bar holds
/// it, what its reader read.
#[test]
fn the_strip_draws_an_unheld_widget_from_its_sample() {
    use crate::settings::widgets::{strip_component, strip_fit};
    let config = Config::default();
    let fit = strip_fit(&config);
    let now = jiff::Zoned::now();
    with_pen(|pen| {
        let mut shown = |name: &str, strip: bool| {
            let c = if strip {
                strip_component(name, &config, fit, pen.fonts)
            } else {
                crate::panel::component(name, &config, fit, pen.fonts)
            };
            c.unwrap().widget().unwrap().show(&now)
        };
        for (name, sample) in [
            ("sound", "output 62% input 80%"),
            ("updates", "3 updates"),
            ("network", "Wired connection 1 on eno2, 192.168.178.50"),
            ("bluetooth", "Headphones"),
            ("layout", "master"),
        ] {
            assert_eq!(shown(name, true), sample, "{name}");
            assert_ne!(shown(name, false), sample, "{name} on the bar");
        }
        // The tests' readers read nothing.
        crate::widgets::sound::follow(crate::widgets::sound::Want::Levels);
        crate::widgets::updates::follow(Some(&config.updates));
        assert_eq!(shown("sound", true), "no sound");
        assert_eq!(shown("updates", true), "up to date");
    });
}

/// On the layout's settings: each toggle turns its setting at a press, the
/// picture's size at 0 reads Icons, the name's size takes a share, and
/// each colour's segment sets its colour.
#[test]
fn the_layout_s_rows_set_what_they_show() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for (path, set) in [
        ("layout.capsule", true),
        ("layout.label", true),
        ("layout.announce", false),
        ("layout.columns", false),
    ] {
        let at = control(&mut s, path);
        let changed = Response::Change(vec![(path, Value::Bool(set))]);
        assert_eq!(press(&mut s, at, &config), changed, "{path}");
        (row(path).set)(&mut config, &Value::Bool(set));
        assert_eq!((row(path).get)(&config), Value::Bool(set), "{path}");
    }
    let l = &config.layout;
    assert!(l.capsule && l.label && !l.announce && !l.columns);
    let Control::Slider(slider) = row("layout.icon_size").control else {
        panic!("not the picture's size");
    };
    assert_eq!(slider.show(0.0), "Icons");
    for (path, value) in [("layout.icon_size", 20.0), ("layout.text_size", 1.25)] {
        (row(path).set)(&mut config, &Value::Number(value));
        assert_eq!((row(path).get)(&config), Value::Number(value), "{path}");
    }
    assert_eq!(
        (config.layout.icon_size, config.layout.text_size),
        (20.0, 1.25)
    );
    for (path, words) in [
        ("layout.color", ["text", "dimmed", "accent", "second"]),
        ("layout.label_color", ["text", "dimmed", "accent", "second"]),
    ] {
        let segments = targets(&show(&mut s, path));
        assert_eq!(segments.len(), 5, "{path}");
        for (i, word) in words.iter().enumerate() {
            let at = middle(segments[i + 1].1);
            let chosen = Response::Change(vec![(path, Value::Text((*word).into()))]);
            assert_eq!(press(&mut s, at, &config), chosen, "{path}");
        }
        (row(path).set)(&mut config, &Value::Text("accent".into()));
        assert_eq!((row(path).get)(&config), Value::Text("accent".into()));
    }
    assert_eq!(
        (
            config.layout.color.as_str(),
            config.layout.label_color.as_str()
        ),
        ("accent", "accent")
    );
}

/// On the network's settings: each toggle turns its setting on at a press.
#[test]
fn the_network_s_rows_read_and_set_what_they_show() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for path in ["network.capsule", "network.label", "network.signal"] {
        let at = control(&mut s, path);
        let on = Response::Change(vec![(path, Value::Bool(true))]);
        assert_eq!(press(&mut s, at, &config), on, "{path}");
        (row(path).set)(&mut config, &Value::Bool(true));
        assert_eq!((row(path).get)(&config), Value::Bool(true), "{path}");
    }
    let n = &config.network;
    assert!(n.capsule && n.label && n.signal);
}

/// On the notifications' settings: each toggle turns its setting at a
/// press, and each slider sets its number, which it shows in its unit.
#[test]
fn the_notifications_rows_set_what_they_show() {
    let mut s = Settings::default();
    let mut config = Config::default();
    for (path, set) in [
        ("notifications.capsule", true),
        ("notifications.serve", false),
    ] {
        let at = control(&mut s, path);
        let changed = Response::Change(vec![(path, Value::Bool(set))]);
        assert_eq!(press(&mut s, at, &config), changed, "{path}");
        (row(path).set)(&mut config, &Value::Bool(set));
        assert_eq!((row(path).get)(&config), Value::Bool(set), "{path}");
    }
    assert!(config.notifications.capsule && !config.notifications.serve);
    for (path, value, shown) in [
        ("notifications.timeout", 8000.0, "8000 ms"),
        ("notifications.shown", 4.0, "4"),
        ("notifications.history", 100.0, "100"),
    ] {
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!(slider.show(value), shown, "{path}");
        (row(path).set)(&mut config, &Value::Number(value));
        assert_eq!((row(path).get)(&config), Value::Number(value), "{path}");
    }
    let n = &config.notifications;
    assert_eq!((n.timeout, n.shown, n.history), (8000.0, 4.0, 100.0));
}

/// Each widget with a hover, as the strip makes it from its made-up sample,
/// and the system and the GPU with made-up readings: it leads with the
/// figure its widget names first, which has a value for the simple form to
/// show, and however much the widget knows, its hover is one line simple
/// and no taller detailed than the caps let any be, which the GPU's three
/// facts under its line would pass.
#[test]
fn every_widget_s_hover_has_a_lead_and_keeps_to_the_caps() {
    use crate::config::{HoverDetail, HoverLook};
    use crate::settings::widgets::{strip_component, strip_fit};
    use crate::widgets::hover::{self, Hover, Mark, Tone};
    let config = Config::default();
    let fit = strip_fit(&config);
    let now = jiff::Zoned::now();
    let em = config.font.size * config.hover.size;
    let size = |h: &Hover, detail| {
        let look = HoverLook {
            detail,
            ..config.hover
        };
        with_pen(|pen| hover::size(h, pen.fonts, em, &look).1)
    };
    // As many facts as the caps let show, two under a line and three
    // without.
    let with_facts = |mut h: Hover, n| {
        for k in 0..n {
            h = h.fact(Mark::Dot, Tone::Second, format!("Fact {k}"), "1");
        }
        h
    };
    let lead = Hover::lead(Mark::Dot, Tone::Accent, "Lead", "1");
    let fullest = with_facts(lead.clone(), 3);
    let minute = vec![Some(0.0), Some(1.0)];
    let lined = with_facts(lead.trend(minute, 2, crate::units::percent), 2);
    let hovers: Vec<_> = (crate::widgets::KINDS.iter())
        .filter_map(|k| {
            let c = with_pen(|pen| strip_component(k.name, &config, fit, pen.fonts))?;
            let h = match &c {
                crate::panel::Component::Stats(s) => s.hover_of(s.made_up(100.0)),
                c => c.widget()?.hover(&now),
            };
            Some((k.name, h?))
        })
        .collect();
    for (name, h) in &hovers {
        assert!(!h.figures()[0].1.is_empty(), "{name}");
        let tallest = if h.minute().is_some() {
            &lined
        } else {
            &fullest
        };
        let tall = size(h, HoverDetail::Detailed);
        assert!(
            tall <= size(tallest, HoverDetail::Detailed),
            "{name}: {tall}"
        );
        let line = size(&fullest, HoverDetail::Simple);
        assert_eq!(size(h, HoverDetail::Simple), line, "{name}");
    }
    let leads: Vec<_> = (hovers.iter())
        .map(|(name, h)| (*name, h.figures()[0].0.to_owned()))
        .collect();
    let want = [
        ("os", "Uptime"),
        ("launcher", "Launcher"),
        ("layout", "Layout"),
        ("net", "Download"),
        ("system", "CPU"),
        ("gpu", "GPU"),
        ("disks", "/"),
        ("sound", "Output"),
        ("brightness", "DP-1"),
        ("network", "Wired"),
        ("bluetooth", "Headphones"),
        ("updates", "Updates"),
        ("notifications", "Notifications"),
        ("clock", ""),
    ]
    .map(|(name, lead)| (name, lead.to_owned()));
    assert_eq!(leads, want);
}
