//! The player, as mpv tells it of what plays, and the link it holds back
//! until the card can show the video; the widget: the screen on the bar,
//! its hover, and the card that cuts the video out over its title and its
//! time; and the recommendations the card shows with nothing playing,
//! their feed, their thumbnails and their rows. Everything plays with the
//! stand-in, which needs no libmpv, and the feed is the stand-in's, which
//! needs no yt-dlp; the shell's tests take its messages.

use std::fs;
use std::path::Path;

use engine::renderer::InlayId;
use jiff::{SignedDuration, Zoned};
use renderer::{Point, Scene};

use super::feed::Loaded;
use super::mpv::Told;
use super::player::{Load, Playing, cookies, stand_in_status};
use super::stand_in::{FAILURE, FeedAnswer, feed_answers, loads};
use super::*;
use crate::config::Config;
use crate::icons::symbols::drawn;
use crate::panel::Orientation;
use crate::testing::{Folder, near, with_pen, written_in};

/// What `video.login` names, for a card that shows the recommendations.
const LOGIN: &str = "firefox";

/// On a bar along the top at the shipped size, with `video.login` set to
/// `login`.
fn widget_with(login: &str) -> Video {
    let mut config = Config::default();
    config.video.login = login.into();
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let symbols = Symbols::from_config(&config);
    Video::new(
        &config.video,
        &symbols,
        config.font.size,
        fit,
        config.panel.radius,
    )
}

/// As shipped, without a login.
fn widget() -> Video {
    widget_with("")
}

/// With a login, so that its card shows the recommendations while nothing
/// plays.
fn feeding() -> Video {
    widget_with(LOGIN)
}

/// The card's box, at the popup's corner.
fn rect() -> [Point; 2] {
    let (w, h) = widget().panel_size();
    [Point::new(0.0, 0.0), Point::new(w, h)]
}

/// The card as it is drawn `fade` of the way open.
fn card(fade: f32) -> Scene {
    shown(&widget(), fade, None)
}

/// `video`'s card as it is drawn `fade` of the way open, the pointer at
/// `pointer`.
fn shown(video: &Video, fade: f32, pointer: Option<Point>) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| video.draw_panel(&mut scene, rect(), fade, pointer, pen));
    scene
}

/// Whether `scene` writes `text` at `size`, the shipped size's.
fn writes(scene: &Scene, text: &str, size: f32) -> bool {
    written_in(scene, Family::Sans, text, size).is_some_and(|at| !at.is_empty())
}

/// Whether the card writes `text` in the notes' size.
fn notes(scene: &Scene, text: &str) -> bool {
    writes(scene, text, SMALL + 1.0)
}

/// What the card shows of `link` before mpv tells of it.
fn linked(link: &str) -> State {
    State {
        link: link.to_owned(),
        ..State::default()
    }
}

fn playing() -> Playing {
    match status() {
        Status::Playing(p) => p,
        other => panic!("nothing plays: {other:?}"),
    }
}

/// The middle of the video on the card.
fn on_the_video() -> Point {
    let [v0, v1] = widget().screen(rect());
    Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0)
}

// ── The player and the card ──────────────────────────────────────────────────

#[test]
fn a_title_and_a_length_come_from_mpv_s_properties() {
    let mut s = linked("https://example.com/v");
    assert!(s.after(&Told::Text("media-title", Some("A walk".into()))));
    assert!(s.after(&Told::Number("duration", Some(365.4))));
    assert_eq!(
        (s.title.as_deref(), s.length),
        (Some("A walk"), Some(365.4))
    );
    assert_eq!(time(&s), "0:00 / 6:05");
    // The same to the second, the card has nothing new to show.
    assert!(!s.after(&Told::Number("duration", Some(365.9))));
    // An empty title is none, which leaves the link in its place.
    assert!(s.after(&Told::Text("media-title", Some(String::new()))));
    assert_eq!(title(&s), "https://example.com/v");
    // Until mpv knows a length, as of a stream, the time stands alone.
    assert!(s.after(&Told::Number("duration", None)));
    assert_eq!(time(&s), "0:00");
}

#[test]
fn the_time_wakes_the_card_only_when_its_second_changes() {
    let mut s = State::default();
    assert!(!s.after(&Told::Number("time-pos", Some(0.4))));
    assert!(s.after(&Told::Number("time-pos", Some(1.02))));
    assert!(!s.after(&Told::Number("time-pos", Some(1.9))));
    assert_eq!(s.position, 1.9);
    assert!(s.after(&Told::Number("time-pos", Some(3725.0))));
    assert_eq!(time(&s), "1:02:05");
    // None, as while a file loads, is its start.
    assert!(s.after(&Told::Number("time-pos", None)));
    assert_eq!(s.position, 0.0);
}

#[test]
fn a_pause_and_the_end_wake_the_card() {
    let mut s = State::default();
    assert!(s.after(&Told::Flag("pause", Some(true))) && s.paused);
    assert!(!s.after(&Told::Flag("pause", Some(true))));
    assert!(s.after(&Told::Flag("eof-reached", Some(true))) && s.ended);
    assert!(s.after(&Told::Flag("pause", None)) && !s.paused);
    assert!(s.after(&Told::Flag("eof-reached", Some(false))) && !s.ended);
    // What tonish doesn't follow changes nothing.
    assert!(!s.after(&Told::Flag("mute", Some(true))));
    assert!(!s.after(&Told::Shutdown));
}

