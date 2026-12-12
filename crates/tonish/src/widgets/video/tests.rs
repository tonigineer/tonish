//! The player, as mpv tells it of what plays, and the link it holds back
//! until the card can show the video; the widget: the screen on the bar,
//! its hover, and the card that cuts the video out over its title and its
//! time; and the recommendations the card shows with nothing playing,
//! their feed, their thumbnails and their rows. Everything plays with the
//! stand-in, which needs no libmpv, and the feed is the stand-in's, which
//! needs no yt-dlp; the shell's tests take its messages.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use engine::renderer::InlayId;
use jiff::{SignedDuration, Zoned};
use renderer::{Point, Scene};

use super::feed::Loaded;
use super::mpv::Told;
use super::player::{
    CLIENTS, Load, Playing, cookies, loadfile, options, raw_options, stand_in_status, stand_in_told,
};
use super::stand_in::{FAILURE, FeedAnswer, feed_answers, loads};
use super::*;
use crate::config::{Config, Quality};
use crate::icons::symbols::{Drawn, drawn};
use crate::panel::Orientation;
use crate::testing::{Folder, near, until, with_pen, written_in};

/// What `video.login` names, for a card that shows the recommendations.
const LOGIN: &str = "firefox";

/// On a bar along the top at the shipped size, with `video.login` set to
/// `login`.
fn widget_with(login: &str) -> Video {
    let mut config = Config::default();
    config.video.login = login.into();
    widget_of(&config)
}

