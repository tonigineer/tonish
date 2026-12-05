//! The NZXT widget's panel and hover in the shell: the panel's button to
//! the settings, the hover following the devices as they are read, and
//! what the shell has the thread follow. The devices are what a test
//! stands in for the thread, which never starts.

use super::*;
use crate::panel::Component;
use crate::shell::hover::HOVER;
use crate::widgets::nzxt::{self, KrakenState, NAME, Running, State, Want};
use crate::widgets::powermode::{self, Mode};

/// The widget at the bar's end, before the clock.
const NZXT: &str = r#"return { widgets = { right = { "nzxt", "clock" } } }"#;

/// A Kraken read at `liquid` °C, running balanced's preset.
fn read_at(liquid: f32) -> State {
    let speed = |rpm, duty| nzxt::Speed { rpm, duty };
    State {
        looked: true,
        kraken: Some(KrakenState {
            name: "Kraken 2023 Elite",
            side: 640,
            status: Some(nzxt::Status {
                liquid,
                pump: speed(2000, 60.0),
                fan: speed(900, 40.0),
            }),
        }),
        running: Some(Running {
            mode: Mode::Balanced,
            by: nzxt::By::PowerMode,
        }),
        ..State::default()
    }
}

/// On the monitor the panel opened on, at the NZXT part, where each mode's
/// preset is set.
#[test]
fn the_panel_s_button_opens_the_settings_at_the_nzxt_part() {
    powermode::stand_in();
    nzxt::stand_in(Some(read_at(30.0)));
    let mut shell = shell_on_dp1(NZXT);
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    assert!(shell.shows(Content::Widget(NAME)));
    let [p0, _] = shell.popup.as_ref().unwrap().rect();
    let m = &shell.monitors[&OutputId(1)];
    let widget = (m.panel(panel_surface_id()).unwrap().components.iter())
        .find_map(|c| match c {
            Component::Nzxt(n) => Some(n),
            _ => None,
        })
        .unwrap();
    let at = widget.settings_button(p0);
    shell.pressed(POPUP, (at.x, at.y), Button::Left);
    shell.released(POPUP, (at.x, at.y), Button::Left);
    assert!(shell.window().is_some());
    assert_eq!(shell.settings.showing(), ("System", "NZXT"));
    assert!(!shell.shows(Content::Widget(NAME)), "the panel folds");
}

/// The bar's panel, which the shipped settings and these hold first.
fn panel_surface_id() -> SurfaceId {
    SurfaceId(0)
}

/// As the thread reads the devices: drawn again and grown to what it says
/// now, still hanging from the bar's edge, rather than showing the readings
/// it opened with until it closes.
#[test]
fn the_hover_follows_the_readings_and_grows_to_them() {
    powermode::stand_in();
    nzxt::stand_in(None);
    let mut shell = shell_on_dp1(NZXT);
    let at = widget_on_bar(&mut shell, NAME);
    shell.moved(bar(), at);
    shell.resting.as_mut().unwrap().since = Instant::now() - HOVER;
    shell.to_redraw();
    assert_eq!(shell.content, Content::Hover(NAME));
    play(&mut shell, 1.0);
    let (_, top, _, bottom) = card_rect(&shell);
    nzxt::stand_in(Some(read_at(31.5)));
    shell.to_redraw();
    play(&mut shell, 1.0);
    let (_, top_now, _, bottom_now) = card_rect(&shell);
    assert_eq!(top_now, top, "hanging from the bar");
    assert!(bottom_now > bottom + 20.0, "{bottom} to {bottom_now}");
    let hover = (shell.monitors[&OutputId(1)].widget(panel_surface_id(), NAME))
        .and_then(|w| w.hover(&jiff::Zoned::now()))
        .unwrap();
    assert_eq!(hover.figures()[0], ("Liquid", "31.5 °C"));
}

// ── What the thread follows ─────────────────────────────────────────────────

