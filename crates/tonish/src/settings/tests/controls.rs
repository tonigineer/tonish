//! The controls on the rows, and what a press on each sets.

use renderer::Rgba;

use super::*;
use crate::config::{BadgeCorner, BadgeStyle, HoverForm, HoverStyle, MeterStyle};
use crate::icons::sets::IconSet;
use crate::icons::symbols::{Drawn, IconStyle};
use crate::settings::picker::{picker_height, picker_width};
use crate::theme::Theme;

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
fn the_kitty_switch_turns_kitty_s_colours_on() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let at = control(&mut s, "theme.apps.kitty");
    let on = Response::Change(vec![("theme.apps.kitty", Value::Bool(true))]);
    assert_eq!(press(&mut s, at, &config), on);
    (row("theme.apps.kitty").set)(&mut config, &Value::Bool(true));
    assert!(config.theme.apps.kitty && !config.theme.apps.gtk);
    let off = Response::Change(vec![("theme.apps.kitty", Value::Bool(false))]);
    assert_eq!(press(&mut s, at, &config), off);
}

/// At the top of the NZXT part's Presets group, where off leaves the
/// devices to another program.
#[test]
fn run_the_presets_sets_nzxt_control() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let at = control(&mut s, "nzxt.control");
    let off = Response::Change(vec![("nzxt.control", Value::Bool(false))]);
    assert_eq!(press(&mut s, at, &config), off);
    (row("nzxt.control").set)(&mut config, &Value::Bool(false));
    assert!(!config.nzxt.control);
}

/// Each of its three segments sets its style, which the row then reads
/// back from the settings, so that the segment chosen shows lit: Drop's
/// last, which a press on changes nothing while it is the style.
#[test]
fn the_hover_s_style_row_sets_each_style() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, "hover.style"));
    assert_eq!(segments.len(), 3);
    let r = row("hover.style");
    for (i, word, style) in [
        (1, "underlined", HoverStyle::Underlined),
        (2, "outlined", HoverStyle::Outlined),
        (0, "drop", HoverStyle::Drop),
    ] {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![("hover.style", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.hover.style, style);
        assert_eq!((r.get)(&config), value);
    }
}

/// Each of its three segments sets how the window opens, in the words a
/// settings file takes, which the row then reads back, so that the segment
/// chosen shows lit: Maximized's last, the shipped way.
#[test]
fn the_opens_as_row_sets_each_way_the_window_opens() {
    use crate::config::SettingsWindow;
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, "settings.window"));
    assert_eq!(segments.len(), 3);
    let r = row("settings.window");
    assert_eq!(r.label, "Opens As");
    for (i, word, window) in [
        (1, "fullscreen", SettingsWindow::Fullscreen),
        (2, "normal", SettingsWindow::Normal),
        (0, "maximized", SettingsWindow::Maximized),
    ] {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![("settings.window", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.settings.window, window);
        assert_eq!((r.get)(&config), value);
    }
}

/// Each of its three segments sets its form, which the row then reads
/// back, so that the segment chosen shows lit: Card's last, the shipped
/// form, and no segment for the shell's, which `hover.form` doesn't take.
#[test]
fn the_hover_s_form_row_sets_each_form() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, "hover.form"));
    assert_eq!(segments.len(), 3);
    let r = row("hover.form");
    for (i, form) in [
        (0, HoverForm::Line),
        (2, HoverForm::Pictures),
        (1, HoverForm::Card),
    ] {
        let value = Value::Text(form.value().into());
        let set = Response::Change(vec![("hover.form", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.hover.form, form);
        assert_eq!((r.get)(&config), value);
    }
}

/// The shell's first, then the three forms, by the path of the widget's
/// look; and a row set to one sets the widget's look alone, which the
/// shell's segment sets back to none.
#[test]
fn a_widget_s_hover_row_sets_its_own_form_and_not_the_shell_s() {
    let path = "clock.look.hover";
    let mut s = Settings::default();
    let mut config = Config::default();
    let segments = targets(&show(&mut s, path));
    assert_eq!(segments.len(), 4);
    let r = row(path);
    for (i, word, form) in [
        (3, "pictures", Some(HoverForm::Pictures)),
        (1, "line", Some(HoverForm::Line)),
        (0, crate::config::SHELL, None),
    ] {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![(path, value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set, "{word}");
        (r.set)(&mut config, &value);
        assert_eq!(config.clock.look.hover, form);
        assert_eq!((r.get)(&config), value);
        assert_eq!(config.hover.form, Config::default().hover.form);
    }
}

/// Each chip sets the notifications' setting to its value, which the row
/// then reads back, so that the chip chosen shows lit.
#[test]
fn where_they_come_out_from_and_what_low_ones_do_take_each_chip() {
    use crate::config::{NotificationsFrom, Rule};
    let mut config = Config::default();
    let words = |path: &str| -> Vec<&'static str> {
        (row(path).control.options().into_iter())
            .map(|(_, word)| word)
            .collect()
    };
    let from = row("notifications.from");
    assert_eq!(words(from.path), ["bell", "middle", "start", "end"]);
    let places = [
        NotificationsFrom::Bell,
        NotificationsFrom::Middle,
        NotificationsFrom::Start,
        NotificationsFrom::End,
    ];
    for (word, place) in words(from.path).into_iter().zip(places).rev() {
        (from.set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.notifications.from, place);
        assert_eq!((from.get)(&config), Value::Text(word.into()));
    }
    let low = row("notifications.low");
    assert_eq!(words(low.path), ["show", "quietly", "never"]);
    let rules = [Rule::Show, Rule::Quietly, Rule::Never];
    for (word, rule) in words(low.path).into_iter().zip(rules).rev() {
        (low.set)(&mut config, &Value::Text(word.into()));
        assert_eq!(config.notifications.low, rule);
        assert_eq!((low.get)(&config), Value::Text(word.into()));
    }
}

/// Each segment sets its value, which the row then reads back from the
/// settings, so that the segment chosen shows lit: the shipped one's
/// last, which a press on changes nothing while it is the value.
#[test]
fn the_meter_rows_set_their_look_and_colour() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let styles = [
        (1, "rail", MeterStyle::Rail),
        (2, "duotone", MeterStyle::Duotone),
        (3, "broken", MeterStyle::Broken),
        (4, "ring", MeterStyle::Ring),
        (0, "slim", MeterStyle::Slim),
    ];
    let segments = targets(&show(&mut s, "widgets.meter_style"));
    assert_eq!(segments.len(), styles.len());
    let r = row("widgets.meter_style");
    for (i, word, style) in styles {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![("widgets.meter_style", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.widgets.meter_style, style);
        assert_eq!((r.get)(&config), value);
    }
    let segments = targets(&show(&mut s, "widgets.meter_color"));
    assert_eq!(segments.len(), 4);
    let r = row("widgets.meter_color");
    for (i, word) in [(1, "second"), (2, "text"), (3, "dimmed"), (0, "accent")] {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![("widgets.meter_color", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.widgets.meter_color, word);
        assert_eq!((r.get)(&config), value);
    }
}

#[test]
fn a_slider_shows_its_value_while_held_and_sets_it_let_go() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "bar.thickness");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    // Half way along, from 10 to 40, and then to the end.
    assert_eq!(s.held.map(|(_, _, v)| v), Some(37.0));
    assert!(s.drag((at.0 + 500.0, at.1 + 40.0), card()));
    let thickest = Response::Change(vec![("bar.thickness", Value::Number(64.0))]);
    assert_eq!(s.release(&config), thickest);
    assert!(!s.holding());
}

