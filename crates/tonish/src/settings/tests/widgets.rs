//! The Bar's widgets as four lists of chips, dragged within a list and
//! between them, Part of the Bar on each widget's part, and the widgets'
//! own settings.

use super::*;
use crate::config::{self, CountStyle, Paint, Role, SoundLine};
use crate::icons::symbols::Symbol;
use crate::widgets::{KINDS, SPACER};

/// The list of the widgets on no part of the bar, after the bar's three.
const OFF: usize = 3;

/// The settings on the Bar's widgets, with the widgets as `config` has
/// them, in a window as large as the monitor, and the lists' row.
fn lists(config: &Config) -> (Settings, Placed) {
    let mut s = Settings::default();
    let p = show_with(&mut s, SCREEN, "widgets", config);
    (s, p)
}

/// The chip of widget `name` in list `list`, as row `p` lays them out.
fn chip_of(s: &Settings, p: &Placed, list: usize, name: &str) -> [Point; 2] {
    let i = s.lists[list].iter().position(|n| n == name).unwrap();
    s.chips(p, list)[i]
}

/// Below every chip of list `list`, which is where one dropped comes last.
fn end_of(s: &Settings, p: &Placed, list: usize) -> (f32, f32) {
    let [a, b] = s.boxes(p)[list];
    ((a.x + b.x) / 2.0, b.y - 2.0)
}

