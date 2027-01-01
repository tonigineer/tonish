//! What the players say is given by hand, and what they are asked is kept
//! rather than sent: no test reaches a bus. The player's messages are the
//! shell's tests', in `shell/tests/messages.rs`.

use std::fs;
use std::time::{Duration, Instant};

use jiff::Zoned;
use renderer::{Point, Scene};
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use super::choice::{self, Current};
use super::players::{self, Can, Command, Player, Properties, Status, Track, sample};
use super::*;
use crate::config::Config;
use crate::fonts::Family;
use crate::icons::symbols::{Drawn, drawn};
use crate::picture::Picture;
use crate::testing::{Folder, near, png_of, until, with_pen, written_in};

const MAGENTA: [u8; 4] = [255, 0, 255, 255];

/// On a bar along the top at the shipped size.
fn widget() -> NowPlaying {
    let config = Config::default();
    let fit = Fit::new(Orientation::Horizontal, config.bar.thickness);
    NowPlaying::new(&Symbols::from_config(&config), config.font.size, fit)
}

/// [`sample`] on the bus as `owner`, in `status` since `since`.
fn player(owner: &str, status: Status, since: Instant) -> Player {
    Player {
        owner: owner.into(),
        title: format!("Song of {owner}"),
        status,
        since,
        ..sample()
    }
}

/// [`sample`], paused, so that its position stands still.
fn paused() -> Player {
    Player {
        status: Status::Paused,
        ..sample()
    }
}

/// What `w` draws on the bar round (50, 20), and the icons among it.
fn on_bar(w: &NowPlaying) -> (Scene, Vec<Drawn>) {
    drawn(|| {
        let mut scene = Scene::new();
        with_pen(|pen| w.draw(&mut scene, Point::new(50.0, 20.0), pen));
        scene
    })
}

/// The panel's box, at the popup's corner.
fn rect(w: &NowPlaying) -> [Point; 2] {
    let (wide, high) = w.panel_size();
    [Point::new(0.0, 0.0), Point::new(wide, high)]
}

/// What `w` draws of its open panel, the pointer at `pointer`, and the
/// icons among it.
fn panel(w: &NowPlaying, pointer: Option<Point>) -> (Scene, Vec<Drawn>) {
    drawn(|| {
        let mut scene = Scene::new();
        with_pen(|pen| w.draw_panel(&mut scene, rect(w), 1.0, pointer, pen));
        scene
    })
}

/// How far down `scene` writes `text` at `size`, if it does.
fn written(scene: &Scene, text: &str, size: f32) -> Option<f32> {
    let lines = written_in(scene, Family::Sans, text, size)?;
    lines.first().map(|[p0, _]| p0.y)
}

fn press(w: &NowPlaying, at: Point) -> Pressed {
    w.press_panel(at, rect(w), engine::Button::Left)
}

fn middle([p0, p1]: [Point; 2]) -> Point {
    Point::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0)
}

/// A point of the timeline, at `share` of its way along.
fn on_the_timeline(w: &NowPlaying, share: f32) -> Point {
    let ([x0, x1], y) = w.timeline(rect(w)[0]);
    Point::new(x0 + (x1 - x0) * share, y)
}

// ── Reading ──────────────────────────────────────────────────────────────────

fn value<'a>(v: impl Into<Value<'a>>) -> OwnedValue {
    v.into().try_to_owned().expect("no file among them")
}

/// A player's properties: `of` it, and its song's `metadata`.
fn properties(of: &[(&str, Value)], metadata: &[(&str, Value)]) -> Properties {
    let map = |of: &[(&str, Value)]| -> Properties {
        (of.iter().map(|(k, v)| ((*k).to_owned(), value(v.clone())))).collect()
    };
    let mut p = map(of);
    p.insert("Metadata".into(), value(Value::from(map(metadata))));
    p
}

fn read(p: &Properties, before: Option<&Player>) -> Player {
    players::player(":1.7", "Zen", p, Instant::now(), before)
}