#[test]
fn a_link_that_fails_to_play_names_the_reason() {
    let mut s = linked("https://example.com/gone");
    assert!(s.after(&Told::Failed("loading failed".into())));
    assert_eq!(s.error.as_deref(), Some("loading failed"));
    let id = InlayId::new();
    stand_in_status(Status::Playing(Playing {
        id,
        state: s,
        sound_only: false,
    }));
    assert_eq!(shows(), "could not play the link");
    let scene = card(1.0);
    assert!(scene.inlays.is_empty());
    assert!(notes(&scene, "could not play the link"));
    assert!(
        written_in(&scene, Family::Sans, "loading failed", SMALL).is_some_and(|a| !a.is_empty())
    );
    assert!(painter(id).is_none());
}

#[test]
fn without_libmpv_the_player_says_it_needs_mpv() {
    stand_in::without_mpv();
    play("https://example.com/v", "");
    assert_eq!(status(), Status::NoMpv);
    assert_eq!(shows(), "needs mpv (libmpv)");
    let scene = card(1.0);
    assert!(scene.inlays.is_empty());
    assert!(notes(&scene, "needs mpv (libmpv)"));
    assert!(!widget().pressable(on_the_video(), rect()));
}

#[test]
fn play_with_another_link_replaces_the_one_playing() {
    play("https://example.com/first", "");
    let first = playing();
    play("https://example.com/second", "");
    let second = playing();
    assert_eq!(second.state.link, "https://example.com/second");
    assert_ne!(first.id, second.id);
    // The engine finds no painter for the video gone.
    assert!(painter(first.id).is_none());
    assert!(painter(second.id).is_some());
}

/// Once the card is fully open: while it grows, folds or moves, a dark box
/// stands in for the video, whose inlay knows nothing of the card's shape.
#[test]
fn the_card_cuts_out_the_video_at_16_by_9_under_its_title() {
    play("https://example.com/v", "");
    let scene = card(1.0);
    assert_eq!(scene.inlays.len(), 1);
    let inlay = scene.inlays[0];
    assert_eq!(inlay.id, playing().id);
    let [v0, v1] = inlay.rect;
    let (w, h) = (v1.x - v0.x, v1.y - v0.y);
    assert!((w / h - 16.0 / 9.0).abs() < 1e-4, "{w} × {h}");
    assert!(v0.x > rect()[0].x && v1.x < rect()[1].x);
    let title = written_in(&scene, Family::Sans, stand_in::TITLE, TITLE_SIZE).unwrap();
    assert_eq!(title.len(), 1);
    assert!(title[0][0].y > v1.y, "the title at {:?}", title[0]);
    let time = written_in(&scene, Family::Sans, "1:42 / 6:05", SMALL).unwrap();
    assert!(time.len() == 1 && time[0][0].y > title[0][1].y);
    assert!(card(0.6).inlays.is_empty());
}

#[test]
fn a_click_on_the_video_pauses_and_resumes_it() {
    play("https://example.com/v", "");
    let (video, rect) = (widget(), rect());
    let left = engine::Button::Left;
    assert!(changed());
    assert_eq!(
        video.press_panel(on_the_video(), rect, left),
        Pressed::Redraw
    );
    assert!(playing().state.paused && changed());
    assert_eq!(
        video.press_panel(on_the_video(), rect, left),
        Pressed::Redraw
    );
    assert!(!playing().state.paused);
    // Not on the title, nor with the right button.
    let [_, v1] = video.screen(rect);
    let below = Point::new(on_the_video().x, v1.y + 10.0);
    assert_eq!(video.press_panel(below, rect, left), Pressed::Nothing);
    let right = engine::Button::Right;
    assert_eq!(
        video.press_panel(on_the_video(), rect, right),
        Pressed::Nothing
    );
    assert!(!playing().state.paused);
}

#[test]
fn with_nothing_playing_the_card_says_how_to_play_a_link() {
    let scene = card(1.0);
    assert!(scene.inlays.is_empty());
    assert!(notes(&scene, "tonish msg video play <link>"));
    assert!(
        written_in(&scene, Family::Sans, "Nothing playing", TITLE_SIZE)
            .is_some_and(|a| !a.is_empty())
    );
    assert_eq!(shows(), "nothing playing");
    assert!(!widget().pressable(on_the_video(), rect()));
}

#[test]
fn after_the_inlay_fails_the_card_says_the_sound_plays_alone() {
    play("https://example.com/v", "");
    let id = playing().id;
    changed();
    sound_only(InlayId::new());
    assert!(!playing().sound_only && !changed(), "another video's");
    sound_only(id);
    assert!(playing().sound_only && changed());
    let scene = card(1.0);
    assert!(scene.inlays.is_empty());
    assert!(notes(&scene, "needs the GPU, playing the sound only"));
    assert!(!widget().pressable(on_the_video(), rect()));
}