/// `config` with the bar's parts, and the spacers on none, as `change`
/// sets them, as the shell applies a change.
fn applied(config: &Config, change: &Response) -> Config {
    let Response::Change(change) = change else {
        panic!("no change: {change:?}");
    };
    let mut config = config.clone();
    for (path, value) in change {
        match (*path, value) {
            ("widgets.left", Value::List(l)) => config.widgets.left = l.clone(),
            ("widgets.center", Value::List(l)) => config.widgets.center = l.clone(),
            ("widgets.right", Value::List(l)) => config.widgets.right = l.clone(),
            ("spacer.unused", Value::Number(n)) => config.spacer.unused = *n,
            other => panic!("not of the lists: {other:?}"),
        }
    }
    config
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn a_chip_dragged_to_another_list_moves_its_widget_there() {
    let config = Config::default();
    let full = window(SCREEN);
    let (mut s, p) = lists(&config);
    let clock = amid(chip_of(&s, &p, 2, "clock"));
    assert_eq!(
        s.press(clock, full, &config, SCREEN, &none()),
        Response::Redraw
    );
    assert!(s.holding());
    assert!(s.drag(end_of(&s, &p, 0), full));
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
    assert!(!s.holding());
}

#[test]
fn a_chip_dragged_within_its_list_changes_the_order() {
    let mut config = Config::default();
    config.widgets.left = names(&["os", "launcher", "workspaces"]);
    let full = window(SCREEN);
    let (mut s, p) = lists(&config);
    let chips = s.chips(&p, 0);
    let first = amid(chips[0]);
    s.press(first, full, &config, SCREEN, &none());
    // Past the middle of the second, which it then comes after.
    assert!(s.drag((first.0, amid(chips[1]).1 + 3.0), full));
    let change = s.release(&config);
    let after = applied(&config, &change);
    assert_eq!(after.widgets.left, names(&["launcher", "os", "workspaces"]));
    assert_eq!(
        (&after.widgets.center, &after.widgets.right),
        (&config.widgets.center, &config.widgets.right)
    );
    // Moved, but let go in its own place, it changes nothing.
    let (mut s, p) = lists(&config);
    let first = amid(s.chips(&p, 0)[0]);
    s.press(first, full, &config, SCREEN, &none());
    assert!(s.drag((first.0 + 9.0, first.1 + 2.0), full));
    assert_eq!(s.release(&config), Response::Redraw);
    assert_eq!((s.area().name, s.part().name), ("Bar", "Widgets"));
}

#[test]
fn a_chip_dropped_on_not_on_the_bar_takes_its_widget_off_it() {
    let config = Config::default();
    let full = window(SCREEN);
    let (mut s, p) = lists(&config);
    assert!(!s.lists[OFF].iter().any(|n| n == "clock"));
    let clock = amid(chip_of(&s, &p, 2, "clock"));
    s.press(clock, full, &config, SCREEN, &none());
    assert!(s.drag(end_of(&s, &p, OFF), full));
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
    assert_eq!(s.lists[OFF].last().map(String::as_str), Some("clock"));
}

/// Every widget's chip, in whichever list: a press let go where it was
/// opens the part that starts with the widget's Part of the Bar.
#[test]
fn a_click_on_a_chip_s_name_opens_its_widget_s_part() {
    let config = Config::default();
    let full = window(SCREEN);
    let (lists_now, _) = lists(&config);
    let mut clicked = 0;
    for list in 0..4 {
        for name in &lists_now.lists[list] {
            let (mut s, p) = lists(&config);
            let at = amid(chip_of(&s, &p, list, name));
            assert_eq!(
                s.press(at, full, &config, SCREEN, &none()),
                Response::Redraw
            );
            assert_eq!(s.release(&config), Response::Redraw);
            assert_eq!(s.part().widget, Some(name.as_str()), "{name}");
            let place = (s.part().groups.iter().flat_map(|g| g.rows))
                .find(|r| matches!(r.control, Control::Place(w) if w == name));
            assert!(place.is_some(), "{name}");
            clicked += 1;
        }
    }
    assert_eq!(clicked, KINDS.len() - 1, "every widget but the spacer");
    // A spacer has no part: its one setting is under the lists.
    let mut config = Config::default();
    config.widgets.left = names(&["os", SPACER]);
    let (mut s, p) = lists(&config);
    let [a, b] = chip_of(&s, &p, 0, SPACER);
    let name = (a.x + 30.0, (a.y + b.y) / 2.0);
    assert_eq!(s.hit(name, SCREEN, &none()), Some(Hit::Chip(0, 1)));
    s.press(name, full, &config, SCREEN, &none());
    assert_eq!(s.release(&config), Response::Redraw);
    assert_eq!((s.area().name, s.part().name), ("Bar", "Widgets"));
    assert!(s.placed(SCREEN, "spacer.width").is_some());
}

/// Part of the Bar on the clock's part, which the bar holds on the right
/// as shipped: each segment by its place, Off first.
#[test]
fn part_of_the_bar_puts_a_widget_on_takes_it_off_and_moves_it() {
    let mut config = Config::default();
    let full = window(SCREEN);
    let mut s = Settings::default();
    let row = "clock.~place";
    let segment = |s: &mut Settings, config: &Config, i: usize| {
        let p = show_with(s, SCREEN, row, config);
        let segments = targets(&p);
        assert_eq!(segments.len(), 4);
        assert_eq!(segments[i].0, Hit::Segment(row, i));
        amid(segments[i].1)
    };
    let (off, left, center, right) = (0, 1, 2, 3);
    let at = segment(&mut s, &config, right);
    assert_eq!(s.place_of("clock"), right);
    assert_eq!(
        s.press(at, full, &config, SCREEN, &none()),
        Response::Nothing,
        "where it is already"
    );
    // To the end of the left part, in one change of the three lists.
    let at = segment(&mut s, &config, left);
    let change = s.press(at, full, &config, SCREEN, &none());
    let was = config.clone();
    config = applied(&config, &change);
    let mut moved = was.widgets.left.clone();
    moved.push("clock".into());
    assert_eq!(config.widgets.left, moved);
    assert!(!config.widgets.right.iter().any(|n| n == "clock"));
    assert_eq!(config.widgets.center, was.widgets.center);
    // Off the bar.
    let at = segment(&mut s, &config, off);
    assert_eq!(s.place_of("clock"), left);
    let change = s.press(at, full, &config, SCREEN, &none());
    config = applied(&config, &change);
    assert!(
        !config
            .widgets
            .parts()
            .iter()
            .any(|p| p.iter().any(|n| n == "clock"))
    );
    assert_eq!(config.widgets.left, was.widgets.left);
    // And on again, in the middle.
    let at = segment(&mut s, &config, center);
    assert_eq!(s.place_of("clock"), off);
    let change = s.press(at, full, &config, SCREEN, &none());
    config = applied(&config, &change);
    assert_eq!(
        config.widgets.center.last().map(String::as_str),
        Some("clock")
    );
    segment(&mut s, &config, center);
    assert_eq!(s.place_of("clock"), center);
}

#[test]
fn a_spacer_is_added_and_removed_in_its_list() {
    let config = Config::default();
    let full = window(SCREEN);
    let (mut s, p) = lists(&config);
    assert!(
        s.add_button(&p, OFF).is_none(),
        "none for the widgets off the bar"
    );
    let add = amid(s.add_button(&p, 1).unwrap());
    assert_eq!(s.hit(add, SCREEN, &none()), Some(Hit::AddSpacer(1)));
    let change = s.press(add, full, &config, SCREEN, &none());
    let added = applied(&config, &change);
    let mut center = config.widgets.center.clone();
    center.push(SPACER.into());
    assert_eq!(added.widgets.center, center);
    assert_eq!(added.spacer.unused, config.spacer.unused);
    assert!(!s.holding(), "a press on the button drags nothing");
    // Its cross takes it away again, and it alone.
    let (mut s, p) = lists(&added);
    let last = center.len() - 1;
    let cross = amid(Settings::cross(s.chips(&p, 1)[last]));
    assert_eq!(
        s.hit(cross, SCREEN, &none()),
        Some(Hit::RemoveSpacer(1, last))
    );
    let change = s.press(cross, full, &added, SCREEN, &none());
    assert_eq!(applied(&added, &change).widgets, config.widgets);
    // No other widget's chip has one.
    let (s, p) = lists(&config);
    let [_, end] = chip_of(&s, &p, 2, "clock");
    assert_eq!(
        s.hit((end.x - 6.0, end.y - 6.0), SCREEN, &none()),
        Some(Hit::Chip(
            2,
            s.lists[2].iter().position(|n| n == "clock").unwrap()
        ))
    );
}

/// A spacer is no widget the bar has one of: off the bar it is kept in
/// the list of those on no part, which `spacer.unused` counts, since no
/// list of the bar's holds it there.
#[test]
fn a_spacer_dragged_off_the_bar_is_kept_and_counted() {
    let mut config = Config::default();
    config.widgets.left = names(&["os", SPACER]);
    let full = window(SCREEN);
    let (mut s, p) = lists(&config);
    let spacer = amid(chip_of(&s, &p, 0, SPACER));
    // By its name, clear of its cross.
    let [a, _] = chip_of(&s, &p, 0, SPACER);
    let by_name = (a.x + 30.0, spacer.1);
    s.press(by_name, full, &config, SCREEN, &none());
    assert!(s.drag(end_of(&s, &p, OFF), full));
    let change = s.release(&config);
    let Response::Change(set) = &change else {
        panic!("no change");
    };
    assert!(
        set.contains(&("spacer.unused", Value::Number(1.0))),
        "{set:?}"
    );
    let off = applied(&config, &change);
    assert_eq!(
        (off.widgets.left.clone(), off.spacer.unused),
        (names(&["os"]), 1.0)
    );
    // And back from there, which counts it off again.
    let (mut s, p) = lists(&off);
    assert_eq!(s.lists[OFF].last().map(String::as_str), Some(SPACER));
    let [a, b] = chip_of(&s, &p, OFF, SPACER);
    s.press((a.x + 30.0, (a.y + b.y) / 2.0), full, &off, SCREEN, &none());
    assert!(s.drag(end_of(&s, &p, 0), full));
    let back = applied(&off, &s.release(&off));
    assert_eq!(
        (back.widgets.left, back.spacer.unused),
        (names(&["os", SPACER]), 0.0)
    );
}

/// Side by side where the window has the room, and two by two in a narrow
/// one: every chip in its list, every list in the row, and none over
/// another.
#[test]
fn the_four_lists_hold_every_chip_whatever_the_window_s_width() {
    let config = Config::default();
    for (size, beside) in [
        ((3840.0, 2160.0), 4),
        (SCREEN, 4),
        (FLOATING, 4),
        (NARROW, 2),
        ((420.0, 700.0), 2),
    ] {
        let mut s = showing(area("Bar"), 0, &config);
        let p = s.placed(size, "widgets").unwrap();
        let boxes = s.boxes(&p);
        let lefts: std::collections::BTreeSet<_> = boxes.iter().map(|b| b[0].x as i32).collect();
        assert_eq!(lefts.len(), beside, "{size:?}");
        let [g0, g1] = p.group;
        for (k, [a, b]) in boxes.iter().enumerate() {
            assert!(a.x >= g0.x && b.x <= g1.x, "{size:?}: list {k} across");
            assert!(
                a.y >= p.top() && b.y <= p.top() + p.height,
                "{size:?}: list {k} in its row"
            );
            let chips = s.chips(&p, k);
            assert_eq!(chips.len(), s.lists[k].len());
            let button = s.add_button(&p, k);
            for [c0, c1] in chips.into_iter().chain(button) {
                let inside = c0.x >= a.x && c1.x <= b.x && c0.y >= a.y && c1.y <= b.y;
                assert!(inside, "{size:?}: {c0:?} {c1:?} in list {k}");
            }
            for [c, d] in &boxes[k + 1..] {
                let apart = b.x <= c.x || d.x <= a.x || b.y <= c.y || d.y <= a.y;
                assert!(apart, "{size:?}: list {k} over another");
            }
        }
        // The spacers' width comes under them, in the same group.
        let width = s.placed(size, "spacer.width").unwrap();
        assert!(width.top() >= p.top() + p.height);
        s.take(&config);
    }
}

/// The widgets are their names, each with its symbol, and nothing of the
/// bar itself is drawn.
#[test]
fn a_chip_is_its_widget_s_symbol_and_name() {
    let config = Config::default();
    let (mut s, _) = lists(&config);
    let (_, icons) = drawn_on(&mut s, &config, &none(), IconSet::Solar);
    let shown: Vec<_> = (s.lists.iter().flatten())
        .filter_map(|name| KINDS.iter().find(|k| k.name == name)?.symbol)
        .collect();
    assert!(shown.len() >= KINDS.len() - 2);
    for symbol in shown {
        assert!(icons.iter().any(|d| d.symbol == symbol), "{symbol:?}");
    }
    let adds = icons.iter().filter(|d| d.symbol == Symbol::Plus).count();
    assert_eq!(adds, 3, "a button for a spacer under each part of the bar");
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
    let (area, part) = place("net.colors.custom");
    let mut s = showing(area, part, &config);
    let shown = |s: &Settings| {
        let rows = s.rows(SCREEN);
        let colours = ["up", "down", "good", "warn", "bad"].map(|c| format!("net.colors.{c}"));
        colours.map(|c| rows.iter().any(|p| p.row.path == c))
    };
    assert_eq!(shown(&s), [false; 5]);
    assert!(s.placed(SCREEN, "net.colors.custom").is_some());
    config.net.colors.custom = true;
    s.take(&config);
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
    let (area, part) = place("updates.colors.custom");
    let mut s = showing(area, part, &config);
    let levels = ["major", "minor", "patch", "rebuild"].map(|l| format!("updates.colors.{l}"));
    let shown = |s: &Settings| {
        let rows = s.rows(SCREEN);
        levels.clone().map(|l| rows.iter().any(|p| p.row.path == l))
    };
    assert_eq!(shown(&s), [false; 4]);
    assert!(s.placed(SCREEN, "updates.colors.custom").is_some());
    (row("updates.colors.patch").set)(&mut config, &Value::Text("accent".into()));
    assert!(
        config.updates.colors.custom,
        "a colour picked is the panel's own"
    );
    assert_eq!(config.updates.colors.patch, Paint::Role(Role::Accent));
    s.take(&config);
    assert_eq!(shown(&s), [true; 4]);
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
        ("notifications.timeout", 8.5, "8.5 s"),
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
    assert_eq!((n.timeout, n.shown, n.history), (8.5, 4.0, 100.0));
}
