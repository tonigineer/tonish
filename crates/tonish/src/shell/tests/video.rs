//! The video's messages, which work with the widget on the bar or not, and
//! the video's card and inlay as the shell opens, closes, moves and fills
//! a monitor with them. Every link plays with the stand-in, which needs no
//! libmpv, and the feed is the stand-in's, which needs no yt-dlp.

use std::time::Duration;

use engine::Key;
use engine::renderer::InlayId;

use super::*;
use crate::widgets::video::{self, NAME, Status, stand_in};

/// The widget at the bar's end, before the clock.
const VIDEO: &str = r#"return { widgets = { right = { "video", "clock" } } }"#;

const LINK: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

/// As [`VIDEO`], with a login, so that the card shows the recommendations
/// while nothing plays, and the fields of a Luau table `more`.
fn feeding(more: &str) -> String {
    format!(
        r#"return {{ {more} video = {{ login = "firefox" }}, widgets = {{ right = {{ "video", "clock" }} }} }}"#
    )
}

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

/// Sound and all, however it closes: a message, Escape or its widget on
/// the bar; and the same video, still loaded, plays on as it opens again,
/// cut out where it is.
#[test]
fn closing_the_card_pauses_the_video_and_opening_it_plays_on() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    let id = playing().id;
    assert_eq!(cut_out(&mut shell), [id]);
    assert_eq!(shell.message("video close").text, "ok");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)));
    assert_eq!(playing().id, id);
    assert!(playing().state.paused);
    shell.message("video toggle");
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(!playing().state.paused);
    assert_eq!(cut_out(&mut shell), [id]);
    shell.key(POPUP, Key::Escape);
    shell.to_redraw();
    assert!(playing().state.paused);
    click_on_bar(&mut shell, NAME);
    shell.to_redraw();
    assert!(shell.shows(Content::Widget(NAME)) && !playing().state.paused);
    play(&mut shell, 1.5);
    click_on_bar(&mut shell, NAME);
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)) && playing().state.paused);
    assert_eq!(playing().id, id);
}

/// It was the user's pause, not the closing's.
#[test]
fn a_video_paused_when_the_card_closed_stays_paused_at_the_opening() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    shell.message("video pause");
    shell.message("video close");
    shell.to_redraw();
    shell.message("video open");
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(playing().state.paused);
}

/// The closing paused it, then a message did: the user's pause, which it
/// keeps at the opening, and after tonish started again.
#[test]
fn a_pause_while_the_card_is_closed_keeps_it_paused_at_the_opening() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    shell.message("video close");
    shell.to_redraw();
    assert_eq!(shell.message("video pause").text, "ok");
    shell.message("video open");
    assert!(playing().state.paused);
    shell.message("video close");
    shell.to_redraw();
    video::let_go();
    shell.message("video open");
    assert_eq!(playing().state.link, LINK);
    assert!(playing().state.paused);
}

/// A pinned card waiting under another card still shows the video, which
/// plays on.
#[test]
fn a_pinned_card_waiting_under_another_keeps_the_video_playing() {
    let mut shell = shell_on_dp1(
        r#"return { frame = { width = 8 }, widgets = { right = { "video", "clock" } } }"#,
    );
    click_on_bar(&mut shell, NAME);
    shell.message(&format!("video play {LINK}"));
    play(&mut shell, 1.5);
    let grip = grip(&shell);
    pin(&mut shell, grip);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    shell.to_redraw();
    assert!(shell.content == Content::Widget("clock"));
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(!playing().state.paused);
}

/// Counted by the loads of its feed, which without yt-dlp is due at every
/// opening: not as the card folds shut after it closed, but as it opens
/// again at once after; as the card moves to its place from the clock's;
/// and not as the card is sent back to it before its panel has faded out,
/// which never closed.
#[test]
fn a_widget_is_told_its_card_opened_once_per_opening_and_not_by_its_fold() {
    stand_in::feed_answers(stand_in::FeedAnswer::NoYtDlp);
    let mut shell = shell_on_dp1(&feeding(""));
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 1);
    click_on_bar(&mut shell, NAME);
    assert!(!shell.shows(Content::Widget(NAME)));
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 1, "as it folds");
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 2, "opened again");
    let id = shell.popup.as_ref().map(liquid::Card::id);
    click_on_bar(&mut shell, "clock");
    play(&mut shell, 1.5);
    click_on_bar(&mut shell, NAME);
    assert_eq!(shell.popup.as_ref().map(liquid::Card::id), id, "moved");
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 3, "moved to its place");
    click_on_bar(&mut shell, "clock");
    click_on_bar(&mut shell, NAME);
    assert_eq!(shell.content, Content::Widget(NAME));
    assert_eq!(shell.leaving, None, "sent back");
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 3, "sent back");
}