/// Every value in the unit and the type the specification gives it.
#[test]
fn a_player_is_read_from_its_properties() {
    let track = ObjectPath::try_from("/org/zen/7").unwrap();
    let p = properties(
        &[
            ("PlaybackStatus", "Playing".into()),
            ("Rate", 1.5.into()),
            ("Position", 12_500_000_i64.into()),
            ("CanPlay", true.into()),
            ("CanPause", true.into()),
            ("CanGoNext", false.into()),
            ("CanSeek", true.into()),
            ("CanControl", true.into()),
        ],
        &[
            ("mpris:trackid", track.into()),
            ("mpris:length", 240_000_000_i64.into()),
            ("mpris:artUrl", "file:///tmp/a.png".into()),
            ("xesam:title", "Paper Lanterns".into()),
            ("xesam:artist", vec!["Northbound", "Ada"].into()),
            ("xesam:album", "Harbour Lights".into()),
        ],
    );
    let got = read(&p, None);
    let want = Player {
        owner: ":1.7".into(),
        name: "Zen".into(),
        status: Status::Playing,
        since: got.since,
        rate: 1.5,
        track: Track::try_from("/org/zen/7").ok(),
        title: "Paper Lanterns".into(),
        artist: "Northbound, Ada".into(),
        album: "Harbour Lights".into(),
        length: Some(240.0),
        cover: Some("file:///tmp/a.png".into()),
        can: Can {
            play: true,
            pause: true,
            next: false,
            previous: false,
            seek: true,
        },
        position: (12.5, got.position.1),
    };
    assert_eq!(got, want);
}

/// A length as the `t` some send, a track that says there is none, and a
/// player that can't be controlled, whatever else it says.
#[test]
fn a_player_that_says_little_or_oddly_is_read_all_the_same() {
    let bare = read(&Properties::new(), None);
    assert!(!bare.shows());
    assert_eq!((bare.title.as_str(), bare.rate), ("Zen", 1.0));
    assert_eq!((bare.length, bare.can), (None, Can::default()));
    let p = properties(
        &[
            ("PlaybackStatus", "Paused".into()),
            ("CanPlay", true.into()),
            ("CanSeek", true.into()),
            ("CanControl", false.into()),
        ],
        &[
            (
                "mpris:trackid",
                "/org/mpris/MediaPlayer2/TrackList/NoTrack".into(),
            ),
            ("mpris:length", 3_000_000_u64.into()),
            ("xesam:title", "  ".into()),
        ],
    );
    let odd = read(&p, None);
    assert_eq!((odd.status, odd.length), (Status::Paused, Some(3.0)));
    assert_eq!((odd.track.clone(), odd.can), (None, Can::default()));
    assert_eq!(odd.title, "Zen");
}

/// A web page gives its title freely, which `tonish msg player` prints in
/// a terminal.
#[test]
fn a_title_is_read_on_one_line_without_control_characters() {
    let p = properties(
        &[],
        &[("xesam:title", "Paper\n\x1b]0;x\x07 Lanterns".into())],
    );
    assert_eq!(read(&p, None).title, "Paper ]0;x Lanterns");
}

/// Which the choice between players goes by.
#[test]
fn a_player_keeps_since_when_it_plays_until_its_status_changes() {
    let before = Player {
        since: Instant::now() - Duration::from_secs(60),
        ..sample()
    };
    let p = |status: &str| properties(&[("PlaybackStatus", status.into())], &[]);
    assert_eq!(read(&p("Playing"), Some(&before)).since, before.since);
    assert!(read(&p("Paused"), Some(&before)).since > before.since);
}

#[test]
fn a_position_runs_on_at_the_player_s_rate_and_stops_at_the_end() {
    let mut p = Player {
        rate: 1.5,
        ..sample()
    };
    let (at, read) = p.position;
    let after = |p: &Player, secs| p.position(read + Duration::from_secs(secs));
    assert_eq!(after(&p, 10), at + 15.0);
    assert_eq!(after(&p, 1000), 240.0);
    p.status = Status::Paused;
    assert_eq!(after(&p, 10), at);
}

