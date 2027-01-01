//! The panels of widgets that no bar holds, which a message opens all the
//! same: where they hang, how they fold, and the readers that follow them
//! only while they show.

use super::*;
use crate::ipc::Action;
use crate::widgets::sheet::{PAIR_WIDTH, WIDTH};
use crate::widgets::{launcher, power, powermode, sound};

/// From the middle of the focused monitor's bar, its top at the bar's
/// edge, as wide as the widget's panel: the traffic's and the power
/// mode's, neither on the bar.
#[test]
fn a_message_hangs_a_panel_no_bar_holds_from_the_bar_s_middle() {
    powermode::stand_in();
    for (name, width) in [("net", PAIR_WIDTH), (powermode::NAME, WIDTH)] {
        let mut shell = shell_on_dp1(&clock_and(""));
        assert!(shell.widget_on(DP1, name).is_none(), "{name}");
        assert_eq!(shell.message(&format!("{name} open")).text, "ok");
        assert!(shell.shows(Content::Widget(name)), "{name}");
        play(&mut shell, 1.5);
        let (x0, y0, x1, _) = card_rect(&shell);
        assert_eq!(
            ((x0 + x1) / 2.0, x1 - x0, y0),
            (960.0, width, 44.0),
            "{name}"
        );
        assert_eq!(shell.message(&format!("{name} toggle")).text, "closed");
    }
}

/// As a panel on the bar does, since it is one.
#[test]
fn an_unheld_panel_folds_at_a_click_elsewhere() {
    let mut shell = shell_on_dp1(&clock_and(""));
    assert_eq!(shell.message("system open").text, "ok");
    play(&mut shell, 1.5);
    // Opened as from a key, it holds the keyboard without the grab.
    assert!(!shell.popup_grab());
    let at = clock(&mut shell);
    shell.pressed(bar(), at, Button::Left);
    shell.popup_dismissed();
    assert!(folding(&shell));
    assert!(!shell.shows(Content::Widget("system")));
}

/// The power menu out of the monitor's right edge, and the launcher where
/// its `position` puts it, whether a bar holds them or not.
#[test]
fn the_power_menu_and_the_launcher_keep_their_places_without_the_bar() {
    let mut shell = shell_on_dp1(&clock_and(""));
    assert_eq!(shell.message("power open").text, "ok");
    assert!(shell.shows(Content::Widget(power::NAME)));
    play(&mut shell, 1.5);
    let (_, _, x1, _) = card_rect(&shell);
    assert_eq!(x1, 1920.0, "against the right edge");
    shell.message("power close");
    play(&mut shell, 1.5);
    let center = clock_and("launcher = { position = { horizontal = Position.Center } }");
    let mut shell = shell_on_dp1(&center);
    assert_eq!(shell.message("launcher open").text, "ok");
    assert!(shell.shows(Content::Widget(launcher::NAME)));
    play(&mut shell, 1.5);
    let (x0, y0, x1, _) = card_rect(&shell);
    assert_eq!(((x0 + x1) / 2.0, y0), (960.0, 1080.0 * 0.3));
}

/// The sound's reader reads the apps' levels for its panel while the card
/// shows it, through its fold, and rests once the card has gone.
#[test]
fn an_unheld_panel_s_reader_follows_it_while_it_shows() {
    let mut shell = shell_on_dp1(&clock_and(""));
    shell.to_redraw();
    assert!(shell.wanting(sound::NAME).is_none());
    assert_ne!(sound::wanted(), sound::Want::Levels);
    shell.message("sound open");
    shell.to_redraw();
    let on = shell.wanting(sound::NAME).map(|m| m.output.id);
    assert_eq!(on, Some(DP1));
    assert_eq!(sound::wanted(), sound::Want::Levels);
    play(&mut shell, 1.0);
    shell.message("sound close");
    shell.to_redraw();
    assert!(going(&shell));
    assert_eq!(sound::wanted(), sound::Want::Levels, "while it folds");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(shell.wanting(sound::NAME).is_none());
    assert_ne!(sound::wanted(), sound::Want::Levels);
}

/// Every kind in the widget list whose widget has a panel, made without
/// the bar for its message, with nothing following it until it shows.
#[test]
fn every_widget_with_a_panel_is_unheld_and_starts_nothing() {
    let mut shell = shell_on_dp1(&clock_and(""));
    shell.to_redraw();
    let m = &shell.monitors[&DP1];
    let unheld: Vec<&str> = (m.screen.unheld.iter())
        .map(|c| c.widget().unwrap().name())
        .collect();
    let want = [
        "os",
        "launcher",
        "workspaces",
        "net",
        "system",
        "gpu",
        "disks",
        "sound",
        "video",
        "player",
        "brightness",
        "network",
        "bluetooth",
        "updates",
        "notifications",
        "tray",
        "nzxt",
        "power",
        "battery",
        "powermode",
    ];
    assert_eq!(unheld, want);
    for name in want {
        assert!(shell.wanting(name).is_none(), "{name}");
    }
    assert!(shell.traffic().is_none());
    assert!(!shell.powermode_followed);
    assert!(!crate::widgets::battery::history_wanted());
}

/// The layout has no panel, and so no message opens it without the bar;
/// every other widget's does.
#[test]
fn only_a_widget_without_a_panel_is_missing_from_the_bar() {
    let mut shell = shell_on_dp1(&clock_and(""));
    let missing = "error: there is no layout on the bar";
    assert_eq!(shell.widget_message("layout", Action::Open), missing);
    assert_eq!(shell.widget_message("layout", Action::Show), missing);
    assert_eq!(shell.widget_message("network", Action::Toggle), "opened");
    let layout = r#"return { widgets = { left = { "layout" }, center = {}, right = {} } }"#;
    let mut shell = shell_on_dp1(layout);
    let none = "error: the layout on the bar has no panel";
    assert_eq!(shell.widget_message("layout", Action::Open), none);
}
