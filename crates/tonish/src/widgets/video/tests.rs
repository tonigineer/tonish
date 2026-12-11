//! The player, as mpv tells it of what plays, and the widget: the screen
//! on the bar, its hover, and the card that cuts the video out over its
//! title and its time. Everything plays with the stand-in, which needs no
//! libmpv; the shell's tests take its messages.

use engine::renderer::InlayId;
use jiff::Zoned;
use renderer::{Point, Scene};

use super::mpv::Told;
use super::player::{Playing, stand_in_status};
use super::*;
use crate::config::Config;
use crate::icons::symbols::drawn;
use crate::panel::Orientation;
use crate::testing::{with_pen, written_in};

/// On a bar along the top at the shipped size.
fn widget() -> Video {
    let config = Config::default();
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    let symbols = Symbols::from_config(&config);
    Video::new(&symbols, config.font.size, fit, config.panel.radius)
}

/// The card's box, at the popup's corner.
fn rect() -> [Point; 2] {
    let (w, h) = widget().panel_size();
    [Point::new(0.0, 0.0), Point::new(w, h)]
}

/// The card as it is drawn `fade` of the way open.
fn card(fade: f32) -> Scene {
    let mut scene = Scene::new();
    with_pen(|pen| widget().draw_panel(&mut scene, rect(), fade, None, pen));
    scene
}

/// Whether the card writes `text` in the notes' size.
fn notes(scene: &Scene, text: &str) -> bool {
    written_in(scene, Family::Sans, text, SMALL + 1.0).is_some_and(|at| !at.is_empty())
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
    play("https://example.com/v");
    assert_eq!(status(), Status::NoMpv);
    assert_eq!(shows(), "needs mpv (libmpv)");
    let scene = card(1.0);
    assert!(scene.inlays.is_empty());
    assert!(notes(&scene, "needs mpv (libmpv)"));
    assert!(!widget().pressable(on_the_video(), rect()));
}

#[test]
fn play_with_another_link_replaces_the_one_playing() {
    play("https://example.com/first");
    let first = playing();
    play("https://example.com/second");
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
    play("https://example.com/v");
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
    play("https://example.com/v");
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
    play("https://example.com/v");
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
    play("https://example.com/v");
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
    play("https://example.com/v");
    assert_eq!(
        figures(),
        [
            figure("Video", stand_in::TITLE),
            figure("Time", "1:42 / 6:05")
        ]
    );
    assert_eq!(widget().show(&Zoned::now()), "A made-up video 1:42 / 6:05");
}