/// It mirrors another player, and a question to its name starts it.
#[test]
fn playerctld_is_no_player() {
    assert!(!players::is_player("org.mpris.MediaPlayer2.playerctld"));
    assert!(players::is_player("org.mpris.MediaPlayer2.spotify"));
    assert!(players::is_player(
        "org.mpris.MediaPlayer2.firefox.instance_1_23"
    ));
    for other in [
        "org.mpris.MediaPlayer2",
        "org.mpris.MediaPlayer2.",
        "org.mpris.MediaPlayer2x.a",
        ":1.7",
    ] {
        assert!(!players::is_player(other), "{other}");
    }
}

// ── Which player shows ───────────────────────────────────────────────────────

fn showing(owner: &str) -> Current {
    Current {
        owner: owner.into(),
        picked: None,
    }
}

/// The one [`choice::next`] has show of `players` at `now` after
/// `current`, and when to ask again.
fn next(
    players: &[Player],
    current: Option<&Current>,
    now: Instant,
) -> (Option<String>, Option<Instant>) {
    let (c, wake) = choice::next(players, current, now);
    (c.map(|c| c.owner), wake)
}

#[test]
fn the_current_player_stays_while_it_plays() {
    let t = Instant::now();
    let later = t + Duration::from_secs(60);
    let both = [
        player("a", Status::Playing, t),
        player("b", Status::Playing, t + Duration::from_secs(1)),
    ];
    let a = showing("a");
    assert_eq!(next(&both, Some(&a), later), (Some("a".into()), None));
    // Without one, the one that started last.
    assert_eq!(next(&both, None, later), (Some("b".into()), None));
}

#[test]
fn another_takes_over_from_a_paused_one_after_a_second_and_a_half() {
    let t = Instant::now();
    let due = t + Duration::from_millis(1500);
    let both = [
        player("a", Status::Paused, t),
        player("b", Status::Playing, t),
    ];
    let a = showing("a");
    let early = due - Duration::from_millis(1);
    assert_eq!(next(&both, Some(&a), early), (Some("a".into()), Some(due)));
    assert_eq!(next(&both, Some(&a), due), (Some("b".into()), None));
}

#[test]
fn a_player_gone_or_stopped_gives_way_at_once() {
    let t = Instant::now();
    let a = showing("a");
    let rest = [
        player("b", Status::Paused, t),
        player("c", Status::Paused, t + Duration::from_secs(1)),
    ];
    assert_eq!(next(&rest, Some(&a), t), (Some("c".into()), None));
    let stopped = [
        player("a", Status::Stopped, t),
        player("b", Status::Playing, t),
        rest[1].clone(),
    ];
    assert_eq!(next(&stopped, Some(&a), t), (Some("b".into()), None));
    assert_eq!(next(&stopped[..1], Some(&a), t), (None, None));
}

#[test]
fn a_picked_player_stays_until_another_starts() {
    let t = Instant::now();
    let picked = Current {
        owner: "a".into(),
        picked: Some(t),
    };
    let long = Duration::from_secs(60);
    let with = |since| {
        [
            player("a", Status::Paused, t - long),
            player("b", Status::Playing, since),
        ]
    };
    let now = t + long;
    let before = with(t - Duration::from_secs(1));
    assert_eq!(next(&before, Some(&picked), now), (Some("a".into()), None));
    let after = with(t + Duration::from_secs(1));
    assert_eq!(next(&after, Some(&picked), now), (Some("b".into()), None));
}

// ── On the bar ───────────────────────────────────────────────────────────────

#[test]
fn without_a_player_it_takes_no_length() {
    let w = widget();
    assert_eq!(w.length(), 0.0);
    players::keep(vec![player("a", Status::Stopped, Instant::now())]);
    assert_eq!(w.length(), 0.0);
    assert!(on_bar(&w).0.shapes.is_empty());
    players::keep(vec![paused()]);
    assert!(w.length() > 0.0);
}