/// On DP-1 and DP-3, each with its own `nzxt.sample`, 3 and 4 seconds, and
/// the widget on DP-3's bar where `widget` says.
fn on_both(widget: bool) -> Shell {
    let right = if widget {
        r#"{ "nzxt", "clock" }"#
    } else {
        r#"{ "clock" }"#
    };
    let source = format!(
        r#"local three = monitor.name ~= "DP-3"
        return {{ nzxt = {{ sample = if three then 3 else 4 }},
            widgets = {{ right = if three then {{ "clock" }} else {right} }} }}"#
    );
    let mut shell = Shell::new(source);
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    shell
}

/// The devices are one per machine, which follow their presets from
/// tonish's start: by the first monitor's settings, as the game mode
/// follows them.
#[test]
fn without_the_widget_the_nzxt_thread_follows_the_first_monitor_s_presets() {
    let shell = on_both(false);
    let first = shell.monitors[&DP1].config.nzxt.clone();
    assert_eq!(first.sample, 3.0);
    assert_eq!(nzxt::wanted(), Want::Presets(first));
}

/// By the settings of the bar that holds it, whichever monitor that is.
#[test]
fn the_widget_on_a_bar_has_the_nzxt_thread_read() {
    let shell = on_both(true);
    let holding = shell.monitors[&DP3].config.nzxt.clone();
    assert_eq!(holding.sample, 4.0);
    assert_eq!(nzxt::wanted(), Want::Readings(holding));
}

/// Whose active mode picks the preset, with neither the power mode's
/// widget nor the NZXT one; a machine without a device doesn't follow the
/// daemon for it.
#[test]
fn a_device_found_has_the_power_mode_followed() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert!(!powermode::followed());
    nzxt::stand_in(Some(read_at(30.0)));
    shell.to_redraw();
    assert!(powermode::followed());
    nzxt::stand_in(None);
    shell.to_redraw();
    assert!(!powermode::followed(), "once it is gone");
}

/// For another program that drives the devices, the thread rests, which
/// hands the Kraken its liquid curves back.
#[test]
fn with_control_off_and_no_widget_nothing_wants_the_nzxt_devices() {
    shell_on_dp1("return { nzxt = { control = false } }");
    assert_eq!(nzxt::wanted(), Want::Nothing);
}

/// For the bar's readings, which the thread takes without writing.
#[test]
fn with_control_off_the_widget_still_has_the_thread_read() {
    let source = r#"return { nzxt = { control = false }, widgets = { right = { "nzxt" } } }"#;
    let shell = shell_on_dp1(source);
    let settings = shell.monitors[&DP1].config.nzxt.clone();
    assert!(!settings.control);
    assert_eq!(nzxt::wanted(), Want::Readings(settings));
}

/// After those listed, in the order chosen, those it holds already left
/// out, and kept in `changes.luau`; past the most it holds, refused, with
/// why.
#[test]
fn the_files_chosen_join_the_list_once() {
    let saved = Saved::new(
        "nzxt-chosen",
        r#"return { nzxt = { pictures = { "~/a.png" } } }"#,
    );
    let mut shell = saved.shell();
    let pictures = |shell: &Shell| {
        shell
            .monitor(OutputId(1))
            .unwrap()
            .config
            .nzxt
            .pictures
            .clone()
    };
    let files = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect();
    shell.write_chosen("nzxt.pictures", files(&["~/c.gif", "~/a.png", "~/b.png"]));
    assert_eq!(pictures(&shell), ["~/a.png", "~/c.gif", "~/b.png"]);
    let kept = fs::read_to_string(saved.path().with_file_name(changes::FILE)).unwrap();
    assert!(
        kept.contains(r#""~/a.png", "~/c.gif", "~/b.png""#),
        "{kept}"
    );
    shell.write_chosen("nzxt.pictures", files(&["~/c.gif"]));
    assert_eq!(pictures(&shell).len(), 3, "none new");
    let many = (0..62).map(|i| format!("~/{i}.png")).collect();
    shell.write_chosen("nzxt.pictures", many);
    assert_eq!(pictures(&shell).len(), 3, "none of them");
    let why = crate::chooser::failed("nzxt.pictures").unwrap();
    assert!(why.contains("65 pictures, more than the 64"), "{why}");
}