/// Do not disturb's morning, held in half hours, shows and is written as
/// the settings write a time of day.
#[test]
fn a_time_s_slider_shows_and_sets_it_as_hh_mm() {
    let path = "notifications.dnd.morning";
    let Control::Slider(slider) = row(path).control else {
        panic!("{path} is no slider");
    };
    assert_eq!(
        (slider.show(0.0), slider.show(6.5)),
        ("00:00".into(), "06:30".into())
    );
    let mut s = Settings::default();
    let config = Config::default();
    assert_eq!((row(path).get)(&config), Value::Number(8.0));
    let at = control(&mut s, path);
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    let held = s.held.map(|(_, _, v)| v).unwrap();
    assert_eq!((held * 2.0).fract(), 0.0, "{held}");
    assert!(s.drag((at.0 + 2000.0, at.1), card()));
    let latest = Response::Change(vec![(path, Value::Text("23:30".into()))]);
    assert_eq!(s.release(&config), latest);
}

/// Send a Test, which sends one through tonish's server and sets nothing;
/// it shows only while tonish serves them.
#[test]
fn the_test_button_sends_a_test() {
    use crate::widgets::notifications::server::{self, Serving};
    server::serve_as(Serving::Yes);
    let path = "notifications.~test";
    let mut s = Settings::default();
    let config = Config::default();
    // The preview over it is as high as the test notification, which it
    // lays out as the window is drawn.
    show(&mut s, path);
    drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let p = show(&mut s, path);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let word = written(&scene, "Send a Test", m().small()).unwrap_or_default();
    assert!(word.iter().any(|&r| inside(r, button_rect(&p))), "{word:?}");
    assert_eq!(
        press(&mut s, middle(button_rect(&p)), &config),
        Response::Nothing
    );
    let sent = server::history();
    let said: Vec<_> = sent
        .iter()
        .map(|n| (n.app.as_str(), n.summary.as_str()))
        .collect();
    assert_eq!(said, [("tonish", "A test notification")]);
    let off = Config {
        notifications: crate::config::NotificationsSettings {
            serve: false,
            ..config.notifications.clone()
        },
        ..config.clone()
    };
    s.take(&off);
    assert!(s.placed(size(), path).is_none());
}

/// A chip sets the sound itself, by its name in the sound theme, rather
/// than a setting of its own; Play plays the sound set, and sets nothing.
/// Which chips there are is the machine's, so it presses the one there is
/// after Off, with a file set that lights none.
#[test]
fn a_sound_s_chip_sets_it_and_play_plays_it() {
    use crate::widgets::notifications::sound::played;
    let folder = crate::testing::Folder::new("play-sound");
    let ding = folder.path().join("ding.oga");
    std::fs::write(&ding, b"").unwrap();
    let mut config = Config::default();
    config.notifications.sound = ding.display().to_string();
    let mut s = Settings::default();
    let at = control(&mut s, "notifications.~sounds");
    let offered = row("notifications.~sounds").control.options();
    let (_, name) = offered[1.min(offered.len() - 1)];
    let chosen = vec![("notifications.sound", Value::Text(name.into()))];
    assert_eq!(press(&mut s, at, &config), Response::Change(chosen));
    let path = "notifications.~play";
    // The preview over it is as high as the test notification, which it
    // lays out as the window is drawn.
    show_with(&mut s, size(), path, &config);
    drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let p = show_with(&mut s, size(), path, &config);
    let pressed = press(&mut s, middle(button_rect(&p)), &config);
    assert_eq!(pressed, Response::Nothing);
    assert_eq!(played(), [ding]);
}

/// Off, and only those of Message, Bell and Complete that the sound theme
/// has, in any data folder, in any of its formats.
#[test]
fn the_sound_s_chips_are_those_the_theme_has() {
    use crate::settings::widgets::notifications::sounds_offered;
    let folder = crate::testing::Folder::new("offered-sounds");
    let (home, system) = (folder.path().join("home"), folder.path().join("system"));
    let dirs = [home.clone(), system.clone()];
    assert_eq!(sounds_offered(&dirs), [("Off", "")]);
    let theme = |dir: &std::path::Path, file: &str| {
        let stereo = dir.join("sounds/freedesktop/stereo");
        std::fs::create_dir_all(&stereo).unwrap();
        std::fs::write(stereo.join(file), b"").unwrap();
    };
    theme(&system, "complete.wav");
    theme(&home, "bell.oga");
    theme(&home, "dialog-warning.oga");
    let offered = [("Off", ""), ("Bell", "bell"), ("Complete", "complete")];
    assert_eq!(sounds_offered(&dirs), offered);
}