/// By whole pixels; left out where no length is known.
#[test]
fn the_line_is_as_long_as_the_song_is_far() {
    let w = widget();
    players::read_as(vec![paused()]);
    let scene = on_bar(&w).0;
    let wide = |i: usize| {
        let [p0, p1] = scene.shapes[scene.shapes.len() - i].bounds();
        p1.x - p0.x
    };
    let pixels = w.pixels();
    assert_eq!(wide(2), pixels, "the track");
    assert_eq!(wide(1), (pixels / 4.0).floor(), "a quarter along");
    players::read_as(vec![Player {
        length: None,
        ..paused()
    }]);
    assert_eq!(on_bar(&w).0.shapes.len(), scene.shapes.len() - 2);
}

#[test]
fn a_playing_song_draws_the_bar_once_a_pixel_and_a_paused_one_never() {
    let w = widget();
    let now = Zoned::now();
    on_bar(&w);
    let pixel = 240.0 / w.pixels();
    // Just past a pixel, so that the next is nearly a whole one away.
    let along = |rate| Player {
        rate,
        position: (f64::from(pixel) * 4.0 + 0.01, Instant::now()),
        ..sample()
    };
    for rate in [1.0, 2.0] {
        players::read_as(vec![along(rate)]);
        let wait = w.next_change(&now).unwrap().as_secs_f32();
        let want = pixel / rate as f32;
        assert!((wait - want).abs() < 0.1, "{wait} of {want} at {rate}");
    }
    let ended = Player {
        position: (240.0, Instant::now()),
        ..sample()
    };
    let unknown = Player {
        length: None,
        ..sample()
    };
    for still in [paused(), ended, unknown, along(0.0)] {
        players::read_as(vec![still.clone()]);
        assert_eq!(w.next_change(&now), None, "{still:?}");
    }
}

#[test]
fn a_swipe_skips_one_song() {
    let w = widget();
    players::read_as(vec![sample()]);
    let commands = || -> Vec<Command> { players::asked().into_iter().map(|(_, c)| c).collect() };
    w.scroll(0.5);
    assert_eq!(commands(), [], "half a notch");
    for _ in 0..8 {
        w.scroll(0.5);
    }
    assert_eq!(commands(), [Command::Next]);
    w.skipped.set(Instant::now().checked_sub(SKIP));
    w.scroll(-1.0);
    assert_eq!(commands(), [Command::Previous]);
}

#[test]
fn a_middle_click_pauses_and_any_other_is_the_bar_s() {
    let w = widget();
    players::read_as(vec![sample()]);
    assert_eq!(w.press_bar(0.0, engine::Button::Left), BarPress::Usual);
    assert_eq!(players::asked(), []);
    assert_eq!(w.press_bar(0.0, engine::Button::Middle), BarPress::Done);
    assert_eq!(players::asked(), [(sample().owner, Command::PlayPause)]);
}

#[test]
fn the_hover_names_the_song_its_length_and_the_player() {
    players::read_as(vec![sample()]);
    let facts = widget().facts(&Zoned::now()).unwrap();
    let want = [
        ("Playing", "Paper Lanterns"),
        ("Artist", "Northbound"),
        ("Length", "4:00"),
        ("Player", "Spotify"),
    ];
    assert_eq!(facts.figures(), want);
}

// ── Covers ───────────────────────────────────────────────────────────────────

/// A film's still, its thirds red, green and blue, shows the green.
#[test]
fn a_cover_is_cut_from_its_middle() {
    let green = [0, 200, 0, 255];
    let picture = Picture::from_fn((30, 10), |x, _| {
        [[200, 0, 0, 255], green, [0, 0, 200, 255]][x / 10]
    });
    let made = cover::make(&picture, (10, 0));
    assert_eq!(made.size(), (10, 10));
    for px in made.rgba().as_chunks().0 {
        assert!(near(*px, green, 1), "{px:?}");
    }
}