/// Not as the card closes, as it draws their rows while it folds, but
/// once, as it has gone: folded, faded out of the card that moved to the
/// clock's place, left on the way back there, or with the popup.
#[test]
fn the_thumbnails_go_once_the_card_has_gone_and_not_as_it_closes() {
    let forgotten = video::thumbnails_forgotten;
    let mut shell = shell_on_dp1(&feeding(""));
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 0.1);
    assert!(going(&shell));
    assert_eq!(forgotten(), 0, "as it folds");
    play(&mut shell, 1.5);
    assert_eq!(forgotten(), 1, "folded");
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    click_on_bar(&mut shell, "clock");
    assert_eq!(forgotten(), 1, "as it fades out");
    play(&mut shell, 1.5);
    assert_eq!(forgotten(), 2, "faded out");
    click_on_bar(&mut shell, NAME);
    click_on_bar(&mut shell, "clock");
    assert_eq!(shell.content, Content::Widget("clock"));
    assert_eq!(forgotten(), 3, "left on the way back");
    play(&mut shell, 1.5);
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    shell.popup_closed(DP1);
    assert_eq!(forgotten(), 4, "with the popup");
}

/// Made again with the settings, the widget is told of the card that
/// shows its panel, as of an opening.
#[test]
fn a_widget_made_again_by_a_save_is_told_its_card_is_open() {
    stand_in::feed_answers(stand_in::FeedAnswer::NoYtDlp);
    let saved = Saved::new("video-made-again", &feeding(""));
    let mut shell = saved.shell();
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 1);
    assert!(saved.save(&mut shell, &feeding("bar = { thickness = 30 },")));
    assert!(shell.shows(Content::Widget(NAME)));
    play(&mut shell, 1.5);
    assert_eq!(stand_in::loads(), 2);
}

/// With the core let go, the pause holds the kept video, which the
/// opening loads.
#[test]
fn a_pause_after_the_core_was_let_go_keeps_it_paused_at_the_opening() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    shell.message("video close");
    shell.to_redraw();
    video::let_go();
    assert_eq!(video::status(), Status::Idle);
    shell.message("video pause");
    shell.message("video open");
    assert_eq!(playing().state.link, LINK);
    assert!(playing().state.paused);
}

/// They change the paused video, which waits for the card.
#[test]
fn a_seek_a_volume_or_a_speed_while_the_card_is_closed_plays_nothing() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    shell.message("video close");
    shell.to_redraw();
    assert_eq!(shell.message("video seek +10").text, "1:52 / 6:05");
    assert_eq!(shell.message("video volume 40").text, "40%");
    assert_eq!(shell.message("video speed 1.5").text, "1.5×");
    shell.key(POPUP, Key::Char('m'));
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)));
    let state = playing().state;
    assert!(state.paused);
    assert_eq!(
        (state.position, state.volume, state.speed),
        (stand_in::POSITION + 10.0, 40.0, 1.5)
    );
}

/// `video resume` opens it where something would play, the loaded video
/// or the one kept; and nothing where nothing would.
#[test]
fn a_message_that_would_play_while_the_card_is_closed_opens_it() {
    let mut shell = shell_on_dp1(VIDEO);
    assert_eq!(shell.message("video resume").text, "ok");
    assert!(!shell.shows(Content::Widget(NAME)));
    assert_eq!(video::status(), Status::Idle);
    shell.message(&format!("video play {LINK}"));
    let id = playing().id;
    shell.message("video close");
    shell.to_redraw();
    assert_eq!(shell.message("video resume").text, "ok");
    assert!(shell.shows(Content::Widget(NAME)));
    assert_eq!(playing().id, id);
    assert!(!playing().state.paused);
    shell.message("video close");
    shell.to_redraw();
    video::let_go();
    assert_eq!(shell.message("video resume").text, "ok");
    assert!(shell.shows(Content::Widget(NAME)));
    assert_eq!(playing().state.link, LINK);
    assert!(!playing().state.paused);
}

/// An hour closed, as the shell's wake has it: the player lets go of its
/// core, and the next opening loads the video again where it was, playing
/// as it did at the close.
#[test]
fn after_an_hour_closed_the_core_goes_and_the_opening_loads_it_again_from_its_spot() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    shell.message("video seek +30");
    let id = playing().id;
    assert_eq!(video::let_go_at(), None, "while the card is open");
    video::stand_in_let_go_after(Duration::ZERO);
    shell.message("video close");
    let at = video::let_go_at().unwrap();
    assert!(shell.wake().is_some_and(|wake| wake <= at));
    shell.to_redraw();
    assert_eq!(video::status(), Status::Idle);
    assert_eq!(video::let_go_at(), None);
    shell.message("video open");
    let p = playing();
    assert_ne!(p.id, id);
    assert_eq!(p.state.link, LINK);
    assert_eq!(p.state.position, stand_in::POSITION + 30.0);
    assert!(!p.state.paused);
}