#[test]
fn the_screen_on_the_bar_is_lit_while_a_video_plays() {
    let color = || {
        let ((), icons) = drawn(|| {
            let mut scene = Scene::new();
            with_pen(|pen| widget().draw(&mut scene, Point::new(200.0, 20.0), pen));
        });
        assert_eq!(icons.len(), 1);
        assert_eq!(icons[0].symbol, Symbol::Film);
        icons[0].color
    };
    let (faint, lit) = with_pen(|pen| (pen.icons.rest(pen.theme).faded(0.5), pen.theme.primary));
    assert_eq!(color(), faint);
    play("https://example.com/v", "");
    assert_eq!(color(), lit);
    pause(true);
    assert_eq!(color(), faint);
    pause(false);
    stop();
    assert_eq!(color(), faint);
    assert_eq!(status(), Status::Idle);
}

#[test]
fn the_hover_names_the_video_and_its_time() {
    let figures = || {
        let facts = widget().facts(&Zoned::now()).unwrap();
        (facts.figures().into_iter())
            .map(|(l, v)| (l.to_owned(), v.to_owned()))
            .collect::<Vec<_>>()
    };
    let figure = |l: &str, v: &str| (l.to_owned(), v.to_owned());
    assert_eq!(figures(), [figure("Video", "nothing playing")]);
    play("https://example.com/v", "");
    assert_eq!(
        figures(),
        [
            figure("Video", stand_in::TITLE),
            figure("Time", "1:42 / 6:05")
        ]
    );
    assert_eq!(widget().show(&Zoned::now()), "A made-up video 1:42 / 6:05");
}

// ── Holding the link back ────────────────────────────────────────────────────

const SILENT: &str = "/home/me/a silent clip.mkv";

/// Loaded while the video is off, a file without sound would have nothing
/// to play.
#[test]
fn the_link_waits_until_the_painter_starts_and_loads_with_the_video_on() {
    let mut load = Load::new(SILENT);
    assert_eq!(load.painted(), Some((SILENT.to_owned(), true)));
}

/// So that its sound plays alone.
#[test]
fn the_link_loads_with_the_video_off_once_the_inlay_fails() {
    let mut load = Load::new(SILENT);
    assert_eq!(load.failed(), Some((SILENT.to_owned(), false)));
}

/// Its sound plays, as from a card closed while the video shows.
#[test]
fn the_link_loads_with_the_video_off_once_the_card_closes_before_it_showed() {
    let mut load = Load::new(SILENT);
    assert_eq!(load.closed(), Some((SILENT.to_owned(), false)));
}

/// Whichever comes first takes it: the painter starting again in a card
/// opened again, or the card closing once the video showed, loads nothing.
#[test]
fn the_link_loads_only_once() {
    type Cue = fn(&mut Load) -> Option<(String, bool)>;
    let cues: [Cue; 3] = [Load::painted, Load::failed, Load::closed];
    for (i, first) in cues.iter().enumerate() {
        let mut load = Load::new(SILENT);
        assert!(first(&mut load).is_some(), "cue {i}");
        for then in cues {
            assert_eq!(then(&mut load), None, "after cue {i}");
        }
    }
}

// ── The feed ─────────────────────────────────────────────────────────────────

fn args(command: &std::process::Command) -> Vec<String> {
    (command.get_args())
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_feed_s_command_names_the_login_and_asks_for_30() {
    let command = feed::command("brave");
    assert_eq!(command.get_program(), "yt-dlp");
    assert_eq!(
        args(&command),
        [
            "--cookies-from-browser",
            "brave",
            "--flat-playlist",
            "--playlist-items",
            "1:30",
            "-J",
            ":ytrec"
        ]
    );
}

/// yt-dlp reads the profile's path as it is, and no shell stands between
/// to expand it.
#[test]
fn a_tilde_in_the_login_s_profile_is_expanded() {
    let home = crate::xdg::home().unwrap();
    let home = home.display();
    for (login, browser) in [
        (
            "firefox:~/.zen/x5k2kz6i.Default (release)",
            format!("firefox:{home}/.zen/x5k2kz6i.Default (release)"),
        ),
        // A keyring before it and a container after it stay as they are.
        (
            "firefox+basictext:~/.mozilla/a::Work",
            format!("firefox+basictext:{home}/.mozilla/a::Work"),
        ),
        // A profile by its name, or a path without a `~` at its start.
        (" chrome:Profile 1 ", "chrome:Profile 1".into()),
        ("firefox:/srv/~me", "firefox:/srv/~me".into()),
        ("brave", "brave".into()),
    ] {
        assert_eq!(feed::browser(login), browser, "{login}");
    }
    let command = feed::command("firefox:~/p");
    assert_eq!(args(&command)[1], format!("firefox:{home}/p"));
}

/// As yt-dlp's `-J` printed the feed when it was measured, with the fields
/// tonish reads and one it doesn't.
const PAGE: &str = r#"{"id": "recommended", "entries": [
    {"ie_key": "Youtube", "id": "dQw4w9WgXcQ",
     "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
     "title": " A walk through Kyoto at dawn ", "channel": "Walk Along",
     "duration": 3734.4,
     "thumbnails": [{"url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg?sqp=a",
                     "width": 360, "height": 202}]},
    {"ie_key": "Youtube", "id": "abc-_123", "title": "No channel, no link",
     "duration": null},
    {"ie_key": "YoutubeTab", "id": "PL0123",
     "url": "https://www.youtube.com/playlist?list=PL0123", "title": "A playlist"},
    null
]}"#;