/// A picture shows in the note's place.
#[test]
fn a_cover_that_is_no_picture_leaves_the_note() {
    let folder = Folder::new("player-cover");
    let png = png_of((2, 2), png::ColorType::Rgba, 4, &[MAGENTA; 4]);
    let w = widget();
    for (name, bytes, note) in [("a.png", png.as_slice(), false), ("a.txt", b"no", true)] {
        let file = folder.path().join(name);
        fs::write(&file, bytes).unwrap();
        players::keep(vec![Player {
            cover: Some(format!("file://{}", file.display())),
            ..paused()
        }]);
        // A tile stands in until it is read.
        let settled = || {
            let (scene, icons) = on_bar(&w);
            scene.shapes.iter().any(|s| s.pixels().is_some()) || !icons.is_empty()
        };
        assert!(until(settled), "{name}");
        let notes = on_bar(&w).1;
        assert_eq!(notes.iter().any(|d| d.symbol == Symbol::Music), note);
    }
}

/// curl takes it after `--url`, and only an address of the web's.
#[test]
fn a_cover_s_address_is_never_a_command_s_option() {
    let address = "https://example.org/a.png --output x";
    let c = cover::fetch(address);
    let args: Vec<_> = c.get_args().map(|a| a.to_str().unwrap()).collect();
    assert_eq!(args[args.len() - 2..], ["--url", address]);
    let proto = args.iter().position(|a| *a == "--proto").unwrap();
    assert_eq!(args[proto + 1], "=http,https");
    for other in ["--output=x", "ftp://example.org/a.png", "/srv/a.png", ""] {
        let why = cover::read(other).err();
        let want = "its address is neither a file's nor the web's";
        assert_eq!(why.as_deref(), Some(want), "{other}");
    }
}

// ── The panel ────────────────────────────────────────────────────────────────

#[test]
fn a_drag_on_the_timeline_seeks_once_at_its_release() {
    let w = widget();
    players::read_as(vec![paused()]);
    assert_eq!(press(&w, on_the_timeline(&w, 0.25)), Pressed::Redraw);
    let scene = panel(&w, Some(on_the_timeline(&w, 0.75))).0;
    assert!(written(&scene, "3:00", 9.5).is_some(), "where it is held");
    assert_eq!(players::asked(), [], "while it is held");
    w.release_panel();
    w.release_panel();
    let asked = players::asked();
    let [(_, Command::Seek { track, to })] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(Some(track), sample().track.as_ref());
    assert!((to - 180.0).abs() < 0.1, "{to}");
    // Until the player says that it is there, it doesn't go back.
    let scene = panel(&w, None).0;
    assert!(written(&scene, "3:00", 9.5).is_some());
}

#[test]
fn a_song_that_changed_under_a_drag_is_not_sought() {
    let w = widget();
    players::read_as(vec![sample()]);
    press(&w, on_the_timeline(&w, 0.5));
    players::read_as(vec![Player {
        track: Track::try_from("/track/2").ok(),
        ..sample()
    }]);
    w.release_panel();
    assert_eq!(players::asked(), []);
}

/// Back, pause and next, and the timeline, each only where the player
/// says it can.
#[test]
fn a_button_the_player_cannot_do_takes_no_press() {
    let w = widget();
    let spots = |w: &NowPlaying| {
        let button = |i| middle(w.control(i, rect(w)[0]));
        [button(0), button(1), button(2), on_the_timeline(w, 0.5)]
    };
    players::read_as(vec![Player {
        can: Can::default(),
        ..sample()
    }]);
    for at in spots(&w) {
        assert!(!w.pressable(at, rect(&w)), "{at:?}");
        assert_eq!(press(&w, at), Pressed::Nothing, "{at:?}");
    }
    w.release_panel();
    assert_eq!(players::asked(), []);
    players::read_as(vec![sample()]);
    for at in spots(&w) {
        assert!(w.pressable(at, rect(&w)), "{at:?}");
        assert_eq!(press(&w, at), Pressed::Redraw, "{at:?}");
    }
    let asked: Vec<_> = players::asked().into_iter().map(|(_, c)| c).collect();
    assert_eq!(
        asked,
        [Command::Previous, Command::PlayPause, Command::Next]
    );
}