/// [`video::let_go`] stands in for the restart, as the state file is none
/// under test: the player keeps nothing loaded, as tonish started again,
/// and the opening loads the current video at its spot, volume, mute and
/// speed.
#[test]
fn the_current_video_comes_back_after_a_restart_at_its_spot_volume_and_speed() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    shell.message("video seek +30");
    shell.message("video volume 40");
    shell.message("video speed 1.5");
    shell.key(POPUP, Key::Char('m'));
    shell.message("video close");
    shell.to_redraw();
    video::let_go();
    assert_eq!(video::status(), Status::Idle);
    assert_eq!(shell.message("video").text, "nothing playing");
    shell.message("video open");
    let state = playing().state;
    assert_eq!(state.link, LINK);
    assert_eq!(
        (state.position, state.volume, state.muted, state.speed),
        (stand_in::POSITION + 30.0, 40.0, true, 1.5)
    );
    assert!(!state.paused);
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
    // Escape closes the card, which pauses the video.
    shell.key(POPUP, Key::Escape);
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)));
    assert!(playing().state.paused);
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

// ── Filling the monitor ──────────────────────────────────────────────────────

/// The video playing in its card, open and at rest, and then filling its
/// monitor.
fn filled() -> Shell {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    play(&mut shell, 1.5);
    assert_eq!(shell.message("video fullscreen").text, "fullscreen");
    shell.to_redraw();
    play(&mut shell, 0.1);
    shell
}

/// The boxes of the inlays the popup's frame cuts out.
fn inlays(shell: &mut Shell) -> Vec<[renderer::Point; 2]> {
    play(shell, 0.1).inlays.iter().map(|i| i.rect).collect()
}

/// Its monitor's whole box.
fn whole() -> [renderer::Point; 2] {
    [
        renderer::Point::new(0.0, 0.0),
        renderer::Point::new(1920.0, 1080.0),
    ]
}

/// Over the cards and the bars on its popup, one inlay, the monitor's;
/// the popup takes the monitor's whole input meanwhile.
#[test]
fn a_fullscreen_widget_is_drawn_over_the_whole_popup() {
    let mut shell = filled();
    assert!(shell.filled(DP1));
    assert_eq!(inlays(&mut shell), [whole()]);
    assert_eq!(shell.popup().unwrap().input, [(0, 0, 1920, 1080)]);
    assert_eq!(shell.message("video fullscreen").text, "card");
    shell.to_redraw();
    let card = inlays(&mut shell);
    assert_eq!(card.len(), 1);
    assert_ne!(card[0], whole());
    assert_ne!(shell.popup().unwrap().input, [(0, 0, 1920, 1080)]);
}

/// Far from the card, and over the bar: the press is on the video, which
/// it pauses, and the card stays; back in the card, the same press closes
/// it, as any press outside an unpinned card.
#[test]
fn a_press_outside_the_card_goes_to_a_fullscreen_widget_and_keeps_the_card() {
    let mut shell = filled();
    let clock = widget_on_bar(&mut shell, "clock");
    let bar = on_popup(&mut shell, clock);
    // Each in a shell of its own, as two presses so soon after each other
    // would be a double click.
    for at in [(1800.0, 900.0), bar] {
        let mut shell = filled();
        shell.pressed(POPUP, at, Button::Left);
        shell.released(POPUP, at, Button::Left);
        shell.to_redraw();
        assert!(playing().state.paused, "{at:?}");
        assert!(
            shell.shows(Content::Widget(NAME)) && shell.filled(DP1),
            "{at:?}"
        );
    }
    shell.message("video fullscreen");
    shell.pressed(POPUP, (1800.0, 900.0), Button::Left);
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)));
}

/// Back to the card, which stays open; a second closes the card.
#[test]
fn escape_goes_to_a_fullscreen_widget_first() {
    let mut shell = filled();
    shell.key(POPUP, Key::Escape);
    shell.to_redraw();
    assert!(!shell.filled(DP1));
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(!playing().state.paused);
    shell.key(POPUP, Key::Escape);
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)));
}

/// The keys of the card work over the video filling its monitor too.
#[test]
fn f_and_escape_go_back_to_the_card() {
    let mut shell = shell_on_dp1(VIDEO);
    shell.message(&format!("video play {LINK}"));
    play(&mut shell, 1.5);
    shell.key(POPUP, Key::Char('f'));
    shell.to_redraw();
    assert!(shell.filled(DP1));
    shell.key(POPUP, Key::Char(' '));
    assert!(playing().state.paused);
    shell.key(POPUP, Key::Char('f'));
    shell.to_redraw();
    assert!(!shell.filled(DP1));
    shell.key(POPUP, Key::Char('f'));
    shell.key(POPUP, Key::Escape);
    shell.to_redraw();
    assert!(!shell.filled(DP1) && shell.shows(Content::Widget(NAME)));
}

