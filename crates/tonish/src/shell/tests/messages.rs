use super::*;

#[test]
fn quit_is_answered_and_ends_the_shell() {
    let reply = Shell::default().message("quit");
    assert_eq!((reply.text.as_str(), reply.quit), ("ok", true));
}

#[test]
fn redraw_is_answered_and_draws_everything_once() {
    let mut shell = Shell::default();
    assert_eq!(shell.to_redraw(), Redraw::Nothing);
    let reply = shell.message("redraw");
    assert_eq!((reply.text.as_str(), reply.quit), ("ok", false));
    assert_eq!(shell.to_redraw(), Redraw::Everything);
    assert_eq!(shell.to_redraw(), Redraw::Nothing, "taken by the first ask");
}

#[test]
fn an_unknown_message_is_an_error_and_the_shell_goes_on() {
    let reply = Shell::default().message("reboot");
    assert!(reply.text.starts_with("error: "), "{}", reply.text);
    assert!(!reply.quit);
}

#[test]
fn msg_hud_goes_over_the_setting_until_a_save_changes_it() {
    let saved = Saved::new("hud", "return { hud = { show = false } }");
    let mut shell = saved.shell();
    assert_eq!(shell.message("hud").text, "shown");
    assert!(shell.to_reshape());
    assert!(figures(&mut shell));
    // A save of something else keeps the figures as the message left
    // them.
    assert!(saved.save(&mut shell, "return { hud = { show = false }, border = 2 }"));
    assert!(figures(&mut shell));
    assert!(saved.save(&mut shell, "return { hud = { show = true }, border = 2 }"));
    assert_eq!(shell.message("hud").text, "hidden");
    assert!(saved.save(&mut shell, "return { hud = { show = false } }"));
    assert!(saved.save(&mut shell, "return { hud = { show = true } }"));
    assert!(figures(&mut shell));
}

/// Hyprland is read again first, which in the tests is the desktop they
/// stand in for it: DP-1 showing workspace 2, and DP-3, with the focus,
/// showing 3, which scrolls.
#[test]
fn layout_prints_the_focused_monitor_s_layout() {
    use crate::hyprland::{self, Desktop};
    let mut d = Desktop::sample();
    d.monitors[0].name = "DP-1".into();
    d.monitors[0].focused = false;
    d.monitors.push(crate::hyprland::Monitor {
        id: 1,
        name: "DP-3".into(),
        focused: true,
        workspace: 3,
        x: 1920.0,
        ..d.monitors[0].clone()
    });
    d.workspaces[2].layout = "scrolling".into();
    hyprland::stand_in(d);
    let reply = Shell::default().message("layout");
    assert_eq!((reply.text.as_str(), reply.quit), ("scrolling", false));
}

#[test]
fn layout_without_hyprland_says_so() {
    let reply = Shell::default().message("layout");
    assert_eq!(
        (reply.text.as_str(), reply.quit),
        ("error: no Hyprland", false)
    );
}

/// Each dismissed, as its app hears, whether or not a bar holds the bell.
#[test]
fn notifications_clear_empties_the_history() {
    use crate::widgets::notifications::server::{self, Reason, Signal};
    let mut shell = Shell::default();
    let [hi, again] = ["Hi", "Again"].map(|s| server::stand_in(0, server::sample("Mail", s)));
    assert_eq!(shell.message("notifications").text, "2 new");
    let reply = shell.message("notifications clear");
    assert_eq!((reply.text.as_str(), reply.quit), ("ok", false));
    assert!(server::history().is_empty());
    assert_eq!(
        server::told(),
        [
            Signal::Closed(again, Reason::Dismissed),
            Signal::Closed(hi, Reason::Dismissed)
        ]
    );
    assert_eq!(shell.message("notifications").text, "nothing new");
}

/// Until it is stopped, as Until I stop on the bell's panel starts it.
#[test]
fn notifications_dnd_toggles_and_dnd_on_turns_it_on() {
    use crate::widgets::notifications::server::{self, Serving};
    use crate::widgets::notifications::{Quiet, dnd};
    let mut shell = Shell::default();
    server::serve_as(Serving::Yes);
    let quiet = || dnd(&jiff::Zoned::now()).map(|d| (d.until, d.quiet));
    assert_eq!(shell.message("notifications dnd").text, "on");
    assert_eq!(quiet(), Some((None, Quiet::Stopped)));
    let held = shell.message("notifications").text;
    assert_eq!(held, "do not disturb, 0 held back");
    assert_eq!(shell.message("notifications dnd").text, "off");
    assert_eq!(quiet(), None);
    for _ in 0..2 {
        assert_eq!(shell.message("notifications dnd-on").text, "ok");
        assert_eq!(quiet(), Some((None, Quiet::Stopped)));
    }
    assert_eq!(shell.message("notifications dnd-off").text, "ok");
    assert_eq!(quiet(), None);
}

