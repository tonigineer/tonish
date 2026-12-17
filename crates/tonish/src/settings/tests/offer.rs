//! The settings as the launcher's command line offers them, read from the
//! window's own rows, and what a value typed for one sets.

use super::*;

/// Whether `row` has a value to type: not the Bar's lists, which are
/// dragged, nor a widget's Part of the Bar, which the command line's
/// `widget` sets, nor an NZXT preset's curves, pictures and colours, which
/// are set where they show, nor a few values of a setting, which its own
/// row offers, nor what sets nothing, as a button and Add override.
fn typed(row: &Row) -> bool {
    match row.control {
        Control::Board(_)
        | Control::Preview(_)
        | Control::Arrange
        | Control::Place(_)
        | Control::Codes(_)
        | Control::Offers(..)
        | Control::Button(..)
        | Control::AddOverride { .. } => false,
        Control::Nzxt(block) => matches!(block, Block::Effect(_)),
        _ => true,
    }
}

fn text(t: &str) -> Value {
    Value::Text(t.into())
}

/// Once each, with its value now offered before anything is typed or as it
/// is typed, as the row writes it, which ties what the command line offers
/// to what the row reads.
#[test]
fn every_row_with_a_value_to_type_is_on_offer() {
    let config = Config::default();
    let offers = offer(&config, &none());
    for row in rows() {
        let found = offers.iter().filter(|o| o.path == row.path).count();
        assert_eq!(found, usize::from(typed(row)), "{}", row.path);
    }
    for o in &offers {
        let row = row(o.path);
        // A font is offered among the families fontconfig has, which the
        // shipped one needn't be on a machine without it.
        if matches!(row.control, Control::Font) {
            continue;
        }
        let now = (row.get)(&config);
        let values = [o.values(""), o.values(&o.now)].concat();
        assert!(
            values.iter().any(|e| e.value == now && e.text == o.now),
            "{}: {now:?} in {values:?}",
            o.path
        );
    }
    let key = offers.iter().find(|o| o.path == "launcher.accept.ctrl_f");
    let key = key.unwrap();
    assert_eq!(
        (key.label, key.place.as_str()),
        ("Ctrl+F", "Apps › Launcher › Suggestion")
    );
    // The Bar area has one part, which its place leaves out.
    let thickness = offers.iter().find(|o| o.path == "bar.thickness").unwrap();
    assert_eq!(thickness.place, "Bar › Size and position");
}

/// By the word the settings file writes or the one the window shows, the
/// value now marked, before the command line's own matching narrows them.
#[test]
fn a_setting_s_values_are_those_that_go_on_from_what_is_typed() {
    let offers = offer(&Config::default(), &none());
    let of = |path: &str| offers.iter().find(|o| o.path == path).unwrap();
    let texts =
        |entries: Vec<Entry>| -> Vec<String> { entries.into_iter().map(|e| e.text).collect() };
    let style = of("hover.style");
    assert_eq!(texts(style.values("out")), ["outlined"]);
    let all = style.values("");
    assert_eq!(all.len(), 3);
    assert_eq!(
        (all[0].text.as_str(), all[0].about.as_str()),
        ("drop", "Drop · now")
    );
    assert_eq!(texts(of("icons.set").values("Game I")), ["game_icons"]);
    assert_eq!(texts(of("sound.indicator").values("of")), ["off"]);
    // A badge's colour takes what any colour does, from its own row.
    let vpn = of("icons.badge_colors.vpn");
    assert_eq!(texts(vpn.values("s")), ["scheme", "second"]);
    assert_eq!(texts(vpn.values("#336699")), ["#336699"]);
    let corners = texts(of("icons.badge_corner").values("bottom"));
    assert_eq!(corners, ["bottom_left", "bottom_right"]);
}

/// Do not disturb's morning, as the settings file writes it rather than
/// as hours after midnight, which its slider holds; it sets the time typed.
#[test]
fn a_time_of_day_is_offered_and_typed_as_hh_mm() {
    let path = "notifications.dnd.morning";
    let config = Config::default();
    let offers = offer(&config, &none());
    let morning = offers.iter().find(|o| o.path == path).unwrap();
    assert_eq!(
        (morning.now.as_str(), morning.shown(), morning.takes()),
        ("08:00", "08:00".into(), "A time of day as HH:MM".into())
    );
    let entry = |text: &str, hours: f32, about: &str| Entry {
        text: text.into(),
        value: Value::Number(hours),
        about: about.into(),
    };
    assert_eq!(morning.values("7:45"), [entry("7:45", 7.75, "07:45")]);
    let now = entry("08:00", 8.0, "Now · A time of day as HH:MM");
    for wrong in ["7.5", "24:00", "7:4"] {
        assert_eq!(morning.values(wrong), std::slice::from_ref(&now), "{wrong}");
    }
    let set = change(path, morning.read("7:45").unwrap(), &config);
    assert_eq!(set, [(path, text("07:45"))]);
}

/// As the window's controls set it: a radius's round corners alone, a
/// preset's springs, a picker's kind and a widget's part of the bar; and
/// nothing for a value that none of a row's options writes.
#[test]
fn a_value_typed_sets_what_its_control_sets() {
    let mut config = Config::default();
    assert_eq!(
        change("bar.thickness", Value::Number(30.0), &config),
        [("bar.thickness", Value::Number(30.0))]
    );
    config.bar.radius = [0.0, 0.0, 10.0, 10.0];
    let corners = [
        "bar.radius.top_left",
        "bar.radius.top_right",
        "bar.radius.bottom_right",
        "bar.radius.bottom_left",
    ];
    let rounded: Vec<_> = (corners.into_iter().zip([0.0, 0.0, 40.0, 40.0]))
        .map(|(path, r)| (path, Value::Number(r)))
        .collect();
    assert_eq!(change("bar.radius", Value::Number(40.0), &config), rounded);
    assert_eq!(
        change("animation", text("Calm"), &config),
        presets::MOTIONS.changes("Calm")
    );
    assert_eq!(change("animation", text("Wobblier"), &config), []);
    assert_eq!(
        change("icons.style", text("glow"), &config),
        [("icons.style", text("glow"))]
    );
    let placed = change("clock.~place", text("left"), &config);
    let left = placed.iter().find(|(path, _)| *path == "widgets.left");
    let Some((_, Value::List(left))) = left else {
        panic!("{placed:?}");
    };
    assert_eq!(left.last().map(String::as_str), Some("clock"));
    assert_eq!(
        change("clock.~place", text("right"), &config),
        [],
        "there already"
    );
}

/// The command line types Part of the Bar's segments in lower case.
#[test]
fn the_parts_a_widget_is_put_on_are_part_of_the_bar_s_segments() {
    let segments: Vec<String> = (crate::settings::arrange::places().into_iter())
        .map(|(word, _)| word.to_lowercase())
        .collect();
    assert_eq!(segments, PARTS);
}
