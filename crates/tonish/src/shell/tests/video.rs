//! The video's messages, which work with the widget on the bar or not, its
//! card as the popup draws it, and the shell's answers to the engine's
//! questions about the video's inlay. Every link plays with the stand-in,
//! which needs no libmpv.

use engine::Key;
use engine::renderer::InlayId;

use super::*;
use crate::widgets::video::{self, NAME, Status, stand_in};

/// The widget at the bar's end, before the clock.
const VIDEO: &str = r#"return { widgets = { right = { "video", "clock" } } }"#;

const LINK: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

fn playing() -> video::Playing {
    match video::status() {
        Status::Playing(p) => p,
        other => panic!("nothing plays: {other:?}"),
    }
}

/// The inlays the popup's frame cuts out once its card has opened.
fn cut_out(shell: &mut Shell) -> Vec<InlayId> {
    let scene = play(shell, 1.5);
    scene.inlays.iter().map(|i| i.id).collect()
}

#[test]
fn video_play_opens_the_card_and_plays_the_link() {
    for source in [VIDEO, SHIPPED] {
        let mut shell = shell_on_dp1(source);
        shell.to_redraw();
        let reply = shell.message(&format!("video play {LINK}"));
        assert_eq!(reply.text, "ok", "{source}");
        assert!(shell.shows(Content::Widget(NAME)));
        assert_eq!(playing().state.link, LINK);
        assert_eq!(cut_out(&mut shell), [playing().id], "{source}");
    }
    // A file's name may hold a space, which the message's words keep.
    let mut shell = shell_on_dp1(VIDEO);
    shell.message("video play /home/me/A clip.mkv");
    assert_eq!(playing().state.link, "/home/me/A clip.mkv");
}

#[test]
fn video_play_without_a_link_is_an_error_and_opens_nothing() {
    let mut shell = shell_on_dp1(VIDEO);
    assert_eq!(shell.message("video play").text, "error: play needs a link");
    assert!(!shell.shows(Content::Widget(NAME)));
    assert_eq!(video::status(), Status::Idle);
}

#[test]
fn video_play_without_libmpv_says_it_needs_it_and_opens_nothing() {
    stand_in::without_mpv();
    let mut shell = shell_on_dp1(VIDEO);
    let reply = shell.message(&format!("video play {LINK}"));
    assert_eq!(reply.text, "error: playing needs mpv's library, libmpv");
    assert!(!shell.shows(Content::Widget(NAME)));
    assert_eq!(shell.message("video").text, "needs mpv (libmpv)");
}

#[test]
fn video_show_prints_the_title_and_the_time() {
    let mut shell = shell_on_dp1(SHIPPED);
    assert_eq!(shell.message("video").text, "nothing playing");
    shell.message(&format!("video play {LINK}"));
    let shown = format!("{} 1:42 / 6:05", stand_in::TITLE);
    assert_eq!(shell.message("video show").text, shown);
    assert_eq!(shell.message("video").text, shown);
}

#[test]
fn pause_resume_and_stop_reach_the_player() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    assert_eq!(shell.message("video pause").text, "ok");
    assert!(playing().state.paused);
    assert_eq!(shell.message("video resume").text, "ok");
    assert!(!playing().state.paused);
    assert_eq!(shell.message("video stop").text, "ok");
    assert_eq!(video::status(), Status::Idle);
    assert_eq!(shell.message("video").text, "nothing playing");
    // Stopped, its card shows how to play another, and cuts out nothing.
    shell.message("video open");
    assert_eq!(cut_out(&mut shell), []);
}

/// The sound plays on, and the card opened again cuts the video out where
/// it is.
#[test]
fn closing_the_card_leaves_the_video_playing() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    let id = playing().id;
    assert_eq!(cut_out(&mut shell), [id]);
    assert_eq!(shell.message("video close").text, "ok");
    play(&mut shell, 1.5);
    assert!(!shell.shows(Content::Widget(NAME)));
    assert_eq!(playing().id, id);
    assert!(!playing().state.paused);
    shell.message("video toggle");
    assert!(shell.shows(Content::Widget(NAME)));
    assert_eq!(cut_out(&mut shell), [id]);
}

/// Each news of the player, the time's second, a pause or the end, draws
/// the screen on the bar again, lit or not, and the card with it.
#[test]
fn what_the_player_tells_draws_the_bar_s_screen_again() {
    let mut shell = shell_on_dp1(VIDEO);
    let bar = panel_on(&mut shell);
    shell.to_redraw();
    video::play(LINK, &Config::default().video);
    assert!(redraws(&mut shell, bar));
    assert!(!redraws(&mut shell, bar));
    video::pause(true);
    assert!(redraws(&mut shell, bar));
}

