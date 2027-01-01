//! The player's panel: the song that shows, with its cover, a timeline to
//! jump along it and buttons, and under it every other player in a row,
//! which a click brings up and whose button pauses it where it is.

use std::time::{Duration, Instant};

use renderer::{Point, RoundedRect, Scene};

use super::players::{self, Command, Player, Track, current, others};
use super::{NowPlaying, cover, snapped};
use crate::fonts::Family;
use crate::icons::symbols::Symbol;
use crate::looks;
use crate::units::{duration, playtime};
use crate::widgets::sheet::{self, INSET, Sheet};
use crate::widgets::{Align, Pen, Pressed, grown};

/// At the shipped size: the panel's width, and its height with one player.
const WIDTH: f32 = 350.0;
const HEIGHT: f32 = 158.0;
/// The close button's middle in from the right and down from the top, as
/// over a band, and the room the title keeps for it.
const BUTTON: (f32, f32) = (sheet::BUTTON.0, 24.0);
const BUTTON_ROOM: f32 = 24.0;
/// The cover's side and how round its corners are, and where what is
/// beside it starts.
const COVER: f32 = 86.0;
const COVER_ROUND: f32 = 8.0;
const BESIDE: f32 = 120.0;
/// Each line beside the cover: its middle down the panel, and its size.
const TITLE: (f32, f32) = (29.0, 13.0);
const ARTIST: (f32, f32) = (47.0, 10.5);
const PLAYER: (f32, f32) = (62.0, 9.5);
/// The buttons' middle down the panel, a button's width and the room
/// between two.
const BUTTONS: f32 = 92.0;
const BUTTON_WIDE: f32 = 42.0;
const BUTTON_GAP: f32 = 6.0;
/// The middles of the timeline and of the times under it, their size, and
/// that of what stands in their place without a length.
const TIMELINE: f32 = 126.0;
const TIMES: (f32, f32) = (142.0, 9.5);
const NO_LENGTH: (f32, f32) = (132.0, 10.5);

/// Another player's row: its height, its cover's side and corners, the
/// room after the cover, its two lines' middles from the row's and their
/// sizes, and its button's width; how far its light reaches past what it
/// holds; the room over the first row and under the last; and the most
/// rows there are.
const ROW: f32 = 44.0;
const ROW_COVER: f32 = 30.0;
const ROW_ROUND: f32 = 5.0;
const ROW_GAP: f32 = 10.0;
const ROW_TITLE: (f32, f32) = (-7.0, 11.5);
const ROW_UNDER: (f32, f32) = (8.0, 9.5);
const ROW_BUTTON: f32 = 34.0;
const ROW_REACH: f32 = 8.0;
const ROWS_ROOM: f32 = 4.0;
const MOST_ROWS: usize = 4;

/// How opaque a control is that the player can't do.
const DIMMED: f32 = 0.35;

/// How long the timeline keeps where a drag let it go while the player has
/// yet to say that it is there, rather than going back for a moment.
const SETTLES: Duration = Duration::from_millis(600);

/// The buttons beside the cover, left to right.
const CONTROLS: [Command; 3] = [Command::Previous, Command::PlayPause, Command::Next];

/// What a press or the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hit {
    /// The timeline, at a share of the song.
    Timeline(f32),
    /// One of [`CONTROLS`].
    Control(usize),
    /// Another player, by its row, and the button in it.
    Row(usize),
    RowToggle(usize),
}

/// A hold of the timeline, at a share of the song it was pressed on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drag {
    owner: String,
    track: Track,
    share: f32,
    /// None while it is held.
    released: Option<Instant>,
}

impl Drag {
    /// Whether the song of `p` is still the one it was pressed on.
    fn is_on(&self, p: &Player) -> bool {
        self.owner == p.owner && p.track.as_ref() == Some(&self.track)
    }

    /// Whether the timeline of `p` shows it rather than what `p` last said.
    fn shows(&self, p: &Player) -> bool {
        self.is_on(p)
            && (self.released).is_none_or(|at| p.position.1 < at && at.elapsed() < SETTLES)
    }
}

/// The other players the panel has a row for.
fn rows() -> Vec<Player> {
    let mut rows = others();
    rows.truncate(MOST_ROWS);
    rows
}