/// The bar's Length held half way along, where it was pressed.
fn holding_the_length(s: &mut Settings, config: &Config) -> ((f32, f32), f32) {
    let at = control(s, "bar.length");
    assert_eq!(press(s, at, config), Response::Redraw);
    let v = s.held.map(|(_, _, v)| v).unwrap();
    assert!(v > 96.0 && v < SCREEN.0, "{v}");
    (at, v)
}

/// The monitor's length is a fraction at most scales, which a number would
/// keep only to three places, short of the monitor.
#[test]
fn the_bar_s_length_dragged_to_its_far_end_is_set_to_full() {
    let mut s = Settings::default();
    let config = Config::default();
    let (at, _) = holding_the_length(&mut s, &config);
    assert!(s.drag((at.0 + 2000.0, at.1), card()));
    let full = Response::Change(vec![("bar.length", Value::Number(0.0))]);
    assert_eq!(s.release(&config), full);
}

#[test]
fn the_bar_s_length_let_go_short_of_its_far_end_keeps_its_number() {
    let mut s = Settings::default();
    let config = Config::default();
    let (_, v) = holding_the_length(&mut s, &config);
    let length = Response::Change(vec![("bar.length", Value::Number(v))]);
    assert_eq!(s.release(&config), length);
}

#[test]
fn a_picker_opens_over_the_page_and_a_look_in_it_is_picked() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "controls");
    assert_eq!(press(&mut s, at, &config), Response::Redraw);
    assert_eq!(s.picking, Some(Kind::Family));
    // The second look, Wave, for all three.
    let [p0, _] = card();
    let wave = middle(look_rect(s.sheet(size()), Kind::Family, 1));
    let Response::Change(changes) = press(&mut s, wave, &config) else {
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
            .all(|(_, v)| *v == Value::Text("wave".into()))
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
    let mut s = Settings::default();
    show(&mut s, "controls");
    s.picking = Some(Kind::Family);
    let sheet @ [s0, s1] = s.sheet(size());
    for i in 0..Look::ALL.len() {
        let [a, b] = look_rect(sheet, Kind::Family, i);
        assert!(
            a.x >= s0.x && b.x <= s1.x && a.y >= s0.y && b.y <= s1.y,
            "{i}"
        );
        assert!(b.y - a.y >= 42.0 && b.x - a.x >= 110.0, "{a:?} {b:?}");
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
        clock: false,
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
        clock: false,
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
    // A length that spans the monitor, short of it by a rounding, is Full
    // too, as on the bar.
    let fraction = length.on((1422.2222, 800.0), Orientation::Horizontal);
    assert_eq!(
        (fraction.show(1422.222), fraction.share(1422.222)),
        ("Full".into(), 1.0)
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

/// Bar stands for the scheme's surface, as a frame or corners in its
/// colour take it, though no scheme's surface is its colour; every other
/// swatch shows its own.
#[test]
fn the_corners_bar_swatch_shows_the_scheme_s_surface() {
    let mut config = Config::default();
    config.corners.radius = 10.0;
    let mut s = Settings::default();
    let p = show_with(&mut s, size(), "corners.color", &config);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let Control::Colors(colors) = p.row.control else {
        panic!("the corners' colour is no row of swatches");
    };
    let shows = |name: &str, color: Rgba| {
        let i = (colors.iter().position(|(n, _)| *n == name)).unwrap_or_else(|| panic!("{name}"));
        let (_, r) = swatch(&p, i, colors.len());
        (scene.shapes.iter()).any(|s| s.color() == color && inside(s.bounds(), r))
    };
    let surface = Theme::builtin().surface;
    assert_eq!(surface, Rgba::from_hex(0x1c1c21, 1.0), "Tonish's");
    assert!(shows("Bar", surface), "Bar");
    assert!(shows("Black", Rgba::from_hex(0x000000, 1.0)), "Black");
}

#[test]
fn a_preset_sets_every_spring_at_once_and_its_arrow_drops_them_all() {
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "animation");
    // The second preset, which the default settings are not.
    let Response::Change(change) = press(&mut s, at, &config) else {
        panic!("no change");
    };
    assert_eq!(change, presets::MOTIONS.changes("Calm"));
    assert!(!change.iter().any(|(path, _)| *path == "animation.max_fps"));
    // The default preset is lit for the shipped settings, and a press on
    // it changes nothing.
    let row = row("animation");
    assert_eq!((row.get)(&config), Value::Text("Default".into()));
    let mut odd = config.clone();
    odd.animation.wobble.amount = 0.7;
    assert_eq!((row.get)(&odd), Value::Text(CUSTOM.into()));
    // Its arrow, in a window without the room for the card, shows for any
    // spring the panel set, and drops all of them, but not the frames a
    // second, which no preset sets.
    let mut changes = Changes::default();
    changes.set("animation.wobble.amount", Value::Number(2.0));
    let p = show_on(&mut s, FLOATING, "animation");
    let arrow = amid(arrow_rect(&p));
    let floating = window(FLOATING);
    let Response::Unset(paths) = s.press(arrow, floating, &config, SCREEN, &changes) else {
        panic!("no unset");
    };
    assert_eq!(paths, presets::MOTIONS.paths());
    assert!(paths.contains(&"animation.wobble.amount"));
    assert!(!paths.contains(&"animation.max_fps"));
}

/// In a window without the room for the card beside the column, which
/// has the Reset where there is.
#[test]
fn an_arrow_before_a_changed_setting_drops_its_change() {
    let mut s = Settings::default();
    let config = Config::default();
    let floating = window(FLOATING);
    let p = show_on(&mut s, FLOATING, "widgets.capsule.show");
    let at = amid(toggle_rect(&p));
    let arrow = amid(arrow_rect(&p));
    // Only once the panel has changed it.
    assert_eq!(
        s.press(arrow, floating, &config, SCREEN, &none()),
        Response::Nothing
    );
    assert!(s.pressable(arrow, floating, &some()));
    assert_eq!(
        s.press(arrow, floating, &config, SCREEN, &some()),
        Response::Unset(vec!["widgets.capsule.show"])
    );
    // The control itself still sets it.
    assert!(matches!(
        s.press(at, floating, &config, SCREEN, &some()),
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
            clock: false,
        }
        .show(v)
    };
    assert_eq!(shown(0.25, "s", 0.75), "0.75 s");
    assert_eq!(shown(0.25, "s", 2.0), "2.00 s");
    assert_eq!(shown(0.5, "px", 1.5), "1.5 px");
    assert_eq!(shown(1.0, "px", 12.0), "12 px");
    assert_eq!(shown(0.05, "", 1.25), "1.25");
}

/// The icons' picker of `kind`, opened from the button of the row it sets.
fn picking(kind: Kind, config: &Config) -> Settings {
    let (Kind::Icons(path) | Kind::IconSet(path)) = kind else {
        panic!("{kind:?} sets no row of its own");
    };
    let mut s = Settings::default();
    let at = control(&mut s, path);
    assert_eq!(press(&mut s, at, config), Response::Redraw);
    assert_eq!(s.picking, Some(kind));
    s
}

/// The icons the open picker drew, over those of the page under it, which
/// are drawn with the picker closed too.
fn on_picker(s: &mut Settings, config: &Config) -> Vec<Drawn> {
    let (_, mut icons) = drawn_on(s, config, &none(), IconSet::Tonish);
    let open = s.picking.take();
    let (_, page) = drawn_on(s, config, &none(), IconSet::Tonish);
    s.picking = open;
    for d in page {
        let under = icons.iter().position(|i| *i == d).unwrap();
        icons.remove(under);
    }
    icons
}

/// The icons drawn inside option `i`'s box of the open picker.
fn samples(s: &Settings, kind: Kind, i: usize, icons: &[Drawn]) -> Vec<Drawn> {
    let [a, b] = look_rect(s.sheet(size()), kind, i);
    (icons.iter())
        .filter(|d| (a.x..b.x).contains(&d.center.x) && (a.y..b.y).contains(&d.center.y))
        .copied()
        .collect()
}

#[test]
fn picking_an_icon_style_writes_it() {
    let config = Config::default();
    let mut s = picking(STYLES, &config);
    let glow = IconStyle::ALL.iter().position(|&st| st == IconStyle::Glow);
    let at = middle(look_rect(s.sheet(size()), STYLES, glow.unwrap()));
    let glow = Response::Change(vec![("icons.style", Value::Text("glow".into()))]);
    assert_eq!(press(&mut s, at, &config), glow);
    assert_eq!(s.picking, None);
}

#[test]
fn picking_an_icon_set_writes_it() {
    let config = Config::default();
    let mut s = picking(Kind::IconSet(ICON_SET), &config);
    let picon = IconSet::ALL.iter().position(|&set| set == IconSet::Picon);
    let at = middle(look_rect(
        s.sheet(size()),
        Kind::IconSet(ICON_SET),
        picon.unwrap(),
    ));
    let picon = Response::Change(vec![("icons.set", Value::Text("picon".into()))]);
    assert_eq!(press(&mut s, at, &config), picon);
    assert_eq!(s.picking, None);
}

/// The shell's first, then each of its own, by the path of the widget's
/// look; and a row set to one sets the widget's look alone.
#[test]
fn a_widget_s_picker_sets_its_own_set_and_not_the_shell_s() {
    let solar = IconSet::Lucide.value();
    let glow = IconStyle::Glow.value();
    let set = IconSet::ALL.iter().position(|s| s.value() == solar);
    let style = IconStyle::ALL.iter().position(|s| s.value() == glow);
    for (path, kind, value, at) in [
        (
            "clock.look.icons.set",
            Kind::IconSet("clock.look.icons.set"),
            solar,
            set,
        ),
        (
            "clock.look.icons.style",
            Kind::Icons("clock.look.icons.style"),
            glow,
            style,
        ),
    ] {
        let mut config = Config::default();
        assert_eq!(kind.option_name(0), SHELLS);
        for (i, word) in [(0, crate::config::SHELL), (1 + at.unwrap(), value)] {
            let mut s = picking(kind, &config);
            let at = middle(look_rect(s.sheet(size()), kind, i));
            let set = Response::Change(vec![(path, Value::Text(word.into()))]);
            assert_eq!(press(&mut s, at, &config), set, "{path} {i}");
        }
        (row(path).set)(&mut config, &Value::Text(value.into()));
        assert_eq!((row(path).get)(&config), Value::Text(value.into()));
        let (shell, icons) = (Config::default().icons, &config.icons);
        assert_eq!((icons.set, icons.style), (shell.set, shell.style), "{path}");
    }
    let (set, style) = (IconSet::ALL.len(), IconStyle::ALL.len());
    assert_eq!(Kind::IconSet("clock.look.icons.set").count(), set + 1);
    assert_eq!(Kind::IconSet(ICON_SET).count(), set);
    assert_eq!(Kind::Icons("clock.look.icons.style").count(), style + 1);
}

#[test]
fn the_icon_picker_rings_the_style_set() {
    let mut config = Config::default();
    config.icons.style = IconStyle::Filled;
    let mut s = picking(STYLES, &config);
    let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let accent = Theme::builtin().primary.alpha(1.0);
    let sheet = s.sheet(size());
    for (i, style) in IconStyle::ALL.into_iter().enumerate() {
        let [a, b] = look_rect(sheet, STYLES, i);
        let ringed = (scene.shapes.iter()).any(|shape| {
            let [p, q] = shape.bounds();
            let near = |u: f32, v: f32| (u - v).abs() <= 1.0;
            shape.color() == accent
                && near(p.x, a.x)
                && near(p.y, a.y)
                && near(q.x, b.x)
                && near(q.y, b.y)
        });
        assert_eq!(ringed, style == IconStyle::Filled, "{style:?}");
    }
}

#[test]
fn the_icon_size_at_zero_reads_text() {
    let Control::Slider(slider) = row("icons.size").control else {
        panic!("not the icons' size");
    };
    assert_eq!(
        (slider.show(0.0), slider.show(16.5)),
        ("Text".into(), "16.5 px".into())
    );
    // Held past its start, it lets go at 0, which is the text's size.
    let mut s = Settings::default();
    let config = Config::default();
    let at = control(&mut s, "icons.size");
    press(&mut s, at, &config);
    assert!(s.drag((at.0 - 1000.0, at.1), card()));
    let text = Response::Change(vec![("icons.size", Value::Number(0.0))]);
    assert_eq!(s.release(&config), text);
}

#[test]
fn choosing_an_icon_colour_writes_it() {
    let mut s = Settings::default();
    let config = Config::default();
    let p = show(&mut s, "icons.color");
    let segments = targets(&p);
    assert_eq!(segments.len(), 4);
    for (i, value) in [(1, "dimmed"), (2, "accent"), (3, "second")] {
        let at = middle(segments[i].1);
        let chosen = Response::Change(vec![("icons.color", Value::Text(value.into()))]);
        assert_eq!(press(&mut s, at, &config), chosen);
    }
    let mut accent = config.clone();
    (row("icons.color").set)(&mut accent, &Value::Text("accent".into()));
    assert_eq!(accent.icons.color, "accent");
}

/// The badges' roundness, a share, their outline, their size, a share of
/// their icon, their ring and their offset, in pixels, each a slider that
/// lets go at its end. The outline shows while the badges are outlined.
#[test]
fn the_icons_rows_read_and_set_the_badges() {
    let mut shipped = Config::default();
    shipped.icons.badge_style = BadgeStyle::Outlined;
    let mut config = shipped.clone();
    for (path, range, at, text) in [
        ("icons.badge_outline", (0.5, 3.0, 0.1), 1.2, "1.2 px"),
        ("icons.badge_roundness", (0.0, 1.0, 0.05), 1.0, "1.00"),
        ("icons.badge_size", (0.3, 0.7, 0.05), 0.62, "0.62 ×"),
        ("icons.badge_border", (0.0, 3.0, 0.1), 1.3, "1.3 px"),
        ("icons.badge_offset", (-3.0, 6.0, 0.5), 0.0, "0.0 px"),
    ] {
        let mut s = Settings::default();
        let Control::Slider(slider) = row(path).control else {
            panic!("{path} is no slider");
        };
        assert_eq!((slider.min, slider.max, slider.step), range, "{path}");
        assert_eq!((row(path).get)(&shipped), Value::Number(at), "{path}");
        assert_eq!(slider.show(at), text);
        let track = targets(&show_with(&mut s, size(), path, &shipped));
        let at = middle(track[0].1);
        press(&mut s, at, &shipped);
        assert!(s.drag((at.0 + 1000.0, at.1), card()));
        let most = Response::Change(vec![(path, Value::Number(range.1))]);
        assert_eq!(s.release(&shipped), most, "{path}");
        (row(path).set)(&mut config, &Value::Number(range.1));
        assert_eq!((row(path).get)(&config), Value::Number(range.1), "{path}");
    }
    let icons = &config.icons;
    let set = (icons.badge_outline, icons.badge_roundness, icons.badge_size);
    assert_eq!(set, (3.0, 1.0, 0.7));
    assert_eq!((icons.badge_border, icons.badge_offset), (3.0, 6.0));
}

/// Each segment sets its corner or its style, which the row then reads
/// back from the settings, so that the segment chosen shows lit: the
/// shipped one's last, which a press on changes nothing while it is the
/// value.
#[test]
fn the_badges_corner_and_style_rows_set_each_corner_and_style() {
    let mut s = Settings::default();
    let mut config = Config::default();
    let corners = [
        (0, "top_left", BadgeCorner::TopLeft),
        (1, "top_right", BadgeCorner::TopRight),
        (2, "bottom_left", BadgeCorner::BottomLeft),
        (3, "bottom_right", BadgeCorner::BottomRight),
    ];
    let segments = targets(&show(&mut s, "icons.badge_corner"));
    assert_eq!(segments.len(), corners.len());
    let r = row("icons.badge_corner");
    for (i, word, corner) in corners {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![("icons.badge_corner", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.icons.badge_corner, corner);
        assert_eq!((r.get)(&config), value);
    }
    let styles = [
        (1, "outlined", BadgeStyle::Outlined),
        (2, "symbol", BadgeStyle::Symbol),
        (0, "filled", BadgeStyle::Filled),
    ];
    let segments = targets(&show(&mut s, "icons.badge_style"));
    assert_eq!(segments.len(), styles.len());
    let r = row("icons.badge_style");
    for (i, word, style) in styles {
        let value = Value::Text(word.into());
        let set = Response::Change(vec![("icons.badge_style", value.clone())]);
        assert_eq!(press(&mut s, middle(segments[i].1), &config), set);
        (r.set)(&mut config, &value);
        assert_eq!(config.icons.badge_style, style);
        assert_eq!((r.get)(&config), value);
    }
}

#[test]
fn the_icon_picker_is_no_wider_than_its_boxes() {
    for kind in [STYLES, Kind::IconSet(ICON_SET)] {
        let s = picking(kind, &Config::default());
        let [s0, s1] = s.sheet(size());
        let (x0, x1) = s.column(size());
        assert!(s1.x - s0.x < x1 - x0, "{kind:?} spans the column");
        let boxes: Vec<_> = (0..kind.count())
            .map(|i| look_rect([s0, s1], kind, i))
            .collect();
        let left = boxes.iter().fold(f32::MAX, |x, [a, _]| x.min(a.x));
        let right = boxes.iter().fold(f32::MIN, |x, [_, b]| x.max(b.x));
        assert!((left - s0.x - 10.0).abs() < 0.5 && (s1.x - right - 10.0).abs() < 0.5);
    }
}

/// Each box's name and its five samples, which a name too long for the
/// box would run under.
#[test]
fn every_box_of_the_icon_picker_holds_its_name_and_samples() {
    for kind in [STYLES, Kind::IconSet(ICON_SET)] {
        let config = Config::default();
        let mut s = picking(kind, &config);
        let shapes = on_sheet(&mut s, &config);
        let icons = on_picker(&mut s, &config);
        let sheet = s.sheet(size());
        for i in 0..kind.count() {
            let [a, b] = look_rect(sheet, kind, i);
            let inside = |[p, q]: [Point; 2]| {
                p.x >= a.x - 1.0 && q.x <= b.x + 1.0 && p.y >= a.y - 1.0 && q.y <= b.y + 1.0
            };
            let samples = samples(&s, kind, i, &icons);
            assert_eq!(samples.len(), 5, "{kind:?} {i}");
            for d in samples {
                let (c, r) = (d.center, d.side / 2.0);
                let square = [Point::new(c.x - r, c.y - r), Point::new(c.x + r, c.y + r)];
                assert!(inside(square), "{kind:?} {i}: {:?}", d.symbol);
            }
            // Whatever else has its middle in the box, its name's glyphs,
            // but for the box itself and the sheet under them all.
            for &[p, q] in &shapes {
                let mid = Point::new((p.x + q.x) / 2.0, (p.y + q.y) / 2.0);
                let covers =
                    p.x <= a.x + 1.0 && p.y <= a.y + 1.0 && q.x >= b.x - 1.0 && q.y >= b.y - 1.0;
                let within = (a.x..b.x).contains(&mid.x) && (a.y..b.y).contains(&mid.y);
                assert!(
                    covers || !within || inside([p, q]),
                    "{kind:?} {i}: {p:?} {q:?} past {a:?} {b:?}"
                );
            }
        }
    }
}

/// The bounds of what the open picker drew, over what the page under it
/// draws with the picker closed too.
fn on_sheet(s: &mut Settings, config: &Config) -> Vec<[Point; 2]> {
    let key = |shape: &dyn renderer::Shape| (shape.bounds(), shape.color());
    let (open, _) = drawn_on(s, config, &none(), IconSet::Tonish);
    let picking = s.picking.take();
    let (page, _) = drawn_on(s, config, &none(), IconSet::Tonish);
    s.picking = picking;
    let mut shapes: Vec<_> = open.shapes.iter().map(|s| key(s.as_ref())).collect();
    for under in page.shapes.iter().map(|s| key(s.as_ref())) {
        if let Some(at) = shapes.iter().position(|s| *s == under) {
            shapes.remove(at);
        }
    }
    shapes.into_iter().map(|(bounds, _)| bounds).collect()
}

/// As wide as the column, with as many looks to a line as fit 240 wide,
/// from two to six: the icons' pickers are sized to their boxes, but the
/// controls' are not.
#[test]
fn the_controls_pickers_keep_their_size() {
    for kind in [Kind::Family, Kind::Slider, Kind::Toggle, Kind::Choice] {
        for w in 300..=2400 {
            let w = w as f32;
            assert_eq!(picker_width(kind, w), w, "{kind:?} at {w}");
            let across = ((w - 20.0 + 8.0) / 240.0).floor().clamp(2.0, 6.0) as usize;
            let lines = Look::ALL.len().div_ceil(across) as f32;
            let high = 30.0 + lines * 84.0 + (lines - 1.0) * 6.0 + 10.0;
            assert_eq!(picker_height(kind, w), high, "{kind:?} at {w}");
        }
    }
}

/// Every box draws its samples in its own set, in the style chosen.
#[test]
fn the_set_picker_shows_each_set_in_its_own_hand() {
    let mut config = Config::default();
    config.icons.style = IconStyle::Glow;
    let mut s = picking(Kind::IconSet(ICON_SET), &config);
    let icons = on_picker(&mut s, &config);
    for (i, set) in IconSet::ALL.into_iter().enumerate() {
        let samples = samples(&s, Kind::IconSet(ICON_SET), i, &icons);
        assert!(!samples.is_empty(), "{set:?}");
        for d in samples {
            assert_eq!((d.set, d.style), (set, IconStyle::Glow), "{set:?}");
        }
    }
}

/// Every box draws its samples in the set applied, in its own style.
#[test]
fn the_styles_samples_are_drawn_in_the_applied_set() {
    for set in [IconSet::Tonish, IconSet::Picon, IconSet::GlyphsPoly] {
        let mut config = Config::default();
        config.icons.set = set;
        let mut s = picking(STYLES, &config);
        let icons = on_picker(&mut s, &config);
        for (i, style) in IconStyle::ALL.into_iter().enumerate() {
            let samples = samples(&s, STYLES, i, &icons);
            assert!(!samples.is_empty(), "{style:?} in {set:?}");
            for d in samples {
                assert_eq!((d.set, d.style), (set, style), "{style:?}");
            }
        }
    }
}

// ── The styles a set leaves nothing to ───────────────────────────────────────

/// The picker of the shell's icon style.
const STYLES: Kind = Kind::Icons(ICON_STYLE);

/// The shell's style picker, open with `set` applied and `chosen` its
/// style.
fn styles_in(set: IconSet, chosen: IconStyle) -> (Config, Settings) {
    let mut config = Config::default();
    (config.icons.set, config.icons.style) = (set, chosen);
    let s = picking(STYLES, &config);
    (config, s)
}

/// Which options of the open style picker show dimmed: their samples at
/// less than half the strength of the chosen one's.
fn dim(s: &mut Settings, config: &Config) -> Vec<bool> {
    let icons = on_picker(s, config);
    let strength = |i: usize| samples(s, STYLES, i, &icons)[0].color.a;
    let chosen = strength(STYLES.chosen(config).unwrap());
    (0..STYLES.count())
        .map(|i| strength(i) < chosen / 2)
        .collect()
}

/// A set's drawings take Glow's halo and no other style, so with one
/// applied only Glow shows at full strength beside the chosen style, and
/// Line, the way back from Glow. Which do is the set's alone: but for the
/// chosen one, it never changes with the choice, so that no style can be
/// pressed at one time and not at another.
#[test]
fn with_a_set_every_style_but_line_glow_and_the_chosen_one_is_dimmed() {
    let halo = |set: &IconSet| *set != IconSet::Tonish && !set.keeps_colours();
    let mut sets = 0;
    for set in IconSet::ALL.into_iter().filter(halo) {
        for chosen in IconStyle::ALL {
            let (config, mut s) = styles_in(set, chosen);
            let want: Vec<bool> = (IconStyle::ALL.iter())
                .map(|&style| {
                    style != chosen && !matches!(style, IconStyle::Line | IconStyle::Glow)
                })
                .collect();
            assert_eq!(dim(&mut s, &config), want, "{set:?} with {chosen:?}");
        }
        sets += 1;
    }
    assert_eq!(sets, IconSet::ALL.len() - 2);
}

/// Glyphs Poly takes no halo either, so no style changes what it draws.
#[test]
fn a_set_in_its_own_colours_dims_every_style_but_the_chosen_one() {
    let set = IconSet::GlyphsPoly;
    assert!(set.keeps_colours());
    for chosen in IconStyle::ALL {
        let (config, mut s) = styles_in(set, chosen);
        let want: Vec<bool> = IconStyle::ALL.iter().map(|&s| s != chosen).collect();
        assert_eq!(dim(&mut s, &config), want, "{chosen:?}");
    }
}

#[test]
fn with_tonish_s_own_icons_no_style_is_dimmed() {
    for chosen in IconStyle::ALL {
        let (config, mut s) = styles_in(IconSet::Tonish, chosen);
        assert_eq!(dim(&mut s, &config), [false; 8], "{chosen:?}");
    }
}

/// Whatever shows dimmed takes no press, which leaves the picker open for
/// a style that does; every other is written and closes it.
#[test]
fn a_dimmed_style_takes_no_press_and_every_other_is_written() {
    let (mut dimmed, mut written) = (0, 0);
    for set in IconSet::ALL {
        for chosen in [IconStyle::Line, IconStyle::Bold, IconStyle::Glow] {
            let (config, mut s) = styles_in(set, chosen);
            let dim = dim(&mut s, &config);
            for (i, style) in IconStyle::ALL.into_iter().enumerate() {
                let mut s = picking(STYLES, &config);
                let at = middle(look_rect(s.sheet(size()), STYLES, i));
                let pressed = press(&mut s, at, &config);
                let of = format!("{style:?} in {set:?} with {chosen:?}");
                if dim[i] {
                    assert_eq!(pressed, Response::Nothing, "{of}");
                    assert_eq!(s.picking, Some(STYLES), "{of}");
                    dimmed += 1;
                } else {
                    let value = Value::Text(style.value().into());
                    let change = Response::Change(vec![("icons.style", value)]);
                    assert_eq!(pressed, change, "{of}");
                    assert_eq!(s.picking, None, "{of}");
                    written += 1;
                }
            }
        }
    }
    assert!(
        dimmed > 0 && written > 0,
        "{dimmed} dimmed, {written} written"
    );
}

/// The shell's option is a widget's way back from a style of its own, so
/// it shows whole and takes a press whatever set is applied and whatever
/// style the shell has, also one the set draws as it draws Line.
#[test]
fn the_shell_s_option_in_a_widget_s_style_picker_is_never_dimmed() {
    let path = "clock.look.icons.style";
    let kind = Kind::Icons(path);
    for set in IconSet::ALL {
        for shell in [IconStyle::Line, IconStyle::Bold, IconStyle::Glow] {
            let mut config = Config::default();
            (config.icons.set, config.icons.style) = (set, shell);
            let own = Value::Text(IconStyle::Duotone.value().into());
            (row(path).set)(&mut config, &own);
            let chosen = kind.chosen(&config).unwrap();
            assert_ne!(chosen, 0, "the clock has a style of its own");
            let of = format!("{set:?} with the shell's {shell:?}");
            let mut s = picking(kind, &config);
            let icons = on_picker(&mut s, &config);
            let strength = |i: usize| samples(&s, kind, i, &icons)[0].color.a;
            assert_eq!(strength(0), strength(chosen), "{of}");
            let at = middle(look_rect(s.sheet(size()), kind, 0));
            let back = Value::Text(crate::config::SHELL.into());
            let change = Response::Change(vec![(path, back)]);
            assert_eq!(press(&mut s, at, &config), change, "{of}");
            assert_eq!(s.picking, None, "{of}");
        }
    }
}

/// The pointer lights the box of a style it can press, and leaves a dimmed
/// one as it lies.
#[test]
fn a_dimmed_style_does_not_light_under_the_pointer() {
    let (config, mut s) = styles_in(IconSet::Lucide, IconStyle::Line);
    let sheet = s.sheet(size());
    let rect_of = |style: IconStyle| {
        let i = IconStyle::ALL.iter().position(|&s| s == style).unwrap();
        look_rect(sheet, STYLES, i)
    };
    // How strongly a style's box is filled, under its name and samples.
    let fill = |s: &mut Settings, [a, b]: [Point; 2]| {
        let (scene, _) = drawn_on(s, &config, &none(), IconSet::Tonish);
        let near = |u: f32, v: f32| (u - v).abs() <= 1.0;
        let filled = (scene.shapes.iter()).find(|shape| {
            let [p, q] = shape.bounds();
            near(p.x, a.x) && near(p.y, a.y) && near(q.x, b.x) && near(q.y, b.y)
        });
        filled.unwrap().color().a
    };
    let (bold, glow) = (rect_of(IconStyle::Bold), rect_of(IconStyle::Glow));
    let (bold_unlit, glow_unlit) = (fill(&mut s, bold), fill(&mut s, glow));
    s.hover(Some(middle(glow)), card(), &none());
    assert_eq!(s.hovered, Some(Hit::Look(7)));
    assert!(fill(&mut s, glow) > glow_unlit, "Glow, which Lucide takes");
    s.hover(Some(middle(bold)), card(), &none());
    assert_eq!(s.hovered, Some(Hit::Look(2)));
    assert_eq!(fill(&mut s, bold), bold_unlit, "Bold, which it doesn't");
}

/// The number before each name counts the options, and is no key: no key
/// picks a style, so none can pick a dimmed one. Escape closes the picker.
#[test]
fn the_style_picker_takes_no_key_but_escape() {
    let (_, mut s) = styles_in(IconSet::Lucide, IconStyle::Line);
    let digits = ('0'..='9').map(Key::Char);
    for key in digits.chain([Key::Enter, Key::Up, Key::Down]) {
        assert_eq!(s.key(key), None, "{key:?}");
        assert_eq!(s.picking, Some(STYLES), "{key:?}");
    }
    assert_eq!(s.key(Key::Escape), Some(Response::Redraw));
    assert_eq!(s.picking, None);
}

/// Beside the picker's name, while a set other than tonish's own is
/// applied.
#[test]
fn the_style_picker_says_what_the_applied_set_takes() {
    let said = |set: IconSet, note: &str| {
        let (config, mut s) = styles_in(set, IconStyle::Line);
        let (scene, _) = drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        written(&scene, note, m().small()).is_some_and(|at| !at.is_empty())
    };
    assert!(said(IconSet::Lucide, "Lucide takes only Glow's halo"));
    assert!(said(IconSet::GlyphsPoly, "Glyphs Poly takes no style"));
    assert!(!said(IconSet::Tonish, "tonish takes only Glow's halo"));
    assert!(!said(IconSet::Tonish, "tonish takes no style"));
}

// ── A choice's segments ──────────────────────────────────────────────────────

/// Corner, the choice with the widest words, whose four don't fit
/// [`SEGMENT`] in the sans-serif fonts machines have.
const CORNER_ROW: &str = "icons.badge_corner";

/// Each as wide as the widest of its choice's words needs, with room either
/// side, or [`SEGMENT`] where that is more, at the monitor's size, where
/// every choice has the room.
#[test]
fn a_choice_s_segments_hold_its_widest_word() {
    let config = Config::default();
    let mut wider = 0;
    for (a, area) in AREAS.iter().enumerate() {
        let mut s = showing(a, 0, &config);
        drawn_on(&mut s, &config, &none(), IconSet::Tonish);
        for p in (s.rows(SCREEN).into_iter()).filter(|p| segmented(p.row.control)) {
            let options = p.row.control.options();
            let widest = with_pen(|pen| {
                (options.iter())
                    .map(|(word, _)| pen.width(word, crate::looks::WORD))
                    .fold(0.0, f32::max)
            });
            let want = SEGMENT.max(widest + 2.0 * SEGMENT_PAD);
            // The layout sums the same widths in another order.
            let near = |got: f32| (got - want).abs() < 1e-3;
            assert!(
                near(p.segment),
                "{} in {}: {}",
                p.row.path,
                area.name,
                p.segment
            );
            let [a, b] = segment_rect(&p, 0, options.len());
            assert!(near(b.x - a.x), "{}: {}", p.row.path, b.x - a.x);
            wider += usize::from(want > SEGMENT);
        }
    }
    assert!(wider > 0, "no choice's word is wider than a segment");
}

/// Into the room its label leaves, and still ending at the group's inset,
/// where a press on a segment lands on the one drawn.
#[test]
fn a_choice_wider_than_its_share_starts_further_in() {
    let config = Config::default();
    let mut s = Settings::default();
    show_on(&mut s, SCREEN, CORNER_ROW);
    drawn_on(&mut s, &config, &none(), IconSet::Tonish);
    let p = show_on(&mut s, SCREEN, CORNER_ROW);
    let n = p.row.control.options().len();
    let end = p.group[1].x - m().inset();
    assert!(p.segment > SEGMENT, "{}", p.segment);
    let [first, _] = segment_rect(&p, 0, n);
    let [_, last] = segment_rect(&p, n - 1, n);
    assert_eq!(last.x, end);
    assert!(first.x < end - n as f32 * SEGMENT, "{}", first.x);
    for i in 0..n {
        let at = amid(segment_rect(&p, i, n));
        assert_eq!(
            s.hit(at, SCREEN, &none()),
            Some(Hit::Segment(CORNER_ROW, i))
        );
    }
}

/// From the least window to the monitor's width, each choice's segments
/// start past its label and the room of the arrow before them, as narrow
/// as that leaves them.
#[test]
fn no_choice_runs_into_its_label_at_any_width() {
    let config = Config::default();
    let mut seen = 0;
    for width in (420..1920).step_by(100).chain([1920]) {
        let size = (width as f32, 700.0);
        for (a, area) in AREAS.iter().enumerate() {
            let mut s = showing(a, 0, &config);
            drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
            for p in s.rows(size) {
                if !segmented(p.row.control) || p.row.label.is_empty() {
                    continue;
                }
                let label = label_x(&p) + s.widths[p.row.label];
                let n = p.row.control.options().len();
                let [first, _] = segment_rect(&p, 0, n);
                let [arrow, end] = arrow_rect(&p);
                let of = format!("{} of {} in {size:?}", p.row.path, area.name);
                assert!(
                    arrow.x >= label + ARROW_GAP - 0.01,
                    "{of}: {label} {}",
                    arrow.x
                );
                assert!(first.x >= end.x, "{of}");
                seen += 1;
            }
        }
    }
    assert!(seen > 200, "{seen}");
}

/// In the least window, Corner's widest word, Bottom Right, has less room
/// than at the monitor's size, and is cut short with an ellipsis within its
/// segment where the machine's font is too wide for that room, as DejaVu
/// Sans is, rather than run into the next; at the monitor's size it shows
/// whole.
#[test]
fn in_a_narrow_window_a_choice_s_words_are_cut_short() {
    let config = Config::default();
    let word = "Bottom Right";
    let width = with_pen(|pen| pen.width(word, crate::looks::WORD));
    let mut rooms = Vec::new();
    for size in [(420.0, 700.0), SCREEN] {
        let mut s = Settings::default();
        show_on(&mut s, size, CORNER_ROW);
        drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
        let p = show_on(&mut s, size, CORNER_ROW);
        let (scene, _) = drawn_in(&mut s, size, &config, &none(), IconSet::Tonish);
        let room = p.segment - 2.0 * SEGMENT_PAD_LEAST;
        rooms.push(room);
        let cut =
            with_pen(|pen| pen.fit_in(crate::fonts::Family::Sans, word, room, crate::looks::WORD));
        let whole = width <= room;
        assert_eq!(cut == word, whole, "{size:?}: {cut}");
        assert!(whole || cut.ends_with('…'), "{size:?}: {cut}");
        assert!(whole || size != SCREEN, "shows whole on the monitor");
        let Some(at) = written(&scene, &cut, crate::looks::WORD) else {
            continue;
        };
        let [a, b] = segment_rect(&p, 3, 4);
        let box_ = rect(
            a.x + SEGMENT_PAD_LEAST,
            a.y - 20.0,
            b.x - SEGMENT_PAD_LEAST,
            b.y + 20.0,
        );
        assert!(
            at.iter().any(|r| inside(*r, box_)),
            "{size:?}: {at:?} {box_:?}"
        );
    }
    assert!(rooms[0] < rooms[1], "{rooms:?}");
}
