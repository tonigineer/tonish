//! The NZXT widget's panel and hover in the shell: the panel's button to
//! the settings, and the hover following the devices as they are read. The
//! devices are what a test stands in for the thread, which never starts.

use super::*;
use crate::panel::Component;
use crate::shell::hover::HOVER;
use crate::widgets::nzxt::{self, KrakenState, NAME, Running, State};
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