/// It opens the card first where it is closed, and an error says why it
/// can't.
#[test]
fn video_fullscreen_answers_card_or_fullscreen() {
    let mut shell = shell_on_dp1(VIDEO);
    assert_eq!(
        shell.message("video fullscreen").text,
        "error: nothing plays"
    );
    assert!(!shell.shows(Content::Widget(NAME)));
    shell.message(&format!("video play {LINK}"));
    assert_eq!(shell.message("video fullscreen").text, "fullscreen");
    assert!(shell.filled(DP1));
    assert_eq!(shell.message("video fullscreen").text, "card");
    assert!(!shell.filled(DP1) && shell.shows(Content::Widget(NAME)));
    shell.message("video close");
    shell.to_redraw();
    assert_eq!(shell.message("video fullscreen").text, "fullscreen");
    assert!(shell.shows(Content::Widget(NAME)) && shell.filled(DP1));
    assert!(!playing().state.paused);
    shell.inlay_failed(playing().id);
    assert_eq!(
        shell.message("video fullscreen").text,
        "error: the video does not show, only its sound plays"
    );
}

/// The compositor closing the popup drops its cards, which tells no widget:
/// the next opening shows the card.
#[test]
fn a_card_dropped_with_its_popup_opens_again_as_a_card() {
    let mut shell = filled();
    shell.popup_closed(DP1);
    shell.to_redraw();
    assert!(!shell.shows(Content::Widget(NAME)));
    shell.message("video open");
    assert!(shell.shows(Content::Widget(NAME)));
    assert!(!shell.filled(DP1));
}

/// A card opened by a click, which closes once the pointer has gone, stays
/// filling its monitor while the pointer is on another.
#[test]
fn a_fullscreen_card_stays_while_the_pointer_is_on_another_monitor() {
    let mut shell = shell_on_dp1(
        r#"return { widgets = { right = { "video", "clock" } }, panel = { close_after = 0.1 } }"#,
    );
    shell.message(&format!("video play {LINK}"));
    shell.message("video close");
    shell.to_redraw();
    click_on_bar(&mut shell, NAME);
    play(&mut shell, 1.5);
    assert!(shell.close_after().is_some());
    assert_eq!(shell.message("video fullscreen").text, "fullscreen");
    shell.to_redraw();
    shell.left(POPUP);
    past_100_ms(&mut shell);
    assert!(shell.filled(DP1));
    assert!(!playing().state.paused);
}

/// A pinned card filling its monitor stays while the pointer passes over a
/// card waiting on another, which takes its place at a pass once the video
/// is back in its card.
#[test]
fn a_waiting_card_on_another_monitor_leaves_a_fullscreen_card_be_until_it_ends() {
    let mut shell = Shell::new(
        r#"return { frame = { width = 8 }, widgets = { right = { "video", "clock" } } }"#.into(),
    );
    shell.surfaces(&output(1, "DP-1"));
    shell.surfaces(&output(2, "DP-3"));
    let clock = shell.widget_on(DP3, "clock").unwrap();
    let bar = On::Surface(DP3, clock.surface);
    shell.pressed(bar, clock.middle, Button::Left);
    shell.released(bar, clock.middle, Button::Left);
    play_on(&mut shell, DP3, 1.5);
    let clock_grip = grip(&shell);
    pin_on(&mut shell, DP3, clock_grip);
    click_on_bar(&mut shell, NAME);
    shell.message(&format!("video play {LINK}"));
    play(&mut shell, 1.5);
    let video_grip = grip(&shell);
    pin(&mut shell, video_grip);
    assert!(shell.popup.as_ref().is_some_and(liquid::Card::pinned));
    assert_eq!(shell.message("video fullscreen").text, "fullscreen");
    shell.to_redraw();
    let waiting = (shell.others.iter())
        .find(|o| o.content == Content::Widget("clock"))
        .map(|o| o.card.rect())
        .unwrap();
    let over = (
        (waiting[0].x + waiting[1].x) / 2.0,
        (waiting[0].y + waiting[1].y) / 2.0,
    );
    shell.moved(On::Popup(DP3), over);
    shell.to_redraw();
    assert!(shell.content == Content::Widget(NAME) && shell.filled(DP1));
    assert!(!playing().state.paused);
    assert_eq!(shell.message("video fullscreen").text, "card");
    shell.to_redraw();
    shell.moved(On::Popup(DP3), over);
    assert!(shell.content == Content::Widget("clock"));
}