/// With the login of the monitor whose bar holds the widget, or else of
/// the first.
#[test]
fn video_refresh_answers_loading_or_asks_for_the_login() {
    let mut shell = shell_on_dp1(VIDEO);
    let reply = shell.message("video refresh");
    assert_eq!(reply.text, "error: no login: set video.login");
    assert_eq!(stand_in::loads(), 0);
    let login = r#"video = { login = "firefox" }"#;
    let on_the_bar = format!(r#"return {{ widgets = {{ right = {{ "video" }} }}, {login} }}"#);
    for source in [on_the_bar, format!("return {{ {login} }}")] {
        let mut shell = shell_on_dp1(&source);
        let before = stand_in::loads();
        assert_eq!(shell.message("video refresh").text, "loading", "{source}");
        assert_eq!(stand_in::loads(), before + 1, "{source}");
    }
}

/// The engine asks for the painter of each inlay a frame cuts out, and
/// tells of one that can't show.
#[test]
fn the_engine_gets_the_painter_of_the_video_that_plays() {
    let mut shell = shell_on_dp1(VIDEO);
    assert!(shell.painter(InlayId::new()).is_none());
    shell.message(&format!("video play {LINK}"));
    let id = playing().id;
    assert!(shell.painter(id).is_some());
    assert!(shell.painter(InlayId::new()).is_none());
    shell.inlay_failed(id);
    assert!(playing().sound_only);
    assert_eq!(cut_out(&mut shell), []);
}

/// The seconds take a sign, back with a minus; the answer is the time it
/// seeks to, no further than its start or its end.
#[test]
fn video_seek_moves_by_the_seconds_given() {
    let mut shell = shell_on_dp1(VIDEO);
    assert_eq!(shell.message("video seek 10").text, "error: nothing plays");
    shell.message(&format!("video play {LINK}"));
    assert_eq!(shell.message("video seek -10").text, "1:32 / 6:05");
    assert_eq!(playing().state.position, stand_in::POSITION - 10.0);
    assert_eq!(shell.message("video seek +30").text, "2:02 / 6:05");
    assert_eq!(shell.message("video seek 2.5").text, "2:04 / 6:05");
    assert_eq!(shell.message("video seek 1000").text, "6:05 / 6:05");
    assert_eq!(shell.message("video seek -1000").text, "0:00 / 6:05");
    for wrong in [
        "video seek",
        "video seek ten",
        "video seek inf",
        "video seek NaN",
    ] {
        let reply = shell.message(wrong);
        assert_eq!(
            reply.text, "error: seek takes seconds, as -10 or +30",
            "{wrong}"
        );
    }
    assert_eq!(playing().state.position, 0.0);
}

#[test]
fn video_volume_outside_0_to_100_is_an_error() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    for wrong in [
        "video volume -1",
        "video volume 101",
        "video volume loud",
        "video volume",
    ] {
        let reply = shell.message(wrong);
        assert_eq!(reply.text, "error: volume takes 0 to 100", "{wrong}");
    }
    assert_eq!(playing().state.volume, 70.0);
    assert_eq!(shell.message("video volume 40").text, "40%");
    assert_eq!(playing().state.volume, 40.0);
    assert_eq!(shell.message("video volume 0").text, "0%");
    assert_eq!(shell.message("video volume 100").text, "100%");
    shell.message("video stop");
    assert_eq!(
        shell.message("video volume 40").text,
        "error: nothing plays"
    );
}

/// From a speed between two steps, the nearer that way.
#[test]
fn video_speed_faster_takes_the_next_step() {
    let mut shell = shell_on_dp1(VIDEO);
    assert_eq!(
        shell.message("video speed faster").text,
        "error: nothing plays"
    );
    shell.message(&format!("video play {LINK}"));
    assert_eq!(shell.message("video speed faster").text, "1.25×");
    assert_eq!(playing().state.speed, 1.25);
    assert_eq!(shell.message("video speed 1.1").text, "1.1×");
    assert_eq!(shell.message("video speed faster").text, "1.25×");
    assert_eq!(shell.message("video speed 1.1").text, "1.1×");
    assert_eq!(shell.message("video speed slower").text, "1×");
    assert_eq!(shell.message("video speed 3").text, "3×");
    assert_eq!(shell.message("video speed faster").text, "3×");
}

#[test]
fn video_speed_outside_a_quarter_to_three_is_an_error() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    for wrong in [
        "video speed 0.2",
        "video speed 3.5",
        "video speed fast",
        "video speed",
    ] {
        let reply = shell.message(wrong);
        let says = "error: speed takes 0.25 to 3, faster or slower";
        assert_eq!(reply.text, says, "{wrong}");
    }
    assert_eq!(playing().state.speed, 1.0);
    assert_eq!(shell.message("video speed 0.25").text, "0.25×");
}

/// The volume a video starts at, of the monitor whose bar holds the
/// widget.
#[test]
fn a_video_plays_at_the_volume_the_settings_start_it_at() {
    let source = r#"return { widgets = { right = { "video" } }, video = { volume = 35 } }"#;
    let mut shell = shell_on_dp1(source);
    shell.message(&format!("video play {LINK}"));
    assert_eq!(playing().state.volume, 35.0);
}

/// The card `video play` opens holds the keyboard.
#[test]
fn space_pauses_and_resumes_the_video() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    assert!(shell.popup().unwrap().grab);
    shell.key(POPUP, Key::Char(' '));
    assert!(playing().state.paused);
    assert!(shell.shows(Content::Widget(NAME)));
    shell.key(POPUP, Key::Char(' '));
    assert!(!playing().state.paused);
    // Escape closes the card, and the video plays on.
    shell.key(POPUP, Key::Escape);
    assert!(!shell.shows(Content::Widget(NAME)));
    assert!(!playing().state.paused);
}

/// With nothing playing, the card's keys are every card's: Escape closes it.
#[test]
fn keys_with_nothing_playing_do_nothing_but_escape() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message("video open");
    assert!(shell.shows(Content::Widget(NAME)));
    for key in [
        Key::Char(' '),
        Key::Left,
        Key::Up,
        Key::Char('m'),
        Key::Char('>'),
    ] {
        shell.key(POPUP, key);
        assert!(shell.shows(Content::Widget(NAME)), "{key:?}");
    }
    assert_eq!(video::status(), Status::Idle);
    shell.key(POPUP, Key::Escape);
    assert!(!shell.shows(Content::Widget(NAME)));
}