/// The thumbnails yt-dlp lists are WebP, which tonish can't read, so each
/// video's is YouTube's own JPEG, and a playlist has none.
#[test]
fn entries_take_the_title_channel_length_and_youtube_s_jpeg_thumbnail() {
    let entry = |id: &str, link: &str, title: &str, channel: &str, length, thumb: bool| Entry {
        id: id.into(),
        link: link.into(),
        title: title.into(),
        channel: channel.into(),
        length,
        live: false,
        thumb: thumb.then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
    };
    assert_eq!(
        feed::entries(PAGE).unwrap(),
        [
            entry(
                "dQw4w9WgXcQ",
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
                "A walk through Kyoto at dawn",
                "Walk Along",
                Some(3734),
                true
            ),
            entry(
                "abc-_123",
                "https://www.youtube.com/watch?v=abc-_123",
                "No channel, no link",
                "",
                None,
                true
            ),
            entry(
                "PL0123",
                "https://www.youtube.com/playlist?list=PL0123",
                "A playlist",
                "",
                None,
                false
            ),
        ]
    );
    assert_eq!(feed::entries("{}").unwrap(), []);
    assert!(feed::entries("ERROR: not JSON").is_err());
}

/// Nor one without an id, which names its thumbnail.
#[test]
fn an_entry_without_a_title_is_skipped() {
    let page = r#"{"entries": [
        {"id": "a", "title": "Kept"},
        {"id": "b"},
        {"id": "c", "title": "   "},
        {"id": "d", "title": null},
        {"title": "No id"},
        {"id": "", "title": "An empty id"}
    ]}"#;
    let ids: Vec<String> = (feed::entries(page).unwrap().into_iter())
        .map(|e| e.id)
        .collect();
    assert_eq!(ids, ["a"]);
}

/// A stream that has ended has its length, and a length of 0 is none.
#[test]
fn a_live_entry_has_no_length() {
    let page = r#"{"entries": [
        {"id": "live", "title": "Lo-fi beats", "live_status": "is_live", "duration": 5400},
        {"id": "was", "title": "Last night's stream", "live_status": "was_live", "duration": 5400},
        {"id": "zero", "title": "No length", "duration": 0}
    ]}"#;
    let entries = feed::entries(page).unwrap();
    let got: Vec<_> = (entries.iter())
        .map(|e| (e.id.as_str(), e.live, e.length))
        .collect();
    assert_eq!(
        got,
        [
            ("live", true, None),
            ("was", false, Some(5400)),
            ("zero", false, None)
        ]
    );
}

#[test]
fn the_reason_a_load_failed_is_yt_dlp_s_last_error() {
    let errors = b"WARNING: [youtube] a warning\nERROR: first\n\
                   ERROR: [youtube:recommended] Sign in to confirm\n\n";
    assert_eq!(
        feed::said(errors).as_deref(),
        Some("[youtube:recommended] Sign in to confirm")
    );
    // Without an error, its last line, as a Python traceback's.
    let traceback = b"Traceback (most recent call last):\n  KeyError: 'x'\n";
    assert_eq!(feed::said(traceback).as_deref(), Some("KeyError: 'x'"));
    assert_eq!(feed::said(b"\n \n"), None);
}

/// Opened and closed again a few times, the card shows what it has; and
/// only its opening with nothing playing loads, as after a video stops.
#[test]
fn the_card_opening_loads_the_feed_only_after_ten_minutes() {
    let video = feeding();
    play("https://example.com/v", LOGIN);
    shown(&video, 1.0, None);
    assert_eq!(loads(), 0, "while a video plays");
    stop();
    shown(&video, 1.0, None);
    assert_eq!(loads(), 1);
    shown(&video, 1.0, None);
    assert_eq!(loads(), 1, "the same opening");
    video.panel_closed();
    shown(&video, 1.0, None);
    assert_eq!(loads(), 1, "opened again at once");
    let now = Zoned::now();
    let ago = |secs| now.checked_sub(SignedDuration::from_secs(secs)).unwrap();
    let loaded = |secs| Loaded {
        entries: stand_in::entries().into(),
        at: ago(secs),
    };
    assert!(!Feed::Ready(loaded(599)).due(&now));
    assert!(Feed::Ready(loaded(600)).due(&now));
    let failed = |secs| Feed::Failed {
        reason: FAILURE.into(),
        at: ago(secs),
        last: Some(loaded(3600)),
    };
    assert!(!failed(599).due(&now));
    assert!(failed(600).due(&now));
    // A load that runs never runs again, while with none yet, or without
    // yt-dlp, which may have come since, it loads.
    let loading = Feed::Loading {
        last: Some(loaded(3600)),
    };
    assert!(!loading.due(&now));
    assert!(Feed::Unloaded.due(&now) && Feed::NoYtDlp.due(&now));
}