/// From tonish, under the bell as an app's would come; while tonish
/// doesn't serve them, the answer says why, as `notifications` does.
#[test]
fn test_is_answered_and_a_notification_comes() {
    use crate::widgets::notifications::server::{self, Serving};
    let source =
        r#"return { widgets = { left = {}, center = { "notifications" }, right = { "clock" } } }"#;
    let mut shell = shell_on_dp1(source);
    server::serve_as(Serving::Yes);
    let reply = shell.message("notifications test");
    assert_eq!((reply.text.as_str(), reply.quit), ("sent", false));
    let column = shell.column.as_ref().expect("it comes out");
    let [id] = column.ids()[..] else {
        panic!("{:?}", column.ids());
    };
    let n = server::get(id).unwrap();
    assert_eq!((n.app.as_str(), n.held), ("tonish", false));
    assert_eq!(column.summaries(), ["A test notification"]);
    assert!(n.picture.is_some() && n.actions.len() == 1, "{n:?}");
    server::serve_as(Serving::Waiting);
    let reply = shell.message("notifications test").text;
    assert_eq!(reply, "error: another program shows notifications");
    assert_eq!(server::history().len(), 1);
}

/// It goes to the bell's panel and its count alone, as an app's would, and
/// the answer says what keeps it there.
#[test]
fn a_test_under_do_not_disturb_says_it_is_kept_quiet() {
    use crate::widgets::notifications::server::{self, Serving};
    use crate::widgets::notifications::{Quiet, set_dnd};
    let mut shell = shell_on_dp1(SHIPPED);
    server::serve_as(Serving::Yes);
    set_dnd(Some(Quiet::Stopped.from(&jiff::Zoned::now())));
    let reply = shell.message("notifications test").text;
    assert_eq!(reply, "sent, but Do not disturb keeps it quiet");
    assert!(shell.column.is_none());
    assert_eq!(server::unseen(), (1, 0));
    set_dnd(None);
    hyprland("DP-1", &["DP-1"]);
    shell.to_redraw();
    let reply = shell.message("notifications test").text;
    assert_eq!(reply, "sent, but the fullscreen window keeps it quiet");
    assert!(shell.column.is_none());
}

/// It goes straight to the bell's open panel, which lists it, and the
/// answer says so rather than that it came out.
#[test]
fn a_test_with_the_bell_s_panel_open_says_it_went_there() {
    use crate::widgets::notifications::server::{self, Serving};
    let source =
        r#"return { widgets = { left = {}, center = { "notifications" }, right = { "clock" } } }"#;
    let mut shell = shell_on_dp1(source);
    server::serve_as(Serving::Yes);
    assert_eq!(shell.message("notifications open").text, "ok");
    let reply = shell.message("notifications test").text;
    assert_eq!(reply, "sent to the open panel");
    assert!(shell.column.is_none());
    let listed: Vec<_> = (server::history().into_iter())
        .map(|n| (n.summary, n.held))
        .collect();
    assert_eq!(listed, [("A test notification".to_owned(), false)]);
}

/// Centred under it, as any widget's panel opens, and toggled and closed
/// as theirs are; without the bell on a bar, there is no panel to open.
#[test]
fn notifications_open_opens_its_panel_under_the_bell() {
    let source =
        r#"return { widgets = { left = {}, center = { "notifications" }, right = { "clock" } } }"#;
    let mut shell = shell_on_dp1(source);
    assert_eq!(shell.message("notifications open").text, "ok");
    assert!(shell.shows(Content::Widget("notifications")));
    play(&mut shell, 1.5);
    let (x0, _, x1, _) = card_rect(&shell);
    let bell = widget_on_bar(&mut shell, "notifications");
    let under = on_popup(&mut shell, bell).0;
    assert!(((x0 + x1) / 2.0 - under).abs() <= 1.0, "{x0} {x1} {under}");
    assert_eq!(shell.message("notifications toggle").text, "closed");
    assert_eq!(shell.message("notifications toggle").text, "opened");
    assert_eq!(shell.message("notifications close").text, "ok");
    assert!(!shell.shows(Content::Widget("notifications")));
    let none = Shell::default().message("notifications open").text;
    assert_eq!(none, "error: there is no notifications on the bar");
}

