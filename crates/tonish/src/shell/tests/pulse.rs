//! The pulse of the border's line as the shell lights it: at a notification
//! that shows and at one more window that asks for attention, for as long
//! as its settings say, on every surface with a line.

use std::time::Duration;

use jiff::Zoned;

use super::*;
use crate::shell::pulse::{Event, FPS, Pulse};
use crate::widgets::notifications::server::{self, Serving};
use crate::widgets::notifications::{Quiet, set_dnd};

/// A line 2 wide, the bell on the bar, and a pulse with the settings
/// `pulse`.
fn pulsing(pulse: &str) -> String {
    format!(
        r#"return {{ border = 2, border_pulse = {{ {pulse} }},
            widgets = {{ left = {{}}, center = {{}}, right = {{ "notifications", "clock" }} }} }}"#
    )
}

/// Settings `source` on DP-1, tonish serving the notifications.
fn serving(source: &str) -> Shell {
    let mut shell = shell_on_dp1(source);
    server::serve_as(Serving::Yes);
    shell.to_redraw();
    shell.to_reshape();
    shell
}

/// A notification from Mail, as the shell hears of it at the next nudge.
fn sent(shell: &mut Shell) {
    server::stand_in(0, server::sample("Mail", "Hi"));
    shell.to_redraw();
}

/// Hyprland's desktop with a window for each of `urgent`, which asks for
/// attention where that says so, read at the next nudge.
fn windows(shell: &mut Shell, urgent: &[bool]) {
    let client = |(i, &urgent): (usize, &bool)| hyprland::Client {
        address: format!("{i:x}"),
        class: "kitty".into(),
        title: String::new(),
        pid: 0,
        workspace: 1,
        monitor: 0,
        at: (0.0, 0.0),
        size: (800.0, 600.0),
        floating: false,
        urgent,
        focus: i as i64,
    };
    hyprland::stand_in(Desktop {
        clients: urgent.iter().enumerate().map(client).collect(),
        ..Desktop::default()
    });
    shell.to_redraw();
}

/// How far the pulse is lit on DP-1 at `time`.
fn lit(shell: &Shell, time: Instant) -> f32 {
    shell.pulse.lit(&shell.monitors[&DP1].config, time)
}

/// Whether DP-1's bar draws anything in the scheme's alert at `time`.
fn in_alert(shell: &mut Shell, time: Instant) -> bool {
    let bar = panel_on(shell);
    let alert = shell.theme.alert;
    let scene = paint_at(shell, bar, time);
    let rgb = |c: renderer::Rgba| [c.r, c.g, c.b, 255];
    (scene.shapes.iter()).any(|s| crate::testing::near(rgb(s.color()), rgb(alert), 2))
}

#[test]
fn a_notification_lights_the_line_which_is_dark_again_after_its_duration() {
    let mut shell = serving(&pulsing("notification = true, duration = 0.2"));
    let bar = panel_on(&mut shell);
    assert!(!shell.pulse.going() && !shell.pulse_moves(bar));
    sent(&mut shell);
    assert!(shell.pulse.going());
    assert!(shell.pulse_moves(bar) && shell.animating(bar));
    // Whole a tenth of the way through.
    let whole = lit(&shell, Instant::now() + Duration::from_millis(20));
    assert!(whole > 0.5, "{whole}");
    std::thread::sleep(Duration::from_millis(250));
    assert!(redraws(&mut shell, bar), "the line as it was");
    assert!(!shell.pulse.going() && !shell.pulse_moves(bar));
    assert_eq!(lit(&shell, Instant::now()), 0.0);
}

/// Lit by hand for a second: the bar's line is in the pulse's colour at
/// its height, and its own again once it is over.
#[test]
fn the_bar_draws_its_line_in_the_pulse_s_colour_while_it_is_lit() {
    let mut shell = shell_on_dp1(&pulsing("notification = true"));
    let start = Instant::now();
    assert!(!in_alert(&mut shell, start));
    shell.pulse.start(start, Duration::from_secs(1));
    assert!(in_alert(&mut shell, start + Duration::from_millis(100)));
    assert!(!in_alert(&mut shell, start + Duration::from_secs(2)));
}