#[test]
fn refresh_loads_the_feed_whatever_its_age() {
    shown(&feeding(), 1.0, None);
    assert!(refresh(LOGIN));
    assert!(refresh(LOGIN));
    assert_eq!(loads(), 3);
    assert_eq!(feed::feed().entries(), stand_in::entries());
}

/// The rows of the last load stay while the next runs, and the box says
/// that they load only while it has none.
#[test]
fn while_the_feed_loads_the_card_says_so() {
    let last = Loaded {
        entries: stand_in::entries().into(),
        at: Zoned::now(),
    };
    let first = Feed::Loading { last: None };
    assert_eq!(feed_note(&first), Some("loading your recommendations…"));
    assert_eq!(feed_line(&first), "loading…");
    let again = Feed::Loading { last: Some(last) };
    assert_eq!(feed_note(&again), None);
    assert_eq!(feed_line(&again), "loading…");
}

#[test]
fn a_failed_load_keeps_the_last_entries_and_names_the_reason() {
    let video = feeding();
    feed_answers(FeedAnswer::Fails);
    let scene = shown(&video, 1.0, None);
    assert!(notes(&scene, "could not load your recommendations"));
    assert!(writes(&scene, &format!("could not load: {FAILURE}"), SMALL));
    feed_answers(FeedAnswer::Videos);
    assert!(refresh(LOGIN));
    feed_answers(FeedAnswer::Fails);
    for _ in 0..2 {
        assert!(refresh(LOGIN));
        let Feed::Failed { reason, last, .. } = feed::feed() else {
            panic!("not failed: {:?}", feed::feed());
        };
        assert_eq!(reason, FAILURE);
        let last = last.map(|l| l.entries.to_vec());
        assert_eq!(last, Some(stand_in::entries()));
    }
    let scene = shown(&video, 1.0, None);
    assert!(writes(&scene, &format!("could not load: {FAILURE}"), SMALL));
    assert!(
        writes(&scene, stand_in::FEED[0].1, CHANNEL.0),
        "the rows stay"
    );
    assert!(!notes(&scene, "could not load your recommendations"));
}

/// As shipped, the card is as it was before the recommendations.
#[test]
fn without_a_login_nothing_loads() {
    let video = widget();
    let (scene, icons) = drawn(|| shown(&video, 1.0, None));
    assert!(writes(&scene, "Nothing playing", TITLE_SIZE));
    assert!(notes(&scene, "tonish msg video play <link>"));
    assert!(icons.iter().all(|i| i.symbol != Symbol::Refresh));
    assert!(!refresh("") && !refresh("  "));
    feed::opened(" ");
    assert_eq!(loads(), 0);
    assert!(!video.follows_pointer());
    assert!(!video.scroll_panel(on_the_video(), rect(), 1.0));
}

/// Whole, spaces, brackets and commas too, its `~` expanded as for the
/// feed.
#[test]
fn mpv_gets_the_login_only_when_it_is_set() {
    assert_eq!(cookies(""), None);
    assert_eq!(cookies("  "), None);
    assert_eq!(
        cookies("brave").as_deref(),
        Some("cookies-from-browser=brave")
    );
    let home = crate::xdg::home().unwrap();
    let profile = "firefox:~/.zen/x5k2kz6i.Default (release),b";
    let expanded = format!(
        "cookies-from-browser=firefox:{}/.zen/x5k2kz6i.Default (release),b",
        home.display()
    );
    assert_eq!(cookies(&format!(" {profile} ")), Some(expanded));
}

// ── The thumbnails ───────────────────────────────────────────────────────────

/// 16 × 8 pixels, the left half red and the right half blue.
const JPEG: &[u8] = include_bytes!("../../picture/tiny.jpg");

/// A video in the feed whose thumbnail is at `thumb`, if anywhere.
fn video_with(id: &str, thumb: Option<&str>) -> Entry {
    Entry {
        id: id.into(),
        thumb: thumb.map(str::to_owned),
        ..stand_in::entries()[0].clone()
    }
}

fn address(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
}

/// Nor those that have none, or whose id could name a file elsewhere.
#[test]
fn only_the_thumbnails_the_cache_lacks_are_fetched() {
    let folder = Folder::new("video-thumbs-missing");
    let dir = folder.path();
    fs::write(dir.join("had.jpg"), JPEG).unwrap();
    let entries = [
        video_with("had", Some(&address("had"))),
        video_with("new", Some(&address("new"))),
        video_with("PL0123", None),
        video_with("../../escape", Some(&address("escape"))),
    ];
    assert_eq!(
        thumbs::missing(&entries, dir),
        [(address("new"), dir.join("new.jpg"))]
    );
}