/// Each by its name in the settings, and every one of them reloaded, as
/// after the user changed an app's config by hand. With none on, it still
/// asks, so that every app is taken back.
#[test]
fn colours_apply_answers_the_apps_that_are_on() {
    let on = "return { theme = { apps = { kitty = true, gtk = true } } }";
    let saved = Saved::new("colours-apply", on);
    let mut shell = saved.shell();
    assert!(crate::theme::apps::taken().is_some(), "the start's");
    assert_eq!(shell.message("colours apply").text, "gtk, kitty");
    let job = crate::theme::apps::taken().expect("asked again");
    assert!(job.reload && job.apps.gtk && job.apps.kitty);
    saved.save(&mut shell, "return {}");
    let off = crate::theme::apps::taken().expect("asked as both went off");
    assert!(!off.reload && !off.apps.gtk && !off.apps.kitty);
    assert_eq!(shell.message("colours apply").text, "no app is on");
    let job = crate::theme::apps::taken().expect("asked with none on");
    assert!(job.reload && !job.apps.gtk && !job.apps.kitty);
}

/// The clock in the middle and the Bluetooth widget at the bar's end.
const BLUETOOTH: &str =
    r#"return { widgets = { left = {}, center = { "clock" }, right = { "bluetooth" } } }"#;

/// From its rune where a bar holds it, and from the middle of the bar
/// where none does.
#[test]
fn a_message_opens_and_closes_the_bluetooth_panel() {
    for source in [BLUETOOTH.to_owned(), clock_and("")] {
        let mut shell = shell_on_dp1(&source);
        let name = crate::widgets::bluetooth::NAME;
        assert_eq!(shell.message("bluetooth open").text, "ok", "{source}");
        assert!(shell.shows(Content::Widget(name)), "{source}");
        play(&mut shell, 1.5);
        assert_eq!(shell.message("bluetooth toggle").text, "closed");
        assert_eq!(shell.message("bluetooth toggle").text, "opened");
        assert_eq!(shell.message("bluetooth close").text, "ok");
        assert!(!shell.shows(Content::Widget(name)), "{source}");
    }
}

/// What BlueZ last told the widget, whether a bar holds it or not; the
/// widget's tests go through every state.
#[test]
fn the_bluetooth_message_prints_what_is_connected() {
    crate::widgets::bluetooth::stand_in();
    for source in [BLUETOOTH.to_owned(), clock_and("")] {
        let mut shell = shell_on_dp1(&source);
        let on = "on: Headphones";
        assert_eq!(shell.message("bluetooth").text, on, "{source}");
        assert_eq!(shell.message("bluetooth show").text, on, "{source}");
    }
}

/// The player in the middle of the bar, beside the clock.
const PLAYER: &str = r#"return { widgets = { center = { "player", "clock" } } }"#;

/// Under its cover where a bar holds it, and from the middle of the bar
/// where none does.
#[test]
fn a_message_opens_and_closes_the_player_s_panel() {
    crate::widgets::player::stand_in();
    for source in [PLAYER.to_owned(), clock_and("")] {
        let mut shell = shell_on_dp1(&source);
        let name = crate::widgets::player::NAME;
        assert_eq!(shell.message("player open").text, "ok", "{source}");
        assert!(shell.shows(Content::Widget(name)), "{source}");
        play(&mut shell, 1.5);
        assert_eq!(shell.message("player toggle").text, "closed");
        assert_eq!(shell.message("player toggle").text, "opened");
        assert_eq!(shell.message("player close").text, "ok");
        assert!(!shell.shows(Content::Widget(name)), "{source}");
    }
}

/// Whether a bar holds the widget or not, and with nothing playing too.
#[test]
fn the_player_message_prints_what_plays_and_refuses_what_it_cannot_do() {
    use crate::widgets::player;
    let mut shell = shell_on_dp1(&clock_and(""));
    assert_eq!(shell.message("player").text, "nothing plays");
    let none = "error: nothing plays";
    assert_eq!(shell.message("player play-pause").text, none);
    player::stand_in();
    for source in [PLAYER.to_owned(), clock_and("")] {
        let mut shell = shell_on_dp1(&source);
        let playing = "Paper Lanterns, Northbound, playing";
        assert_eq!(shell.message("player").text, playing, "{source}");
        for action in ["play-pause", "play", "pause", "next", "previous"] {
            let reply = shell.message(&format!("player {action}")).text;
            assert_eq!(reply, "ok", "{action}: {source}");
        }
    }
    player::stand_in_bound();
    for (action, cannot) in [
        ("play-pause", "cannot be paused"),
        ("pause", "cannot be paused"),
        ("next", "has no next song"),
        ("previous", "has no previous song"),
    ] {
        let reply = shell.message(&format!("player {action}")).text;
        assert_eq!(reply, format!("error: Spotify {cannot}"));
    }
    assert_eq!(shell.message("player play").text, "ok", "it plays already");
}