/// On a bar along the top, with the settings `config`.
fn widget_of(config: &Config) -> Video {
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let symbols = Symbols::from_config(config);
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

/// With a login, its card opened, so that it shows the recommendations
/// while nothing plays.
fn feeding() -> Video {
    let video = widget_with(LOGIN);
    video.panel_opened();
    video
}

/// The video's settings as shipped, but for `video.login`.
pub(super) fn logged_in(login: &str) -> VideoSettings {
    let mut settings = Config::default().video;
    settings.login = login.into();
    settings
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

/// Plays `link` with the shipped settings.
fn start(link: &str) {
    play(link, &Config::default().video);
}

/// The middle of the video on the card.
fn on_the_video() -> Point {
    let [v0, v1] = widget().screen(rect());
    Point::new((v0.x + v1.x) / 2.0, (v0.y + v1.y) / 2.0)
}

/// The card's parts with something to control.
fn layout() -> Layout {
    widget().layout(rect(), true)
}

/// On the timeline, `share` of the way along, past its ends outside 0 to 1.
fn on_the_timeline(share: f32) -> Point {
    let ([x0, x1], middle) = layout().timeline;
    Point::new(x0 + share * (x1 - x0), middle)
}

/// On the volume's track, `share` of the way along.
fn on_the_volume(share: f32) -> Point {
    let ([x0, x1], middle) = layout().volume;
    Point::new(x0 + share * (x1 - x0), middle)
}

fn on_the_button(control: Control) -> Point {
    let i = Control::ALL.iter().position(|&c| c == control).unwrap();
    let [b0, b1] = layout().buttons[i];
    Point::new((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0)
}

fn on_the_speaker() -> Point {
    let [q0, q1] = layout().speaker;
    Point::new((q0.x + q1.x) / 2.0, (q0.y + q1.y) / 2.0)
}

/// On the title's line, left of the card's button.
fn on_the_title() -> Point {
    Point::new(rect()[0].x + 40.0, layout().title)
}

/// The symbols the card draws, as it is fully open.
fn symbols_on_the_card(video: &Video) -> Vec<Symbol> {
    let ((), icons) = drawn(|| {
        shown(video, 1.0, None);
    });
    icons.into_iter().map(|i| i.symbol).collect()
}

/// A left press at `at` on the card.
fn press(video: &Video, at: Point) -> Pressed {
    video.press_panel(at, rect(), engine::Button::Left)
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
    assert!(!s.after(&Told::Flag("seeking", Some(true))));
    assert!(!s.after(&Told::Shutdown));
}

/// Until mpv tells of them, they are mpv's own: full, on and the video's
/// own speed.
#[test]
fn the_volume_the_mute_and_the_speed_come_from_mpv_s_properties() {
    let mut s = State::default();
    assert_eq!((s.volume, s.muted, s.speed), (100.0, false, 1.0));
    assert!(s.after(&Told::Number("volume", Some(70.0))));
    // The same to the whole, the card has nothing new to show.
    assert!(!s.after(&Told::Number("volume", Some(70.3))));
    assert_eq!(s.volume, 70.3);
    assert!(s.after(&Told::Flag("mute", Some(true))) && s.muted);
    assert!(!s.after(&Told::Flag("mute", Some(true))));
    assert!(s.after(&Told::Number("speed", Some(1.5))));
    assert_eq!(s.speed, 1.5);
    assert!(!s.after(&Told::Number("speed", Some(1.5))));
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
    start("https://example.com/v");
    assert_eq!(status(), Status::NoMpv);
    assert_eq!(shows(), "needs mpv (libmpv)");
    let scene = card(1.0);
    assert!(scene.inlays.is_empty());
    assert!(notes(&scene, "needs mpv (libmpv)"));
    assert!(!widget().pressable(on_the_video(), rect()));
}

#[test]
fn play_with_another_link_replaces_the_one_playing() {
    start("https://example.com/first");
    let first = playing();
    start("https://example.com/second");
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
    start("https://example.com/v");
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
    start("https://example.com/v");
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
    assert!(!video.pressable(on_the_title(), rect));
    assert_eq!(
        video.press_panel(on_the_title(), rect, left),
        Pressed::Nothing
    );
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
    start("https://example.com/v");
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
    start("https://example.com/v");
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
    start("https://example.com/v");
    assert_eq!(
        figures(),
        [
            figure("Video", stand_in::TITLE),
            figure("Time", "1:42 / 6:05")
        ]
    );
    assert_eq!(widget().show(&Zoned::now()), "A made-up video 1:42 / 6:05");
}

// ── The controls ─────────────────────────────────────────────────────────────

/// The symbol the card draws with its middle at `at`, if any.
fn symbol_at(video: &Video, at: Point) -> Option<Symbol> {
    let ((), icons) = drawn(|| {
        shown(video, 1.0, None);
    });
    (icons.into_iter())
        .find(|i| (i.center.x - at.x).abs() < 4.0 && (i.center.y - at.y).abs() < 4.0)
        .map(|i| i.symbol)
}

/// Between the video and the buttons, as wide as the video.
#[test]
fn a_press_on_the_timeline_seeks_to_its_share() {
    start("https://example.com/v");
    let video = widget();
    let [v0, v1] = video.screen(rect());
    let ([x0, x1], middle) = layout().timeline;
    assert_eq!((x0, x1), (v0.x, v1.x));
    assert!(middle > v1.y && middle < layout().buttons[0][0].y);
    assert!(video.pressable(on_the_timeline(0.5), rect()));
    assert_eq!(press(&video, on_the_timeline(0.5)), Pressed::Redraw);
    video.release_panel();
    assert_eq!(playing().state.position, 0.5 * stand_in::LENGTH);
    // A knob's half past an end is the end.
    press(&video, Point::new(x1 + 5.0, middle));
    video.release_panel();
    assert_eq!(playing().state.position, stand_in::LENGTH);
    press(&video, Point::new(x0 - 5.0, middle));
    video.release_panel();
    assert_eq!(playing().state.position, 0.0);
    // Until mpv knows a length, as of a stream, there is nothing to seek
    // to.
    stand_in_told(&Told::Number("duration", None));
    assert!(!video.pressable(on_the_timeline(0.5), rect()));
    assert_eq!(press(&video, on_the_timeline(0.5)), Pressed::Nothing);
    assert_eq!(playing().state.position, 0.0);
}

/// Wherever the pointer goes while the button is down, off the track too;
/// and after the release, nowhere.
#[test]
fn a_drag_on_the_timeline_follows_until_the_release() {
    start("https://example.com/v");
    let video = widget();
    let at = |share: f64| share * stand_in::LENGTH;
    press(&video, on_the_timeline(0.25));
    assert_eq!(playing().state.position, at(0.25));
    assert!(video.follows_pointer());
    shown(&video, 1.0, Some(on_the_timeline(0.75)));
    assert_eq!(playing().state.position, at(0.75));
    let under = on_the_timeline(0.5);
    shown(&video, 1.0, Some(Point::new(under.x, under.y + 120.0)));
    assert_eq!(playing().state.position, at(0.5));
    shown(&video, 1.0, Some(on_the_timeline(-0.5)));
    assert_eq!(playing().state.position, 0.0);
    video.release_panel();
    shown(&video, 1.0, Some(on_the_timeline(0.9)));
    assert_eq!(playing().state.position, 0.0);
}

/// A notch up seeks on, and down seeks back; over the video, the wheel
/// does nothing.
#[test]
fn the_wheel_over_the_timeline_seeks_five_seconds_a_notch() {
    start("https://example.com/v");
    let (video, r) = (widget(), rect());
    let position = || playing().state.position;
    assert!(video.scroll_panel(on_the_timeline(0.5), r, -1.0));
    assert_eq!(position(), stand_in::POSITION + 5.0);
    assert!(video.scroll_panel(on_the_timeline(0.1), r, 3.0));
    assert_eq!(position(), stand_in::POSITION - 10.0);
    assert!(!video.scroll_panel(on_the_video(), r, -1.0));
    assert!(!video.scroll_panel(on_the_title(), r, -1.0));
    assert_eq!(position(), stand_in::POSITION - 10.0);
    // No further than the start.
    video.scroll_panel(on_the_timeline(0.5), r, 100.0);
    assert_eq!(position(), 0.0);
}

/// A third of a notch at a time: each whole notch seeks once, as a
/// fraction would seek to a keyframe of its own; and a turn the other way
/// starts again from none.
#[test]
fn a_finely_turning_wheel_over_the_timeline_seeks_five_seconds_a_whole_notch() {
    start("https://example.com/v");
    let (video, r) = (widget(), rect());
    let position = || playing().state.position;
    let turn = |steps: f32| video.scroll_panel(on_the_timeline(0.5), r, steps);
    assert!(!turn(-1.0 / 3.0) && !turn(-1.0 / 3.0));
    assert_eq!(position(), stand_in::POSITION);
    assert!(turn(-1.0 / 3.0));
    assert_eq!(position(), stand_in::POSITION + 5.0);
    turn(-2.0 / 3.0);
    assert!(!turn(1.0 / 3.0) && !turn(1.0 / 3.0));
    assert_eq!(position(), stand_in::POSITION + 5.0);
    assert!(turn(1.0 / 3.0));
    assert_eq!(position(), stand_in::POSITION);
}

/// Play/pause first, its symbol what a press does, then stop.
#[test]
fn the_buttons_pause_and_stop() {
    start("https://example.com/v");
    let video = widget();
    let toggle = on_the_button(Control::Toggle);
    let stop_at = on_the_button(Control::Stop);
    assert!(toggle.x < stop_at.x);
    assert_eq!(symbol_at(&video, toggle), Some(Symbol::Pause));
    assert_eq!(symbol_at(&video, stop_at), Some(Symbol::Stop));
    assert!(video.pressable(toggle, rect()));
    assert_eq!(press(&video, toggle), Pressed::Redraw);
    assert!(playing().state.paused);
    assert_eq!(symbol_at(&video, toggle), Some(Symbol::Play));
    press(&video, toggle);
    assert!(!playing().state.paused);
    // At its end, it plays it again from its start.
    stand_in_told(&Told::Flag("eof-reached", Some(true)));
    assert_eq!(symbol_at(&video, toggle), Some(Symbol::Restart));
    assert_eq!(press(&video, stop_at), Pressed::Redraw);
    assert_eq!(status(), Status::Idle);
    assert_eq!(symbol_at(&video, toggle), None);
    assert!(!video.pressable(stop_at, rect()));
}

/// Over the speaker too, from the volume the settings start a video at, and
/// no further than 100.
#[test]
fn the_wheel_over_the_volume_changes_it_by_five_a_notch() {
    start("https://example.com/v");
    let (video, r) = (widget(), rect());
    let volume = || playing().state.volume;
    assert_eq!(volume(), 70.0);
    assert!(video.scroll_panel(on_the_volume(0.5), r, -1.0));
    assert_eq!(volume(), 75.0);
    assert!(video.scroll_panel(on_the_volume(0.5), r, 3.0));
    assert_eq!(volume(), 60.0);
    assert!(video.scroll_panel(on_the_speaker(), r, -1.0));
    assert_eq!(volume(), 65.0);
    // A wheel that turns finely, a fifteenth of a notch at a time.
    for _ in 0..15 {
        video.scroll_panel(on_the_volume(0.5), r, -1.0 / 15.0);
    }
    assert!((volume() - 70.0).abs() < 1e-4, "{}", volume());
    video.scroll_panel(on_the_volume(0.5), r, -10.0);
    assert_eq!(volume(), 100.0);
}

/// Struck through while muted; and a press on the track sets the volume
/// there, and unmutes it.
#[test]
fn the_speaker_mutes_and_unmutes() {
    start("https://example.com/v");
    let video = widget();
    let speaker = on_the_speaker();
    assert_eq!(symbol_at(&video, speaker), Some(Symbol::Speaker(2)));
    assert_eq!(press(&video, speaker), Pressed::Redraw);
    assert!(playing().state.muted);
    assert_eq!(symbol_at(&video, speaker), Some(Symbol::Muted));
    press(&video, speaker);
    assert!(!playing().state.muted);
    press(&video, speaker);
    assert_eq!(press(&video, on_the_volume(0.4)), Pressed::Redraw);
    video.release_panel();
    assert_eq!(playing().state.volume, 40.0);
    assert!(!playing().state.muted);
    assert_eq!(symbol_at(&video, speaker), Some(Symbol::Speaker(1)));
}

#[test]
fn the_speed_shows_beside_the_time_only_when_it_isn_t_one() {
    start("https://example.com/v");
    let says = |line: &str| writes(&card(1.0), line, SMALL);
    assert!(says("1:42 / 6:05"));
    speed(1.5);
    assert!(says("1:42 / 6:05 · 1.5×"));
    pause(true);
    assert!(says("1:42 / 6:05 · 1.5× · paused"));
    speed(0.25);
    assert!(says("1:42 / 6:05 · 0.25× · paused"));
    speed(1.0);
    assert!(says("1:42 / 6:05 · paused"));
}

/// Over the room the controls take while a video plays, which the box
/// reaches down over; and no controls show.
#[test]
fn with_nothing_playing_the_wheel_still_scrolls_the_feed() {
    let video = feeding();
    shown(&video, 1.0, None);
    let [_, v1] = video.layout(rect(), false).screen;
    assert!(v1.y > layout().buttons[0][1].y);
    assert!(video.scroll_panel(on_the_timeline(0.5), rect(), 1.0));
    assert_eq!(video.scroll.to.get(), ROW);
    assert!(video.scroll_panel(on_the_volume(0.5), rect(), 1.0));
    assert_eq!(video.scroll.to.get(), 2.0 * ROW);
    let symbols = symbols_on_the_card(&video);
    for control in [
        Symbol::Play,
        Symbol::Pause,
        Symbol::Stop,
        Symbol::Speaker(2),
    ] {
        assert!(!symbols.contains(&control), "{control:?} in {symbols:?}");
    }
}

/// From 320 to 960 wide, the video filling it at 16:9; on a narrow card,
/// the volume's track shortens rather than reach into the buttons' four
/// slots.
#[test]
fn the_card_is_as_wide_as_the_settings_say() {
    let mut config = Config::default();
    let mut tracks = Vec::new();
    for width in [320.0, 480.0, 960.0] {
        config.video.width = width;
        let video = widget_of(&config);
        let (w, h) = video.panel_size();
        assert_eq!(w, width);
        let rect = [Point::new(0.0, 0.0), Point::new(w, h)];
        let [v0, v1] = video.screen(rect);
        assert_eq!(v1.x - v0.x, width - 2.0 * INSET);
        assert!(((v1.x - v0.x) / (v1.y - v0.y) - 16.0 / 9.0).abs() < 1e-4);
        let layout = video.layout(rect, true);
        let slots = layout.buttons[1][1].x + 2.0 * (BUTTON_WIDE + BUTTON_GAP);
        assert!(layout.speaker[0].x >= slots, "{width}");
        let ([t0, t1], _) = layout.volume;
        assert_eq!(t1, width - INSET);
        tracks.push(t1 - t0);
    }
    assert!(tracks[0] < tracks[1] && tracks[0] >= 50.0, "{tracks:?}");
    assert_eq!(tracks[1], tracks[2]);
}

#[test]
fn the_quality_caps_the_height_mpv_asks_for() {
    let mut settings = Config::default().video;
    let option = |settings: &VideoSettings, name: &str| {
        (options(settings, None).into_iter())
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let format = |height: &str| format!("bestvideo[height<=?{height}]+bestaudio/best");
    assert_eq!(option(&settings, "ytdl-format"), format("1080"));
    for (quality, height) in [(Quality::P480, "480"), (Quality::P2160, "2160")] {
        settings.quality = quality;
        assert_eq!(option(&settings, "ytdl-format"), format(height));
    }
    settings.quality = Quality::Best;
    assert_eq!(option(&settings, "ytdl-format"), "bestvideo+bestaudio/best");
    // With the decoding and the volume the settings give, and each option
    // once.
    assert_eq!(option(&settings, "hwdec"), "auto-safe");
    settings.hardware_decoding = false;
    assert_eq!(option(&settings, "hwdec"), "no");
    assert_eq!(option(&settings, "volume"), "70");
    let names: Vec<_> = options(&settings, None)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let once: std::collections::HashSet<_> = names.iter().collect();
    assert_eq!(once.len(), names.len(), "{names:?}");
    assert_eq!(option(&settings, "vo"), "libmpv");
}

// ── The keys ─────────────────────────────────────────────────────────────────

/// While the card holds the keyboard and a video plays.
fn typed(key: engine::Key) -> bool {
    super::key(key)
}

#[test]
fn the_arrows_seek_and_change_the_volume() {
    start("https://example.com/v");
    let state = || playing().state;
    assert!(typed(engine::Key::Left));
    assert_eq!(state().position, stand_in::POSITION - 5.0);
    assert!(typed(engine::Key::Right) && typed(engine::Key::Right));
    assert_eq!(state().position, stand_in::POSITION + 5.0);
    assert!(typed(engine::Key::Up));
    assert_eq!(state().volume, 75.0);
    assert!(typed(engine::Key::Down) && typed(engine::Key::Down));
    assert_eq!(state().volume, 65.0);
}

#[test]
fn m_mutes() {
    start("https://example.com/v");
    assert!(typed(engine::Key::Char('m')));
    assert!(playing().state.muted);
    assert!(typed(engine::Key::Char('m')));
    assert!(!playing().state.muted);
}

#[test]
fn greater_than_speeds_up_a_step_and_stops_at_three() {
    start("https://example.com/v");
    let speeds: Vec<f64> = (0..7)
        .map(|_| {
            assert!(typed(engine::Key::Char('>')));
            playing().state.speed
        })
        .collect();
    assert_eq!(speeds, [1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 3.0]);
}

#[test]
fn less_than_slows_down_a_step_and_stops_at_a_quarter() {
    start("https://example.com/v");
    let speeds: Vec<f64> = (0..4)
        .map(|_| {
            assert!(typed(engine::Key::Char('<')));
            playing().state.speed
        })
        .collect();
    assert_eq!(speeds, [0.75, 0.5, 0.25, 0.25]);
    // From a speed between two steps, as a message sets, the nearer that
    // way.
    speed(1.1);
    typed(engine::Key::Char('<'));
    assert_eq!(playing().state.speed, 1.0);
    speed(1.1);
    typed(engine::Key::Char('>'));
    assert_eq!(playing().state.speed, 1.25);
}

/// Escape is never the video's, so that it closes the card, as it does
/// every card; nor a key it has no use for.
#[test]
fn the_video_leaves_escape_and_other_keys_to_the_card() {
    start("https://example.com/v");
    assert!(!typed(engine::Key::Escape));
    assert!(!typed(engine::Key::Char('x')));
    assert!(!typed(engine::Key::Enter));
    stop();
    for key in [
        engine::Key::Char(' '),
        engine::Key::Left,
        engine::Key::Char('m'),
    ] {
        assert!(!typed(key), "{key:?}");
    }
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

/// Whichever comes first takes it: the painter starting again in a card
/// opened again loads nothing.
#[test]
fn the_link_loads_only_once() {
    type Cue = fn(&mut Load) -> Option<(String, bool)>;
    let cues: [Cue; 2] = [Load::painted, Load::failed];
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

/// About 30 remain once those finished are left out.
#[test]
fn the_feed_s_command_names_the_login_and_asks_for_50() {
    let command = feed::command("brave");
    assert_eq!(command.get_program(), "yt-dlp");
    assert_eq!(
        args(&command),
        [
            "--cookies-from-browser",
            "brave",
            "--flat-playlist",
            "--playlist-items",
            "1:50",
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
    start("https://example.com/v");
    shown(&video, 1.0, None);
    assert_eq!(loads(), 0, "while a video plays");
    stop();
    shown(&video, 1.0, None);
    assert_eq!(loads(), 1);
    shown(&video, 1.0, None);
    assert_eq!(loads(), 1, "the same opening");
    video.panel_closed();
    video.panel_opened();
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

/// The card drawn as it folds shut after it closed is no opening, and the
/// next opening, however soon, loads a feed that is due, as one without
/// yt-dlp always is.
#[test]
fn a_card_opened_again_after_its_fold_loads_a_feed_that_is_due() {
    feed_answers(FeedAnswer::NoYtDlp);
    let video = feeding();
    shown(&video, 1.0, None);
    assert_eq!(loads(), 1);
    video.panel_closed();
    shown(&video, 0.5, None);
    shown(&video, 0.0, None);
    assert_eq!(loads(), 1, "as it folds");
    video.panel_opened();
    shown(&video, 1.0, None);
    assert_eq!(loads(), 2);
}

#[test]
fn refresh_loads_the_feed_whatever_its_age() {
    shown(&feeding(), 1.0, None);
    assert!(refresh(&logged_in(LOGIN)));
    assert!(refresh(&logged_in(LOGIN)));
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
    assert!(refresh(&logged_in(LOGIN)));
    feed_answers(FeedAnswer::Fails);
    for _ in 0..2 {
        assert!(refresh(&logged_in(LOGIN)));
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
    assert!(!refresh(&logged_in("")) && !refresh(&logged_in("  ")));
    feed::opened(&logged_in(" "));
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
    row_seen(entry, None)
}

/// As [`row_of`], with the share `seen` of it watched.
fn row_seen(entry: &Entry, seen: Option<f32>) -> Scene {
    let mut scene = Scene::new();
    let size = widget().size;
    with_pen(|pen| {
        let mut s =
            Sheet::new(&mut scene, pen, Point::new(0.0, 0.0), size, 1.0).wide(widget().width());
        draw_row(&mut s, entry, seen, INSET, false);
    });
    scene
}

/// The middle of the `i`th row the box shows, from 0, `video`'s card
/// unscrolled.
fn on_row(video: &Video, i: f32) -> Point {
    let [v0, _] = video.screen(rect());
    Point::new(v0.x + 200.0, v0.y + ROW * (i + 0.5))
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
    // The box reaches down over the room the controls take while a video
    // plays.
    let [v0, v1] = video.layout(rect(), false).screen;
    assert_eq!(v1.y - v0.y, video.feed_height());
    assert!(v1.y > video.screen(rect())[1].y);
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
    let room = widget().width() - INSET;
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
    let [_, v1] = video.layout(r, false).screen;
    let most = stand_in::FEED.len() as f32 * ROW - video.feed_height();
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
    start("https://example.com/v");
    assert!(!video.scroll_panel(at, r, 1.0));
}

/// The row under the pointer lights, and a click on it plays its video,
/// the row the scroll has brought there.
#[test]
fn a_click_on_a_row_plays_its_video() {
    let video = feeding();
    shown(&video, 1.0, None);
    let r = rect();
    let [v0, _] = video.screen(r);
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
    let heading = on_the_title();
    assert!(!video.pressable(heading, r));
    assert_eq!(video.press_panel(heading, r, left), Pressed::Nothing);
    assert_eq!(video.press_panel(heading, r, right), Pressed::Nothing);
    assert_eq!(status(), Status::Idle);
    assert_eq!(video.press_panel(on_row(1.0), r, left), Pressed::Redraw);
    assert_eq!(playing().state.link, stand_in::entries()[1].link);
    assert!(video.follows_pointer(), "for the controls under the video");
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
    video.panel_opened();
    let scene = shown(&video, 1.0, None);
    assert_eq!(loads(), 2);
    assert!(!notes(&scene, "needs yt-dlp"));
    assert!(!tiles(&scene).is_empty());
}

// ── What was watched ─────────────────────────────────────────────────────────

const YOUTUBE: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

/// Stopped, or replaced by another, from where it was left, in any form
/// of its link, which mpv's `loadfile` is asked to start it at.
#[test]
fn a_video_played_again_starts_where_it_was_left() {
    start(YOUTUBE);
    stand_in_told(&Told::Number("time-pos", Some(200.0)));
    start("/home/me/A clip.mkv");
    stand_in_told(&Told::Number("time-pos", Some(150.0)));
    start("https://youtu.be/dQw4w9WgXcQ?si=abc");
    assert_eq!(playing().state.position, 200.0);
    stop();
    start("/home/me/A clip.mkv");
    assert_eq!(playing().state.position, 150.0);
    assert_eq!(
        loadfile(YOUTUBE, Some(200.0)),
        ["loadfile", YOUTUBE, "replace", "-1", "start=200"]
    );
    assert_eq!(loadfile(YOUTUBE, None), ["loadfile", YOUTUBE]);
}

/// First on the row: the video goes from the recommendations, and the
/// card shows them again.
#[test]
fn the_check_button_marks_the_video_finished_and_stops_it() {
    let video = feeding();
    play(&stand_in::entries()[3].link, &logged_in(LOGIN));
    let check = on_the_button(Control::Check);
    assert!(check.x < on_the_button(Control::Toggle).x);
    assert_eq!(symbol_at(&video, check), Some(Symbol::Check));
    assert_eq!(press(&video, check), Pressed::Redraw);
    assert_eq!(status(), Status::Idle);
    assert_eq!(watched::seen(["made-up-3"]), [Seen::Finished]);
    let scene = shown(&video, 1.0, None);
    let line = format!("11 videos · loaded {}", loaded_at());
    assert!(writes(&scene, &line, SMALL), "{line}");
    assert!(writes(&scene, stand_in::FEED[2].1, CHANNEL.0));
    assert!(!writes(&scene, stand_in::FEED[3].1, CHANNEL.0));
}

/// And plays nothing: the row it was on is the next one's.
#[test]
fn a_right_click_on_a_row_marks_it_finished_and_it_goes() {
    let video = feeding();
    shown(&video, 1.0, None);
    let (r, right) = (rect(), engine::Button::Right);
    assert_eq!(
        video.press_panel(on_row(&video, 1.0), r, right),
        Pressed::Redraw
    );
    assert_eq!(status(), Status::Idle);
    assert_eq!(watched::seen(["made-up-1"]), [Seen::Finished]);
    let scene = shown(&video, 1.0, None);
    assert!(!writes(&scene, stand_in::FEED[1].1, CHANNEL.0));
    assert!(writes(&scene, stand_in::FEED[2].1, CHANNEL.0));
    assert_eq!(press(&video, on_row(&video, 1.0)), Pressed::Redraw);
    assert_eq!(playing().state.link, stand_in::entries()[2].link);
}

/// Counted out too, and the rows close up where they were.
#[test]
fn finished_videos_are_left_out_of_the_rows() {
    watched::finish("made-up-0");
    watched::finish("made-up-2");
    let video = feeding();
    let scene = shown(&video, 1.0, None);
    let line = format!("10 videos · loaded {}", loaded_at());
    assert!(writes(&scene, &line, SMALL), "{line}");
    for (i, (_, channel, _)) in stand_in::FEED[..4].iter().enumerate() {
        assert_eq!(writes(&scene, channel, CHANNEL.0), i % 2 == 1, "{channel}");
    }
    assert_eq!(press(&video, on_row(&video, 1.0)), Pressed::Redraw);
    assert_eq!(playing().state.link, stand_in::entries()[3].link);
}

/// Along the thumbnail's bottom, [`SEEN`] high: a faint track, and over it
/// the share watched in the accent, both cut from the thumbnail's own
/// shape, so that its round corners cut their ends; where a row was
/// started, as the record has it.
#[test]
fn a_started_row_draws_the_share_watched() {
    let entry = &stand_in::entries()[0];
    let [t0, t1] = thumbnail();
    let primary = with_pen(|pen| pen.theme.primary);
    let track = Rgba::from_rgb(255, 255, 255, 0.25);
    let windows = |scene: &Scene, color: Rgba| -> Vec<[Point; 2]> {
        (scene.shapes.iter())
            .filter(|s| s.color() == color)
            .filter_map(|s| s.window().map(|w| w.rect))
            .collect()
    };
    let scene = row_seen(entry, Some(0.25));
    let line = t1.y - SEEN;
    let [[a, b]] = windows(&scene, primary)[..] else {
        panic!("no line watched");
    };
    let end = t0.x + 0.25 * (t1.x - t0.x);
    assert!(a.x == t0.x && a.y == line && (b.x - end).abs() < 0.01 && b.y == t1.y);
    assert_eq!(windows(&scene, track), [[Point::new(t0.x, line), t1]]);
    let unseen = row_of(entry);
    assert!(windows(&unseen, primary).is_empty() && windows(&unseen, track).is_empty());
    // A row the record has started, from the feed the card shows.
    watched::note(&entry.link, 0.5 * stand_in::LENGTH, Some(stand_in::LENGTH));
    let scene = shown(&feeding(), 1.0, None);
    assert_eq!(windows(&scene, primary).len(), 1);
}

// ── Filling the monitor ──────────────────────────────────────────────────────

/// The popup the video fills, as large as a monitor.
fn monitor() -> [Point; 2] {
    [Point::new(0.0, 0.0), Point::new(1920.0, 1080.0)]
}

/// What `video` draws over the whole popup, the pointer at `pointer`.
fn filling(video: &Video, pointer: Option<Point>) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| video.draw_fullscreen(&mut scene, monitor(), pointer, pen));
    scene
}

/// The symbols drawn over the video filling the monitor.
fn symbols_filling(video: &Video, pointer: Option<Point>) -> Vec<Drawn> {
    let ((), icons) = drawn(|| {
        filling(video, pointer);
    });
    icons
}

/// The middle of `control`'s button over the video filling the monitor.
fn on_the_full_button(video: &Video, control: Control) -> Point {
    let i = Control::ALL.iter().position(|&c| c == control).unwrap();
    let [b0, b1] = video.full_layout(monitor()).buttons[i];
    Point::new((b0.x + b1.x) / 2.0, (b0.y + b1.y) / 2.0)
}

/// The pointer last moved over the video filling its monitor, and it began
/// to fill it, `ago`.
fn moved_ago(video: &Video, ago: Duration) {
    let then = Instant::now() - ago;
    video.moved.set(Some(then));
    let mut full = lock(&FULLSCREEN);
    *full = full.map(|(id, _)| (id, then));
}

/// After stop, between it and the speaker; one inlay shows, over the whole
/// monitor, and the card's own cutout waits under it.
#[test]
fn the_fullscreen_button_fills_the_monitor_with_the_video() {
    start("https://example.com/v");
    let video = widget();
    let button = on_the_button(Control::Fullscreen);
    assert!(button.x > on_the_button(Control::Stop).x && button.x < layout().speaker[0].x);
    assert_eq!(symbol_at(&video, button), Some(Symbol::Fullscreen));
    assert!(!video.fullscreen());
    assert!(filling(&video, None).inlays.is_empty());
    assert_eq!(press(&video, button), Pressed::Redraw);
    assert!(video.fullscreen());
    assert!(shown(&video, 1.0, None).inlays.is_empty());
    let scene = filling(&video, None);
    assert_eq!(scene.inlays.len(), 1);
    assert_eq!(scene.inlays[0].id, playing().id);
    assert_eq!(scene.inlays[0].rect, monitor());
    // Over the video, the button takes it back to its card.
    let back = on_the_full_button(&video, Control::Fullscreen);
    let icons = symbols_filling(&video, None);
    assert!(
        (icons.iter()).any(|i| i.symbol == Symbol::Windowed && (i.center.x - back.x).abs() < 1.0),
        "{:?}",
        icons.iter().map(|i| i.symbol).collect::<Vec<_>>()
    );
    assert_eq!(
        video.press_fullscreen(back, engine::Button::Left),
        Pressed::Redraw
    );
    assert!(!video.fullscreen());
    assert_eq!(shown(&video, 1.0, None).inlays.len(), 1);
    // Nothing fills a monitor while no video shows.
    stop();
    assert_eq!(toggle_fullscreen(), None);
    assert!(!video.fullscreen());
}

/// On the card and over the video filling the monitor; the second press
/// undoes the first's pause. Two presses further apart are two clicks.
#[test]
fn a_double_click_on_the_video_toggles_fullscreen() {
    start("https://example.com/v");
    let video = widget();
    press(&video, on_the_video());
    assert!(playing().state.paused && !video.fullscreen());
    press(&video, on_the_video());
    assert!(!playing().state.paused && video.fullscreen());
    filling(&video, None);
    let anywhere = Point::new(960.0, 400.0);
    let left = engine::Button::Left;
    assert_eq!(video.press_fullscreen(anywhere, left), Pressed::Redraw);
    assert!(playing().state.paused && video.fullscreen());
    video.press_fullscreen(anywhere, left);
    assert!(!playing().state.paused && !video.fullscreen());
    press(&video, on_the_video());
    let first = video.pressed_video.get().unwrap();
    video
        .pressed_video
        .set(Some(first - DOUBLE - Duration::from_millis(1)));
    press(&video, on_the_video());
    assert!(!playing().state.paused && !video.fullscreen());
    assert_eq!(
        video.press_fullscreen(anywhere, engine::Button::Right),
        Pressed::Nothing
    );
}

/// They show as it starts to fill the monitor and while the pointer moves,
/// fade from [`SHOWN`] after it stopped, and are gone [`FADE`] after that,
/// the draws asked for at those times. A press while they are gone is on
/// the video, and shows them.
#[test]
fn the_controls_fade_two_seconds_after_the_pointer_stops() {
    start("https://example.com/v");
    let video = widget();
    assert_eq!(toggle_fullscreen(), Some(true));
    let at = Point::new(960.0, 400.0);
    let stop = |icons: &[Drawn]| {
        icons
            .iter()
            .find(|i| i.symbol == Symbol::Stop)
            .map(|i| i.color)
    };
    let shown_at = stop(&symbols_filling(&video, Some(at))).expect("the controls show");
    let next = video.next_change(&Zoned::now()).unwrap();
    assert!(
        next <= SHOWN && next > SHOWN - Duration::from_millis(100),
        "{next:?}"
    );
    assert!(!video.panel_moving());
    moved_ago(&video, SHOWN + FADE / 2);
    let fading = stop(&symbols_filling(&video, Some(at))).expect("they fade");
    assert!(fading.a < shown_at.a && fading.a > 0, "{fading:?}");
    assert!(video.panel_moving());
    let next = video.next_change(&Zoned::now()).unwrap();
    assert!(next <= FADE / 2, "{next:?}");
    moved_ago(&video, SHOWN + FADE);
    assert_eq!(stop(&symbols_filling(&video, Some(at))), None);
    assert!(!video.panel_moving());
    assert_eq!(video.next_change(&Zoned::now()), None);
    // A press where the stop button was is on the video.
    let stop_at = on_the_full_button(&video, Control::Stop);
    assert_eq!(
        video.press_fullscreen(stop_at, engine::Button::Left),
        Pressed::Redraw
    );
    assert!(playing().state.paused);
    assert_eq!(stop(&symbols_filling(&video, Some(at))), Some(shown_at));
    moved_ago(&video, SHOWN + FADE);
    assert_eq!(stop(&symbols_filling(&video, Some(at))), None);
    let moved = Point::new(at.x + 1.0, at.y);
    assert_eq!(stop(&symbols_filling(&video, Some(moved))), Some(shown_at));
}

// ── The current video ────────────────────────────────────────────────────────

/// So that tonish started again brings back none, and the card shows the
/// recommendations; a video that ends stays, at its end.
#[test]
fn stop_and_finished_forget_the_current_video() {
    let settings = Config::default().video;
    let kept = || current::get().map(|c| c.link);
    start(YOUTUBE);
    assert_eq!(kept().as_deref(), Some(YOUTUBE));
    stop();
    assert_eq!(kept(), None);
    card_opened(&settings);
    assert_eq!(status(), Status::Idle);
    card_closed();
    start(YOUTUBE);
    press(&widget(), on_the_button(Control::Check));
    assert_eq!(kept(), None);
    start("/home/me/A clip.mkv");
    stand_in_told(&Told::Flag("eof-reached", Some(true)));
    assert_eq!(kept().as_deref(), Some("/home/me/A clip.mkv"));
}

/// Brought back, it would only fail again, with nothing on the card but
/// the failure to leave it by.
#[test]
fn a_failed_video_is_forgotten() {
    start(YOUTUBE);
    assert!(current::get().is_some());
    stand_in_told(&Told::Failed(stand_in::LOAD_FAILED.into()));
    assert_eq!(current::get(), None);
    assert_eq!(
        playing().state.error.as_deref(),
        Some(stand_in::LOAD_FAILED)
    );
    // Late words from its core bring back nothing.
    stand_in_told(&Told::Number("time-pos", Some(30.0)));
    assert_eq!(current::get(), None);
}

// ── Resolving ahead ──────────────────────────────────────────────────────────

/// Each option once: mpv takes `script-opts` whole, so the shim's path
/// joins the formats' option in the one value.
#[test]
fn mpv_takes_only_the_formats_yt_dlp_picked() {
    let settings = Config::default().video;
    let scripts = |shim: Option<&Path>| -> Vec<String> {
        (options(&settings, shim).into_iter())
            .filter(|(name, _)| *name == "script-opts")
            .map(|(_, value)| value)
            .collect()
    };
    assert_eq!(scripts(None), ["ytdl_hook-all_formats=no"]);
    let shim = Path::new("/run/user/1000/tonish/video/dQw4w9WgXcQ-1080.0.sh");
    assert_eq!(
        scripts(Some(shim)),
        [
            "ytdl_hook-all_formats=no,ytdl_hook-ytdl_path=/run/user/1000/tonish/video/dQw4w9WgXcQ-1080.0.sh"
        ]
    );
}

/// yt-dlp's choice but for `web`, one argument whole with its comma, for a
/// resolve ahead and for mpv's hook alike, with the login and without.
#[test]
fn yt_dlp_asks_one_youtube_client() {
    assert_eq!(CLIENTS, "youtube:player_client=default,-web");
    for login in [None, Some("brave")] {
        let all = args(&ahead::command(YOUTUBE, "best", login));
        let at = all.iter().position(|a| a == "--extractor-args").unwrap();
        assert_eq!(all[at + 1], CLIENTS);
        assert_eq!(&all[at - 2..at], ["--format", "best"]);
        let cookies = all.iter().position(|a| a == "--cookies-from-browser");
        assert_eq!(cookies, login.map(|_| at + 2));
    }
    let clients = format!("extractor-args={CLIENTS}");
    assert_eq!(raw_options(None), [clients.as_str()]);
    let cookies = "cookies-from-browser=brave";
    assert_eq!(raw_options(Some(cookies)), [clients.as_str(), cookies]);
}

/// The made-up feed's card with its resolves ahead in a folder of the
/// test's, the pointer on nothing yet.
fn resolving() -> (Video, Folder) {
    let folder = Folder::new("video-ahead-rows");
    stand_in::resolve_into(folder.path());
    let video = feeding();
    shown(&video, 1.0, None);
    (video, folder)
}

/// The pointer has rested on the row it is on for `ago`.
fn rested_ago(video: &Video, ago: Duration) {
    let rest = video.rested.get().expect("the pointer on a row");
    video.rested.set(Some(Rest {
        since: Instant::now() - ago,
        ..rest
    }));
}

/// [`REST`] after it came there, at the draw that time asks for, and once.
#[test]
fn a_row_the_pointer_rests_on_is_resolved_ahead() {
    let (video, _folder) = resolving();
    shown(&video, 1.0, Some(on_row(&video, 1.0)));
    let next = video.next_change(&Zoned::now()).unwrap();
    assert!(
        next <= REST && next > REST - Duration::from_millis(100),
        "{next:?}"
    );
    rested_ago(&video, REST);
    shown(&video, 1.0, Some(on_row(&video, 1.0)));
    let link = stand_in::entries()[1].link.clone();
    assert!(until(|| !stand_in::resolved().is_empty()));
    assert_eq!(stand_in::resolved(), [(link, false)]);
    assert_eq!(video.next_change(&Zoned::now()), None);
    shown(&video, 1.0, Some(on_row(&video, 1.0)));
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(stand_in::resolved().len(), 1);
}

/// Each row it crosses starts the wait again, and off the rows none is
/// waited for.
#[test]
fn a_pointer_passing_over_rows_resolves_none() {
    let (video, _folder) = resolving();
    for row in 0..3 {
        shown(&video, 1.0, Some(on_row(&video, row as f32)));
        rested_ago(&video, REST / 2);
    }
    shown(&video, 1.0, Some(on_row(&video, 3.0)));
    rested_ago(&video, REST / 2);
    shown(&video, 1.0, Some(on_the_title()));
    assert_eq!(video.next_change(&Zoned::now()), None);
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(stand_in::resolved(), []);
}

/// The top rows queued as the card opened wait behind it, but for the two
/// that run already.
#[test]
fn a_hovered_row_goes_before_the_queue() {
    let folder = Folder::new("video-ahead-first");
    stand_in::resolve_into(folder.path());
    stand_in::hold_resolves(true);
    card_opened(&logged_in(LOGIN));
    let video = feeding();
    shown(&video, 1.0, None);
    assert!(until(|| stand_in::resolved().len() == 2));
    shown(&video, 1.0, Some(on_row(&video, 3.0)));
    rested_ago(&video, REST);
    shown(&video, 1.0, Some(on_row(&video, 3.0)));
    stand_in::hold_resolves(false);
    assert!(until(|| stand_in::resolved().len() == 4));
    let ids: Vec<String> = (stand_in::resolved().into_iter())
        .map(|(link, _)| link.rsplit('=').next().unwrap().to_owned())
        .collect();
    assert_eq!(ids[2..], ["made-up-3", "made-up-2"], "{ids:?}");
}