#[test]
fn a_song_without_a_length_shows_how_long_it_has_played() {
    let w = widget();
    for (status, text) in [
        (Status::Playing, "Playing for 1h 10min"),
        (Status::Paused, "Paused after 1h 10min"),
    ] {
        players::read_as(vec![Player {
            status,
            length: None,
            position: (4200.0, Instant::now()),
            ..sample()
        }]);
        assert!(written(&panel(&w, None).0, text, 10.5).is_some(), "{text}");
        assert!(!w.pressable(on_the_timeline(&w, 0.5), rect(&w)));
    }
}

#[test]
fn an_open_panel_is_drawn_each_second_only_while_a_song_plays() {
    let w = widget();
    let now = Zoned::now();
    w.panel_opened();
    let song = |status| Player {
        status,
        position: (60.25, Instant::now()),
        ..sample()
    };
    players::read_as(vec![song(Status::Playing)]);
    let wait = w.next_change(&now).unwrap().as_secs_f32();
    assert!((wait - 0.75).abs() < 0.1, "{wait}");
    players::read_as(vec![song(Status::Paused)]);
    assert_eq!(w.next_change(&now), None);
    players::read_as(vec![song(Status::Playing)]);
    w.panel_closed();
    let wait = w.next_change(&now).unwrap();
    assert!(wait > Duration::from_secs(1), "{wait:?}: the bar's line");
}

#[test]
fn with_nothing_playing_the_panel_says_so() {
    let w = widget();
    let (scene, _) = panel(&w, None);
    assert!(written(&scene, "Nothing playing", 12.5).is_some());
}

/// The player that shows, `a`, paused, and three others: `b` paused, and
/// `c` and `d` playing, `d` since later.
fn four() -> Vec<Player> {
    let t = Instant::now();
    let after = |secs| t + Duration::from_secs(secs);
    vec![
        player("a", Status::Paused, t),
        player("b", Status::Paused, after(3)),
        player("c", Status::Playing, after(1)),
        player("d", Status::Playing, after(2)),
    ]
}

/// A stopped one has none, and the card grows with them.
#[test]
fn each_other_player_has_a_row_those_playing_first() {
    let w = widget();
    players::read_as(vec![paused()]);
    let alone = w.panel_size().1;
    let mut all = four();
    all.push(player("e", Status::Stopped, Instant::now()));
    players::read_as(all);
    assert!(w.panel_size().1 > alone);
    let scene = panel(&w, None).0;
    let down = |owner: &str| written(&scene, &format!("Song of {owner}"), 11.5);
    let rows = ["d", "c", "b"].map(|owner| down(owner).expect(owner));
    assert!(rows.is_sorted(), "{rows:?}");
    assert_eq!((down("a"), down("e")), (None, None));
}

#[test]
fn a_row_s_button_pauses_it_without_bringing_it_up() {
    let w = widget();
    players::read_as(four());
    let at = middle(w.row_button(0, rect(&w)[0]));
    assert_eq!(press(&w, at), Pressed::Redraw);
    assert_eq!(players::asked(), [("d".into(), Command::PlayPause)]);
    assert_eq!(current().unwrap().owner, "a");
}

/// And it stays up, paused, when the players are read again.
#[test]
fn a_click_on_a_row_brings_its_player_up() {
    let w = widget();
    players::read_as(four());
    let [p0, _] = w.row(2, rect(&w)[0]);
    assert_eq!(
        press(&w, Point::new(p0.x + 20.0, p0.y + 10.0)),
        Pressed::Redraw
    );
    assert_eq!(players::asked(), []);
    assert_eq!(current().unwrap().owner, "b");
    players::keep(four());
    assert_eq!(current().unwrap().owner, "b");
}