/// The button that pauses `p`, or plays it on.
fn toggle(p: &Player) -> Symbol {
    match p.plays() {
        true => Symbol::Pause,
        false => Symbol::Play,
    }
}

impl NowPlaying {
    fn g(&self, v: f32) -> f32 {
        grown(self.size, v)
    }

    pub(super) fn card_size(&self) -> (f32, f32) {
        let high = match (current(), rows().len()) {
            (None, _) => sheet::BAND_ALONE,
            (_, 0) => HEIGHT,
            (_, n) => HEIGHT + 2.0 * ROWS_ROOM + n as f32 * ROW,
        };
        (self.g(WIDTH), self.g(high))
    }

    pub(super) fn card_button(&self) -> (f32, f32) {
        (self.g(BUTTON.0), self.g(BUTTON.1))
    }

    /// The timeline's ends across and its middle down, on the card whose
    /// top left corner is `p0`.
    pub(super) fn timeline(&self, p0: Point) -> ([f32; 2], f32) {
        let across = [p0.x + self.g(INSET), p0.x + self.g(WIDTH - INSET)];
        (across, p0.y + self.g(TIMELINE))
    }

    /// The box of button `i` of [`CONTROLS`], a choice's height whatever
    /// the card's size, as every control keeps its own.
    pub(super) fn control(&self, i: usize, p0: Point) -> [Point; 2] {
        let x = p0.x + self.g(BESIDE + i as f32 * (BUTTON_WIDE + BUTTON_GAP));
        self.button_at(x, p0.y + self.g(BUTTONS), BUTTON_WIDE)
    }

    fn button_at(&self, x: f32, middle: f32, wide: f32) -> [Point; 2] {
        let top = middle - looks::CHOICE / 2.0;
        [
            Point::new(x, top),
            Point::new(x + self.g(wide), top + looks::CHOICE),
        ]
    }

    /// The box of row `i`, as far as its light reaches.
    pub(super) fn row(&self, i: usize, p0: Point) -> [Point; 2] {
        let top = p0.y + self.g(HEIGHT + ROWS_ROOM + i as f32 * ROW);
        [
            Point::new(p0.x + self.g(INSET - ROW_REACH), top),
            Point::new(p0.x + self.g(WIDTH - INSET + ROW_REACH), top + self.g(ROW)),
        ]
    }

    pub(super) fn row_button(&self, i: usize, p0: Point) -> [Point; 2] {
        let [a, b] = self.row(i, p0);
        let x = b.x - self.g(ROW_REACH + ROW_BUTTON);
        self.button_at(x, (a.y + b.y) / 2.0, ROW_BUTTON)
    }

    /// What of the card at `p0` takes a press at `at`: no control the
    /// player can't do.
    pub(super) fn hit(&self, at: Point, p0: Point) -> Option<Hit> {
        let player = current()?;
        if player.seeks()
            && let Some(share) = sheet::along(self.timeline(p0), at)
        {
            return Some(Hit::Timeline(share));
        }
        let on = |i: &usize| sheet::inside(self.control(*i, p0), at);
        if let Some(i) = (0..CONTROLS.len()).find(on) {
            return player.can(&CONTROLS[i]).then_some(Hit::Control(i));
        }
        let rows = rows();
        let i = (0..rows.len()).find(|&i| sheet::inside(self.row(i, p0), at))?;
        match sheet::inside(self.row_button(i, p0), at) {
            true => (rows[i].can(&Command::PlayPause)).then_some(Hit::RowToggle(i)),
            false => Some(Hit::Row(i)),
        }
    }

    pub(super) fn press_card(&self, at: Point, p0: Point) -> Pressed {
        let (Some(hit), Some(player)) = (self.hit(at, p0), current()) else {
            return Pressed::Nothing;
        };
        match hit {
            Hit::Timeline(share) => {
                *self.drag.borrow_mut() = player.track.map(|track| Drag {
                    owner: player.owner,
                    track,
                    share,
                    released: None,
                });
            }
            Hit::Control(i) => players::ask(&player, CONTROLS[i].clone()),
            Hit::Row(i) | Hit::RowToggle(i) => {
                let rows = rows();
                match (rows.get(i), hit) {
                    (Some(p), Hit::Row(_)) => players::pick(&p.owner),
                    (Some(p), _) => players::ask(p, Command::PlayPause),
                    (None, _) => return Pressed::Nothing,
                }
            }
        }
        Pressed::Redraw
    }