/// One curl for them all, six at a time, each failed fetch leaving no
/// file behind.
#[test]
fn curl_s_command_fetches_them_in_parallel_into_the_cache() {
    let dir = Path::new("/home/me/.cache/tonish/video");
    let missing = [
        (address("a"), dir.join("a.jpg")),
        (address("b"), dir.join("b.jpg")),
    ];
    let command = thumbs::command(&missing);
    assert_eq!(command.get_program(), "curl");
    let file = |id: &str| format!("{}/{id}.jpg", dir.display());
    assert_eq!(
        args(&command),
        [
            "--silent",
            "--show-error",
            "--fail",
            "--remove-on-error",
            "--parallel",
            "--parallel-max",
            "6",
            "--max-time",
            "15",
            "-o",
            &file("a"),
            &address("a"),
            "-o",
            &file("b"),
            &address("b"),
        ]
    );
}

#[test]
fn the_prune_keeps_only_the_feed_s_thumbnails() {
    let folder = Folder::new("video-thumbs-prune");
    let dir = folder.path();
    for name in ["kept.jpg", "gone.jpg", "stray.part"] {
        fs::write(dir.join(name), JPEG).unwrap();
    }
    thumbs::prune(&[video_with("kept", Some(&address("kept")))], dir);
    let left: Vec<String> = (fs::read_dir(dir).unwrap().flatten())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["kept.jpg"]);
    // A folder that isn't there stays so.
    let none = dir.join("none");
    thumbs::prune(&[], &none);
    assert!(!none.exists());
}

/// Cut from the middle of a picture wider than the row's, as YouTube's
/// 4:3 one with its black bars is taller.
#[test]
fn a_thumbnail_is_covered_to_the_row_s_size_with_round_corners() {
    let folder = Folder::new("video-thumbs-make");
    let file = folder.path().join("tiny.jpg");
    fs::write(&file, JPEG).unwrap();
    let (w, h) = (112, 63);
    let pixmap = thumbs::make(&file, (w, h), 6.0).unwrap();
    assert_eq!(pixmap.size(), (w, h));
    let px = |x, y| crate::testing::at(pixmap.rgba(), w, (x, y));
    assert!(
        near(px(10, h / 2), [200, 40, 40, 255], 8),
        "{:?}",
        px(10, h / 2)
    );
    let right = px(w - 10, h / 2);
    assert!(near(right, [40, 80, 200, 255], 8), "{right:?}");
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        assert_eq!(px(x, y)[3], 0, "corner {x}, {y}");
    }
    for (x, y) in [(w / 2, 0), (0, h / 2), (w - 1, h / 2), (w / 2, h - 1)] {
        assert_eq!(px(x, y)[3], 255, "side {x}, {y}");
    }
}

/// A WebP, as YouTube's larger thumbnails are whatever their names say,
/// or a JPEG cut short: the row shows its tile in its place.
#[test]
fn a_thumbnail_that_fails_to_decode_is_left_as_a_tile() {
    let folder = Folder::new("video-thumbs-broken");
    for (name, bytes) in [
        ("webp.jpg", b"RIFF\x24\0\0\0WEBPVP8 ".as_slice()),
        ("cut.jpg", &JPEG[..JPEG.len() / 3]),
    ] {
        let file = folder.path().join(name);
        fs::write(&file, bytes).unwrap();
        assert!(thumbs::make(&file, (112, 63), 6.0).is_none(), "{name}");
    }
    let [t0, _] = thumbnail();
    assert_eq!(tiles(&row_of(&stand_in::entries()[0])), [t0]);
}

// ── The rows ─────────────────────────────────────────────────────────────────

/// `entry`'s row alone, at the top of the box, on a card at the popup's
/// corner at the shipped size.
fn row_of(entry: &Entry) -> Scene {
    let mut scene = Scene::new();
    let size = widget().size;
    with_pen(|pen| {
        let mut s = Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), size, 1.0).wide(WIDTH);
        draw_row(&mut s, entry, INSET, false);
    });
    scene
}

/// The thumbnail's box in the row [`row_of`] draws.
fn thumbnail() -> [Point; 2] {
    let top = INSET + ROW_GAP;
    [
        Point::new(INSET, top),
        Point::new(INSET + THUMB.0, top + THUMB.1),
    ]
}

/// The top-left corners of the tiles that stand in for the thumbnails in
/// `scene`, as all of them do under test, which fetches none.
fn tiles(scene: &Scene) -> Vec<Point> {
    let tile = with_pen(|pen| pen.theme.on_surface.alpha(0.045));
    let sized = |[a, b]: &[Point; 2]| {
        ((b.x - a.x) - THUMB.0).abs() < 0.01 && ((b.y - a.y) - THUMB.1).abs() < 0.01
    };
    (scene.shapes.iter())
        .filter(|s| s.color() == tile)
        .map(|s| s.bounds())
        .filter(sized)
        .map(|[a, _]| a)
        .collect()
}

/// When the feed loaded, as the line under the heading says it.
fn loaded_at() -> String {
    let feed = feed::feed();
    feed.loaded().unwrap().at.strftime("%H:%M").to_string()
}