#[test]
fn a_second_notification_keeps_it_lit_and_never_darkens_it_first() {
    let s = Duration::from_secs_f32;
    let start = Instant::now();
    let mut pulse = Pulse::default();
    pulse.start(start, s(1.0));
    assert_eq!(pulse.level(start), 0.0);
    assert!((pulse.level(start + s(0.1)) - 1.0).abs() < 1e-3);
    let again = start + s(0.6);
    let before = pulse.level(again);
    assert!(before > 0.1 && before < 0.5, "{before}");
    pulse.start(again, s(1.0));
    assert!(
        (pulse.level(again) - before).abs() < 1e-4,
        "from where it was"
    );
    let mut last = before;
    for i in 1..=10 {
        let level = pulse.level(again + s(0.01 * i as f32));
        assert!(level >= last - 1e-4, "{level} after {last}");
        last = level;
    }
    assert!((last - 1.0).abs() < 1e-3, "{last}");
    assert_eq!(pulse.level(again + s(1.01)), 0.0);
    // In the shell, the second one's duration counts from its own start.
    let mut shell = serving(&pulsing("notification = true, duration = 0.4"));
    sent(&mut shell);
    std::thread::sleep(Duration::from_millis(250));
    sent(&mut shell);
    std::thread::sleep(Duration::from_millis(250));
    shell.to_redraw();
    assert!(shell.pulse.going(), "past the first one's end");
    assert!(lit(&shell, Instant::now()) > 0.0);
}

#[test]
fn a_notification_do_not_disturb_holds_back_lights_nothing() {
    let mut shell = serving(&pulsing("notification = true"));
    set_dnd(Some(Quiet::Stopped.from(&Zoned::now())));
    sent(&mut shell);
    assert!(shell.column.is_none());
    assert!(!shell.pulse.going());
    set_dnd(None);
    sent(&mut shell);
    assert!(shell.pulse.going(), "one that shows");
}

#[test]
fn an_urgent_window_lights_it_and_one_already_urgent_does_not_again() {
    let mut shell = shell_on_dp1(&pulsing("urgent = true, duration = 0.2"));
    let bar = panel_on(&mut shell);
    windows(&mut shell, &[false]);
    assert!(!shell.pulse.going());
    windows(&mut shell, &[true]);
    assert!(shell.pulse.going());
    assert_eq!(shell.max_fps(bar), Some(FPS), "the pulse's own frames");
    std::thread::sleep(Duration::from_millis(250));
    shell.to_redraw();
    assert!(!shell.pulse.going());
    assert_eq!(shell.max_fps(bar), None);
    windows(&mut shell, &[true]);
    assert!(!shell.pulse.going(), "the same window, still urgent");
    windows(&mut shell, &[true, true]);
    assert!(shell.pulse.going(), "one more");
}

/// Each switch lights it at its own event alone, and neither without a
/// line.
#[test]
fn with_both_switches_off_nothing_animates() {
    let mut shell = serving(&pulsing(""));
    let bar = panel_on(&mut shell);
    sent(&mut shell);
    windows(&mut shell, &[true]);
    assert!(!shell.pulse.going() && !shell.pulse_moves(bar));
    assert_eq!(shell.monitors[&DP1].config.line_reach(), 0);
    let mut shell = serving(&pulsing("urgent = true"));
    sent(&mut shell);
    assert!(
        !shell.pulse.going(),
        "a notification, with the urgent switch"
    );
    shell.pulse(Event::Urgent);
    assert!(shell.pulse.going());
    let mut shell = serving(&pulsing("notification = true").replace("border = 2", "border = 0"));
    let bar = panel_on(&mut shell);
    sent(&mut shell);
    assert!(!shell.pulse.going() && !shell.pulse_moves(bar), "no line");
}