    /// The button that held the timeline went up: the player is sent there
    /// once, unless its song changed meanwhile.
    pub(super) fn let_go_of_timeline(&self) {
        let mut drag = self.drag.borrow_mut();
        let Some(held) = drag.as_mut().filter(|d| d.released.is_none()) else {
            return;
        };
        let player = current().filter(|p| held.is_on(p));
        let Some((player, length)) = player
            .and_then(|p| Some((p.length?, p)))
            .map(|(l, p)| (p, l))
        else {
            *drag = None;
            return;
        };
        held.released = Some(Instant::now());
        let (track, to) = (held.track.clone(), f64::from(held.share) * length);
        players::ask(&player, Command::Seek { track, to });
    }

    pub(super) fn draw_card(
        &self,
        scene: &mut Scene,
        p0: Point,
        fade: f32,
        pointer: Option<Point>,
        pen: &mut Pen,
    ) {
        let mut s = Sheet::new(scene, pen, p0, self.size, fade).wide(WIDTH);
        let Some(player) = current() else {
            let under = "Start a song in any player";
            let title = (Symbol::Music, "Nothing playing", Some(under));
            let big = s.g(sheet::PAIR_BIG);
            s.band(title, &[], Family::Sans.into(), big);
            return;
        };
        if let (Some(at), Some(d)) = (pointer, self.drag.borrow_mut().as_mut())
            && d.released.is_none()
        {
            d.share = sheet::along_held(self.timeline(p0), at);
        }
        let lit = pointer.and_then(|at| self.hit(at, p0));
        draw_cover(&mut s, &player, (INSET, INSET), COVER, COVER_ROUND);
        self.draw_words(&mut s, &player);
        for (i, command) in CONTROLS.iter().enumerate() {
            let symbol = match command {
                Command::Previous => Symbol::Previous,
                Command::Next => Symbol::Next,
                _ => toggle(&player),
            };
            let lit = lit == Some(Hit::Control(i));
            draw_button(
                &mut s,
                self.control(i, p0),
                symbol,
                player.can(command),
                lit,
            );
        }
        self.draw_timeline(&mut s, &player, lit);
        let rows = rows();
        if !rows.is_empty() {
            s.rule(HEIGHT);
        }
        for (i, p) in rows.iter().enumerate() {
            self.draw_row(&mut s, i, p, lit);
        }
    }

    /// The song's title, its artist and album, and the player's name,
    /// beside the cover.
    fn draw_words(&self, s: &mut Sheet, p: &Player) {
        let room = s.right() - s.p0.x - s.g(BESIDE);
        write(s, BESIDE, TITLE, &p.title, room - s.g(BUTTON_ROOM), 0.92);
        let by: Vec<&str> = [p.artist.as_str(), p.album.as_str()]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect();
        // Without either, the name moves up rather than leave a hole.
        let name = match by.is_empty() {
            true => (ARTIST.0, PLAYER.1),
            false => PLAYER,
        };
        write(s, BESIDE, ARTIST, &by.join(" · "), room, 0.65);
        write(s, BESIDE, name, &p.name, room, 0.4);
    }

    /// The timeline and the times under it, or without a length, how long
    /// it has played.
    fn draw_timeline(&self, s: &mut Sheet, p: &Player, lit: Option<Hit>) {
        let at = p.position(Instant::now());
        let Some(length) = p.length else {
            let doing = match p.plays() {
                true => "Playing for",
                false => "Paused after",
            };
            let text = format!("{doing} {}", duration(at as u64));
            let room = s.right() - s.left();
            write(s, INSET, NO_LENGTH, &text, room, 0.55);
            return;
        };
        let drag = self.drag.borrow();
        let drag = drag.as_ref().filter(|d| d.shows(p));
        let share = drag.map_or((at / length) as f32, |d| d.share);
        let at = drag.map_or(at, |d| f64::from(d.share) * length);
        let held = drag.is_some_and(|d| d.released.is_none());
        let hover = matches!(lit, Some(Hit::Timeline(_)));
        let ([x0, x1], middle) = self.timeline(s.p0);
        let dim = if p.seeks() { 1.0 } else { DIMMED };
        let ink = looks::Ink::new(s.pen.theme, s.fade * dim);
        let corner = Point::new(x0, middle - looks::SLIDER / 2.0);
        let look = s.pen.controls.slider;
        looks::slider(s.scene, look, corner, x1 - x0, share, hover, held, ink);
        let (down, size) = (TIMES.0, s.g(TIMES.1));
        let ink = s.ink(0.5);
        for (x, align, time) in [(x0, Align::Start, at), (x1, Align::End, length)] {
            let spot = Point::new(x, s.pen.capitals(s.at(x, down).y, size));
            let time = playtime(time as u64);
            s.pen.write(s.scene, &time, spot, align, size, ink);
        }
    }