/// From the first down, as many as the box holds, each its thumbnail and
/// the room round it high, under the count and when they loaded.
#[test]
fn with_nothing_playing_the_box_shows_the_feed_as_rows() {
    let video = feeding();
    let scene = shown(&video, 1.0, None);
    assert!(scene.inlays.is_empty());
    assert!(writes(&scene, "Recommended", TITLE_SIZE));
    let line = format!("12 videos · loaded {}", loaded_at());
    assert!(writes(&scene, &line, SMALL), "{line}");
    assert!(!notes(&scene, "tonish msg video play <link>"));
    let [v0, v1] = video.screen(rect());
    // The rows whole in the box; the one the box's bottom cuts is clipped.
    let whole = ((v1.y - v0.y) / ROW).floor() as usize;
    let tops: Vec<f32> = tiles(&scene).iter().map(|a| a.y).collect();
    assert_eq!(tops.len(), whole, "{tops:?}");
    for (i, top) in tops.iter().enumerate() {
        let want = v0.y + i as f32 * ROW + ROW_GAP;
        assert!((top - want).abs() < 0.01, "row {i} at {top}, not {want}");
    }
    for (_, channel, _) in &stand_in::FEED[..whole] {
        assert!(writes(&scene, channel, CHANNEL.0), "{channel}");
    }
    assert!(!writes(&scene, stand_in::FEED[whole + 1].1, CHANNEL.0));
}

/// On black, or on the scheme's alert colour for a live video, in the
/// thumbnail's bottom right corner.
#[test]
fn a_row_shows_its_length_or_live_on_its_thumbnail() {
    let [t0, t1] = thumbnail();
    let in_its_corner = |[a, b]: [Point; 2]| {
        let middle = Point::new((t0.x + t1.x) / 2.0, (t0.y + t1.y) / 2.0);
        a.x >= middle.x && a.y >= middle.y && b.x <= t1.x && b.y <= t1.y
    };
    let badge = |scene: &Scene, text: &str, fill: Rgba| {
        let written = written_in(scene, Family::Sans, text, BADGE.0).unwrap();
        let under = (scene.shapes.iter()).any(|s| s.color() == fill && in_its_corner(s.bounds()));
        written.len() == 1 && in_its_corner(written[0]) && under
    };
    let black = Rgba::from_rgb(0, 0, 0, 0.78);
    let mut entry = stand_in::entries()[0].clone();
    entry.length = Some(2292);
    assert!(badge(&row_of(&entry), "38:12", black));
    entry.length = Some(3734);
    assert!(badge(&row_of(&entry), "1:02:14", black));
    let alert = with_pen(|pen| pen.theme.alert);
    (entry.live, entry.length) = (true, None);
    assert!(badge(&row_of(&entry), "LIVE", alert));
    // Neither, as where YouTube gives no length: nothing on it.
    entry.live = false;
    let scene = row_of(&entry);
    assert!(!scene.shapes.iter().any(|s| in_its_corner(s.bounds())));
}

/// The second line ends where the room does, and the channel goes under
/// the lines the title takes.
#[test]
fn a_long_title_is_cut_after_two_lines() {
    let ink = with_pen(|pen| pen.theme.on_surface.alpha(0.92));
    let drawn = |title: &str| {
        let entry = Entry {
            title: title.into(),
            ..stand_in::entries()[0].clone()
        };
        let scene = row_of(&entry);
        let lines: Vec<[Point; 2]> = (scene.shapes.iter())
            .filter(|s| s.color() == ink)
            .map(|s| s.bounds())
            .collect();
        let channel = written_in(&scene, Family::Sans, &entry.channel, CHANNEL.0).unwrap();
        (lines, channel[0])
    };
    let (short, under_one) = drawn("Short");
    assert_eq!(short.len(), 1);
    let long = "A title that goes on and on ".repeat(12);
    let long = long.trim();
    let (lines, under_two) = drawn(long);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1][0].y > lines[0][0].y);
    let room = WIDTH - INSET;
    assert!(lines.iter().all(|[_, b]| b.x <= room), "{lines:?}");
    let shown: f32 = lines.iter().map(|[a, b]| b.x - a.x).sum();
    let whole = with_pen(|pen| pen.width(long, ROW_TITLE.0));
    assert!(shown < whole / 2.0, "{shown} of {whole}");
    let down = under_two[0].y - under_one[0].y;
    assert!((down - ROW_TITLE.1).abs() < 0.5, "{down}");
}