    fn draw_row(&self, s: &mut Sheet, i: usize, p: &Player, lit: Option<Hit>) {
        let [a, b] = self.row(i, s.p0);
        if lit == Some(Hit::Row(i)) {
            let color = s.ink(0.06);
            s.scene.push(RoundedRect {
                p0: a,
                p1: b,
                radii: [s.g(8.0); 4],
                color,
            });
        }
        let middle = HEIGHT + ROWS_ROOM + (i as f32 + 0.5) * ROW;
        let corner = (INSET, middle - ROW_COVER / 2.0);
        draw_cover(s, p, corner, ROW_COVER, ROW_ROUND);
        let x = INSET + ROW_COVER + ROW_GAP;
        let button = self.row_button(i, s.p0);
        let room = button[0].x - s.p0.x - s.g(x + ROW_GAP);
        let line = |(down, size): (f32, f32)| (middle + down, size);
        write(s, x, line(ROW_TITLE), &p.title, room, 0.85);
        let under = match p.artist.as_str() {
            "" => p.name.clone(),
            artist => format!("{artist} · {}", p.name),
        };
        write(s, x, line(ROW_UNDER), &under, room, 0.45);
        let can = p.can(&Command::PlayPause);
        draw_button(s, button, toggle(p), can, lit == Some(Hit::RowToggle(i)));
    }
}

/// `text` from `x` across at the middle and the size of `line`, all at the
/// shipped size, cut to `room`, in the text's colour at opacity `a`.
fn write(s: &mut Sheet, x: f32, (down, size): (f32, f32), text: &str, room: f32, a: f32) {
    let size = s.g(size);
    let text = s.pen.fit_in(Family::Sans, text, room, size);
    let at = s.at(s.p0.x + s.g(x), down);
    let at = Point::new(at.x, s.pen.capitals(at.y, size));
    let ink = s.ink(a);
    s.pen.write(s.scene, &text, at, Align::Start, size, ink);
}

fn draw_button(s: &mut Sheet, [a, b]: [Point; 2], symbol: Symbol, can: bool, lit: bool) {
    let dim = if can { 1.0 } else { DIMMED };
    let ink = looks::Ink::new(s.pen.theme, s.fade * dim);
    let look = s.pen.controls.choice;
    looks::symbol_button(s.scene, s.pen, look, a, b.x - a.x, symbol, lit, ink);
}

/// The cover of `p`, or a note on a tile, `side` across from `(x, y)`, all
/// at the shipped size.
fn draw_cover(s: &mut Sheet, p: &Player, (x, y): (f32, f32), side: f32, round: f32) {
    let scale = s.pen.scale;
    let at = s.at(s.p0.x + s.g(x), y);
    let at = Point::new(snapped(at.x, scale), snapped(at.y, scale));
    let (side, round) = (snapped(s.g(side), scale), s.g(round));
    let address = p.cover.as_deref();
    if cover::draw(s.scene, s.pen, address, at, side, round, s.fade) {
        return;
    }
    let color = s.ink(0.06);
    s.scene.push(RoundedRect {
        p0: at,
        p1: Point::new(at.x + side, at.y + side),
        radii: [round; 4],
        color,
    });
    let ink = match p.plays() {
        true => s.faded(s.pen.theme.primary),
        false => s.ink(0.5),
    };
    let middle = Point::new(at.x + side / 2.0, at.y + side / 2.0);
    s.pen.icon(s.scene, Symbol::Music, middle, side * 0.45, ink);
}