/// A notch a row, gliding, from their top to where the last row ends at
/// the box's bottom; and from their top again once the card has closed.
#[test]
fn the_wheel_scrolls_the_rows_and_stops_at_their_end() {
    let video = feeding();
    shown(&video, 1.0, None);
    let (at, r) = (on_the_video(), rect());
    let [_, v1] = video.screen(r);
    let most = stand_in::FEED.len() as f32 * ROW - video.screen_height();
    let mut notches = 0;
    while video.scroll_panel(at, r, 1.0) {
        notches += 1;
        assert!(video.panel_moving(), "notch {notches}");
    }
    assert_eq!(notches, (most / ROW).ceil() as usize);
    assert_eq!(video.scroll.to.get(), most);
    // Where the glide ends.
    video.scroll.from.set((most, None));
    assert!(!video.panel_moving());
    let scene = shown(&video, 1.0, None);
    let last = *tiles(&scene).last().unwrap();
    assert!((last.y + THUMB.1 + ROW_GAP - v1.y).abs() < 0.01, "{last:?}");
    assert!(writes(&scene, stand_in::FEED[11].1, CHANNEL.0));
    assert!(!writes(&scene, stand_in::FEED[0].1, CHANNEL.0));
    assert!(video.scroll_panel(at, r, -1.0));
    while video.scroll_panel(at, r, -1.0) {}
    assert_eq!(video.scroll.to.get(), 0.0);
    video.scroll.glide(most);
    video.panel_closed();
    assert_eq!(video.scroll.now(), 0.0);
    // While a video plays, the wheel is not the rows'.
    play("https://example.com/v", LOGIN);
    assert!(!video.scroll_panel(at, r, 1.0));
}

/// The row under the pointer lights, and a click on it plays its video,
/// the row the scroll has brought there.
#[test]
fn a_click_on_a_row_plays_its_video() {
    let video = feeding();
    shown(&video, 1.0, None);
    let r = rect();
    let [v0, v1] = video.screen(r);
    let on_row = |i: f32| Point::new(v0.x + 200.0, v0.y + ROW * (i + 0.5));
    assert!(video.follows_pointer());
    let light = with_pen(|pen| pen.theme.on_surface.alpha(0.06));
    let scene = shown(&video, 1.0, Some(on_row(1.0)));
    let lit: Vec<_> = (scene.shapes.iter())
        .filter(|s| s.color() == light)
        .map(|s| s.bounds())
        .collect();
    assert_eq!(lit.len(), 1);
    assert!((lit[0][0].y - (v0.y + ROW)).abs() < 0.01, "{lit:?}");
    assert!((lit[0][1].y - (v0.y + 2.0 * ROW)).abs() < 0.01, "{lit:?}");
    let (left, right) = (engine::Button::Left, engine::Button::Right);
    assert!(video.pressable(on_row(1.0), r));
    let heading = Point::new(v0.x + 10.0, v1.y + TITLE);
    assert!(!video.pressable(heading, r));
    assert_eq!(video.press_panel(heading, r, left), Pressed::Nothing);
    assert_eq!(video.press_panel(on_row(1.0), r, right), Pressed::Nothing);
    assert_eq!(status(), Status::Idle);
    assert_eq!(video.press_panel(on_row(1.0), r, left), Pressed::Redraw);
    assert_eq!(playing().state.link, stand_in::entries()[1].link);
    assert!(!video.follows_pointer());
    assert_eq!(shown(&video, 1.0, None).inlays.len(), 1);
    stop();
    video.scroll.glide(2.0 * ROW);
    video.scroll.from.set((2.0 * ROW, None));
    assert_eq!(video.press_panel(on_row(0.0), r, left), Pressed::Redraw);
    assert_eq!(playing().state.link, stand_in::entries()[2].link);
}

/// Left of the close button, on the heading's line, lit under the pointer.
#[test]
fn the_refresh_button_loads_the_feed_again() {
    let video = feeding();
    let refresh_in = |pointer| {
        let ((), icons) = drawn(|| {
            shown(&video, 1.0, pointer);
        });
        (icons.into_iter())
            .find(|i| i.symbol == Symbol::Refresh)
            .expect("no refresh button")
    };
    let button = refresh_in(None);
    let (from_right, down) = video.panel_button();
    assert!((button.center.y - down).abs() < 0.01);
    assert!(button.center.x < rect()[1].x - from_right);
    assert_ne!(refresh_in(Some(button.center)).color, button.color);
    assert_eq!(loads(), 1);
    let r = rect();
    assert!(video.pressable(button.center, r));
    let left = engine::Button::Left;
    assert_eq!(video.press_panel(button.center, r, left), Pressed::Redraw);
    assert_eq!(loads(), 2);
}

#[test]
fn an_empty_feed_says_to_log_in() {
    feed_answers(FeedAnswer::Nothing);
    let video = feeding();
    let scene = shown(&video, 1.0, None);
    assert!(notes(
        &scene,
        "no recommendations: log in to YouTube in that browser"
    ));
    let line = format!("0 videos · loaded {}", loaded_at());
    assert!(writes(&scene, &line, SMALL), "{line}");
    assert!(tiles(&scene).is_empty());
    assert!(!video.pressable(on_the_video(), rect()));
}

/// Until the next opening, however soon, which looks for it again.
#[test]
fn without_yt_dlp_the_box_says_it_needs_it() {
    feed_answers(FeedAnswer::NoYtDlp);
    let video = feeding();
    let scene = shown(&video, 1.0, None);
    assert!(notes(&scene, "needs yt-dlp"));
    assert!(writes(&scene, "Recommended", TITLE_SIZE));
    feed_answers(FeedAnswer::Videos);
    video.panel_closed();
    let scene = shown(&video, 1.0, None);
    assert_eq!(loads(), 2);
    assert!(!notes(&scene, "needs yt-dlp"));
    assert!(!tiles(&scene).is_empty());
}
